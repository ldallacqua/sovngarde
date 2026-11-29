//! One-call snapshot of everything Sovngarde knows. Used by the desktop UI, the
//! CLI (`sovngarde status --json`) and the MCP `get_status` tool.

use std::path::PathBuf;

use chrono::{DateTime, Utc};
use serde::Serialize;

use crate::constants::{SKSE_VERSION, TARGET_GAME_VERSION};
use crate::events::{StepId, StepStatus};
use crate::game::{self, GameInstall, GameStore};
use crate::mo2;
use crate::pipeline;
use crate::settings::{self, Settings};
use crate::skse;
use crate::snapshot;
use crate::steam;
use crate::workspace::{Layout, LayoutPaths, WorkspaceState};

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StepView {
    pub id: StepId,
    pub title: &'static str,
    pub status: StepStatus,
    pub finished_at: Option<DateTime<Utc>>,
    pub message: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StatusReport {
    pub app_version: &'static str,
    pub target_version: String,
    pub skse_version: &'static str,
    pub settings: Settings,
    pub settings_path: PathBuf,
    pub paths: LayoutPaths,
    pub source_game: Option<GameInstall>,
    pub source_error: Option<String>,
    pub stock_game: Option<GameInstall>,
    pub steps: Vec<StepView>,
    pub mo2_installed: bool,
    pub mo2_version: Option<String>,
    pub skse_installed: bool,
    pub profile_ready: bool,
    pub stock_manifest_files: Option<usize>,
    pub quarantined: Vec<String>,
    pub applied_tweaks: Vec<String>,
    /// Steam itself is installed on this machine.
    pub steam_installed: bool,
    pub steam_running: bool,
    /// Skyrim SE as Steam sees it (present even while it is still downloading).
    pub steam_app: Option<steam::SteamApp>,
    pub steam_app_fully_installed: bool,
    /// A Nexus Mods API key is stored in Windows Credential Manager.
    pub nexus_key_stored: bool,
    pub ready: bool,
}

pub fn collect(settings: &Settings) -> StatusReport {
    let layout = Layout::new(&settings.workspace_root);
    let state = WorkspaceState::load(&layout);
    let (source_game, source_error) = match pipeline::detect_source(settings) {
        Ok(g) => (Some(g), None),
        Err(e) => (None, Some(e.to_string())),
    };
    let stock_dir = layout.stock_game();
    let stock_game =
        game::looks_like_skyrim_se(&stock_dir).then(|| game::inspect(&stock_dir, GameStore::Workspace).ok()).flatten();
    let steam_app = steam::find_skyrim_se();
    let mo2_installed = mo2::is_installed(&layout);
    let skse_installed = skse::is_installed(&layout);
    let profile_ready = mo2::PROFILE_INIS.iter().all(|f| layout.profile().join(f).is_file());
    let ready =
        stock_game.as_ref().is_some_and(|s| s.is_target_version) && mo2_installed && skse_installed && profile_ready;

    let steps = StepId::ALL
        .iter()
        .map(|&id| {
            let record = state.steps.get(&id);
            StepView {
                id,
                title: id.title(),
                status: record.map(|r| r.status).unwrap_or_default(),
                finished_at: record.and_then(|r| r.finished_at),
                message: record.and_then(|r| r.message.clone()),
            }
        })
        .collect();

    StatusReport {
        app_version: env!("CARGO_PKG_VERSION"),
        target_version: TARGET_GAME_VERSION.to_string(),
        skse_version: SKSE_VERSION,
        settings: settings.clone(),
        settings_path: settings::settings_path(),
        paths: layout.paths(),
        source_game,
        source_error,
        stock_game,
        steps,
        mo2_installed,
        mo2_version: mo2::installed_version(&layout).or(state.mo2_version.clone()),
        skse_installed,
        profile_ready,
        stock_manifest_files: snapshot::load(&layout).map(|m| m.files.len()),
        quarantined: state.quarantined.clone(),
        applied_tweaks: state.applied_tweaks.clone(),
        steam_installed: steam::steam_root().is_some_and(|r| r.join("steam.exe").is_file()),
        steam_running: steam::is_steam_running(),
        steam_app_fully_installed: steam_app.as_ref().is_some_and(|a| a.is_fully_installed()),
        steam_app,
        nexus_key_stored: crate::nexus::has_stored_key(),
        ready,
    }
}
