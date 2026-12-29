//! Watches computers: this one through Windows, others through Glances' web server (v5 or v4), and their services by opening
//! the ports.
use std::{
    io::{ErrorKind, Read, Write},
    net::{SocketAddr, TcpStream, ToSocketAddrs},
    thread,
    time::{Duration, Instant},
};

use serde_json::{Value, json};

use crate::win::{self, one_line};

const EVERY: Duration = Duration::from_secs(3);
pub const PATIENCE: Duration = Duration::from_secs(4);
const MAX_REPLY: usize = 256 * 1024;

const GLANCES: u16 = 61208;
const MAX_SERVICES: usize = 12;

/// Somewhere to connect to.
#[derive(Clone, Debug, PartialEq)]
pub struct Place { host: String, port: u16 }

#[derive(Clone, Debug, PartialEq)]
pub struct Target { pub id: String, pub name: String, pub at: Place, pub services: Vec<(String, Place)> }

/// The id of the PC that Deck runs on. It is always in the list.
pub const HERE: &str = "pc";

#[derive(Clone, Debug, PartialEq, Default)]
pub struct Load { pub cpu: f64, pub ram: f64, pub swap: f64 }

/// `services` follows the order in the target; true means the port answered.
#[derive(Clone, Debug, PartialEq)]
pub struct News { pub load: Result<Load, String>, pub services: Vec<bool> }

impl std::fmt::Display for Place {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        if self.host.contains(':') { write!(f, "[{}]:{}", self.host, self.port) } else { write!(f, "{}:{}", self.host, self.port) }
    }
}

impl Place {
    /// A computer running Glances: `100.64.0.9`, `mini:61208` or the whole link from a browser.
    pub fn machine(link: &str) -> Result<Self, String> { Self::parse(link, |_| GLANCES) }

    /// A service: a link, or just a port on the watched computer.
    pub fn service(link: &str, machine: &Self) -> Result<Self, String> {
        match link.trim().parse() {
            Ok(port) if port > 0 => Ok(Self { host: machine.host.clone(), port }),
            _ => Self::web(link),
        }
    }

    pub fn web(link: &str) -> Result<Self, String> { Self::parse(link, |https| if https { 443 } else { 80 }) }

    pub fn host(&self) -> &str { &self.host }

    /// For the Host header, where the usual port is left out.
    pub fn header(&self, usual: u16) -> String {
        let s = self.to_string();
        if self.port == usual { s.trim_end_matches(&format!(":{usual}")).to_owned() } else { s }
    }

    fn parse(link: &str, usual: impl Fn(bool) -> u16) -> Result<Self, String> {
        let link = link.trim();
        let (scheme, rest) = link.split_once("://").unwrap_or(("http", link));
        let place = rest.split(['/', '?', '#']).next().unwrap_or("");
        let (host, port) = match place.strip_prefix('[').and_then(|p| p.split_once(']')) {
            Some((host, port)) => (host, port.strip_prefix(':')),
            // More than one colon without brackets is an IPv6 address on its own.
            None => place.split_once(':').filter(|(_, p)| !p.contains(':')).map_or((place, None), |(h, p)| (h, Some(p))),
        };
        let port = port.map_or(Some(usual(scheme.eq_ignore_ascii_case("https"))), |p| p.parse().ok().filter(|p| *p > 0));
        match port {
            Some(port) if !host.is_empty() && host.len() <= 253 && host.chars().all(|c| c.is_ascii_alphanumeric() || ".-:".contains(c)) => Ok(Self { host: host.into(), port }),
            _ => Err("Link chưa đúng. Ví dụ: 100.64.0.9 hoặc http://100.64.0.9:61208".into()),
        }
    }

    /// What "Kiểm tra" says about a computer.
    pub fn check_load(&self) -> Result<String, String> {
        load(self).map(|l| format!("Kết nối tốt. CPU {}%, RAM {}%", l.cpu, l.ram))
    }

    pub fn check_port(&self) -> Result<String, String> {
        connect(self).map(|_| format!("{self} có trả lời")).map_err(|_| format!("{self} không trả lời"))
    }
}

impl Target {
    pub fn from_json(v: &Value) -> Option<Self> {
        let (id, name) = (v["id"].as_str()?.to_owned(), v["name"].as_str()?.to_owned());
        let at = Place::machine(v["link"].as_str()?).ok()?;
        let services = v["services"].as_array()?.iter()
            .filter_map(|s| Some((s["name"].as_str()?.to_owned(), Place::service(s["link"].as_str()?, &at).ok()?))).collect();
        Some(Self { id, name, at, services })
    }

    pub fn json(&self) -> Value {
        let services: Vec<_> = self.services.iter().map(|(name, at)| json!({ "name": name, "link": at.to_string() })).collect();
        json!({ "id": self.id, "name": self.name, "link": self.at.to_string(), "services": services })
    }

    pub fn here() -> Self {
        Self { id: HERE.into(), name: "PC này".into(), at: Place::machine("127.0.0.1").expect("loopback"), services: vec![] }
    }

    /// The PC's own entry has no name of its own, so it follows the language.
    pub fn name(&self) -> &str { if self.id == HERE { crate::lang::t("PC này") } else { &self.name } }

    pub fn add(&mut self, name: &str, at: Place) -> Result<(), String> {
        if self.services.iter().any(|s| s.1 == at) { return Err("Dịch vụ này đã có".into()); }
        if self.services.len() >= MAX_SERVICES { return Err(format!("Tối đa {MAX_SERVICES} dịch vụ")); }
        let name = one_line(name.trim(), 30);
        self.services.push((if name.is_empty() { at.to_string() } else { name }, at));
        Ok(())
    }
}

/// Runs until `tell` returns false.
pub fn watch(target: Target, mut tell: impl FnMut(News) -> bool + Send + 'static) {
    let mut cpu = win::Cpu::default();
    thread::spawn(move || loop {
        let start = Instant::now();
        let news = thread::scope(|s| {
            let up: Vec<_> = target.services.iter().map(|(_, at)| s.spawn(|| connect(at).is_ok())).collect();
            let load = if target.id == HERE { win::load(&mut cpu) } else { load(&target.at) };
            News { load, services: up.into_iter().map(|t| t.join().unwrap_or(false)).collect() }
        });
        if !tell(news) { return; }
        thread::sleep(EVERY.saturating_sub(start.elapsed()).max(Duration::from_secs(1)));
    });
}

pub fn connect(at: &Place) -> std::io::Result<TcpStream> {
    let all: Vec<SocketAddr> = (at.host.as_str(), at.port).to_socket_addrs()?.take(2).collect();
    let mut last = ErrorKind::AddrNotAvailable.into();
    for a in all {
        match TcpStream::connect_timeout(&a, PATIENCE) { Ok(s) => return Ok(s), Err(e) => last = e }
    }
    Err(last)
}

fn load(t: &Place) -> Result<Load, String> {
    let get = |api| ask(t, &format!("/api/{api}/quicklook")).map_err(|e| match e.kind() {
        ErrorKind::ConnectionRefused => format!("Máy này đang bật nhưng Glances không chạy ở cổng {}", t.port),
        ErrorKind::TimedOut | ErrorKind::WouldBlock => "Không thấy máy này trả lời. Kiểm tra Tailscale ở cả hai máy.".into(),
        _ => format!("Không nối được: {e}"),
    });
    let mut reply = get(5)?;
    if status(&reply) == 404 { reply = get(4)?; }
    read_load(&reply)
}

/// HTTP/1.0, so the reply is never chunked and ends when the other side hangs up.
fn ask(t: &Place, path: &str) -> std::io::Result<Vec<u8>> {
    let until = Instant::now() + PATIENCE;
    let mut s = connect(t)?;
    s.set_write_timeout(Some(PATIENCE))?;
    write!(s, "GET {path} HTTP/1.0\r\nHost: {t}\r\nAccept: application/json\r\nConnection: close\r\n\r\n")?;
    let (mut all, mut part) = (vec![], [0; 4096]);
    loop {
        let left = until.checked_duration_since(Instant::now()).filter(|d| !d.is_zero()).ok_or(ErrorKind::TimedOut)?;
        s.set_read_timeout(Some(left))?;
        match s.read(&mut part)? { 0 => return Ok(all), n => all.extend_from_slice(&part[..n]) }
        if all.len() > MAX_REPLY { return Err(std::io::Error::other("trả lời quá dài")); }
    }
}

fn status(reply: &[u8]) -> u16 {
    reply.get(9..12).filter(|_| reply.starts_with(b"HTTP/1.")).and_then(|s| std::str::from_utf8(s).ok()?.parse().ok()).unwrap_or(0)
}

fn read_load(reply: &[u8]) -> Result<Load, String> {
    match status(reply) {
        200 => {}
        401 => return Err("Glances trên máy này đặt mật khẩu, Deck chưa hỗ trợ".into()),
        _ => return Err("Cổng này không phải Glances".into()),
    }
    let body = reply.windows(4).position(|w| w == b"\r\n\r\n").map_or(&[][..], |i| &reply[i + 4..]);
    let v: Value = serde_json::from_slice(body).map_err(|_| "Glances trả lời không đọc được")?;
    // Glances leaves a value out, or null, until its first measurement; a machine without swap may never have one.
    let part = |k: &str| v[k].as_f64().map(|n| n.clamp(0.0, 100.0).round());
    let (Some(cpu), Some(ram)) = (part("cpu"), part("mem")) else { return Err("Glances chưa có số liệu".into()) };
    Ok(Load { cpu, ram, swap: part("swap").unwrap_or(0.0) })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn links() {
        let m = |s: &str| Place::machine(s).map(|p| p.to_string());
        for (link, want) in [(" 100.64.0.9 ", "100.64.0.9:61208"), ("http://mini:1234/api/4?x#y", "mini:1234"), ("mini.tail1.ts.net", "mini.tail1.ts.net:61208"), ("fd7a::1", "[fd7a::1]:61208"), ("http://[fd7a::1]:80/", "[fd7a::1]:80")] {
            assert_eq!(m(link).as_deref(), Ok(want));
        }
        for bad in ["", "http://", "a b", "a\r\nX: y", "a:0", "a:70000", "a:", "me@host", "[::1"] { assert!(m(bad).is_err(), "{bad:?}"); }

        let at = Place::machine("mini").unwrap();
        let s = |s: &str| Place::service(s, &at).map(|p| p.to_string());
        assert_eq!([s("3000"), s("https://example.com/x"), s("http://example.com"), s("other:81")].map(Result::unwrap), ["mini:3000", "example.com:443", "example.com:80", "other:81"]);
        let mut t = Target { id: "a".into(), name: "Mini".into(), at: at.clone(), services: vec![] };
        t.add(" Web\n", Place::service("80", &at).unwrap()).unwrap();
        assert!(t.add("again", Place::service("mini:80", &at).unwrap()).is_err());
        assert_eq!(Target::from_json(&t.json()), Some(t));
    }

    #[test]
    fn this_pc() {
        let l = win::load(&mut win::Cpu::default()).unwrap();
        assert!([l.cpu, l.ram, l.swap].iter().all(|n| (0.0..=100.0).contains(n)) && l.ram > 0.0, "{l:?}");
    }

    #[test]
    fn replies() {
        let r = |s: &str| read_load(s.as_bytes());
        assert_eq!(r("HTTP/1.1 200 OK\r\nA: b\r\n\r\n{\"cpu\":6.2,\"mem\":55.9,\"swap\":null}"), Ok(Load { cpu: 6.0, ram: 56.0, swap: 0.0 }));
        for bad in ["", "HTTP/1.1 401 X\r\n\r\n", "HTTP/1.1 200 OK\r\n\r\n<html>", "HTTP/1.1 200 OK\r\n\r\n{}", "SSH-2.0-OpenSSH"] { assert!(r(bad).is_err(), "{bad}"); }
    }
}
