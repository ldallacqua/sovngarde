//! The startup test: start the list or the release candidate the way Play does, wait for the main
//! menu, let the plugins finish their start-up work, close the game, and report what the logs and
//! MO2's Overwrite show. It needs no input and no extra mods, so an AI agent can run it on a free
//! PC. It doesn't enter the world: a new game, places and saves are still a person's test.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant, SystemTime};

use chrono::{DateTime, Local};
use serde::{Deserialize, Serialize};

use crate::constants::{LAB_PROFILE, MO2_PROFILE};
use crate::ini::IniDocument;
use crate::workspace::Layout;
use crate::{Error, Result, launch};

/// What the test starts.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Build {
    /// The installed list: MO2's `Default` profile, as Play starts it.
    List,
    /// The release candidate: the curation lab's `Curation` profile.
    Candidate,
}

impl Build {
    pub fn profile(self) -> &'static str {
        match self {
            Build::List => MO2_PROFILE,
            Build::Candidate => LAB_PROFILE,
        }
    }
}

/// Where a running test is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Phase {
    /// Play's work: graphics settings, Steam, MO2.
    Launching,
    /// The game loads its data, up to the main menu.
    Loading,
    /// At the main menu, Community Shaders compiles its shaders (the first start after a change).
    Shaders,
    /// At the main menu, waiting for the plugins' logs to go quiet.
    Settling,
    /// Closing the game the way its window's close button does.
    Closing,
}

/// How the game's run went.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Outcome {
    /// The main menu came up, and the game quit when the test closed it.
    MainMenu,
    /// The game didn't show up after Play.
    NotStarted,
    /// The game quit on its own before the main menu: a crash while loading.
    QuitBeforeMenu,
    /// The game quit on its own at the main menu, before the test closed it.
    QuitAtMenu,
    /// No main menu in time. The test closed the game.
    NoMenu,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Verdict {
    /// The main menu came up, every SKSE plugin loaded, and nothing below needs a look.
    Passed,
    /// It started, but a log has errors, Overwrite has new files outside the known caches, or the game
    /// had to be ended.
    Warnings,
    /// No main menu, a plugin that didn't load, or a crash log.
    Failed,
}

/// One SKSE plugin, from `skse64.log`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PluginLoad {
    /// The DLL's file name.
    pub file: String,
    /// The name the plugin gives itself, when it loaded.
    pub name: Option<String>,
    pub loaded: bool,
    /// SKSE's line about it, when it didn't load.
    pub message: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Level {
    Error,
    Warning,
}

/// An error or warning line in a plugin's log, with how many times it appeared.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LogIssue {
    pub log: String,
    pub level: Level,
    pub text: String,
    pub count: usize,
}

/// Files the run wrote to MO2's Overwrite, grouped by folder.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OverwriteGroup {
    /// A folder (ending in `/`) or a file, relative to Overwrite.
    pub path: String,
    /// Files that weren't there before.
    pub new: usize,
    /// Files that were there and got written again.
    pub changed: usize,
    /// The size of both.
    pub bytes: u64,
    /// A cache a mod rebuilds on its own ([`CACHES`]): new files there are expected.
    #[serde(default)]
    pub cache: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Report {
    pub build: Build,
    pub profile: String,
    pub started_at: DateTime<Local>,
    pub outcome: Outcome,
    pub verdict: Verdict,
    /// From Play to the main menu.
    pub main_menu_secs: Option<u64>,
    /// How long Community Shaders compiled its shaders, when it did.
    pub shaders_secs: Option<u64>,
    /// False when the logs were still busy at the settle limit and the test closed the game anyway.
    pub settled: bool,
    /// The game didn't quit when asked, and the test ended it.
    pub forced_close: bool,
    pub total_secs: u64,
    pub plugins: Vec<PluginLoad>,
    /// Errors first, then warnings.
    pub issues: Vec<LogIssue>,
    /// Crash logs the run left, by file name.
    pub crash_logs: Vec<String>,
    pub overwrite: Vec<OverwriteGroup>,
}

/// How long MO2 and the game get to show up (MO2's first start builds Root Builder's backup).
const START_TIMEOUT: Duration = Duration::from_secs(120);
/// How long the game gets to reach the main menu.
const MENU_TIMEOUT: Duration = Duration::from_secs(600);
/// At the main menu: the plugins' logs must be quiet this long...
const QUIET: Duration = Duration::from_secs(20);
/// ...but the test waits no longer than this.
const SETTLE_LIMIT: Duration = Duration::from_secs(1200);
const CLOSE_TIMEOUT: Duration = Duration::from_secs(30);
/// Looks in a row without the game before it counts as gone: SKSE's loader quits before the game
/// it starts shows up.
const GONE_LOOKS: u32 = 3;
const POLL: Duration = Duration::from_secs(1);
/// Reports kept per profile.
const KEEP: usize = 20;
/// Issues kept per log, so one noisy log can't bury the others.
const ISSUES_PER_LOG: usize = 25;

/// SKSE writes this when the game's data is loaded: the main menu is up.
const MAIN_MENU_MARK: &str = "dispatch message (8)";
const SKSE_LOG: &str = "skse64.log";
const SHADERS_LOG: &str = "CommunityShaders.log";
const SHADERS_START: &str = "Disk cache outdated";
const SHADERS_DONE: &str = "Saved disk cache info";
/// Community Shaders' plugin, the cache info it writes after a compile (`Data\ShaderCache\Info.ini`), and the
/// folder of its features' INIs.
const SHADERS_DLL: &str = "SKSE/Plugins/CommunityShaders.dll";
const SHADERS_CACHE_INFO: &str = "ShaderCache/Info.ini";
const SHADERS_FEATURES: &str = "Shaders/Features";

/// Overwrite folders where mods keep caches they rebuild on their own. New files there are expected:
/// Community Shaders compiles shaders as the game needs them, and rebuilds its water caches (Unified
/// Water's flowmap among them, 100 MB) when the load order changes.
const CACHES: &[&str] = &["ShaderCache/", "SKSE/Plugins/CommunityShaders/", "textures/water/flowmaps/"];

/// Log lines at the error level that aren't problems, as their own authors say.
const HARMLESS: &[&str] = &[
    // Terrain Helper, at the critical level: "If you use Community Shaders this message is okay."
    "ENB is not loaded, TerrainHelper for ENB is disabled",
];

/// SKSE's logs: `Documents\My Games\Skyrim Special Edition\SKSE`.
pub fn skse_log_dir() -> Option<PathBuf> {
    dirs::document_dir().map(|d| d.join("My Games").join("Skyrim Special Edition").join("SKSE"))
}

/// A log a report names (`skse64.log`, a plugin's log, a crash log), if it is still in SKSE's log folder.
pub fn log_path(name: &str) -> Option<PathBuf> {
    inside(&skse_log_dir()?, name)
}

/// `name` under `dir`, at most one folder down, when it is a file. Names that leave `dir` are refused.
pub(crate) fn inside(dir: &Path, name: &str) -> Option<PathBuf> {
    let relative = Path::new(name);
    let parts = relative.components().count();
    let plain = relative.components().all(|part| matches!(part, std::path::Component::Normal(_)));
    if !plain || parts == 0 || parts > 2 {
        return None;
    }
    let path = dir.join(relative);
    path.is_file().then_some(path)
}

/// Run the test: start `build` the way Play does, and report. `progress` hears each phase once.
/// When `cancel` is set, the game is closed and the run ends with [`Error::Cancelled`].
pub fn run(layout: &Layout, build: Build, progress: &dyn Fn(Phase), cancel: &AtomicBool) -> Result<Report> {
    let logs = skse_log_dir().ok_or_else(|| Error::Other("The Documents folder was not found.".into()))?;
    let before = Before {
        started_at: Local::now(),
        since: SystemTime::now() - Duration::from_secs(2),
        clock: Instant::now(),
        overwrite: scan(&layout.mo2().join("overwrite")),
        crash_logs: crash_logs(&logs),
    };

    progress(Phase::Launching);
    match build {
        Build::List => launch::play(layout)?,
        Build::Candidate => launch::play_candidate(layout)?,
    }
    let mut watch = Watch { layout, cancel, misses: 0 };
    let run = match drive(&mut watch, &logs, before.since, before.clock, progress) {
        Ok(run) => run,
        Err(e) => {
            launch::close_game(layout, CLOSE_TIMEOUT);
            return Err(e);
        }
    };

    let mut forced_close = false;
    if matches!(run.outcome, Outcome::MainMenu | Outcome::NoMenu) {
        progress(Phase::Closing);
        forced_close = launch::close_game(layout, CLOSE_TIMEOUT);
    }
    // Let MO2 tidy up after the game (Root Builder clears the game folder) and quit.
    launch::wait_for_game_exit(layout, POLL, &AtomicBool::new(false));
    let waiting = Instant::now();
    while launch::mo2_running(layout) && waiting.elapsed() < CLOSE_TIMEOUT {
        std::thread::sleep(POLL);
    }

    let report = collect(layout, build, &before, &run, forced_close, &logs);
    // The report is the answer; a failed save only loses the history.
    let _ = save(layout, &report);
    Ok(report)
}

/// The latest report for `build`, if any.
pub fn latest(layout: &Layout, build: Build) -> Option<Report> {
    let name = saved(layout, build.profile()).pop()?;
    let text = std::fs::read_to_string(reports_dir(layout).join(name)).ok()?;
    serde_json::from_str(&text).ok()
}

/// What the run starts from.
struct Before {
    started_at: DateTime<Local>,
    /// Files changed since this are the run's.
    since: SystemTime,
    clock: Instant,
    overwrite: BTreeMap<String, (u64, SystemTime)>,
    crash_logs: Vec<String>,
}

/// What the game did.
struct Run {
    outcome: Outcome,
    main_menu_secs: Option<u64>,
    settled: bool,
}

/// Looks at the game once per [`POLL`], and notices `cancel`.
struct Watch<'a> {
    layout: &'a Layout,
    cancel: &'a AtomicBool,
    /// Looks in a row without the game.
    misses: u32,
}

impl Watch<'_> {
    fn tick(&mut self) -> Result<()> {
        std::thread::sleep(POLL);
        if self.cancel.load(Ordering::Relaxed) {
            return Err(Error::Cancelled);
        }
        self.misses = if launch::session(self.layout).game_running { 0 } else { self.misses + 1 };
        Ok(())
    }

    fn running(&self) -> bool {
        self.misses == 0
    }

    fn gone(&self) -> bool {
        self.misses >= GONE_LOOKS
    }
}

/// Watch a start of the game from Play (at `clock`) to the main menu, then wait there until Community Shaders has
/// compiled its shaders and the plugins' logs are quiet. Logs changed since `since` are this start's. The game is
/// left running: the caller closes it.
fn drive(watch: &mut Watch, logs: &Path, since: SystemTime, clock: Instant, progress: &dyn Fn(Phase)) -> Result<Run> {
    let stopped = |outcome, main_menu_secs| Ok(Run { outcome, main_menu_secs, settled: false });
    loop {
        watch.tick()?;
        if watch.running() {
            break;
        }
        if clock.elapsed() > START_TIMEOUT {
            return stopped(Outcome::NotStarted, None);
        }
    }

    progress(Phase::Loading);
    let loading = Instant::now();
    let menu = loop {
        watch.tick()?;
        if fresh_text(&logs.join(SKSE_LOG), since).is_some_and(|log| log.contains(MAIN_MENU_MARK)) {
            break clock.elapsed().as_secs();
        }
        if watch.gone() {
            return stopped(Outcome::QuitBeforeMenu, None);
        }
        if loading.elapsed() > MENU_TIMEOUT {
            return stopped(Outcome::NoMenu, None);
        }
    };

    let at_menu = Instant::now();
    let mut shown = None;
    loop {
        watch.tick()?;
        if watch.gone() {
            return stopped(Outcome::QuitAtMenu, Some(menu));
        }
        let compiling = fresh_text(&logs.join(SHADERS_LOG), since).is_some_and(|log| shaders_compiling(&log));
        let phase = if compiling { Phase::Shaders } else { Phase::Settling };
        if shown != Some(phase) {
            progress(phase);
            shown = Some(phase);
        }
        let quiet = !compiling && at_menu.elapsed() >= QUIET && quiet_for(logs) >= QUIET;
        if quiet || at_menu.elapsed() > SETTLE_LIMIT {
            return Ok(Run { outcome: Outcome::MainMenu, main_menu_secs: Some(menu), settled: quiet });
        }
    }
}

fn collect(layout: &Layout, build: Build, before: &Before, run: &Run, forced_close: bool, logs: &Path) -> Report {
    let skse = fresh_text(&logs.join(SKSE_LOG), before.since).unwrap_or_default();
    let plugins = plugin_loads(&skse);
    let issues = issues_in(logs, before.since);
    let crash_logs: Vec<String> =
        crash_logs(logs).into_iter().filter(|name| !before.crash_logs.contains(name)).collect();
    let overwrite = changes(&before.overwrite, &scan(&layout.mo2().join("overwrite")));
    let shaders_secs = fresh_text(&logs.join(SHADERS_LOG), before.since).and_then(|log| shader_seconds(&log));
    let verdict = verdict(run.outcome, &plugins, &issues, &crash_logs, &overwrite, forced_close);
    Report {
        build,
        profile: build.profile().to_owned(),
        started_at: before.started_at,
        outcome: run.outcome,
        verdict,
        main_menu_secs: run.main_menu_secs,
        shaders_secs,
        settled: run.settled,
        forced_close,
        total_secs: before.clock.elapsed().as_secs(),
        plugins,
        issues,
        crash_logs,
        overwrite,
    }
}

fn verdict(
    outcome: Outcome,
    plugins: &[PluginLoad],
    issues: &[LogIssue],
    crash_logs: &[String],
    overwrite: &[OverwriteGroup],
    forced_close: bool,
) -> Verdict {
    if outcome != Outcome::MainMenu || plugins.iter().any(|p| !p.loaded) || !crash_logs.is_empty() {
        Verdict::Failed
    } else if forced_close
        || overwrite.iter().any(|g| g.new > 0 && !g.cache)
        || issues.iter().any(|i| i.level == Level::Error)
    {
        Verdict::Warnings
    } else {
        Verdict::Passed
    }
}

/// A file's text when it changed since `since` (logs aren't always UTF-8).
fn fresh_text(path: &Path, since: SystemTime) -> Option<String> {
    let modified = std::fs::metadata(path).and_then(|m| m.modified()).ok()?;
    if modified < since {
        return None;
    }
    std::fs::read(path).ok().map(|bytes| String::from_utf8_lossy(&bytes).into_owned())
}

/// The log files in SKSE's log folder and one level below.
fn log_files(dir: &Path) -> impl Iterator<Item = walkdir::DirEntry> {
    walkdir::WalkDir::new(dir)
        .max_depth(2)
        .into_iter()
        .filter_map(|entry| entry.ok())
        .filter(|entry| entry.file_type().is_file())
}

/// How long no log in `dir` has changed.
fn quiet_for(dir: &Path) -> Duration {
    let newest = log_files(dir).filter_map(|entry| entry.metadata().ok()?.modified().ok()).max();
    newest.and_then(|time| time.elapsed().ok()).unwrap_or(Duration::MAX)
}

/// Crash logs (Crash Logger and its kin write `crash-<date>.log`), by file name.
fn crash_logs(dir: &Path) -> Vec<String> {
    let Ok(entries) = std::fs::read_dir(dir) else { return Vec::new() };
    let mut names: Vec<String> = entries
        .filter_map(|entry| entry.ok()?.file_name().into_string().ok())
        .filter(|name| is_crash_log(name))
        .collect();
    names.sort();
    names
}

fn is_crash_log(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    lower.starts_with("crash-") && lower.ends_with(".log")
}

/// Errors and warnings in the plugins' logs that changed since `since`. SKSE's own logs have no
/// levels; its plugin lines are read by [`plugin_loads`].
fn issues_in(dir: &Path, since: SystemTime) -> Vec<LogIssue> {
    let mut files: Vec<PathBuf> = log_files(dir)
        .map(|entry| entry.into_path())
        .filter(|path| {
            let name = path.file_name().map(|n| n.to_string_lossy().to_ascii_lowercase()).unwrap_or_default();
            name.ends_with(".log") && !name.starts_with("skse64") && !is_crash_log(&name)
        })
        .collect();
    files.sort();
    let mut found: Vec<LogIssue> = files
        .iter()
        .filter_map(|path| {
            let text = fresh_text(path, since)?;
            let name = path.strip_prefix(dir).unwrap_or(path).to_string_lossy().replace('\\', "/");
            Some(issues(&name, &text))
        })
        .flatten()
        .collect();
    found.sort_by_key(|issue| issue.level == Level::Warning);
    found
}

/// The error and warning lines of one log, each text once with its count.
pub(crate) fn issues(log: &str, text: &str) -> Vec<LogIssue> {
    let mut found: Vec<LogIssue> = Vec::new();
    for line in text.lines() {
        let Some((level, message)) = level_of(line) else { continue };
        if message.is_empty() || HARMLESS.iter().any(|harmless| message.contains(harmless)) {
            continue;
        }
        let message: String = message.chars().take(300).collect();
        if let Some(seen) = found.iter_mut().find(|i| i.level == level && i.text == message) {
            seen.count += 1;
        } else if found.len() < ISSUES_PER_LOG {
            found.push(LogIssue { log: log.to_owned(), level, text: message, count: 1 });
        }
    }
    found
}

/// A log line's level and message. Plugin logs start with bracketed fields (time, thread, source
/// file), one of which is the level: `[E]`, `[error]`, `[critical]`, `[W]`, `[warning]`...
fn level_of(line: &str) -> Option<(Level, &str)> {
    let mut rest = line.trim_start();
    for _ in 0..4 {
        let inner = rest.strip_prefix('[')?;
        let end = inner.find(']')?;
        let after = &inner[end + 1..];
        let level = match inner[..end].trim().to_ascii_lowercase().as_str() {
            "e" | "err" | "error" | "c" | "crit" | "critical" | "fatal" => Level::Error,
            "w" | "warn" | "warning" => Level::Warning,
            "i" | "info" | "d" | "debug" | "t" | "trace" => return None,
            _ => {
                rest = after.trim_start();
                continue;
            }
        };
        return Some((level, after.trim_start_matches([':', ' ', '\t']).trim_end()));
    }
    None
}

/// Every SKSE plugin `skse64.log` checked, and whether it loaded.
pub(crate) fn plugin_loads(log: &str) -> Vec<PluginLoad> {
    let lines: Vec<&str> = log.lines().collect();
    let mut plugins = Vec::new();
    for (i, line) in lines.iter().enumerate() {
        let Some(path) = line.trim().strip_prefix("checking plugin ") else { continue };
        let file = path.rsplit(['\\', '/']).next().unwrap_or(path).trim().to_owned();
        let result = lines[i + 1..]
            .iter()
            .take_while(|l| !l.trim().starts_with("checking plugin "))
            .find(|l| l.contains(file.as_str()) && (l.contains("plugin ") || l.contains("couldn't")));
        plugins.push(match result {
            Some(l) if l.contains("loaded correctly") => {
                PluginLoad { name: plugin_name(l, &file), file, loaded: true, message: None }
            }
            // SKSE checks every DLL in its folder. A library a plugin brings along, like Crash Logger's
            // `msdia140.dll`, has no plugin entry points: it isn't a plugin that failed.
            Some(l) if l.contains(NOT_A_PLUGIN) => continue,
            Some(l) => PluginLoad { message: Some(without_folder(l, &file)), file, loaded: false, name: None },
            None => PluginLoad { file, loaded: false, name: None, message: None },
        });
    }
    plugins
}

/// SKSE's words for a DLL in its folder that isn't a plugin.
const NOT_A_PLUGIN: &str = "does not appear to be an SKSE plugin";

/// `plugin C:\...\X.dll (00000001 Some Name 01040000) loaded correctly` → `Some Name`.
fn plugin_name(line: &str, file: &str) -> Option<String> {
    let after = &line[line.find(file)? + file.len()..];
    let inner = &after[after.find('(')? + 1..];
    let inner = &inner[..inner.find(')')?];
    let words: Vec<&str> = inner.split_whitespace().collect();
    (words.len() >= 3).then(|| words[1..words.len() - 1].join(" "))
}

/// SKSE's line with the plugin's folder left out.
fn without_folder(line: &str, file: &str) -> String {
    let line = line.trim();
    match (line.find(":\\"), line.find(file)) {
        (Some(drive), Some(at)) if drive > 0 && drive < at => format!("{}{}", &line[..drive - 1], &line[at..]),
        _ => line.to_owned(),
    }
}

/// Whether Community Shaders is compiling: it said its cache is outdated and hasn't saved a new one.
pub(crate) fn shaders_compiling(log: &str) -> bool {
    match (log.rfind(SHADERS_START), log.rfind(SHADERS_DONE)) {
        (Some(start), Some(done)) => start > done,
        (Some(_), None) => true,
        _ => false,
    }
}

/// How long Community Shaders compiled, from its log's `[HH:MM:SS.mmm]` times.
pub(crate) fn shader_seconds(log: &str) -> Option<u64> {
    let time_of = |mark: &str| log.lines().rev().find(|l| l.contains(mark)).and_then(clock_time);
    let (start, done) = (time_of(SHADERS_START)?, time_of(SHADERS_DONE)?);
    let secs = if done >= start { done - start } else { done + 86_400.0 - start };
    Some(secs.round() as u64)
}

/// Whether Community Shaders will use its disk cache, as its own check at start-up decides (2.0.5,
/// `ShaderCache::ValidateDiskCache`). `info` is its cache info, `plugin` its version as it writes it (`2-0-5-0`),
/// and `feature` gives the version in a feature's `Shaders\Features\<name>.ini`, when that file has one.
///
/// The cache is current when its plugin version is this one and every feature is as cached. A feature cached as
/// enabled is installed with the same version. One cached as disabled is either not installed, or installed with
/// the version the cache names: Community Shaders turns some installed features off at run time (Horizon Fix
/// without its plugin) and still writes their version. A blank version means the feature wasn't installed then.
pub(crate) fn shader_cache_current(info: &IniDocument, plugin: &str, feature: &dyn Fn(&str) -> Option<String>) -> bool {
    if info.get("Cache", "PluginVersion") != Some(plugin) {
        return false;
    }
    info.sections().iter().filter(|name| !name.eq_ignore_ascii_case("Cache")).all(|name| {
        // Read the way Community Shaders' INI library reads a boolean.
        let enabled = info
            .get(name, "Enabled")
            .is_some_and(|v| matches!(v.to_ascii_lowercase().as_str(), "true" | "t" | "yes" | "y" | "on" | "1"));
        let cached = info.get(name, "Version").unwrap_or_default();
        match feature(name) {
            Some(installed) => installed == cached && (enabled || !cached.is_empty()),
            None => !enabled,
        }
    })
}

/// Seconds since midnight from a line starting `[HH:MM:SS.mmm]`.
fn clock_time(line: &str) -> Option<f64> {
    let inner = line.trim_start().strip_prefix('[')?;
    let time = &inner[..inner.find(']')?];
    let mut parts = time.split(':');
    let (h, m, s) =
        (parts.next()?.parse::<f64>().ok()?, parts.next()?.parse::<f64>().ok()?, parts.next()?.parse::<f64>().ok()?);
    Some(h * 3600.0 + m * 60.0 + s)
}

/// Every file under `dir`: its path relative to `dir` (with `/`), size and change time.
fn scan(dir: &Path) -> BTreeMap<String, (u64, SystemTime)> {
    walkdir::WalkDir::new(dir)
        .into_iter()
        .filter_map(|entry| entry.ok())
        .filter(|entry| entry.file_type().is_file())
        .filter_map(|entry| {
            let meta = entry.metadata().ok()?;
            let relative = entry.path().strip_prefix(dir).ok()?.to_string_lossy().replace('\\', "/");
            Some((relative, (meta.len(), meta.modified().ok()?)))
        })
        .collect()
}

/// Files that are new or changed, grouped by top folder (by plugin folder under `SKSE/Plugins`), biggest
/// first. Files written again with the same size and time don't count.
pub(crate) fn changes(
    before: &BTreeMap<String, (u64, SystemTime)>,
    after: &BTreeMap<String, (u64, SystemTime)>,
) -> Vec<OverwriteGroup> {
    let mut groups: BTreeMap<String, OverwriteGroup> = BTreeMap::new();
    for (path, &(bytes, _)) in after.iter().filter(|(path, now)| before.get(*path) != Some(*now)) {
        let cached = CACHES.iter().find(|c| path.to_ascii_lowercase().starts_with(&c.to_ascii_lowercase()));
        let (key, cache) = cached.map_or_else(|| (group_of(path), false), |folder| ((*folder).to_owned(), true));
        let group =
            groups.entry(key.clone()).or_insert(OverwriteGroup { path: key, new: 0, changed: 0, bytes: 0, cache });
        if before.contains_key(path) {
            group.changed += 1;
        } else {
            group.new += 1;
        }
        group.bytes += bytes;
    }
    let mut groups: Vec<OverwriteGroup> = groups.into_values().collect();
    groups.sort_by(|a, b| b.bytes.cmp(&a.bytes).then_with(|| a.path.cmp(&b.path)));
    groups
}

fn group_of(path: &str) -> String {
    let parts: Vec<&str> = path.split('/').collect();
    let plugin_folder =
        parts.len() >= 3 && parts[0].eq_ignore_ascii_case("SKSE") && parts[1].eq_ignore_ascii_case("Plugins");
    let take = if plugin_folder { 3 } else { 1 };
    if parts.len() > take { format!("{}/", parts[..take].join("/")) } else { path.to_owned() }
}

fn reports_dir(layout: &Layout) -> PathBuf {
    layout.internal().join("game-tests")
}

/// Saved report files for `profile`, oldest first.
fn saved(layout: &Layout, profile: &str) -> Vec<String> {
    let suffix = format!("-{profile}.json");
    let Ok(entries) = std::fs::read_dir(reports_dir(layout)) else { return Vec::new() };
    let mut names: Vec<String> = entries
        .filter_map(|entry| entry.ok()?.file_name().into_string().ok())
        .filter(|name| name.ends_with(&suffix))
        .collect();
    names.sort();
    names
}

/// Keep the report, and the [`KEEP`] newest per profile.
fn save(layout: &Layout, report: &Report) -> Result<()> {
    let dir = reports_dir(layout);
    std::fs::create_dir_all(&dir).map_err(|source| Error::Io { path: dir.clone(), source })?;
    let path = dir.join(format!("{}-{}.json", report.started_at.format("%Y%m%d-%H%M%S"), report.profile));
    std::fs::write(&path, serde_json::to_string_pretty(report)?).map_err(|source| Error::Io { path, source })?;
    let names = saved(layout, &report.profile);
    for old in &names[..names.len().saturating_sub(KEEP)] {
        let _ = std::fs::remove_file(dir.join(old));
    }
    Ok(())
}

pub mod camera;
pub mod still;
pub mod world;

#[cfg(test)]
mod tests;
