//! PGPatcher on the player's PC (modlist/decisions/0003; docs/curation/CONFLICTS.md, "Generated outputs"). It
//! reads the whole load order and writes patched copies of the winning meshes and a plugin, so PBR textures,
//! parallax and complex materials show. Its output depends on each player's mods, so the list never ships it: each
//! profile gets its own output mod.
//!
//! | Function | What it does |
//! |---|---|
//! | [`plan`] | The pinned release, its size, and whether it's installed. |
//! | [`install`] | Downloads PGPatcher's official release from GitHub into `Tools\PGPatcher`, checks its size and BLAKE3, and unpacks it. |
//! | [`run`] | Runs PGPatcher through MO2 for a profile, nothing to click, into the profile's output mod. |
//! | [`is_current`] | Whether a profile's output was made from its mods, load order and settings as they are now. |
//! | [`status`] | That, with whether PGPatcher is installed and what the last run made. |
//! | [`last_run`] | What the last run of a profile made. |
//! | [`view`] | The installed list's run for the Mod list stage: up to date or not, live while it runs, the last run. |
//! | [`keep_on_top`] | Puts a current output back at the top, its plugins last, after the list's mods moved. |
//! | [`retire`] | Turns a profile's output off when the list no longer runs PGPatcher. |
//!
//! PGPatcher only runs inside MO2's virtual Data folder, so MO2 starts it (`moshortcut`), with the profile
//! selected and the "Sovngarde PGPatcher" program that [`mo2::register_executables`] writes (`--autostart`: no
//! launcher window). PGPatcher reads `cfg\settings.json` next to it, which [`run`] writes, and logs to
//! `log\PGPatcher.log`, which [`run`] watches. At the end PGPatcher logs "PGPatcher took N seconds to complete"
//! and opens a window that waits for OK: [`run`] closes it the way its X button does. A critical error opens a
//! box and ends PGPatcher; [`run`] closes the box and fails with its message.

use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::constants::{
    LAB_PROFILE, MO2_PGPATCHER_EXECUTABLE, MO2_PROFILE, PGPATCHER_BLAKE3, PGPATCHER_DIR, PGPATCHER_EXE, PGPATCHER_SIZE,
    PGPATCHER_URL, PGPATCHER_VERSION,
};
use crate::error::IoContext;
use crate::events::{ProgressPhase, StepContext};
use crate::ini::IniDocument;
use crate::workspace::Layout;
use crate::{Error, Result, archive, download, launch, mo2, modlist, plugin};

/// The installed list's output mod (`Default`).
pub const OUTPUT_DEFAULT: &str = "Sovngarde PGPatcher";
/// The release candidate's output mod (`Curation`). Mod folders are shared: each profile enables only its own.
pub const OUTPUT_CANDIDATE: &str = "Sovngarde PGPatcher (RC)";
/// Written next to the program: the version [`install`] unpacked.
const VERSION_FILE: &str = "sovngarde-version.txt";
/// Under the workspace's state folder: one record per profile, `pgpatcher\<profile>.json`, and while a run is under
/// way (or after one that stopped) `pgpatcher\<profile>.live.json`.
const STATE_DIR: &str = "pgpatcher";
/// `notes` in the output mod's `meta.ini`. PGPatcher keeps `meta.ini` and refuses any other file it didn't write.
const OUTPUT_NOTE: &str = "PGPatcher's output, made on this PC by Sovngarde (decision 0003)";
/// How often the log and the processes are looked at.
const POLL: Duration = Duration::from_secs(1);
/// From MO2's start until PGPatcher runs. Past this, MO2 waits on something (a question, an error).
const START_TIMEOUT: Duration = Duration::from_secs(3 * 60);
/// An MO2 that exits this soon after its start, with no PGPatcher seen, didn't run it.
const MO2_START: Duration = Duration::from_secs(20);
/// A log that doesn't change for this long means PGPatcher is stuck (decision 0003).
const QUIET_TIMEOUT: Duration = Duration::from_secs(10 * 60);
/// How long PGPatcher gets to close its window and exit before it's ended.
const CLOSE_WAIT: Duration = Duration::from_secs(20);
/// After PGPatcher, MO2 saves the profile and exits by itself.
const MO2_EXIT_WAIT: Duration = Duration::from_secs(60);
/// A running MO2 is closed first, as Play does with another profile.
const MO2_CLOSE_TIMEOUT: Duration = Duration::from_secs(15);
/// The warnings and errors a record keeps.
const KEPT_MESSAGES: usize = 200;

/// PGPatcher's defaults for the meshes it never patches (`PGParams::defaults`). A `settings.json` that leaves them
/// out gets none, so [`settings`] writes them.
const MESH_BLOCKLIST: [&str; 6] =
    ["*\\cameras\\*", "*\\dyndolod\\*", "*\\lod\\*", "*_lod_*", "*_lod.*", "*\\markers\\*"];
/// PGPatcher's defaults for the archives whose textures count as the game's own.
const VANILLA_BSAS: [&str; 18] = [
    "Skyrim - Textures0.bsa",
    "Skyrim - Textures1.bsa",
    "Skyrim - Textures2.bsa",
    "Skyrim - Textures3.bsa",
    "Skyrim - Textures4.bsa",
    "Skyrim - Textures5.bsa",
    "Skyrim - Textures6.bsa",
    "Skyrim - Textures7.bsa",
    "Skyrim - Textures8.bsa",
    "Project Clarity AIO Half Res Packed.bsa",
    "Project Clarity AIO Half Res Packed - Textures.bsa",
    "Project Clarity AIO Half Res Packed0 - Textures.bsa",
    "Project Clarity AIO Half Res Packed1 - Textures.bsa",
    "Project Clarity AIO Half Res Packed2 - Textures.bsa",
    "Project Clarity AIO Half Res Packed3 - Textures.bsa",
    "Project Clarity AIO Half Res Packed4 - Textures.bsa",
    "Project Clarity AIO Half Res Packed5 - Textures.bsa",
    "Project Clarity AIO Half Res Packed6 - Textures.bsa",
];

/// A PGPatcher patcher the list turns on.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Patcher {
    /// Meshes get the PBR textures that mods provide (Community Shaders' TruePBR).
    #[serde(rename = "truepbr")]
    TruePbr,
    /// Meshes get the height maps (`_p`) that mods provide.
    Parallax,
    /// Meshes get the complex material maps (`_m` with an alpha channel) that mods provide.
    ComplexMaterial,
    /// "Upgrade Parallax to Complex Material": where a mesh can't take parallax, its height map becomes a complex
    /// material one, made on the GPU. PGPatcher's tooltip calls it highly recommended.
    ParallaxToCm,
    /// "Fix Vanilla Subsurface Scattering": meshes that reuse their color map as the subsurface map (vanilla
    /// foliage, mostly) get a real one, made from it.
    FixSss,
    /// "Add Hair Flow Map": hair meshes get the `_flow.dds` next to their normal map (Hair Specular's flow maps).
    /// It makes no map: without flow map textures it changes nothing.
    HairFlowMap,
}

/// What the list runs: PGPatcher's defaults (parallax, complex material), TruePBR for the PBR set, and the three
/// the owner turned on on 2026-12-07 (parallax to complex material, the subsurface fix, hair flow maps).
pub const DEFAULT_PATCHERS: [Patcher; 6] = [
    Patcher::TruePbr,
    Patcher::Parallax,
    Patcher::ComplexMaterial,
    Patcher::ParallaxToCm,
    Patcher::FixSss,
    Patcher::HairFlowMap,
];

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Plan {
    pub version: String,
    pub url: String,
    /// Bytes: what the owner says yes to.
    pub size: u64,
    pub folder: PathBuf,
    pub installed: bool,
}

/// The pinned PGPatcher, and whether this workspace has it.
pub fn plan(layout: &Layout) -> Plan {
    let folder = folder(layout);
    let installed = folder.join(PGPATCHER_EXE).is_file()
        && std::fs::read_to_string(folder.join(VERSION_FILE)).is_ok_and(|v| v.trim() == PGPATCHER_VERSION);
    Plan { version: PGPATCHER_VERSION.into(), url: PGPATCHER_URL.into(), size: PGPATCHER_SIZE, folder, installed }
}

fn folder(layout: &Layout) -> PathBuf {
    layout.tools().join(PGPATCHER_DIR)
}

/// Download and unpack the pinned PGPatcher into `Tools\PGPatcher`. `confirmed_size` is the size in bytes the
/// owner (or, in the `modlist` step, the list) said yes to: it must be the pinned one.
pub fn install(ctx: &StepContext, layout: &Layout, confirmed_size: u64) -> Result<Plan> {
    let plan = plan(layout);
    if plan.installed {
        ctx.success(format!("PGPatcher {PGPATCHER_VERSION} is already installed"));
        return Ok(plan);
    }
    if confirmed_size != PGPATCHER_SIZE {
        return Err(Error::Precondition(format!(
            "PGPatcher {PGPATCHER_VERSION} is {PGPATCHER_SIZE} bytes, not {confirmed_size}. Ask the owner about this \
             size."
        )));
    }
    let tools = layout.tools();
    let archive_path = tools.join(format!("PGPatcher-{PGPATCHER_VERSION}.zip"));
    download::download_file(ctx, PGPATCHER_URL, &archive_path, Some(PGPATCHER_SIZE))?;
    let hash = modlist::hash_file(&archive_path)?;
    if hash != PGPATCHER_BLAKE3 {
        std::fs::remove_file(&archive_path).at(&archive_path)?;
        return Err(Error::Other(format!(
            "The PGPatcher download isn't the pinned file (BLAKE3 {hash}). It was deleted. Check PGPATCHER_URL in \
             constants.rs."
        )));
    }
    let staging = tools.join(format!("{PGPATCHER_DIR}.new"));
    if staging.exists() {
        std::fs::remove_dir_all(&staging).at(&staging)?;
    }
    ctx.progress(None, "Unpacking PGPatcher");
    archive::extract(&archive_path, &staging)?;
    let found = archive::find_dir_containing(&staging, PGPATCHER_EXE)
        .ok_or_else(|| Error::Other(format!("The PGPatcher archive has no {PGPATCHER_EXE}.")))?;
    if plan.folder.exists() {
        std::fs::remove_dir_all(&plan.folder).at(&plan.folder)?;
    }
    std::fs::rename(&found, &plan.folder).at(&plan.folder)?;
    if staging.exists() {
        std::fs::remove_dir_all(&staging).at(&staging)?;
    }
    let marker = plan.folder.join(VERSION_FILE);
    std::fs::write(&marker, PGPATCHER_VERSION).at(&marker)?;
    std::fs::remove_file(&archive_path).at(&archive_path)?;
    ctx.success(format!("PGPatcher {PGPATCHER_VERSION} installed in {}", plan.folder.display()));
    Ok(self::plan(layout))
}

/// The output mod of a profile: `Default` and `Curation` have one each.
pub fn output_mod(profile: &str) -> Result<&'static str> {
    if profile.eq_ignore_ascii_case(MO2_PROFILE) {
        Ok(OUTPUT_DEFAULT)
    } else if profile.eq_ignore_ascii_case(LAB_PROFILE) {
        Ok(OUTPUT_CANDIDATE)
    } else {
        Err(Error::Precondition(format!(
            "PGPatcher runs for the {MO2_PROFILE} and {LAB_PROFILE} profiles, not '{profile}'."
        )))
    }
}

/// True for an output mod of either profile.
pub fn is_output_mod(name: &str) -> bool {
    name.eq_ignore_ascii_case(OUTPUT_DEFAULT) || name.eq_ignore_ascii_case(OUTPUT_CANDIDATE)
}

/// True for a plugin PGPatcher writes: `PGPatcher.esp` (its new texture sets, flagged ESM) and `PG_1.esp`,
/// `PG_2.esp`, … (the records it changes, flagged ESL; a new one each 254 masters).
pub fn is_output_plugin(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    lower == "pgpatcher.esp"
        || lower
            .strip_prefix("pg_")
            .and_then(|rest| rest.strip_suffix(".esp"))
            .is_some_and(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()))
}

/// Where a run is, from PGPatcher's log: the Mod list stage names it, and counts what PGPatcher counts.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Phase {
    /// MO2 is starting PGPatcher; its log isn't there yet.
    Starting,
    /// It reads the load order: the mods' loose files and archives.
    Files,
    /// "Loading NIFs": it reads every mesh.
    Meshes,
    /// "Mesh Patcher": it writes the patched meshes.
    Patching,
    /// "Texture Patcher": it makes the textures some patchers need (complex material, subsurface).
    Textures,
    /// It saves its plugins.
    Saving,
}

/// A run under way, or the last one that stopped. Saved as `.sovngarde\pgpatcher\<profile>.live.json` while it runs,
/// removed when it finishes; one that stopped keeps the reason.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Live {
    pub started: DateTime<Utc>,
    pub phase: Phase,
    /// PGPatcher's own count in this phase: done and total (meshes, textures).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub count: Option<(u64, u64)>,
    /// Why the run stopped. None while it runs.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub failed: Option<String>,
}

/// The phase a log message starts, and PGPatcher's count when it gives one ("Loading NIFs Progress: 279/27840
/// [1%]"). None for a message that doesn't change the phase.
fn phase_of(message: &str) -> Option<(Phase, Option<(u64, u64)>)> {
    let count = || {
        let rest = message.split_once("Progress: ")?.1;
        let (done, rest) = rest.split_once('/')?;
        let total = rest.split_whitespace().next()?;
        Some((done.trim().parse().ok()?, total.parse().ok()?))
    };
    let starts = |prefixes: &[&str]| prefixes.iter().any(|p| message.starts_with(p));
    if starts(&["Loading NIFs"]) {
        Some((Phase::Meshes, count()))
    } else if starts(&["Mesh Patcher"]) {
        Some((Phase::Patching, count()))
    } else if starts(&["Texture Patcher"]) {
        Some((Phase::Textures, count()))
    } else if starts(&["Saving Plugins", "Installing default dynamic cubemap", "Saved update cache"]) {
        Some((Phase::Saving, None))
    } else if starts(&["Welcome to PGPatcher", "Opening Data Folder", "Initializing", "Populating mods", "Adding "]) {
        Some((Phase::Files, None))
    } else {
        None
    }
}

/// The live record of a run, written when its phase or count changes (once per look at the log at most).
struct Tracker {
    path: PathBuf,
    live: Live,
    changed: bool,
}

impl Tracker {
    fn start(path: PathBuf) -> Result<Self> {
        let mut tracker = Self {
            path,
            live: Live { started: Utc::now(), phase: Phase::Starting, count: None, failed: None },
            changed: true,
        };
        if let Some(parent) = tracker.path.parent() {
            std::fs::create_dir_all(parent).at(parent)?;
        }
        tracker.save();
        Ok(tracker)
    }

    fn set(&mut self, phase: Phase, count: Option<(u64, u64)>) {
        if self.live.phase != phase || (count.is_some() && self.live.count != count) {
            self.live.count = if self.live.phase == phase { count.or(self.live.count) } else { count };
            self.live.phase = phase;
            self.changed = true;
        }
    }

    /// A failed write only costs the stage a step of its progress.
    fn save(&mut self) {
        if self.changed
            && let Ok(text) = serde_json::to_string(&self.live)
        {
            let _ = std::fs::write(&self.path, text);
            self.changed = false;
        }
    }

    fn fail(&mut self, why: &str) {
        self.live.failed = Some(why.to_string());
        self.changed = true;
        self.save();
    }

    fn finish(self) {
        let _ = std::fs::remove_file(&self.path);
    }
}

/// What a run made, and from what. Saved as `.sovngarde\pgpatcher\<profile>.json`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Run {
    pub profile: String,
    /// The MO2 mod that holds the output.
    pub output: String,
    pub version: String,
    pub patchers: Vec<Patcher>,
    /// BLAKE3 of what the output depends on ([`fingerprint`]).
    pub fingerprint: String,
    pub finished: DateTime<Utc>,
    /// PGPatcher's own count, from its log.
    pub seconds: u64,
    /// Meshes, textures and plugins in the output.
    pub files: usize,
    /// The output's plugins, in the order they load (last in `plugins.txt`).
    pub plugins: Vec<String>,
    /// "Found N TruePBR entries": the PBR texture sets PGPatcher found in the mods.
    pub truepbr_entries: Option<u64>,
    pub warnings: Vec<String>,
    pub errors: Vec<String>,
    pub log: PathBuf,
}

/// Run PGPatcher for `profile` (`Default` or `Curation`) into its output mod, nothing to click. Takes minutes:
/// PGPatcher reads every mesh of the load order. MO2 is closed first, and must stay closed until the end.
pub fn run(ctx: &StepContext, layout: &Layout, profile: &str, patchers: &[Patcher]) -> Result<Run> {
    let plan = plan(layout);
    if !plan.installed {
        return Err(Error::Precondition(format!(
            "PGPatcher {PGPATCHER_VERSION} isn't installed. `sovngarde curate pgpatcher` shows the download \
             ({PGPATCHER_SIZE} bytes, from GitHub); with the owner's yes, add --yes."
        )));
    }
    let output = output_mod(profile)?;
    // From here the Mod list stage follows the run, and sees why it stopped.
    let mut tracker = Tracker::start(live_path(layout, profile))?;
    let result = (|| {
        let profile_dir = layout.mo2().join("profiles").join(profile);
        if !profile_dir.join("modlist.txt").is_file() {
            return Err(Error::Precondition(format!("MO2 has no profile named '{profile}'.")));
        }
        if launch::session(layout).game_running {
            return Err(Error::Precondition("Skyrim is running. Quit it, then run PGPatcher again.".into()));
        }
        let exe = plan.folder.join(PGPATCHER_EXE);
        if !launch::processes_of(&exe).is_empty() {
            return Err(Error::Precondition("PGPatcher is already running. Close it, then try again.".into()));
        }
        if launch::mo2_running(layout) {
            launch::close_mo2(layout, MO2_CLOSE_TIMEOUT);
            if launch::mo2_running(layout) {
                return Err(Error::Precondition(
                    "Mod Organizer 2 is open and didn't close. Close it, then run PGPatcher again.".into(),
                ));
            }
        }

        mo2::select_profile(layout, profile)?;
        mo2::register_executables(layout)?;
        let output_dir = layout.mo2_mods().join(output);
        let settings = settings(layout, &output_dir, patchers);
        let cfg = plan.folder.join("cfg");
        std::fs::create_dir_all(&cfg).at(&cfg)?;
        let path = cfg.join("settings.json");
        std::fs::write(&path, serde_json::to_string_pretty(&settings)?).at(&path)?;
        prepare_output(layout, &profile_dir, output, &output_dir)?;
        let state = state_path(layout, profile);
        if state.exists() {
            std::fs::remove_file(&state).at(&state)?;
        }
        let log = plan.folder.join("log").join("PGPatcher.log");
        remove_old_logs(&log);

        ctx.phase_progress(
            ProgressPhase::Pgpatcher,
            None,
            format!("Starting PGPatcher {PGPATCHER_VERSION} through Mod Organizer 2 ({profile})"),
        );
        launch::spawn_detached(
            &layout.mo2_exe(),
            &[&format!("moshortcut://:{MO2_PGPATCHER_EXECUTABLE}")],
            &layout.mo2(),
        )?;
        let watched = watch(ctx, layout, &exe, &log, &mut tracker);
        wait_for_mo2(layout);
        finish_run(ctx, layout, profile, patchers, output, &profile_dir, &output_dir, &settings, &state, &log, watched?)
    })();
    match &result {
        Ok(_) | Err(Error::Cancelled) => tracker.finish(),
        Err(e) => tracker.fail(&e.to_string()),
    }
    result
}

/// After PGPatcher exits: what its log says becomes the run's record, or the error that stopped it.
#[allow(clippy::too_many_arguments)]
fn finish_run(
    ctx: &StepContext,
    layout: &Layout,
    profile: &str,
    patchers: &[Patcher],
    output: &str,
    profile_dir: &Path,
    output_dir: &Path,
    settings: &Value,
    state: &Path,
    log: &Path,
    watched: Watched,
) -> Result<Run> {
    let (profile_dir, output_dir, log) = (profile_dir.to_path_buf(), output_dir.to_path_buf(), log.to_path_buf());
    let seconds = match watched.end.clone().unwrap_or(End::Stopped) {
        End::Done { seconds } => seconds,
        End::Critical(message) => return Err(failure(&format!("PGPatcher stopped with an error: {message}"), &log)),
        End::Stopped => {
            let why = watched.errors.last().map(|e| format!(": {e}")).unwrap_or_default();
            return Err(failure(&format!("PGPatcher closed before it finished{why}"), &log));
        }
        End::NotStarted { mo2_closed: true } => {
            return Err(failure(
                "Mod Organizer 2 closed before PGPatcher wrote its log: MO2 didn't start it, or PGPatcher refused its \
                 settings",
                &log,
            ));
        }
        End::NotStarted { mo2_closed: false } => {
            return Err(failure(
                &format!(
                    "Mod Organizer 2 didn't start PGPatcher within {} minutes. A question may have been waiting in \
                     its window",
                    START_TIMEOUT.as_secs() / 60
                ),
                &log,
            ));
        }
        End::Quiet => {
            return Err(failure(
                &format!("PGPatcher wrote nothing for {} minutes and was ended", QUIET_TIMEOUT.as_secs() / 60),
                &log,
            ));
        }
    };

    write_output_meta(&output_dir)?;
    let plugins = output_plugins(&output_dir);
    mo2::enable_at_top(&profile_dir, output)?;
    put_plugins_last(&profile_dir, &plugins)?;
    let run = Run {
        profile: profile.to_string(),
        output: output.to_string(),
        version: PGPATCHER_VERSION.to_string(),
        patchers: sorted(patchers),
        fingerprint: fingerprint(layout, &profile_dir, settings),
        finished: Utc::now(),
        seconds,
        files: count_files(&output_dir),
        plugins,
        truepbr_entries: watched.truepbr_entries,
        warnings: watched.warnings,
        errors: watched.errors,
        log,
    };
    std::fs::create_dir_all(state.parent().unwrap_or(state)).at(state)?;
    std::fs::write(state, serde_json::to_string_pretty(&run)?).at(state)?;
    ctx.success(format!(
        "PGPatcher patched {} files in {} s into \"{output}\" ({} warnings, {} errors)",
        run.files,
        run.seconds,
        run.warnings.len(),
        run.errors.len()
    ));
    Ok(run)
}

/// The last successful run of `profile`, if its record is there.
pub fn last_run(layout: &Layout, profile: &str) -> Option<Run> {
    let text = std::fs::read_to_string(state_path(layout, profile)).ok()?;
    serde_json::from_str(&text).ok()
}

/// True when `profile`'s output was made by this PGPatcher with `patchers`, from the mods, their files and the
/// load order the profile has now, and the output mod is on.
pub fn is_current(layout: &Layout, profile: &str, patchers: &[Patcher]) -> bool {
    let (Ok(output), Some(run)) = (output_mod(profile), last_run(layout, profile)) else { return false };
    let profile_dir = layout.mo2().join("profiles").join(profile);
    let output_dir = layout.mo2_mods().join(output);
    run.version == PGPATCHER_VERSION
        && run.patchers == sorted(patchers)
        && output_dir.is_dir()
        && mo2::read_modlist_in(&profile_dir).iter().any(|m| m.enabled && m.name.eq_ignore_ascii_case(output))
        && run.fingerprint == fingerprint(layout, &profile_dir, &settings(layout, &output_dir, patchers))
}

/// A profile's output: up to date or not, and the last run.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Status {
    pub profile: String,
    pub installed: bool,
    /// Made by this PGPatcher with these patchers, from the mods and load order the profile has now, and on.
    pub current: bool,
    pub last: Option<Run>,
}

/// Whether `profile`'s output is up to date ([`is_current`]), and its last run. Reads two small files and the mods'
/// `meta.ini`: fast enough for each look at the Ready screen.
pub fn status(layout: &Layout, profile: &str, patchers: &[Patcher]) -> Result<Status> {
    output_mod(profile)?;
    Ok(Status {
        profile: profile.to_string(),
        installed: plan(layout).installed,
        current: is_current(layout, profile, patchers),
        last: last_run(layout, profile),
    })
}

fn state_path(layout: &Layout, profile: &str) -> PathBuf {
    layout.internal().join(STATE_DIR).join(format!("{profile}.json"))
}

fn live_path(layout: &Layout, profile: &str) -> PathBuf {
    layout.internal().join(STATE_DIR).join(format!("{profile}.live.json"))
}

/// PGPatcher's log: the last run's, of either profile.
pub fn log_path(layout: &Layout) -> PathBuf {
    folder(layout).join("log").join("PGPatcher.log")
}

/// The installed list's PGPatcher, for the Mod list stage ([`view`]).
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct View {
    /// The PGPatcher this app runs.
    pub version: String,
    pub patchers: Vec<Patcher>,
    /// `Default`'s output was made from its mods and load order as they are now ([`is_current`]).
    pub current: bool,
    /// The run under way, or the last one that stopped (`failed` says why). None once a run finished.
    pub live: Option<Live>,
    /// The last run that finished.
    pub last: Option<Run>,
}

/// Where an output stands, for the Ready screen.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum OutputState {
    /// Made from the mods and load order as they are now.
    Current,
    /// A run finished, but the mods, the load order or the patchers changed since.
    Stale,
    /// No run finished: the last one stopped, or none ran.
    Missing,
}

impl View {
    pub fn state(&self) -> OutputState {
        match (self.current, &self.last) {
            (true, _) => OutputState::Current,
            (false, Some(_)) => OutputState::Stale,
            (false, None) => OutputState::Missing,
        }
    }
}

/// The installed list's PGPatcher (`Default`), when the list runs it. Reads three small files and the mods'
/// `meta.ini`: fast enough for each look while the `modlist` step runs.
pub fn view(layout: &Layout, spec: Option<&crate::manifest::PgPatcherSpec>) -> Option<View> {
    let spec = spec?;
    let live = std::fs::read_to_string(live_path(layout, MO2_PROFILE)).ok().and_then(|t| serde_json::from_str(&t).ok());
    Some(View {
        version: PGPATCHER_VERSION.to_string(),
        patchers: sorted(&spec.patchers),
        current: is_current(layout, MO2_PROFILE, &spec.patchers),
        live,
        last: last_run(layout, MO2_PROFILE),
    })
}

/// A current output stays where it must load: on top of the profile's mods, its plugins last. The `modlist` step
/// calls it when it doesn't run PGPatcher, since placing the list's mods moves them above it.
pub fn keep_on_top(layout: &Layout, profile: &str) -> Result<()> {
    let (Ok(output), Some(run)) = (output_mod(profile), last_run(layout, profile)) else { return Ok(()) };
    let profile_dir = layout.mo2().join("profiles").join(profile);
    if !layout.mo2_mods().join(output).is_dir() {
        return Ok(());
    }
    mo2::enable_at_top(&profile_dir, output)?;
    put_plugins_last(&profile_dir, &run.plugins)
}

/// The list no longer runs PGPatcher: the profile's output goes off and its plugins out of the load order. The
/// folder stays, as MO2 keeps a mod the player turned off.
pub fn retire(layout: &Layout, profile: &str) -> Result<bool> {
    let output = output_mod(profile)?;
    let profile_dir = layout.mo2().join("profiles").join(profile);
    let on = mo2::read_modlist_in(&profile_dir).iter().any(|m| m.enabled && m.name.eq_ignore_ascii_case(output));
    if on {
        mo2::set_mods_enabled_in(&profile_dir, &[(output.to_string(), false)])?;
        remove_plugins(&profile_dir, is_output_plugin)?;
    }
    Ok(on)
}

fn sorted(patchers: &[Patcher]) -> Vec<Patcher> {
    let mut list = patchers.to_vec();
    list.sort();
    list.dedup();
    list
}

/// PGPatcher's `cfg\settings.json`: the Stock Game, this MO2 instance with its loose file order, the output folder,
/// no zip, and the patchers. Every other setting is PGPatcher's default, written out: a key the file leaves out
/// is empty, not the default.
pub(crate) fn settings(layout: &Layout, output_dir: &Path, patchers: &[Patcher]) -> Value {
    let on = |p: Patcher| patchers.contains(&p);
    json!({
        "params": {
            "game": { "dir": layout.stock_game(), "type": 0 },
            "modmanager": { "type": 2, "mo2instancedir": layout.mo2(), "mo2useloosefileorder": true },
            "output": { "dir": output_dir, "zip": false },
            "processing": {
                "multithread": true,
                "devmode": false,
                "pglitemode": false,
                "patchshapedata": false,
                "allowlist": [],
                "blocklist": MESH_BLOCKLIST,
                "vanillabsalist": VANILLA_BSAS,
            },
            "prepatcher": { "fixmeshlighting": false },
            "shaderpatcher": {
                "parallax": on(Patcher::Parallax),
                "complexmaterial": on(Patcher::ComplexMaterial),
                "truepbr": on(Patcher::TruePbr),
            },
            "shadertransforms": { "parallaxtocm": on(Patcher::ParallaxToCm) },
            "postpatcher": {
                "disableprepatchedmaterials": true,
                "fixsss": on(Patcher::FixSss),
                "hairflowmap": on(Patcher::HairFlowMap),
            },
            "globalpatcher": { "recalculatebounds": false },
        }
    })
}

/// BLAKE3 of what the output depends on: PGPatcher's version and settings, the profile's enabled mods in priority
/// order with the file each was installed from, and its active plugins in load order. The output mods and plugins
/// are left out: MO2 may list the other profile's output, and move PGPatcher's ESM-flagged plugin up.
pub(crate) fn fingerprint(layout: &Layout, profile_dir: &Path, settings: &Value) -> String {
    let mut text = format!("pgpatcher {PGPATCHER_VERSION}\n{settings}\nmods\n");
    for m in mo2::read_modlist_in(profile_dir) {
        if !m.enabled || !m.managed || m.separator || is_output_mod(&m.name) {
            continue;
        }
        let meta = IniDocument::load(&layout.mo2_mods().join(&m.name).join("meta.ini")).ok();
        let field = |section: &str, key: &str| {
            meta.as_ref().and_then(|ini| ini.get(section, key)).unwrap_or_default().to_string()
        };
        text.push_str(&format!(
            "{}\t{}\t{}\t{}\n",
            m.name,
            field("General", "installationFile"),
            field("General", "version"),
            field("installedFiles", "1\\fileid")
        ));
    }
    text.push_str("plugins\n");
    for p in mo2::read_plugins_in(profile_dir) {
        if p.enabled && !is_output_plugin(&p.name) {
            text.push_str(&p.name);
            text.push('\n');
        }
    }
    blake3::hash(text.as_bytes()).to_hex().to_string()
}

/// Before a run: the output mod off (PGPatcher refuses to run with it on), its plugins out of the load order, and
/// any file in its folder that PGPatcher didn't write moved to the quarantine (PGPatcher stops at one).
fn prepare_output(layout: &Layout, profile_dir: &Path, output: &str, output_dir: &Path) -> Result<()> {
    if mo2::read_modlist_in(profile_dir).iter().any(|m| m.name.eq_ignore_ascii_case(output)) {
        mo2::set_mods_enabled_in(profile_dir, &[(output.to_string(), false)])?;
    }
    remove_plugins(profile_dir, is_output_plugin)?;
    let Ok(entries) = std::fs::read_dir(output_dir) else { return Ok(()) };
    let mut strangers = Vec::new();
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().to_lowercase();
        let ok = if entry.path().is_dir() {
            OUTPUT_FOLDERS.contains(&name.as_str())
        } else {
            OUTPUT_FILES.contains(&name.as_str()) || is_output_plugin(&name) || name.starts_with("pgpatcher_")
        };
        if !ok {
            strangers.push(entry.path());
        }
    }
    if !strangers.is_empty() {
        let to = layout.quarantine().join(format!("{output} {}", Utc::now().format("%Y%m%d-%H%M%S")));
        std::fs::create_dir_all(&to).at(&to)?;
        for path in strangers {
            let dest = to.join(path.file_name().unwrap_or_default());
            std::fs::rename(&path, &dest).at(&path)?;
        }
    }
    Ok(())
}

/// The folders and top-level files PGPatcher accepts in its output folder (`PGPatcher::deleteOutputDir`); plugins
/// and its `pgpatcher_*` files are checked apart.
const OUTPUT_FOLDERS: [&str; 6] =
    ["meshes", "textures", "calientetools", "pbrnifpatcher", "lightplacer", "pbrtexturesets"];
const OUTPUT_FILES: [&str; 2] = ["meta.ini", "parallaxgen_diff.json"];

/// PGPatcher deletes its old logs only once its settings check passes: a run that stops before must not be read
/// from the last run's log.
fn remove_old_logs(log: &Path) {
    let Some(dir) = log.parent() else { return };
    for entry in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        let name = entry.file_name().to_string_lossy().to_lowercase();
        if name.starts_with("pgpatcher") && name.ends_with(".log") {
            let _ = std::fs::remove_file(entry.path());
        }
    }
}

/// How the watch ended.
#[derive(Debug, Clone, PartialEq, Eq)]
enum End {
    /// "PGPatcher took N seconds to complete".
    Done { seconds: u64 },
    /// A `[critical]` line: PGPatcher shows it in a box and exits.
    Critical(String),
    /// PGPatcher exited without either.
    Stopped,
    /// PGPatcher never ran, or not long enough to be seen. `mo2_closed`: MO2 exited first.
    NotStarted { mo2_closed: bool },
    /// The log didn't change for [`QUIET_TIMEOUT`].
    Quiet,
}

/// What the log said. `end` is set once the watch ends.
#[derive(Debug, Default)]
struct Watched {
    end: Option<End>,
    truepbr_entries: Option<u64>,
    warnings: Vec<String>,
    errors: Vec<String>,
}

/// Follow the log until PGPatcher finishes, fails, exits, or goes quiet, showing its steps as progress, then close
/// what it left open.
fn watch(ctx: &StepContext, layout: &Layout, exe: &Path, log: &Path, tracker: &mut Tracker) -> Result<Watched> {
    let mut tail = LogTail::new(log);
    let mut watched = Watched::default();
    let started = Instant::now();
    let mut last_change = Instant::now();
    let mut seen_running = false;
    loop {
        std::thread::sleep(POLL);
        if ctx.is_cancelled() {
            launch::close_program(exe, CLOSE_WAIT);
            return Err(Error::Cancelled);
        }
        let lines = tail.read_new();
        if !lines.is_empty() {
            last_change = Instant::now();
        }
        for line in parse_log(&lines) {
            read_line(ctx, &mut watched, &line);
            if line.level == "info"
                && let Some((phase, count)) = phase_of(&line.message)
            {
                tracker.set(phase, count);
            }
        }
        tracker.save();
        let running = !launch::processes_of(exe).is_empty();
        seen_running |= running;
        let end = match watched.end.take() {
            Some(end) => Some(end),
            None if seen_running && !running => {
                // The last lines can land just before the exit.
                for line in parse_log(&tail.read_new()) {
                    read_line(ctx, &mut watched, &line);
                }
                Some(watched.end.take().unwrap_or(End::Stopped))
            }
            None if !seen_running && started.elapsed() > START_TIMEOUT => Some(End::NotStarted { mo2_closed: false }),
            None if !seen_running && started.elapsed() > MO2_START && !launch::mo2_running(layout) => {
                Some(End::NotStarted { mo2_closed: true })
            }
            None if seen_running && last_change.elapsed() > QUIET_TIMEOUT => Some(End::Quiet),
            None => None,
        };
        if let Some(end) = end {
            launch::close_program(exe, CLOSE_WAIT);
            watched.end = Some(end);
            return Ok(watched);
        }
    }
}

fn read_line(ctx: &StepContext, watched: &mut Watched, line: &LogLine) {
    match line.level.as_str() {
        "critical" => {
            if watched.end.is_none() {
                watched.end = Some(End::Critical(line.message.clone()));
            }
        }
        "error" if watched.errors.len() < KEPT_MESSAGES => watched.errors.push(line.message.clone()),
        "warning" if watched.warnings.len() < KEPT_MESSAGES => watched.warnings.push(line.message.clone()),
        "info" => {
            if let Some(seconds) = completed_seconds(&line.message) {
                watched.end.get_or_insert(End::Done { seconds });
            } else if let Some(n) = truepbr_entries(&line.message) {
                watched.truepbr_entries = Some(n);
            }
            let short: String = line.message.chars().take(160).collect();
            ctx.phase_progress(ProgressPhase::Pgpatcher, None, format!("PGPatcher: {short}"));
        }
        _ => {}
    }
}

/// "PGPatcher took 123 seconds to complete (does not include time in user interface)" → 123.
fn completed_seconds(message: &str) -> Option<u64> {
    let rest = message.strip_prefix("PGPatcher took ")?;
    let (n, tail) = rest.split_once(' ')?;
    tail.starts_with("seconds to complete").then(|| n.parse().ok()).flatten()
}

/// "Found 2542 TruePBR entries" → 2542.
fn truepbr_entries(message: &str) -> Option<u64> {
    message.strip_prefix("Found ")?.strip_suffix(" TruePBR entries")?.parse().ok()
}

/// A log entry: PGPatcher's level (`info`, `warning`, `error`, `critical`, …) and its message.
#[derive(Debug, Clone, PartialEq, Eq)]
struct LogLine {
    level: String,
    message: String,
}

/// Entries of PGPatcher's log (`[2026-12-07 15:21:22.123] [info] Welcome …`). A line without that start continues
/// the entry before it.
fn parse_log(lines: &[String]) -> Vec<LogLine> {
    let mut out: Vec<LogLine> = Vec::new();
    for line in lines {
        let entry = line
            .strip_prefix('[')
            .and_then(|rest| rest.split_once("] ["))
            .and_then(|(_, rest)| rest.split_once("] "))
            .map(|(level, message)| LogLine { level: level.to_ascii_lowercase(), message: message.trim().to_string() });
        match (entry, out.last_mut()) {
            (Some(entry), _) => out.push(entry),
            (None, Some(previous)) if !line.trim().is_empty() => {
                previous.message.push(' ');
                previous.message.push_str(line.trim());
            }
            _ => {}
        }
    }
    out
}

/// The lines a log gains, read from where the last look stopped. A log that shrinks (a new run, a rotation) is
/// read again from the start.
struct LogTail {
    path: PathBuf,
    offset: u64,
    partial: String,
}

impl LogTail {
    fn new(path: &Path) -> Self {
        Self { path: path.to_path_buf(), offset: 0, partial: String::new() }
    }

    fn read_new(&mut self) -> Vec<String> {
        let Ok(mut file) = std::fs::File::open(&self.path) else { return Vec::new() };
        let len = file.metadata().map(|m| m.len()).unwrap_or(0);
        if len < self.offset {
            self.offset = 0;
            self.partial.clear();
        }
        if len == self.offset || file.seek(SeekFrom::Start(self.offset)).is_err() {
            return Vec::new();
        }
        let mut bytes = Vec::new();
        if file.read_to_end(&mut bytes).is_err() {
            return Vec::new();
        }
        self.offset += bytes.len() as u64;
        self.partial.push_str(&String::from_utf8_lossy(&bytes));
        let mut lines: Vec<String> = self.partial.split('\n').map(|l| l.trim_end_matches('\r').to_string()).collect();
        self.partial = lines.pop().unwrap_or_default();
        lines
    }
}

/// After PGPatcher, MO2 saves the profile and exits by itself; one that doesn't is closed.
fn wait_for_mo2(layout: &Layout) {
    let deadline = Instant::now() + MO2_EXIT_WAIT;
    while launch::mo2_running(layout) && Instant::now() < deadline {
        std::thread::sleep(POLL);
    }
    if launch::mo2_running(layout) {
        launch::close_mo2(layout, MO2_CLOSE_TIMEOUT);
    }
}

fn failure(message: &str, log: &Path) -> Error {
    Error::Other(format!("{message}. PGPatcher's log: {}", log.display()))
}

/// MO2's `meta.ini` for the output mod. PGPatcher keeps it.
fn write_output_meta(output_dir: &Path) -> Result<()> {
    std::fs::create_dir_all(output_dir).at(output_dir)?;
    let path = output_dir.join("meta.ini");
    let text = format!(
        "[General]\r\ngameName=SkyrimSE\r\nmodid=0\r\nversion=\r\nnewestVersion=\r\ncategory=\r\ninstallationFile=\r\n\
         notes={OUTPUT_NOTE}\r\n"
    );
    std::fs::write(&path, text).at(&path)
}

/// The output's plugins in load order: `PGPatcher.esp` (the others' master), then `PG_1.esp`, `PG_2.esp`, ….
fn output_plugins(output_dir: &Path) -> Vec<String> {
    let mut plugins: Vec<String> = std::fs::read_dir(output_dir)
        .into_iter()
        .flatten()
        .flatten()
        .filter(|e| plugin::is_plugin(&e.path()))
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .collect();
    let rank = |name: &str| {
        let lower = name.to_ascii_lowercase();
        let n = lower.strip_prefix("pg_").and_then(|r| r.strip_suffix(".esp")).and_then(|n| n.parse::<u64>().ok());
        match (lower == "pgpatcher.esp", n) {
            (true, _) => (0, 0, lower),
            (false, Some(n)) => (1, n, lower),
            (false, None) => (2, 0, lower),
        }
    };
    plugins.sort_by_key(|name| rank(name));
    plugins
}

/// Meshes, textures and plugins in the output: its own records (`meta.ini`, its update cache) aside.
fn count_files(output_dir: &Path) -> usize {
    walkdir::WalkDir::new(output_dir)
        .min_depth(1)
        .into_iter()
        .flatten()
        .filter(|e| e.file_type().is_file())
        .filter(|e| e.depth() > 1 || plugin::is_plugin(e.path()))
        .count()
}

/// `plugins` active, at the end of `plugins.txt` and `loadorder.txt`, in this order.
fn put_plugins_last(profile_dir: &Path, plugins: &[String]) -> Result<()> {
    let is_ours = |name: &str| plugins.iter().any(|p| p.eq_ignore_ascii_case(name));
    remove_plugins(profile_dir, is_ours)?;
    for (file, prefix) in [("plugins.txt", "*"), ("loadorder.txt", "")] {
        let path = profile_dir.join(file);
        let mut lines = read_lines(&path);
        lines.extend(plugins.iter().map(|p| format!("{prefix}{p}")));
        std::fs::write(&path, lines.join("\r\n") + "\r\n").at(&path)?;
    }
    Ok(())
}

/// Take the plugins `matches` picks out of `plugins.txt` and `loadorder.txt`.
fn remove_plugins(profile_dir: &Path, matches: impl Fn(&str) -> bool) -> Result<()> {
    for file in ["plugins.txt", "loadorder.txt"] {
        let path = profile_dir.join(file);
        if !path.is_file() {
            continue;
        }
        let lines: Vec<String> = read_lines(&path)
            .into_iter()
            .filter(|l| l.starts_with('#') || !matches(l.trim_start_matches('*')))
            .collect();
        std::fs::write(&path, lines.join("\r\n") + "\r\n").at(&path)?;
    }
    Ok(())
}

fn read_lines(path: &Path) -> Vec<String> {
    let raw = std::fs::read_to_string(path).unwrap_or_else(|_| mo2::PROFILE_HEADER.to_string());
    raw.lines().map(str::trim_end).filter(|l| !l.is_empty()).map(String::from).collect()
}

#[cfg(test)]
mod tests;
