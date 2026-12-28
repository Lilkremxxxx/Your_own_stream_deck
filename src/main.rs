//! Deck: phones and tablets on the home network press buttons, this PC acts on them.
mod win;

use std::{
    env, fs,
    net::{IpAddr, Ipv4Addr, UdpSocket},
    path::{Path, PathBuf},
    sync::{Arc, Mutex, mpsc},
    time::{Duration, Instant},
};

use axum::{
    Json, Router,
    extract::{Request, State, WebSocketUpgrade, ws::{Message, WebSocket}},
    http::{HeaderMap, HeaderValue, StatusCode, header},
    middleware::{self, Next},
    response::{IntoResponse, Response},
    routing::{get, post},
    serve::ListenerExt,
};
use serde_json::{Value, json};
use tokio::{net::TcpListener, sync::{broadcast, oneshot}, time::{sleep_until, timeout}};

const PORT: u16 = 8787;
const PAIR_TTL: Duration = Duration::from_secs(300);
const DEFAULT_LAYOUT: &str = include_str!("../web/default.json");

struct Device { id: String, name: String, token: String, online: u32 }

#[derive(Clone)]
enum Event { All(String), Pc(String) }

struct App {
    dir: PathBuf,
    lan: Option<IpAddr>,
    layout: Mutex<Value>,
    devices: Mutex<Vec<Device>>,
    pair: Mutex<Option<(String, Instant)>>,
    live: Mutex<win::State>,
    bus: broadcast::Sender<Event>,
    win: mpsc::Sender<win::Request>,
}

/// `pc` is set by which listener accepted the connection, so a device on the network cannot claim it.
#[derive(Clone)]
struct Ctx { app: Arc<App>, pc: bool, hosts: Arc<[String]> }

#[tokio::main(flavor = "current_thread")]
async fn main() {
    let dir = env::var_os("DECK_DIR").map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(env::var_os("APPDATA").expect("APPDATA")).join("Deck"));
    fs::create_dir_all(&dir).expect("create data folder");

    // Claim the PC port first, so a second copy exits before it touches anything.
    let pc = match TcpListener::bind((Ipv4Addr::LOCALHOST, PORT)).await {
        Ok(l) => l,
        Err(e) => return eprintln!("Không mở được cổng {PORT}, có thể Deck đang chạy rồi: {e}"),
    };
    // Only the home network address: a VPN shared with strangers must not reach this.
    // shortcut: the address is read once, restart after changing networks.
    let lan = match lan_ip() {
        Some(ip) => TcpListener::bind((ip, PORT)).await.map(|l| (ip, l))
            .inspect_err(|e| eprintln!("Không mở được {ip}:{PORT}: {e}")).ok(),
        None => None,
    };

    let layout = load(&dir.join("layout.json")).filter(|v| check_layout(v).is_ok())
        .unwrap_or_else(|| serde_json::from_str(DEFAULT_LAYOUT).expect("default layout"));
    let devices = load(&dir.join("devices.json")).map(|v| read_devices(&v)).unwrap_or_default();
    let (bus, _) = broadcast::channel(64);
    let app = Arc::new_cyclic(|weak: &std::sync::Weak<App>| {
        let weak = weak.clone();
        App {
            dir, layout: Mutex::new(layout), devices: Mutex::new(devices), bus,
            lan: lan.as_ref().map(|(ip, _)| *ip),
            pair: Mutex::default(), live: Mutex::default(),
            win: win::start(move |s| if let Some(app) = weak.upgrade() {
                *app.live.lock().unwrap() = s;
                _ = app.bus.send(Event::All(live_msg(s)));
            }),
        }
    });

    println!("Deck đang chạy. Mở trên PC này: http://localhost:{PORT}/pc.html");
    let pc_hosts = [format!("localhost:{PORT}"), format!("127.0.0.1:{PORT}")];
    let pc = axum::serve(nodelay(pc), router(Ctx { app: app.clone(), pc: true, hosts: Arc::new(pc_hosts) }));
    if let Some((ip, l)) = lan {
        println!("iPad, iPhone, Android vào qua http://{ip}:{PORT} sau khi quét mã QR.");
        let lan = axum::serve(nodelay(l), router(Ctx { app, pc: false, hosts: Arc::new([format!("{ip}:{PORT}")]) }));
        _ = tokio::join!(pc.into_future(), lan.into_future());
    } else {
        println!("Chưa thấy mạng nhà nên thiết bị khác chưa vào được. Nối mạng rồi mở lại Deck.");
        _ = pc.await;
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
fn load(path: &Path) -> Option<Value> {
    let text = fs::read_to_string(path).ok()?;
    serde_json::from_str(&text).inspect_err(|e| {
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
    for page in pages.values() {
        page["name"].as_str().ok_or_else(bad)?;
        for it in page["items"].as_array().filter(|i| i.len() <= 24).ok_or_else(bad)? {
            let size = |k: &str| it[k].as_u64().is_some_and(|n| (1..=2).contains(&n));
            if !(it["id"].is_string() && it["type"].is_string() && it["label"].is_string() && size("w") && size("h")) {
                return Err(bad());
            }
            let hotkey = it["hotkey"].as_str().unwrap_or_default();
            if !hotkey.is_empty() && win::hotkey(hotkey).is_none() {
                return Err(format!("Không hỗ trợ phím tắt {hotkey}"));
            }
        }
    }
    Ok(())
}

// ---------- app ----------

fn live_msg(s: win::State) -> String {
    json!({ "t": "live", "muted": s.muted, "vol": s.vol, "playing": s.playing }).to_string()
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

    fn layout_msg(&self) -> String {
        json!({ "t": "layout", "pages": *self.layout.lock().unwrap() }).to_string()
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
    fn command(&self, id: &str, cmd: &str) -> Result<win::Cmd, String> {
        let layout = self.layout.lock().unwrap();
        let item = layout.as_object().into_iter().flat_map(|p| p.values())
            .filter_map(|p| p["items"].as_array()).flatten()
            .find(|i| i["id"] == id).ok_or("Nút này không còn nữa")?;
        match item["type"].as_str() {
            Some("mic") => Ok(win::Cmd::ToggleMic),
            Some("media") => win::media(cmd).ok_or("Lệnh nhạc không hợp lệ".into()),
            Some("key") => win::hotkey(item["hotkey"].as_str().unwrap_or_default()).ok_or("Nút này chưa gán phím tắt".into()),
            _ => Err("Nút này không có lệnh".into()),
        }
    }

    async fn act(&self, cmd: win::Cmd) -> Result<(), String> {
        let (tx, rx) = oneshot::channel();
        let stopped = || "Phần điều khiển Windows đã dừng, hãy mở lại Deck".to_owned();
        self.win.send((cmd, tx)).map_err(|_| stopped())?;
        rx.await.map_err(|_| stopped())?
    }

    async fn handle(&self, pc: bool, m: &Value) -> Result<(), String> {
        let text = |k: &str| m[k].as_str().unwrap_or_default();
        match text("t") {
            "press" => self.act(self.command(text("id"), text("cmd"))?).await,
            "vol" => {
                let v = m["v"].as_u64().filter(|v| *v <= 100).ok_or("Âm lượng không hợp lệ")?;
                self.act(win::Cmd::Volume(v as u8)).await
            }
            "layout" if pc => {
                check_layout(&m["pages"]).and_then(|()| save(&self.dir.join("layout.json"), &m["pages"]))?;
                *self.layout.lock().unwrap() = m["pages"].clone();
                _ = self.bus.send(Event::All(self.layout_msg()));
                Ok(())
            }
            "revoke" if pc => self.edit_devices(|l| l.retain(|d| d.id != text("id"))),
            "notify" if pc => {
                _ = self.bus.send(Event::All(json!({ "t": "notify" }).to_string()));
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
        .route("/ws", get(ws))
        .route("/pair", post(pair));
    if ctx.pc {
        r = r.route("/pc.html", get(|| page(include_str!("../web/pc.html"))))
            .route("/default.json", get(|| file("application/json", DEFAULT_LAYOUT)))
            .route("/pair-code", post(pair_code));
    }
    r.layer(middleware::from_fn_with_state(ctx.clone(), guard)).with_state(ctx)
}

async fn page(body: &'static str) -> Response { file("text/html; charset=utf-8", body).await }
async fn file(kind: &'static str, body: &'static str) -> Response {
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

async fn pair_code(State(ctx): State<Ctx>) -> Response {
    let Some(ip) = ctx.app.lan else {
        return (StatusCode::SERVICE_UNAVAILABLE, "PC chưa vào mạng nhà. Nối mạng rồi mở lại Deck.").into_response();
    };
    let code = random_hex();
    let url = format!("http://{ip}:{PORT}/#pair={code}");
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
    let name = m["name"].as_str().unwrap_or("Thiết bị").chars().take(40).collect();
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
async fn session(sock: &mut WebSocket, app: &App, device: Option<&str>) -> Option<()> {
    let pc = device.is_none();
    let mut bus = app.bus.subscribe();
    let mut seen = Instant::now();
    let mut fresh = true;
    loop {
        if fresh {
            say(sock, app.layout_msg()).await?;
            let live = *app.live.lock().unwrap();
            say(sock, live_msg(live)).await?;
            if pc { say(sock, app.devices_msg()).await?; }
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
                    if v["t"] == "layout" { say(sock, app.layout_msg()).await?; }
                }
            }
            e = bus.recv() => {
                if device.is_some_and(|id| !app.paired(id)) {
                    return say(sock, json!({ "t": "denied" }).to_string()).await;
                }
                match e {
                    Ok(Event::All(t)) => say(sock, t).await?,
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
    fn default_layout_is_valid_and_bad_ones_are_refused() {
        let good: Value = serde_json::from_str(DEFAULT_LAYOUT).unwrap();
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
