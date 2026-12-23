//! Sovngarde desktop shell.
//!
//! A thin layer over `sovngarde-core`: every `#[tauri::command]` here maps to one
//! core call. Pipeline events stream to the webview on `sovngarde://event`, and
//! `sovngarde://run-finished` fires when a run ends, `sovngarde://game-test` gives the startup
//! test's phase, `sovngarde://update` the self-update's status, and `sovngarde://close-requested`
//! when the window is closed while the game runs (the webview asks what to do). Closing
//! Sovngarde closes this workspace's Mod Organizer 2. The frontend's typed client
//! for these commands lives in `src/lib/backend.ts` — keep both in sync.

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use serde::Serialize;
use sovngarde_core::downgrade::LoginSurface;
use sovngarde_core::events::{PipelineEvent, Reporter, StepContext, StepId};
use sovngarde_core::listoptions;
use sovngarde_core::modlist::{self, ModlistStatus};
use sovngarde_core::nexus::{self, NexusAccount};
use sovngarde_core::pgpatcher;
use sovngarde_core::pipeline::{self, RunOptions};
use sovngarde_core::settings::{self, Settings};
use sovngarde_core::snapshot::{self, VerifyReport};
use sovngarde_core::status::{self, StatusReport};
use sovngarde_core::steam_console::{self, ConsoleStatus};
use sovngarde_core::tweaks::{self, TweakState};
use sovngarde_core::update::{self, UpdateStatus};
use sovngarde_core::workspace::Layout;
use sovngarde_core::{
    builds, constants, context, gametest, graphics, launch, listfeed, lod, manifest, steam, vcruntime,
};
use tauri::{AppHandle, Emitter, Manager, State, WindowEvent};
use tauri_plugin_opener::OpenerExt;

const EVENT_CHANNEL: &str = "sovngarde://event";
const RUN_FINISHED_CHANNEL: &str = "sovngarde://run-finished";
const CLOSE_REQUESTED_CHANNEL: &str = "sovngarde://close-requested";
const GAME_TEST_CHANNEL: &str = "sovngarde://game-test";
const WORLD_TEST_CHANNEL: &str = "sovngarde://world-test";
const UPDATE_CHANNEL: &str = "sovngarde://update";
const LIST_UPDATE_CHANNEL: &str = "sovngarde://list-update";

/// How long MO2 gets to close by itself before it is ended.
const MO2_CLOSE_TIMEOUT: Duration = Duration::from_secs(15);
/// How often a hidden Sovngarde looks whether the game has quit.
const GAME_EXIT_POLL: Duration = Duration::from_secs(2);
/// The first update check waits for the window to settle; later ones come this often.
const UPDATE_FIRST_CHECK: Duration = Duration::from_secs(4);
const UPDATE_INTERVAL: Duration = Duration::from_secs(6 * 60 * 60);
/// The first list check comes a little after the app's, so the two don't start together.
const LIST_FIRST_CHECK: Duration = Duration::from_secs(8);

type CommandResult<T> = Result<T, String>;

#[derive(Default)]
struct AppState {
    /// Cancellation flag of the run in progress, if any.
    run: Mutex<Option<Arc<AtomicBool>>>,
    /// Set once MO2 is closed and the app is exiting, so the window may close.
    quitting: AtomicBool,
    /// Cancellation flag of a pending "close when I quit the game", if any.
    quit_after_game: Mutex<Option<Arc<AtomicBool>>>,
    /// Cancellation flag of the startup or in-world test in progress, if any. One test at a time: both
    /// start the game.
    game_test: Mutex<Option<Arc<AtomicBool>>>,
}

/// The self-update (`sovngarde_core::update`): its status, and the verified setup once one is downloaded.
struct Updates {
    status: Mutex<UpdateStatus>,
    setup: Mutex<Option<PathBuf>>,
    /// One check at a time.
    checking: AtomicBool,
    /// Set once "Restart and update" started the setup, so quitting doesn't start it again.
    applying: AtomicBool,
}

impl Updates {
    fn new() -> Self {
        Updates {
            status: Mutex::new(UpdateStatus::initial()),
            setup: Mutex::new(None),
            checking: AtomicBool::new(false),
            applying: AtomicBool::new(false),
        }
    }
}

/// Why "Restart and update" has to wait.
#[derive(Clone, Copy, Serialize)]
#[serde(rename_all = "camelCase")]
enum UpdateBlocker {
    /// A setup step is running.
    Run,
    /// Skyrim is running: updating closes Mod Organizer 2.
    Game,
    /// A game test is running.
    Test,
}

/// Forwards pipeline events to the webview.
struct WebviewReporter {
    app: AppHandle,
}

impl Reporter for WebviewReporter {
    fn emit(&self, event: PipelineEvent) {
        let _ = self.app.emit(EVENT_CHANNEL, &event);
    }
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct RunFinished {
    steps: Vec<StepId>,
    ok: bool,
    cancelled: bool,
    error: Option<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct BridgeInfo {
    /// The desktop executable; `<exe> mcp` starts the MCP server.
    executable: PathBuf,
    claude_command: String,
    mcp_json: String,
    context_file: PathBuf,
}

/// Run blocking core work off the async runtime and stringify errors for JS.
async fn blocking<T, F>(work: F) -> CommandResult<T>
where
    T: Send + 'static,
    F: FnOnce() -> sovngarde_core::Result<T> + Send + 'static,
{
    tauri::async_runtime::spawn_blocking(work).await.map_err(|e| e.to_string())?.map_err(|e| e.to_string())
}

fn layout() -> Layout {
    Layout::new(&settings::load().workspace_root)
}

fn primary_resolution(app: &AppHandle) -> Option<(u32, u32)> {
    let window = app.get_webview_window("main")?;
    let monitor = window.primary_monitor().ok().flatten()?;
    let size = monitor.size();
    Some((size.width, size.height))
}

#[tauri::command]
async fn get_status() -> CommandResult<StatusReport> {
    blocking(|| Ok(status::collect(&settings::load()))).await
}

#[tauri::command]
async fn save_settings(settings: Settings) -> CommandResult<StatusReport> {
    blocking(move || {
        // The Nexus account is owned by nexus_connect / nexus_disconnect.
        let mut next = settings;
        next.nexus = settings::load().nexus;
        settings::save(&next)?;
        Ok(status::collect(&next))
    })
    .await
}

#[tauri::command]
fn is_running(state: State<'_, AppState>) -> bool {
    state.run.lock().map(|r| r.is_some()).unwrap_or(false)
}

#[tauri::command]
fn start_setup(
    app: AppHandle,
    state: State<'_, AppState>,
    steps: Vec<StepId>,
    change_saves: Option<bool>,
) -> CommandResult<()> {
    let cancel = {
        let mut run = state.run.lock().map_err(|e| e.to_string())?;
        if run.is_some() {
            return Err("A setup run is already in progress.".into());
        }
        let cancel = Arc::new(AtomicBool::new(false));
        *run = Some(cancel.clone());
        cancel
    };
    let options = RunOptions {
        screen_resolution: primary_resolution(&app),
        login_surface: LoginSurface::App,
        change_saves: change_saves.unwrap_or(false),
    };
    std::thread::spawn(move || {
        let settings = settings::load();
        let reporter = Arc::new(WebviewReporter { app: app.clone() });
        let result = pipeline::run_steps(&steps, &settings, &options, reporter, cancel.clone());
        if let Some(state) = app.try_state::<AppState>()
            && let Ok(mut run) = state.run.lock()
        {
            *run = None;
        }
        let cancelled = matches!(result, Err(sovngarde_core::Error::Cancelled));
        let _ = app.emit(
            RUN_FINISHED_CHANNEL,
            RunFinished { steps, ok: result.is_ok(), cancelled, error: result.err().map(|e| e.to_string()) },
        );
    });
    Ok(())
}

#[tauri::command]
fn cancel_setup(state: State<'_, AppState>) {
    if let Ok(run) = state.run.lock()
        && let Some(flag) = run.as_ref()
    {
        flag.store(true, Ordering::Relaxed);
    }
}

#[tauri::command]
async fn list_tweaks() -> CommandResult<Vec<TweakState>> {
    blocking(|| tweaks::list(&layout())).await
}

#[tauri::command]
async fn set_tweaks(enable: Vec<String>, disable: Vec<String>) -> CommandResult<Vec<TweakState>> {
    blocking(move || {
        let settings = settings::load();
        tweaks::set(&Layout::new(&settings.workspace_root), settings.graphics_preset, &enable, &disable)
    })
    .await
}

/// The installed list's mods and plugins, and the release candidate's, side by side.
#[tauri::command]
async fn list_builds() -> CommandResult<builds::Builds> {
    blocking(|| Ok(builds::overview(&layout()))).await
}

#[tauri::command]
async fn read_ini(file: String) -> CommandResult<String> {
    blocking(move || tweaks::read_file(&layout(), &file)).await
}

#[tauri::command]
async fn ai_context() -> CommandResult<String> {
    blocking(|| Ok(context::markdown(&status::collect(&settings::load())))).await
}

#[tauri::command]
async fn verify_stock(app: AppHandle) -> CommandResult<VerifyReport> {
    blocking(move || {
        let ctx = StepContext::new(StepId::Seal, Arc::new(WebviewReporter { app }), Arc::new(AtomicBool::new(false)));
        snapshot::verify(&ctx, &layout())
    })
    .await
}

#[tauri::command]
async fn play_game() -> CommandResult<()> {
    blocking(|| launch::play(&layout())).await
}

/// Play the release candidate: the curation lab's Curation profile.
#[tauri::command]
async fn play_candidate() -> CommandResult<()> {
    blocking(|| launch::play_candidate(&layout())).await
}

/// Take the test slot: only one game test runs at a time.
fn claim_test(state: &AppState) -> CommandResult<Arc<AtomicBool>> {
    let mut slot = state.game_test.lock().map_err(|e| e.to_string())?;
    if slot.is_some() {
        return Err("A game test is already running.".into());
    }
    let cancel = Arc::new(AtomicBool::new(false));
    *slot = Some(cancel.clone());
    Ok(cancel)
}

/// The startup test (`gametest`): start a build, wait for the main menu, close it, report. Its
/// phases stream on `sovngarde://game-test`.
#[tauri::command]
async fn test_game(app: AppHandle, state: State<'_, AppState>, candidate: bool) -> CommandResult<gametest::Report> {
    let cancel = claim_test(&state)?;
    let build = if candidate { gametest::Build::Candidate } else { gametest::Build::List };
    let result = blocking(move || {
        let progress = |phase: gametest::Phase| {
            let _ = app.emit(GAME_TEST_CHANNEL, phase);
        };
        gametest::run(&layout(), build, &progress, &cancel)
    })
    .await;
    if let Ok(mut slot) = state.game_test.lock() {
        *slot = None;
    }
    result
}

/// The in-world test (`gametest::world`): a throwaway game visits places and shows NPCs, then its save is
/// loaded. Its progress streams on `sovngarde://world-test`.
#[tauri::command]
async fn test_world(
    app: AppHandle,
    state: State<'_, AppState>,
    candidate: bool,
) -> CommandResult<gametest::world::WorldReport> {
    let cancel = claim_test(&state)?;
    let build = if candidate { gametest::Build::Candidate } else { gametest::Build::List };
    let result = blocking(move || {
        let progress = |p: &gametest::world::WorldProgress| {
            let _ = app.emit(WORLD_TEST_CHANNEL, p);
        };
        gametest::world::run(&layout(), build, &Default::default(), &progress, &cancel)
    })
    .await;
    if let Ok(mut slot) = state.game_test.lock() {
        *slot = None;
    }
    result
}

/// The latest in-world test of a build, if any.
#[tauri::command]
async fn last_world_test(candidate: bool) -> CommandResult<Option<gametest::world::WorldReport>> {
    let build = if candidate { gametest::Build::Candidate } else { gametest::Build::List };
    blocking(move || Ok(gametest::world::latest(&layout(), build))).await
}

/// Open the latest in-world test's screenshots folder, or one screenshot in it.
#[tauri::command]
fn open_world_shots(app: AppHandle, candidate: bool, file: Option<String>) -> CommandResult<()> {
    let layout = layout();
    let build = if candidate { gametest::Build::Candidate } else { gametest::Build::List };
    let report = gametest::world::latest(&layout, build).ok_or("No in-world test has run yet.")?;
    let dir = gametest::world::shots_dir(&layout, &report).ok_or("This run's screenshots are no longer kept.")?;
    let path = match file {
        Some(name) if manifest::is_safe_name(&name) && report.screenshots.contains(&name) => dir.join(name),
        Some(name) => return Err(format!("{name} is not one of this run's screenshots")),
        None => dir,
    };
    if !path.exists() {
        return Err(format!("{} does not exist", path.display()));
    }
    app.opener().open_path(path.to_string_lossy(), None::<&str>).map_err(|e| e.to_string())
}

/// Stop the startup or in-world test: the game closes, and the test ends with "Operation cancelled".
#[tauri::command]
fn cancel_game_test(state: State<'_, AppState>) {
    if let Ok(slot) = state.game_test.lock()
        && let Some(cancel) = slot.as_ref()
    {
        cancel.store(true, Ordering::Relaxed);
    }
}

/// The latest startup test of a build, if any.
#[tauri::command]
async fn last_game_test(candidate: bool) -> CommandResult<Option<gametest::Report>> {
    let build = if candidate { gametest::Build::Candidate } else { gametest::Build::List };
    blocking(move || Ok(gametest::latest(&layout(), build))).await
}

#[tauri::command]
async fn open_mo2() -> CommandResult<()> {
    blocking(|| launch::open_mo2(&layout())).await
}

/// Whether this workspace's MO2 and game are running.
#[tauri::command]
async fn play_session() -> CommandResult<launch::PlaySession> {
    blocking(|| Ok(launch::session(&layout()))).await
}

/// Minimize the window now and exit, closing MO2, once the game has quit. The answer to the
/// close prompt shown while the game runs (closing MO2 under the game takes its mods away).
/// The window stays on the taskbar, so the player can come back and cancel.
#[tauri::command]
fn quit_after_game(app: AppHandle, state: State<'_, AppState>) -> CommandResult<()> {
    let cancel = {
        let mut pending = state.quit_after_game.lock().map_err(|e| e.to_string())?;
        if pending.is_some() {
            None
        } else {
            let cancel = Arc::new(AtomicBool::new(false));
            *pending = Some(cancel.clone());
            Some(cancel)
        }
    };
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.minimize();
    }
    let Some(cancel) = cancel else { return Ok(()) };
    std::thread::spawn(move || {
        let layout = layout();
        if launch::wait_for_game_exit(&layout, GAME_EXIT_POLL, &cancel) {
            quit(&app, &layout);
        }
    });
    Ok(())
}

/// Keep Sovngarde open after all (cancels `quit_after_game`).
#[tauri::command]
fn cancel_quit_after_game(state: State<'_, AppState>) {
    if let Ok(mut pending) = state.quit_after_game.lock()
        && let Some(cancel) = pending.take()
    {
        cancel.store(true, Ordering::Relaxed);
    }
}

/// Close this workspace's MO2, then exit. A downloaded update installs silently once the app is gone.
fn quit(app: &AppHandle, layout: &Layout) {
    launch::close_mo2(layout, MO2_CLOSE_TIMEOUT);
    install_update_on_exit(app);
    app.state::<AppState>().quitting.store(true, Ordering::SeqCst);
    app.exit(0);
}

/// Start the silent setup for a downloaded update, unless "Restart and update" already started one.
fn install_update_on_exit(app: &AppHandle) {
    let updates = app.state::<Updates>();
    if updates.applying.load(Ordering::SeqCst) {
        return;
    }
    let setup = updates.setup.lock().ok().and_then(|s| s.clone());
    if let Some(setup) = setup {
        let _ = update::launch_setup(&setup, &update::setup_args(std::process::id(), false, ""));
    }
}

/// One update check; its status changes go to the webview on `sovngarde://update`.
fn check_for_update(app: &AppHandle) {
    let updates = app.state::<Updates>();
    if updates.checking.swap(true, Ordering::SeqCst) {
        return;
    }
    let status = updates.status.lock().map(|s| s.clone()).unwrap_or_else(|_| UpdateStatus::initial());
    let ready = updates.setup.lock().ok().and_then(|s| s.clone());
    let publish = |next: &UpdateStatus| {
        if let Ok(mut current) = updates.status.lock() {
            *current = next.clone();
        }
        let _ = app.emit(UPDATE_CHANNEL, next);
    };
    let setup = update::check(status, ready, &AtomicBool::new(false), &publish);
    if let Ok(mut slot) = updates.setup.lock() {
        *slot = setup;
    }
    updates.checking.store(false, Ordering::SeqCst);
}

/// Check at start and every few hours, in the installed app only.
fn start_update_checks(app: AppHandle) {
    let enabled = app.state::<Updates>().status.lock().map(|s| s.enabled()).unwrap_or(false);
    if !enabled {
        return;
    }
    std::thread::spawn(move || {
        std::thread::sleep(UPDATE_FIRST_CHECK);
        loop {
            check_for_update(&app);
            std::thread::sleep(UPDATE_INTERVAL);
        }
    });
}

/// Look for a newer list at start and every few hours, in every build with a signing key (`tauri dev` too).
/// A new one goes to the webview on `sovngarde://list-update`; the player installs it from the Mod list stage.
fn start_list_checks(app: AppHandle) {
    if update::public_key().is_none() {
        return;
    }
    std::thread::spawn(move || {
        std::thread::sleep(LIST_FIRST_CHECK);
        loop {
            // Offline, or no list published yet: try again next time.
            if let Ok(check) = listfeed::fetch()
                && check.changed
            {
                let _ = app.emit(LIST_UPDATE_CHANNEL, &check);
            }
            std::thread::sleep(UPDATE_INTERVAL);
        }
    });
}

#[tauri::command]
fn update_status(updates: State<'_, Updates>) -> UpdateStatus {
    updates.status.lock().map(|s| s.clone()).unwrap_or_else(|_| UpdateStatus::initial())
}

/// "Check now": the result comes on `sovngarde://update`.
#[tauri::command]
fn update_check(app: AppHandle) {
    let enabled = app.state::<Updates>().status.lock().map(|s| s.enabled()).unwrap_or(false);
    if enabled {
        std::thread::spawn(move || check_for_update(&app));
    }
}

/// "Restart and update": start the setup's window, then close MO2 and exit. The setup waits for the app to
/// exit, installs, and opens the new version. Returns what has to finish first, if anything.
#[tauri::command]
async fn update_apply(app: AppHandle, language: String) -> CommandResult<Option<UpdateBlocker>> {
    {
        let state = app.state::<AppState>();
        if state.run.lock().map(|r| r.is_some()).unwrap_or(false) {
            return Ok(Some(UpdateBlocker::Run));
        }
        if state.game_test.lock().map(|t| t.is_some()).unwrap_or(false) {
            return Ok(Some(UpdateBlocker::Test));
        }
    }
    if blocking(|| Ok(launch::session(&layout()))).await?.game_running {
        return Ok(Some(UpdateBlocker::Game));
    }
    let setup = app.state::<Updates>().setup.lock().ok().and_then(|s| s.clone()).ok_or("No update is ready yet.")?;
    let language = if language == "pt-BR" { "pt-BR" } else { "en-US" };
    update::launch_setup(&setup, &update::setup_args(std::process::id(), true, language)).map_err(|e| e.to_string())?;
    app.state::<Updates>().applying.store(true, Ordering::SeqCst);
    std::thread::spawn(move || {
        if let Some(window) = app.get_webview_window("main") {
            let _ = window.hide();
        }
        quit(&app, &layout());
    });
    Ok(None)
}

/// The window's close button: close MO2 too, unless the game is running through it, in
/// which case the webview asks first (`quit_after_game`, or stay open).
fn on_close_requested(window: &tauri::Window, api: &tauri::CloseRequestApi) {
    let app = window.app_handle().clone();
    if app.state::<AppState>().quitting.load(Ordering::SeqCst) {
        return;
    }
    api.prevent_close();
    let window = window.clone();
    std::thread::spawn(move || {
        let layout = layout();
        let session = launch::session(&layout);
        if session.game_running && session.mo2_running {
            let _ = app.emit(CLOSE_REQUESTED_CHANNEL, ());
        } else {
            let _ = window.hide();
            quit(&app, &layout);
        }
    });
}

/// Open one of the workspace folders in Explorer, or PGPatcher's log in the default app. Only known paths are allowed.
#[tauri::command]
fn open_folder(app: AppHandle, which: String) -> CommandResult<()> {
    let layout = layout();
    let path = match which.as_str() {
        "workspace" => layout.root.clone(),
        "stock" => layout.stock_game(),
        "mo2" => layout.mo2(),
        "profile" => layout.profile(),
        "downloads" => layout.downloads(),
        "quarantine" => layout.quarantine(),
        "backups" => layout.backups(),
        "overwrite" => layout.mo2().join("overwrite"),
        // The profile keeps its own saves (MO2's local saves).
        "saves" => layout.profile().join("saves"),
        "skseLogs" => gametest::skse_log_dir().ok_or("The Documents folder was not found.")?,
        "pgpatcherLog" => pgpatcher::log_path(&layout),
        "source" => pipeline::detect_source(&settings::load()).map_err(|e| e.to_string())?.path,
        other => return Err(format!("Unknown folder '{other}'")),
    };
    if !path.exists() {
        return Err(format!("{} does not exist yet", path.display()));
    }
    app.opener().open_path(path.to_string_lossy(), None::<&str>).map_err(|e| e.to_string())
}

/// Open a log the startup test's report names, in the default app. Only logs in SKSE's log folder.
#[tauri::command]
fn open_game_log(app: AppHandle, name: String) -> CommandResult<()> {
    let path = gametest::log_path(&name).ok_or_else(|| format!("{name} is not in SKSE's log folder"))?;
    app.opener().open_path(path.to_string_lossy(), None::<&str>).map_err(|e| e.to_string())
}

/// Steam client actions for Skyrim SE (install, run once, store pages).
#[tauri::command]
fn open_steam(app: AppHandle, action: String) -> CommandResult<()> {
    let id = constants::SKYRIM_SE_APP_ID;
    let url = match action.as_str() {
        "install" => format!("steam://install/{id}"),
        "run" => format!("steam://rungameid/{id}"),
        "validate" => format!("steam://validate/{id}"),
        "console" => steam_console::CONSOLE_URL.to_string(),
        "store" => format!("https://store.steampowered.com/app/{id}/"),
        "anniversary-store" => format!("https://store.steampowered.com/app/{}/", constants::SKYRIM_AE_UPGRADE_APP_ID),
        "download-steam" => "https://store.steampowered.com/about/".to_string(),
        other => return Err(format!("Unknown Steam action '{other}'")),
    };
    app.opener().open_url(url, None::<&str>).map_err(|e| e.to_string())
}

/// Where each 1.5.97 depot stands in the Steam client's console download.
#[tauri::command]
async fn steam_console_status() -> CommandResult<ConsoleStatus> {
    blocking(|| Ok(steam_console::status(steam::steam_root().as_deref()))).await
}

/// The player opened Game options: the list's new settings are no longer new.
#[tauri::command]
async fn mark_list_options_seen() -> CommandResult<StatusReport> {
    blocking(move || {
        listoptions::mark_seen(&layout())?;
        Ok(status::collect(&settings::load()))
    })
    .await
}

/// This PC's monitor and graphics card, the graphics plan Play writes, and what each profile has.
#[tauri::command]
async fn graphics_info(settings: Settings) -> CommandResult<graphics::GraphicsInfo> {
    // The settings the screen shows, which may not be saved yet.
    blocking(move || Ok(graphics::info(&layout(), &settings))).await
}

/// Windows' advanced display settings, where the monitor's refresh rate is set.
#[tauri::command]
fn open_display_settings(app: AppHandle) -> CommandResult<()> {
    app.opener().open_url("ms-settings:display-advanced", None::<&str>).map_err(|e| e.to_string())
}

/// The curated list compiled into the app and what is installed of it.
#[tauri::command]
async fn modlist_status() -> CommandResult<ModlistStatus> {
    blocking(|| Ok(modlist::status(&layout(), &listfeed::current()?))).await
}

/// Open a documentation / account page in the browser (allow-listed hosts only).
#[tauri::command]
fn open_link(app: AppHandle, url: String) -> CommandResult<()> {
    const ALLOWED: [&str; 8] = [
        "https://www.nexusmods.com/",
        "https://next.nexusmods.com/",
        "https://github.com/",
        "https://store.steampowered.com/",
        "https://help.steampowered.com/",
        vcruntime::DOWNLOAD_URL,
        lod::world::DOTNET_URL,
        "https://dyndolod.info/",
    ];
    if !ALLOWED.iter().any(|prefix| url.starts_with(prefix)) {
        return Err("This link is not on Sovngarde's allow-list.".into());
    }
    app.opener().open_url(url, None::<&str>).map_err(|e| e.to_string())
}

#[tauri::command]
fn screen_resolution(app: AppHandle) -> Option<(u32, u32)> {
    primary_resolution(&app)
}

#[tauri::command]
fn bridge_info() -> CommandResult<BridgeInfo> {
    let executable = std::env::current_exe().map_err(|e| e.to_string())?;
    let exe = executable.display().to_string();
    let mcp_json = serde_json::to_string_pretty(&serde_json::json!({
        "mcpServers": { "sovngarde": { "command": exe, "args": ["mcp"] } }
    }))
    .map_err(|e| e.to_string())?;
    Ok(BridgeInfo {
        claude_command: format!("claude mcp add sovngarde -- \"{exe}\" mcp"),
        mcp_json,
        context_file: layout().ai_context_file(),
        executable,
    })
}

#[tauri::command]
async fn nexus_connect(api_key: String, share_with_mo2: bool) -> CommandResult<NexusAccount> {
    blocking(move || {
        let account = nexus::connect(&api_key, share_with_mo2)?;
        let mut s = settings::load();
        s.nexus = Some(account.clone());
        settings::save(&s)?;
        Ok(account)
    })
    .await
}

#[tauri::command]
async fn nexus_disconnect() -> CommandResult<()> {
    blocking(|| {
        let mut s = settings::load();
        nexus::disconnect(s.nexus.as_ref());
        s.nexus = None;
        settings::save(&s)
    })
    .await
}

pub fn run() {
    // The setup waits while this is held (and the MCP server, which doesn't hold it, keeps running).
    update::hold_app_mutex();
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .manage(AppState::default())
        .manage(Updates::new())
        .setup(|app| {
            start_update_checks(app.handle().clone());
            start_list_checks(app.handle().clone());
            Ok(())
        })
        .on_window_event(|window, event| {
            if let WindowEvent::CloseRequested { api, .. } = event {
                on_close_requested(window, api);
            }
        })
        .invoke_handler(tauri::generate_handler![
            get_status,
            save_settings,
            is_running,
            start_setup,
            cancel_setup,
            list_tweaks,
            set_tweaks,
            list_builds,
            read_ini,
            ai_context,
            verify_stock,
            play_game,
            play_candidate,
            test_game,
            cancel_game_test,
            last_game_test,
            test_world,
            last_world_test,
            open_world_shots,
            open_mo2,
            play_session,
            quit_after_game,
            cancel_quit_after_game,
            open_folder,
            open_game_log,
            open_steam,
            steam_console_status,
            modlist_status,
            graphics_info,
            mark_list_options_seen,
            open_display_settings,
            open_link,
            screen_resolution,
            bridge_info,
            nexus_connect,
            nexus_disconnect,
            update_status,
            update_check,
            update_apply,
        ])
        .run(tauri::generate_context!())
        .expect("error while running Sovngarde");
}
