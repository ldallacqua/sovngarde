//! One-call snapshot of everything Sovngarde knows. Used by the desktop UI, the
//! CLI (`sovngarde status --json`) and the MCP `get_status` tool.

use std::path::PathBuf;

use chrono::{DateTime, Utc};
use serde::Serialize;

use crate::constants::{MO2_PROFILE, SKSE_VERSION, TARGET_GAME_VERSION};
use crate::events::{StepId, StepStatus};
use crate::game::{self, GameInstall, GameStore};
use crate::listfeed;
use crate::listoptions;
use crate::lod;
use crate::mo2;
use crate::modlist;
use crate::pipeline;
use crate::rootbuilder;
use crate::settings::{self, Settings};
use crate::skse;
use crate::snapshot;
use crate::steam;
use crate::vcruntime;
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
    pub mo2_configured: bool,
    pub mo2_version: Option<String>,
    pub skse_installed: bool,
    /// Root Builder, the MO2 plugin that deploys mods' `Root/` folders (SKSE's loader) while the game runs.
    pub root_builder_installed: bool,
    pub root_builder_version: Option<String>,
    pub profile_ready: bool,
    /// Version of the curated list this app offers: the one compiled in, or a newer one published since
    /// (`listfeed`).
    pub modlist_version: Option<String>,
    /// List version recorded as installed (`.sovngarde/modlist.lock.json`).
    pub modlist_installed_version: Option<String>,
    /// Every mod of the list is installed with the pinned file, and the load order is current.
    pub modlist_up_to_date: bool,
    /// A list is installed and whole, maybe an older version than the one offered.
    pub modlist_installed: bool,
    /// The offered list is newer than the installed one: what updating does.
    pub modlist_update: Option<listfeed::ListUpdate>,
    /// A published list needs a newer Sovngarde.
    pub modlist_needs_app: Option<listfeed::NeedsApp>,
    /// The installed list's PGPatcher output, for the journey and the Ready screen. None: no list is installed, an
    /// older one is (its update runs PGPatcher), or the list doesn't run it.
    pub pgpatcher: Option<crate::pgpatcher::OutputState>,
    /// The distant world of the installed list (`lod`). None: the list doesn't make one, or needs an update first.
    pub distant_world: Option<lod::world::View>,
    /// The Visual C++ runtime the list's SKSE plugins need.
    pub vc_runtime: vcruntime::VcRuntime,
    /// The list's settings, as Game options show them (`listoptions`).
    pub list_options: Vec<listoptions::OptionState>,
    pub stock_manifest_files: Option<usize>,
    pub quarantined: Vec<String>,
    pub applied_tweaks: Vec<String>,
    /// Steam itself is installed on this machine.
    pub steam_installed: bool,
    pub steam_running: bool,
    /// Skyrim SE as Steam sees it (present even while it is still downloading).
    pub steam_app: Option<steam::SteamApp>,
    pub steam_app_fully_installed: bool,
    /// Presence of the files listed in the source game's Skyrim.ccc.
    pub anniversary_files: Option<game::AnniversaryFiles>,
    /// The curation lab's release candidate, when there is one (curators only).
    pub candidate: Option<crate::lab::Candidate>,
    /// A Nexus Mods API key is stored in Windows Credential Manager.
    pub nexus_key_stored: bool,
    pub ready: bool,
}

pub fn collect(settings: &Settings) -> StatusReport {
    let layout = Layout::new(&settings.workspace_root);
    let state = WorkspaceState::load(&layout);
    let steam_app = steam::find_skyrim_se();
    let (source_game, source_error) = match pipeline::detect_source_with_app(settings, steam_app.as_ref()) {
        Ok(g) => (Some(g), None),
        Err(e) => (None, Some(e.to_string())),
    };
    let stock_dir = layout.stock_game();
    let stock_game =
        game::looks_like_skyrim_se(&stock_dir).then(|| game::inspect(&stock_dir, GameStore::Workspace).ok()).flatten();
    let anniversary_files = settings
        .game_path_override
        .as_deref()
        .or_else(|| steam_app.as_ref().map(|app| app.install_path.as_path()))
        .and_then(game::anniversary_files);
    let mo2_installed = mo2::is_installed(&layout);
    let mo2_configured = mo2_installed && layout.mo2_ini().is_file();
    let skse_installed = skse::is_installed(&layout);
    let root_builder_installed = rootbuilder::is_installed(&layout);
    let profile_ready = crate::tweaks::profile_ready(&layout);
    let offered = listfeed::current().ok();
    let modlist = offered.as_ref().map(|m| modlist::status(&layout, m));
    let modlist_up_to_date = modlist.as_ref().is_some_and(|m| m.up_to_date);
    let modlist_installed = modlist::is_installed(&layout);
    let pgpatcher = modlist
        .as_ref()
        .filter(|m| modlist_installed && m.installed_version.as_deref() == Some(m.version.as_str()))
        .and_then(|m| m.pgpatcher.as_ref())
        .map(crate::pgpatcher::View::state);
    // Only of the list that is installed whole: an update comes first.
    let distant_world = offered
        .as_ref()
        .filter(|_| modlist.as_ref().is_some_and(|m| m.mods_current))
        .and_then(|m| m.lod.as_ref())
        .and_then(|spec| {
            let quality = lod::Quality::for_preset(settings.graphics_preset.concrete());
            lod::world::view(&layout, MO2_PROFILE, spec, quality).ok()
        });
    let vc_runtime = vcruntime::check();
    // A newer list doesn't stop Play: the player updates when they choose.
    let ready = stock_game.as_ref().is_some_and(|s| s.is_target_version)
        && mo2_configured
        && root_builder_installed
        && skse_installed
        && profile_ready
        && vc_runtime.ok
        && (modlist_up_to_date || modlist_installed);

    let steps = StepId::ALL
        .iter()
        .map(|&id| {
            let record = state.steps.get(&id).filter(|record| {
                id != StepId::Finalize
                    || record.status != StepStatus::Failed
                    || (ready
                        && !record.message.as_deref().is_some_and(|message| message.contains("Not ready yet:"))
                        && !state.steps.iter().any(|(&step, earlier)| {
                            !matches!(step, StepId::Finalize | StepId::DistantWorld)
                                && earlier.finished_at > record.finished_at
                        }))
            });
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
        mo2_configured,
        mo2_version: mo2::installed_version(&layout).or(state.mo2_version.clone()),
        skse_installed,
        root_builder_installed,
        root_builder_version: rootbuilder::installed_version(&layout),
        profile_ready,
        modlist_version: modlist.as_ref().map(|m| m.version.clone()),
        modlist_installed_version: modlist.and_then(|m| m.installed_version),
        modlist_up_to_date,
        modlist_installed,
        modlist_update: offered.as_ref().and_then(|m| listfeed::pending_update(&layout, m)),
        modlist_needs_app: listfeed::needs_app(),
        pgpatcher,
        distant_world,
        vc_runtime,
        list_options: listoptions::states(&layout, settings, offered.as_ref()),
        stock_manifest_files: snapshot::load(&layout).map(|m| m.files.len()),
        quarantined: state.quarantined.clone(),
        applied_tweaks: state.applied_tweaks.clone(),
        steam_installed: steam::steam_root().is_some_and(|r| r.join("steam.exe").is_file()),
        steam_running: steam::is_steam_running(),
        steam_app_fully_installed: steam_app.as_ref().is_some_and(|a| a.is_fully_installed()),
        steam_app,
        anniversary_files,
        candidate: crate::lab::candidate(&layout),
        nexus_key_stored: crate::nexus::has_stored_key(),
        ready,
    }
}
