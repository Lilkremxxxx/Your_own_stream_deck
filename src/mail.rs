//! Watches one Gmail inbox. Read-only: it opens the inbox with EXAMINE and never asks for the text of a mail.
use std::{
    collections::HashMap,
    env,
    io::{Read, Write},
    net::{SocketAddr, TcpStream, ToSocketAddrs},
    thread,
    time::Duration,
};

use imap::{Client, Error, extensions::idle::{SetReadTimeout, stop_on_any}};
use mailparse::{MailAddr, MailHeaderMap, addrparse_header, parse_headers};
use native_tls::TlsConnector;

const HOST: &str = "imap.gmail.com";
/// Unread mail without the two noisy tabs. "Updates" stays: banks and alerts land there.
const FILTER: &str = r#"UNSEEN X-GM-RAW "-category:promotions -category:social""#;
/// Per account, and for all of them together on the deck.
pub const SHOWN: usize = 50;
const NET: Duration = Duration::from_secs(20);
/// Also how soon a mail read elsewhere disappears, and how soon a dead connection is noticed.
const RECHECK: Duration = Duration::from_secs(60);

#[derive(Clone, Debug, PartialEq)]
pub struct Mail { pub uid: u32, pub from: String, pub addr: String, pub subject: String, pub at: i64 }

pub enum News {
    LoggedIn,
    Inbox { unread: usize, list: Vec<Mail>, new: usize },
    Offline(String),
    /// Wrong password or blocked account. Watching stops, because repeating it can lock the account.
    Refused(String),
}

enum End { Stopped, Refused(String), Lost(String) }

impl From<Error> for End {
    fn from(e: Error) -> Self { End::Lost(e.to_string()) }
}

/// `tell` returns false once this account is no longer wanted.
pub fn watch(user: String, pass: String, tell: impl Fn(News) -> bool + Send + 'static) {
    thread::spawn(move || {
        let mut newest = None;
        let mut wait = 5;
        loop {
            let mut logged_in = false;
            let end = connect(&user, &pass, &mut newest, &tell, &mut logged_in);
            let again = match end {
                End::Stopped => false,
                End::Refused(why) => { tell(News::Refused(why)); false }
                End::Lost(why) => tell(News::Offline(why)),
            };
            if !again { return; }
            wait = if logged_in { 5 } else { (wait * 2).min(60) };
            thread::sleep(Duration::from_secs(wait));
        }
    });
}

fn connect(user: &str, pass: &str, newest: &mut Option<(u32, u32)>, tell: &dyn Fn(News) -> bool, logged_in: &mut bool) -> End {
    let lost = |e: &dyn std::fmt::Display| End::Lost(e.to_string());
    // Tests point this at a fake server. Loopback only, so it can never send the password off this PC unencrypted.
    let fake = env::var("DECK_IMAP").ok().and_then(|a| a.parse::<SocketAddr>().ok()).filter(|a| a.ip().is_loopback());
    let addrs = match fake {
        Some(a) => vec![a],
        None => match (HOST, 993).to_socket_addrs() { Ok(a) => a.collect(), Err(e) => return lost(&e) },
    };
    let Some(tcp) = addrs.iter().find_map(|a| TcpStream::connect_timeout(a, NET).ok()) else {
        return End::Lost("Không kết nối được tới Gmail".into());
    };
    _ = tcp.set_read_timeout(Some(NET));
    _ = tcp.set_write_timeout(Some(NET));
    let socket = match tcp.try_clone() { Ok(s) => s, Err(e) => return lost(&e) };
    let end = if fake.is_some() {
        follow(tcp, &socket, user, pass, newest, tell, logged_in)
    } else {
        match TlsConnector::new().map_err(|e| lost(&e)).and_then(|t| t.connect(HOST, tcp).map_err(|e| lost(&e))) {
            Ok(tls) => follow(tls, &socket, user, pass, newest, tell, logged_in),
            Err(e) => return e,
        }
    };
    match end { Err(e) => e, Ok(()) => End::Stopped }
}

fn follow<T: Read + Write + SetReadTimeout>(
    stream: T, socket: &TcpStream, user: &str, pass: &str,
    newest: &mut Option<(u32, u32)>, tell: &dyn Fn(News) -> bool, logged_in: &mut bool,
) -> Result<(), End> {
    let mut client = Client::new(stream);
    client.read_greeting()?;
    let mut s = client.login(user, pass).map_err(|(e, _)| match &e {
        Error::No(no) if refused(&no.information) => End::Refused(no.information.clone()),
        _ => End::from(e),
    })?;
    *logged_in = true;
    if !tell(News::LoggedIn) { _ = s.logout(); return Ok(()); }

    let inbox = s.examine("INBOX")?;
    let validity = inbox.uid_validity.unwrap_or(0);
    // Mail already waiting at the first look is not news; mail that came while offline is.
    let mut top = newest.filter(|(v, _)| *v == validity).map(|(_, top)| top)
        .unwrap_or_else(|| inbox.uid_next.unwrap_or(1).saturating_sub(1));
    let mut known: HashMap<u32, Mail> = HashMap::new();
    let mut told = None;
    loop {
        let mut uids: Vec<u32> = s.uid_search(FILTER)?.into_iter().collect();
        uids.sort_unstable_by(|a, b| b.cmp(a));
        let missing: Vec<_> = uids.iter().take(SHOWN).filter(|u| !known.contains_key(u)).map(u32::to_string).collect();
        if !missing.is_empty() {
            for f in s.uid_fetch(missing.join(","), "(UID INTERNALDATE BODY.PEEK[HEADER])")?.iter() {
                if let (Some(uid), Some(head)) = (f.uid, f.header()) {
                    known.insert(uid, read_mail(uid, head, f.internal_date().map_or(0, |d| d.timestamp_millis())));
                }
            }
        }
        let list: Vec<_> = uids.iter().take(SHOWN).filter_map(|u| known.get(u).cloned()).collect();
        let new = uids.iter().filter(|u| **u > top).count();
        top = uids.first().copied().unwrap_or(0).max(top);
        *newest = Some((validity, top));
        // Also asks whether to go on, at least once per RECHECK.
        let same = told.as_ref() == Some(&(uids.len(), list.clone()));
        if !tell(News::Inbox { unread: uids.len(), list: list.clone(), new: if same { 0 } else { new } }) {
            _ = s.logout();
            return Ok(());
        }
        told = Some((uids.len(), list));
        s.idle().timeout(RECHECK).keepalive(false).wait_while(stop_on_any)?;
        _ = socket.set_read_timeout(Some(NET)); // idle() clears it
    }
}

/// Gmail also answers NO to passing trouble, such as too many connections; that is worth retrying.
fn refused(why: &str) -> bool {
    ["AUTHENTICATIONFAILED", "WEBALERT", "pplication-specific", "not enabled"].iter().any(|k| why.contains(k))
}

/// Anyone can write anything in these fields, so they are cut to size here and escaped by the pages.
fn read_mail(uid: u32, head: &[u8], at: i64) -> Mail {
    let clean = |s: &str, max: usize| s.chars().map(|c| if c.is_control() { ' ' } else { c }).take(max).collect::<String>().trim().to_owned();
    let headers = parse_headers(head).map(|(h, _)| h).unwrap_or_default();
    let sender = headers.get_first_header("From").and_then(|h| addrparse_header(h).ok())
        .and_then(|l| l.iter().find_map(|a| match a { MailAddr::Single(s) => Some(s.clone()), MailAddr::Group(_) => None }));
    let raw = headers.get_first_value("From").unwrap_or_default();
    let addr = sender.as_ref().map_or(raw, |s| s.addr.clone());
    let from = sender.and_then(|s| s.display_name).filter(|n| !n.trim().is_empty()).unwrap_or_else(|| addr.clone());
    let subject = clean(&headers.get_first_value("Subject").unwrap_or_default(), 200);
    Mail { uid, from: clean(&from, 80), addr: clean(&addr, 120), subject: if subject.is_empty() { "(không có tiêu đề)".into() } else { subject }, at }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn headers_become_readable_text() {
        let m = read_mail(7, "From: =?UTF-8?B?VGjhuqd5IEjGsOG7m25n?= <thay@example.edu>\r\nSubject: =?UTF-8?Q?G=C3=B3p_=C3=BD?=\r\n =?UTF-8?Q?_ch=C6=B0=C6=A1ng_3?=\r\n\r\n".as_bytes(), 5);
        assert_eq!((m.from.as_str(), m.addr.as_str(), m.subject.as_str()), ("Thầy Hướng", "thay@example.edu", "Góp ý chương 3"));
        let m = read_mail(8, b"From: bank@example.com\r\n\r\n", 0);
        assert_eq!((m.from.as_str(), m.subject.as_str()), ("bank@example.com", "(không có tiêu đề)"));
        assert_eq!(read_mail(9, format!("Subject: {}\r\n\r\n", "a".repeat(5000)).as_bytes(), 0).subject.len(), 200);
        read_mail(10, b"\xff\xfe garbage", 0);
    }

    #[test]
    fn only_a_real_refusal_stops_the_retries() {
        assert!(refused("[AUTHENTICATIONFAILED] Invalid credentials (Failure)"));
        assert!(!refused("[ALERT] Too many simultaneous connections. (Failure)"));
    }
}
