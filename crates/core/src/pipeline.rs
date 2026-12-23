//! The setup pipeline: ordered, idempotent steps.
//!
//! Every step can be re-run safely. A step either does its work, reports that the
//! work is already done (`Skipped`), or fails with an actionable message. Results
//! are recorded in `sovngarde.json`.
//!
//! To add a step: add a variant to [`StepId`] (in order), implement a `step_*`
//! function here, wire it in [`run_step`], and document it in `docs/PIPELINE.md`.

use std::sync::Arc;
use std::sync::atomic::AtomicBool;

use crate::compat;
use crate::constants::*;
use crate::copy;
use crate::downgrade::{self, LoginSurface};
use crate::download::human_bytes;
use crate::events::{Reporter, StepContext, StepId, StepStatus};
use crate::game::{self, Edition, GameInstall, GameStore};
use crate::graphics;
use crate::listfeed;
use crate::listoptions;
use crate::lod;
use crate::manifest::Manifest;
use crate::mo2;
use crate::modlist;
use crate::nexus;
use crate::pgpatcher;
use crate::rootbuilder;
use crate::settings::{Settings, SteamLogin};
use crate::skse;
use crate::snapshot;
use crate::steam;
use crate::steam_console;
use crate::tweaks;
use crate::update;
use crate::vcruntime;
use crate::workspace::{Layout, WorkspaceState, is_within};
use crate::{Error, Result};

#[derive(Debug, Clone)]
pub struct RunOptions {
    /// Primary monitor resolution, used when the display settings say "auto".
    pub screen_resolution: Option<(u32, u32)>,
    /// Where the Steam sign-in for the downgrade happens.
    pub login_surface: LoginSurface,
    /// The player said yes to new distant world plugins on the saves they have (`lod::world`).
    pub change_saves: bool,
}

impl Default for RunOptions {
    fn default() -> Self {
        Self { screen_resolution: None, login_surface: LoginSurface::App, change_saves: false }
    }
}

/// Held while steps run so the desktop app, the CLI and the MCP server never run
/// the pipeline on the same workspace at the same time.
struct RunLock(#[allow(dead_code)] std::fs::File);

impl RunLock {
    fn acquire(layout: &Layout) -> Result<RunLock> {
        let path = layout.internal().join("run.lock");
        let file = std::fs::OpenOptions::new()
            .create(true)
            .truncate(false)
            .write(true)
            .open(&path)
            .map_err(|source| Error::Io { path: path.clone(), source })?;
        match file.try_lock() {
            Ok(()) => Ok(RunLock(file)),
            Err(std::fs::TryLockError::WouldBlock) => Err(Error::Precondition(
                "Another Sovngarde window or agent is already running setup steps on this workspace.".into(),
            )),
            Err(std::fs::TryLockError::Error(source)) => Err(Error::Io { path, source }),
        }
    }
}

struct Outcome {
    status: StepStatus,
    message: String,
}

fn done(message: impl Into<String>) -> Result<Outcome> {
    Ok(Outcome { status: StepStatus::Done, message: message.into() })
}

fn skipped(message: impl Into<String>) -> Result<Outcome> {
    Ok(Outcome { status: StepStatus::Skipped, message: message.into() })
}

/// A copy in MO2's Overwrite hid one of the list's settings files, and [`listoptions::apply`] moved it away.
fn log_overwrite_moves(ctx: &StepContext, applied: &listoptions::Applied) {
    if let Some(backup) = &applied.overwrite_backup {
        ctx.info(format!(
            "Moved MO2/{} to {}: it hid the list's settings",
            applied.moved_from_overwrite.join(", MO2/"),
            backup.display()
        ));
    }
}

/// Run `steps` in order, stopping at the first failure.
pub fn run_steps(
    steps: &[StepId],
    settings: &Settings,
    options: &RunOptions,
    reporter: Arc<dyn Reporter>,
    cancel: Arc<AtomicBool>,
) -> Result<()> {
    let layout = Layout::new(&settings.workspace_root);
    layout.ensure_dirs()?;
    let _lock = RunLock::acquire(&layout)?;
    for &step in steps {
        let mut state = WorkspaceState::load(&layout);
        if !matches!(step, StepId::Finalize | StepId::DistantWorld)
            && state.step_status(StepId::Finalize) == StepStatus::Failed
        {
            state.steps.remove(&StepId::Finalize);
            state.save(&layout)?;
        }
        let ctx = StepContext::new(step, reporter.clone(), cancel.clone());
        ctx.status(StepStatus::Running, None);
        ctx.info(format!("— {} —", step.title()));
        let result = ctx.check_cancelled().and_then(|_| run_step(step, settings, &layout, options, &ctx, &mut state));
        match result {
            Ok(outcome) => {
                state.record(step, outcome.status, Some(outcome.message.clone()));
                state.save(&layout)?;
                if outcome.status == StepStatus::Done {
                    ctx.success(&outcome.message);
                } else {
                    ctx.info(&outcome.message);
                }
                ctx.status(outcome.status, Some(outcome.message));
            }
            Err(err) => {
                let message = err.to_string();
                state.record(step, StepStatus::Failed, Some(message.clone()));
                let _ = state.save(&layout);
                ctx.error(&message);
                ctx.status(StepStatus::Failed, Some(message));
                return Err(err);
            }
        }
    }
    Ok(())
}

fn run_step(
    step: StepId,
    settings: &Settings,
    layout: &Layout,
    options: &RunOptions,
    ctx: &StepContext,
    state: &mut WorkspaceState,
) -> Result<Outcome> {
    match step {
        StepId::Detect => step_detect(settings, layout, ctx, state),
        StepId::StockCopy => step_stock_copy(settings, layout, ctx),
        StepId::Downgrade => step_downgrade(settings, layout, options, ctx),
        StepId::Seal => step_seal(layout, ctx, state),
        StepId::ModOrganizer => step_mod_organizer(layout, ctx, state),
        StepId::Skse => step_skse(settings, layout, ctx, state),
        StepId::Modlist => step_modlist(settings, layout, ctx),
        StepId::Ini => step_ini(settings, layout, options, ctx, state),
        StepId::Finalize => step_finalize(settings, layout, ctx),
        StepId::DistantWorld => step_distant_world(settings, layout, options, ctx),
    }
}

/// Find the source game: the configured override, or the Steam install.
pub fn detect_source(settings: &Settings) -> Result<GameInstall> {
    let app = steam::find_skyrim_se();
    detect_source_with_app(settings, app.as_ref())
}

pub(crate) fn detect_source_with_app(settings: &Settings, app: Option<&steam::SteamApp>) -> Result<GameInstall> {
    if let Some(path) = &settings.game_path_override {
        return game::inspect(path, GameStore::Manual);
    }
    match app {
        Some(app) => game::inspect(&app.install_path, GameStore::Steam),
        None => {
            Err(Error::GameNotFound("Install it with Steam (app 489830) or choose the game folder in Settings.".into()))
        }
    }
}

fn stock_install(layout: &Layout) -> Option<GameInstall> {
    let stock = layout.stock_game();
    game::looks_like_skyrim_se(&stock).then(|| game::inspect(&stock, GameStore::Workspace).ok()).flatten()
}

fn step_detect(settings: &Settings, layout: &Layout, ctx: &StepContext, state: &mut WorkspaceState) -> Result<Outcome> {
    match detect_source(settings) {
        Ok(source) => {
            let version = source.version.map(|v| v.to_string()).unwrap_or_else(|| "unknown".into());
            ctx.info(format!("Found Skyrim SE {version} at {}", source.path.display()));
            if source.edition == Edition::AnniversaryEdition {
                ctx.info(format!("Anniversary Edition content detected ({} CC plugins)", source.creation_club_plugins));
            } else {
                ctx.warn(ANNIVERSARY_REQUIRED);
            }
            if is_within(&layout.root, &source.path) || is_within(&source.path, &layout.root) {
                return Err(Error::Precondition(
                    "The workspace folder and the game folder overlap. Choose a separate workspace folder in Settings."
                        .into(),
                ));
            }
            let message = format!("Skyrim SE {version} ({:?}) — {}", source.store, human_bytes(source.size_bytes));
            state.source_game = Some(source);
            done(message)
        }
        Err(err) => match stock_install(layout) {
            Some(stock) => skipped(format!(
                "Source game not found, but the Stock Game already exists ({}).",
                stock.version.map(|v| v.to_string()).unwrap_or_default()
            )),
            None => Err(err),
        },
    }
}

fn step_stock_copy(settings: &Settings, layout: &Layout, ctx: &StepContext) -> Result<Outcome> {
    let stock = layout.stock_game();
    if stock_install(layout).is_some_and(|existing| existing.is_target_version) {
        return skipped("The Stock Game already exists and is on 1.5.97.");
    }
    let steam_app = steam::find_skyrim_se();
    let source = detect_source_with_app(settings, steam_app.as_ref())?;
    if is_within(&layout.root, &source.path) || is_within(&source.path, &layout.root) {
        return Err(Error::Precondition("The workspace folder and the game folder overlap.".into()));
    }
    if !steam_app.as_ref().is_some_and(steam::SteamApp::is_fully_installed)
        || source.edition != Edition::AnniversaryEdition
    {
        return Err(Error::Precondition(ANNIVERSARY_REQUIRED.into()));
    }
    if layout.root.to_string_lossy().to_lowercase().contains("program files") {
        ctx.warn("The workspace is inside Program Files; Windows permissions may interfere. C:\\Games is recommended.");
    }

    ctx.progress(None, "Scanning the game folder");
    let plan = copy::plan(&source.path)?;
    let already: u64 = plan
        .files
        .iter()
        .filter(|(rel, size)| std::fs::metadata(stock.join(rel)).map(|m| m.len() == *size).unwrap_or(false))
        .map(|(_, size)| *size)
        .sum();
    let needed = plan.total_bytes.saturating_sub(already);
    if let Ok(free) = fs4::available_space(&layout.root) {
        // Leave headroom for the downgrade download and MO2.
        let headroom = 2 * 1024 * 1024 * 1024;
        if free < needed + headroom {
            return Err(Error::Precondition(format!(
                "Not enough free space: {} needed (plus ~2 GB headroom), {} available on the workspace drive.",
                human_bytes(needed),
                human_bytes(free)
            )));
        }
    }
    ctx.info(format!(
        "Copying {} files ({}) from {} to {}",
        plan.files.len(),
        human_bytes(plan.total_bytes),
        source.path.display(),
        stock.display()
    ));
    let stats = copy::copy_tree(ctx, &source.path, &stock, &plan)?;

    let findings = copy::audit(&stock);
    if !findings.is_empty() {
        ctx.info(format!(
            "{} entries (mod leftovers or Skyrim 1.6 files) will be moved to quarantine after the downgrade",
            findings.len()
        ));
    }
    done(format!("Stock Game created — {} copied, {} already present", stats.copied_files, stats.skipped_files))
}

fn step_downgrade(settings: &Settings, layout: &Layout, options: &RunOptions, ctx: &StepContext) -> Result<Outcome> {
    let Some(stock) = stock_install(layout) else {
        return Err(Error::Precondition("No Stock Game yet — run 'Create Stock Game copy' first.".into()));
    };
    if stock.is_target_version {
        return skipped(format!("The Stock Game is already on {TARGET_GAME_VERSION}; nothing to download"));
    }
    let current = stock.version.map(|v| v.to_string()).unwrap_or_else(|| "unknown".into());
    ctx.info(format!("Stock Game is {current}; fetching the {TARGET_GAME_VERSION} depots from Steam"));
    let console = settings.steam_login == SteamLogin::SteamConsole;
    if console {
        let root = steam::steam_root().ok_or_else(|| {
            Error::Precondition(
                "Steam was not found. Install Steam and sign in, or pick \"Sign in with QR\" in this stage.".into(),
            )
        })?;
        steam_console::run(ctx, layout, &root)?;
    } else {
        for depot in DOWNGRADE_DEPOTS {
            ctx.info(format!("Depot {} · manifest {} — {}", depot.depot_id, depot.manifest_id, depot.description));
        }
        let exe = downgrade::ensure_depotdownloader(ctx, layout)?;
        downgrade::run(ctx, layout, settings, &exe, options.login_surface)?;
    }
    let after = stock_install(layout).and_then(|s| s.version);
    if after != Some(TARGET_GAME_VERSION) {
        let hint = if console {
            " Steam may have sent the current build instead of the old one; pick \"Sign in with QR\" in this stage and \
             run it again."
        } else {
            ""
        };
        return Err(Error::Other(format!(
            "After the download the game reports version {}, expected {TARGET_GAME_VERSION}.{hint}",
            after.map(|v| v.to_string()).unwrap_or_else(|| "unknown".into())
        )));
    }
    done(format!("Game files replaced with {TARGET_GAME_VERSION} (was {current})"))
}

fn step_seal(layout: &Layout, ctx: &StepContext, state: &mut WorkspaceState) -> Result<Outcome> {
    let Some(stock) = stock_install(layout) else {
        return Err(Error::Precondition("No Stock Game yet — run 'Create Stock Game copy' first.".into()));
    };
    if !stock.is_target_version {
        return Err(Error::Precondition(format!(
            "The Stock Game is {}, not {TARGET_GAME_VERSION}. Run 'Download the 1.5.97 depots' first.",
            stock.version.map(|v| v.to_string()).unwrap_or_else(|| "unknown".into())
        )));
    }
    ctx.success(format!("SkyrimSE.exe reports {TARGET_GAME_VERSION}"));

    let exe_size = std::fs::metadata(layout.stock_game().join(game::GAME_EXE)).map(|m| m.len()).unwrap_or(0);
    if exe_size != SKYRIM_SE_1597_EXE_SIZE {
        ctx.warn(format!(
            "SkyrimSE.exe is {exe_size} bytes (expected {SKYRIM_SE_1597_EXE_SIZE}). It reports 1.5.97, so continuing."
        ));
    }

    // Workspaces made before Sovngarde went Anniversary-only had this content quarantined.
    let restored = downgrade::restore_anniversary_content(ctx, layout)?;
    state.quarantined.retain(|rel| !restored.iter().any(|r| r.eq_ignore_ascii_case(rel)));

    // Root Builder's build is in the game folder while the game runs (or after MO2 was closed
    // before it could clear): those files are not leftovers.
    let deployable = rootbuilder::deployable_paths(layout);
    let deployable: Vec<&str> = deployable.iter().map(String::as_str).collect();
    let moved = downgrade::quarantine(ctx, layout, &deployable)?;
    for (rel, _) in &moved {
        if !state.quarantined.contains(rel) {
            state.quarantined.push(rel.clone());
        }
    }

    if moved.is_empty() {
        ctx.info("No mod leftovers or Skyrim 1.6 files found; nothing to quarantine");
    }

    // Re-seal whenever the downgrade ran after the last seal, files moved, or no manifest exists.
    let downgraded_after_seal = match (state.steps.get(&StepId::Downgrade), snapshot::load(layout)) {
        (_, None) => true,
        (Some(record), Some(manifest)) => {
            record.status == StepStatus::Done && record.finished_at.is_some_and(|t| t > manifest.created_at)
        }
        (None, Some(_)) => false,
    };
    if !downgraded_after_seal && moved.is_empty() && restored.is_empty() {
        return skipped(format!("{TARGET_GAME_VERSION} verified; the stock manifest is already sealed"));
    }
    snapshot::seal(ctx, layout, &TARGET_GAME_VERSION.to_string(), &deployable)?;
    done(format!("{TARGET_GAME_VERSION} verified and sealed; {} files quarantined", moved.len()))
}

fn step_mod_organizer(layout: &Layout, ctx: &StepContext, state: &mut WorkspaceState) -> Result<Outcome> {
    if stock_install(layout).is_none() {
        return Err(Error::Precondition("No Stock Game yet — MO2 needs it as its game folder.".into()));
    }
    let was_installed = mo2::is_installed(layout) && rootbuilder::is_installed(layout);
    let version = mo2::ensure_installed(ctx, layout)?;
    let root_builder = rootbuilder::ensure_installed(ctx, layout)?;
    mo2::configure(ctx, layout, &layout.stock_game(), &version)?;
    state.mo2_version = Some(version.clone());
    if was_installed {
        done(format!("Mod Organizer 2 {version} and Root Builder {root_builder} configured"))
    } else {
        done(format!("Mod Organizer 2 {version} and Root Builder {root_builder} installed and configured"))
    }
}

/// The stored Nexus Mods key, when the account can download through the API (Premium).
fn nexus_download_key(settings: &Settings) -> Result<String> {
    if settings.nexus.as_ref().is_some_and(|account| !account.is_premium) {
        return Err(Error::Precondition(nexus::PREMIUM_REQUIRED.into()));
    }
    nexus::stored_key().ok_or_else(|| {
        Error::Precondition(
            "Connect your Nexus Mods account first (the Nexus stage). Automatic downloads need Premium.".into(),
        )
    })
}

fn step_skse(settings: &Settings, layout: &Layout, ctx: &StepContext, state: &mut WorkspaceState) -> Result<Outcome> {
    let Some(stock) = stock_install(layout) else {
        return Err(Error::Precondition("No Stock Game yet.".into()));
    };
    if !stock.is_target_version {
        return Err(Error::Precondition(format!(
            "SKSE {SKSE_VERSION} only works with {TARGET_GAME_VERSION}. Run the downgrade first."
        )));
    }
    if !layout.profile().is_dir() || !rootbuilder::is_installed(layout) {
        return Err(Error::Precondition(
            "Run the Mod Organizer 2 step first: SKSE goes in as an MO2 mod that Root Builder deploys.".into(),
        ));
    }
    if skse::is_installed(layout) {
        state.skse_version = Some(SKSE_VERSION.into());
        return skipped(format!("SKSE64 {SKSE_VERSION} is already installed"));
    }
    let key = nexus_download_key(settings)?;
    // Older versions of Sovngarde copied the loader straight into the Stock Game.
    for rel in skse::legacy_root_files(layout) {
        downgrade::move_to_quarantine(layout, rel)?;
        ctx.info(format!("Quarantined {rel} from the Stock Game (SKSE lives in the MO2 mod '{SKSE_MOD}' now)"));
        if !state.quarantined.iter().any(|q| q.eq_ignore_ascii_case(rel)) {
            state.quarantined.push(rel.to_string());
        }
    }
    skse::install(ctx, layout, &key)?;
    state.skse_version = Some(SKSE_VERSION.into());
    done(format!("SKSE64 {SKSE_VERSION} installed"))
}

fn step_modlist(settings: &Settings, layout: &Layout, ctx: &StepContext) -> Result<Outcome> {
    if !layout.profile().is_dir() {
        return Err(Error::Precondition("Install Mod Organizer 2 first (the mods go into its mods folder).".into()));
    }
    if !skse::is_installed(layout) {
        return Err(Error::Precondition("Install SKSE64 first: the list's SKSE plugins need it.".into()));
    }
    let manifest = listfeed::current()?;
    let status = modlist::status(layout, &manifest);
    if let Some(installed) = status.installed_version.as_deref().filter(|v| !v.is_empty())
        && update::compare_versions(installed, &manifest.version).is_gt()
    {
        // An older app (or a lost download) offers an older list: never go back by itself.
        return skipped(format!(
            "{} {installed} is installed, newer than the {} this copy of Sovngarde offers. Nothing changed.",
            manifest.name, manifest.version
        ));
    }
    vcruntime::require()?;
    if status.mods_current {
        // The load order is still rewritten, so a fix to it reaches workspaces already on this list version
        // (2026-12-02: the Anniversary plugins that 1.5.97's Skyrim.ccc doesn't list were left off).
        modlist::write_load_order(layout, &manifest.plugins)?;
        // That made every list plugin active: the options turn the optional mods that are off back off.
        let applied = listoptions::apply(layout, MO2_PROFILE, &manifest.options, settings, settings.graphics_preset)?;
        log_overwrite_moves(ctx, &applied);
        // Only PGPatcher's output may be out of date: the player changed mods in MO2, or its last run stopped.
        if let Some(run) = run_pgpatcher(ctx, layout, &manifest)? {
            return done(format!("PGPatcher patched {} files for {} {}", run.files, manifest.name, manifest.version));
        }
        return skipped(format!(
            "{} {} is already installed ({} mods)",
            manifest.name,
            manifest.version,
            manifest.mods.len()
        ));
    }
    let key = nexus_download_key(settings)?;
    ctx.info(format!(
        "{} {}: {} mods, {} to download",
        manifest.name,
        manifest.version,
        manifest.mods.len(),
        human_bytes(status.download_size)
    ));
    let report = modlist::install(ctx, layout, &manifest, &key)?;
    // The list's settings, so a game started from MO2 has them too. Play writes them again each time.
    let applied = listoptions::apply(layout, MO2_PROFILE, &manifest.options, settings, settings.graphics_preset)?;
    listoptions::raise(layout, MO2_PROFILE)?;
    log_overwrite_moves(ctx, &applied);
    if !applied.choices.is_empty() {
        let picked: Vec<String> =
            applied.choices.iter().map(|(option, choice)| format!("{option}: {choice}")).collect();
        ctx.info(format!("List settings: {}", picked.join(", ")));
    }
    let patched = run_pgpatcher(ctx, layout, &manifest)?;
    let mut parts = vec![format!("{} installed", report.installed)];
    if report.kept > 0 {
        parts.push(format!("{} already there", report.kept));
    }
    if report.removed > 0 {
        parts.push(format!("{} removed", report.removed));
    }
    if let Some(run) = patched {
        parts.push(format!("PGPatcher patched {} files", run.files));
    }
    done(format!("{} {} ready: {}", manifest.name, manifest.version, parts.join(", ")))
}

/// PGPatcher for the installed list (decision 0003), last in the `modlist` step: after the mods, the load order and
/// the list settings, since its output depends on all three. Runs only when `Default`'s output is out of date;
/// otherwise puts it back on top, where placing the list's mods may have moved it from. A list without
/// `[pgpatcher]` turns an output an older list made off. Some(run) when it ran.
fn run_pgpatcher(ctx: &StepContext, layout: &Layout, manifest: &Manifest) -> Result<Option<pgpatcher::Run>> {
    if manifest.lod.is_none() && lod::world::retire(layout)? {
        ctx.info("Turned the distant world's mods off: the list no longer makes one");
    }
    let Some(spec) = &manifest.pgpatcher else {
        if pgpatcher::retire(layout, MO2_PROFILE)? {
            ctx.info(format!("Turned {} off: the list no longer runs PGPatcher", pgpatcher::OUTPUT_DEFAULT));
        }
        return Ok(None);
    };
    if pgpatcher::is_current(layout, MO2_PROFILE, &spec.patchers) {
        pgpatcher::keep_on_top(layout, MO2_PROFILE)?;
        return Ok(None);
    }
    if spec.version != PGPATCHER_VERSION {
        ctx.info(format!(
            "The list was tested with PGPatcher {}; this Sovngarde runs {PGPATCHER_VERSION}",
            spec.version
        ));
    }
    // The list asks for PGPatcher, so its pinned download needs no other yes: the setup downloads SSEEdit the same way.
    pgpatcher::install(ctx, layout, PGPATCHER_SIZE)?;
    ctx.info(format!(
        "PGPatcher {PGPATCHER_VERSION} patches the list's meshes for its PBR textures. This takes minutes."
    ));
    pgpatcher::run(ctx, layout, MO2_PROFILE, &spec.patchers).map(Some)
}

/// The distant world of the installed list (decision 0004): what is missing or out of date, in order. A step of its
/// own, after the final checks: the game plays without it, so neither its hour nor its failure holds Play back.
fn step_distant_world(
    settings: &Settings,
    layout: &Layout,
    options: &RunOptions,
    ctx: &StepContext,
) -> Result<Outcome> {
    let manifest = listfeed::current()?;
    let Some(spec) = &manifest.lod else {
        return skipped(format!("{} {} doesn't make a distant world", manifest.name, manifest.version));
    };
    if !modlist::status(layout, &manifest).mods_current {
        return Err(Error::Precondition(
            "Install or update the mod list first: the distant world is made from its mods.".into(),
        ));
    }
    let quality = lod::Quality::for_preset(settings.graphics_preset.concrete());
    let before = lod::world::view(layout, MO2_PROFILE, spec, quality)?;
    if before.current {
        return skipped("The distant world matches your mods");
    }
    // Asked for only when a program has to come from there.
    let key = if before.download_size > 0 { Some(nexus_download_key(settings)?) } else { None };
    let how = lod::world::Options {
        quality,
        patchers: manifest.pgpatcher.as_ref().map(|p| p.patchers.as_slice()),
        key: key.as_deref(),
        change_saves: options.change_saves,
    };
    let ran = lod::world::make(ctx, layout, MO2_PROFILE, spec, &how)?;
    let minutes = ran.iter().map(|r| r.seconds).sum::<u64>().div_ceil(60);
    let bytes = ran.iter().map(|r| r.bytes).sum();
    done(format!("The distant world is ready: {} in {minutes} min", human_bytes(bytes)))
}

fn step_ini(
    settings: &Settings,
    layout: &Layout,
    options: &RunOptions,
    ctx: &StepContext,
    state: &mut WorkspaceState,
) -> Result<Outcome> {
    if !layout.profile().is_dir() {
        return Err(Error::Precondition("Install Mod Organizer 2 first (INIs live in its profile).".into()));
    }
    tweaks::backup_profile_inis(layout)?;
    // Auto resolved for this PC's card. A preset picked later is applied when the game starts.
    let preset = settings.graphics_preset.concrete();
    let created = tweaks::ensure_profile_inis(layout, preset)?;
    for file in &created {
        ctx.info(format!("Created {file} from the {preset:?} preset"));
    }
    if created.contains(&"SkyrimPrefs.ini") {
        graphics::record_preset(layout, MO2_PROFILE, preset)?;
    }
    let resolution = options
        .screen_resolution
        .or_else(|| crate::hardware::primary_monitor().map(|m| (m.width, m.height)))
        .unwrap_or((1920, 1080));
    tweaks::apply_display(layout, &settings.display, resolution)?;
    let (w, h) = (settings.display.width.unwrap_or(resolution.0), settings.display.height.unwrap_or(resolution.1));
    ctx.info(format!("Display: {w}x{h}, {:?}", settings.display.mode));
    match compat::ensure_high_dpi_override(&layout.stock_game().join(game::GAME_EXE)) {
        Ok(true) => ctx.info("High-DPI override set on SkyrimSE.exe (scaling performed by the game)"),
        Ok(false) => {}
        Err(e) => ctx.warn(format!("Could not set the high-DPI override on SkyrimSE.exe: {e}")),
    }

    if !state.ini_initialized {
        let applied = tweaks::apply_initial(layout, preset)?;
        ctx.info(format!("Applied {applied} tweaks (the recommended set, with your choices)"));
        state.ini_initialized = true;
    }
    state.applied_tweaks = tweaks::states(layout)?.into_iter().filter(|t| t.enabled).map(|t| t.tweak.id).collect();
    done(format!("INIs configured — {} tweaks active", state.applied_tweaks.len()))
}

fn step_finalize(settings: &Settings, layout: &Layout, ctx: &StepContext) -> Result<Outcome> {
    let stock = stock_install(layout);
    let checks = [
        ("Stock Game on 1.5.97", stock.as_ref().is_some_and(|s| s.is_target_version)),
        ("SKSE64 installed", skse::is_installed(layout)),
        ("Mod Organizer 2 installed", mo2::is_installed(layout) && layout.mo2_ini().is_file()),
        ("Root Builder installed", rootbuilder::is_installed(layout)),
        ("Mod list installed", modlist::is_installed(layout)),
        ("Visual C++ runtime", vcruntime::check().ok),
        ("Profile INIs present", mo2::PROFILE_INIS.iter().all(|f| layout.profile().join(f).is_file())),
    ];
    let failing: Vec<&str> = checks.iter().filter(|(_, ok)| !ok).map(|(name, _)| *name).collect();
    for (name, ok) in &checks {
        if *ok {
            ctx.success(format!("✓ {name}"));
        } else {
            ctx.error(format!("✗ {name}"));
        }
    }
    if !steam::is_steam_running() {
        ctx.warn("Steam is not running. Skyrim needs Steam running; the Play button starts it for you.");
    }
    let status = crate::status::collect(settings);
    crate::context::write(layout, &status)?;
    ctx.info(format!("Wrote {}", layout.ai_context_file().display()));
    if failing.is_empty() {
        done("Skyrim is ready to play")
    } else {
        Err(Error::Precondition(format!("Not ready yet: {}", failing.join(", "))))
    }
}
