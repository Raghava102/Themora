use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Colors {
    pub accent: String,
    pub background: String,
    pub surface: String,
    pub text: String,
    pub muted: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Theme {
    pub id: String,
    pub name: String,
    pub mode: String,
    #[serde(default)]
    pub group: String,
    pub colors: Colors,
    /// Windows Terminal names: background, foreground, black … brightWhite.
    pub terminal: BTreeMap<String, String>,
    #[serde(default)]
    pub sky: serde_json::Value,
    pub wallpapers: Vec<String>,
}

impl Theme {
    pub fn from_json(text: &str) -> Result<Theme, String> {
        let t: Theme = serde_json::from_str(text).map_err(|e| format!("theme.json: {e}"))?;
        t.check()?;
        Ok(t)
    }
    pub fn dark(&self) -> bool {
        self.mode != "light"
    }
    pub fn check(&self) -> Result<(), String> {
        for (k, v) in [
            ("accent", &self.colors.accent),
            ("background", &self.colors.background),
            ("surface", &self.colors.surface),
            ("text", &self.colors.text),
            ("muted", &self.colors.muted),
        ] {
            crate::Rgb::parse(v).map_err(|e| format!("{}: colors.{k}: {e}", self.id))?;
        }
        for k in crate::terminal::KEYS {
            let v = self.terminal.get(*k).ok_or(format!("{}: terminal.{k} missing", self.id))?;
            crate::Rgb::parse(v).map_err(|e| format!("{}: terminal.{k}: {e}", self.id))?;
        }
        if self.wallpapers.is_empty() {
            return Err(format!("{}: no wallpapers", self.id));
        }
        Ok(())
    }
    pub fn accent(&self) -> crate::Rgb {
        crate::Rgb::parse(&self.colors.accent).unwrap()
    }
    pub fn color(&self, which: &str) -> crate::Rgb {
        let v = match which {
            "background" => &self.colors.background,
            "surface" => &self.colors.surface,
            "text" => &self.colors.text,
            "muted" => &self.colors.muted,
            _ => &self.colors.accent,
        };
        crate::Rgb::parse(v).unwrap()
    }
    pub fn term(&self, key: &str) -> crate::Rgb {
        crate::Rgb::parse(&self.terminal[key]).unwrap()
    }
}
