//! Downgrading the stock copy to 1.5.97 with DepotDownloader.
//!
//! How it works:
//! 1. DepotDownloader (open source, by SteamRE) is downloaded from GitHub.
//! 2. It runs with `-validate` against the stock copy, for the three 1.5.97 depot
//!    manifests. Only chunks that differ are downloaded and written into the copy,
//!    replacing the newer files. The original Steam install is never touched.
//! 3. Sign-in: with QR login (default) the output is captured and the QR code is
//!    shown in the app ([`LoginSurface::App`]); the user scans it with the Steam
//!    mobile app. Username login opens a console where the user types the password
//!    straight into DepotDownloader. Sovngarde never handles Steam credentials.
//! 4. The `seal` step then moves non-vanilla files (mod leftovers, ENB, SKSE from the
//!    source) to `Quarantine/` — never deleted — and hashes the result. Anniversary
//!    content stays: it is part of the target game (see docs/MODLIST.md).

use std::path::{Path, PathBuf};

use crate::archive;
use crate::constants::*;
use crate::copy::{self, QuarantineReason};
use crate::download;
use crate::error::IoContext;
use crate::events::{ProgressPhase, StepContext};
use crate::game;
use crate::settings::{Settings, SteamLogin};
use crate::workspace::Layout;
use crate::{Error, Result};

pub fn depotdownloader_exe(layout: &Layout) -> PathBuf {
    layout.tools().join("DepotDownloader").join("DepotDownloader.exe")
}

pub fn ensure_depotdownloader(ctx: &StepContext, layout: &Layout) -> Result<PathBuf> {
    let exe = depotdownloader_exe(layout);
    if exe.is_file() {
        return Ok(exe);
    }
    ctx.info("Fetching the latest DepotDownloader release from GitHub");
    let release = download::github_latest_release(DEPOTDOWNLOADER_REPO)?;
    let asset =
        release.assets.iter().find(|a| a.name.eq_ignore_ascii_case(DEPOTDOWNLOADER_ASSET)).ok_or_else(|| {
            Error::Other(format!("{DEPOTDOWNLOADER_ASSET} not found in release {}", release.tag_name))
        })?;
    let zip_path = layout.downloads().join(&asset.name);
    download::download_file(ctx, &asset.browser_download_url, &zip_path, Some(asset.size))?;
    let dest = exe.parent().expect("exe has a parent").to_path_buf();
    archive::extract(&zip_path, &dest)?;
    if !exe.is_file() {
        // Some releases wrap files in a folder; flatten it.
        if let Some(found) = archive::find_dir_containing(&dest, "DepotDownloader.exe") {
            archive::copy_dir(&found, &dest)?;
        }
    }
    if !exe.is_file() {
        return Err(Error::Other("DepotDownloader.exe missing after extraction".into()));
    }
    ctx.success(format!("DepotDownloader {} ready", release.tag_name));
    Ok(exe)
}

/// Arguments for a single DepotDownloader run that fetches all pinned depots.
pub fn depotdownloader_args(settings: &Settings, target_dir: &Path) -> Vec<String> {
    let mut args = vec!["-app".to_string(), SKYRIM_SE_APP_ID.to_string(), "-depot".to_string()];
    args.extend(DOWNGRADE_DEPOTS.iter().map(|d| d.depot_id.to_string()));
    args.push("-manifest".into());
    args.extend(DOWNGRADE_DEPOTS.iter().map(|d| d.manifest_id.to_string()));
    args.extend(["-dir".into(), target_dir.display().to_string(), "-validate".into(), "-os".into(), "windows".into()]);
    match (settings.steam_login, settings.steam_username.as_deref()) {
        (SteamLogin::Username, Some(user)) if !user.trim().is_empty() => {
            args.extend(["-username".into(), user.trim().to_string(), "-remember-password".into()]);
        }
        _ => args.push("-qr".into()),
    }
    args
}

fn quote(arg: &str) -> String {
    if arg.contains(' ') || arg.is_empty() { format!("\"{arg}\"") } else { arg.to_string() }
}

/// Where the Steam sign-in happens.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LoginSurface {
    /// Output is captured: the QR code and progress are shown by the frontend.
    App,
    /// DepotDownloader gets its own console window (username/password login, or
    /// frontends that cannot show a QR code, like the MCP server).
    Console,
}

/// Run DepotDownloader and wait for it to finish.
pub fn run(ctx: &StepContext, layout: &Layout, settings: &Settings, exe: &Path, surface: LoginSurface) -> Result<()> {
    let args = depotdownloader_args(settings, &layout.stock_game());
    let qr_login = args.iter().any(|a| a == "-qr");
    if qr_login && surface == LoginSurface::App {
        run_captured(ctx, layout, exe, &args)
    } else {
        run_in_console(ctx, layout, exe, &args)
    }
}

/// Decode one console line. DepotDownloader writes UTF-8 when the console code
/// page allows it, otherwise the OEM code page (CP437/CP850 share the block glyphs).
pub fn decode_console_line(bytes: &[u8]) -> String {
    let bytes = bytes.strip_suffix(b"\n").unwrap_or(bytes);
    let bytes = bytes.strip_suffix(b"\r").unwrap_or(bytes);
    match std::str::from_utf8(bytes) {
        Ok(s) => s.to_string(),
        Err(_) => bytes
            .iter()
            .map(|&b| match b {
                0x00..=0x7f => b as char,
                0xdb => '█',
                0xdc => '▄',
                0xdf => '▀',
                0xb0 => '░',
                0xb1 => '▒',
                0xb2 => '▓',
                _ => '?',
            })
            .collect(),
    }
}

/// A QR row is made only of block glyphs and spaces, and has at least one block.
pub fn is_qr_row(line: &str) -> bool {
    line.chars().any(|c| matches!(c, '█' | '▀' | '▄')) && line.chars().all(|c| matches!(c, '█' | '▀' | '▄' | ' '))
}

/// Parse a DepotDownloader progress line such as ` 42.17% Data\Skyrim.esm`
/// (the decimal separator follows the system culture).
pub fn parse_progress(line: &str) -> Option<(f64, String)> {
    let trimmed = line.trim_start();
    let (number, rest) = trimmed.split_once('%')?;
    if number.is_empty() || number.len() > 6 || !number.chars().all(|c| c.is_ascii_digit() || c == '.' || c == ',') {
        return None;
    }
    let value: f64 = number.replace(',', ".").parse().ok()?;
    Some(((value / 100.0).clamp(0.0, 1.0), rest.trim().to_string()))
}

/// Run DepotDownloader without a window, streaming its output into events.
fn run_captured(ctx: &StepContext, layout: &Layout, exe: &Path, args: &[String]) -> Result<()> {
    use std::io::{BufRead, BufReader};
    use std::process::Stdio;
    use std::sync::mpsc;

    ctx.info("Starting DepotDownloader — scan the QR code with the Steam mobile app to sign in");
    ctx.phase_progress(ProgressPhase::SteamQrSignIn, None, "Waiting for Steam sign-in");

    let mut command = std::process::Command::new(exe);
    command.args(args).current_dir(layout.tools()).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        command.creation_flags(CREATE_NO_WINDOW);
    }
    let mut child = command.spawn().at(exe)?;

    let (tx, rx) = mpsc::channel::<String>();
    let mut readers = Vec::new();
    for stream in [
        child.stdout.take().map(|s| Box::new(s) as Box<dyn std::io::Read + Send>),
        child.stderr.take().map(|s| Box::new(s) as Box<dyn std::io::Read + Send>),
    ]
    .into_iter()
    .flatten()
    {
        let tx = tx.clone();
        readers.push(std::thread::spawn(move || {
            let mut reader = BufReader::new(stream);
            let mut buf = Vec::new();
            while reader.read_until(b'\n', &mut buf).map(|n| n > 0).unwrap_or(false) {
                if tx.send(decode_console_line(&buf)).is_err() {
                    break;
                }
                buf.clear();
            }
        }));
    }
    drop(tx);

    let mut qr_rows: Vec<String> = Vec::new();
    let mut qr_visible = false;
    let mut tail: std::collections::VecDeque<String> = std::collections::VecDeque::new();
    let mut last_file = String::new();
    let status = loop {
        if ctx.is_cancelled() {
            let _ = child.kill();
            let _ = child.wait();
            return Err(Error::Cancelled);
        }
        match rx.recv_timeout(std::time::Duration::from_millis(250)) {
            Ok(line) => {
                if is_qr_row(&line) {
                    qr_rows.push(line);
                    // DepotDownloader blocks right after printing the code, so
                    // publish as rows arrive instead of waiting for the block to end.
                    if qr_rows.len() >= 8 {
                        ctx.steam_qr(qr_rows.clone());
                        qr_visible = true;
                    }
                    continue;
                }
                if !qr_rows.is_empty() {
                    qr_rows.clear();
                }
                let text = line.trim();
                if text.is_empty() {
                    continue;
                }
                if let Some((fraction, file)) = parse_progress(text) {
                    if qr_visible {
                        ctx.steam_qr(Vec::new());
                        qr_visible = false;
                        ctx.success("Signed in to Steam");
                    }
                    if !file.is_empty() && file != last_file {
                        last_file = file.clone();
                    }
                    ctx.progress(Some(fraction), format!("Downloading 1.5.97 files — {last_file}"));
                    continue;
                }
                let lower = text.to_ascii_lowercase();
                if qr_visible && (lower.contains("done") || lower.contains("logged") || lower.contains("got depot")) {
                    ctx.steam_qr(Vec::new());
                    qr_visible = false;
                    ctx.success("Signed in to Steam");
                }
                if lower.contains("qr code") || lower.contains("steam mobile app") {
                    ctx.info("Scan the QR code with the Steam mobile app (Steam Guard → scan QR)");
                } else if lower.contains("error") || lower.contains("fail") || lower.contains("denied") {
                    ctx.warn(text);
                } else {
                    ctx.info(text);
                }
                tail.push_back(text.to_string());
                if tail.len() > 6 {
                    tail.pop_front();
                }
            }
            Err(mpsc::RecvTimeoutError::Timeout) => {
                if let Some(status) = child.try_wait().at(exe)? {
                    break status;
                }
            }
            Err(mpsc::RecvTimeoutError::Disconnected) => break child.wait().at(exe)?,
        }
    };
    for reader in readers {
        let _ = reader.join();
    }
    if qr_visible {
        ctx.steam_qr(Vec::new());
    }
    if status.success() {
        ctx.progress(Some(1.0), "1.5.97 files downloaded");
        return Ok(());
    }
    let detail = tail.into_iter().collect::<Vec<_>>().join(" | ");
    Err(Error::Other(format!("DepotDownloader exited with {status}. Last output: {detail}")))
}

/// Run DepotDownloader in a new console window and wait for it to exit.
fn run_in_console(ctx: &StepContext, layout: &Layout, exe: &Path, args: &[String]) -> Result<()> {
    let script = layout.internal().join("downgrade.cmd");
    let command_line = std::iter::once(quote(&exe.display().to_string()))
        .chain(args.iter().map(|a| quote(a)))
        .collect::<Vec<_>>()
        .join(" ");
    let contents = format!(
        "@echo off\r\n\
         title Sovngarde - Downgrading Skyrim SE to 1.5.97\r\n\
         echo.\r\n\
         echo  Sovngarde is downloading the Skyrim SE 1.5.97 files from Steam.\r\n\
         echo  Sign in below. With QR login, scan the code using the Steam mobile app.\r\n\
         echo  Your credentials go straight to Steam; Sovngarde never sees them.\r\n\
         echo.\r\n\
         {command_line}\r\n\
         set SOVNGARDE_EXIT=%ERRORLEVEL%\r\n\
         if not \"%SOVNGARDE_EXIT%\"==\"0\" (\r\n\
         echo.\r\n\
         echo  DepotDownloader failed with exit code %SOVNGARDE_EXIT%.\r\n\
         pause\r\n\
         )\r\n\
         exit /b %SOVNGARDE_EXIT%\r\n"
    );
    std::fs::create_dir_all(layout.internal()).at(layout.internal())?;
    std::fs::write(&script, contents).at(&script)?;

    ctx.info("Opening DepotDownloader — sign in to Steam in the new console window");
    ctx.phase_progress(
        ProgressPhase::DepotDownloaderConsole,
        None,
        "Waiting for DepotDownloader in its console window",
    );

    let mut command = std::process::Command::new("cmd.exe");
    command.arg("/c").arg(&script).current_dir(layout.tools());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NEW_CONSOLE: u32 = 0x0000_0010;
        command.creation_flags(CREATE_NEW_CONSOLE);
    }
    let mut child = command.spawn().at(&script)?;
    loop {
        if let Some(status) = child.try_wait().at(&script)? {
            if status.success() {
                return Ok(());
            }
            return Err(Error::Other(format!(
                "DepotDownloader exited with {status}. Check the console window for details."
            )));
        }
        if ctx.is_cancelled() {
            let _ = child.kill();
            return Err(Error::Cancelled);
        }
        std::thread::sleep(std::time::Duration::from_millis(500));
    }
}

/// Move mod leftovers and files of newer game versions out of the stock copy into
/// `Quarantine/` (mirrors paths).
/// `managed` lists paths to keep (files Root Builder deploys while the game runs).
pub fn quarantine(ctx: &StepContext, layout: &Layout, managed: &[&str]) -> Result<Vec<(String, QuarantineReason)>> {
    let stock = layout.stock_game();
    let findings: Vec<_> = copy::audit(&stock)
        .into_iter()
        .filter(|(rel, _)| !managed.iter().any(|m| m.eq_ignore_ascii_case(rel)))
        .collect();
    for (rel, reason) in &findings {
        move_to_quarantine(layout, rel)?;
        let why = match reason {
            QuarantineReason::NonVanilla => "not a vanilla file",
            QuarantineReason::NewerGame => "a Skyrim 1.6 file that 1.5.97 never uses",
        };
        ctx.info(format!("Quarantined {rel} ({why})"));
    }
    Ok(findings)
}

/// Move one path of the stock copy into `Quarantine/` at the same relative path.
pub fn move_to_quarantine(layout: &Layout, rel: &str) -> Result<()> {
    let from = layout.stock_game().join(rel);
    let to = layout.quarantine().join(rel);
    if let Some(parent) = to.parent() {
        std::fs::create_dir_all(parent).at(parent)?;
    }
    if to.exists() {
        // A previous quarantine already holds this path; keep the newest copy aside.
        let stamp = chrono::Local::now().format("%Y%m%d-%H%M%S");
        let renamed = to.with_file_name(format!("{}.{stamp}", to.file_name().unwrap_or_default().to_string_lossy()));
        std::fs::rename(&from, &renamed).at(&from)
    } else {
        std::fs::rename(&from, &to).at(&from)
    }
}

/// Move Anniversary content (`cc*` files, `_ResourcePack.*`) that an earlier version of
/// Sovngarde quarantined back into the stock copy. Returns the restored relative paths.
/// Files already present in the stock copy are left alone (the quarantined copy stays).
pub fn restore_anniversary_content(ctx: &StepContext, layout: &Layout) -> Result<Vec<String>> {
    let held = layout.quarantine().join("Data");
    let Ok(entries) = std::fs::read_dir(&held) else { return Ok(vec![]) };
    let data = layout.stock_game().join("Data");
    let mut restored = Vec::new();
    for entry in entries.flatten() {
        if !entry.file_type().is_ok_and(|t| t.is_file()) {
            continue;
        }
        let name = entry.file_name().to_string_lossy().to_string();
        let lower = name.to_lowercase();
        if !(lower.starts_with("_resourcepack.") || game::is_creation_club_file(&lower)) {
            continue;
        }
        let to = data.join(&name);
        if to.exists() {
            continue;
        }
        std::fs::rename(entry.path(), &to).at(entry.path())?;
        restored.push(format!("Data\\{name}"));
    }
    if !restored.is_empty() {
        ctx.info(format!("Restored {} Anniversary files from the quarantine", restored.len()));
    }
    Ok(restored)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_progress_in_any_culture() {
        let (f, file) = parse_progress(" 42.17% Data\\Skyrim.esm").unwrap();
        assert!((f - 0.4217).abs() < 1e-9);
        assert_eq!(file, "Data\\Skyrim.esm");
        let (f, file) = parse_progress("100,00% SkyrimSE.exe").unwrap();
        assert!((f - 1.0).abs() < 1e-9);
        assert_eq!(file, "SkyrimSE.exe");
        assert_eq!(parse_progress("Downloading depot 489831"), None);
        assert_eq!(parse_progress("Total: 50% done"), None);
    }

    #[test]
    fn detects_qr_rows() {
        assert!(is_qr_row("██  ████  ██"));
        assert!(is_qr_row("▀▄█ ▄▀"));
        assert!(!is_qr_row("      "));
        assert!(!is_qr_row("Use the Steam Mobile App to sign in with this QR code:"));
    }

    #[test]
    fn decodes_oem_block_glyphs() {
        assert_eq!(decode_console_line(&[0xdb, 0xdb, 0x20, 0xdf, 0xdc, b'\r', b'\n']), "██ ▀▄");
        assert_eq!(decode_console_line("██ ▀▄\n".as_bytes()), "██ ▀▄");
    }
}
