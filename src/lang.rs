//! The language of the interface. The text in the code is Vietnamese and is the key; `web/en.json` has the English.
//! Pages translate what they show (`web/lang.js`), so only what Windows shows and what gets saved is translated here.
use std::{collections::HashMap, path::Path, sync::{LazyLock, atomic::{AtomicBool, Ordering}}};

use serde_json::{Map, Value, json};

const WORDS: &str = include_str!("../web/en.json");
const LAYOUT: &str = include_str!("../web/default.json");
/// Names the window gives to new buttons, besides those in the default layout.
const GIVEN: [&str; 5] = ["PC này", "Nút mới", "Tắt/bật mic", "Điều khiển nhạc, video", "Theo dõi link, gửi lệnh"];

static EN: LazyLock<Map<String, Value>> = LazyLock::new(|| serde_json::from_str(WORDS).expect("web/en.json"));
static ENGLISH: AtomicBool = AtomicBool::new(false);

fn english() -> bool { ENGLISH.load(Ordering::Relaxed) }

/// Deck was Vietnamese only before it had this setting, so only a new install takes the language of Windows.
pub fn start(dir: &Path, fresh: bool) {
    let saved = crate::load(&dir.join("lang.json"));
    let en = saved.as_ref().map_or_else(|| fresh && !crate::win::vietnamese(), |v| v == "en");
    ENGLISH.store(en, Ordering::Relaxed);
    if saved.is_none() { _ = set(dir, en); }
}

pub fn set(dir: &Path, en: bool) -> Result<(), String> {
    crate::save(&dir.join("lang.json"), &(if en { "en" } else { "vi" }).into())?;
    ENGLISH.store(en, Ordering::Relaxed);
    Ok(())
}

pub fn t(vi: &'static str) -> &'static str {
    if english() { EN.get(vi).and_then(Value::as_str).unwrap_or(vi) } else { vi }
}

pub fn msg() -> String { json!({ "t": "lang", "v": if english() { "en" } else { "vi" } }).to_string() }

pub fn page(html: &str) -> String {
    if !english() { return html.to_owned(); }
    html.replacen("lang=\"vi\"", "lang=\"en\"", 1).replacen("<head>", &format!("<head><script>EN = {WORDS}</script>"), 1)
}

pub fn default_layout() -> Value {
    let mut pages = serde_json::from_str(LAYOUT).expect("default layout");
    if english() { rename(&mut pages, true); }
    pages
}

/// Names Deck gave follow the language. Names the user typed stay as they are.
pub fn rename(pages: &mut Value, en: bool) {
    let mut stock: Value = serde_json::from_str(LAYOUT).expect("default layout");
    let given: Vec<String> = names(&mut stock).map(|n| n.as_str().unwrap_or_default().to_owned()).chain(GIVEN.map(str::to_owned)).collect();
    let new: HashMap<&str, &str> = given.iter().filter_map(|vi| EN.get(vi)?.as_str().map(|e| if en { (vi.as_str(), e) } else { (e, vi.as_str()) })).collect();
    for name in names(pages) {
        if let Some(n) = name.as_str().and_then(|n| new.get(n)) { *name = (*n).into(); }
    }
}

fn names(pages: &mut Value) -> impl Iterator<Item = &mut Value> {
    pages.as_object_mut().into_iter().flat_map(|p| p.values_mut()).filter_map(Value::as_object_mut).flat_map(|p| p.iter_mut()).flat_map(|(k, v)| {
        let (name, items) = if k == "name" { (Some(v), None) } else { (None, v.as_array_mut()) };
        name.into_iter().chain(items.into_iter().flatten().filter_map(|it| it.get_mut("label")))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_names_deck_gave_follow_the_language() {
        let old = json!({ "home": { "name": "Chính", "apps": ["a.exe"], "items": [{ "id": "a", "label": "Khóa máy" }, { "id": "b", "label": "Khóa cửa" }, { "id": "c", "label": "PC này" }] } });
        let mut pages = old.clone();
        rename(&mut pages, true);
        assert_eq!(pages, json!({ "home": { "name": "Main", "apps": ["a.exe"], "items": [{ "id": "a", "label": "Lock PC" }, { "id": "b", "label": "Khóa cửa" }, { "id": "c", "label": "This PC" }] } }));
        rename(&mut pages, false);
        assert_eq!(pages, old, "and back");
    }

    #[test]
    fn every_name_in_the_default_layout_goes_there_and_back() {
        let old: Value = serde_json::from_str(LAYOUT).unwrap();
        let mut pages = old.clone();
        rename(&mut pages, true);
        assert!(pages.to_string().is_ascii(), "{pages}");
        rename(&mut pages, false);
        assert_eq!(pages, old);
    }
}
