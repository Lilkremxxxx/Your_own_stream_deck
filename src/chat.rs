//! Messenger and Instagram have no API for personal accounts, so this reads the notifications they show in Windows.
//! Every other app's notifications are looked at only to tell whose they are, and never kept or sent.
use std::{thread, time::Duration};

use windows::{
    UI::Notifications::{
        KnownNotificationBindings, NotificationKinds, UserNotification,
        Management::{UserNotificationListener, UserNotificationListenerAccessStatus as Access},
    },
    core::Result,
};

use crate::win;

#[derive(Clone, Debug, PartialEq)]
pub struct Chat { pub id: u32, pub app: &'static str, pub from: String, pub text: String, pub at: i64 }

/// `state`: on, off (Windows shows no notifications at all) or denied. `new` counts messages at the front of `list`.
pub struct News { pub state: &'static str, pub list: Vec<Chat>, pub new: usize }

/// `tell` runs only when something changed.
pub fn watch(tell: impl Fn(News) + Send + 'static) {
    thread::spawn(move || {
        let mut told: Option<(&str, Vec<Chat>)> = None;
        let mut newest = None;
        loop {
            // Windows tells only packaged apps when a notification arrives, so look once a second.
            let (state, list) = if !win::toasts_enabled() { ("off", vec![]) } else {
                match read() { Ok(Some(l)) => ("on", l), Ok(None) => ("denied", vec![]), Err(_) => ("wait", vec![]) }
            };
            // What was already waiting at the first look is not news.
            let new = newest.map_or(0, |t| list.iter().filter(|c| c.at > t).count());
            if state == "on" { newest = list.first().map(|c| c.at).max(newest).or(Some(0)); }
            if told.as_ref().is_none_or(|(s, l)| *s != state || *l != list) {
                tell(News { state, list: list.clone(), new });
                told = Some((state, list));
            }
            thread::sleep(Duration::from_secs(1));
        }
    });
}

fn read() -> Result<Option<Vec<Chat>>> {
    let listener = UserNotificationListener::Current()?;
    if listener.GetAccessStatus()? != Access::Allowed && listener.RequestAccessAsync()?.join()? != Access::Allowed {
        return Ok(None);
    }
    let mut list: Vec<_> = listener.GetNotificationsAsync(NotificationKinds::Toast)?.join()?
        .into_iter().filter_map(|n| one(&n).ok().flatten()).collect();
    list.sort_by_key(|c| std::cmp::Reverse(c.at));
    Ok(Some(list.into_iter().take(30).collect()))
}

fn one(n: &UserNotification) -> Result<Option<Chat>> {
    let info = n.AppInfo()?;
    let app = format!("{} {}", info.AppUserModelId()?.to_string_lossy(), info.DisplayInfo()?.DisplayName()?.to_string_lossy());
    let texts: Vec<_> = n.Notification()?.Visual()?.GetBinding(&KnownNotificationBindings::ToastGeneric()?)?
        .GetTextElements()?.into_iter().filter_map(|t| Some(t.Text().ok()?.to_string_lossy())).collect();
    let Some((app, from, text)) = sort_out(&app, &texts) else { return Ok(None) };
    // 100 ns ticks since 1601
    let at = n.CreationTime()?.universal_time / 10_000 - 11_644_473_600_000;
    Ok(Some(Chat { id: n.Id()?, app, from, text, at }))
}

/// Which service a notification belongs to. A browser puts the website's address in a line of its own; only a line
/// that is nothing but that address counts, so a message that mentions instagram.com is not mistaken for one.
fn sort_out(app: &str, texts: &[String]) -> Option<(&'static str, String, String)> {
    let site = |t: &str| {
        let host = t.trim().trim_start_matches("https://").trim_end_matches('/').to_lowercase();
        let on = |d: &str| host == d || host.ends_with(&format!(".{d}"));
        if on("instagram.com") { Some("Instagram") } else if on("messenger.com") || on("facebook.com") { Some("Messenger") } else { None }
    };
    let app = app.to_lowercase();
    let name = if app.contains("instagram") { "Instagram" } else if app.contains("messenger") || app.contains("facebook") { "Messenger" }
        else { texts.iter().skip(1).find_map(|t| site(t))? };
    let mut lines = texts.iter().filter(|t| site(t).is_none()).map(|t| win::one_line(t, 200)).filter(|t| !t.is_empty());
    Some((name, lines.next().unwrap_or_else(|| name.into()), lines.next().unwrap_or_default()))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Needs a signed-in Windows desktop: `build.ps1 test -- --ignored`. Prints no message text.
    #[test]
    #[ignore]
    fn windows_lets_us_read() {
        let list = thread::spawn(read).join().unwrap().expect("reading failed");
        println!("allowed: {}, ours: {}", list.is_some(), list.map_or(0, |l| l.len()));
    }

    #[test]
    fn only_messenger_and_instagram_get_through() {
        let of = |app: &str, texts: &[&str]| sort_out(app, &texts.iter().map(|t| t.to_string()).collect::<Vec<_>>());
        let hit = |n, a: &str, b: &str| Some((n, a.to_owned(), b.to_owned()));
        assert_eq!(of("Chrome Google Chrome", &["An", "tối nay chơi không", "www.instagram.com"]), hit("Instagram", "An", "tối nay chơi không"));
        assert_eq!(of("MSEdge Microsoft Edge", &["Bình", "ok\nđi", "www.facebook.com"]), hit("Messenger", "Bình", "ok đi"));
        assert_eq!(of("Chrome._crx_abc Messenger", &["Chi", "hello"]), hit("Messenger", "Chi", "hello"));
        assert_eq!(of("Chrome Google Chrome", &["Bank", "xem instagram.com nhé", "bank.example"]), None);
        assert_eq!(of("Chrome Google Chrome", &["x", "y", "notinstagram.com"]), None);
        assert_eq!(of("com.vng.zalo Zalo", &["An", "hi"]), None);
        assert_eq!(of("Chrome Google Chrome", &[]), None);
    }
}
