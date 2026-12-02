//! `sovngarde-loot`: sorts a Sovngarde curation profile with LOOT's library (libloot).
//!
//! Curator-only. It is GPL-3.0-or-later because libloot is, so it lives in its own
//! program: the MIT app never links it and players never get it. `sovngarde curate sort`
//! runs it as a separate process.
//!
//! Reads one JSON request on stdin and writes one JSON report on stdout. It changes no
//! files: Sovngarde writes the profile's load order from the report.
//!
//! Request (camelCase):
//! - `gamePath`: the folder with `SkyrimSE.exe` (the Stock Game).
//! - `localPath`: the MO2 profile folder (its `plugins.txt` is the current load order).
//! - `dataPaths`: the profile's enabled mod folders, highest MO2 priority first.
//! - `masterlist`, `prelude`: LOOT's metadata files.

use std::io::Read;
use std::path::{Path, PathBuf};

use libloot::metadata::{Message, MessageType, select_message_content};
use libloot::{EvalMode, Game, GameType, MergeMode};
use serde::{Deserialize, Serialize};

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Request {
    game_path: PathBuf,
    local_path: PathBuf,
    data_paths: Vec<PathBuf>,
    masterlist: PathBuf,
    prelude: PathBuf,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Report {
    /// Every installed plugin, sorted. Includes inactive ones.
    order: Vec<String>,
    active: Vec<String>,
    general: Vec<Note>,
    plugins: Vec<PluginNotes>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct PluginNotes {
    name: String,
    group: Option<String>,
    notes: Vec<Note>,
}

#[derive(Serialize)]
struct Note {
    /// `info`, `warn` or `error`.
    level: &'static str,
    /// `message` (from the masterlist), `dirty`, `master`, `requirement` or `incompatibility`.
    kind: &'static str,
    text: String,
}

fn main() {
    match run() {
        Ok(report) => println!("{}", serde_json::to_string(&report).expect("report serializes")),
        Err(e) => {
            eprintln!("{e}");
            std::process::exit(1);
        }
    }
}

fn run() -> Result<Report, Box<dyn std::error::Error>> {
    let mut input = String::new();
    std::io::stdin().read_to_string(&mut input)?;
    let req: Request = serde_json::from_str(&input)?;

    let mut game = Game::with_local_path(GameType::SkyrimSE, &req.game_path, &req.local_path)?;
    game.set_additional_data_paths(req.data_paths.clone())?;
    game.load_current_load_order_state()?;
    game.database()
        .write()
        .map_err(|_| "LOOT's database lock is poisoned")?
        .load_masterlist_with_prelude(&req.masterlist, &req.prelude)?;

    let current: Vec<String> = game.load_order().iter().map(|s| s.to_string()).collect();
    let main_data = req.game_path.join("Data");
    let paths: Vec<PathBuf> = current.iter().map(|name| find_plugin(&req.data_paths, &main_data, name)).collect();
    let refs: Vec<&Path> = paths.iter().map(PathBuf::as_path).collect();
    game.load_plugins(&refs)?;

    let names: Vec<&str> = current.iter().map(String::as_str).collect();
    let order = game.sort_plugins(&names)?;
    let active: Vec<String> = order.iter().filter(|n| game.is_plugin_active(n)).cloned().collect();

    let db = game.database();
    let db = db.read().map_err(|_| "LOOT's database lock is poisoned")?;
    let general = db.general_messages(MergeMode::WithoutUserMetadata, EvalMode::Evaluate)?.iter().map(note).collect();

    let mut plugins = Vec::new();
    for name in &active {
        let mut notes = Vec::new();
        let plugin = game.plugin(name);
        if let Some(p) = &plugin {
            for master in p.masters()? {
                if !game.is_plugin_active(&master) {
                    let why = if order.iter().any(|o| o.eq_ignore_ascii_case(&master)) {
                        "is installed but not active"
                    } else {
                        "isn't installed"
                    };
                    let text = format!("Needs the master {master}, which {why}.");
                    notes.push(Note { level: "error", kind: "master", text });
                }
            }
        }
        let meta = db.plugin_metadata(name, MergeMode::WithoutUserMetadata, EvalMode::Evaluate)?;
        let mut group = None;
        if let Some(meta) = meta {
            group = meta.group().map(str::to_string);
            notes.extend(meta.messages().iter().map(note));
            let crc = plugin.as_ref().and_then(|p| p.crc());
            for dirty in meta.dirty_info().iter().filter(|d| Some(d.crc()) == crc) {
                notes.push(Note {
                    level: "warn",
                    kind: "dirty",
                    text: format!(
                        "Dirty: {} identical-to-master records, {} deleted references, {} deleted navmeshes. \
                         Clean it with {}.",
                        dirty.itm_count(),
                        dirty.deleted_reference_count(),
                        dirty.deleted_navmesh_count(),
                        dirty.cleaning_utility()
                    ),
                });
            }
            for file in meta.requirements() {
                let wanted = file.name().as_str();
                if !order.iter().any(|o| o.eq_ignore_ascii_case(wanted))
                    && !file_exists(&req.data_paths, &main_data, wanted)
                {
                    let shown = file.display_name().unwrap_or(wanted);
                    notes.push(Note {
                        level: "error",
                        kind: "requirement",
                        text: format!("LOOT says it needs {shown}, which is missing."),
                    });
                }
            }
            for file in meta.incompatibilities() {
                let other = file.name().as_str();
                if game.is_plugin_active(other) {
                    let shown = file.display_name().unwrap_or(other);
                    notes.push(Note {
                        level: "error",
                        kind: "incompatibility",
                        text: format!("LOOT says it's incompatible with {shown}."),
                    });
                }
            }
        }
        if !notes.is_empty() {
            plugins.push(PluginNotes { name: name.clone(), group, notes });
        }
    }

    Ok(Report { order, active, general, plugins })
}

/// The plugin file MO2 would show: the highest-priority mod folder that has it, else the
/// game's own Data folder.
fn find_plugin(data_paths: &[PathBuf], main_data: &Path, name: &str) -> PathBuf {
    data_paths.iter().map(|d| d.join(name)).find(|p| p.is_file()).unwrap_or_else(|| main_data.join(name))
}

/// A file LOOT asks for, relative to Data, as MO2 would show it. `../` names the game folder,
/// which MO2 mods fill through their `Root/` folder (Root Builder).
fn file_exists(data_paths: &[PathBuf], main_data: &Path, wanted: &str) -> bool {
    let root_file = wanted.strip_prefix("../").or_else(|| wanted.strip_prefix("..\\"));
    main_data.join(wanted).exists()
        || data_paths.iter().any(|d| match root_file {
            Some(rest) => d.join("Root").join(rest).exists(),
            None => d.join(wanted).exists(),
        })
}

fn note(m: &Message) -> Note {
    let level = match m.message_type() {
        MessageType::Say => "info",
        MessageType::Warn => "warn",
        MessageType::Error => "error",
    };
    let text = select_message_content(m.content(), "en").map(|c| c.text().to_string()).unwrap_or_default();
    Note { level, kind: "message", text }
}
