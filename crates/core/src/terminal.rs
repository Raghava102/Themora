//! Windows Terminal: add the theme's colour scheme and a matching window theme,
//! make them the default, and remember what was there before so Undo can put it back.
use crate::{jsonc, Theme};
use serde_json::{json, Map, Value};

pub const KEYS: &[&str] = &[
    "background", "foreground", "black", "red", "green", "yellow", "blue", "purple", "cyan", "white",
    "brightBlack", "brightRed", "brightGreen", "brightYellow", "brightBlue", "brightPurple", "brightCyan", "brightWhite",
];
const PREFIX: &str = "Themora ";
const WINDOW_THEME: &str = "Themora";

/// What Windows Terminal had before Themora's first change.
#[derive(Debug, Clone, Default, serde::Serialize, serde::Deserialize, PartialEq)]
pub struct Before {
    pub color_scheme: Option<Value>,
    pub theme: Option<Value>,
}

fn defaults(v: &mut Value) -> &mut Map<String, Value> {
    let root = v.as_object_mut().expect("object");
    let profiles = root.entry("profiles").or_insert_with(|| json!({}));
    if profiles.is_array() {
        let list = profiles.take();
        *profiles = json!({ "defaults": {}, "list": list });
    }
    let p = profiles.as_object_mut().unwrap();
    p.entry("defaults").or_insert_with(|| json!({})).as_object_mut().unwrap()
}

pub fn scheme(t: &Theme) -> Value {
    let mut m = Map::new();
    m.insert("name".into(), Value::String(format!("{PREFIX}{}", t.name)));
    for k in KEYS {
        m.insert((*k).into(), Value::String(t.terminal[*k].clone()));
    }
    m.insert("cursorColor".into(), Value::String(t.colors.accent.clone()));
    m.insert("selectionBackground".into(), Value::String(t.accent().mix(t.color("background"), 0.45).hex()));
    Value::Object(m)
}

fn window_theme(t: &Theme) -> Value {
    let (bg, surf) = (t.color("background"), t.color("surface"));
    json!({
        "name": WINDOW_THEME,
        "window": { "applicationTheme": if t.dark() { "dark" } else { "light" }, "useMica": false },
        "tabRow": { "background": surf.hex(), "unfocusedBackground": bg.hex() },
        "tab": { "background": bg.hex(), "unfocusedBackground": surf.mix(bg, 0.5).hex(), "showCloseButton": "hover" }
    })
}

fn is_ours(v: &Value, key: &str, exact: Option<&str>) -> bool {
    match (v.get(key).and_then(Value::as_str), exact) {
        (Some(n), Some(e)) => n == e,
        (Some(n), None) => n.starts_with(PREFIX),
        _ => false,
    }
}

/// Returns the new settings text, and what was there before (only filled the first time).
pub fn apply(text: &str, t: &Theme, before: Option<&Before>) -> Result<(String, Before), String> {
    let mut v = jsonc::parse(text)?;
    if !v.is_object() {
        return Err("Windows Terminal settings are not an object".into());
    }
    let d = defaults(&mut v);
    let prev = before.cloned().unwrap_or_else(|| Before {
        color_scheme: d.get("colorScheme").cloned().filter(|s| !s.as_str().map_or(false, |n| n.starts_with(PREFIX))),
        theme: None,
    });
    d.insert("colorScheme".into(), Value::String(format!("{PREFIX}{}", t.name)));
    let root = v.as_object_mut().unwrap();
    let prev = Before {
        theme: if before.is_some() { prev.theme } else { root.get("theme").cloned().filter(|s| s != WINDOW_THEME) },
        ..prev
    };
    let schemes = root.entry("schemes").or_insert_with(|| json!([])).as_array_mut().ok_or("schemes is not a list")?;
    schemes.retain(|s| !is_ours(s, "name", None));
    schemes.push(scheme(t));
    let themes = root.entry("themes").or_insert_with(|| json!([])).as_array_mut().ok_or("themes is not a list")?;
    themes.retain(|s| !is_ours(s, "name", Some(WINDOW_THEME)));
    themes.push(window_theme(t));
    root.insert("theme".into(), Value::String(WINDOW_THEME.into()));
    Ok((jsonc::write(&v), prev))
}

pub fn undo(text: &str, before: &Before) -> Result<String, String> {
    let mut v = jsonc::parse(text)?;
    if !v.is_object() {
        return Ok(text.to_string());
    }
    let d = defaults(&mut v);
    match &before.color_scheme {
        Some(s) => { d.insert("colorScheme".into(), s.clone()); }
        None => { d.remove("colorScheme"); }
    }
    let root = v.as_object_mut().unwrap();
    if let Some(a) = root.get_mut("schemes").and_then(Value::as_array_mut) {
        a.retain(|s| !is_ours(s, "name", None));
    }
    if let Some(a) = root.get_mut("themes").and_then(Value::as_array_mut) {
        a.retain(|s| !is_ours(s, "name", Some(WINDOW_THEME)));
    }
    match &before.theme {
        Some(s) => { root.insert("theme".into(), s.clone()); }
        None => { root.remove("theme"); }
    }
    Ok(jsonc::write(&v))
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    pub(crate) fn nord() -> Theme {
        Theme::from_json(include_str!("../../../themes/nord/theme.json")).unwrap()
    }
    #[test]
    fn apply_then_undo_restores() {
        let orig = r##"{ // user file
            "theme": "dark",
            "profiles": { "defaults": { "colorScheme": "Campbell", "font": {"size": 11} }, "list": [] },
            "schemes": [ { "name": "Mine", "background": "#000000" } ],
        }"##;
        let (a, before) = apply(orig, &nord(), None).unwrap();
        let v: Value = serde_json::from_str(&a).unwrap();
        assert_eq!(v["profiles"]["defaults"]["colorScheme"], "Themora Nord");
        assert_eq!(v["schemes"].as_array().unwrap().len(), 2);
        assert_eq!(v["theme"], "Themora");
        assert_eq!(before.color_scheme, Some(json!("Campbell")));
        // a second theme replaces ours and keeps the first "before"
        let mut cat = nord();
        cat.name = "Other".into();
        let (b, before2) = apply(&a, &cat, Some(&before)).unwrap();
        let v2: Value = serde_json::from_str(&b).unwrap();
        assert_eq!(v2["schemes"].as_array().unwrap().len(), 2);
        assert_eq!(before2, before);
        let u: Value = serde_json::from_str(&undo(&b, &before).unwrap()).unwrap();
        assert_eq!(u["profiles"]["defaults"]["colorScheme"], "Campbell");
        assert_eq!(u["theme"], "dark");
        assert_eq!(u["schemes"].as_array().unwrap().len(), 1);
        assert!(u["themes"].as_array().unwrap().is_empty());
        assert_eq!(u["profiles"]["defaults"]["font"]["size"], 11);
    }
    #[test]
    fn empty_and_old_style_files() {
        let (a, b) = apply("", &nord(), None).unwrap();
        assert!(a.contains("Themora Nord"));
        assert_eq!(b, Before::default());
        let (c, _) = apply(r#"{"profiles": [{"name":"cmd"}]}"#, &nord(), None).unwrap();
        let v: Value = serde_json::from_str(&c).unwrap();
        assert_eq!(v["profiles"]["list"][0]["name"], "cmd");
    }
}
