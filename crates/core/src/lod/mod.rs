//! The distant world and the grass cache, made on the player's PC with no clicks (modlist/decisions/0004). Four steps,
//! each a program run through MO2 for a profile, each into its own output mod:
//!
//! | Step | Program | Makes |
//! |---|---|---|
//! | [`Step::Grass`] | FasterNGIO | The grass cache No Grass In Objects reads. |
//! | [`Step::Ground`] | xLODGen | The ground seen from far away. |
//! | [`Step::Textures`] | TexGen | The pictures DynDOLOD needs: far buildings, trees and grass. |
//! | [`Step::Objects`] | DynDOLOD | Everything that stands on the far ground, and what hides behind it. |
//!
//! [`crate::pgpatcher`] runs between the ground and the textures.
//!
//! [`run`] does one step. The profile's files are kept aside while the program runs and put back after it, whatever
//! happened: MO2 rewrites them, and some steps need a mod on, or the old output off, only for themselves. The program
//! writes to a folder outside MO2. Only output that passed the step's check takes the old one's place.

mod boxes;
pub mod curate;
mod drive;
mod grass;
mod ground;
mod objects;
mod reads;
mod textures;
pub mod tools;
pub mod world;

pub use tools::Program;

use std::path::{Path, PathBuf};

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

use crate::constants::{LAB_PROFILE, MO2_PROFILE};
use crate::error::IoContext;
use crate::events::{ProgressPhase, StepContext};
use crate::settings::GraphicsPreset;
use crate::workspace::Layout;
use crate::{Error, Result, generated, launch, listoptions, mo2, pgpatcher};

/// Under the workspace's state folder: `lod\<profile>\`, with a record per step, `live.json` while one runs, and the
/// plugin list and settings the programs are given.
const STATE_DIR: &str = "lod";
/// Under `Tools`: where the programs write. Their author asks for a folder outside MO2 and the game.
const OUTPUT_DIR: &str = "Output";
/// The plugin that extends the ground past Skyrim's borders. Its mod is on only while the ground is made.
const EXTEND_PLUGIN: &str = "SSE-Terrain-Tamriel-Extend.esm";
/// The profile's files a run keeps aside.
const PROFILE_FILES: [&str; 3] = ["modlist.txt", "plugins.txt", "loadorder.txt"];

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Step {
    Grass,
    Ground,
    Textures,
    Objects,
}

impl Step {
    /// In the order they run.
    pub const ALL: [Step; 4] = [Step::Grass, Step::Ground, Step::Textures, Step::Objects];

    pub fn id(self) -> &'static str {
        match self {
            Step::Grass => "grass",
            Step::Ground => "ground",
            Step::Textures => "textures",
            Step::Objects => "objects",
        }
    }

    /// The program, as its author names it.
    pub fn program(self) -> &'static str {
        match self {
            Step::Grass => "FasterNGIO",
            Step::Ground => "xLODGen",
            Step::Textures => "TexGen",
            Step::Objects => "DynDOLOD",
        }
    }

    /// The download the step's program comes in: TexGen is part of DynDOLOD's.
    pub fn tool(self) -> Program {
        match self {
            Step::Grass => Program::FasterNgio,
            Step::Ground => Program::XlodGen,
            Step::Textures | Step::Objects => Program::DynDolod,
        }
    }

    /// The program's file, under `Tools`.
    pub fn exe(self, layout: &Layout) -> PathBuf {
        let file = match self {
            Step::Textures => "TexGenx64.exe",
            _ => self.tool().exe(),
        };
        self.tool().folder(layout).join(file)
    }

    /// The installed list's output mod, and the release candidate's.
    fn outputs(self) -> [&'static str; 2] {
        match self {
            Step::Grass => ["Sovngarde Grass Cache", "Sovngarde Grass Cache (RC)"],
            Step::Ground => ["Sovngarde Ground LOD", "Sovngarde Ground LOD (RC)"],
            Step::Textures => ["Sovngarde TexGen", "Sovngarde TexGen (RC)"],
            Step::Objects => ["Sovngarde DynDOLOD", "Sovngarde DynDOLOD (RC)"],
        }
    }

    /// The output mod of a profile: `Default` and `Curation` have one each.
    pub fn output_mod(self, profile: &str) -> Result<&'static str> {
        let [default, candidate] = self.outputs();
        if profile.eq_ignore_ascii_case(MO2_PROFILE) {
            Ok(default)
        } else if profile.eq_ignore_ascii_case(LAB_PROFILE) {
            Ok(candidate)
        } else {
            Err(Error::Precondition(format!(
                "The distant world is made for the {MO2_PROFILE} and {LAB_PROFILE} profiles, not '{profile}'."
            )))
        }
    }

    /// Room the output and its work files need, in bytes. Measured in the lab, with a margin.
    fn room(self) -> u64 {
        const GB: u64 = 1 << 30;
        match self {
            Step::Grass => GB,
            Step::Ground => 5 * GB,
            Step::Textures => 3 * GB,
            Step::Objects => 25 * GB,
        }
    }
}

/// How much detail the distant world gets, from the graphics preset. The names are DynDOLOD's own.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Quality {
    Low,
    Medium,
    High,
}

impl Quality {
    /// `preset` is the resolved one: Auto counts as High.
    pub fn for_preset(preset: GraphicsPreset) -> Quality {
        match preset {
            GraphicsPreset::Low => Quality::Low,
            GraphicsPreset::Medium => Quality::Medium,
            GraphicsPreset::Auto | GraphicsPreset::High | GraphicsPreset::Ultra => Quality::High,
        }
    }
}

/// True for a step's output mod, of either profile.
pub fn is_output_mod(name: &str) -> bool {
    Step::ALL.iter().flat_map(|s| s.outputs()).any(|o| o.eq_ignore_ascii_case(name))
}

/// True for a plugin DynDOLOD writes.
pub fn is_output_plugin(name: &str) -> bool {
    ["DynDOLOD.esm", "DynDOLOD.esp", "Occlusion.esp"].iter().any(|p| p.eq_ignore_ascii_case(name))
}

/// A step under way, or the last one that stopped (`failed` says why). Saved as `lod\<profile>\live.json`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Live {
    pub step: Step,
    pub started: DateTime<Utc>,
    /// The world it works on, by the game's own name.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub world: Option<String>,
    /// Worlds done, and all of them.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub count: Option<(u64, u64)>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub failed: Option<String>,
}

/// Writes [`Live`] when it changes.
struct Tracker {
    path: PathBuf,
    live: Live,
    changed: bool,
}

impl Tracker {
    fn start(path: PathBuf, step: Step) -> Result<Self> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).at(parent)?;
        }
        let live = Live { step, started: Utc::now(), world: None, count: None, failed: None };
        Ok(Self { path, live, changed: true })
    }

    fn set(&mut self, world: Option<&str>, count: Option<(u64, u64)>) {
        if self.live.world.as_deref() != world || self.live.count != count {
            (self.live.world, self.live.count) = (world.map(String::from), count);
            self.changed = true;
        }
    }

    /// A failed write only costs the stage a step of its progress.
    fn save(&mut self, ctx: &StepContext) {
        if !std::mem::take(&mut self.changed) {
            return;
        }
        if let Ok(text) = serde_json::to_string(&self.live) {
            let _ = std::fs::write(&self.path, text);
        }
        let (program, count) = (self.live.step.program(), self.live.count);
        let message = match (&self.live.world, count) {
            (Some(world), Some((done, total))) => format!("{program}: {world} ({} of {total})", (done + 1).min(total)),
            (Some(world), None) => format!("{program}: {world}"),
            _ => format!("{program} is working"),
        };
        let fraction = count.filter(|(_, total)| *total > 0).map(|(done, total)| done as f64 / total as f64);
        ctx.phase_progress(ProgressPhase::Lod, fraction, message);
    }
}

/// What a step made, and from what. Saved as `lod\<profile>\<step>.json`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Run {
    pub step: Step,
    pub quality: Quality,
    /// BLAKE3 of what the output depends on.
    pub fingerprint: String,
    pub finished: DateTime<Utc>,
    pub seconds: u64,
    pub files: usize,
    pub bytes: u64,
    /// The output's plugins, in load order.
    pub plugins: Vec<String>,
    /// The worlds it covers.
    pub worlds: Vec<String>,
}

fn state_dir(layout: &Layout, profile: &str) -> PathBuf {
    layout.internal().join(STATE_DIR).join(profile)
}

fn record_path(layout: &Layout, profile: &str, step: Step) -> PathBuf {
    state_dir(layout, profile).join(format!("{}.json", step.id()))
}

/// The step's program's own folder of finished files, before they become the output mod. Named after the program:
/// TexGen refuses a folder named "textures", and writes to one of its own instead.
fn work_output(layout: &Layout, profile: &str, step: Step) -> PathBuf {
    layout.tools().join(OUTPUT_DIR).join(profile).join(step.program())
}

pub fn last_run(layout: &Layout, profile: &str, step: Step) -> Option<Run> {
    serde_json::from_str(&std::fs::read_to_string(record_path(layout, profile, step)).ok()?).ok()
}

/// The step under way in `profile`, or the last one that stopped.
pub fn live(layout: &Layout, profile: &str) -> Option<Live> {
    serde_json::from_str(&std::fs::read_to_string(state_dir(layout, profile).join("live.json")).ok()?).ok()
}

/// Where a step's output stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum State {
    /// Made from the mods, the load order and the settings as they are now, and on.
    Current,
    /// As [`State::Current`], but its mod is off: [`run`] only turns it on again.
    Off,
    /// Something it reads changed since.
    Stale,
    Missing,
}

pub fn state(layout: &Layout, profile: &str, step: Step, quality: Quality) -> Result<State> {
    let sources = reads::sources(layout, profile);
    state_from(layout, profile, step, quality, &sources)
}

/// [`state`], with the profile's mods and load order already read ([`reads::sources`]).
fn state_from(layout: &Layout, profile: &str, step: Step, quality: Quality, sources: &str) -> Result<State> {
    let output = step.output_mod(profile)?;
    let Some(run) = last_run(layout, profile, step) else { return Ok(State::Missing) };
    let output_dir = layout.mo2_mods().join(output);
    if !output_dir.is_dir() {
        return Ok(State::Missing);
    }
    let profile_dir = layout.mo2().join("profiles").join(profile);
    if run.fingerprint != fingerprint(layout, profile, step, quality, sources)
        || reads::masters_gone(layout, profile, &output_dir, &run.plugins)
    {
        return Ok(State::Stale);
    }
    let on = mo2::read_modlist_in(&profile_dir).iter().any(|m| m.enabled && m.name.eq_ignore_ascii_case(output));
    Ok(if on { State::Current } else { State::Off })
}

/// BLAKE3 of what a step reads: the player's mods and plugins that show in the distance ([`reads`]), the program
/// itself, its settings, and the outputs of the steps before it.
fn fingerprint(layout: &Layout, profile: &str, step: Step, quality: Quality, sources: &str) -> String {
    let profile_dir = layout.mo2().join("profiles").join(profile);
    let program = std::fs::metadata(step.exe(layout)).map(|m| m.len()).unwrap_or(0);
    let mut text = format!("{} {program}\n", step.program());
    text.push_str(&match step {
        Step::Grass => format!("{}\n{}", grass::ARGUMENTS, grass::list_values(layout, profile)),
        Step::Ground => {
            let extend = extend_mod(layout, &profile_dir).unwrap_or_default();
            format!("{}\n{extend}\n", ground::settings(quality))
        }
        Step::Textures => textures::settings(quality),
        Step::Objects => objects::settings(quality),
    });
    text.push_str(sources);
    // The far buildings and trees are made from what the steps before them made.
    if matches!(step, Step::Textures | Step::Objects) {
        // Not PGPatcher's own fingerprint: it reads every mesh, and a new armor would count here too.
        let patched = pgpatcher::last_run(layout, profile).map(|r| format!("{} {:?}", r.version, r.patchers));
        text.push_str(&format!("pgpatcher {}\n", patched.unwrap_or_default()));
    }
    if step == Step::Objects {
        for before in [Step::Grass, Step::Ground, Step::Textures] {
            let made = last_run(layout, profile, before).map(|r| r.fingerprint);
            text.push_str(&format!("{} {}\n", before.id(), made.unwrap_or_default()));
        }
    }
    blake3::hash(text.as_bytes()).to_hex().to_string()
}

/// The installed mod with the extended ground, on or off.
fn extend_mod(layout: &Layout, profile_dir: &Path) -> Option<String> {
    mo2::read_modlist_in(profile_dir)
        .into_iter()
        .filter(|m| m.managed && !m.separator)
        .find(|m| layout.mo2_mods().join(&m.name).join(EXTEND_PLUGIN).is_file())
        .map(|m| m.name)
}

/// The profile's files as they were, to put back after a run.
struct Kept(Vec<(PathBuf, Vec<u8>)>);

impl Kept {
    fn read(profile_dir: &Path) -> Result<Self> {
        let mut files = Vec::new();
        for file in PROFILE_FILES {
            let path = profile_dir.join(file);
            files.push((path.clone(), std::fs::read(&path).at(&path)?));
        }
        Ok(Self(files))
    }

    fn put_back(&self) -> Result<()> {
        for (path, bytes) in &self.0 {
            std::fs::write(path, bytes).at(path)?;
        }
        Ok(())
    }
}

/// While a step runs: the steps whose output it took off. A file left behind means Sovngarde was closed in the middle.
const ASIDE_FILE: &str = "aside.json";

/// Undo what a run cut short left in the profile's files: the extended ground on, and outputs off. Only those: the
/// player may have changed the rest since. True when there was something to undo.
pub fn recover(layout: &Layout, profile: &str) -> Result<bool> {
    let file = state_dir(layout, profile).join(ASIDE_FILE);
    let Ok(bytes) = std::fs::read(&file) else { return Ok(false) };
    let steps: Vec<Step> = serde_json::from_slice(&bytes).unwrap_or_default();
    let profile_dir = layout.mo2().join("profiles").join(profile);
    if let Some(name) = extend_mod(layout, &profile_dir) {
        mo2::set_mods_enabled_in(&profile_dir, &[(name, false)])?;
        generated::remove_plugins(&profile_dir, |p| p.eq_ignore_ascii_case(EXTEND_PLUGIN))?;
    }
    put_back(layout, profile, &steps)?;
    std::fs::remove_file(&file).at(&file)?;
    Ok(true)
}

/// Every output mod of the profile that is on, taken off, with the plugins of those. [`put_back`] turns them on again.
/// A generator reads the game without its own old output, or any made after it.
pub(crate) fn set_aside(profile: &str, profile_dir: &Path, steps: &[Step]) -> Result<Vec<Step>> {
    let mods = mo2::read_modlist_in(profile_dir);
    let mut off = Vec::new();
    for &step in steps {
        let output = step.output_mod(profile)?;
        if mods.iter().any(|m| m.enabled && m.name.eq_ignore_ascii_case(output)) {
            mo2::set_mods_enabled_in(profile_dir, &[(output.to_string(), false)])?;
            off.push(step);
        }
    }
    if steps.contains(&Step::Objects) {
        generated::remove_plugins(profile_dir, is_output_plugin)?;
    }
    Ok(off)
}

fn is_output_on(profile: &str, profile_dir: &Path, step: Step) -> bool {
    let mods = mo2::read_modlist_in(profile_dir);
    step.output_mod(profile).is_ok_and(|name| mods.iter().any(|m| m.enabled && m.name.eq_ignore_ascii_case(name)))
}

/// Put every generated output of a profile where it must load, on top of the list's mods: the ones that are on, and
/// `turn_on`. In the order they run, so a later one wins.
pub(crate) fn put_back(layout: &Layout, profile: &str, turn_on: &[Step]) -> Result<()> {
    let profile_dir = layout.mo2().join("profiles").join(profile);
    let mods = mo2::read_modlist_in(&profile_dir);
    let is_on = |name: &str| mods.iter().any(|m| m.enabled && m.name.eq_ignore_ascii_case(name));
    let mut order = Vec::new();
    for step in Step::ALL {
        if step == Step::Textures {
            let patched = pgpatcher::output_mod(profile)?;
            order.extend(is_on(patched).then_some(patched));
        }
        let output = step.output_mod(profile)?;
        if layout.mo2_mods().join(output).is_dir() && (turn_on.contains(&step) || is_on(output)) {
            order.push(output);
        }
    }
    for output in &order {
        mo2::enable_at_top(&profile_dir, output)?;
    }
    if order.contains(&Step::Objects.output_mod(profile)?)
        && let Some(run) = last_run(layout, profile, Step::Objects)
    {
        generated::put_plugins(layout, &profile_dir, &run.plugins)?;
    }
    // The list's settings win over every mod. They are built on the grass cache's copy.
    listoptions::raise(layout, profile)
}

/// Do one step for `profile`, nothing to click. Minutes for the first three, more for the last. MO2 is closed first and
/// must stay closed.
pub fn run(ctx: &StepContext, layout: &Layout, profile: &str, step: Step, quality: Quality) -> Result<Run> {
    recover(layout, profile)?;
    match state(layout, profile, step, quality)? {
        State::Current | State::Off => {
            put_back(layout, profile, &[step])?;
            if let Some(run) = last_run(layout, profile, step) {
                ctx.info(format!("{}'s output is up to date", step.program()));
                return Ok(run);
            }
        }
        State::Stale | State::Missing => {}
    }
    let mut tracker = Tracker::start(state_dir(layout, profile).join("live.json"), step)?;
    let result = make(ctx, layout, profile, step, quality, &mut tracker);
    match &result {
        Ok(_) | Err(Error::Cancelled) => {
            let _ = std::fs::remove_file(&tracker.path);
        }
        Err(e) => {
            tracker.live.failed = Some(e.to_string());
            tracker.changed = true;
            tracker.save(&StepContext::detached(ctx.step));
        }
    }
    result
}

fn make(
    ctx: &StepContext,
    layout: &Layout,
    profile: &str,
    step: Step,
    quality: Quality,
    tracker: &mut Tracker,
) -> Result<Run> {
    let program = step.program();
    let need = |why: String| Err(Error::Precondition(why));
    let exe = step.exe(layout);
    if !exe.is_file() {
        return need(format!("{program} isn't installed: {} isn't there.", exe.display()));
    }
    let profile_dir = layout.mo2().join("profiles").join(profile);
    if !profile_dir.join("modlist.txt").is_file() {
        return need(format!("MO2 has no profile named '{profile}'."));
    }
    if launch::session(layout).game_running {
        return need(format!("Skyrim is running. Quit it, then run {program} again."));
    }
    if !launch::processes_of(&exe).is_empty() {
        return need(format!("{program} is already running. Close it, then try again."));
    }
    launch::close_mo2_first(layout, program)?;
    if let Ok(free) = fs4::available_space(&layout.root)
        && free < step.room()
    {
        return need(format!(
            "{program} needs {} GB free on the workspace's disk, and it has {}.",
            step.room() >> 30,
            free >> 30
        ));
    }

    let out = work_output(layout, profile, step);
    if out.exists() {
        std::fs::remove_dir_all(&out).at(&out)?;
    }
    std::fs::create_dir_all(&out).at(&out)?;

    let started = std::time::Instant::now();
    let kept = Kept::read(&profile_dir)?;
    let aside = state_dir(layout, profile).join(ASIDE_FILE);
    let later: Vec<Step> = Step::ALL.into_iter().filter(|s| *s >= step).collect();
    let made = (|| {
        let on: Vec<Step> = later.iter().copied().filter(|s| is_output_on(profile, &profile_dir, *s)).collect();
        std::fs::write(&aside, serde_json::to_string(&on)?).at(&aside)?;
        set_aside(profile, &profile_dir, &later)?;
        ctx.info(format!("{program}: starting through Mod Organizer 2 ({profile})"));
        match step {
            Step::Grass => grass::make(ctx, layout, profile, &out, tracker).map(|w| (w, Vec::new())),
            Step::Ground => ground::make(ctx, layout, profile, quality, &out, tracker).map(|w| (w, Vec::new())),
            Step::Textures => textures::make(ctx, layout, profile, quality, &out, tracker).map(|w| (w, Vec::new())),
            Step::Objects => objects::make(ctx, layout, profile, quality, &out, tracker).map(|o| (o.worlds, o.plugins)),
        }
    })();
    kept.put_back()?;
    let _ = std::fs::remove_file(&aside);
    let (worlds, plugins) = made?;

    let (files, bytes) = measure(&out);
    let output = step.output_mod(profile)?;
    let run = Run {
        step,
        quality,
        fingerprint: fingerprint(layout, profile, step, quality, &reads::sources(layout, profile)),
        finished: Utc::now(),
        seconds: started.elapsed().as_secs(),
        files,
        bytes,
        plugins,
        worlds,
    };
    replace_output(layout, profile, step, &out, &layout.mo2_mods().join(output))?;
    let record = record_path(layout, profile, step);
    std::fs::write(&record, serde_json::to_string_pretty(&run)?).at(&record)?;
    put_back(layout, profile, &[step])?;
    ctx.success(format!(
        "{program} made {files} files ({}) in {} s into \"{output}\"",
        crate::download::human_bytes(bytes),
        run.seconds
    ));
    Ok(run)
}

/// The new output takes the old one's place as the mod's folder. The old one is deleted only when the new one is in.
fn replace_output(layout: &Layout, profile: &str, step: Step, out: &Path, dest: &Path) -> Result<()> {
    generated::write_output_meta(
        out,
        &format!("{}'s output, made on this PC by Sovngarde (decision 0004)", step.program()),
    )?;
    let old = state_dir(layout, profile).join(format!("old-{}", step.id()));
    if old.exists() {
        std::fs::remove_dir_all(&old).at(&old)?;
    }
    if dest.exists() {
        std::fs::rename(dest, &old).at(dest)?;
    }
    if let Err(e) = std::fs::rename(out, dest).at(out) {
        if old.exists() {
            std::fs::rename(&old, dest).at(&old)?;
        }
        return Err(e);
    }
    if old.exists() {
        std::fs::remove_dir_all(&old).at(&old)?;
    }
    Ok(())
}

/// Files under `dir`, and their size.
fn measure(dir: &Path) -> (usize, u64) {
    walkdir::WalkDir::new(dir)
        .into_iter()
        .flatten()
        .filter(|e| e.file_type().is_file())
        .fold((0, 0), |(n, size), e| (n + 1, size + e.metadata().map(|m| m.len()).unwrap_or(0)))
}

/// A copy of the profile's plugin list and load order, as they are for this step, for the xEdit family: it keeps its
/// settings beside them. Returns the plugin list.
fn write_plugin_list(layout: &Layout, profile: &str) -> Result<PathBuf> {
    let from = layout.mo2().join("profiles").join(profile);
    let to = state_dir(layout, profile);
    std::fs::create_dir_all(&to).at(&to)?;
    for file in ["plugins.txt", "loadorder.txt"] {
        let (from, to) = (from.join(file), to.join(file));
        std::fs::copy(&from, &to).at(&from)?;
    }
    Ok(to.join("plugins.txt"))
}

/// The paths of the xEdit family's command line. Without them it reads the game and the mod list Windows knows: the
/// player's Steam folder.
fn paths_arguments(layout: &Layout, profile: &str, plugins: &Path, out: &Path) -> String {
    let dir = |path: PathBuf| format!("{}\\", path.display());
    format!(
        "-sse -d:\"{}\" -m:\"{}\" -p:\"{}\" -o:\"{}\"",
        dir(layout.stock_game().join("Data")),
        dir(layout.mo2().join("profiles").join(profile)),
        plugins.display(),
        dir(out.to_path_buf()),
    )
}

/// The program really used the folders it was given: its log names each one. A wrong one would read or write another
/// game.
fn check_paths(log: &[String], layout: &Layout, out: &Path) -> Result<()> {
    let has = |path: &Path| {
        let wanted = path.to_string_lossy().to_lowercase();
        log.iter().any(|l| l.to_lowercase().contains(&wanted))
    };
    for path in [&layout.stock_game().join("Data"), out] {
        if !has(path) {
            return Err(Error::Other(format!("Its log doesn't name {}: it used another folder.", path.display())));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests;
