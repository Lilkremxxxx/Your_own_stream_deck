//! Watches one other computer: its load through Glances' web server (v5 or v4), its services by opening their ports.
use std::{
    io::{ErrorKind, Read, Write},
    net::{SocketAddr, TcpStream, ToSocketAddrs},
    thread,
    time::{Duration, Instant},
};

use serde_json::{Value, json};

use crate::win::one_line;

const EVERY: Duration = Duration::from_secs(3);
const PATIENCE: Duration = Duration::from_secs(4);
const MAX_REPLY: usize = 256 * 1024;

#[derive(Clone, Debug, PartialEq)]
pub struct Target { pub host: String, pub port: u16, pub services: Vec<(String, u16)> }

#[derive(Clone, Debug, PartialEq, Default)]
pub struct Load { pub cpu: f64, pub ram: f64, pub swap: f64 }

/// `services` follows the order in the target; true means the port answered.
#[derive(Clone, Debug, PartialEq)]
pub struct News { pub load: Result<Load, String>, pub services: Vec<bool> }

impl Target {
    /// `{host, port, services: "Web:80, 3000"}` as typed on the PC, and as kept on disk.
    pub fn parse(v: &Value) -> Result<Self, String> {
        let host = v["host"].as_str().unwrap_or("").trim().trim_matches(['[', ']']);
        if host.is_empty() || host.len() > 253 || !host.chars().all(|c| c.is_ascii_alphanumeric() || ".-:".contains(c)) {
            return Err("Địa chỉ chưa đúng. Nhập IP hoặc tên máy trong Tailscale, không kèm http://".into());
        }
        let port = |s: &str| s.trim().parse().ok().filter(|p| *p > 0).ok_or(format!("Cổng \"{}\" chưa đúng", one_line(s, 20)));
        let services = v["services"].as_str().unwrap_or("").split(',').filter(|s| !s.trim().is_empty()).map(|s| {
            let (name, p) = s.rsplit_once(':').unwrap_or(("", s));
            let p = port(p)?;
            let name = one_line(name.trim(), 30);
            Ok((if name.is_empty() { format!("Cổng {p}") } else { name }, p))
        }).collect::<Result<Vec<_>, String>>()?;
        if services.len() > 12 { return Err("Tối đa 12 dịch vụ".into()); }
        Ok(Self { host: host.into(), port: port(v["port"].as_str().unwrap_or(""))?, services })
    }

    pub fn json(&self) -> Value {
        let services: Vec<_> = self.services.iter().map(|(n, p)| format!("{n}:{p}")).collect();
        json!({ "host": self.host, "port": self.port.to_string(), "services": services.join(", ") })
    }
}

/// Runs until `tell` returns false.
pub fn watch(target: Target, tell: impl Fn(News) -> bool + Send + 'static) {
    thread::spawn(move || loop {
        let start = Instant::now();
        let news = thread::scope(|s| {
            let up: Vec<_> = target.services.iter().map(|(_, p)| s.spawn(|| connect(&target.host, *p).is_ok())).collect();
            News { load: load(&target), services: up.into_iter().map(|t| t.join().unwrap_or(false)).collect() }
        });
        if !tell(news) { return; }
        thread::sleep(EVERY.saturating_sub(start.elapsed()).max(Duration::from_secs(1)));
    });
}

fn connect(host: &str, port: u16) -> std::io::Result<TcpStream> {
    let all: Vec<SocketAddr> = (host, port).to_socket_addrs()?.take(2).collect();
    let mut last = ErrorKind::AddrNotAvailable.into();
    for a in all {
        match TcpStream::connect_timeout(&a, PATIENCE) { Ok(s) => return Ok(s), Err(e) => last = e }
    }
    Err(last)
}

fn load(t: &Target) -> Result<Load, String> {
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
fn ask(t: &Target, path: &str) -> std::io::Result<Vec<u8>> {
    let until = Instant::now() + PATIENCE;
    let mut s = connect(&t.host, t.port)?;
    s.set_write_timeout(Some(PATIENCE))?;
    let host = if t.host.contains(':') { format!("[{}]", t.host) } else { t.host.clone() };
    write!(s, "GET {path} HTTP/1.0\r\nHost: {host}:{}\r\nAccept: application/json\r\nConnection: close\r\n\r\n", t.port)?;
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
    fn addresses() {
        let t = |host: &str, port: &str, services: &str| Target::parse(&json!({ "host": host, "port": port, "services": services }));
        let ok = t(" 100.64.0.9 ", "61208", "Web:80, 3000,").unwrap();
        assert_eq!(ok, Target { host: "100.64.0.9".into(), port: 61208, services: vec![("Web".into(), 80), ("Cổng 3000".into(), 3000)] });
        assert_eq!(Target::parse(&ok.json()), Ok(ok));
        assert_eq!(t("[fd7a::1]", "1", "").unwrap().host, "fd7a::1");
        for (h, p, s) in [("", "1", ""), ("http://a", "1", ""), ("a\r\nX: y", "1", ""), ("a", "0", ""), ("a", "70000", ""), ("a", "", ""), ("a", "1", "Web"), ("a", "1", "Web:x")] {
            assert!(t(h, p, s).is_err(), "{h:?} {p} {s}");
        }
    }

    #[test]
    fn replies() {
        let r = |s: &str| read_load(s.as_bytes());
        assert_eq!(r("HTTP/1.1 200 OK\r\nA: b\r\n\r\n{\"cpu\":6.2,\"mem\":55.9,\"swap\":null}"), Ok(Load { cpu: 6.0, ram: 56.0, swap: 0.0 }));
        for bad in ["", "HTTP/1.1 401 X\r\n\r\n", "HTTP/1.1 200 OK\r\n\r\n<html>", "HTTP/1.1 200 OK\r\n\r\n{}", "SSH-2.0-OpenSSH"] { assert!(r(bad).is_err(), "{bad}"); }
    }
}
