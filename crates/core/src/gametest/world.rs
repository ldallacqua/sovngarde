//! The in-world test: a throwaway game in a hidden MO2 profile. AutoTest (a Nexus mod) visits places and
//! photographs NPCs with no input. Sovngarde watches AutoTest's status files, starts the game again after a
//! crash or a freeze and skips the test that broke, then checks that AutoTest's save loads. When Community
//! Shaders' cache is out of date, a start before the tour stays at the main menu until its shaders are compiled.
//! [`camera`] takes pictures of every stop. A **visit** ([`Options::visit`]) goes only to the places asked for,
//! and with [`Options::still`] the player stands still there, so two runs give the same pictures ([`still`]).
//!
//! The tools live only in the test profile: never in the list, the manifest, or the Curation and Default
//! profiles. See docs/WORLD_TEST.md.

use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;
use std::time::{Duration, Instant, SystemTime};

use chrono::{DateTime, Local};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use super::camera::{self, Camera, Frame, Oddity};
use super::still;
use super::{
    Before, Build, CLOSE_TIMEOUT, KEEP, Level, LogIssue, Outcome, OverwriteGroup, POLL, PluginLoad, SHADERS_CACHE_INFO,
    SHADERS_DLL, SHADERS_FEATURES, SHADERS_LOG, SKSE_LOG, START_TIMEOUT, Verdict, Watch, changes, crash_logs, drive,
    fresh_text, issues_in, plugin_loads, reports_dir, scan, shader_cache_current, shader_seconds, shaders_compiling,
    skse_log_dir,
};
use crate::error::IoContext;
use crate::ini::IniDocument;
use crate::workspace::Layout;
use crate::{Error, Result, archive, game, launch, mo2, modlist, plugin};

/// The test profile. Made from the build's profile at each run, and removed after it.
pub const TEST_PROFILE: &str = "SovngardeTest";
/// The tools, in one MO2 mod.
pub const TOOLS_MOD: &str = "Sovngarde Test Tools";
/// The tools' INIs and AutoTest's files for the run.
pub const RUN_MOD: &str = "Sovngarde Test Run";
/// Where PapyrusUtil keeps the JSON files AutoTest reads and writes.
const STORAGE: &str = "SKSE/Plugins/StorageUtilData";
const CONFIG_FILE: &str = "AutoTest_Config.json";
const AUTOTEST_ESP: &str = "AutoTest.esp";
const START_ON_SAVE_INI: &str = "SKSE/Plugins/po3_StartOnSave.ini";
const COC_ON_LOAD_INI: &str = "SKSE/Plugins/CocOnLoad.ini";
const SHADERS_SETTINGS: &str = "SKSE/Plugins/CommunityShaders/SettingsUser.json";
/// Community Shaders takes a picture of its own on Print Screen (`Menu.ScreenshotKey`, 44 by default) into the
/// game folder's `Screenshots`. Under MO2 that is Overwrite's `Root`: 11 MB per NPC, kept after the run. The run
/// moves it to F24 (a Windows key code), which no keyboard has.
const SHADERS_SCREENSHOT_KEY: u32 = 0x87;
const ENGINE_FIXES_TOML: &str = "SKSE/Plugins/EngineFixes.toml";
/// Where the new game starts. `coc` from the main menu skips the intro, and saving works.
const START_CELL: &str = "RiverwoodSleepingGiantInn";
/// Plugins that open a menu as soon as a new game starts. A menu pauses AutoTest's scripts, so the test
/// profile turns them off.
const NEW_GAME_STARTS: &[&str] = &["Alternate Start - Live Another Life.esp"];
/// The test's own plugin, in the run mod: it answers first-run prompts.
const RUN_PLUGIN: &str = "Sovngarde Test Run.esp";
/// First-run prompts and the global that says the player answered: (plugin, global). A message box pauses
/// AutoTest's scripts, so [`RUN_PLUGIN`] sets each global to 1. The plugins stay on.
const PROMPT_GLOBALS: &[(&str, &str)] = &[
    // Survival Mode asks to turn itself on once the player is outdoors. Riverwood and Whiterun outskirts
    // waited on it for 5 minutes and counted as frozen (run 6).
    ("ccqdrsse001-survivalmode.esl", "Survival_PlayerHasBeenPrompted"),
];
/// Starts of the game for the tour, restarts included.
const MAX_LAUNCHES: usize = 6;
/// From the start of the game to AutoTest's first test: loading and the new game. Community Shaders compiles its
/// shaders in a start of their own before the tour ([`Ctx::warm_up`]); this also covers a compile that its check
/// ([`shaders_outdated`]) didn't foresee.
const FIRST_TEST_TIMEOUT: Duration = Duration::from_secs(900);
/// No test status changed this long: the game is frozen.
const FROZEN_AFTER: Duration = Duration::from_secs(300);
/// AutoTest quits the game after its last test.
const QUIT_TIMEOUT: Duration = Duration::from_secs(60);
/// From the start of the game to AutoTest's save and quit, when no test is left. Shaders are compiled by then.
const SAVE_TIMEOUT: Duration = Duration::from_secs(300);
/// From the start of the game to the save loaded.
const LOAD_TIMEOUT: Duration = Duration::from_secs(300);
/// The loaded save keeps running this long before the test closes the game.
const LOADED_FOR: Duration = Duration::from_secs(30);
/// How long a running MO2 gets to close before the test profile is made.
const MO2_CLOSE_TIMEOUT: Duration = Duration::from_secs(15);
/// Runs whose screenshots are kept.
const KEEP_SHOTS: usize = 6;
/// How long AutoTest's camera turns in a place, in seconds: on the tour, and on a visit.
const TURN_SECS: u64 = 5;
const VISIT_TURN_SECS: u64 = 15;
/// Pictures kept of each stop: on the tour, and on a visit.
const PICTURES: usize = 3;
const VISIT_PICTURES: usize = 8;
/// A place fades in from black: its pictures start this long after AutoTest's camera does.
const FADE: Duration = Duration::from_millis(1500);
/// A still view's picture is from at least this long before the next step turns the player.
const STILL_MARGIN: Duration = Duration::from_millis(500);
/// The hour of the day, in Skyrim.esm.
const HOUR_GLOBAL: &str = "GameHour";
/// SKSE's messages for a loaded save and a new game, in `skse64.log`.
const LOADED_SAVE_MARK: &str = "dispatch message (3)";
const NEW_GAME_MARK: &str = "dispatch message (7)";

// --- Tools ---------------------------------------------------------------------------------

struct Tool {
    name: &'static str,
    mod_id: u64,
    file_id: u64,
    archive: &'static str,
    bytes: u64,
    blake3: &'static str,
    /// Take only this file of the archive, to this path in the mod. `None`: everything but sources and readmes.
    only: Option<(&'static str, &'static str)>,
}

/// Downloaded after the owner's yes on each file and size (2026-12-03). Each MD5 matched Nexus's.
const TOOLS: [Tool; 5] = [
    Tool {
        name: "Start On Save",
        mod_id: 50054,
        file_id: 795157,
        archive: "Start On Save-50054-2-8-0-795157.7z",
        bytes: 7_360_887,
        blake3: "a1614f594024b5373d4ef474b7c97fd5bb695bb047fef8afb4c4f6021d7b2d51",
        // The build for the game's 1.5.97. Sovngarde writes the INI.
        only: Some((
            "Start On Save FOMOD Installer/SE/SKSE/Plugins/po3_StartOnSave.dll",
            "SKSE/Plugins/po3_StartOnSave.dll",
        )),
    },
    Tool {
        name: "PapyrusUtil SE",
        mod_id: 13048,
        file_id: 122686,
        archive: "PapyrusUtil SE - Scripting Utility Functions-13048-3-9-1580810594.zip",
        bytes: 563_031,
        blake3: "96f1920a243ae03e214d86af3605c9155ea7c4f819a3f3a7262604b06d76a299",
        only: None,
    },
    Tool {
        name: "ConsoleUtilSSE",
        mod_id: 24858,
        file_id: 126531,
        archive: "ConsoleUtilSSE-24858-1-2-0-1583021370.zip",
        bytes: 263_863,
        blake3: "9f9862305ea32fa3c730dd65e86ff235909544c04fce39c96e358fc8e6b74f69",
        only: None,
    },
    Tool {
        name: "AutoTest",
        mod_id: 42520,
        file_id: 344239,
        archive: "AutoTest-42520-1-2-0-1672248467.7z",
        bytes: 46_552,
        blake3: "365e031ecf9d1ddfc9e8c666967353f29594775323853b4b3db4ea58b377f65a",
        only: None,
    },
    Tool {
        name: "COC On Load",
        mod_id: 150616,
        file_id: 630777,
        archive: "CocOnLoad-150616-1-0-0-1748120745.zip",
        bytes: 277_780,
        blake3: "ad60218ae273738121c57d624c48ffd8943cc052fea16eb8cd1448a456950013",
        // 1.0.0: the newer files mention 1.7.99+. The DLL is built for both 1.5.97 and 1.6. Sovngarde
        // writes the INI.
        only: Some(("CocOnLoad/SKSE/Plugins/CocOnLoad.dll", "SKSE/Plugins/CocOnLoad.dll")),
    },
];

/// The start of the tools mod's `notes`. The rest names the files, so other files mean a new install.
const TOOLS_NOTE: &str = "Sovngarde test tools v1:";

/// A tool archive the test needs.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ToolFile {
    pub name: String,
    pub mod_id: u64,
    pub file_id: u64,
    pub bytes: u64,
}

/// The tool archives that aren't in MO2's downloads yet. Downloads need the owner's yes on each file and size.
pub fn missing_tools(layout: &Layout) -> Vec<ToolFile> {
    let downloads = layout.mo2().join("downloads");
    TOOLS
        .iter()
        .filter(|t| !downloads.join(t.archive).is_file())
        .map(|t| ToolFile { name: t.name.into(), mod_id: t.mod_id, file_id: t.file_id, bytes: t.bytes })
        .collect()
}

/// A mod folder the test makes. It is never part of a build.
pub fn is_test_mod(name: &str) -> bool {
    name.eq_ignore_ascii_case(TOOLS_MOD) || name.eq_ignore_ascii_case(RUN_MOD)
}

fn tools_note() -> String {
    let files: Vec<String> = TOOLS.iter().map(|t| t.file_id.to_string()).collect();
    format!("{TOOLS_NOTE} {}", files.join(" "))
}

fn meta_ini(notes: &str) -> String {
    format!(
        "[General]\r\ngameName=SkyrimSE\r\nmodid=0\r\nversion=\r\nnewestVersion=\r\ncategory=\r\ninstallationFile=\r\n\
         notes={notes}\r\n"
    )
}

/// Install the tools into their mod from MO2's downloads, unless they are there already. Each archive must be
/// the file the owner said yes to: same size, same BLAKE3.
fn ensure_tools(layout: &Layout) -> Result<()> {
    let dir = layout.mo2_mods().join(TOOLS_MOD);
    let note = tools_note();
    let installed = IniDocument::load(&dir.join("meta.ini"))
        .is_ok_and(|ini| ini.get("General", "notes").is_some_and(|n| n.trim() == note));
    if installed && dir.join(AUTOTEST_ESP).is_file() {
        return Ok(());
    }

    let missing = missing_tools(layout);
    if !missing.is_empty() {
        let list: Vec<String> = missing
            .iter()
            .map(|t| format!("{} (`sovngarde curate get {} {} --yes`, {} bytes)", t.name, t.mod_id, t.file_id, t.bytes))
            .collect();
        return Err(Error::Precondition(format!(
            "The in-world test needs tools that aren't downloaded: {}. Downloads need the owner's yes on each file \
             and size.",
            list.join("; ")
        )));
    }
    let downloads = layout.mo2().join("downloads");
    for tool in &TOOLS {
        let path = downloads.join(tool.archive);
        let bytes = std::fs::metadata(&path).at(&path)?.len();
        if bytes != tool.bytes || modlist::hash_file(&path)? != tool.blake3 {
            return Err(Error::Precondition(format!(
                "{} in MO2's downloads isn't the file the owner said yes to. Delete it and download it again: \
                 `sovngarde curate get {} {} --yes`.",
                tool.archive, tool.mod_id, tool.file_id
            )));
        }
    }

    let staging = layout.internal().join("tmp").join("test-tools");
    if staging.exists() {
        std::fs::remove_dir_all(&staging).at(&staging)?;
    }
    let built = staging.join("mod");
    std::fs::create_dir_all(&built).at(&built)?;
    for (i, tool) in TOOLS.iter().enumerate() {
        let out = staging.join(i.to_string());
        archive::extract(&downloads.join(tool.archive), &out)?;
        match tool.only {
            Some((from, to)) => {
                let (from, to) = (out.join(from), built.join(to));
                if let Some(parent) = to.parent() {
                    std::fs::create_dir_all(parent).at(parent)?;
                }
                std::fs::copy(&from, &to).at(&from)?;
            }
            None => {
                archive::copy_dir_filtered(&out, &built, keep_tool_file)?;
            }
        }
    }
    let meta = built.join("meta.ini");
    std::fs::write(&meta, meta_ini(&note)).at(&meta)?;
    if dir.exists() {
        std::fs::remove_dir_all(&dir).at(&dir)?;
    }
    if std::fs::rename(&built, &dir).is_err() {
        archive::copy_dir(&built, &dir)?;
    }
    let _ = std::fs::remove_dir_all(&staging);
    Ok(())
}

/// Scripts' sources and readmes stay out of the tools mod.
fn keep_tool_file(rel: &Path) -> bool {
    let source = rel.components().any(|c| c.as_os_str().eq_ignore_ascii_case("Source"));
    let readme = rel.components().count() == 1
        && rel.extension().is_some_and(|e| e.eq_ignore_ascii_case("txt") || e.eq_ignore_ascii_case("md"));
    !source && !readme
}

// --- The tour ------------------------------------------------------------------------------

/// An AutoTest test suite.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Suite {
    /// `cow` or `coc` to a place, then the camera turns around the player.
    Locations,
    /// An NPC is placed in front of the player, and AutoTest takes a screenshot.
    Npcs,
}

impl Suite {
    const ALL: [Suite; 2] = [Suite::Locations, Suite::Npcs];

    /// AutoTest's name, in its file names.
    fn name(self) -> &'static str {
        match self {
            Suite::Locations => "Locations",
            Suite::Npcs => "NPCs",
        }
    }

    fn file(self, kind: &str) -> String {
        format!("AutoTest_{}_{kind}.json", self.name())
    }

    /// `turn`: seconds of camera per place. NPCs keep their clothes.
    fn config(self, turn: u64) -> Value {
        match self {
            Suite::Locations => json!({ "panoramic_time_secs": format!("{turn}.0") }),
            Suite::Npcs => json!({ "non_nude": "true" }),
        }
    }
}

struct Stop {
    suite: Suite,
    /// AutoTest's test name: `World/x/y` for `cow`, a cell for `coc`, `plugin/base form id` (decimal) for an NPC.
    name: &'static str,
    label: &'static str,
}

/// What the test visits, checked against Skyrim.esm on 2026-12-03. A wrong cell name makes `coc` do nothing
/// while AutoTest still says ok.
const TOUR: &[Stop] = &[
    Stop { suite: Suite::Locations, name: "Tamriel/4/-12", label: "Riverwood" },
    Stop { suite: Suite::Locations, name: "Tamriel/5/-10", label: "Riverwood bridge" },
    Stop { suite: Suite::Locations, name: "Tamriel/4/-3", label: "Whiterun outskirts" },
    Stop { suite: Suite::Locations, name: "RiverwoodSleepingGiantInn", label: "Sleeping Giant Inn" },
    Stop { suite: Suite::Locations, name: "WhiterunBanneredMare", label: "The Bannered Mare" },
    Stop { suite: Suite::Locations, name: "WhiterunDragonsreach", label: "Dragonsreach" },
    Stop { suite: Suite::Locations, name: "BleakFallsBarrow01", label: "Bleak Falls Barrow" },
    Stop { suite: Suite::Locations, name: "HighHrothgar", label: "High Hrothgar" },
    Stop { suite: Suite::Locations, name: "SolitudeBluePalace", label: "Blue Palace" },
    Stop { suite: Suite::Locations, name: "WindhelmPalaceoftheKings", label: "Palace of the Kings" },
    Stop { suite: Suite::Locations, name: "RiftenBeeandBarb", label: "The Bee and Barb" },
    Stop { suite: Suite::Locations, name: "MarkarthUnderstoneKeep", label: "Understone Keep" },
    // 0x000A2C8E, 0x00013BA1, 0x0001414D, 0x0001A696.
    Stop { suite: Suite::Npcs, name: "Skyrim.esm/666766", label: "Lydia" },
    Stop { suite: Suite::Npcs, name: "Skyrim.esm/80801", label: "Belethor" },
    Stop { suite: Suite::Npcs, name: "Skyrim.esm/82253", label: "Ulfric Stormcloak" },
    Stop { suite: Suite::Npcs, name: "Skyrim.esm/108182", label: "Aela the Huntress" },
];

/// What a run does besides the tour.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Options {
    /// Go only to these, and skip the save check: a stop of the tour by its label, `World/x/y` for an outdoor cell,
    /// a cell's editor ID, or `Plugin.esm/form id` for an NPC. Empty: the whole test.
    pub visit: Vec<String>,
    /// The hour the new game starts at (0 to 24), to see a place at night.
    pub hour: Option<f32>,
    /// With `visit`: the player stands at one spot and looks one way per picture, always the same ([`still`]). A place
    /// may say where after an `@` ([`still::parse`]).
    pub still: bool,
    /// With `still`: the weather outdoors ([`still::weather`]). `None`: clear.
    pub weather: Option<String>,
    /// Only load this save (`.ess`), a copy of it, with the profile's mods as a player has them: does an old save
    /// still work with the list as it is now? No tour, and no save made.
    pub load: Option<PathBuf>,
}

impl Options {
    fn turn_secs(&self) -> u64 {
        match (self.still, self.visit.is_empty()) {
            (true, _) => still::SECS,
            (_, true) => TURN_SECS,
            _ => VISIT_TURN_SECS,
        }
    }

    /// The hour the game gets. Still pictures always have one.
    fn hour(&self) -> Option<f32> {
        self.hour.or(self.still.then_some(still::HOUR))
    }
}

/// The run's stops, none run yet. Without a screen, the NPCs are left out.
fn stops(options: &Options, screen: bool) -> Result<Vec<WorldTest>> {
    if let Some(save) = &options.load {
        if !options.visit.is_empty() || options.still || options.hour.is_some() {
            return Err(Error::Precondition("Loading a save visits no place and keeps its own hour.".into()));
        }
        if !(save.is_file() && save.extension().is_some_and(|e| e.eq_ignore_ascii_case("ess"))) {
            return Err(Error::Precondition(format!("{} isn't a save (.ess).", save.display())));
        }
        return Ok(Vec::new());
    }
    let test = |suite, name: String, label: String| WorldTest {
        suite,
        name,
        label,
        outcome: TestOutcome::NotRun,
        secs: None,
        screenshot: None,
        pictures: Vec::new(),
        still: None,
    };
    let known = |s: &Stop| test(s.suite, s.name.into(), s.label.into());
    let mut all: Vec<WorldTest> = Vec::new();
    if options.visit.is_empty() {
        all.extend(TOUR.iter().map(known));
    }
    if options.still && options.visit.is_empty() {
        return Err(Error::Precondition("Still pictures need a place to visit.".into()));
    }
    if options.weather.is_some() && !options.still {
        return Err(Error::Precondition("Only still pictures can have a weather.".into()));
    }
    let weather = still::weather(options.weather.as_deref())?;
    for (place, wanted) in options.visit.iter().enumerate() {
        let (asked, pose) = if options.still {
            let (asked, pose) = still::parse(wanted)?;
            (asked, Some(pose))
        } else {
            (wanted.trim(), None)
        };
        let same = |s: &&Stop| s.label.eq_ignore_ascii_case(asked) || s.name.eq_ignore_ascii_case(asked);
        let stop = match TOUR.iter().find(same) {
            Some(stop) => known(stop),
            None => {
                let (suite, name) = parse_stop(asked).ok_or_else(|| {
                    Error::Precondition(format!(
                        "{asked} isn't a place to visit. Give World/x/y (Tamriel/4/-12), a cell's editor ID, an NPC as \
                         Plugin.esm/form id (Skyrim.esm/0x13BA1), or a stop of the tour by its name."
                    ))
                })?;
                test(suite, name, asked.to_owned())
            }
        };
        if let Some(pose) = pose {
            if stop.suite == Suite::Npcs {
                return Err(Error::Precondition(format!("{asked} is an NPC. Still pictures are of places.")));
            }
            for step in still::steps(place, &stop.name, &stop.label, &pose, weather) {
                all.push(WorldTest {
                    still: Some(StillStep { place, picture: step.picture }),
                    ..test(stop.suite, step.command, step.label)
                });
            }
            continue;
        }
        if !all.iter().any(|t| t.name.eq_ignore_ascii_case(&stop.name)) {
            all.push(stop);
        }
    }
    all.retain(|t| screen || t.suite != Suite::Npcs);
    if all.is_empty() {
        return Err(Error::Precondition("No screen is on, and NPCs can't be seen without one.".into()));
    }
    Ok(all)
}

/// AutoTest's name for a stop. It ends up in a console command, so only plain names pass.
fn parse_stop(text: &str) -> Option<(Suite, String)> {
    let word = |s: &str| !s.is_empty() && s.chars().all(|c| c.is_ascii_alphanumeric() || c == '_');
    let parts: Vec<&str> = text.split('/').collect();
    match parts[..] {
        [cell] if word(cell) => Some((Suite::Locations, cell.to_owned())),
        [world, x, y] if word(world) => {
            let (x, y): (i16, i16) = (x.parse().ok()?, y.parse().ok()?);
            Some((Suite::Locations, format!("{world}/{x}/{y}")))
        }
        [plugin, id] if crate::manifest::is_safe_name(plugin) && plugin.to_lowercase().contains(".es") => {
            let hex = id.strip_prefix("0x").or_else(|| id.strip_prefix("0X"));
            let id = hex.map_or_else(|| id.parse().ok(), |hex| u32::from_str_radix(hex, 16).ok())?;
            Some((Suite::Npcs, format!("{plugin}/{id}")))
        }
        _ => None,
    }
}

// --- The report ----------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum TestOutcome {
    Passed,
    /// The game crashed during it.
    Crashed,
    /// The game stopped answering during it, and the test closed it.
    Frozen,
    /// The run ended before it.
    NotRun,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WorldTest {
    pub suite: Suite,
    /// AutoTest's test name.
    pub name: String,
    pub label: String,
    pub outcome: TestOutcome,
    pub secs: Option<u64>,
    /// The picture that shows the stop best, in the run's screenshots folder.
    pub screenshot: Option<String>,
    /// The window's pictures during it, oldest first ([`camera`]). Of a stop that broke, the last ones.
    #[serde(default)]
    pub pictures: Vec<String>,
    /// This run's only: what a step of a still visit does.
    #[serde(skip)]
    pub still: Option<StillStep>,
}

/// What a [`WorldTest`] does in a still visit ([`still::Step`]).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct StillStep {
    /// Its place, counted from 0.
    pub place: usize,
    pub picture: Option<String>,
}

/// A picture that shows something no place should.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OddPicture {
    /// The stop's label.
    pub label: String,
    pub file: String,
    pub oddity: Oddity,
}

/// Whether AutoTest's save loads.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum SaveLoad {
    /// The save loaded.
    Loaded,
    /// AutoTest's save didn't finish: the game stopped answering while saving, or quit.
    NotSaved,
    /// The game stayed at the main menu: the save didn't load.
    NotLoaded,
    /// The game crashed while loading the save, or right after.
    Crashed,
    /// The save loaded, then the game stopped answering.
    Frozen,
    /// The tour ended early, so this wasn't tried.
    NotRun,
}

/// How a start of the game began, from SKSE's log.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum GameStart {
    NewGame,
    LoadedSave,
    /// Neither: it didn't get past the main menu.
    Neither,
}

/// How a start of the game ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum GameEnd {
    /// AutoTest finished and quit the game (or the test closed it after).
    Finished,
    Crashed,
    /// No progress in time: the test closed the game.
    Frozen,
    /// The game didn't show up.
    NotStarted,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Launch {
    pub start: GameStart,
    pub end: GameEnd,
    pub secs: u64,
}

/// Why the tour ended before every test ran.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Halt {
    /// The game didn't start.
    NotStarted,
    /// AutoTest never started a test: something stops the game before it (a menu, a plugin that didn't load).
    NoTests,
    /// The game crashed twice in a row with no test running.
    Crashing,
    /// The game had to be started too many times.
    TooManyLaunches,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WorldReport {
    pub build: Build,
    /// The build's profile. The test ran in a copy of it.
    pub profile: String,
    pub started_at: DateTime<Local>,
    pub verdict: Verdict,
    /// Only the places asked for, with no save check. The app shows whole tests only.
    #[serde(default)]
    pub visit: bool,
    pub total_secs: u64,
    pub halt: Option<Halt>,
    /// The start before the tour that stayed at the main menu while Community Shaders compiled its shaders, when
    /// its cache was out of date ([`shaders_outdated`]). It isn't one of `launches`.
    #[serde(default)]
    pub warm_up: Option<Launch>,
    /// How long Community Shaders compiled its shaders at the main menu, when it did: in the warm-up start, or in
    /// a start its check didn't foresee.
    #[serde(default)]
    pub shaders_secs: Option<u64>,
    pub launches: Vec<Launch>,
    pub tests: Vec<WorldTest>,
    pub save_load: SaveLoad,
    /// No screen was on (see [`crate::hardware::screen_attached`]): the NPC stops were left out, and Engine Fixes'
    /// save screenshot fix was off.
    #[serde(default)]
    pub no_screen: bool,
    /// The run's screenshots folder, under `game-tests/shots` (kept for the newest runs only).
    pub shots: String,
    pub screenshots: Vec<String>,
    #[serde(default)]
    pub odd_pictures: Vec<OddPicture>,
    /// SKSE plugins that didn't load, in any start.
    pub failed_plugins: Vec<PluginLoad>,
    pub crash_logs: Vec<String>,
    pub issues: Vec<LogIssue>,
    pub overwrite: Vec<OverwriteGroup>,
    /// Mods the test profile turned off: they start a new game in a menu, which pauses AutoTest.
    pub disabled_mods: Vec<String>,
    /// Their plugins, and plugins that need them.
    pub disabled_plugins: Vec<String>,
}

/// Where a running test is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum WorldPhase {
    /// Tools, test profile, AutoTest's files.
    Preparing,
    /// Before the tour, a start that stays at the main menu while Community Shaders compiles its shaders (the
    /// first start after a change to it).
    Shaders,
    /// Play's work: graphics settings, Steam, MO2.
    Launching,
    /// The game loads and starts a new game, or a save after a restart.
    Loading,
    Testing,
    /// More starts: one for a save, one to load it.
    SaveLoad,
    Closing,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WorldProgress {
    pub phase: WorldPhase,
    pub done: usize,
    pub total: usize,
    /// The test running now.
    pub current: Option<String>,
    /// Which start of the game this is (1 for the first).
    pub launch: usize,
}

// --- The run -------------------------------------------------------------------------------

/// Run the in-world test with `build`'s mods. `progress` hears each change. When `cancel` is set, the game is
/// closed and the run ends with [`Error::Cancelled`].
pub fn run(
    layout: &Layout,
    build: Build,
    options: &Options,
    progress: &dyn Fn(&WorldProgress),
    cancel: &AtomicBool,
) -> Result<WorldReport> {
    if options.hour.is_some_and(|h| !(0.0..=24.0).contains(&h)) {
        return Err(Error::Precondition("The hour goes from 0 to 24.".into()));
    }
    let screen = crate::hardware::screen_attached();
    let tests = stops(options, screen)?;
    let logs = skse_log_dir().ok_or_else(|| Error::Other("The Documents folder was not found.".into()))?;
    if launch::session(layout).game_running {
        return Err(Error::Precondition("Skyrim is already running.".into()));
    }
    let mut ctx = Ctx::new(layout, logs, progress, screen, tests);
    ctx.show(WorldPhase::Preparing);
    ensure_tools(layout)?;
    launch::close_mo2(layout, MO2_CLOSE_TIMEOUT);
    if launch::mo2_running(layout) {
        return Err(Error::Precondition(
            "Mod Organizer 2 is open and didn't close. Close it, then start the test again.".into(),
        ));
    }
    let selected = mo2::selected_profile(layout);
    let started_at = Local::now();
    let id = started_at.format("%Y%m%d-%H%M%S").to_string();
    let shots = shots_root(layout).join(&id);
    std::fs::create_dir_all(&shots).at(&shots)?;

    ctx.shots = Some(shots.clone());

    let result = tour_and_load(&mut ctx, build, options, &shots, cancel, started_at);
    ctx.show(WorldPhase::Closing);
    wrap_up(layout, selected.as_deref(), build);
    let (before, disabled, halt, save_load) = result?;

    let mut tests = ctx.tests;
    let odd_pictures = give_pictures(&mut tests, &ctx.began, &ctx.ended, &ctx.frames, &shots, options);
    let screenshots = match_shots(&mut tests, &ctx.began, &shots);
    let mut report = WorldReport {
        build,
        profile: build.profile().to_owned(),
        started_at,
        verdict: Verdict::Passed,
        visit: !options.visit.is_empty() || options.load.is_some(),
        total_secs: before.clock.elapsed().as_secs(),
        halt,
        warm_up: ctx.warm_up,
        shaders_secs: ctx.shaders_secs,
        launches: ctx.launches,
        tests,
        save_load,
        no_screen: !ctx.screen,
        shots: id,
        screenshots,
        odd_pictures,
        failed_plugins: ctx.failed_plugins,
        crash_logs: crash_logs(&ctx.logs).into_iter().filter(|n| !before.crash_logs.contains(n)).collect(),
        issues: issues_in(&ctx.logs, before.since),
        overwrite: changes(&before.overwrite, &scan(&layout.mo2().join("overwrite"))),
        disabled_mods: disabled.mods,
        disabled_plugins: disabled.plugins,
    };
    report.verdict = verdict(&report);
    prune_shots(layout);
    // The report is the answer; a failed save only loses the history.
    let _ = save(layout, &report);
    Ok(report)
}

/// The latest in-world report for `build`, if any.
pub fn latest(layout: &Layout, build: Build) -> Option<WorldReport> {
    let name = saved(layout, build.profile(), false).pop()?;
    let text = std::fs::read_to_string(reports_dir(layout).join(name)).ok()?;
    serde_json::from_str(&text).ok()
}

/// The screenshots folder of a report, while it is kept.
pub fn shots_dir(layout: &Layout, report: &WorldReport) -> Option<PathBuf> {
    let dir = shots_root(layout).join(&report.shots);
    (crate::manifest::is_safe_name(&report.shots) && dir.is_dir()).then_some(dir)
}

/// What the tour and the save check leave for the report.
type Toured = (Before, Disabled, Option<Halt>, SaveLoad);

fn tour_and_load(
    ctx: &mut Ctx,
    build: Build,
    options: &Options,
    shots: &Path,
    cancel: &AtomicBool,
    started_at: DateTime<Local>,
) -> Result<Toured> {
    let layout = ctx.layout;
    // Files an earlier run left in Overwrite go back to the run mod, which is made new.
    take_back(layout)?;
    let disabled = prepare_profile(layout, build, shots, options)?;
    write_run_mod(layout, ctx.screen, &ctx.tests, options)?;
    if let Some(save) = &options.load {
        copy_save(save, &test_profile(layout).join("saves"))?;
    }
    let before = Before {
        started_at,
        since: SystemTime::now() - Duration::from_secs(2),
        clock: Instant::now(),
        overwrite: scan(&layout.mo2().join("overwrite")),
        crash_logs: crash_logs(&ctx.logs),
    };
    let mut watch = Watch { layout, cancel, misses: 0 };
    let halt = if shaders_outdated(layout) && ctx.warm_up(&mut watch)? == GameEnd::NotStarted {
        Some(Halt::NotStarted)
    } else if options.load.is_some() {
        None
    } else {
        ctx.tour(&mut watch)?
    };
    let save_load = if halt.is_none() && options.load.is_some() {
        ctx.save_load(&mut watch)?
    } else if halt.is_some() || !options.visit.is_empty() {
        SaveLoad::NotRun
    } else if ctx.make_save(&mut watch)? {
        ctx.save_load(&mut watch)?
    } else {
        SaveLoad::NotSaved
    };
    Ok((before, disabled, halt, save_load))
}

struct Ctx<'a> {
    layout: &'a Layout,
    logs: PathBuf,
    progress: &'a dyn Fn(&WorldProgress),
    shown: Option<WorldProgress>,
    tests: Vec<WorldTest>,
    /// When each test started, by the wall clock, to match the screenshots.
    began: Vec<Option<SystemTime>>,
    /// When each one passed or broke.
    ended: Vec<Option<SystemTime>>,
    /// The run's screenshots folder. None: no pictures.
    shots: Option<PathBuf>,
    /// The pictures of the window during the tour, all starts together.
    frames: Vec<Frame>,
    /// When the run began: the pictures are named by it.
    clock: Instant,
    /// The test running now.
    current: Option<usize>,
    /// When the last look at AutoTest's statuses began.
    looked: Option<SystemTime>,
    launches: Vec<Launch>,
    /// The start before the tour for Community Shaders' shaders, when there was one.
    warm_up: Option<Launch>,
    shaders_secs: Option<u64>,
    failed_plugins: Vec<PluginLoad>,
    /// A screen is on. Without one, the NPC stops are left out and Engine Fixes' save screenshot fix is off.
    screen: bool,
}

impl<'a> Ctx<'a> {
    fn new(
        layout: &'a Layout,
        logs: PathBuf,
        progress: &'a dyn Fn(&WorldProgress),
        screen: bool,
        tests: Vec<WorldTest>,
    ) -> Self {
        let began = vec![None; tests.len()];
        Ctx {
            layout,
            logs,
            progress,
            shown: None,
            tests,
            ended: began.clone(),
            began,
            shots: None,
            frames: Vec::new(),
            clock: Instant::now(),
            current: None,
            looked: None,
            launches: Vec::new(),
            warm_up: None,
            shaders_secs: None,
            failed_plugins: Vec::new(),
            screen,
        }
    }

    fn show(&mut self, phase: WorldPhase) {
        let now = WorldProgress {
            phase,
            done: self.tests.iter().filter(|t| t.outcome != TestOutcome::NotRun).count(),
            total: self.tests.len(),
            current: self.current.map(|i| self.tests[i].label.clone()),
            launch: self.launches.len() + 1,
        };
        if self.shown.as_ref() != Some(&now) {
            (self.progress)(&now);
            self.shown = Some(now);
        }
    }

    /// Read AutoTest's statuses. Returns true when a test started or passed.
    ///
    /// A test's times come from when AutoTest wrote its status, not from when Sovngarde saw it. An NPC stop takes
    /// about 2 seconds, close to the time between looks, and its screenshot is matched by time
    /// ([`match_shots`]). Seen late, each picture went to the next NPC (2026-12-04).
    fn update(&mut self) -> bool {
        let look = SystemTime::now();
        let mut changed = false;
        for suite in Suite::ALL {
            let path = storage_file(self.layout, &suite.file("Statuses"));
            // Taken before the file is read, so it is never later than what the file says.
            let written = std::fs::metadata(&path).and_then(|m| m.modified()).ok();
            let Some(file) = parse_json(&path) else { continue };
            // A change seen now was written after the last look began, and not after now.
            let now = SystemTime::now();
            let at = written.unwrap_or(now).min(now);
            let at = self.looked.map_or(at, |looked| at.max(looked));
            let statuses = strings(&file);
            for i in self.indices(suite) {
                if self.tests[i].outcome != TestOutcome::NotRun {
                    continue;
                }
                match statuses.get(&self.tests[i].name.to_lowercase()).map(String::as_str) {
                    Some("started") if self.began[i].is_none() => {
                        self.began[i] = Some(at);
                        self.current = Some(i);
                        changed = true;
                    }
                    // The next test may already be `current`: the NPCs run before the places, and the first
                    // place's start is read before the last NPC's end.
                    Some("ok") => {
                        self.tests[i].outcome = TestOutcome::Passed;
                        self.tests[i].secs = secs_between(self.began[i], at);
                        self.ended[i] = Some(at);
                        if self.current == Some(i) {
                            self.current = None;
                        }
                        changed = true;
                    }
                    _ => {}
                }
            }
        }
        self.looked = Some(look);
        changed
    }

    /// After a crash or a freeze, with the game gone: the tests AutoTest marked `started` broke. They get
    /// `outcome`, and a status AutoTest skips. Returns true when there was one.
    fn mark_broken(&mut self, outcome: TestOutcome) -> Result<bool> {
        let status = if outcome == TestOutcome::Crashed { "failed_ctd" } else { "failed_frozen" };
        let mut found = false;
        for suite in Suite::ALL {
            let file = suite.file("Statuses");
            let statuses = read_json(self.layout, &file).map(|v| strings(&v)).unwrap_or_default();
            for i in self.indices(suite) {
                if statuses.get(&self.tests[i].name.to_lowercase()).map(String::as_str) != Some("started") {
                    continue;
                }
                set_string(self.layout, &file, &self.tests[i].name, status)?;
                self.tests[i].outcome = outcome;
                self.tests[i].secs = secs_between(self.began[i], SystemTime::now());
                self.ended[i] = Some(SystemTime::now());
                found = true;
                // The next start puts the player elsewhere: the place's other views would show that.
                for k in self.indices(suite) {
                    let place = |i: usize| self.tests[i].still.as_ref().map(|s| s.place);
                    let same = place(i).is_some() && place(k) == place(i);
                    if same && self.tests[k].outcome == TestOutcome::NotRun {
                        set_string(self.layout, &file, &self.tests[k].name, status)?;
                        self.tests[k].outcome = outcome;
                    }
                }
            }
        }
        self.current = None;
        Ok(found)
    }

    /// The tests of `suite`, by index.
    fn indices(&self, suite: Suite) -> Vec<usize> {
        (0..self.tests.len()).filter(|&i| self.tests[i].suite == suite).collect()
    }

    fn all_done(&self) -> bool {
        self.tests.iter().all(|t| t.outcome != TestOutcome::NotRun)
    }

    /// Before the tour, when Community Shaders' cache is out of date ([`shaders_outdated`]): a start with COC On
    /// Load off, so the game stays at the main menu. It waits there the way the startup test does (the shaders
    /// compiled, then the logs quiet) and closes the game, so the tour starts on a current cache. Without it the
    /// stops ran while Community Shaders compiled. Returns how the start ended.
    fn warm_up(&mut self, watch: &mut Watch) -> Result<GameEnd> {
        set_new_game(self.layout, false)?;
        self.show(WorldPhase::Shaders);
        let (since, clock) = (SystemTime::now() - Duration::from_secs(2), Instant::now());
        launch::play_profile(self.layout, TEST_PROFILE)?;
        let run = match drive(watch, &self.logs, since, clock, &|_| {}) {
            Ok(run) => run,
            Err(e) => {
                launch::close_game(self.layout, CLOSE_TIMEOUT);
                return Err(e);
            }
        };
        let compiling = || fresh_text(&self.logs.join(SHADERS_LOG), since).is_some_and(|log| shaders_compiling(&log));
        let end = match run.outcome {
            Outcome::NotStarted => GameEnd::NotStarted,
            Outcome::QuitBeforeMenu | Outcome::QuitAtMenu => GameEnd::Crashed,
            Outcome::NoMenu => GameEnd::Frozen,
            // Still compiling at the limit. Logs that stay busy after the compile don't matter here.
            Outcome::MainMenu if !run.settled && compiling() => GameEnd::Frozen,
            Outcome::MainMenu => GameEnd::Finished,
        };
        self.warm_up = Some(self.end_start(since, clock, end, false)?);
        Ok(end)
    }

    /// Start the game until AutoTest has run every test, restarting it after a crash or a freeze. Each start is
    /// a new game, and AutoTest goes on with the tests that have no status yet.
    fn tour(&mut self, watch: &mut Watch) -> Result<Option<Halt>> {
        let mut crashes = 0;
        loop {
            if self.launches.len() >= MAX_LAUNCHES {
                return Ok(Some(Halt::TooManyLaunches));
            }
            set_new_game(self.layout, true)?;
            self.show(WorldPhase::Launching);
            let (since, clock) = (SystemTime::now() - Duration::from_secs(2), Instant::now());
            launch::play_profile(self.layout, TEST_PROFILE)?;
            let watched = self.watch_tour(watch, clock);
            let (end, progressed) = match watched {
                Ok(got) => got,
                Err(e) => {
                    launch::close_game(self.layout, CLOSE_TIMEOUT);
                    return Err(e);
                }
            };
            self.after_launch(since, clock, end, progressed || end == GameEnd::Finished)?;
            match end {
                GameEnd::Finished => return Ok(None),
                GameEnd::NotStarted => return Ok(Some(Halt::NotStarted)),
                GameEnd::Crashed => {
                    let broke = self.mark_broken(TestOutcome::Crashed)?;
                    crashes = if broke || progressed { 0 } else { crashes + 1 };
                    if crashes >= 2 {
                        return Ok(Some(Halt::Crashing));
                    }
                }
                GameEnd::Frozen => {
                    let broke = self.mark_broken(TestOutcome::Frozen)?;
                    if !broke && !progressed {
                        return Ok(Some(Halt::NoTests));
                    }
                }
            }
            // AutoTest ends its session on the next start, but nothing is left to see.
            if self.all_done() {
                return Ok(None);
            }
        }
    }

    /// Watch one start of the game, from Play to its end. Returns how it ended, and whether a test started
    /// or passed in it.
    fn watch_tour(&mut self, watch: &mut Watch, clock: Instant) -> Result<(GameEnd, bool)> {
        if !wait_for_start(watch, clock)? {
            return Ok((GameEnd::NotStarted, false));
        }
        let mut camera = None;
        let got = self.watch_stops(watch, &mut camera);
        self.frames.extend(camera.map(Camera::stop).unwrap_or_default());
        got
    }

    /// [`Ctx::watch_tour`] once the game runs. `camera` starts with the first test.
    fn watch_stops(&mut self, watch: &mut Watch, camera: &mut Option<Camera>) -> Result<(GameEnd, bool)> {
        self.show(WorldPhase::Loading);
        let mut progressed = false;
        let mut last = Instant::now();
        loop {
            watch.tick()?;
            if self.update() {
                progressed = true;
                last = Instant::now();
            }
            if progressed && camera.is_none() && self.screen {
                *camera = self.shots.as_ref().map(|dir| Camera::start(self.layout, dir, self.clock));
            }
            self.show(if progressed { WorldPhase::Testing } else { WorldPhase::Loading });
            if config_value(self.layout, "tests_execution").as_deref() == Some("end") {
                self.show(WorldPhase::Closing);
                quit(self.layout, watch)?;
                return Ok((GameEnd::Finished, progressed));
            }
            if watch.gone() {
                return Ok((GameEnd::Crashed, progressed));
            }
            let limit = if progressed { FROZEN_AFTER } else { FIRST_TEST_TIMEOUT };
            if last.elapsed() > limit {
                launch::close_game(self.layout, CLOSE_TIMEOUT);
                return Ok((GameEnd::Frozen, progressed));
            }
        }
    }

    /// One more start, for a save: a new game where AutoTest starts a fresh session, which saves first. With no
    /// test left, it ends the session and quits. True when the save is there.
    ///
    /// The tour's sessions never save (see [`write_run_mod`]): a save at the first moment of a new game hung
    /// the game on 2026-12-03, so it has its own start here, after the tour.
    fn make_save(&mut self, watch: &mut Watch) -> Result<bool> {
        set_string(self.layout, CONFIG_FILE, "tests_execution", "")?;
        set_string(self.layout, CONFIG_FILE, "on_start", "run")?;
        set_new_game(self.layout, true)?;
        self.show(WorldPhase::SaveLoad);
        let (since, clock) = (SystemTime::now() - Duration::from_secs(2), Instant::now());
        launch::play_profile(self.layout, TEST_PROFILE)?;
        let watched = self.watch_save(watch, clock);
        let end = match watched {
            Ok(end) => end,
            Err(e) => {
                launch::close_game(self.layout, CLOSE_TIMEOUT);
                return Err(e);
            }
        };
        let saved = has_save(self.layout, since);
        self.after_launch(since, clock, end, saved || end == GameEnd::Finished)?;
        Ok(saved)
    }

    fn watch_save(&mut self, watch: &mut Watch, clock: Instant) -> Result<GameEnd> {
        if !wait_for_start(watch, clock)? {
            return Ok(GameEnd::NotStarted);
        }
        let started = Instant::now();
        loop {
            watch.tick()?;
            if config_value(self.layout, "tests_execution").as_deref() == Some("end") {
                quit(self.layout, watch)?;
                return Ok(GameEnd::Finished);
            }
            if watch.gone() {
                return Ok(GameEnd::Crashed);
            }
            if started.elapsed() > SAVE_TIMEOUT {
                launch::close_game(self.layout, CLOSE_TIMEOUT);
                return Ok(GameEnd::Frozen);
            }
        }
    }

    /// One more start, to load the save: Start On Save loads the newest. AutoTest's session in it resumes and
    /// ends at once, with no quit and no new save. The save loaded when SKSE says so and the game keeps running.
    fn save_load(&mut self, watch: &mut Watch) -> Result<SaveLoad> {
        set_string(self.layout, CONFIG_FILE, "on_start", "nothing")?;
        // The save holds AutoTest's session, which resumes on load, ends at once and would quit the game.
        set_string(self.layout, CONFIG_FILE, "on_stop", "nothing")?;
        set_new_game(self.layout, false)?;
        self.show(WorldPhase::SaveLoad);
        let (since, clock) = (SystemTime::now() - Duration::from_secs(2), Instant::now());
        launch::play_profile(self.layout, TEST_PROFILE)?;
        let mut camera = None;
        let watched = self.watch_load(watch, since, clock, &mut camera);
        if let (Some(camera), Some(dir)) = (camera, &self.shots) {
            let frames = camera.stop();
            let (from, to) = (frames.first().map_or(since, |f| f.at) + FADE, SystemTime::now());
            let kept: Vec<String> = camera::pick(&frames, from, to, PICTURES).into_iter().map(|f| f.file).collect();
            camera::discard(dir, &frames, &kept);
        }
        let (end, result) = match watched {
            Ok(got) => got,
            Err(e) => {
                launch::close_game(self.layout, CLOSE_TIMEOUT);
                return Err(e);
            }
        };
        self.after_launch(since, clock, end, false)?;
        Ok(result)
    }

    /// `camera` starts once the save loaded, when there's no tour: its own pictures are enough otherwise.
    fn watch_load(
        &mut self,
        watch: &mut Watch,
        since: SystemTime,
        clock: Instant,
        camera: &mut Option<Camera>,
    ) -> Result<(GameEnd, SaveLoad)> {
        if !wait_for_start(watch, clock)? {
            return Ok((GameEnd::NotStarted, SaveLoad::NotLoaded));
        }
        let started = Instant::now();
        let mut loaded_at: Option<Instant> = None;
        loop {
            watch.tick()?;
            if loaded_at.is_none()
                && fresh_text(&self.logs.join(SKSE_LOG), since).is_some_and(|log| log.contains(LOADED_SAVE_MARK))
            {
                loaded_at = Some(Instant::now());
                if self.tests.is_empty() && self.screen {
                    *camera = self.shots.as_ref().map(|dir| Camera::start(self.layout, dir, self.clock));
                }
            }
            if watch.gone() {
                return Ok((
                    GameEnd::Crashed,
                    if loaded_at.is_some() { SaveLoad::Crashed } else { SaveLoad::NotLoaded },
                ));
            }
            if loaded_at.is_some_and(|at| at.elapsed() > LOADED_FOR) {
                launch::close_game(self.layout, CLOSE_TIMEOUT);
                return Ok((GameEnd::Finished, SaveLoad::Loaded));
            }
            if loaded_at.is_none() && started.elapsed() > LOAD_TIMEOUT {
                launch::close_game(self.layout, CLOSE_TIMEOUT);
                return Ok((GameEnd::Frozen, SaveLoad::NotLoaded));
            }
        }
    }

    /// After a start of the game: let it and MO2 quit, note how it went, and take AutoTest's files back.
    /// `in_world`: AutoTest's scripts ran, so a game started even when SKSE logged no new game (`coc` from the
    /// main menu doesn't send that message).
    fn after_launch(&mut self, since: SystemTime, clock: Instant, end: GameEnd, in_world: bool) -> Result<()> {
        let launch = self.end_start(since, clock, end, in_world)?;
        self.launches.push(launch);
        Ok(())
    }

    /// [`Ctx::after_launch`] without counting the start among the tour's: the plugins that didn't load, how long
    /// Community Shaders compiled, and how the start went.
    fn end_start(&mut self, since: SystemTime, clock: Instant, end: GameEnd, in_world: bool) -> Result<Launch> {
        settle(self.layout);
        let log = fresh_text(&self.logs.join(SKSE_LOG), since).unwrap_or_default();
        for failed in plugin_loads(&log).into_iter().filter(|p| !p.loaded) {
            if !self.failed_plugins.iter().any(|p| p.file.eq_ignore_ascii_case(&failed.file)) {
                self.failed_plugins.push(failed);
            }
        }
        if let Some(secs) = fresh_text(&self.logs.join(SHADERS_LOG), since).and_then(|log| shader_seconds(&log)) {
            *self.shaders_secs.get_or_insert(0) += secs;
        }
        let start = match game_start(&log) {
            GameStart::Neither if in_world => GameStart::NewGame,
            start => start,
        };
        take_back(self.layout)?;
        Ok(Launch { start, end, secs: clock.elapsed().as_secs() })
    }
}

/// Wait for the game to show up after Play. False when it didn't in time.
fn wait_for_start(watch: &mut Watch, clock: Instant) -> Result<bool> {
    loop {
        watch.tick()?;
        if watch.running() {
            return Ok(true);
        }
        if clock.elapsed() > START_TIMEOUT {
            return Ok(false);
        }
    }
}

/// AutoTest quits the game after its session. Close it if it doesn't.
fn quit(layout: &Layout, watch: &mut Watch) -> Result<()> {
    let waiting = Instant::now();
    while !watch.gone() {
        if waiting.elapsed() > QUIT_TIMEOUT {
            launch::close_game(layout, CLOSE_TIMEOUT);
            break;
        }
        watch.tick()?;
    }
    Ok(())
}

/// Let the game quit, then MO2: it tidies up after the game (Root Builder clears the game folder).
fn settle(layout: &Layout) {
    if launch::session(layout).game_running {
        launch::close_game(layout, CLOSE_TIMEOUT);
    }
    launch::wait_for_game_exit(layout, POLL, &AtomicBool::new(false));
    let waiting = Instant::now();
    while launch::mo2_running(layout) && waiting.elapsed() < CLOSE_TIMEOUT {
        std::thread::sleep(POLL);
    }
}

/// After the run, whatever happened: the game and MO2 closed, Overwrite clean, MO2 back on the profile it had,
/// and no test profile left.
fn wrap_up(layout: &Layout, selected: Option<&str>, build: Build) {
    settle(layout);
    if launch::mo2_running(layout) {
        launch::close_mo2(layout, CLOSE_TIMEOUT);
    }
    let _ = take_back(layout);
    let back = selected.filter(|p| !p.eq_ignore_ascii_case(TEST_PROFILE)).unwrap_or(build.profile());
    if mo2::select_profile(layout, back).is_err() {
        let _ = mo2::select_profile(layout, build.profile());
    }
    if !launch::mo2_running(layout) {
        let _ = std::fs::remove_dir_all(test_profile(layout));
    }
}

fn game_start(skse_log: &str) -> GameStart {
    if skse_log.contains(LOADED_SAVE_MARK) {
        GameStart::LoadedSave
    } else if skse_log.contains(NEW_GAME_MARK) {
        GameStart::NewGame
    } else {
        GameStart::Neither
    }
}

/// A save the run made, in the test profile's local saves.
fn has_save(layout: &Layout, since: SystemTime) -> bool {
    let Ok(entries) = std::fs::read_dir(test_profile(layout).join("saves")) else { return false };
    entries.flatten().any(|entry| {
        let path = entry.path();
        path.extension().is_some_and(|e| e.eq_ignore_ascii_case("ess"))
            && entry.metadata().and_then(|m| m.modified()).is_ok_and(|t| t >= since)
    })
}

fn verdict(report: &WorldReport) -> Verdict {
    let broken = report.tests.iter().any(|t| t.outcome != TestOutcome::Passed);
    let load_failed = matches!(report.save_load, SaveLoad::NotLoaded | SaveLoad::Crashed | SaveLoad::Frozen);
    let warm_up = report.warm_up.map(|start| start.end);
    if report.halt.is_some()
        || broken
        || load_failed
        || warm_up == Some(GameEnd::Crashed)
        || !report.crash_logs.is_empty()
        || !report.failed_plugins.is_empty()
    {
        Verdict::Failed
    } else if (report.save_load != SaveLoad::Loaded && !report.visit)
        || !report.odd_pictures.is_empty()
        || warm_up == Some(GameEnd::Frozen)
        || report.no_screen
        || report.overwrite.iter().any(|g| g.new > 0 && !g.cache)
        || report.issues.iter().any(|i| i.level == Level::Error)
    {
        Verdict::Warnings
    } else {
        Verdict::Passed
    }
}

// --- The test profile ----------------------------------------------------------------------

fn test_profile(layout: &Layout) -> PathBuf {
    layout.mo2().join("profiles").join(TEST_PROFILE)
}

/// INI settings of the test profile only.
const TEST_INI: &[(&str, &str, &str)] = &[
    // Keep running when another window has the focus.
    ("General", "bAlwaysActive", "1"),
    // AutoTest's own log needs Papyrus logging.
    ("Papyrus", "bEnableLogging", "1"),
    ("Papyrus", "bEnableTrace", "1"),
    ("Papyrus", "bLoadDebugInformation", "1"),
    // AutoTest photographs NPCs with Print Screen.
    ("Display", "bAllowScreenShot", "1"),
];

/// For still views: the mouse doesn't turn the player. The game in front reads it, and a bump tilted a picture
/// (2026-12-22).
const STILL_INI: &[(&str, &str, &str)] =
    &[("Controls", "fMouseHeadingXScale", "0"), ("Controls", "fMouseHeadingYScale", "0")];

#[derive(Debug, Default, PartialEq)]
struct Disabled {
    mods: Vec<String>,
    plugins: Vec<String>,
}

/// Make the test profile from `build`'s profile: the same mods and plugins without new-game starts, the
/// tools and the run mod at the lowest priority, AutoTest's plugin last, local saves, and the test's INI
/// settings. Screenshots go to `shots`.
fn prepare_profile(layout: &Layout, build: Build, shots: &Path, options: &Options) -> Result<Disabled> {
    let source = layout.mo2().join("profiles").join(build.profile());
    if !source.join("modlist.txt").is_file() {
        return Err(Error::Precondition(format!("MO2 has no {} profile to test.", build.profile())));
    }
    let dir = test_profile(layout);
    if dir.exists() {
        std::fs::remove_dir_all(&dir).at(&dir)?;
    }
    let saves = dir.join("saves");
    std::fs::create_dir_all(&saves).at(&saves)?;
    for entry in std::fs::read_dir(&source).at(&source)?.flatten() {
        let from = entry.path();
        if from.is_file() {
            let to = dir.join(entry.file_name());
            std::fs::copy(&from, &to).at(&to)?;
        }
    }
    let settings_path = dir.join("settings.ini");
    let mut settings = IniDocument::load(&settings_path)?;
    settings.set("General", "LocalSaves", "true");
    settings.set("General", "LocalSettings", "true");
    settings.save(&settings_path)?;

    // A save needs every plugin it was made with.
    let disabled = if options.load.is_some() { Disabled::default() } else { turn_off_new_game_starts(layout, &dir)? };
    mo2::ensure_enabled_at_bottom(&dir, TOOLS_MOD)?;
    // Highest priority: its INIs and the Engine Fixes copy win over every mod's own.
    mo2::enable_at_top(&dir, RUN_MOD)?;
    let off = |name: &str| name.eq_ignore_ascii_case(AUTOTEST_ESP) || has(&disabled.plugins, name);
    edit_lines(&dir.join("plugins.txt"), |line| !off(line.trim_start_matches('*')), Some(&format!("*{AUTOTEST_ESP}")))?;
    edit_lines(&dir.join("loadorder.txt"), |line| !off(line), Some(AUTOTEST_ESP))?;
    edit_lines(&dir.join("lockedorder.txt"), |line| !off(line.split('|').next().unwrap_or(line).trim()), None)?;

    // Skyrim.ini: the game didn't apply these from SkyrimCustom.ini under MO2.
    let path = dir.join("Skyrim.ini");
    let mut ini = IniDocument::load(&path)?;
    for (section, key, value) in TEST_INI {
        ini.set(section, key, value);
    }
    if options.still {
        for (section, key, value) in STILL_INI {
            ini.set(section, key, value);
        }
    }
    ini.set("Display", "SScreenShotBaseName", &format!("{}\\Shot", shots.display()));
    ini.save(&path)?;
    Ok(disabled)
}

/// Copy a save and its SKSE file to `saves`. The original isn't touched.
fn copy_save(save: &Path, saves: &Path) -> Result<()> {
    for from in [save.to_path_buf(), save.with_extension("skse")] {
        if let (true, Some(name)) = (from.is_file(), from.file_name()) {
            let to = saves.join(name);
            std::fs::copy(&from, &to).at(&to)?;
        }
    }
    Ok(())
}

/// Turn off the mods with a new-game start in the profile at `dir`, and list their plugins and the active
/// plugins that need them as masters.
fn turn_off_new_game_starts(layout: &Layout, dir: &Path) -> Result<Disabled> {
    let mods_dir = layout.mo2_mods();
    let enabled: Vec<String> = mo2::read_modlist_in(dir)
        .into_iter()
        .filter(|m| m.enabled && m.managed && !m.separator)
        .map(|m| m.name)
        .collect();
    let mods: Vec<String> = enabled
        .iter()
        .filter(|m| NEW_GAME_STARTS.iter().any(|p| mods_dir.join(m).join(p).is_file()))
        .cloned()
        .collect();
    if mods.is_empty() {
        return Ok(Disabled::default());
    }
    let mut gone: Vec<String> = mods.iter().flat_map(|m| plugins_in(&mods_dir.join(m))).collect();
    let active: Vec<String> = mo2::read_plugins_in(dir).into_iter().filter(|p| p.enabled).map(|p| p.name).collect();
    let others: Vec<PathBuf> = enabled.iter().filter(|m| !has(&mods, m)).map(|m| mods_dir.join(m)).collect();
    loop {
        let more: Vec<String> = active
            .iter()
            .filter(|p| !has(&gone, p))
            .filter(|p| {
                // The highest-priority mod that has the plugin provides it, as in MO2.
                let file = others.iter().map(|m| m.join(p.as_str())).find(|f| f.is_file());
                let masters = file.and_then(|f| plugin::read_header(&f).ok()).map(|h| h.masters).unwrap_or_default();
                masters.iter().any(|m| has(&gone, m))
            })
            .cloned()
            .collect();
        if more.is_empty() {
            break;
        }
        gone.extend(more);
    }

    let path = dir.join("modlist.txt");
    let text = std::fs::read_to_string(&path).at(&path)?;
    let lines: Vec<String> = text
        .lines()
        .map(|line| match line.trim().strip_prefix('+') {
            Some(name) if has(&mods, name) => format!("-{name}"),
            _ => line.to_owned(),
        })
        .collect();
    std::fs::write(&path, lines.join("\r\n") + "\r\n").at(&path)?;
    let plugins = gone.into_iter().filter(|p| has(&active, p)).collect();
    Ok(Disabled { mods, plugins })
}

fn plugins_in(dir: &Path) -> Vec<String> {
    let Ok(entries) = std::fs::read_dir(dir) else { return Vec::new() };
    entries
        .flatten()
        .filter(|e| e.path().is_file() && plugin::is_plugin(&e.path()))
        .filter_map(|e| e.file_name().into_string().ok())
        .collect()
}

fn has(names: &[String], name: &str) -> bool {
    names.iter().any(|n| n.eq_ignore_ascii_case(name))
}

/// Keep the lines of a profile list for which `keep` is true (comments always stay), then add `add`.
fn edit_lines(path: &Path, keep: impl Fn(&str) -> bool, add: Option<&str>) -> Result<()> {
    let text = match std::fs::read_to_string(path) {
        Ok(text) => text,
        Err(_) if add.is_none() => return Ok(()),
        Err(_) => String::new(),
    };
    let mut lines: Vec<&str> = text
        .lines()
        .filter(|l| !l.trim().is_empty())
        .filter(|l| l.trim_start().starts_with('#') || keep(l.trim()))
        .collect();
    if let Some(add) = add {
        lines.push(add);
    }
    std::fs::write(path, lines.join("\r\n") + "\r\n").at(path)
}

// --- AutoTest's files ----------------------------------------------------------------------

fn run_storage(layout: &Layout) -> PathBuf {
    layout.mo2_mods().join(RUN_MOD).join(STORAGE)
}

fn overwrite_storage(layout: &Layout) -> PathBuf {
    layout.mo2().join("overwrite").join(STORAGE)
}

/// Make the run mod: the tools' INIs and AutoTest's files, every one up front, so the game rewrites them
/// here and not in Overwrite, and the test's plugin ([`write_run_plugin`]).
///
/// Without a screen, a screenshot waits minutes for a frame and saves no picture, so the NPC stops are left out.
/// Engine Fixes' save screenshot fix waits for a frame too, and froze the game's save; it is turned off.
fn write_run_mod(layout: &Layout, screen: bool, tests: &[WorldTest], options: &Options) -> Result<()> {
    let dir = layout.mo2_mods().join(RUN_MOD);
    if dir.exists() {
        std::fs::remove_dir_all(&dir).at(&dir)?;
    }
    let storage = run_storage(layout);
    std::fs::create_dir_all(&storage).at(&storage)?;
    let meta = dir.join("meta.ini");
    std::fs::write(&meta, meta_ini("Sovngarde test run: the in-world test's files")).at(&meta)?;
    write_start_on_save(layout)?;
    set_new_game(layout, false)?;
    write_shaders_settings(layout)?;
    write_run_plugin(layout, options)?;
    if options.still {
        write_still_script(layout)?;
    }
    if !screen {
        turn_off_save_screenshots(layout)?;
    }
    // A session that is already running: AutoTest goes on with the tests at once and doesn't save first. Its
    // save at the first moment of a new game hung the game; [`Ctx::make_save`] saves after the tour instead.
    write_json(
        &storage.join(CONFIG_FILE),
        &json!({ "string": { "on_start": "run", "on_stop": "exit", "tests_execution": "run" } }),
    )?;
    for suite in Suite::ALL {
        let names: Vec<&str> = tests.iter().filter(|t| t.suite == suite).map(|t| t.name.as_str()).collect();
        write_json(&storage.join(suite.file("Run")), &json!({ "stringList": { "tests_to_run": names } }))?;
        write_json(&storage.join(suite.file("Statuses")), &json!({ "string": {} }))?;
        write_json(&storage.join(suite.file("Config")), &json!({ "string": suite.config(options.turn_secs()) }))?;
    }
    Ok(())
}

/// The run mod's copy of AutoTest's places script for still views ([`still::patch`]).
fn write_still_script(layout: &Layout) -> Result<()> {
    let from = layout.mo2_mods().join(TOOLS_MOD).join(still::SCRIPT);
    let script = still::patch(&std::fs::read(&from).at(&from)?)?;
    let to = layout.mo2_mods().join(RUN_MOD).join(still::SCRIPT);
    let dir = to.parent().unwrap_or(&to);
    std::fs::create_dir_all(dir).at(dir)?;
    std::fs::write(&to, script).at(&to)
}

/// The file `rel` from the highest-priority mod of the test profile that has it (the test mods aside).
fn winning_file(layout: &Layout, rel: &str) -> Option<PathBuf> {
    let mods = layout.mo2_mods();
    mo2::read_modlist_in(&test_profile(layout))
        .into_iter()
        .filter(|m| m.enabled && m.managed && !is_test_mod(&m.name))
        .map(|m| mods.join(&m.name).join(rel))
        .find(|p| p.is_file())
}

/// Whether Community Shaders will compile its shaders at the main menu of the test profile's next start: it is
/// in the profile, and its cache info doesn't match what is installed ([`shader_cache_current`]). Overwrite holds
/// the cache for every profile, so the startup test or an earlier run may have built it already. When the plugin's
/// version can't be read, the cache counts as out of date: a needless warm-up costs one start, a missed one a tour
/// during the compile.
fn shaders_outdated(layout: &Layout) -> bool {
    let Some(dll) = winning_file(layout, SHADERS_DLL) else { return false };
    let Ok(version) = game::read_exe_version(&dll) else { return true };
    let plugin = format!("{}-{}-{}-{}", version.major, version.minor, version.patch, version.build);
    // The game sees Overwrite's copy first.
    let over = layout.mo2().join("overwrite").join(SHADERS_CACHE_INFO);
    let info = if over.is_file() { Some(over) } else { winning_file(layout, SHADERS_CACHE_INFO) };
    let Some(info) = info.and_then(|path| IniDocument::load(&path).ok()) else { return true };
    let feature = |name: &str| {
        let path = winning_file(layout, &format!("{SHADERS_FEATURES}/{name}.ini"))?;
        let version = IniDocument::load(&path).ok()?.get("Info", "Version")?.to_owned();
        (!version.is_empty()).then_some(version)
    };
    !shader_cache_current(&info, &plugin, &feature)
}

/// [`RUN_PLUGIN`]: the globals of [`PROMPT_GLOBALS`] whose plugin is in the test profile, set to 1, the hour when
/// one is asked for, and a slow clock for still views. It loads last. Nothing is written when there is nothing to set.
fn write_run_plugin(layout: &Layout, options: &Options) -> Result<()> {
    let profile = test_profile(layout);
    let off: Vec<String> = mo2::read_plugins_in(&profile).into_iter().filter(|p| !p.enabled).map(|p| p.name).collect();
    let data = layout.stock_game().join("Data");
    let mut globals = Vec::new();
    let prompts = PROMPT_GLOBALS.iter().map(|(name, global)| (*name, *global, 1.0));
    let clock =
        options.hour().map(|hour| (HOUR_GLOBAL, hour)).into_iter().chain(options.still.then_some(still::TIME_SCALE));
    let clock = clock.map(|(global, value)| ("Skyrim.esm", global, value));
    for (name, global, value) in prompts.chain(clock) {
        let file = winning_file(layout, name).or_else(|| Some(data.join(name)).filter(|p| p.is_file()));
        let Some(file) = file.filter(|_| !has(&off, name)) else { continue };
        // A plugin we can't read has bigger problems than a prompt; the test reports those.
        let (Ok(Some(found)), Ok(header)) = (plugin::find_global(&file, global), plugin::read_header(&file)) else {
            continue;
        };
        // The FormID's top byte points at the master that defines the global, or past them at this plugin.
        let master = header.masters.get((found.form_id >> 24) as usize).cloned().unwrap_or_else(|| name.to_owned());
        globals.push(plugin::GlobalValue {
            master,
            form_id: found.form_id,
            kind: found.kind,
            editor_id: global.to_owned(),
            value,
        });
    }
    if globals.is_empty() {
        return Ok(());
    }
    plugin::write_globals(&layout.mo2_mods().join(RUN_MOD).join(RUN_PLUGIN), &globals)?;
    let other = |line: &str| !line.trim_start_matches('*').eq_ignore_ascii_case(RUN_PLUGIN);
    edit_lines(&profile.join("plugins.txt"), other, Some(&format!("*{RUN_PLUGIN}")))?;
    edit_lines(&profile.join("loadorder.txt"), other, Some(RUN_PLUGIN))
}

/// Engine Fixes' save screenshot fix waits for a rendered frame. With no screen on it never comes, and the
/// save froze the game (run 4); with the fix off, the same save took a second (run 5). A copy of the build's
/// `EngineFixes.toml` in the run mod, with only that line changed. Nothing to do without Engine Fixes.
fn turn_off_save_screenshots(layout: &Layout) -> Result<()> {
    let Some(source) = winning_file(layout, ENGINE_FIXES_TOML) else { return Ok(()) };
    let text = std::fs::read_to_string(&source).at(&source)?;
    let changed: Vec<String> = text
        .lines()
        .map(|line| {
            if line.trim_start().starts_with("bSaveScreenshots") {
                let comment = line.find('#').map(|i| format!(" {}", &line[i..])).unwrap_or_default();
                format!("bSaveScreenshots = false{comment}")
            } else {
                line.to_owned()
            }
        })
        .collect();
    let path = layout.mo2_mods().join(RUN_MOD).join(ENGINE_FIXES_TOML);
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).at(parent)?;
    }
    std::fs::write(&path, changed.join("\n") + "\n").at(&path)
}

/// Community Shaders' first-start window covers the screen and takes the keys, Print Screen included. The run
/// mod wins over every mod, so it holds a copy of the build's settings (the player's upscaler among them) with
/// only that window marked as done and its own screenshot key moved (see [`SHADERS_SCREENSHOT_KEY`]).
fn write_shaders_settings(layout: &Layout) -> Result<()> {
    let mut settings = winning_file(layout, SHADERS_SETTINGS)
        .and_then(|p| std::fs::read_to_string(p).ok())
        .and_then(|text| serde_json::from_str::<Value>(&text).ok())
        .filter(Value::is_object)
        .unwrap_or_else(|| json!({}));
    let menu = settings.as_object_mut().map(|o| o.entry("Menu").or_insert_with(|| json!({})));
    match menu {
        Some(Value::Object(menu)) => {
            menu.insert("FirstTimeSetupCompleted".into(), Value::Bool(true));
            menu.insert("ScreenshotKey".into(), json!(SHADERS_SCREENSHOT_KEY));
        }
        Some(other) => {
            *other = json!({ "FirstTimeSetupCompleted": true, "ScreenshotKey": SHADERS_SCREENSHOT_KEY });
        }
        None => {}
    }
    let path = layout.mo2_mods().join(RUN_MOD).join(SHADERS_SETTINGS);
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).at(parent)?;
    }
    write_json(&path, &settings)
}

/// Start On Save loads the newest save at the main menu. It never starts a new game: that would be the
/// vanilla intro, which holds the player in a cart and blocks saving. [`set_new_game`] starts one instead.
fn write_start_on_save(layout: &Layout) -> Result<()> {
    let path = layout.mo2_mods().join(RUN_MOD).join(START_ON_SAVE_INI);
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).at(parent)?;
    }
    let text = "[Settings]\r\nsSaveFile = \r\nsCharacterName = \r\niSaveType = 0\r\niSkipAutoLoadHotkey = 16\r\n\
                bStartNewGame = false\r\nbDisableMissingContentWarning = true\r\n";
    std::fs::write(&path, text).at(&path)
}

/// With `on`, COC On Load runs `coc` at the main menu: a new game in [`START_CELL`], with no intro. Off
/// when there's a save for Start On Save to load, so only one of them starts the game. An empty cell turns
/// COC On Load off.
///
/// The game's own INI settings don't do this: `sStartingConsoleCommand` did nothing at the main menu, and
/// `sStartingCell` crashed the game at start.
fn set_new_game(layout: &Layout, on: bool) -> Result<()> {
    let path = layout.mo2_mods().join(RUN_MOD).join(COC_ON_LOAD_INI);
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).at(parent)?;
    }
    let cell = if on { START_CELL } else { "" };
    let text = format!(
        "[Main]\r\nsCocLocation={cell}\r\nbAutoExecute=1\r\nbAutoSetCocLocation=0\r\n\
         sSetCocLocationConsoleCommand=SetCocOnLoadLocation to\r\n\r\n[LOG]\r\niMinLevel=2\r\n"
    );
    std::fs::write(&path, text).at(&path)
}

fn write_json(path: &Path, value: &Value) -> Result<()> {
    std::fs::write(path, serde_json::to_string_pretty(value)?).at(path)
}

/// The copy of one of AutoTest's files the game sees: the one in Overwrite wins over the run mod's.
fn storage_file(layout: &Layout, file: &str) -> PathBuf {
    let over = overwrite_storage(layout).join(file);
    if over.is_file() { over } else { run_storage(layout).join(file) }
}

/// One of AutoTest's files as the game sees it.
fn read_json(layout: &Layout, file: &str) -> Option<Value> {
    parse_json(&storage_file(layout, file))
}

/// The game may be writing it: a file that doesn't parse is read again on the next look.
fn parse_json(path: &Path) -> Option<Value> {
    serde_json::from_slice(&std::fs::read(path).ok()?).ok()
}

/// Whole seconds from `start` to `end`, when the start is known.
fn secs_between(start: Option<SystemTime>, end: SystemTime) -> Option<u64> {
    Some(end.duration_since(start?).unwrap_or_default().as_secs())
}

/// The `string` values of a PapyrusUtil file, keys and values in lower case. Papyrus strings ignore case,
/// and the game writes a string with the case it saw first: `"OK"`, `"Run"`.
fn strings(value: &Value) -> std::collections::BTreeMap<String, String> {
    value
        .get("string")
        .and_then(Value::as_object)
        .map(|map| map.iter().filter_map(|(k, v)| Some((k.to_lowercase(), v.as_str()?.to_lowercase()))).collect())
        .unwrap_or_default()
}

fn config_value(layout: &Layout, key: &str) -> Option<String> {
    strings(&read_json(layout, CONFIG_FILE)?).remove(key)
}

/// Set a `string` value in the run mod's copy of an AutoTest file. The game must be closed, and Overwrite's
/// copy taken back.
fn set_string(layout: &Layout, file: &str, key: &str, value: &str) -> Result<()> {
    let path = run_storage(layout).join(file);
    let mut doc: Value = std::fs::read(&path).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or(json!({}));
    if !doc.is_object() {
        doc = json!({});
    }
    if let Some(root) = doc.as_object_mut() {
        let strings = root.entry("string").or_insert(json!({}));
        if !strings.is_object() {
            *strings = json!({});
        }
        if let Some(map) = strings.as_object_mut() {
            let existing = map.keys().find(|k| k.eq_ignore_ascii_case(key)).cloned();
            map.insert(existing.unwrap_or_else(|| key.to_owned()), Value::String(value.to_owned()));
        }
    }
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).at(parent)?;
    }
    write_json(&path, &doc)
}

/// Move AutoTest's files the game wrote to Overwrite back into the run mod, so the next start and the report
/// read one copy, and Overwrite stays clean. Only AutoTest's own files move.
fn take_back(layout: &Layout) -> Result<()> {
    let from = overwrite_storage(layout);
    let Ok(entries) = std::fs::read_dir(&from) else { return Ok(()) };
    let to = run_storage(layout);
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        let lower = name.to_ascii_lowercase();
        if !(lower.starts_with("autotest_") && lower.ends_with(".json")) {
            continue;
        }
        std::fs::create_dir_all(&to).at(&to)?;
        let target = to.join(&name);
        std::fs::copy(entry.path(), &target).at(&target)?;
        std::fs::remove_file(entry.path()).at(entry.path())?;
    }
    // Folders left empty go; anything else in them stays.
    let mut dir = Some(from.as_path());
    for _ in 0..3 {
        let Some(d) = dir else { break };
        if std::fs::remove_dir(d).is_err() {
            break;
        }
        dir = d.parent();
    }
    Ok(())
}

// --- Screenshots and reports ---------------------------------------------------------------

fn shots_root(layout: &Layout) -> PathBuf {
    reports_dir(layout).join("shots")
}

/// Give each stop its pictures of the window, and delete the others. A place's are from while AutoTest's camera
/// turned, after the [`FADE`]: before that the game loads. Returns the ones that look wrong.
fn give_pictures(
    tests: &mut [WorldTest],
    began: &[Option<SystemTime>],
    ended: &[Option<SystemTime>],
    frames: &[Frame],
    dir: &Path,
    options: &Options,
) -> Vec<OddPicture> {
    let count = if options.visit.is_empty() { PICTURES } else { VISIT_PICTURES };
    let mut kept = Vec::new();
    let mut odd = Vec::new();
    for (i, test) in tests.iter_mut().enumerate() {
        let (Some(from), Some(to)) = (began[i], ended[i]) else { continue };
        let mut got = match (test.outcome, test.suite) {
            // The last picture before the next step turns the player. None while the game goes to the place.
            (TestOutcome::Passed, _) if test.still.is_some() => {
                let shown = test.still.as_ref().is_some_and(|s| s.picture.is_some());
                camera::pick(frames, from, to - STILL_MARGIN, usize::from(shown))
            }
            (TestOutcome::Passed, Suite::Locations) => {
                let shown = Duration::from_secs(options.turn_secs()) - FADE;
                let turned = to.checked_sub(shown).map_or(from, |t| t.max(from));
                camera::pick(frames, turned, to, count)
            }
            (TestOutcome::Passed, Suite::Npcs) => camera::pick(frames, from, to, count),
            // What it showed when it broke.
            _ => {
                let mut all = camera::pick(frames, from, to, usize::MAX);
                all.split_off(all.len().saturating_sub(count))
            }
        };
        if let (Some(name), [frame]) = (test.still.as_ref().and_then(|s| s.picture.as_ref()), &mut got[..])
            && std::fs::rename(dir.join(&frame.file), dir.join(name)).is_ok()
        {
            frame.file.clone_from(name);
        }
        test.pictures = got.iter().map(|f| f.file.clone()).collect();
        test.screenshot = got.get(got.len() / 2).map(|f| f.file.clone());
        kept.extend(test.pictures.iter().cloned());
        odd.extend(
            got.into_iter()
                .filter_map(|f| Some(OddPicture { label: test.label.clone(), file: f.file, oddity: f.oddity? })),
        );
    }
    camera::discard(dir, frames, &kept);
    odd
}

/// Give each NPC test AutoTest's own screenshot taken while it ran: after its start and before the next one's. The starts
/// are when AutoTest wrote them (see [`Ctx::update`]). Returns every screenshot, oldest first.
fn match_shots(tests: &mut [WorldTest], began: &[Option<SystemTime>], dir: &Path) -> Vec<String> {
    let mut shots: Vec<(SystemTime, String)> = std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|entry| {
            let meta = entry.metadata().ok()?;
            meta.is_file().then_some(())?;
            // When the game began the file: writing a 4K picture takes over half a second, and the next stop
            // can start before it ends.
            let modified = meta.modified().ok()?;
            let time = meta.created().map_or(modified, |created| created.min(modified));
            Some((time, entry.file_name().into_string().ok()?))
        })
        .collect();
    shots.sort();
    let names = shots.iter().map(|(_, name)| name.clone()).collect();
    shots.retain(|(_, name)| !name.starts_with(camera::PREFIX));
    let mut npcs: Vec<(usize, SystemTime)> = (0..tests.len())
        .filter(|&i| tests[i].suite == Suite::Npcs)
        .filter_map(|i| Some((i, began.get(i).copied().flatten()?)))
        .collect();
    npcs.sort_by_key(|&(_, start)| start);
    for (k, &(i, start)) in npcs.iter().enumerate() {
        let to = npcs.get(k + 1).map(|&(_, next)| next).unwrap_or(start + Duration::from_secs(120));
        if let Some((_, name)) = shots.iter().find(|(time, _)| *time >= start && *time < to) {
            tests[i].screenshot = Some(name.clone());
        }
    }
    names
}

/// Keep the screenshots of the newest runs only.
fn prune_shots(layout: &Layout) {
    let root = shots_root(layout);
    let Ok(entries) = std::fs::read_dir(&root) else { return };
    let mut runs: Vec<String> =
        entries.flatten().filter(|e| e.path().is_dir()).filter_map(|e| e.file_name().into_string().ok()).collect();
    runs.sort();
    for old in &runs[..runs.len().saturating_sub(KEEP_SHOTS)] {
        let _ = std::fs::remove_dir_all(root.join(old));
    }
}

/// How a report's file name ends. Visits are kept apart: [`latest`] is the latest whole test.
fn suffix(profile: &str, visit: bool) -> String {
    format!("-{profile}.{}.json", if visit { "visit" } else { "world" })
}

/// Saved in-world reports for `profile`, oldest first.
fn saved(layout: &Layout, profile: &str, visit: bool) -> Vec<String> {
    let suffix = suffix(profile, visit);
    let Ok(entries) = std::fs::read_dir(reports_dir(layout)) else { return Vec::new() };
    let mut names: Vec<String> = entries
        .filter_map(|entry| entry.ok()?.file_name().into_string().ok())
        .filter(|name| name.ends_with(&suffix))
        .collect();
    names.sort();
    names
}

/// Keep the report, and the [`KEEP`] newest per profile.
fn save(layout: &Layout, report: &WorldReport) -> Result<()> {
    let dir = reports_dir(layout);
    std::fs::create_dir_all(&dir).at(&dir)?;
    let path = dir.join(format!("{}{}", report.shots, suffix(&report.profile, report.visit)));
    std::fs::write(&path, serde_json::to_string_pretty(report)?).at(&path)?;
    let names = saved(layout, &report.profile, report.visit);
    for old in &names[..names.len().saturating_sub(KEEP)] {
        let _ = std::fs::remove_file(dir.join(old));
    }
    Ok(())
}

#[cfg(test)]
mod tests;
