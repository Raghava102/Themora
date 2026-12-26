// Themora's app: the window is plain HTML in ../ui; this file is the part that
// changes the system. On Windows the work is in win.rs; other systems come later.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod store;
#[cfg(windows)]
mod win;

use serde::Serialize;
use std::collections::BTreeMap;
use tauri::{Emitter, Window};
use themora_core::Theme;

/// Every theme, built from ../../themes by tools/make_app_data.py.
const THEMES: &str = include_str!("../../ui/data/themes.json");
/// Where wallpapers are downloaded from the first time a theme is applied.
pub const WALLPAPER_BASE: &str = "https://raw.githubusercontent.com/Raghava102/Themora/main/themes";

/// The parts of the system Themora can change in this version.
pub const PARTS: &[&str] = &["wallpaper", "mode", "accent", "titlebars", "cursor", "lockscreen", "terminal", "vscode"];

pub fn themes() -> BTreeMap<String, Theme> {
    let list: Vec<Theme> = serde_json::from_str(THEMES).expect("bundled themes.json");
    list.into_iter().map(|t| (t.id.clone(), t)).collect()
}

#[derive(Debug, Default, Serialize, Clone)]
pub struct Report {
    pub done: Vec<String>,
    /// part, and why it was skipped
    pub skipped: Vec<(String, String)>,
    pub applied: Option<String>,
}

#[derive(Serialize, Clone)]
struct Progress {
    text: String,
    pct: u32,
}

pub struct Ui<'a>(Option<&'a Window>);
impl Ui<'_> {
    pub fn step(&self, text: &str, pct: u32) {
        if let Some(w) = self.0 {
            let _ = w.emit("progress", Progress { text: text.into(), pct });
        }
    }
}

#[tauri::command]
fn status() -> serde_json::Value {
    let s = store::State::load();
    serde_json::json!({
        "applied": s.applied,
        "parts": s.parts,
        "canUndo": store::Snapshot::exists(),
        "supported": cfg!(windows),
        "platform": std::env::consts::OS,
    })
}

#[tauri::command]
async fn apply(window: Window, id: String, parts: Vec<String>, rotate: bool) -> Result<Report, String> {
    tauri::async_runtime::spawn_blocking(move || run_apply(Some(&window), &id, &parts, rotate))
        .await
        .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn undo(window: Window) -> Result<Report, String> {
    tauri::async_runtime::spawn_blocking(move || run_undo(Some(&window))).await.map_err(|e| e.to_string())?
}

pub fn run_apply(w: Option<&Window>, id: &str, parts: &[String], rotate: bool) -> Result<Report, String> {
    let all = themes();
    let theme = all.get(id).ok_or_else(|| format!("no theme called {id}"))?;
    let parts: Vec<String> = parts.iter().filter(|p| PARTS.contains(&p.as_str())).cloned().collect();
    #[cfg(windows)]
    {
        win::apply(&Ui(w), theme, &parts, rotate)
    }
    #[cfg(not(windows))]
    {
        let _ = (w, theme, parts, rotate);
        Err("Themora can change Windows for now. The Mac version is coming.".into())
    }
}

pub fn run_undo(w: Option<&Window>) -> Result<Report, String> {
    #[cfg(windows)]
    {
        win::undo(&Ui(w))
    }
    #[cfg(not(windows))]
    {
        let _ = w;
        Err("Nothing to undo on this system.".into())
    }
}

fn main() {
    // Command line, used by the tests and for scripting:
    //   themora --apply <id> [parts,comma,separated]   themora --undo   themora --status
    let args: Vec<String> = std::env::args().collect();
    if args.len() > 1 && args[1].starts_with("--") {
        let out = match args[1].as_str() {
            "--apply" if args.len() > 2 => {
                let parts: Vec<String> = match args.get(3) {
                    Some(p) => p.split(',').map(String::from).collect(),
                    None => PARTS.iter().map(|s| s.to_string()).collect(),
                };
                run_apply(None, &args[2], &parts, false).map(|r| serde_json::to_value(r).unwrap())
            }
            "--undo" => run_undo(None).map(|r| serde_json::to_value(r).unwrap()),
            "--status" => Ok(status()),
            "--list" => Ok(serde_json::json!(themes().keys().collect::<Vec<_>>())),
            _ => Err("use --apply <id> [parts], --undo, --status or --list".into()),
        };
        match out {
            Ok(v) => println!("{}", serde_json::to_string_pretty(&v).unwrap()),
            Err(e) => {
                eprintln!("themora: {e}");
                std::process::exit(1);
            }
        }
        return;
    }
    tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![status, apply, undo])
        .run(tauri::generate_context!())
        .expect("Themora could not start");
}
