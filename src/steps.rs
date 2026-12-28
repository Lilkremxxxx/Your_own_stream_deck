//! Macros: a button that does several things in a row.
use std::time::Duration;

use serde_json::Value;

use crate::win::{self, Cmd};

#[derive(Debug, PartialEq)]
pub enum Step { Do(Cmd), Wait(Duration), Open { app: String, name: String } }

/// `None` when the button is a plain hotkey.
pub fn parse(item: &Value) -> Result<Option<Vec<Step>>, String> {
    if item["steps"].is_null() { return Ok(None); }
    let list = item["steps"].as_array().filter(|l| l.len() <= 20).ok_or("Macro chỉ được tối đa 20 bước")?;
    list.iter().map(|s| {
        let text = |k: &str, max: usize| s[k].as_str().filter(|t| t.chars().count() <= max).map(str::to_owned);
        match s["do"].as_str() {
            // Win on its own opens Start, so here it counts as a key.
            Some("key") if s["v"] == "Win" => Some(Step::Do(Cmd::Keys(vec![win::WIN]))),
            Some("key") => win::hotkey(s["v"].as_str()?).map(Step::Do),
            Some("text") => text("v", 500).map(|t| Step::Do(Cmd::Text(t))),
            Some("wait") => s["v"].as_f64().filter(|v| (0.0..=60.0).contains(v)).map(|v| Step::Wait(Duration::from_secs_f64(v))),
            Some("app") => Some(Step::Open { app: text("v", 400)?, name: text("name", 200)? }),
            _ => None,
        }
    }).collect::<Option<_>>().map(Some).ok_or_else(|| "Macro có bước không hợp lệ".into())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn steps() {
        assert_eq!(parse(&json!({ "hotkey": "F1" })), Ok(None));
        let ok = json!({ "steps": [{ "do": "key", "v": "Win" }, { "do": "text", "v": "obs" }, { "do": "wait", "v": 0.5 }, { "do": "app", "v": "x.exe", "name": "X" }] });
        assert_eq!(parse(&ok).unwrap().unwrap(), [
            Step::Do(Cmd::Keys(vec![win::WIN])), Step::Do(Cmd::Text("obs".into())),
            Step::Wait(Duration::from_millis(500)), Step::Open { app: "x.exe".into(), name: "X".into() },
        ]);
        for bad in [json!({ "do": "key", "v": "Nope" }), json!({ "do": "wait", "v": -1 }), json!({ "do": "wait", "v": 61 }), json!({ "do": "run", "v": "cmd" }), json!({ "do": "app", "v": "x" })] {
            assert!(parse(&json!({ "steps": [bad] })).is_err(), "{bad}");
        }
        assert!(parse(&json!({ "steps": vec![json!({ "do": "wait", "v": 0 }); 21] })).is_err());
    }
}
