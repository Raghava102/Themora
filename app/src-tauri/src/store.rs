//! Themora's own files, in %LOCALAPPDATA%\Themora (or the system's local data folder):
//!   state.json     which theme is applied and which parts
//!   snapshot.json  everything as it was before the first theme, for Undo
//!   wallpapers\    downloaded wallpapers, cursors\  generated cursor files
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::PathBuf;

pub fn dir() -> PathBuf {
    let d = dirs::data_local_dir().unwrap_or_else(std::env::temp_dir).join("Themora");
    let _ = std::fs::create_dir_all(&d);
    d
}

#[derive(Debug, Default, Serialize, Deserialize)]
pub struct State {
    pub applied: Option<String>,
    pub parts: Vec<String>,
}

impl State {
    pub fn load() -> State {
        std::fs::read_to_string(dir().join("state.json")).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default()
    }
    pub fn save(&self) -> Result<(), String> {
        write_atomic(&dir().join("state.json"), serde_json::to_string_pretty(self).unwrap().as_bytes())
    }
}

/// A registry value as it was: its type and raw bytes, or None if it did not exist.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SavedValue {
    pub kind: u32,
    pub bytes: Vec<u8>,
}

#[derive(Debug, Default, Serialize, Deserialize)]
pub struct Snapshot {
    /// "HKCU\\path|name" → value before Themora, recorded once.
    pub registry: BTreeMap<String, Option<SavedValue>>,
    pub wallpaper: Option<String>,
    pub terminal: BTreeMap<String, themora_core::terminal::Before>,
    pub vscode: Option<themora_core::vscode::Before>,
    pub lock_screen_saved: bool,
    pub lock_screen_touched: bool,
}

impl Snapshot {
    fn path() -> PathBuf {
        dir().join("snapshot.json")
    }
    pub fn exists() -> bool {
        Self::path().exists()
    }
    pub fn load() -> Snapshot {
        std::fs::read_to_string(Self::path()).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default()
    }
    pub fn save(&self) -> Result<(), String> {
        write_atomic(&Self::path(), serde_json::to_string_pretty(self).unwrap().as_bytes())
    }
    pub fn delete() {
        let _ = std::fs::remove_file(Self::path());
        let _ = std::fs::remove_file(dir().join("lockscreen-before.img"));
    }
}

/// Write to a temporary file first, then move it into place, so a crash never
/// leaves half a file behind.
pub fn write_atomic(path: &std::path::Path, bytes: &[u8]) -> Result<(), String> {
    let tmp = path.with_extension("themora-tmp");
    std::fs::write(&tmp, bytes).map_err(|e| format!("{}: {e}", tmp.display()))?;
    std::fs::rename(&tmp, path).map_err(|e| format!("{}: {e}", path.display()))
}
