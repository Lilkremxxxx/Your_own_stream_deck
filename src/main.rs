//! Deck: phones and tablets on the home network press buttons, this PC acts on them.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
mod lang;
mod link;
mod machine;
mod mail;
mod steps;
mod ui;
mod win;

use std::{
    collections::{HashMap, HashSet},
    env, fs,
    io::{Read, Write},
    net::{IpAddr, Ipv4Addr, TcpStream, UdpSocket},
    panic::{AssertUnwindSafe, catch_unwind},
    path::{Path, PathBuf},
    process::exit,
    sync::{Arc, Mutex, atomic::{AtomicU32, Ordering}, mpsc},
    thread,
    time::{Duration, Instant},
};

use axum::{
    Json, Router,
    extract::{Request, State, WebSocketUpgrade, ws::{Message, WebSocket}},
    http::{Uri, HeaderMap, HeaderValue, StatusCode, header},
    middleware::{self, Next},
    response::{IntoResponse, Response},
    routing::{get, post},
    serve::ListenerExt,
};
use serde_json::{Value, json};
use link::{Health, Link};
use machine::Place;
use tao::event_loop::EventLoopProxy;
use tokio::{net::TcpListener, sync::{broadcast, oneshot}, task::JoinHandle, time::{sleep, sleep_until, timeout}};

const PAIR_TTL: Duration = Duration::from_secs(300);

struct Device { id: String, name: String, token: String, online: u32 }

#[derive(Clone)]
enum Event { All(String), Pc(String), Layout }

/// `run` is unique, so a watcher whose account was replaced or removed can no longer speak.
#[derive(Default)]
struct Account { run: u32, user: String, state: &'static str, why: String, unread: usize, list: Vec<mail::Mail> }

/// A computer being watched. `run` is unique, as in `Account`.
struct Machine { run: u32, target: machine::Target, news: Option<machine::News> }

struct App {
    dir: PathBuf,
    lan: Mutex<Option<IpAddr>>,
    ui: Mutex<EventLoopProxy<ui::Ask>>,
    layout: Mutex<Value>,
    devices: Mutex<Vec<Device>>,
    pair: Mutex<Option<(String, Instant)>>,
    live: Mutex<win::State>,
    gmail: Mutex<Vec<Account>>,
    machines: Mutex<Vec<Machine>>,
    /// What each link button last showed, by button id: whether it works, and in words.
    links: Mutex<HashMap<String, Result<String, String>>>,
    look: mpsc::Sender<()>,
    /// The page of the program in front on the PC, if it has one.
    auto: Mutex<Option<String>>,
    running: Mutex<Option<(String, JoinHandle<()>)>>,
    bus: broadcast::Sender<Event>,
    win: mpsc::Sender<win::Request>,
}

/// `pc` is set by which listener accepted the connection, so a device on the network cannot claim it.
#[derive(Clone)]
struct Ctx { app: Arc<App>, pc: bool, hosts: Arc<[String]> }

fn main() {
    let dir = env::var_os("DECK_DIR").map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(env::var_os("APPDATA").expect("APPDATA")).join("Deck"));
    let fresh = !dir.exists();
    let made = fs::create_dir_all(&dir);
    lang::start(&dir, fresh);
    if let Err(e) = made {
        return win::alert(&format!("{} {}: {e}", lang::t("Không tạo được thư mục"), dir.display()));
    }
    // Claim the PC port first: a second copy only brings the running one's window forward.
    let pc = match std::net::TcpListener::bind((Ipv4Addr::LOCALHOST, port())) {
        Ok(l) => l,
        Err(_) if show_running() => return,
        Err(e) => return win::alert(&format!("{} {}: {e}", lang::t("Ứng dụng khác đang dùng cổng"), port())),
    };
    let hidden = env::args().any(|a| a == "--hidden");
    ui::run(&dir.clone(), port(), hidden, move |ui| _ = thread::spawn(move || {
        let run = || tokio::runtime::Builder::new_current_thread().enable_all().build()
            .map_err(|e| e.to_string())
            .and_then(|rt| rt.block_on(serve(dir, pc, ui)).map_err(|e| e.to_string()));
        // Without the service the window and tray are useless, so never outlive it silently.
        let why = match catch_unwind(AssertUnwindSafe(run)) { Ok(Err(e)) => e, _ => lang::t("lỗi không rõ").into() };
        win::alert(&format!("{}: {why}", lang::t("Deck đã dừng")));
        exit(1);
    }))
}

/// `DECK_PORT` lets a test copy run beside the real one.
fn port() -> u16 {
    env::var("DECK_PORT").ok().and_then(|p| p.parse().ok()).unwrap_or(8787)
}

fn show_running() -> bool {
    win::let_others_take_focus();
    let ask = || {
        let mut s = TcpStream::connect((Ipv4Addr::LOCALHOST, port()))?;
        s.set_read_timeout(Some(Duration::from_secs(2)))?;
        write!(s, "POST /show HTTP/1.1\r\nHost: localhost:{}\r\nContent-Length: 0\r\nConnection: close\r\n\r\n", port())?;
        let mut head = [0; 12];
        s.read_exact(&mut head)?;
        std::io::Result::Ok(head.ends_with(b"204"))
    };
    ask().unwrap_or(false)
}

async fn serve(dir: PathBuf, pc: std::net::TcpListener, ui: EventLoopProxy<ui::Ask>) -> std::io::Result<()> {
    let layout = load_if(&dir.join("layout.json"), check_layout).unwrap_or_else(lang::default_layout);
    let devices = load(&dir.join("devices.json")).map(|v| read_devices(&v)).unwrap_or_default();
    let (bus, _) = broadcast::channel(64);
    let (look, looks) = mpsc::channel();
    let app = Arc::new_cyclic(|weak: &std::sync::Weak<App>| {
        let weak = weak.clone();
        App {
            dir, layout: Mutex::new(layout), devices: Mutex::new(devices), bus, ui: Mutex::new(ui),
            lan: Mutex::default(), pair: Mutex::default(), live: Mutex::default(), running: Mutex::default(),
            gmail: Mutex::default(), machines: Mutex::default(), links: Mutex::default(), look, auto: Mutex::default(),
            win: win::start(move |s| if let Some(app) = weak.upgrade() {
                *app.live.lock().unwrap() = s;
                _ = app.bus.send(Event::All(live_msg(s)));
            }),
        }
    });
    tokio::spawn(follow_lan(app.clone()));
    app.open_mail();
    watch_links(&app, looks);
    watch_front(&app);
    let mut machines: Vec<_> = load(&app.dir.join("machine.json")).iter().filter_map(Value::as_array).flatten().filter_map(machine::Target::from_json).collect();
    if machines.iter().all(|t| t.id != machine::HERE) { machines.insert(0, machine::Target::here()); }
    for t in machines { app.watch_machine(t); }
    let hosts = Arc::new([format!("localhost:{}", port()), format!("127.0.0.1:{}", port())]);
    pc.set_nonblocking(true)?;
    axum::serve(nodelay(TcpListener::from_std(pc)?), router(Ctx { app, pc: true, hosts })).await
}

/// Listens on the home network address only: a VPN shared with strangers must not reach this.
/// Keeps checking, because at sign-in the network comes up after Deck does, and the address can change.
async fn follow_lan(app: Arc<App>) {
    let mut current: Option<(IpAddr, JoinHandle<()>)> = None;
    loop {
        if let Some(ip) = lan_ip().filter(|ip| current.as_ref().is_none_or(|(old, _)| old != ip)) {
            match TcpListener::bind((ip, port())).await {
                Ok(l) => {
                    let ctx = Ctx { app: app.clone(), pc: false, hosts: Arc::new([format!("{ip}:{}", port())]) };
                    let task = tokio::spawn(async move { _ = axum::serve(nodelay(l), router(ctx)).await; });
                    if let Some((_, old)) = current.replace((ip, task)) { old.abort(); }
                    *app.lan.lock().unwrap() = Some(ip);
                }
                Err(e) => eprintln!("Không mở được {ip}:{}: {e}", port()),
            }
        }
        sleep(Duration::from_secs(3)).await;
    }
}

fn nodelay(l: TcpListener) -> impl axum::serve::Listener<Addr = std::net::SocketAddr> {
    l.tap_io(|s| _ = s.set_nodelay(true))
}

/// The address Windows would use to reach the internet; connecting a UDP socket sends nothing.
fn lan_ip() -> Option<IpAddr> {
    if let Ok(ip) = env::var("DECK_LAN_IP") {
        return ip.parse().ok();
    }
    let s = UdpSocket::bind((Ipv4Addr::UNSPECIFIED, 0)).ok()?;
    s.connect((Ipv4Addr::new(1, 1, 1, 1), 53)).ok()?;
    match s.local_addr().ok()?.ip() {
        IpAddr::V4(ip) if ip.is_private() => Some(ip.into()),
        _ => None,
    }
}

// ---------- files ----------

/// A damaged file is set aside, not overwritten by the next save.
fn load(path: &Path) -> Option<Value> { load_if(path, |_| Ok(())) }

/// The same for a file that can be read but that this version cannot use, such as a layout from a newer one.
fn load_if(path: &Path, fits: impl Fn(&Value) -> Result<(), String>) -> Option<Value> {
    let bytes = fs::read(path).ok()?;
    serde_json::from_slice(&bytes).map_err(|e| e.to_string()).and_then(|v| fits(&v).map(|()| v)).inspect_err(|e| {
        eprintln!("{} bị hỏng ({e}), đã đổi tên thành .bad", path.display());
        _ = fs::rename(path, path.with_extension("bad"));
    }).ok()
}

fn save(path: &Path, v: &Value) -> Result<(), String> {
    let tmp = path.with_extension("tmp");
    fs::write(&tmp, v.to_string()).and_then(|()| fs::rename(&tmp, path)).map_err(|e| format!("Không lưu được: {e}"))
}

fn read_devices(v: &Value) -> Vec<Device> {
    let text = |d: &Value, k: &str| d[k].as_str().map(str::to_owned);
    v.as_array().into_iter().flatten()
        .filter_map(|d| Some(Device { id: text(d, "id")?, name: text(d, "name")?, token: text(d, "token")?, online: 0 }))
        .collect()
}

/// The PC editor is the only writer, but a bad layout would break every deck, so check its shape.
fn check_layout(v: &Value) -> Result<(), String> {
    let bad = || "Bố cục không hợp lệ".to_owned();
    let pages = v.as_object().filter(|p| p.contains_key("home")).ok_or_else(bad)?;
    let mut followed = HashSet::new();
    for page in pages.values() {
        page["name"].as_str().ok_or_else(bad)?;
        if !page["apps"].is_null() {
            for exe in page["apps"].as_array().filter(|a| a.len() <= 20).ok_or_else(bad)? {
                let exe = exe.as_str().filter(|e| (1..=100).contains(&e.len()) && *e == e.to_lowercase()).ok_or_else(bad)?;
                if !followed.insert(exe) { return Err(format!("{exe} đã được chọn cho trang khác")); }
            }
        }
        for it in page["items"].as_array().filter(|i| i.len() <= 24).ok_or_else(bad)? {
            let size = |k: &str| it[k].as_u64().is_some_and(|n| (1..=2).contains(&n));
            if !(it["id"].is_string() && it["type"].is_string() && it["label"].is_string() && size("w") && size("h")) {
                return Err(bad());
            }
            let hotkey = it["hotkey"].as_str().unwrap_or_default();
            steps::parse(it)?;
            watched(it)?;
            action(it)?;
            if !hotkey.is_empty() && win::hotkey(hotkey).is_none() {
                return Err(format!("Không hỗ trợ phím tắt {hotkey}"));
            }
        }
    }
    Ok(())
}

// ---------- layout files ----------

fn layout_file(pages: &Value) -> Value { json!({ "deck": 1, "pages": pages }) }

fn drop_links(pages: &mut Value) {
    for it in items_mut(pages) {
        if let Some(it) = it.as_object_mut() { for k in ["link", "send"] { it.shift_remove(k); } }
    }
}

/// A copy to hand to others: hotkeys and followed programs stay; links, typed text, computers and home folders do not.
fn shareable(pages: &Value) -> Value {
    let mut pages = pages.clone();
    drop_links(&mut pages);
    for it in items_mut(&mut pages) {
        if it["machine"].is_string() && it["machine"] != machine::HERE { it["machine"] = "".into(); }
        let Some(steps) = it["steps"].as_array_mut() else { continue };
        steps.retain(|s| s["do"] != "app" || !s["v"].as_str().unwrap_or("").to_lowercase().contains("\\users\\"));
        for s in steps { if s["do"] == "text" { s["v"] = "".into(); } }
    }
    pages
}

/// Stricter than `check_layout`, because the file may come from a stranger: whatever passes can be drawn on every deck,
/// and its folders form a tree. The saved layout is not held to this, or an update could throw a user's own away.
fn check_file(file: &Value) -> Result<(), String> {
    let bad = || "File này không phải bố cục Deck, hoặc đã hỏng".to_owned();
    if file["deck"] != 1 { return Err(bad()); }
    check_layout(&file["pages"])?;
    let pages = file["pages"].as_object().filter(|p| p.len() <= 50).ok_or_else(bad)?;
    let short = |v: &Value| v.as_str().is_some_and(|s| s.chars().count() <= 60);
    let cell = |v: &Value| v.is_null() || v.as_array().is_some_and(|a| a.len() == 2 && a.iter().all(|n| n.as_u64().is_some_and(|n| n < 6)));
    let (mut ids, mut todo, mut seen) = (HashSet::new(), vec!["home"], HashSet::from(["home"]));
    while let Some(id) = todo.pop() {
        let page = pages.get(id).filter(|p| short(&p["name"])).ok_or_else(bad)?;
        let mut cells = 0;
        for it in page["items"].as_array().ok_or_else(bad)? {
            let known = matches!(it["type"].as_str(), Some("key" | "mic" | "vol" | "media" | "mini" | "mail" | "link" | "folder"));
            if !(known && short(&it["label"]) && short(&it["id"]) && cell(&it["l"]) && cell(&it["p"]) && ids.insert(&it["id"])) { return Err(bad()); }
            cells += it["w"].as_u64().unwrap_or(9) * it["h"].as_u64().unwrap_or(9);
            if it["type"] == "folder" {
                let to = it["page"].as_str().filter(|p| seen.insert(p)).ok_or_else(bad)?;
                todo.push(to);
            }
        }
        if cells > 24 { return Err(bad()); }
    }
    if seen.len() == pages.len() { Ok(()) } else { Err(bad()) }
}

/// The link a button keeps an eye on.
fn watched(it: &Value) -> Result<Option<Link>, String> {
    it["link"].as_str().filter(|_| it["type"] == "link").map(Link::parse).transpose()
}

/// Where a button sends a request, and whether as POST.
fn action(it: &Value) -> Result<Option<(Link, bool)>, String> {
    let send = &it["send"];
    if it["type"] != "link" || send.is_null() { return Ok(None); }
    let post = match send["method"].as_str() { Some("POST") => true, Some("GET") => false, _ => return Err("Bố cục không hợp lệ".into()) };
    Ok(Some((Link::parse(send["link"].as_str().unwrap_or(""))?, post)))
}

fn items_mut(pages: &mut Value) -> impl Iterator<Item = &mut Value> {
    pages.as_object_mut().into_iter().flat_map(|p| p.values_mut()).filter_map(|p| p["items"].as_array_mut()).flatten()
}

/// Looks at every link button: at once when the layout changes, soon again after a first failure, otherwise every 15 s.
fn watch_links(app: &Arc<App>, looks: mpsc::Receiver<()>) {
    let app = Arc::downgrade(app);
    thread::spawn(move || {
        let mut health: HashMap<(String, String), Health> = HashMap::new();
        loop {
            let Some(app) = app.upgrade() else { return };
            let todo: Vec<_> = items_mut(&mut app.layout.lock().unwrap().clone()).filter_map(|it| {
                Some((it["id"].as_str()?.to_owned(), it["label"].as_str()?.to_owned(), it["link"].as_str()?.to_owned(), watched(it).ok()??))
            }).collect();
            // Right after the PC wakes up nothing answers, and that says nothing about the links.
            if lan_ip().is_some() || todo.is_empty() {
                let mut seen = HashMap::new();
                for some in todo.chunks(16) {
                    thread::scope(|s| {
                        let asked: Vec<_> = some.iter().map(|t| s.spawn(|| t.3.watch())).collect();
                        for (t, a) in some.iter().zip(asked) { seen.insert(t.0.clone(), a.join().unwrap_or_else(|_| Err("Không trả lời".into()))); }
                    });
                }
                health.retain(|(id, link), _| todo.iter().any(|t| t.0 == *id && t.2 == *link));
                for (id, label, link, _) in &todo {
                    let r = &seen[id];
                    if let Some(up) = health.entry((id.clone(), link.clone())).or_default().see(r.is_ok()) {
                        app.alert(label, up, if up { "Đã chạy lại" } else { r.as_ref().unwrap_or_else(|e| e) });
                    }
                }
                let changed = { let mut now = app.links.lock().unwrap(); let c = *now != seen; *now = seen; c };
                if changed { _ = app.bus.send(Event::All(app.links_msg())); }
            }
            drop(app);
            let wait = if health.values().any(Health::unsure) { 2 } else { 15 };
            if let Err(mpsc::RecvTimeoutError::Disconnected) = looks.recv_timeout(Duration::from_secs(wait)) { return; }
            while looks.try_recv().is_ok() {}
        }
    });
}

/// Which page the program in front asks for. It opens at once and closes about a second after the program is left,
/// because Alt+Tab and the Start menu come to the front for a moment too.
#[derive(Default)]
struct Follow { page: Option<String>, away: u32 }

impl Follow {
    /// Called every 250 ms; true when the page changed.
    fn see(&mut self, page: Option<String>) -> bool {
        self.away = if page.is_some() { 0 } else { self.away + 1 };
        if page == self.page || (page.is_none() && self.away < 4) { return false; }
        self.page = page;
        true
    }
}

fn watch_front(app: &Arc<App>) {
    let app = Arc::downgrade(app);
    // The tests name the program in front in a file, since the real one depends on who is using the computer.
    let mut last = None;
    let mut front = move || env::var_os("DECK_FRONT").map_or_else(|| win::front(&mut last), |f| fs::read_to_string(f).ok().filter(|s| !s.is_empty()));
    thread::spawn(move || {
        let mut follow = Follow::default();
        loop {
            thread::sleep(Duration::from_millis(250));
            let Some(app) = app.upgrade() else { return };
            let Some(exe) = front() else { continue };
            let page = app.layout.lock().unwrap().as_object().and_then(|pages| {
                pages.iter().find(|(_, p)| p["apps"].as_array().is_some_and(|a| a.iter().any(|e| *e == *exe))).map(|(id, _)| id.clone())
            });
            if follow.see(page) {
                app.auto.lock().unwrap().clone_from(&follow.page);
                _ = app.bus.send(Event::All(app.auto_msg()));
            }
        }
    });
}

// ---------- app ----------

fn live_msg(s: win::State) -> String {
    json!({ "t": "live", "muted": s.muted, "vol": s.vol, "playing": s.playing }).to_string()
}

fn autostart_msg() -> String {
    json!({ "t": "autostart", "on": win::autostart() }).to_string()
}

fn random_hex() -> String {
    let mut b = [0u8; 16];
    getrandom::fill(&mut b).expect("system random");
    b.iter().map(|x| format!("{x:02x}")).collect()
}

fn same(a: &str, b: &str) -> bool {
    a.len() == b.len() && a.bytes().zip(b.bytes()).fold(0, |acc, (x, y)| acc | (x ^ y)) == 0
}

impl App {
    fn device_of(&self, token: &str) -> Option<String> {
        self.devices.lock().unwrap().iter().find(|d| same(&d.token, token)).map(|d| d.id.clone())
    }

    fn paired(&self, id: &str) -> bool {
        self.devices.lock().unwrap().iter().any(|d| d.id == id)
    }

    fn devices_msg(&self) -> String {
        let list: Vec<_> = self.devices.lock().unwrap().iter()
            .map(|d| json!({ "id": d.id, "name": d.name, "online": d.online > 0 })).collect();
        json!({ "t": "devices", "list": list }).to_string()
    }

    /// Devices only draw the buttons. What a button types or calls stays on the PC, since a link may carry a secret,
    /// and so do the programs a page follows.
    fn layout_msg(&self, pc: bool) -> String {
        let mut pages = self.layout.lock().unwrap().clone();
        if !pc {
            for p in pages.as_object_mut().into_iter().flat_map(|p| p.values_mut()) {
                if let Some(p) = p.as_object_mut() { p.shift_remove("apps"); }
            }
            for it in items_mut(&mut pages) {
                let sends = it["send"].is_object();
                if let Some(it) = it.as_object_mut() { for k in ["hotkey", "steps", "link", "send"] { it.shift_remove(k); } }
                if sends { it["send"] = true.into(); }
            }
        }
        json!({ "t": "layout", "pages": pages }).to_string()
    }

    fn set_layout(&self, pages: Value) -> Result<(), String> {
        save(&self.dir.join("layout.json"), &pages)?;
        *self.layout.lock().unwrap() = pages;
        _ = self.bus.send(Event::Layout);
        _ = self.look.send(());
        Ok(())
    }

    fn auto_msg(&self) -> String { json!({ "t": "auto", "page": *self.auto.lock().unwrap() }).to_string() }

    fn links_msg(&self) -> String {
        let list: serde_json::Map<_, _> = self.links.lock().unwrap().iter()
            .map(|(id, r)| (id.clone(), json!({ "ok": r.is_ok(), "text": r.as_ref().unwrap_or_else(|e| e) }))).collect();
        json!({ "t": "links", "list": list }).to_string()
    }

    fn alert(&self, name: &str, up: bool, text: &str) {
        _ = self.bus.send(Event::All(json!({ "t": "notify", "kind": "alert", "up": up, "from": name, "subject": text }).to_string()));
    }

    /// Runs beside everything else; the answer goes to every deck, and the one that asked shows it.
    fn send_link(self: &Arc<Self>, id: &str, item: &Value) -> Result<(), String> {
        let (link, post) = action(item)?.ok_or("Nút này chưa có link để gửi lệnh")?;
        let (app, id) = (self.clone(), id.to_owned());
        thread::spawn(move || {
            let r = link.send(post);
            let msg = json!({ "t": "sent", "id": id, "ok": r.is_ok(), "text": r.unwrap_or_else(|e| e) });
            _ = app.bus.send(Event::All(msg.to_string()));
            _ = app.look.send(());
        });
        Ok(())
    }

    /// Changes the device list, saves it, and wakes every session so a removed device drops at once.
    fn edit_devices(&self, f: impl FnOnce(&mut Vec<Device>)) -> Result<(), String> {
        let saved = {
            let mut list = self.devices.lock().unwrap();
            f(&mut list);
            let v = list.iter().map(|d| json!({ "id": d.id, "name": d.name, "token": d.token })).collect();
            save(&self.dir.join("devices.json"), &v)
        };
        _ = self.bus.send(Event::Pc(self.devices_msg()));
        saved
    }

    fn set_online(&self, id: &str, by: i32) {
        if let Some(d) = self.devices.lock().unwrap().iter_mut().find(|d| d.id == id) {
            d.online = d.online.saturating_add_signed(by);
        }
        _ = self.bus.send(Event::Pc(self.devices_msg()));
    }

    /// Devices send a button id, never keys: what a button does is decided here.
    fn item(&self, id: &str) -> Result<Value, String> {
        let layout = self.layout.lock().unwrap();
        let item = layout.as_object().into_iter().flat_map(|p| p.values())
            .filter_map(|p| p["items"].as_array()).flatten()
            .find(|i| i["id"] == id).ok_or("Nút này không còn nữa")?;
        Ok(item.clone())
    }

    fn command(item: &Value, cmd: &str) -> Result<win::Cmd, String> {
        match item["type"].as_str() {
            Some("mic") => Ok(win::Cmd::ToggleMic),
            Some("media") => win::media(cmd).ok_or("Lệnh nhạc không hợp lệ".into()),
            Some("key") => win::hotkey(item["hotkey"].as_str().unwrap_or_default()).ok_or("Nút này chưa gán phím tắt".into()),
            _ => Err("Nút này không có lệnh".into()),
        }
    }

    /// Named after the data folder, so a test copy never touches the real passwords.
    fn secret_name(&self, user: &str) -> String {
        format!("Deck Gmail {}|{}", self.dir.display(), user.to_lowercase())
    }

    fn open_mail(self: &Arc<Self>) {
        let old = format!("Deck Gmail {}", self.dir.display()); // from when there was a single account
        for (name, user, pass) in win::secrets(&old) {
            if name == old && win::set_secret(&self.secret_name(&user), &user, &pass).is_ok() { _ = win::forget_secret(&old); }
            if name == old || name.starts_with(&format!("{old}|")) { self.watch_gmail(user, pass, false); }
        }
    }

    /// All accounts as one inbox, newest first.
    fn mail_msg(&self) -> String {
        let all = self.gmail.lock().unwrap();
        let state = ["on", "offline", "wait", "refused"].into_iter().find(|s| all.iter().any(|a| a.state == *s)).unwrap_or("off");
        let several = all.len() > 1;
        let mut list: Vec<_> = all.iter().flat_map(|a| a.list.iter().map(move |m| (m, if several { a.user.as_str() } else { "" }))).collect();
        list.sort_by_key(|(m, _)| std::cmp::Reverse(m.at));
        let list: Vec<_> = list.into_iter().take(mail::SHOWN)
            .map(|(m, to)| json!({ "from": m.from, "addr": m.addr, "subject": m.subject, "at": m.at, "to": to })).collect();
        let bad = all.iter().filter(|a| matches!(a.state, "offline" | "refused")).count();
        json!({ "t": "mail", "state": state, "unread": all.iter().map(|a| a.unread).sum::<usize>(), "bad": bad, "list": list }).to_string()
    }

    /// Devices learn each computer's name and state, never its address.
    fn machines_msg(&self) -> String {
        let list: Vec<_> = self.machines.lock().unwrap().iter().map(|m| {
            let load = m.news.as_ref().and_then(|n| n.load.as_ref().ok());
            let state = match &m.news { None => "wait", Some(_) if load.is_some() => "on", Some(_) => "offline" };
            let ups = m.news.iter().flat_map(|n| &n.services);
            let services: Vec<_> = m.target.services.iter().zip(ups).map(|((name, _), ok)| json!({ "name": name, "ok": ok })).collect();
            json!({ "id": m.target.id, "name": m.target.name(), "state": state, "cpu": load.map(|l| l.cpu), "ram": load.map(|l| l.ram),
                "swap": load.map(|l| l.swap), "services": services })
        }).collect();
        json!({ "t": "machines", "list": list }).to_string()
    }

    /// For the PC only: the addresses, and why one cannot be reached.
    fn targets_msg(&self) -> String {
        let list: Vec<_> = self.machines.lock().unwrap().iter().map(|m| {
            let mut t = m.target.json();
            t["why"] = json!(m.news.as_ref().and_then(|n| n.load.as_ref().err()));
            t
        }).collect();
        json!({ "t": "targets", "list": list }).to_string()
    }

    fn tell_machines(&self) {
        _ = self.bus.send(Event::All(self.machines_msg()));
        _ = self.bus.send(Event::Pc(self.targets_msg()));
    }

    /// Starts watching a computer, in place of the one with the same id.
    fn watch_machine(self: &Arc<Self>, target: machine::Target) {
        static RUN: AtomicU32 = AtomicU32::new(0);
        let run = RUN.fetch_add(1, Ordering::Relaxed);
        {
            let mut all = self.machines.lock().unwrap();
            let new = Machine { run, target: target.clone(), news: None };
            match all.iter_mut().find(|m| m.target.id == target.id) { Some(m) => *m = new, None => all.push(new) }
        }
        self.tell_machines();
        let app = Arc::downgrade(self);
        let (mut whole, mut parts) = (Health::default(), target.services.iter().map(|_| Health::default()).collect::<Vec<_>>());
        machine::watch(target.clone(), move |news| {
            let Some(app) = app.upgrade() else { return false };
            {
                let mut all = app.machines.lock().unwrap();
                let Some(m) = all.iter_mut().find(|m| m.run == run) else { return false };
                let same = m.news.as_ref() == Some(&news);
                m.news = Some(news.clone());
                drop(all);
                if !same { app.tell_machines(); }
            }
            if lan_ip().is_some() {
                if let Some(up) = whole.see(news.load.is_ok()) {
                    app.alert(target.name(), up, if up { "Đã kết nối lại" } else { "Mất kết nối" });
                }
                // When the whole computer is gone, one alert is enough.
                if news.load.is_ok() || news.services.contains(&true) {
                    for ((h, (name, _)), ok) in parts.iter_mut().zip(&target.services).zip(&news.services) {
                        if let Some(up) = h.see(*ok) { app.alert(&format!("{name} · {}", target.name()), up, if up { "Đã chạy lại" } else { "Không trả lời" }); }
                    }
                }
            }
            true
        });
    }

    fn save_machines(&self, change: impl FnOnce(&mut Vec<machine::Target>)) -> Result<(), String> {
        let mut all: Vec<_> = self.machines.lock().unwrap().iter().map(|m| m.target.clone()).collect();
        change(&mut all);
        save(&self.dir.join("machine.json"), &all.iter().map(machine::Target::json).collect())
    }

    fn add_machine(self: &Arc<Self>, link: &str, name: &str) -> Result<(), String> {
        let at = Place::machine(link)?;
        let name = win::one_line(name.trim(), 30);
        let name = {
            let all = self.machines.lock().unwrap();
            if all.len() > 12 { return Err("Tối đa 12 máy".into()); }
            if all.iter().any(|m| m.target.id != machine::HERE && m.target.at == at) { return Err("Máy này đã có".into()); }
            let free = |n: &str| all.iter().all(|m| m.target.name != n);
            if name.is_empty() { (1..).map(|i| format!("{} {i}", lang::t("Máy"))).find(|n| free(n)).unwrap_or_default() }
            else if free(&name) { name } else { return Err(format!("Đã có máy tên {name}")); }
        };
        let new = machine::Target { id: random_hex(), name, at, services: vec![] };
        self.save_machines(|all| all.push(new.clone()))?;
        self.watch_machine(new);
        Ok(())
    }

    fn remove_machine(&self, id: &str) -> Result<(), String> {
        if id == machine::HERE { return Err("Không bỏ được PC này".into()); }
        self.save_machines(|all| all.retain(|t| t.id != id))?;
        self.machines.lock().unwrap().retain(|m| m.target.id != id);
        self.tell_machines();
        Ok(())
    }

    /// Changes the services of one computer; the others are left alone.
    fn edit_machine(self: &Arc<Self>, id: &str, change: impl FnOnce(&mut machine::Target) -> Result<(), String>) -> Result<(), String> {
        let mut new = self.target(id)?;
        change(&mut new)?;
        self.save_machines(|all| for t in all { if t.id == id { *t = new.clone(); } })?;
        self.watch_machine(new);
        Ok(())
    }

    fn target(&self, id: &str) -> Result<machine::Target, String> {
        self.machines.lock().unwrap().iter().find(|m| m.target.id == id).map(|m| m.target.clone()).ok_or("Không tìm thấy máy này".into())
    }

    /// Tries a link before it is added, away from the server's only thread, and answers the PC with `checked`.
    fn check(self: &Arc<Self>, kind: &str, link: &str, id: &str) {
        if kind == "link" {
            let (app, parsed, link) = (self.clone(), Link::parse(link), link.to_owned());
            thread::spawn(move || app.checked("link", &link, parsed.and_then(|l| l.watch())));
            return;
        }
        let place = if kind == "service" { self.target(id).and_then(|t| Place::service(link, &t.at)) } else { Place::machine(link) };
        let (app, kind, link) = (self.clone(), kind.to_owned(), link.to_owned());
        thread::spawn(move || {
            let answer = place.and_then(|p| if kind == "service" { p.check_port() } else { p.check_load() });
            app.checked(&kind, &link, answer);
        });
    }

    fn checked(&self, kind: &str, what: &str, answer: Result<String, String>) {
        let ok = answer.is_ok();
        let text = answer.unwrap_or_else(|e| e);
        _ = self.bus.send(Event::Pc(json!({ "t": "checked", "kind": kind, "for": what, "ok": ok, "text": text }).to_string()));
    }

    fn gmail_msg(&self) -> String {
        let list: Vec<_> = self.gmail.lock().unwrap().iter()
            .map(|a| json!({ "user": a.user, "state": a.state, "why": a.why, "unread": a.unread })).collect();
        json!({ "t": "gmail", "accounts": list }).to_string()
    }

    fn tell_gmail(&self) {
        _ = self.bus.send(Event::All(self.mail_msg()));
        _ = self.bus.send(Event::Pc(self.gmail_msg()));
    }

    fn watch_gmail(self: &Arc<Self>, user: String, pass: String, new: bool) {
        static RUN: AtomicU32 = AtomicU32::new(0);
        let run = RUN.fetch_add(1, Ordering::Relaxed);
        {
            let mut all = self.gmail.lock().unwrap();
            let account = Account { run, user: user.clone(), state: "wait", ..Account::default() };
            match all.iter_mut().find(|a| a.user.eq_ignore_ascii_case(&user)) {
                Some(a) => *a = account,
                None => all.push(account),
            }
        }
        self.tell_gmail();
        let app = Arc::downgrade(self);
        let (u, p) = (user.clone(), pass.clone());
        mail::watch(user, pass, move |news| app.upgrade().is_some_and(|app| app.gmail_news(run, news, new.then_some((&u, &p)))));
    }

    fn gmail_news(&self, run: u32, news: mail::News, save: Option<(&String, &String)>) -> bool {
        let (mut banner, mut answer) = (None, None);
        {
            let mut all = self.gmail.lock().unwrap();
            let several = all.len() > 1;
            let Some(a) = all.iter_mut().find(|a| a.run == run) else { return false };
            match news {
                mail::News::LoggedIn => {
                    (a.state, a.why) = ("on", String::new());
                    answer = Some(Ok("Đã thêm".into()));
                    // Stored only once Gmail has accepted it.
                    if let Some(Err(e)) = save.map(|(u, p)| win::set_secret(&self.secret_name(u), u, p)) {
                        a.why = format!("Không lưu được mật khẩu, lần mở sau phải nhập lại: {e}");
                    }
                }
                mail::News::Inbox { unread, list, new } => {
                    if new == 0 && a.unread == unread && a.list == list { return true; }
                    let to = if several { a.user.as_str() } else { "" };
                    banner = list.first().filter(|_| new > 0)
                        .map(|m| json!({ "t": "notify", "from": m.from, "subject": m.subject, "more": new - 1, "to": to }).to_string());
                    (a.unread, a.list) = (unread, list);
                }
                mail::News::Offline(why) => {
                    answer = Some(Err("Chưa nối được tới Gmail, Deck sẽ tự thử lại".into()));
                    (a.state, a.why) = ("offline", why);
                }
                mail::News::Refused(why) => {
                    answer = Some(Err(format!("Gmail từ chối: {why}")));
                    (a.state, a.why) = ("refused", why);
                    // A new account is only kept once it works, unless it is a new password for one already here.
                    if save.is_some_and(|(u, _)| win::secrets(&self.secret_name(u)).is_empty()) { all.retain(|a| a.run != run); }
                }
            }
        }
        self.tell_gmail();
        if let (Some((user, _)), Some(answer)) = (save, answer) { self.checked("gmail", user, answer); }
        if let Some(b) = banner { _ = self.bus.send(Event::All(b)); }
        true
    }

    fn remove_gmail(&self, user: &str) -> Result<(), String> {
        {
            let mut all = self.gmail.lock().unwrap();
            win::forget_secret(&self.secret_name(user))?;
            all.retain(|a| !a.user.eq_ignore_ascii_case(user));
        }
        self.tell_gmail();
        Ok(())
    }

    fn add_gmail(self: &Arc<Self>, user: &str, pass: &str) -> Result<(), String> {
        let pass: String = pass.split_whitespace().collect();
        if !user.contains('@') || user.chars().any(|c| c.is_control() || c.is_whitespace()) {
            return Err("Địa chỉ Gmail chưa đúng".into());
        }
        if pass.len() != 16 || !pass.chars().all(|c| c.is_ascii_alphanumeric()) {
            return Err("Mật khẩu ứng dụng gồm đúng 16 chữ cái, không phải mật khẩu Gmail thường dùng".into());
        }
        self.watch_gmail(user.into(), pass, true);
        Ok(())
    }

    /// Runs beside everything else, so the mic button still answers while a macro waits.
    fn run_macro(self: &Arc<Self>, id: &str, steps: Vec<steps::Step>) -> Result<(), String> {
        if steps.is_empty() { return Err("Macro này chưa có bước nào".into()); }
        let mut running = self.running.lock().unwrap();
        if let Some((old, task)) = running.take() && !task.is_finished() {
            task.abort();
            if old == id { return Err("Đã dừng macro".into()); }
        }
        let app = self.clone();
        *running = Some((id.into(), tokio::spawn(async move {
            for step in steps {
                let done = match step {
                    steps::Step::Do(cmd) => app.act(cmd).await,
                    steps::Step::Wait(t) => { sleep(t).await; Ok(()) }
                    steps::Step::Open { app, name } => tokio::task::spawn_blocking(move || win::open_app(&app, &name)).await
                        .unwrap_or_else(|_| Err("Bước mở ứng dụng bị lỗi".into())),
                };
                if let Err(msg) = done {
                    _ = app.bus.send(Event::All(json!({ "t": "err", "msg": format!("Macro dừng: {msg}") }).to_string()));
                    return;
                }
                sleep(Duration::from_millis(120)).await; // apps drop keys that come back to back
            }
        })));
        Ok(())
    }

    async fn act(&self, cmd: win::Cmd) -> Result<(), String> {
        let (tx, rx) = oneshot::channel();
        let stopped = || "Phần điều khiển Windows đã dừng, hãy mở lại Deck".to_owned();
        self.win.send((cmd, tx)).map_err(|_| stopped())?;
        rx.await.map_err(|_| stopped())?
    }

    async fn handle(self: &Arc<Self>, pc: bool, m: &Value) -> Result<(), String> {
        let text = |k: &str| m[k].as_str().unwrap_or_default();
        match text("t") {
            "press" => {
                let item = self.item(text("id"))?;
                if item["type"] == "link" { return self.send_link(text("id"), &item); }
                match steps::parse(&item)? {
                    Some(steps) => self.run_macro(text("id"), steps),
                    None => self.act(Self::command(&item, text("cmd"))?).await,
                }
            }
            "vol" => {
                let v = m["v"].as_u64().filter(|v| *v <= 100).ok_or("Âm lượng không hợp lệ")?;
                self.act(win::Cmd::Volume(v as u8)).await
            }
            "layout" if pc => {
                check_layout(&m["pages"])?;
                self.set_layout(m["pages"].clone())
            }
            "import" if pc => {
                check_file(&m["file"])?;
                let mut pages = m["file"]["pages"].clone();
                if m["links"] != true { drop_links(&mut pages); }
                // "Undo" in the window forgets when it closes, so the layout being replaced is kept in a file too.
                save(&self.dir.join("layout-old.json"), &layout_file(&self.layout.lock().unwrap()))?;
                self.set_layout(pages)
            }
            "autostart" if pc => {
                win::set_autostart(m["on"] == true)?;
                _ = self.bus.send(Event::Pc(autostart_msg()));
                Ok(())
            }
            "lang" if pc => {
                let en = match text("v") { "en" => true, "vi" => false, _ => return Err("Lệnh không hợp lệ".into()) };
                lang::set(&self.dir, en)?;
                let mut pages = self.layout.lock().unwrap().clone();
                lang::rename(&mut pages, en);
                let kept = self.set_layout(pages);
                _ = self.ui.lock().unwrap().send_event(ui::Ask::Lang);
                _ = self.bus.send(Event::All(lang::msg()));
                kept
            }
            "revoke" if pc => self.edit_devices(|l| l.retain(|d| d.id != text("id"))),
            "gmail" if pc => self.add_gmail(text("user").trim(), text("pass")),
            "check" if pc && text("kind") == "layout" => { self.checked("layout", "", check_file(&m["file"]).map(|()| String::new())); Ok(()) }
            "check" if pc => { self.check(text("kind"), text("link"), text("id")); Ok(()) }
            "machine" if pc => self.add_machine(text("link"), text("name")),
            "machine_off" if pc => self.remove_machine(text("id")),
            "service" if pc => self.edit_machine(text("id"), |t| t.add(text("name"), Place::service(text("link"), &t.at)?)),
            "service_off" if pc => self.edit_machine(text("id"), |t| { t.services.retain(|s| s.1.to_string() != text("link")); Ok(()) }),
            "gmail_off" if pc => self.remove_gmail(text("user")),
            "notify" if pc => {
                _ = self.bus.send(Event::All(json!({ "t": "notify", "from": "Deck", "subject": lang::t("Thông báo thử"), "more": 0, "to": "" }).to_string()));
                Ok(())
            }
            _ => Err("Lệnh không hợp lệ".into()),
        }
    }
}

// ---------- http ----------

fn router(ctx: Ctx) -> Router {
    let mut r = Router::new()
        .route("/", get(|| page(include_str!("../web/index.html"))))
        .route("/index.html", get(|| page(include_str!("../web/index.html"))))
        .route("/style.css", get(|| file("text/css; charset=utf-8", include_str!("../web/style.css"))))
        .route("/deck.js", get(|| file("text/javascript; charset=utf-8", include_str!("../web/deck.js"))))
        .route("/lang.js", get(|| file("text/javascript; charset=utf-8", include_str!("../web/lang.js"))))
        .route("/awake.js", get(|| file("text/javascript; charset=utf-8", include_str!("../web/awake.js"))))
        .route("/ws", get(ws))
        .route("/pair", post(pair));
    if ctx.pc {
        r = r.route("/pc.html", get(|| page(include_str!("../web/pc.html"))))
            .route("/default.json", get(|| async { Json(lang::default_layout()) }))
            .route("/pair-code", post(pair_code))
            .route("/show", post(show))
            .route("/apps", get(apps))
            .route("/export", get(export))
            .route("/windows", get(|| async { Json(win::open_programs()) }));
    }
    r.layer(middleware::from_fn_with_state(ctx.clone(), guard)).with_state(ctx)
}

async fn page(body: &'static str) -> Response { file("text/html; charset=utf-8", lang::page(body)).await }
async fn file(kind: &'static str, body: impl IntoResponse) -> Response {
    ([(header::CONTENT_TYPE, kind), (header::CACHE_CONTROL, "no-cache")], body).into_response()
}

/// Any website open on this PC can reach localhost, so only our own pages may talk to us.
async fn guard(State(ctx): State<Ctx>, req: Request, next: Next) -> Response {
    if !from_us(req.headers(), &ctx.hosts) {
        return StatusCode::FORBIDDEN.into_response();
    }
    let mut res = next.run(req).await;
    res.headers_mut().insert(header::X_FRAME_OPTIONS, HeaderValue::from_static("DENY"));
    res
}

fn from_us(h: &HeaderMap, hosts: &[String]) -> bool {
    let get = |k| h.get(k).map(|v| v.to_str().unwrap_or("?"));
    let Some(host) = get(header::HOST) else { return false };
    hosts.iter().any(|x| x == host) && get(header::ORIGIN).is_none_or(|o| o.strip_prefix("http://") == Some(host))
}

/// `/export` is the whole layout, `/export?share` the copy for others. A real download, because the window only lets
/// pages of Deck itself load.
async fn export(State(ctx): State<Ctx>, uri: Uri) -> Response {
    let share = uri.query() == Some("share");
    let pages = ctx.app.layout.lock().unwrap().clone();
    let file = layout_file(&if share { shareable(&pages) } else { pages });
    let name = lang::t(if share { "attachment; filename=deck-chia-se.json" } else { "attachment; filename=deck-sao-luu.json" });
    ([(header::CONTENT_DISPOSITION, name), (header::CACHE_CONTROL, "no-store")], Json(file)).into_response()
}

async fn apps() -> Response {
    match tokio::task::spawn_blocking(win::apps).await {
        Ok(Ok(list)) => Json(list).into_response(),
        _ => (StatusCode::INTERNAL_SERVER_ERROR, "Không đọc được danh sách ứng dụng").into_response(),
    }
}

async fn show(State(ctx): State<Ctx>) -> StatusCode {
    _ = ctx.app.ui.lock().unwrap().send_event(ui::Ask::Show);
    StatusCode::NO_CONTENT
}

async fn pair_code(State(ctx): State<Ctx>) -> Response {
    let Some(ip) = *ctx.app.lan.lock().unwrap() else {
        return (StatusCode::SERVICE_UNAVAILABLE, "PC chưa vào mạng nhà. Nối mạng rồi thử lại.").into_response();
    };
    let code = random_hex();
    let url = format!("http://{ip}:{}/#pair={code}", port());
    let svg = qrcode::QrCode::new(&url).expect("short url").render::<qrcode::render::svg::Color>().min_dimensions(240, 240).build();
    *ctx.app.pair.lock().unwrap() = Some((code, Instant::now()));
    Json(json!({ "url": url, "svg": svg })).into_response()
}

async fn pair(State(ctx): State<Ctx>, Json(m): Json<Value>) -> Response {
    let ok = {
        let mut slot = ctx.app.pair.lock().unwrap();
        let ok = slot.as_ref().is_some_and(|(c, at)| at.elapsed() < PAIR_TTL && same(c, m["code"].as_str().unwrap_or_default()));
        if ok { *slot = None; }
        ok
    };
    if !ok {
        return (StatusCode::FORBIDDEN, "Mã QR đã dùng hoặc hết hạn").into_response();
    }
    let token = random_hex();
    let name = m["name"].as_str().unwrap_or("Deck").chars().take(40).collect();
    let device = Device { id: random_hex(), name, token: token.clone(), online: 0 };
    match ctx.app.edit_devices(|l| l.push(device)) {
        Ok(()) => Json(json!({ "token": token })).into_response(),
        Err(e) => (StatusCode::INTERNAL_SERVER_ERROR, e).into_response(),
    }
}

// ---------- live connection ----------

async fn ws(State(ctx): State<Ctx>, up: WebSocketUpgrade) -> Response {
    up.max_message_size(256 * 1024).on_upgrade(async move |mut sock| {
        if ctx.pc {
            _ = session(&mut sock, &ctx.app, None).await;
        } else if let Some(id) = login(&mut sock, &ctx.app).await {
            ctx.app.set_online(&id, 1);
            _ = session(&mut sock, &ctx.app, Some(&id)).await;
            ctx.app.set_online(&id, -1);
        } else {
            _ = say(&mut sock, json!({ "t": "denied" }).to_string()).await;
        }
    })
}

async fn login(sock: &mut WebSocket, app: &App) -> Option<String> {
    let Ok(Some(Ok(Message::Text(t)))) = timeout(Duration::from_secs(5), sock.recv()).await else { return None };
    app.device_of(serde_json::from_str::<Value>(&t).ok()?["token"].as_str()?)
}

async fn say(sock: &mut WebSocket, text: String) -> Option<()> {
    sock.send(Message::Text(text.into())).await.ok()
}

/// Ends with `None` when the connection is gone. `device` is `None` for this PC's own pages.
async fn session(sock: &mut WebSocket, app: &Arc<App>, device: Option<&str>) -> Option<()> {
    let pc = device.is_none();
    let mut bus = app.bus.subscribe();
    let mut seen = Instant::now();
    let mut fresh = true;
    loop {
        if fresh {
            say(sock, lang::msg()).await?; // first: a page in the other language loads itself again
            say(sock, app.layout_msg(pc)).await?;
            let live = *app.live.lock().unwrap();
            say(sock, live_msg(live)).await?;
            say(sock, app.mail_msg()).await?;
            say(sock, app.machines_msg()).await?;
            say(sock, app.links_msg()).await?;
            say(sock, app.auto_msg()).await?;
            if pc {
                say(sock, app.devices_msg()).await?;
                say(sock, autostart_msg()).await?;
                say(sock, app.gmail_msg()).await?;
                say(sock, app.targets_msg()).await?;
            }
            fresh = false;
        }
        // Decks ping every 2 s; a silent one has gone to sleep or out of range.
        let silent = sleep_until((seen + Duration::from_secs(10)).into());
        tokio::select! {
            m = sock.recv() => {
                seen = Instant::now();
                let Message::Text(t) = m?.ok()? else { continue };
                if device.is_some_and(|id| !app.paired(id)) {
                    return say(sock, json!({ "t": "denied" }).to_string()).await;
                }
                let Ok(v) = serde_json::from_str::<Value>(&t) else { continue };
                if v["t"] == "ping" {
                    say(sock, json!({ "t": "pong", "at": v["at"] }).to_string()).await?;
                } else if let Err(msg) = app.handle(pc, &v).await {
                    say(sock, json!({ "t": "err", "msg": msg }).to_string()).await?;
                    if v["t"] == "layout" { say(sock, app.layout_msg(pc)).await?; }
                }
            }
            e = bus.recv() => {
                if device.is_some_and(|id| !app.paired(id)) {
                    return say(sock, json!({ "t": "denied" }).to_string()).await;
                }
                match e {
                    Ok(Event::All(t)) => say(sock, t).await?,
                    Ok(Event::Layout) => say(sock, app.layout_msg(pc)).await?,
                    Ok(Event::Pc(t)) => if pc { say(sock, t).await? },
                    Err(broadcast::error::RecvError::Lagged(_)) => fresh = true,
                    Err(broadcast::error::RecvError::Closed) => return None,
                }
            }
            () = silent, if !pc => return None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_page_follows_its_program() {
        let mut f = Follow::default();
        let mut see = |p: Option<&str>| f.see(p.map(str::to_owned));
        assert!(!see(None));
        assert!(see(Some("game")) && !see(Some("game")), "opens at once, once");
        assert!(!see(None) && !see(None) && !see(None) && !see(Some("game")), "a short Alt+Tab changes nothing");
        assert!(see(Some("work")), "straight to another page");
        assert!(!see(None) && !see(None) && !see(None) && see(None) && !see(None), "closes a second later, once");
    }

    #[test]
    fn default_layout_is_valid_and_bad_ones_are_refused() {
        let good: Value = lang::default_layout();
        assert_eq!(check_layout(&good), Ok(()));
        assert_eq!(good.as_object().unwrap().keys().next().unwrap(), "home", "page order must survive");
        let mut bad = good.clone();
        bad["home"]["items"][3]["hotkey"] = "Ctrl + Nope".into();
        assert!(check_layout(&bad).is_err());
        let mut bad = good.clone();
        bad["home"]["items"][0]["w"] = 9.into();
        assert!(check_layout(&bad).is_err());
        assert!(check_layout(&json!({})).is_err());
    }

    #[test]
    fn what_a_button_does() {
        let does = |item: Value, cmd| App::command(&item, cmd);
        assert_eq!(does(json!({ "type": "mic" }), ""), Ok(win::Cmd::ToggleMic));
        assert_eq!(does(json!({ "type": "key", "hotkey": "Win + L" }), ""), Ok(win::Cmd::Lock));
        let music: HashSet<String> = ["next", "prev", "toggle"].map(|c| format!("{:?}", does(json!({ "type": "media" }), c).unwrap())).into();
        assert_eq!(music.len(), 3, "each its own key");
        for (item, cmd) in [(json!({ "type": "media" }), "stop"), (json!({ "type": "key" }), ""), (json!({ "type": "mail" }), ""), (json!({}), "next")] {
            assert!(does(item.clone(), cmd).is_err(), "{item}");
        }
    }

    #[test]
    fn a_layout_deck_cannot_use_is_kept() {
        let dir = env::temp_dir().join(format!("deck-test-load-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let (path, bad) = (dir.join("layout.json"), dir.join("layout.bad"));
        let good = lang::default_layout();
        let mut newer = good.clone();
        newer["home"]["items"][3]["hotkey"] = "Ctrl + FutureKey".into();
        for text in [newer.to_string().into_bytes(), b"{ cut off".to_vec(), b"{\"home\":\"\xff\"}".to_vec()] {
            fs::write(&path, &text).unwrap();
            assert_eq!(load_if(&path, check_layout), None);
            assert!(!path.exists() && fs::read(&bad).unwrap() == text, "set aside whole");
        }
        save(&path, &good).unwrap();
        assert_eq!(load_if(&path, check_layout), Some(good));
        assert_eq!(load(&dir.join("none.json")), None);
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn layout_files() {
        let good: Value = lang::default_layout();
        let ok = |p: &Value| check_file(&layout_file(p));
        assert_eq!(ok(&good), Ok(()));
        assert!(check_file(&good).is_err() && check_file(&json!([])).is_err());
        let folder = good["home"]["items"].as_array().unwrap().iter().position(|i| i["type"] == "folder").unwrap();
        let to = good["home"]["items"][folder]["page"].clone();
        let with = |f: &dyn Fn(&mut Value)| { let mut p = good.clone(); f(&mut p); p };
        for (why, p) in [
            ("a type no deck can draw", with(&|p| p["home"]["items"][0]["type"] = "constructor".into())),
            ("two buttons with one id", with(&|p| p["home"]["items"][0]["id"] = p["home"]["items"][1]["id"].clone())),
            ("a folder to nowhere", with(&|p| p["home"]["items"][folder]["page"] = "gone".into())),
            ("a folder to home", with(&|p| p["home"]["items"][folder]["page"] = "home".into())),
            ("a loop beside the tree", with(&|p| p["x"] = json!({ "name": "x", "items": [{ "id": "y", "type": "folder", "label": "", "w": 1, "h": 1, "page": "x" }] }))),
            ("two folders to one page", with(&|p| p[to.as_str().unwrap()]["items"][0] = json!({ "id": "y", "type": "folder", "label": "", "w": 1, "h": 1, "page": to }))),
            ("a page that overflows", with(&|p| for i in p["home"]["items"].as_array_mut().unwrap() { i["w"] = 2.into(); i["h"] = 2.into(); })),
            ("a cell outside the grid", with(&|p| p["home"]["items"][0]["l"] = json!([0, 99]))),
        ] { assert!(ok(&p).is_err(), "{why}"); }

        let mine = with(&|p| {
            p["home"]["items"][0] = json!({ "id": "a", "type": "link", "label": "Web", "w": 1, "h": 1, "link": "http://SECRET/", "send": { "link": "http://SECRET/", "method": "POST" } });
            p["home"]["items"][1] = json!({ "id": "b", "type": "mini", "label": "Mini", "w": 1, "h": 1, "machine": "SECRET" });
            p["home"]["items"][2] = json!({ "id": "c", "type": "key", "label": "Go", "w": 1, "h": 1, "steps": [{ "do": "key", "v": "Ctrl + F1" }, { "do": "text", "v": "SECRET" }, { "do": "app", "name": "X", "v": "C:\\Users\\SECRET\\x.exe" }] });
        });
        let shared = shareable(&mine);
        assert!(!shared.to_string().contains("SECRET") && shared.to_string().contains("Ctrl + F1"), "{shared}");
        assert_eq!(ok(&shared), Ok(()), "what is shared can be opened");
    }

    #[test]
    fn only_our_own_pages_get_in() {
        let hosts = ["localhost:8787".to_owned()];
        let check = |pairs: &[(&'static str, &'static str)]| {
            let h = pairs.iter().map(|(k, v)| (k.parse().unwrap(), HeaderValue::from_static(v))).collect();
            from_us(&h, &hosts)
        };
        assert!(check(&[("host", "localhost:8787")]));
        assert!(check(&[("host", "localhost:8787"), ("origin", "http://localhost:8787")]));
        assert!(!check(&[("host", "localhost:8787"), ("origin", "https://evil.example")]));
        assert!(!check(&[("host", "localhost:8787"), ("origin", "null")]));
        assert!(!check(&[("host", "evil.example"), ("origin", "http://evil.example")]), "DNS rebinding");
        assert!(!check(&[]));
    }
}
