//! One web request to a link the PC's user typed: to see whether it still answers, or to set something off.
use std::io::{Error, Read, Write};

use native_tls::{HandshakeError, TlsConnector};

use crate::machine::{PATIENCE, Place, connect};

#[derive(Clone, Debug, PartialEq)]
pub struct Link { tls: bool, at: Place, path: String }

impl Link {
    pub fn parse(link: &str) -> Result<Self, String> {
        let link = link.trim();
        let (scheme, rest) = link.split_once("://").unwrap_or(("http", link));
        let tls = match scheme.to_ascii_lowercase().as_str() {
            "http" => false,
            "https" => true,
            _ => return Err("Link phải bắt đầu bằng http:// hoặc https://".into()),
        };
        let rest = rest.split('#').next().unwrap_or("");
        let path = rest.find(['/', '?']).map_or("", |i| &rest[i..]);
        // Anything else could smuggle a second request into the first.
        if path.len() > 2000 || !path.chars().all(|c| c.is_ascii_graphic()) { return Err("Link chưa đúng, có ký tự lạ hoặc quá dài".into()); }
        let path = if path.starts_with('/') { path.to_owned() } else { format!("/{path}") };
        Ok(Self { tls, at: Place::web(link)?, path })
    }

    /// Ok: it works. Err: what is wrong, in words that never include the link.
    pub fn watch(&self) -> Result<String, String> {
        match self.request("GET")? {
            n @ (404 | 410 | 500..) => Err(format!("Lỗi {n}")),
            _ => Ok("Đang chạy".into()),
        }
    }

    pub fn send(&self, post: bool) -> Result<String, String> {
        match self.request(if post { "POST" } else { "GET" })? {
            200..=299 => Ok("Đã gửi".into()),
            // Following it could turn a POST into a GET, or carry a secret elsewhere.
            300..=399 => Err("Link chuyển sang chỗ khác, hãy nhập link đích".into()),
            n => Err(format!("Bên kia báo lỗi {n}")),
        }
    }

    fn request(&self, method: &str) -> Result<u16, String> {
        let silent = |_: Error| "Không trả lời".to_owned();
        let mut tcp = connect(&self.at).map_err(silent)?;
        tcp.set_read_timeout(Some(PATIENCE)).and_then(|()| tcp.set_write_timeout(Some(PATIENCE))).map_err(silent)?;
        let host = self.at.header(if self.tls { 443 } else { 80 });
        let body = if method == "POST" { "Content-Length: 0\r\n" } else { "" };
        let ask = format!("{method} {} HTTP/1.1\r\nHost: {host}\r\nUser-Agent: Deck\r\nAccept: */*\r\n{body}Connection: close\r\n\r\n", self.path);
        let mut head = [0; 12];
        if self.tls {
            let mut tls = TlsConnector::new().map_err(|e| e.to_string())?.connect(self.at.host(), tcp).map_err(|e| match e {
                HandshakeError::Failure(_) => "Chứng chỉ https không hợp lệ".to_owned(),
                HandshakeError::WouldBlock(_) => "Không trả lời".into(),
            })?;
            tls.write_all(ask.as_bytes()).and_then(|()| tls.read_exact(&mut head)).map_err(silent)?;
        } else {
            tcp.write_all(ask.as_bytes()).and_then(|()| tcp.read_exact(&mut head)).map_err(silent)?;
        }
        std::str::from_utf8(&head).ok().filter(|h| h.starts_with("HTTP/1.")).and_then(|h| h[9..].parse().ok()).ok_or("Không phải trang web".into())
    }
}

/// Decides when a change is worth an alert: two failures in a row, so one lost packet stays quiet, and one success.
/// Whatever is already down at the first look is not news.
#[derive(Default)]
pub struct Health { failed: u32, down: Option<bool> }

impl Health {
    /// Some(true): it just came back. Some(false): it just went down.
    pub fn see(&mut self, ok: bool) -> Option<bool> {
        self.failed = if ok { 0 } else { self.failed + 1 };
        match self.down {
            None => { self.down = Some(!ok); None }
            Some(true) if ok => { self.down = Some(false); Some(true) }
            Some(false) if self.failed >= 2 => { self.down = Some(true); Some(false) }
            _ => None,
        }
    }

    pub fn unsure(&self) -> bool { self.failed == 1 && self.down == Some(false) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn links() {
        let l = |s: &str| Link::parse(s).map(|l| (l.tls, l.at.to_string(), l.path));
        assert_eq!(l(" https://example.com/a?b=c#d "), Ok((true, "example.com:443".into(), "/a?b=c".into())));
        assert_eq!(l("example.com:81?x"), Ok((false, "example.com:81".into(), "/?x".into())));
        for bad in ["", "ftp://a/", "file:///c:/x", "http://a/b c", "http://a/\r\nX: y", "http://me:pw@host/", "http://a/é"] { assert!(l(bad).is_err(), "{bad:?}"); }
    }

    #[test]
    fn answers() {
        let to = |reply: &'static str| {
            let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
            let link = Link::parse(&format!("http://{}/x", l.local_addr().unwrap())).unwrap();
            let asked = std::thread::spawn(move || {
                let (mut s, _) = l.accept().unwrap();
                let (mut all, mut part) = (vec![], [0; 512]);
                while !all.ends_with(b"\r\n\r\n") { let n = s.read(&mut part).unwrap(); all.extend_from_slice(&part[..n]); }
                s.write_all(reply.as_bytes()).unwrap();
                String::from_utf8(all).unwrap()
            });
            (link, asked)
        };
        for (reply, watch, send) in [
            ("HTTP/1.1 204 No Content\r\n\r\n", true, true), ("HTTP/1.1 302 Found\r\nLocation: /y\r\n\r\n", true, false),
            ("HTTP/1.1 401 Unauthorized\r\n\r\n", true, false), ("HTTP/1.1 404 Not Found\r\n\r\n", false, false),
            ("HTTP/1.1 503 Busy\r\n\r\n", false, false), ("SSH-2.0-OpenSSH_9\r\n", false, false), ("", false, false),
        ] {
            let (link, asked) = to(reply);
            assert_eq!(link.watch().is_ok(), watch, "{reply}");
            assert!(asked.join().unwrap().starts_with("GET /x HTTP/1.1\r\n"));
            let (link, asked) = to(reply);
            assert_eq!(link.send(true).is_ok(), send, "{reply}");
            let asked = asked.join().unwrap();
            assert!(asked.starts_with("POST /x HTTP/1.1\r\n") && asked.contains("Content-Length: 0\r\n"), "{asked}");
        }
    }

    #[test]
    fn alerts() {
        let run = |seen: &[bool]| { let mut h = Health::default(); seen.iter().filter_map(|ok| h.see(*ok)).collect::<Vec<_>>() };
        assert_eq!(run(&[true, false, true, false, true]), Vec::<bool>::new(), "single failures stay quiet");
        assert_eq!(run(&[true, false, false, false, true, true]), [false, true], "one alert each way");
        assert_eq!(run(&[false, false, true]), [true], "already down at the start");
    }
}
