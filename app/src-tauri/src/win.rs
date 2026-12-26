//! Applying a theme to Windows, and putting everything back.
//!
//! Every registry value is recorded in the snapshot before its first change, so
//! Undo can return it exactly, or delete it if it did not exist. Settings files
//! (Windows Terminal, VS Code) remember only the keys Themora changed.
use crate::store::{self, SavedValue, Snapshot, State};
use crate::{Report, Ui, WALLPAPER_BASE};
use std::path::{Path, PathBuf};
use themora_core::{color::accent_palette, cursor, terminal, vscode, Theme};
use windows::core::HSTRING;
use windows::Win32::Foundation::{LPARAM, WPARAM};
use windows::Win32::System::Com::{CoCreateInstance, CoInitializeEx, CLSCTX_ALL, COINIT_MULTITHREADED};
use windows::Win32::UI::Shell::{
    DesktopWallpaper, IDesktopWallpaper, IShellItem, IShellItemArray, SHCreateItemFromParsingName,
    SHCreateShellItemArrayFromShellItem, DSO_SHUFFLEIMAGES,
};
use windows::Win32::UI::WindowsAndMessaging::{
    SendMessageTimeoutW, SystemParametersInfoW, HWND_BROADCAST, SMTO_ABORTIFHUNG, SPIF_SENDCHANGE, SPIF_UPDATEINIFILE,
    SPI_SETCURSORS, SPI_SETDESKWALLPAPER, WM_SETTINGCHANGE,
};
use winreg::enums::*;
use winreg::{RegKey, RegValue};

const PERSONALIZE: &str = r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize";
const DWM: &str = r"Software\Microsoft\Windows\DWM";
const ACCENT: &str = r"Software\Microsoft\Windows\CurrentVersion\Explorer\Accent";
const DESKTOP: &str = r"Control Panel\Desktop";
const CURSORS: &str = r"Control Panel\Cursors";

// ---------- registry with memory ----------

fn kind_from(n: u32) -> RegType {
    match n {
        0 => REG_NONE,
        1 => REG_SZ,
        2 => REG_EXPAND_SZ,
        4 => REG_DWORD,
        7 => REG_MULTI_SZ,
        11 => REG_QWORD,
        _ => REG_BINARY,
    }
}

struct Reg<'a> {
    snap: &'a mut Snapshot,
}

impl Reg<'_> {
    fn key(path: &str) -> Result<RegKey, String> {
        RegKey::predef(HKEY_CURRENT_USER).create_subkey(path).map(|(k, _)| k).map_err(|e| format!("HKCU\\{path}: {e}"))
    }
    fn remember(&mut self, path: &str, name: &str) -> Result<RegKey, String> {
        let k = Self::key(path)?;
        let id = format!("HKCU\\{path}|{name}");
        if !self.snap.registry.contains_key(&id) {
            let old = k.get_raw_value(name).ok().map(|v| SavedValue { kind: v.vtype as u32, bytes: v.bytes });
            self.snap.registry.insert(id, old);
        }
        Ok(k)
    }
    fn dword(&mut self, path: &str, name: &str, v: u32) -> Result<(), String> {
        self.remember(path, name)?.set_value(name, &v).map_err(|e| format!("{name}: {e}"))
    }
    fn text(&mut self, path: &str, name: &str, v: &str) -> Result<(), String> {
        self.remember(path, name)?.set_value(name, &v).map_err(|e| format!("{name}: {e}"))
    }
    fn binary(&mut self, path: &str, name: &str, v: Vec<u8>) -> Result<(), String> {
        self.remember(path, name)?
            .set_raw_value(name, &RegValue { bytes: v, vtype: REG_BINARY })
            .map_err(|e| format!("{name}: {e}"))
    }
}

fn restore_registry(snap: &Snapshot) -> Vec<String> {
    let mut problems = vec![];
    for (id, old) in &snap.registry {
        let Some((path, name)) = id.strip_prefix("HKCU\\").and_then(|s| s.split_once('|')) else { continue };
        let Ok(k) = Reg::key(path) else { continue };
        let r = match old {
            Some(v) => k.set_raw_value(name, &RegValue { bytes: v.bytes.clone(), vtype: kind_from(v.kind) }),
            None => match k.delete_value(name) {
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
                r => r,
            },
        };
        if let Err(e) = r {
            problems.push(format!("{name}: {e}"));
        }
    }
    problems
}

// ---------- telling Windows ----------

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

fn announce(what: &str) {
    let w = wide(what);
    unsafe {
        SendMessageTimeoutW(HWND_BROADCAST, WM_SETTINGCHANGE, WPARAM(0), LPARAM(w.as_ptr() as isize), SMTO_ABORTIFHUNG, 3000, None);
    }
}

fn set_wallpaper(path: &str) -> Result<(), String> {
    let w = wide(path);
    unsafe {
        SystemParametersInfoW(SPI_SETDESKWALLPAPER, 0, Some(w.as_ptr() as *mut _), SPIF_UPDATEINIFILE | SPIF_SENDCHANGE)
    }
    .map_err(|e| format!("wallpaper: {e}"))
}

fn reload_cursors() {
    unsafe {
        let _ = SystemParametersInfoW(SPI_SETCURSORS, 0, None, SPIF_UPDATEINIFILE | SPIF_SENDCHANGE);
    }
}

/// Windows' own slideshow over a folder, changing every `minutes`.
fn slideshow(folder: &Path, minutes: u32) -> windows::core::Result<()> {
    unsafe {
        let dw: IDesktopWallpaper = CoCreateInstance(&DesktopWallpaper, None::<&windows::core::IUnknown>, CLSCTX_ALL)?;
        let item: IShellItem = SHCreateItemFromParsingName(&HSTRING::from(folder.to_string_lossy().as_ref()), None::<&windows::Win32::System::Com::IBindCtx>)?;
        let arr: IShellItemArray = SHCreateShellItemArrayFromShellItem(&item)?;
        dw.SetSlideshow(&arr)?;
        dw.SetSlideshowOptions(DSO_SHUFFLEIMAGES, minutes * 60 * 1000)?;
    }
    Ok(())
}

// ---------- lock screen ----------

mod lock {
    use windows::core::{Interface, HSTRING};
    use windows::Foundation::IAsyncOperation;
    use windows::Storage::Streams::DataReader;
    use windows::Storage::StorageFile;
    use windows::System::UserProfile::LockScreen;

    pub fn read() -> windows::core::Result<Vec<u8>> {
        let stream = LockScreen::GetImageStream()?;
        let size = stream.Size()? as u32;
        let input = stream.GetInputStreamAt(0)?;
        let reader = DataReader::CreateDataReader(&input)?;
        let op: IAsyncOperation<u32> = reader.LoadAsync(size)?.cast()?;
        op.get()?;
        let mut buf = vec![0u8; size as usize];
        reader.ReadBytes(&mut buf)?;
        Ok(buf)
    }
    pub fn set(path: &std::path::Path) -> windows::core::Result<()> {
        let file = StorageFile::GetFileFromPathAsync(&HSTRING::from(path.to_string_lossy().as_ref()))?.get()?;
        LockScreen::SetImageFileAsync(&file)?.get()
    }
}

// ---------- wallpapers ----------

/// Up to 4 tries, waiting 1, 3 and 6 seconds, because GitHub sometimes answers "busy".
fn download(url: &str) -> Result<Vec<u8>, String> {
    let mut last = String::new();
    for wait in [0u64, 1, 3, 6] {
        std::thread::sleep(std::time::Duration::from_secs(wait));
        match ureq::get(url).timeout(std::time::Duration::from_secs(60)).call() {
            Ok(resp) => {
                let mut bytes = Vec::new();
                match std::io::Read::read_to_end(&mut resp.into_reader(), &mut bytes) {
                    Ok(_) => return Ok(bytes),
                    Err(e) => last = e.to_string(),
                }
            }
            Err(e) => last = e.to_string(),
        }
    }
    Err(format!("couldn't download the wallpaper ({last}). Are you online?"))
}

fn wallpapers(ui: &Ui, t: &Theme, all: bool) -> Result<Vec<PathBuf>, String> {
    let dir = store::dir().join("wallpapers").join(&t.id);
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let list: Vec<&String> = if all { t.wallpapers.iter().collect() } else { t.wallpapers.iter().take(1).collect() };
    let mut out = vec![];
    for (i, w) in list.iter().enumerate() {
        let name = Path::new(w.as_str()).file_stem().unwrap().to_string_lossy().to_string();
        let jpg = dir.join(format!("{name}.jpg"));
        if !jpg.exists() {
            ui.step(&format!("Getting wallpaper {} of {}", i + 1, list.len()), 5 + (i as u32 * 40 / list.len() as u32));
            let url = format!("{WALLPAPER_BASE}/{}/{}", t.id, w);
            let bytes = download(&url)?;
            let img = image::load_from_memory(&bytes).map_err(|e| format!("wallpaper: {e}"))?.to_rgb8();
            let mut buf = Vec::new();
            image::codecs::jpeg::JpegEncoder::new_with_quality(&mut buf, 92).encode_image(&img).map_err(|e| e.to_string())?;
            store::write_atomic(&jpg, &buf)?;
        }
        out.push(jpg);
    }
    Ok(out)
}

// ---------- settings files ----------

fn terminal_files() -> Vec<PathBuf> {
    let local = dirs::data_local_dir().unwrap_or_default();
    [
        local.join(r"Packages\Microsoft.WindowsTerminal_8wekyb3d8bbwe\LocalState\settings.json"),
        local.join(r"Packages\Microsoft.WindowsTerminalPreview_8wekyb3d8bbwe\LocalState\settings.json"),
        local.join(r"Microsoft\Windows Terminal\settings.json"),
    ]
    .into_iter()
    .filter(|p| p.exists())
    .collect()
}

fn vscode_file() -> Option<PathBuf> {
    let user = dirs::config_dir()?.join(r"Code\User");
    user.exists().then(|| user.join("settings.json"))
}

/// Keep one untouched copy of a settings file, the first time Themora changes it.
fn keep_original(p: &Path, label: &str) {
    let b = store::dir().join("originals");
    let _ = std::fs::create_dir_all(&b);
    let dst = b.join(format!("{label}-settings.json"));
    if !dst.exists() {
        let _ = std::fs::copy(p, dst);
    }
}

// ---------- apply ----------

pub fn apply(ui: &Ui, t: &Theme, parts: &[String], rotate: bool) -> Result<Report, String> {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
    }
    let has = |p: &str| parts.iter().any(|x| x == p);
    let mut snap = Snapshot::load();
    let mut rep = Report::default();
    let dark = t.dark();
    let accent = t.accent();
    let bg = t.color("background");

    // Wallpapers first: they need the internet, so fail early before changing anything.
    let walls = if has("wallpaper") || has("lockscreen") {
        ui.step("Getting wallpapers", 5);
        Some(wallpapers(ui, t, rotate && has("wallpaper"))?)
    } else {
        None
    };

    if snap.wallpaper.is_none() {
        snap.wallpaper = RegKey::predef(HKEY_CURRENT_USER)
            .open_subkey(DESKTOP)
            .and_then(|k| k.get_value::<String, _>("WallPaper"))
            .ok()
            .filter(|w| !w.contains("\\Themora\\"));
    }
    {
        let mut reg = Reg { snap: &mut snap };

        if has("wallpaper") {
            ui.step("Setting the wallpaper", 50);
            let w = walls.as_ref().unwrap();
            reg.text(DESKTOP, "WallpaperStyle", "10")?; // fill
            reg.text(DESKTOP, "TileWallpaper", "0")?;
            set_wallpaper(&w[0].to_string_lossy())?;
            if rotate && w.len() > 1 {
                if let Err(e) = slideshow(w[0].parent().unwrap(), 120) {
                    rep.skipped.push(("slideshow".into(), e.message().to_string()));
                }
            }
            rep.done.push("wallpaper".into());
        }

        if has("mode") {
            ui.step("Dark or light mode", 60);
            let light = if dark { 0 } else { 1 };
            reg.dword(PERSONALIZE, "AppsUseLightTheme", light)?;
            reg.dword(PERSONALIZE, "SystemUsesLightTheme", light)?;
            rep.done.push("mode".into());
        }

        if has("accent") {
            ui.step("Accent colour", 66);
            let mut pal = accent_palette(accent);
            if dark {
                // Start and the taskbar use the darker shades: lean them toward the
                // theme's background so the taskbar looks like the theme, not bright accent.
                pal[4] = accent.mix(bg, 0.30);
                pal[5] = accent.mix(bg, 0.18);
                pal[6] = accent.mix(bg, 0.08);
            }
            let bytes: Vec<u8> = pal.iter().flat_map(|c| [c.0, c.1, c.2, 0]).collect();
            reg.dword(DESKTOP_DWORD_PATH, "AutoColorization", 0).ok();
            reg.binary(ACCENT, "AccentPalette", bytes)?;
            reg.dword(ACCENT, "AccentColorMenu", pal[3].abgr(0xff))?;
            reg.dword(ACCENT, "StartColorMenu", pal[5].abgr(0xff))?;
            reg.dword(DWM, "AccentColor", accent.abgr(0xff))?;
            reg.dword(DWM, "ColorizationColor", accent.argb(0xc4))?;
            reg.dword(DWM, "ColorizationAfterglow", accent.argb(0xc4))?;
            // accent on Start and the taskbar: Windows allows it only in dark mode
            reg.dword(PERSONALIZE, "ColorPrevalence", if dark { 1 } else { 0 })?;
            rep.done.push("accent".into());
        }

        if has("titlebars") {
            reg.dword(DWM, "ColorPrevalence", 1)?;
            rep.done.push("titlebars".into());
        } else if has("accent") {
            reg.dword(DWM, "ColorPrevalence", 0)?;
        }

        if has("cursor") {
            ui.step("Mouse cursor", 72);
            let dir = store::dir().join("cursors").join(&t.id);
            std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
            for shape in cursor::Shape::ALL {
                let p = dir.join(shape.file_name());
                std::fs::write(&p, cursor::cur_file(shape, accent)).map_err(|e| e.to_string())?;
                for name in shape.registry_names() {
                    reg.text(CURSORS, name, &p.to_string_lossy())?;
                }
            }
            reg.text(CURSORS, "", "Themora")?;
            reload_cursors();
            rep.done.push("cursor".into());
        }
    }

    if has("lockscreen") {
        ui.step("Lock screen", 78);
        if !snap.lock_screen_touched {
            if let Ok(bytes) = lock::read() {
                snap.lock_screen_saved = std::fs::write(store::dir().join("lockscreen-before.img"), bytes).is_ok();
            }
            snap.lock_screen_touched = true;
        }
        match lock::set(&walls.as_ref().unwrap()[0]) {
            Ok(()) => rep.done.push("lockscreen".into()),
            Err(e) => rep.skipped.push(("lockscreen".into(), e.message().to_string())),
        }
    }

    if has("terminal") {
        ui.step("Windows Terminal", 84);
        let files = terminal_files();
        if files.is_empty() {
            rep.skipped.push(("terminal".into(), "Windows Terminal isn't installed".into()));
        }
        for f in files {
            let key = f.to_string_lossy().to_string();
            let text = std::fs::read_to_string(&f).unwrap_or_default();
            keep_original(&f, if key.contains("Preview") { "terminal-preview" } else { "terminal" });
            match terminal::apply(&text, t, snap.terminal.get(&key)) {
                Ok((new, before)) => {
                    store::write_atomic(&f, new.as_bytes())?;
                    snap.terminal.entry(key).or_insert(before);
                    if !rep.done.contains(&"terminal".to_string()) {
                        rep.done.push("terminal".into());
                    }
                }
                Err(e) => rep.skipped.push(("terminal".into(), e)),
            }
        }
    }

    if has("vscode") {
        ui.step("VS Code", 90);
        match vscode_file() {
            None => rep.skipped.push(("vscode".into(), "VS Code isn't installed".into())),
            Some(f) => {
                let text = std::fs::read_to_string(&f).unwrap_or_default();
                if f.exists() {
                    keep_original(&f, "vscode");
                }
                match vscode::apply(&text, t, snap.vscode.as_ref()) {
                    Ok((new, before)) => {
                        store::write_atomic(&f, new.as_bytes())?;
                        snap.vscode.get_or_insert(before);
                        rep.done.push("vscode".into());
                    }
                    Err(e) => rep.skipped.push(("vscode".into(), e)),
                }
            }
        }
    }

    snap.save()?;
    ui.step("Telling Windows", 96);
    announce("ImmersiveColorSet");
    announce("WindowsThemeElement");
    State { applied: Some(t.id.clone()), parts: parts.to_vec() }.save()?;
    rep.applied = Some(t.id.clone());
    ui.step("Done", 100);
    Ok(rep)
}

// AutoColorization lives in Control Panel\Desktop as a DWORD.
const DESKTOP_DWORD_PATH: &str = DESKTOP;

// ---------- undo ----------

pub fn undo(ui: &Ui) -> Result<Report, String> {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
    }
    if !Snapshot::exists() {
        return Err("There is nothing to undo.".into());
    }
    let snap = Snapshot::load();
    let mut rep = Report::default();

    ui.step("Putting settings back", 20);
    for p in restore_registry(&snap) {
        rep.skipped.push(("registry".into(), p));
    }

    ui.step("Putting your wallpaper back", 40);
    match &snap.wallpaper {
        Some(w) if Path::new(w).exists() => {
            if let Err(e) = set_wallpaper(w) {
                rep.skipped.push(("wallpaper".into(), e));
            }
        }
        _ => {
            // no picture before (a plain colour); clear ours
            let _ = set_wallpaper("");
        }
    }
    reload_cursors();

    if snap.lock_screen_touched {
        let saved = store::dir().join("lockscreen-before.img");
        let r = if snap.lock_screen_saved && saved.exists() {
            let jpg = store::dir().join("lockscreen-before.jpg");
            std::fs::copy(&saved, &jpg).map_err(|e| e.to_string()).and_then(|_| lock::set(&jpg).map_err(|e| e.message().to_string()))
        } else {
            Err("Windows didn't let Themora read the old lock screen picture, so pick it again in Settings > Personalisation > Lock screen.".into())
        };
        if let Err(e) = r {
            rep.skipped.push(("lockscreen".into(), e));
        }
    }

    ui.step("Windows Terminal and VS Code", 70);
    for (file, before) in &snap.terminal {
        if let Ok(text) = std::fs::read_to_string(file) {
            match terminal::undo(&text, before) {
                Ok(new) => {
                    let _ = store::write_atomic(Path::new(file), new.as_bytes());
                }
                Err(e) => rep.skipped.push(("terminal".into(), e)),
            }
        }
    }
    if let (Some(before), Some(f)) = (&snap.vscode, vscode_file()) {
        if let Ok(text) = std::fs::read_to_string(&f) {
            match vscode::undo(&text, before) {
                Ok(new) => {
                    let _ = store::write_atomic(&f, new.as_bytes());
                }
                Err(e) => rep.skipped.push(("vscode".into(), e)),
            }
        }
    }

    announce("ImmersiveColorSet");
    announce("WindowsThemeElement");
    Snapshot::delete();
    State::default().save()?;
    rep.done.push("undo".into());
    ui.step("Your own look is back", 100);
    Ok(rep)
}

