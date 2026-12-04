//! Installing, updating and uninstalling: files, shortcuts and the "Installed apps" entry, for the current user.
//!
//! The install folder (default `%LOCALAPPDATA%\Programs\Sovngarde`):
//!
//! ```text
//! Sovngarde.exe   the app (also the MCP server: `Sovngarde.exe mcp`)
//! uninstall.exe   this program without the app inside
//! install.json    version, files and choices; the app reads it to know it may update itself
//! LICENSE.txt
//! ```
//!
//! Nothing else is touched. The game workspace (default `C:\Games\Sovngarde`: Skyrim, MO2, mods) belongs to the
//! app and stays when Sovngarde is uninstalled.
//!
//! Updating swaps files in place. A file in use (an AI client running `Sovngarde.exe mcp`) can't be overwritten,
//! but it can be renamed: the old file moves aside as `<name>.old-<time>` and goes away once nothing uses it.
//! If anything fails mid-way, every moved file comes back.
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use winreg::RegKey;
use winreg::enums::{HKEY_CURRENT_USER, KEY_READ};

use crate::{payload, system};

pub const PRODUCT: &str = "Sovngarde";
pub const APP_EXE: &str = "Sovngarde.exe";
pub const UNINSTALLER: &str = "uninstall.exe";
pub const MARKER: &str = "install.json";
/// Held by the app's window while it runs (`sovngarde_core::update::APP_MUTEX`).
pub const APP_MUTEX: &str = "Local\\Sovngarde.App";
const UNINSTALL_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Uninstall\Sovngarde";
const SHORTCUT: &str = "Sovngarde.lnk";
const SHORTCUT_DESCRIPTION: &str = "Skyrim SE 1.5.97 + Mod Organizer 2 and a curated mod list, set up for you";
const REPOSITORY: &str = "https://github.com/ldallacqua/sovngarde";
/// The app's saved Nexus Mods key (`sovngarde_core::nexus`). MO2's own copy stays: it belongs to MO2.
const NEXUS_CREDENTIAL: &str = "Sovngarde_NexusApiKey";
/// The app's WebView2 data, under `%LOCALAPPDATA%` (Tauri names it after the app identifier).
const WEBVIEW_DATA: &str = "io.github.ldallacqua.sovngarde";
/// The folder in `%TEMP%` the app downloads update setups to (core's `update::download_dir`).
const UPDATE_DOWNLOADS: &str = "Sovngarde-Update";

/// What `install.json` says.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Marker {
    pub version: String,
    #[serde(default)]
    pub installed_at: String,
    /// Files this setup put in the folder (the uninstaller removes these and nothing else).
    #[serde(default)]
    pub files: Vec<String>,
}

pub struct Installed {
    pub dir: PathBuf,
    pub version: String,
}

/// The installed copy, from "Installed apps", if its folder still has the app.
pub fn installed() -> Option<Installed> {
    let key = RegKey::predef(HKEY_CURRENT_USER).open_subkey_with_flags(UNINSTALL_KEY, KEY_READ).ok()?;
    let dir = PathBuf::from(key.get_value::<String, _>("InstallLocation").ok()?);
    if !dir.join(APP_EXE).is_file() {
        return None;
    }
    let version =
        read_marker(&dir).map(|m| m.version).or_else(|| key.get_value("DisplayVersion").ok()).unwrap_or_default();
    Some(Installed { dir, version })
}

pub fn read_marker(dir: &Path) -> Option<Marker> {
    serde_json::from_str(&fs::read_to_string(dir.join(MARKER)).ok()?).ok()
}

pub fn default_dir() -> PathBuf {
    system::local_appdata().join("Programs").join(PRODUCT)
}

/// The folder the user picked, with "Sovngarde" at the end: picking `D:\Games` installs in `D:\Games\Sovngarde`,
/// never loose files in a folder that holds other things.
pub fn normalize(chosen: &Path) -> PathBuf {
    let name = chosen.file_name().map(|n| n.to_string_lossy().to_lowercase()).unwrap_or_default();
    if name == PRODUCT.to_lowercase() { chosen.to_path_buf() } else { chosen.join(PRODUCT) }
}

/// Can this user write there without admin rights? (Program Files, for example, no.)
pub fn writable(dir: &Path) -> bool {
    let mut p = dir.to_path_buf();
    while !p.exists() {
        if !p.pop() {
            return false;
        }
    }
    let probe = p.join(format!(".sovngarde-probe-{}", std::process::id()));
    let ok = fs::create_dir(&probe).is_ok();
    let _ = fs::remove_dir(&probe);
    ok
}

/// Sovngarde's settings folder (`sovngarde_core::settings::config_dir`).
pub fn settings_dir() -> PathBuf {
    std::env::var_os("SOVNGARDE_CONFIG_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| system::roaming_appdata().join(PRODUCT))
}

/// The language and game folder the app's settings name, if any.
pub fn app_settings() -> (Option<String>, Option<PathBuf>) {
    let Some(v) = fs::read_to_string(settings_dir().join("settings.json"))
        .ok()
        .and_then(|t| serde_json::from_str::<Value>(&t).ok())
    else {
        return (None, None);
    };
    let language =
        v.get("language").and_then(Value::as_str).filter(|l| matches!(*l, "pt-BR" | "en-US")).map(str::to_string);
    let workspace = v.get("workspaceRoot").and_then(Value::as_str).filter(|w| !w.is_empty()).map(PathBuf::from);
    (language, workspace)
}

/// The game folder the app uses by default (`sovngarde_core::settings::default_workspace_root`).
pub fn default_workspace() -> PathBuf {
    let drive = std::env::var("SystemDrive").unwrap_or_else(|_| "C:".to_string());
    PathBuf::from(format!("{drive}\\")).join("Games").join(PRODUCT)
}

pub fn start_menu_shortcut() -> PathBuf {
    system::start_menu_programs().join(SHORTCUT)
}

pub fn desktop_shortcut() -> PathBuf {
    system::desktop().join(SHORTCUT)
}

fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

pub struct Request<'a> {
    pub dir: PathBuf,
    /// The zip with the app's files.
    pub payload: &'a [u8],
    /// This program without the payload: becomes `uninstall.exe`.
    pub uninstaller: &'a [u8],
    /// A first install's choice. `None` (updates) keeps what is there: an existing desktop shortcut is refreshed,
    /// a deleted one stays deleted.
    pub desktop_shortcut: Option<bool>,
}

/// Installs or updates. `report` gets `{t: "step", id, state, fraction?}` for the window.
pub fn install(req: &Request, report: &dyn Fn(Value)) -> Result<Value, String> {
    let manifest = payload::manifest(req.payload)?;
    let previous = installed().filter(|i| same_dir(&i.dir, &req.dir));
    fs::create_dir_all(&req.dir).map_err(|e| format!("{}: {e}", req.dir.display()))?;

    // 1. Files: extracted next to the install, then swapped in.
    report(json!({"t": "step", "id": "files", "state": "running", "fraction": 0.0}));
    let staging = req.dir.join(format!(".staging-{}", now()));
    let _ = fs::remove_dir_all(&staging);
    let result = (|| {
        payload::extract(req.payload, &staging, &|f| {
            report(json!({"t": "step", "id": "files", "state": "running", "fraction": f * 0.95}))
        })?;
        fs::write(staging.join(UNINSTALLER), req.uninstaller).map_err(|e| format!("{UNINSTALLER}: {e}"))?;
        let mut files = manifest.files.clone();
        files.push(UNINSTALLER.to_string());
        files.push(MARKER.to_string());
        let marker = Marker { version: manifest.version.clone(), installed_at: system::today(), files };
        let json = serde_json::to_string_pretty(&marker).map_err(|e| e.to_string())?;
        fs::write(staging.join(MARKER), json).map_err(|e| format!("{MARKER}: {e}"))?;
        swap(&staging, &req.dir)
    })();
    let _ = fs::remove_dir_all(&staging);
    result?;
    report(json!({"t": "step", "id": "files", "state": "ok"}));

    // 2. Shortcuts.
    report(json!({"t": "step", "id": "shortcuts", "state": "running"}));
    let exe = req.dir.join(APP_EXE);
    system::create_shortcut(&start_menu_shortcut(), &exe, SHORTCUT_DESCRIPTION)
        .map_err(|e| format!("Start menu shortcut: {e}"))?;
    let desktop = desktop_shortcut();
    let want_desktop = req.desktop_shortcut.unwrap_or_else(|| desktop.exists());
    if want_desktop {
        system::create_shortcut(&desktop, &exe, SHORTCUT_DESCRIPTION).map_err(|e| format!("desktop shortcut: {e}"))?;
    } else if req.desktop_shortcut == Some(false) && desktop.exists() {
        let _ = fs::remove_file(&desktop);
    }
    report(json!({"t": "step", "id": "shortcuts", "state": "ok"}));

    // 3. Installed apps.
    report(json!({"t": "step", "id": "register", "state": "running"}));
    register(&req.dir, &manifest.version, manifest.size + req.uninstaller.len() as u64)?;
    system::notify_explorer();
    clean_leftovers(&req.dir);
    report(json!({"t": "step", "id": "register", "state": "ok"}));

    Ok(json!({
        "version": manifest.version,
        "dir": req.dir,
        "desktopShortcut": want_desktop,
        "updatedFrom": previous.map(|p| p.version),
    }))
}

fn same_dir(a: &Path, b: &Path) -> bool {
    let norm = |p: &Path| p.to_string_lossy().to_lowercase().replace('/', "\\").trim_end_matches('\\').to_string();
    norm(a) == norm(b)
}

/// Every file under `dir`, relative.
fn files_under(dir: &Path) -> Result<Vec<PathBuf>, String> {
    let mut out = Vec::new();
    let mut stack = vec![PathBuf::new()];
    while let Some(rel) = stack.pop() {
        for entry in fs::read_dir(dir.join(&rel)).map_err(|e| format!("{}: {e}", dir.join(&rel).display()))?.flatten() {
            let child = rel.join(entry.file_name());
            if entry.path().is_dir() { stack.push(child) } else { out.push(child) }
        }
    }
    out.sort();
    Ok(out)
}

/// Moves every file from `staging` into `dir`. The files they replace move aside first and are deleted once all
/// new files are in (or left for [`clean_leftovers`] while in use). On any failure everything moves back.
pub fn swap(staging: &Path, dir: &Path) -> Result<(), String> {
    let stamp = now();
    let mut done: Vec<(PathBuf, Option<PathBuf>)> = Vec::new();
    for rel in files_under(staging)? {
        let (staged, target) = (staging.join(&rel), dir.join(&rel));
        let step = || -> std::io::Result<Option<PathBuf>> {
            if let Some(parent) = target.parent() {
                fs::create_dir_all(parent)?;
            }
            let old = if target.exists() {
                let name = target.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
                let old = target.with_file_name(format!("{name}.old-{stamp}"));
                fs::rename(&target, &old)?;
                Some(old)
            } else {
                None
            };
            if let Err(e) = fs::rename(&staged, &target) {
                if let Some(old) = &old {
                    let _ = fs::rename(old, &target);
                }
                return Err(e);
            }
            Ok(old)
        };
        match step() {
            Ok(old) => done.push((target, old)),
            Err(e) => {
                for (target, old) in done.iter().rev() {
                    let _ = fs::remove_file(target);
                    if let Some(old) = old {
                        let _ = fs::rename(old, target);
                    }
                }
                return Err(format!("{}: {e}", target.display()));
            }
        }
    }
    for old in done.into_iter().filter_map(|(_, old)| old) {
        let _ = fs::remove_file(old);
    }
    Ok(())
}

/// Removes old files moved aside by earlier updates and unfinished staging folders, when nothing uses them.
pub fn clean_leftovers(dir: &Path) {
    let Ok(entries) = fs::read_dir(dir) else { return };
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().to_string();
        let path = entry.path();
        if name.starts_with(".staging-") && path.is_dir() {
            let _ = fs::remove_dir_all(&path);
        } else if name.contains(".old-") && path.is_file() {
            let _ = fs::remove_file(&path);
        }
    }
}

fn register(dir: &Path, version: &str, size: u64) -> Result<(), String> {
    let (key, _) =
        RegKey::predef(HKEY_CURRENT_USER).create_subkey(UNINSTALL_KEY).map_err(|e| format!("registry: {e}"))?;
    let exe = dir.join(APP_EXE);
    let uninstaller = dir.join(UNINSTALLER);
    let text = |name: &str, value: String| key.set_value(name, &value).map_err(|e| format!("registry {name}: {e}"));
    text("DisplayName", PRODUCT.into())?;
    text("DisplayVersion", version.into())?;
    text("Publisher", "Sovngarde contributors".into())?;
    text("DisplayIcon", format!("{},0", exe.display()))?;
    text("InstallLocation", dir.display().to_string())?;
    text("UninstallString", format!("\"{}\" --uninstall", uninstaller.display()))?;
    text("QuietUninstallString", format!("\"{}\" --uninstall --silent", uninstaller.display()))?;
    text("URLInfoAbout", REPOSITORY.into())?;
    text("HelpLink", format!("{REPOSITORY}/issues"))?;
    text("InstallDate", system::today())?;
    let number = |name: &str, value: u32| key.set_value(name, &value).map_err(|e| format!("registry {name}: {e}"));
    number("NoModify", 1)?;
    number("NoRepair", 1)?;
    number("EstimatedSize", (size / 1024).min(u32::MAX as u64) as u32)?;
    Ok(())
}

fn remove_with_retries(path: &Path) -> bool {
    for _ in 0..20 {
        let result = if path.is_dir() { fs::remove_dir_all(path) } else { fs::remove_file(path) };
        if result.is_ok() || !path.exists() {
            return true;
        }
        std::thread::sleep(Duration::from_millis(250));
    }
    !path.exists()
}

/// The files this setup put in `dir`: the marker's list, or the known names for a marker-less folder.
fn our_files(dir: &Path) -> Vec<PathBuf> {
    let mut names: Vec<String> = read_marker(dir).map(|m| m.files).unwrap_or_default();
    for known in [APP_EXE, UNINSTALLER, MARKER, "LICENSE.txt"] {
        if !names.iter().any(|n| n.eq_ignore_ascii_case(known)) {
            names.push(known.to_string());
        }
    }
    names.into_iter().filter(|n| !n.contains("..") && !n.contains(':')).map(|n| dir.join(n)).collect()
}

/// Uninstalls from `dir`. Removes only what this setup put there, then the folder if it is empty; with
/// `delete_settings`, also the app's settings, its WebView2 data and its saved Nexus Mods key. Never the game.
pub fn uninstall(dir: &Path, delete_settings: bool, report: &dyn Fn(Value)) -> Result<Value, String> {
    if !dir.join(APP_EXE).exists() && !dir.join(MARKER).exists() && dir.exists() {
        return Err(format!("{} doesn't look like a Sovngarde install; nothing was removed.", dir.display()));
    }

    // 1. AI clients may run `Sovngarde.exe mcp` from here; their server ends with the app.
    report(json!({"t": "step", "id": "close", "state": "running"}));
    let closed = if dir.exists() { system::kill_processes_in(dir) } else { 0 };
    report(json!({"t": "step", "id": "close", "state": "ok"}));

    // 2. Shortcuts and files.
    report(json!({"t": "step", "id": "files", "state": "running"}));
    for lnk in [start_menu_shortcut(), desktop_shortcut()] {
        let _ = fs::remove_file(lnk);
    }
    // Setups the app downloaded for updates (core's `update::download_dir`).
    let _ = fs::remove_dir_all(std::env::temp_dir().join(UPDATE_DOWNLOADS));
    let mut left = Vec::new();
    if dir.exists() {
        clean_leftovers(dir);
        for file in our_files(dir) {
            if file.exists() && !remove_with_retries(&file) {
                left.push(file.display().to_string());
            }
        }
        // Empty folders this setup made (nested payload folders, then the install folder itself).
        let mut dirs: Vec<PathBuf> = our_files(dir).iter().filter_map(|f| f.parent().map(Path::to_path_buf)).collect();
        dirs.sort_by_key(|d| std::cmp::Reverse(d.components().count()));
        dirs.dedup();
        for d in dirs.iter().chain(std::iter::once(&dir.to_path_buf())) {
            let _ = fs::remove_dir(d);
        }
        if dir.exists() && left.is_empty() && fs::read_dir(dir).map(|mut r| r.next().is_some()).unwrap_or(false) {
            // Files the user put here themselves stay, with the folder.
            left.push(dir.display().to_string());
        }
    }
    report(json!({"t": "step", "id": "files", "state": if left.is_empty() {"ok"} else {"warn"}}));

    // 3. Settings, when asked.
    if delete_settings {
        report(json!({"t": "step", "id": "settings", "state": "running"}));
        let mut ok = true;
        for d in [settings_dir(), system::local_appdata().join(WEBVIEW_DATA)] {
            if d.exists() && !remove_with_retries(&d) {
                ok = false;
                left.push(d.display().to_string());
            }
        }
        system::delete_credential(NEXUS_CREDENTIAL);
        report(json!({"t": "step", "id": "settings", "state": if ok {"ok"} else {"warn"}}));
    }

    // 4. Installed apps.
    report(json!({"t": "step", "id": "register", "state": "running"}));
    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    let ours = hkcu
        .open_subkey_with_flags(UNINSTALL_KEY, KEY_READ)
        .ok()
        .and_then(|k| k.get_value::<String, _>("InstallLocation").ok())
        .is_none_or(|location| same_dir(Path::new(&location), dir));
    if ours {
        let _ = hkcu.delete_subkey_all(UNINSTALL_KEY);
    }
    system::notify_explorer();
    report(json!({"t": "step", "id": "register", "state": "ok"}));

    Ok(json!({ "left": left, "closed": closed }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn swap_replaces_files_and_keeps_nothing_old() {
        let root = tempfile::tempdir().unwrap();
        let (staging, dir) = (root.path().join("staging"), root.path().join("app"));
        fs::create_dir_all(staging.join("sub")).unwrap();
        fs::create_dir_all(&dir).unwrap();
        fs::write(staging.join("Sovngarde.exe"), "new").unwrap();
        fs::write(staging.join("sub").join("x.txt"), "x").unwrap();
        fs::write(dir.join("Sovngarde.exe"), "old").unwrap();
        fs::write(dir.join("mine.txt"), "the user's").unwrap();

        swap(&staging, &dir).unwrap();
        assert_eq!(fs::read_to_string(dir.join("Sovngarde.exe")).unwrap(), "new");
        assert_eq!(fs::read_to_string(dir.join("sub").join("x.txt")).unwrap(), "x");
        assert_eq!(fs::read_to_string(dir.join("mine.txt")).unwrap(), "the user's");
        let names: Vec<String> =
            fs::read_dir(&dir).unwrap().flatten().map(|e| e.file_name().to_string_lossy().to_string()).collect();
        assert!(!names.iter().any(|n| n.contains(".old-")), "{names:?}");
    }

    #[test]
    fn swap_puts_everything_back_when_a_file_fails() {
        let root = tempfile::tempdir().unwrap();
        let (staging, dir) = (root.path().join("staging"), root.path().join("app"));
        fs::create_dir_all(staging.join("sub")).unwrap();
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("a.txt"), "old a").unwrap();
        fs::write(dir.join("sub"), "a file where a folder must go").unwrap();
        fs::write(staging.join("a.txt"), "new a").unwrap();
        fs::write(staging.join("sub").join("c.txt"), "new c").unwrap();

        let err = swap(&staging, &dir).unwrap_err();
        assert!(err.contains("c.txt"), "{err}");
        assert_eq!(fs::read_to_string(dir.join("a.txt")).unwrap(), "old a");
        assert_eq!(fs::read_to_string(dir.join("sub")).unwrap(), "a file where a folder must go");
        let names: Vec<String> =
            fs::read_dir(&dir).unwrap().flatten().map(|e| e.file_name().to_string_lossy().to_string()).collect();
        assert!(!names.iter().any(|n| n.contains(".old-")), "{names:?}");
    }

    #[test]
    fn a_running_program_moves_aside_and_is_cleaned_later() {
        let root = tempfile::tempdir().unwrap();
        let (staging, dir) = (root.path().join("staging"), root.path().join("app"));
        fs::create_dir_all(&staging).unwrap();
        fs::create_dir_all(&dir).unwrap();
        // Hold the old file open without delete sharing, like a running program.
        fs::write(dir.join("Sovngarde.exe"), "old").unwrap();
        let held = {
            use std::os::windows::fs::OpenOptionsExt;
            const FILE_SHARE_READ: u32 = 1;
            fs::OpenOptions::new().read(true).share_mode(FILE_SHARE_READ).open(dir.join("Sovngarde.exe"))
        };
        fs::write(staging.join("Sovngarde.exe"), "new").unwrap();
        let result = swap(&staging, &dir);
        drop(held);
        // Renaming needs delete sharing, which a running exe grants; this open handle doesn't, so the swap fails
        // cleanly and keeps the old file. Either way nothing is lost.
        match result {
            Ok(()) => assert_eq!(fs::read_to_string(dir.join("Sovngarde.exe")).unwrap(), "new"),
            Err(_) => assert_eq!(fs::read_to_string(dir.join("Sovngarde.exe")).unwrap(), "old"),
        }
        fs::write(dir.join("Sovngarde.exe.old-1"), "leftover").unwrap();
        fs::create_dir_all(dir.join(".staging-1")).unwrap();
        clean_leftovers(&dir);
        assert!(!dir.join("Sovngarde.exe.old-1").exists());
        assert!(!dir.join(".staging-1").exists());
    }

    #[test]
    fn folders_end_in_sovngarde_and_dirs_compare_loosely() {
        assert_eq!(normalize(Path::new(r"D:\Games")), PathBuf::from(r"D:\Games\Sovngarde"));
        assert_eq!(normalize(Path::new(r"D:\Apps\sovngarde")), PathBuf::from(r"D:\Apps\sovngarde"));
        assert!(same_dir(Path::new(r"C:\X\Sovngarde\"), Path::new("c:/x/sovngarde")));
    }

    #[test]
    fn uninstall_refuses_a_folder_that_is_not_an_install() {
        let root = tempfile::tempdir().unwrap();
        fs::write(root.path().join("precious.txt"), "keep").unwrap();
        assert!(uninstall(root.path(), false, &|_| {}).is_err());
        assert!(root.path().join("precious.txt").exists());
    }

    #[test]
    fn our_files_come_from_the_marker_and_stay_inside() {
        let root = tempfile::tempdir().unwrap();
        let marker = Marker {
            version: "1.0.0".into(),
            installed_at: String::new(),
            files: vec!["Sovngarde.exe".into(), "docs/a.txt".into(), "../escape.txt".into()],
        };
        fs::write(root.path().join(MARKER), serde_json::to_string(&marker).unwrap()).unwrap();
        let files = our_files(root.path());
        assert!(files.contains(&root.path().join("docs/a.txt")));
        assert!(files.contains(&root.path().join(UNINSTALLER)));
        assert!(!files.iter().any(|f| f.to_string_lossy().contains("escape")));
    }
}
