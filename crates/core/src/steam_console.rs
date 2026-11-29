//! Downloading the 1.5.97 depots through the Steam client's own console — no sign-in.
//!
//! The Steam client on this PC is already signed in and owns the game, so its
//! `download_depot` console command can fetch the pinned 1.5.97 depot manifests.
//! Steam offers no way to run a console command from outside, so the user pastes one
//! command per depot; Sovngarde offers to open the console (`steam://open/console`), shows the
//! commands, watches Steam's console log and download folder, and moves the finished
//! files into the Stock Game. `download_depot` writes to `steamapps\content`, never to
//! the game folder, so the Steam install stays untouched.
//!
//! Trade-offs against DepotDownloader (the QR / username routes in `downgrade.rs`):
//! - Steam downloads whole depots, not only the chunks that differ.
//! - No resume: an interrupted depot starts over.
//! - Valve can refuse old manifests ("Manifest not available") and has reportedly
//!   handed out the current build instead. The manifest id in Steam's completion line
//!   is checked, the step verifies the exe version afterwards, and the DepotDownloader
//!   routes stay available as the fallback.

use std::collections::HashMap;
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use serde::Serialize;

use crate::constants::{DOWNGRADE_DEPOTS, DepotPin, SKYRIM_SE_APP_ID};
use crate::download::human_bytes;
use crate::error::IoContext;
use crate::events::{ProgressPhase, StepContext};
use crate::game;
use crate::workspace::Layout;
use crate::{Error, Result};

pub const CONSOLE_URL: &str = "steam://open/console";

/// Without a word from Steam's console log, a depot folder that stopped changing for
/// this long counts as finished (fallback for clients that do not log console output).
const SETTLE_WITHOUT_LOG: Duration = Duration::from_secs(120);

/// Only the end of the console log matters; it can grow to several megabytes.
const LOG_TAIL_BYTES: u64 = 1024 * 1024;

/// The console command that downloads one pinned depot.
pub fn command(pin: &DepotPin) -> String {
    format!("download_depot {SKYRIM_SE_APP_ID} {} {}", pin.depot_id, pin.manifest_id)
}

/// Where `download_depot` puts a depot's files.
pub fn content_dir(steam_root: &Path, depot_id: u32) -> PathBuf {
    steam_root
        .join("steamapps")
        .join("content")
        .join(format!("app_{SKYRIM_SE_APP_ID}"))
        .join(format!("depot_{depot_id}"))
}

pub fn console_log_path(steam_root: &Path) -> PathBuf {
    steam_root.join("logs").join("console_log.txt")
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum DepotState {
    /// The command has not been run yet.
    Waiting,
    Downloading,
    Ready,
    /// Steam's log says it finished and its folder is empty: its files were already moved
    /// into the Stock Game (or removed). A new download still needs the command again, so
    /// `run` waits on it like `Waiting`; the UI shows it as done after a failed check.
    Moved,
    Failed,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ConsoleDepot {
    pub depot_id: u32,
    /// A string: manifest ids do not fit in a JavaScript number.
    pub manifest_id: String,
    pub description: &'static str,
    pub command: String,
    pub state: DepotState,
    /// Bytes in Steam's download folder for this depot so far.
    pub bytes: u64,
    /// Depot size announced by Steam (`Downloading depot … (N MB)`).
    pub total_bytes: Option<u64>,
    pub files: Option<u64>,
    pub message: Option<String>,
    /// Steam's console log backs the state; `false` means it is read from the folder only.
    pub confirmed: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ConsoleStatus {
    pub steam_found: bool,
    pub log_found: bool,
    pub depots: Vec<ConsoleDepot>,
}

impl ConsoleStatus {
    pub fn all_ready(&self) -> bool {
        self.depots.iter().all(|d| d.state == DepotState::Ready)
    }
}

/// What the console log last said about a depot.
#[derive(Debug, Clone, PartialEq)]
pub enum LogState {
    Requested,
    Downloading { total_bytes: Option<u64> },
    Complete { files: Option<u64>, manifest: Option<u64> },
    Failed(String),
}

fn after<'a>(line: &'a str, needle: &str) -> Option<&'a str> {
    line.find(needle).map(|i| &line[i + needle.len()..])
}

fn leading_number(text: &str) -> Option<u64> {
    let digits: String = text.trim_start().chars().take_while(|c| c.is_ascii_digit()).collect();
    digits.parse().ok()
}

/// `depot_489831` anywhere in the line (the completion line quotes the folder).
fn depot_in_path(line: &str) -> Option<u32> {
    after(line, "depot_").and_then(leading_number).and_then(|n| u32::try_from(n).ok())
}

/// `(23 MB)` → bytes. Steam prints whole units; thousands separators are dropped.
fn parse_size(text: &str) -> Option<u64> {
    let inner = after(text, "(")?.split(')').next()?;
    let mut parts = inner.split_whitespace();
    let value: f64 = parts.next()?.replace(',', "").parse().ok()?;
    let unit = match parts.next()?.to_ascii_uppercase().as_str() {
        "B" | "BYTES" => 1.0,
        "KB" => 1024.0,
        "MB" => 1024.0 * 1024.0,
        "GB" => 1024.0 * 1024.0 * 1024.0,
        _ => return None,
    };
    Some((value * unit) as u64)
}

/// `(1 files, manifest 2289561010626853674)` → (files, manifest).
fn parse_completion(line: &str) -> (Option<u64>, Option<u64>) {
    let Some(start) = line.rfind('(') else { return (None, None) };
    let inner = line[start + 1..].trim_end_matches(')');
    let mut files = None;
    let mut manifest = None;
    for part in inner.split(',') {
        let part = part.trim();
        if let Some(rest) = part.strip_prefix("manifest") {
            manifest = leading_number(rest);
        } else if part.ends_with("files") || part.ends_with("file") {
            files = leading_number(part);
        }
    }
    (files, manifest)
}

/// Read Steam's console output and keep the last state of each pinned depot.
pub fn parse_log(text: &str) -> HashMap<u32, LogState> {
    let pinned = |id: u32| DOWNGRADE_DEPOTS.iter().any(|d| d.depot_id == id);
    let mut states = HashMap::new();
    let mut current: Option<u32> = None;
    for line in text.lines() {
        if let Some(rest) = after(line, "download_depot ") {
            let mut parts = rest.split_whitespace();
            let app = parts.next().and_then(|p| p.parse::<u32>().ok());
            let depot = parts.next().and_then(|p| p.parse::<u32>().ok());
            current = None;
            if let (Some(SKYRIM_SE_APP_ID), Some(depot)) = (app, depot)
                && pinned(depot)
            {
                current = Some(depot);
                states.insert(depot, LogState::Requested);
            }
        } else if let Some(rest) = after(line, "Downloading depot ") {
            if let Some(depot) = leading_number(rest).and_then(|n| u32::try_from(n).ok())
                && pinned(depot)
            {
                current = Some(depot);
                states.insert(depot, LogState::Downloading { total_bytes: parse_size(rest) });
            }
        } else if line.contains("Depot download complete") {
            if let Some(depot) = depot_in_path(line).or(current)
                && pinned(depot)
            {
                let (files, manifest) = parse_completion(line);
                states.insert(depot, LogState::Complete { files, manifest });
            }
        } else if let Some(rest) = after(line, "Depot download failed")
            && let Some(depot) = depot_in_path(line).or(current)
            && pinned(depot)
        {
            let reason = rest.trim_start_matches([' ', ':']).trim();
            let reason = if reason.is_empty() { "Steam did not say why" } else { reason };
            states.insert(depot, LogState::Failed(reason.to_string()));
        }
    }
    states
}

fn read_log_tail(path: &Path) -> Option<String> {
    let mut file = std::fs::File::open(path).ok()?;
    let len = file.metadata().ok()?.len();
    file.seek(SeekFrom::Start(len.saturating_sub(LOG_TAIL_BYTES))).ok()?;
    let mut bytes = Vec::new();
    file.read_to_end(&mut bytes).ok()?;
    Some(String::from_utf8_lossy(&bytes).into_owned())
}

fn has_files(dir: &Path) -> bool {
    walkdir::WalkDir::new(dir).min_depth(1).into_iter().filter_map(|e| e.ok()).any(|e| e.file_type().is_file())
}

/// Combine one depot's log state with what is on disk.
fn depot_status(pin: &DepotPin, log: Option<&LogState>, dir: &Path) -> ConsoleDepot {
    let present = has_files(dir);
    let bytes = if present { game::dir_size(dir) } else { 0 };
    let mut depot = ConsoleDepot {
        depot_id: pin.depot_id,
        manifest_id: pin.manifest_id.to_string(),
        description: pin.description,
        command: command(pin),
        state: DepotState::Waiting,
        bytes,
        total_bytes: None,
        files: None,
        message: None,
        confirmed: log.is_some(),
    };
    match log {
        Some(LogState::Complete { files, manifest }) if present => {
            depot.files = *files;
            depot.total_bytes = Some(bytes);
            match manifest {
                Some(m) if *m != pin.manifest_id => {
                    depot.state = DepotState::Failed;
                    depot.message = Some(format!(
                        "Steam downloaded manifest {m} instead of {}: it no longer serves the {} files through the console",
                        pin.manifest_id,
                        crate::constants::TARGET_GAME_VERSION
                    ));
                }
                _ => depot.state = DepotState::Ready,
            }
        }
        // Finished earlier and already moved into the Stock Game (or cleared).
        Some(LogState::Complete { files, .. }) => {
            depot.state = DepotState::Moved;
            depot.files = *files;
        }
        Some(LogState::Failed(reason)) => {
            depot.state = DepotState::Failed;
            depot.message = Some(reason.clone());
        }
        Some(LogState::Downloading { total_bytes }) => {
            depot.state = DepotState::Downloading;
            depot.total_bytes = *total_bytes;
        }
        Some(LogState::Requested) => depot.state = DepotState::Downloading,
        None if present => depot.state = DepotState::Downloading,
        None => {}
    }
    depot
}

/// Where each pinned depot stands in the Steam client.
pub fn status(steam_root: Option<&Path>) -> ConsoleStatus {
    let Some(root) = steam_root else {
        return ConsoleStatus {
            steam_found: false,
            log_found: false,
            depots: DOWNGRADE_DEPOTS.iter().map(|pin| depot_status(pin, None, Path::new("<no steam>"))).collect(),
        };
    };
    let log = read_log_tail(&console_log_path(root));
    let states = log.as_deref().map(parse_log).unwrap_or_default();
    ConsoleStatus {
        steam_found: true,
        log_found: log.is_some(),
        depots: DOWNGRADE_DEPOTS
            .iter()
            .map(|pin| depot_status(pin, states.get(&pin.depot_id), &content_dir(root, pin.depot_id)))
            .collect(),
    }
}

fn progress_of(status: &ConsoleStatus) -> (ProgressPhase, Option<f64>, String) {
    let depots = &status.depots;
    let ready = depots.iter().filter(|d| d.state == DepotState::Ready).count();
    if let Some(active) = depots.iter().find(|d| d.state == DepotState::Downloading) {
        let sizes_known = depots.iter().all(|d| d.state == DepotState::Ready || d.total_bytes.is_some());
        let fraction = if sizes_known {
            let total: u64 = depots.iter().map(|d| d.total_bytes.unwrap_or(d.bytes).max(1)).sum();
            let done: u64 = depots
                .iter()
                .map(|d| match d.state {
                    DepotState::Ready => d.total_bytes.unwrap_or(d.bytes).max(1),
                    _ => d.bytes.min(d.total_bytes.unwrap_or(d.bytes)),
                })
                .sum();
            Some((done as f64 / total as f64).clamp(0.0, 0.99))
        } else {
            None
        };
        let amount = match active.total_bytes {
            Some(total) => format!("{} / {}", human_bytes(active.bytes.min(total)), human_bytes(total)),
            None => human_bytes(active.bytes),
        };
        return (
            ProgressPhase::ConsoleDownloading,
            fraction,
            format!("Steam is downloading depot {} — {amount}", active.depot_id),
        );
    }
    if ready == 0 {
        return (ProgressPhase::ConsoleWaiting, None, "Waiting for the Steam console — paste the first command".into());
    }
    (ProgressPhase::ConsoleWaiting, None, format!("{ready} of {} depots ready — paste the next command", depots.len()))
}

/// Wait until Steam has downloaded every pinned depot, then move the files into the
/// Stock Game. Returns when the files are in place; the caller checks the exe version.
pub fn run(ctx: &StepContext, layout: &Layout, steam_root: &Path) -> Result<()> {
    ctx.info("Downloading through the Steam app — no sign-in needed");
    ctx.info("Paste each command into the Steam console (Ctrl+V, then Enter), one at a time:");
    for pin in &DOWNGRADE_DEPOTS {
        ctx.info(command(pin));
    }

    let mut seen: HashMap<u32, DepotState> = HashMap::new();
    let mut settling: HashMap<u32, (u64, Instant)> = HashMap::new();
    loop {
        ctx.check_cancelled()?;
        let mut current = status(Some(steam_root));
        for depot in &mut current.depots {
            // Without the log, a folder that stopped growing is taken as finished.
            if depot.state == DepotState::Downloading && !depot.confirmed && depot.bytes > 0 {
                let entry = settling.entry(depot.depot_id).or_insert((depot.bytes, Instant::now()));
                if entry.0 != depot.bytes {
                    *entry = (depot.bytes, Instant::now());
                } else if entry.1.elapsed() >= SETTLE_WITHOUT_LOG {
                    depot.state = DepotState::Ready;
                    ctx.warn(format!(
                        "Steam's console log did not confirm depot {}; its folder stopped changing, so it is taken as finished",
                        depot.depot_id
                    ));
                }
            }
            let previous = seen.insert(depot.depot_id, depot.state);
            if previous == Some(depot.state) {
                continue;
            }
            match depot.state {
                DepotState::Downloading => ctx.info(match depot.total_bytes {
                    Some(total) => format!("Steam is downloading depot {} ({})", depot.depot_id, human_bytes(total)),
                    None => format!("Steam is downloading depot {}", depot.depot_id),
                }),
                DepotState::Ready => ctx.success(format!(
                    "Depot {} downloaded ({})",
                    depot.depot_id,
                    match depot.files {
                        Some(n) => format!("{n} files, {}", human_bytes(depot.bytes)),
                        None => human_bytes(depot.bytes),
                    }
                )),
                DepotState::Failed => {
                    let reason = depot.message.clone().unwrap_or_default();
                    return Err(Error::Other(format!(
                        "Steam could not download depot {}: {reason}. Run the command again, or pick \"Sign in with \
                         QR\" in this stage to download through DepotDownloader instead.",
                        depot.depot_id
                    )));
                }
                DepotState::Waiting | DepotState::Moved => {}
            }
        }
        if current.all_ready() {
            break;
        }
        let (phase, fraction, label) = progress_of(&current);
        ctx.phase_progress(phase, fraction, label);
        std::thread::sleep(Duration::from_secs(1));
    }

    ctx.phase_progress(ProgressPhase::ConsoleApplying, None, "Moving the 1.5.97 files into the Stock Game");
    for pin in &DOWNGRADE_DEPOTS {
        let moved = move_depot(&content_dir(steam_root, pin.depot_id), &layout.stock_game())?;
        ctx.success(format!("Depot {}: {moved} files moved into the Stock Game", pin.depot_id));
    }
    let app_dir = steam_root.join("steamapps").join("content").join(format!("app_{SKYRIM_SE_APP_ID}"));
    let _ = std::fs::remove_dir(app_dir); // only succeeds when empty
    ctx.phase_progress(ProgressPhase::ConsoleComplete, Some(1.0), "1.5.97 files in place");
    Ok(())
}

/// Move every file of a downloaded depot into `target`, replacing what is there, then
/// remove the emptied folders. Returns the number of files moved.
pub fn move_depot(dir: &Path, target: &Path) -> Result<usize> {
    let files: Vec<PathBuf> = walkdir::WalkDir::new(dir)
        .min_depth(1)
        .into_iter()
        .filter_map(|e| e.ok())
        .filter(|e| e.file_type().is_file())
        .map(|e| e.into_path())
        .collect();
    for from in &files {
        let rel = from.strip_prefix(dir).expect("walked inside dir");
        let to = target.join(rel);
        if let Some(parent) = to.parent() {
            std::fs::create_dir_all(parent).at(parent)?;
        }
        // Same drive: an instant rename. Another drive: copy, then remove the download.
        if std::fs::rename(from, &to).is_err() {
            std::fs::copy(from, &to).at(from)?;
            std::fs::remove_file(from).at(from)?;
        }
    }
    let mut dirs: Vec<PathBuf> = walkdir::WalkDir::new(dir)
        .into_iter()
        .filter_map(|e| e.ok())
        .filter(|e| e.file_type().is_dir())
        .map(|e| e.into_path())
        .collect();
    dirs.sort_by_key(|d| std::cmp::Reverse(d.components().count()));
    for d in dirs {
        let _ = std::fs::remove_dir(d); // only succeeds when empty
    }
    Ok(files.len())
}

#[cfg(test)]
mod tests {
    use super::*;

    const LOG: &str = r#"[2026-11-29 10:00:01] ] download_depot 489830 489833 2289561010626853674
[2026-11-29 10:00:02] Downloading depot 489833 (23 MB) ...
[2026-11-29 10:00:09] Depot download complete : "C:\Program Files (x86)\Steam\steamapps\content\app_489830\depot_489833" (1 files, manifest 2289561010626853674)
[2026-11-29 10:01:00] ] download_depot 489830 489831 7848722008564294070
[2026-11-29 10:01:01] Downloading depot 489831 (1,234 MB) ...
[2026-11-29 10:02:00] ] download_depot 489830 489832 8702665189575304780
[2026-11-29 10:02:01] Depot download failed : Manifest not available
[2026-11-29 10:03:00] ] download_depot 440 441 7799601114471810121
[2026-11-29 10:03:01] Downloading depot 441 (10 MB) ...
"#;

    #[test]
    fn builds_commands_and_paths() {
        assert_eq!(command(&DOWNGRADE_DEPOTS[2]), "download_depot 489830 489833 2289561010626853674");
        let dir = content_dir(Path::new("C:\\Steam"), 489_831);
        assert!(dir.ends_with("steamapps\\content\\app_489830\\depot_489831"));
    }

    #[test]
    fn parses_the_console_log() {
        let states = parse_log(LOG);
        assert_eq!(
            states.get(&489_833),
            Some(&LogState::Complete { files: Some(1), manifest: Some(2_289_561_010_626_853_674) })
        );
        assert_eq!(states.get(&489_831), Some(&LogState::Downloading { total_bytes: Some(1234 * 1024 * 1024) }));
        assert_eq!(states.get(&489_832), Some(&LogState::Failed("Manifest not available".into())));
        assert!(!states.contains_key(&441), "other games are ignored");
    }

    #[test]
    fn a_new_request_resets_a_failure() {
        let log = format!("{LOG}] download_depot 489830 489832 8702665189575304780\n");
        assert_eq!(parse_log(&log).get(&489_832), Some(&LogState::Requested));
    }

    #[test]
    fn combines_log_and_folder() {
        let tmp = std::env::temp_dir().join(format!("sovngarde-console-{}", std::process::id()));
        let dir = tmp.join("depot_489833");
        std::fs::create_dir_all(&dir).unwrap();
        let pin = &DOWNGRADE_DEPOTS[2];
        let complete = LogState::Complete { files: Some(1), manifest: Some(pin.manifest_id) };

        // Log says complete, but the folder is empty: already moved.
        assert_eq!(depot_status(pin, Some(&complete), &dir).state, DepotState::Moved);
        assert_eq!(depot_status(pin, None, &dir).state, DepotState::Waiting);

        std::fs::write(dir.join("SkyrimSE.exe"), b"exe").unwrap();
        assert_eq!(depot_status(pin, Some(&complete), &dir).state, DepotState::Ready);
        assert_eq!(depot_status(pin, None, &dir).state, DepotState::Downloading);

        let wrong = LogState::Complete { files: Some(1), manifest: Some(1) };
        assert_eq!(depot_status(pin, Some(&wrong), &dir).state, DepotState::Failed);

        let target = tmp.join("Stock Game");
        std::fs::create_dir_all(&target).unwrap();
        std::fs::write(target.join("SkyrimSE.exe"), b"old").unwrap();
        assert_eq!(move_depot(&dir, &target).unwrap(), 1);
        assert_eq!(std::fs::read(target.join("SkyrimSE.exe")).unwrap(), b"exe");
        assert!(!dir.exists(), "emptied depot folder is removed");
        let _ = std::fs::remove_dir_all(&tmp);
    }
}
