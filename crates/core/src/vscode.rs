//! VS Code: switch to the built-in Modern theme (dark or light) and colour it with
//! the Themora theme through workbench.colorCustomizations.
use crate::{jsonc, Theme};
use serde_json::{json, Map, Value};

const KEYS: &[&str] = &["workbench.colorTheme", "workbench.colorCustomizations"];

/// The two settings as they were before Themora (None = not set).
#[derive(Debug, Clone, Default, serde::Serialize, serde::Deserialize, PartialEq)]
pub struct Before(pub Map<String, Value>);

pub fn colors(t: &Theme) -> Value {
    let (a, bg, s, tx, mu) = (t.accent(), t.color("background"), t.color("surface"), t.color("text"), t.color("muted"));
    let side = s.mix(bg, 0.5);
    let mut m = json!({
        "editor.background": bg.hex(),
        "editor.foreground": tx.hex(),
        "editorCursor.foreground": a.hex(),
        "editor.selectionBackground": format!("{}66", a.mix(bg, 0.6).hex()),
        "editor.lineHighlightBackground": format!("{}55", s.hex()),
        "editorLineNumber.foreground": mu.hex(),
        "editorLineNumber.activeForeground": tx.hex(),
        "sideBar.background": side.hex(),
        "sideBar.foreground": tx.hex(),
        "sideBarSectionHeader.background": side.hex(),
        "activityBar.background": s.hex(),
        "activityBar.foreground": a.hex(),
        "activityBar.inactiveForeground": mu.hex(),
        "activityBarBadge.background": a.hex(),
        "activityBarBadge.foreground": a.ink().hex(),
        "titleBar.activeBackground": s.hex(),
        "titleBar.activeForeground": tx.hex(),
        "titleBar.inactiveBackground": bg.hex(),
        "statusBar.background": s.hex(),
        "statusBar.foreground": tx.hex(),
        "statusBarItem.remoteBackground": a.hex(),
        "statusBarItem.remoteForeground": a.ink().hex(),
        "tab.activeBackground": bg.hex(),
        "tab.inactiveBackground": side.hex(),
        "tab.activeBorderTop": a.hex(),
        "editorGroupHeader.tabsBackground": side.hex(),
        "panel.background": bg.hex(),
        "panel.border": s.hex(),
        "focusBorder": a.hex(),
        "button.background": a.hex(),
        "button.foreground": a.ink().hex(),
        "textLink.foreground": a.hex(),
        "list.activeSelectionBackground": a.mix(bg, 0.35).hex(),
        "list.hoverBackground": s.hex(),
        "input.background": side.hex(),
        "dropdown.background": side.hex(),
        "terminal.background": t.terminal["background"],
        "terminal.foreground": t.terminal["foreground"],
        "terminalCursor.foreground": a.hex(),
    });
    let o = m.as_object_mut().unwrap();
    for (k, name) in [
        ("black", "Black"), ("red", "Red"), ("green", "Green"), ("yellow", "Yellow"),
        ("blue", "Blue"), ("purple", "Magenta"), ("cyan", "Cyan"), ("white", "White"),
    ] {
        o.insert(format!("terminal.ansi{name}"), Value::String(t.terminal[k].clone()));
        let bk = format!("bright{}{}", &k[..1].to_uppercase(), &k[1..]);
        o.insert(format!("terminal.ansiBright{name}"), Value::String(t.terminal[&bk].clone()));
    }
    m
}

pub fn apply(text: &str, t: &Theme, before: Option<&Before>) -> Result<(String, Before), String> {
    let mut v = jsonc::parse(text)?;
    let o = v.as_object_mut().ok_or("VS Code settings are not an object")?;
    let prev = match before {
        Some(b) => b.clone(),
        None => Before(KEYS.iter().filter_map(|k| o.get(*k).map(|x| ((*k).to_string(), x.clone()))).collect()),
    };
    o.insert(KEYS[0].into(), Value::String(if t.dark() { "Default Dark Modern" } else { "Default Light Modern" }.into()));
    o.insert(KEYS[1].into(), colors(t));
    Ok((jsonc::write(&v), prev))
}

pub fn undo(text: &str, before: &Before) -> Result<String, String> {
    let mut v = jsonc::parse(text)?;
    let Some(o) = v.as_object_mut() else { return Ok(text.to_string()) };
    for k in KEYS {
        match before.0.get(*k) {
            Some(x) => { o.insert((*k).into(), x.clone()); }
            None => { o.remove(*k); }
        }
    }
    Ok(jsonc::write(&v))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn apply_undo() {
        let t = crate::terminal::tests::nord();
        let orig = r#"{"editor.fontSize": 15, "workbench.colorTheme": "Monokai"}"#;
        let (a, b) = apply(orig, &t, None).unwrap();
        let v: Value = serde_json::from_str(&a).unwrap();
        assert_eq!(v["workbench.colorTheme"], "Default Dark Modern");
        assert_eq!(v["workbench.colorCustomizations"]["terminal.ansiBrightRed"], t.terminal["brightRed"]);
        let u: Value = serde_json::from_str(&undo(&a, &b).unwrap()).unwrap();
        assert_eq!(u["workbench.colorTheme"], "Monokai");
        assert!(u.get("workbench.colorCustomizations").is_none());
        assert_eq!(u["editor.fontSize"], 15);
    }
}
