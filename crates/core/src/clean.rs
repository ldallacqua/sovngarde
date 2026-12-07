//! Cleaning Bethesda's own dirty plugins on the player's PC (decision 0002; docs/MODLIST.md, "Cleaning").
//!
//! | Function | What it does |
//! |---|---|
//! | [`apply`] | The `modlist` step: cleans the list's `clean` plugins into [`MOD_NAME`] and turns it on, or takes the mod away when the list cleans nothing. |
//! | [`lab`] | Cleans plugins for the `Curation` profile and records their hashes. |
//! | [`curate`] | `curate clean`: picks the plugins LOOT finds dirty, runs [`lab`], writes `[clean]`, sorts again. |
//! | [`write_list`] | Writes those hashes into `modlist.toml` as `[clean]`. |
//!
//! SSEEdit's Quick Auto Clean rewrites the plugin it cleans, so it works on copies in `.sovngarde\clean\Data`:
//! the Stock Game's plugins are copied, its BSAs hard-linked, and the Stock Game is only read. Each plugin runs in
//! the list's order (load order, so a plugin is cleaned after its masters), minimized, nothing clicked. SSEEdit's
//! settings answer its first-start question and say its developer message was shown today; if the message shows
//! anyway, it is closed by window messages. A result counts only when its BLAKE3 is the one the curator recorded:
//! the same SSEEdit build writes the same bytes every time.

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};

use crate::constants::{SSEEDIT_SIZE, SSEEDIT_VERSION};
use crate::error::IoContext;
use crate::events::{ProgressPhase, StepContext};
use crate::ini::IniDocument;
use crate::manifest::{Clean, CleanPlugin};
use crate::workspace::Layout;
use crate::{Error, Result, launch, mo2, modlist, plugin, sseedit};

/// The MO2 mod that holds the cleaned copies, at the lowest priority: every list mod loads over it.
pub const MOD_NAME: &str = "Sovngarde Clean Masters";
/// Under the workspace's state folder: SSEEdit's copies, settings and logs.
const WORK_DIR: &str = "clean";
/// What the mod holds, so the next run can tell it's done: `.sovngarde\clean.json`.
const STATE_FILE: &str = "clean.json";
/// The last run, plugin by plugin, for the Mod list stage: `.sovngarde\clean-report.json`.
const REPORT_FILE: &str = "clean-report.json";
/// `Update.esm` takes about two minutes; past this, SSEEdit waits on something.
const PLUGIN_TIMEOUT: Duration = Duration::from_secs(15 * 60);
/// Half-second tries at closing the developer message before giving up on the plugin.
const MESSAGE_TRIES: u32 = 20;
/// `SW_SHOWMINNOACTIVE`: minimized, and the window in front keeps the focus.
#[cfg(windows)]
const MINIMIZED: u16 = 7;
pub const XEDIT_CREDIT: &str = "SSEEdit is xEdit, by ElminsterAU and the xEdit team (https://tes5edit.github.io). \
                                Support them: https://www.patreon.com/ElminsterAU";

/// One plugin SSEEdit cleaned.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Cleaned {
    pub plugin: String,
    /// BLAKE3 of the Stock Game's file, and of the cleaned copy.
    pub before: String,
    pub after: String,
    /// What SSEEdit's log says: identical-to-master records removed, deleted references undeleted (and
    /// disabled), and deleted navmeshes it can't fix. All passes added up.
    pub removed: u32,
    pub undeleted: u32,
    pub navmeshes: u32,
    pub seconds: u64,
}

/// A plugin left as it is, and why.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Skipped {
    pub plugin: String,
    pub reason: SkipReason,
    /// The error, for [`SkipReason::Failed`].
    pub detail: Option<String>,
}

/// Why a plugin stays as it is. The Mod list stage translates these.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum SkipReason {
    /// The Stock Game's file isn't the one the list cleaned: a Bethesda update changed it.
    Updated,
    /// The file isn't in the Stock Game.
    Missing,
    /// SSEEdit's result isn't the one the list recorded.
    Different,
    /// The list was cleaned with another SSEEdit build than this app's.
    Sseedit,
    /// SSEEdit couldn't be installed, or failed on the plugin.
    Failed,
}

impl SkipReason {
    fn text(self) -> &'static str {
        match self {
            Self::Updated => "the game's copy isn't the one the list cleaned (an update changed it)",
            Self::Missing => "it isn't in the Stock Game",
            Self::Different => "SSEEdit's result isn't the one the list tested",
            Self::Sseedit => "the list was cleaned with another SSEEdit build than this Sovngarde's",
            Self::Failed => "SSEEdit failed",
        }
    }
}

/// Where a plugin of the list's `[clean]` stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum PluginState {
    Pending,
    Working,
    Cleaned,
    Skipped,
}

/// SSEEdit's counts for a cleaned plugin (see [`Cleaned`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Counts {
    pub removed: u32,
    pub undeleted: u32,
    pub navmeshes: u32,
}

/// One plugin of the list's `[clean]`, for the Mod list stage.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PluginView {
    pub plugin: String,
    pub state: PluginState,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub counts: Option<Counts>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reason: Option<SkipReason>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub detail: Option<String>,
}

/// The list's cleaning, for the Mod list stage ([`view`]).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CleanView {
    pub sseedit: String,
    /// The cleaning is what the list asks for ([`is_current`]): the plugins' states are final.
    pub done: bool,
    /// Each plugin, live while the `modlist` step cleans: the last run's report when it was for this list, else
    /// pending (or cleaned, when the lab's copies already match).
    pub plugins: Vec<PluginView>,
}

/// What [`apply`] did.
#[derive(Debug, Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ApplyReport {
    /// The mod already held the cleaned copies: SSEEdit didn't run.
    pub already: bool,
    pub cleaned: Vec<Cleaned>,
    pub skipped: Vec<Skipped>,
    /// The list cleans nothing any more, and the mod was taken away.
    pub removed: bool,
}

/// What [`lab`] did.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LabReport {
    pub sseedit: String,
    /// The plugins SSEEdit changed, in the order they were cleaned: what `[clean]` lists.
    pub cleaned: Vec<Cleaned>,
    /// The plugins SSEEdit left as they were: `[clean]` leaves them out.
    pub unchanged: Vec<String>,
    pub seconds: u64,
}

impl LabReport {
    /// `[clean]` for `modlist.toml`.
    pub fn clean(&self) -> Option<Clean> {
        (!self.cleaned.is_empty()).then(|| Clean {
            sseedit: self.sseedit.clone(),
            plugins: self
                .cleaned
                .iter()
                .map(|c| CleanPlugin { plugin: c.plugin.clone(), before: c.before.clone(), after: c.after.clone() })
                .collect(),
        })
    }
}

/// `.sovngarde\clean-report.json`: the last run of [`apply`], plugin by plugin, written as it goes.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Report {
    spec: Clean,
    plugins: Vec<PluginView>,
}

/// [`Report`] while [`apply`] runs: every change is written at once, so the Mod list stage can follow it.
struct Live<'a> {
    layout: &'a Layout,
    report: Report,
}

impl<'a> Live<'a> {
    fn start(layout: &'a Layout, clean: &Clean) -> Self {
        let plugins = clean
            .plugins
            .iter()
            .map(|p| PluginView {
                plugin: p.plugin.clone(),
                state: PluginState::Pending,
                counts: None,
                reason: None,
                detail: None,
            })
            .collect();
        let live = Self { layout, report: Report { spec: clean.clone(), plugins } };
        live.save();
        live
    }

    fn set(
        &mut self,
        plugin: &str,
        state: PluginState,
        counts: Option<Counts>,
        skip: Option<(SkipReason, Option<String>)>,
    ) {
        if let Some(p) = self.report.plugins.iter_mut().find(|p| p.plugin == plugin) {
            p.state = state;
            p.counts = counts;
            (p.reason, p.detail) = skip.map_or((None, None), |(r, d)| (Some(r), d));
        }
        self.save();
    }

    /// Every plugin still pending (or working) is left as it is, for `reason`.
    fn skip_rest(&mut self, reason: SkipReason, detail: Option<String>) {
        for p in &mut self.report.plugins {
            if matches!(p.state, PluginState::Pending | PluginState::Working) {
                p.state = PluginState::Skipped;
                (p.reason, p.detail) = (Some(reason), detail.clone());
            }
        }
        self.save();
    }

    /// The report is for the Mod list stage only: a failed write costs a live view, not the cleaning.
    fn save(&self) {
        let path = self.layout.internal().join(REPORT_FILE);
        if let Ok(text) = serde_json::to_string_pretty(&self.report) {
            let _ = std::fs::write(path, text);
        }
    }
}

/// The list's cleaning for the Mod list stage: None when the list cleans nothing.
pub fn view(layout: &Layout, clean: Option<&Clean>) -> Option<CleanView> {
    let clean = clean?;
    let done = is_current(layout, Some(clean));
    let report = std::fs::read_to_string(layout.internal().join(REPORT_FILE))
        .ok()
        .and_then(|text| serde_json::from_str::<Report>(&text).ok())
        .filter(|r| r.spec == *clean);
    let plugins = match report {
        Some(report) => report.plugins,
        None => clean
            .plugins
            .iter()
            .map(|p| PluginView {
                plugin: p.plugin.clone(),
                state: if done { PluginState::Cleaned } else { PluginState::Pending },
                counts: None,
                reason: None,
                detail: None,
            })
            .collect(),
    };
    Some(CleanView { sseedit: clean.sseedit.clone(), done, plugins })
}

/// `.sovngarde\clean.json`: the plugins the mod holds, with their hashes, and the list's `[clean]` they came from.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct State {
    /// The list's `[clean]` the mod was made for. None: made by `curate clean`.
    spec: Option<Clean>,
    /// What the mod folder holds: plugin and BLAKE3.
    files: Vec<(String, String)>,
}

// --- The modlist step ----------------------------------------------------------------------

/// The `modlist` step's part: clean the list's plugins into [`MOD_NAME`] and turn it on at the lowest priority in
/// `profile`. Skipped when the mod already holds them. A plugin whose Stock Game file isn't the one the curator
/// cleaned (Bethesda updated it), or whose result isn't the recorded one, stays as it is, with a warning. Without
/// `clean`, a mod a previous list made is taken away. Problems are warnings: the game runs with dirty plugins, as it
/// did before the list cleaned them.
pub fn apply(ctx: &StepContext, layout: &Layout, clean: Option<&Clean>, profile: &Path) -> Result<ApplyReport> {
    let mut report = ApplyReport::default();
    let folder = layout.mo2_mods().join(MOD_NAME);
    let Some(clean) = clean else {
        if folder.is_dir() || mo2::read_modlist_in(profile).iter().any(|m| m.name == MOD_NAME) {
            remove_mod(layout, profile)?;
            ctx.info(format!("Removed {MOD_NAME}: the list no longer cleans Bethesda's plugins"));
            report.removed = true;
        }
        return Ok(report);
    };
    if is_done(layout, clean) {
        report.already = true;
        if folder.is_dir() {
            mo2::ensure_enabled_at_bottom(profile, MOD_NAME)?;
            ctx.info(format!("Bethesda's plugins are already cleaned ({MOD_NAME})"));
        } else {
            mo2::remove_mod_in(profile, MOD_NAME)?;
            ctx.info(
                "Bethesda's plugins stay as they are for this list version: an earlier install couldn't clean them",
            );
        }
        return Ok(report);
    }

    let mut live = Live::start(layout, clean);
    if clean.sseedit != SSEEDIT_VERSION {
        ctx.warn(format!(
            "The list's cleaned plugins come from SSEEdit {}, and this app has {SSEEDIT_VERSION}. Bethesda's plugins stay \
             as they are.",
            clean.sseedit
        ));
        live.skip_rest(SkipReason::Sseedit, None);
        report.skipped = clean
            .plugins
            .iter()
            .map(|p| Skipped { plugin: p.plugin.clone(), reason: SkipReason::Sseedit, detail: None })
            .collect();
        return nothing_cleaned(layout, clean, profile, report);
    }

    let data = layout.stock_game().join("Data");
    let mut todo = Vec::new();
    for p in &clean.plugins {
        let skip = match find_file(&data, &p.plugin).map(|path| modlist::hash_file(&path)) {
            Some(Ok(hash)) if hash == p.before => {
                todo.push(p);
                continue;
            }
            Some(Ok(_)) => (SkipReason::Updated, None),
            Some(Err(e)) => (SkipReason::Failed, Some(e.to_string())),
            None => (SkipReason::Missing, None),
        };
        live.set(&p.plugin, PluginState::Skipped, None, Some(skip.clone()));
        report.skipped.push(Skipped { plugin: p.plugin.clone(), reason: skip.0, detail: skip.1 });
    }
    if !todo.is_empty() {
        ctx.info(format!(
            "Cleaning {} of Bethesda's plugins with SSEEdit {SSEEDIT_VERSION}. {XEDIT_CREDIT}",
            todo.len()
        ));
        let exe = match sseedit::install(ctx, layout, SSEEDIT_SIZE) {
            Ok(plan) => plan.folder.join(crate::constants::SSEEDIT_EXE),
            Err(e) => {
                // No state: the next setup tries again (a download that failed may work then).
                ctx.warn(format!("SSEEdit couldn't be installed ({e}). Bethesda's plugins stay as they are."));
                live.skip_rest(SkipReason::Failed, Some(e.to_string()));
                return Ok(report);
            }
        };
        let work = prepare(layout)?;
        let total = todo.len();
        for (i, p) in todo.iter().enumerate() {
            if let Err(e) = ctx.check_cancelled() {
                live.set(&p.plugin, PluginState::Pending, None, None);
                return Err(e);
            }
            live.set(&p.plugin, PluginState::Working, None, None);
            ctx.phase_progress(
                ProgressPhase::CleanPlugins,
                Some(i as f64 / total as f64),
                format!("Cleaning {} ({}/{total})", p.plugin, i + 1),
            );
            match clean_one(ctx, &exe, &work, &p.plugin) {
                Ok(mut done) if done.after == p.after => {
                    done.before = p.before.clone();
                    let counts = Counts { removed: done.removed, undeleted: done.undeleted, navmeshes: done.navmeshes };
                    live.set(&p.plugin, PluginState::Cleaned, Some(counts), None);
                    report.cleaned.push(done);
                }
                Ok(_) => {
                    live.set(&p.plugin, PluginState::Skipped, None, Some((SkipReason::Different, None)));
                    report.skipped.push(Skipped {
                        plugin: p.plugin.clone(),
                        reason: SkipReason::Different,
                        detail: None,
                    });
                }
                Err(Error::Cancelled) => {
                    live.set(&p.plugin, PluginState::Pending, None, None);
                    return Err(Error::Cancelled);
                }
                Err(e) => {
                    let detail = Some(e.to_string());
                    live.set(&p.plugin, PluginState::Skipped, None, Some((SkipReason::Failed, detail.clone())));
                    report.skipped.push(Skipped { plugin: p.plugin.clone(), reason: SkipReason::Failed, detail });
                }
            }
        }
        ctx.phase_progress(ProgressPhase::CleanPlugins, Some(1.0), format!("Cleaned {total} plugins"));
        let kept: Vec<(String, PathBuf, String)> =
            report.cleaned.iter().map(|c| (c.plugin.clone(), work.data.join(&c.plugin), c.after.clone())).collect();
        if !kept.is_empty() {
            fill_mod(layout, &kept, Some(clean))?;
        }
        let _ = std::fs::remove_dir_all(&work.root);
    }
    for s in &report.skipped {
        let detail = s.detail.as_deref().map(|d| format!(" ({d})")).unwrap_or_default();
        ctx.warn(format!("{} stays as it is: {}{detail}", s.plugin, s.reason.text()));
    }
    if report.cleaned.is_empty() {
        return nothing_cleaned(layout, clean, profile, report);
    }
    mo2::ensure_enabled_at_bottom(profile, MOD_NAME)?;
    ctx.success(format!(
        "Cleaned {} of Bethesda's plugins into {MOD_NAME}{}",
        report.cleaned.len(),
        if report.skipped.is_empty() { String::new() } else { format!("; {} left as they are", report.skipped.len()) }
    ));
    Ok(report)
}

/// No plugin cleaned: no mod. The state still says this list was tried, so the step doesn't run SSEEdit again until
/// the list changes.
fn nothing_cleaned(layout: &Layout, clean: &Clean, profile: &Path, report: ApplyReport) -> Result<ApplyReport> {
    let folder = layout.mo2_mods().join(MOD_NAME);
    if folder.is_dir() || mo2::read_modlist_in(profile).iter().any(|m| m.name == MOD_NAME) {
        remove_mod(layout, profile)?;
    }
    write_state(layout, &State { spec: Some(clean.clone()), files: Vec::new() })?;
    Ok(report)
}

/// The mod holds what its state file says, and that is what `clean` asks for: made for this `[clean]` (the plugins
/// it left as they were stay that way until the list changes), or by `curate clean` with exactly these copies.
fn is_done(layout: &Layout, clean: &Clean) -> bool {
    let Some(state) = read_state(layout) else { return false };
    let folder = layout.mo2_mods().join(MOD_NAME);
    let files_hold = state
        .files
        .iter()
        .all(|(name, hash)| find_file(&folder, name).is_some_and(|f| modlist::hash_file(&f).is_ok_and(|h| h == *hash)));
    files_hold && state_matches(&state, clean)
}

fn state_matches(state: &State, clean: &Clean) -> bool {
    match &state.spec {
        Some(spec) => spec == clean,
        None => {
            state.files.len() == clean.plugins.len()
                && clean.plugins.iter().all(|p| {
                    state.files.iter().any(|(name, hash)| name.eq_ignore_ascii_case(&p.plugin) && *hash == p.after)
                })
        }
    }
}

// --- The lab -------------------------------------------------------------------------------

/// `curate clean`: clean `plugins` (Bethesda's own, in any order: they run in load order) for the `Curation`
/// profile, put the changed ones in [`MOD_NAME`] there, and report their hashes for `[clean]`. SSEEdit must be
/// installed (`curate sseedit`), and MO2 closed.
pub fn lab(ctx: &StepContext, layout: &Layout, plugins: &[String]) -> Result<LabReport> {
    if launch::mo2_running(layout) {
        return Err(Error::Precondition(
            "Close Mod Organizer 2 first: it rewrites the profile files when it exits, which would undo this.".into(),
        ));
    }
    let plan = sseedit::plan(layout);
    if !plan.installed {
        return Err(Error::Precondition(format!(
            "SSEEdit {SSEEDIT_VERSION} isn't installed. `sovngarde curate sseedit` shows the download ({SSEEDIT_SIZE} \
             bytes, from GitHub); with the owner's yes, add --yes."
        )));
    }
    let exe = plan.folder.join(crate::constants::SSEEDIT_EXE);
    let data = layout.stock_game().join("Data");
    let order = official_order(layout);
    let mut todo = Vec::new();
    for name in plugins {
        let official = order.iter().find(|p| p.eq_ignore_ascii_case(name));
        match official {
            Some(p) if find_file(&data, p).is_some() => todo.push(p.clone()),
            _ => return Err(Error::Precondition(format!("{name} isn't one of Bethesda's plugins in the Stock Game"))),
        }
    }
    todo.sort_by_key(|p| order.iter().position(|o| o == p));
    todo.dedup();
    if todo.is_empty() {
        return Err(Error::Precondition("No plugin to clean.".into()));
    }

    ctx.info(format!("Cleaning {} of Bethesda's plugins with SSEEdit {SSEEDIT_VERSION}. {XEDIT_CREDIT}", todo.len()));
    let started = Instant::now();
    let work = prepare(layout)?;
    let (mut cleaned, mut unchanged) = (Vec::new(), Vec::new());
    let total = todo.len();
    for (i, name) in todo.iter().enumerate() {
        ctx.check_cancelled()?;
        ctx.progress(Some(i as f64 / total as f64), format!("Cleaning {name} ({}/{total})", i + 1));
        let before = modlist::hash_file(&work.data.join(name))?;
        let mut done = clean_one(ctx, &exe, &work, name)?;
        done.before = before;
        if done.after == done.before {
            ctx.info(format!("{name}: SSEEdit left it as it was"));
            unchanged.push(name.clone());
        } else {
            ctx.info(format!(
                "{name}: {} identical-to-master records removed, {} deleted references undeleted{} ({} s)",
                done.removed,
                done.undeleted,
                if done.navmeshes > 0 { format!(", {} deleted navmeshes left", done.navmeshes) } else { String::new() },
                done.seconds
            ));
            cleaned.push(done);
        }
    }
    let kept: Vec<(String, PathBuf, String)> =
        cleaned.iter().map(|c| (c.plugin.clone(), work.data.join(&c.plugin), c.after.clone())).collect();
    let lab_profile = crate::lab::profile(layout);
    if kept.is_empty() {
        remove_mod(layout, &lab_profile)?;
    } else {
        fill_mod(layout, &kept, None)?;
        mo2::ensure_enabled_at_bottom(&lab_profile, MOD_NAME)?;
    }
    let _ = std::fs::remove_dir_all(&work.root);
    let seconds = started.elapsed().as_secs();
    ctx.success(format!("Cleaned {} plugins in {seconds} s; {} left as they were", cleaned.len(), unchanged.len()));
    Ok(LabReport { sseedit: SSEEDIT_VERSION.into(), cleaned, unchanged, seconds })
}

/// What [`curate`] did: the cleaning, whether `[clean]` was written, and what LOOT says after it.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CurateReport {
    #[serde(flatten)]
    pub lab: LabReport,
    /// `[clean]` in modlist.toml now lists the cleaned plugins.
    pub written: bool,
    /// Bethesda's plugins LOOT still finds dirty with the cleaned copies loaded. None: LOOT didn't run.
    pub still_dirty: Option<Vec<String>>,
}

/// `curate clean`: clean `plugins` (none named: the ones LOOT finds dirty, and the ones the mod already holds) with
/// [`lab`], write `[clean]` into `<list>/modlist.toml` when `write`, and sort again to see what LOOT still flags.
pub fn curate(
    ctx: &StepContext,
    layout: &Layout,
    list: &Path,
    plugins: &[String],
    write: bool,
) -> Result<CurateReport> {
    let mut todo = plugins.to_vec();
    if todo.is_empty() {
        todo = crate::lab::sort(ctx, layout, list)?.official_dirty;
        // LOOT sees the cleaned copies of a previous run as clean: clean those again too.
        for (name, _) in read_state(layout).map(|s| s.files).unwrap_or_default() {
            if !todo.iter().any(|p| p.eq_ignore_ascii_case(&name)) {
                todo.push(name);
            }
        }
    }
    let report = lab(ctx, layout, &todo)?;
    let written = match (write, report.clean()) {
        (true, Some(clean)) => {
            write_list(list, &clean)?;
            ctx.success(format!(
                "Wrote [clean] into {} with {} plugins",
                list.join("modlist.toml").display(),
                clean.plugins.len()
            ));
            true
        }
        (true, None) => {
            ctx.warn("SSEEdit changed nothing: modlist.toml stays as it is (take [clean] out by hand if it has one)");
            false
        }
        _ => false,
    };
    let still_dirty = match crate::lab::sort(ctx, layout, list) {
        Ok(sorted) => Some(sorted.official_dirty),
        Err(e) => {
            ctx.warn(format!("LOOT didn't run after the cleaning: {e}"));
            None
        }
    };
    Ok(CurateReport { lab: report, written, still_dirty })
}

/// Put `clean` into `<list>/modlist.toml` as its `[clean]` table, replacing one that is there. The rest of the file,
/// comments included, stays as it is. The table goes before `[game]`.
pub fn write_list(list: &Path, clean: &Clean) -> Result<()> {
    let path = list.join("modlist.toml");
    let text = std::fs::read_to_string(&path).at(&path)?;
    std::fs::write(&path, with_clean_table(&text, clean)).at(&path)
}

/// `text` with its `[clean]` table replaced by `clean`'s, or the table added before `[game]` (or at the end).
pub(crate) fn with_clean_table(text: &str, clean: &Clean) -> String {
    let newline = if text.contains("\r\n") { "\r\n" } else { "\n" };
    let lines: Vec<&str> = text.lines().collect();
    let is_header = |l: &str| l.trim_start().starts_with('[');
    let mut table = vec!["[clean]".to_string(), format!("sseedit = \"{}\"", clean.sseedit), "plugins = [".to_string()];
    for p in &clean.plugins {
        table.push(format!("  {{ plugin = \"{}\", before = \"{}\", after = \"{}\" }},", p.plugin, p.before, p.after));
    }
    table.push("]".to_string());

    let mut out: Vec<String> = Vec::new();
    match lines.iter().position(|l| l.trim() == "[clean]") {
        Some(start) => {
            let end =
                lines[start + 1..].iter().position(|l| is_header(l)).map(|i| start + 1 + i).unwrap_or(lines.len());
            // Keep the blank lines and comments that lead into the next table.
            let mut keep_from = end;
            while keep_from > start + 1 && {
                let t = lines[keep_from - 1].trim();
                t.is_empty() || t.starts_with('#')
            } {
                keep_from -= 1;
            }
            out.extend(lines[..start].iter().map(|l| l.to_string()));
            out.extend(table);
            out.extend(lines[keep_from..].iter().map(|l| l.to_string()));
        }
        None => {
            let mut at = lines.iter().position(|l| l.trim() == "[game]").unwrap_or(lines.len());
            // Above the comments that lead into [game], so they stay with it.
            while at > 0 && {
                let t = lines[at - 1].trim();
                t.is_empty() || t.starts_with('#')
            } {
                at -= 1;
            }
            out.extend(lines[..at].iter().map(|l| l.to_string()));
            if out.last().is_some_and(|l| !l.trim().is_empty()) {
                out.push(String::new());
            }
            out.extend(table);
            out.push(String::new());
            out.extend(lines[at..].iter().skip_while(|l| l.trim().is_empty()).map(|l| l.to_string()));
        }
    }
    let mut joined = out.join(newline);
    joined.push_str(newline);
    joined
}

// --- SSEEdit -------------------------------------------------------------------------------

struct Work {
    root: PathBuf,
    data: PathBuf,
}

/// Build `.sovngarde\clean`: `Data` with copies of the Stock Game's plugins (SSEEdit rewrites them) and hard links
/// to its BSAs (only read), `Skyrim.ccc`, `plugins.txt` (Bethesda's plugins in the order the game loads them), and
/// SSEEdit's settings.
fn prepare(layout: &Layout) -> Result<Work> {
    let root = layout.internal().join(WORK_DIR);
    if root.exists() {
        std::fs::remove_dir_all(&root).at(&root)?;
    }
    let data = root.join("Data");
    for dir in [data.clone(), root.join("cache"), root.join("backups"), root.join("temp"), root.join("scripts")] {
        std::fs::create_dir_all(&dir).at(&dir)?;
    }
    let stock = layout.stock_game().join("Data");
    for entry in std::fs::read_dir(&stock).at(&stock)?.flatten() {
        let path = entry.path();
        if !path.is_file() {
            continue;
        }
        let to = data.join(entry.file_name());
        if plugin::is_plugin(&path) {
            std::fs::copy(&path, &to).at(&to)?;
        } else if path.extension().is_some_and(|e| e.eq_ignore_ascii_case("bsa")) {
            std::fs::hard_link(&path, &to).map_err(|e| {
                Error::Other(format!(
                    "Couldn't link {} for SSEEdit ({e}). The workspace must be on one NTFS drive.",
                    path.display()
                ))
            })?;
        }
    }
    let ccc = layout.stock_game().join("Skyrim.ccc");
    if ccc.is_file() {
        std::fs::copy(&ccc, root.join("Skyrim.ccc")).at(&ccc)?;
    }
    let lines: Vec<String> = official_order(layout).iter().map(|p| format!("*{p}")).collect();
    let list = root.join("plugins.txt");
    std::fs::write(&list, lines.join("\r\n") + "\r\n").at(&list)?;
    let settings = root.join("plugins.sseviewsettings");
    let today = chrono::Utc::now().timestamp().div_euclid(86_400);
    std::fs::write(&settings, settings_text(SSEEDIT_VERSION, delphi_date(today))).at(&settings)?;
    Ok(Work { root, data })
}

/// Bethesda's plugins in the order the game loads them: the base game, `Skyrim.ccc`, then the other Anniversary
/// plugins by name.
fn official_order(layout: &Layout) -> Vec<String> {
    let mut order = modlist::primary_plugins(layout);
    order.extend(modlist::creation_club_extras(layout));
    order
}

/// SSEEdit's settings for the work folder (named after `plugins.txt`): the answers that keep its windows quiet
/// ([`sseedit::QUIET_SETTINGS`]: the 64-bit build's first start, no tip), and the developer message shown today, so
/// it waits 14 days. `Version` is SSEEdit's own number for its build.
fn settings_text(version: &str, day: i64) -> String {
    let mut doc = IniDocument::default();
    for (section, key, value) in sseedit::QUIET_SETTINGS {
        doc.set(section, key, value);
    }
    if let Some(number) = delphi_version(version) {
        doc.set("DeveloperMessage", "LastShownOn", &day.to_string());
        doc.set("DeveloperMessage", "Version", &number.to_string());
    }
    doc.to_string()
}

/// A Delphi date: days since 1899-12-30, from days since 1970-01-01.
fn delphi_date(unix_days: i64) -> i64 {
    unix_days + 25_569
}

/// SSEEdit's number for a version: "4.1.5f" is 4010506 (the letter counts from a = 1).
fn delphi_version(version: &str) -> Option<u32> {
    let mut parts = version.trim().split('.');
    let major: u32 = parts.next()?.parse().ok()?;
    let minor: u32 = parts.next()?.parse().ok()?;
    let last = parts.next()?;
    if parts.next().is_some() {
        return None;
    }
    let digits: String = last.chars().take_while(char::is_ascii_digit).collect();
    let patch: u32 = digits.parse().ok()?;
    let letter = match &last[digits.len()..] {
        "" => 0,
        s if s.len() == 1 && s.chars().all(|c| c.is_ascii_lowercase()) => s.as_bytes()[0] - b'a' + 1,
        _ => return None,
    };
    Some(major * 1_000_000 + minor * 10_000 + patch * 100 + letter as u32)
}

/// Run SSEEdit's Quick Auto Clean on the work folder's copy of `name`, minimized; close its developer message if it
/// shows. Returns the cleaned copy's hash and the counts from SSEEdit's log (`before` is left empty).
fn clean_one(ctx: &StepContext, exe: &Path, work: &Work, name: &str) -> Result<Cleaned> {
    let dir = |p: &Path| format!("\"{}\\\"", p.display());
    let file = |p: &Path| format!("\"{}\"", p.display());
    let log = work.root.join(format!("{name}.log"));
    let args = vec![
        "-SSE".to_string(),
        "-qac".into(),
        "-autoexit".into(),
        "-autoload".into(),
        format!("-D:{}", dir(&work.data)),
        format!("-P:{}", file(&work.root.join("plugins.txt"))),
        format!("-C:{}", dir(&work.root.join("cache"))),
        format!("-B:{}", dir(&work.root.join("backups"))),
        format!("-T:{}", dir(&work.root.join("temp"))),
        format!("-S:{}", dir(&work.root.join("scripts"))),
        format!("-R:{}", file(&log)),
        name.to_string(),
    ];
    let mut command = sseedit::command(exe, &args);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.show_window(MINIMIZED);
    }
    let started = Instant::now();
    let mut child = command.spawn().map_err(|e| Error::Other(format!("SSEEdit didn't start: {e}")))?;
    let mut tries = 0;
    loop {
        if let Some(status) = child.try_wait().map_err(|e| Error::Other(format!("Lost track of SSEEdit: {e}")))? {
            if !status.success() {
                return Err(Error::Other(format!(
                    "SSEEdit stopped with {status} on {name}. Its log: {}",
                    log.display()
                )));
            }
            break;
        }
        if let Err(e) = ctx.check_cancelled() {
            let _ = child.kill();
            let _ = child.wait();
            return Err(e);
        }
        if started.elapsed() > PLUGIN_TIMEOUT {
            let _ = child.kill();
            let _ = child.wait();
            return Err(Error::Other(format!(
                "SSEEdit didn't finish {name} in {} minutes. Its log: {}",
                PLUGIN_TIMEOUT.as_secs() / 60,
                log.display()
            )));
        }
        if sseedit::close_developer_message(child.id()) {
            tries += 1;
            if tries > MESSAGE_TRIES {
                let _ = child.kill();
                let _ = child.wait();
                return Err(Error::Other("SSEEdit's developer message didn't close".into()));
            }
        }
        std::thread::sleep(Duration::from_millis(500));
    }
    let after = modlist::hash_file(&work.data.join(name))?;
    let text = std::fs::read(&log).map(|raw| String::from_utf8_lossy(&raw).into_owned()).unwrap_or_default();
    let (removed, undeleted, navmeshes) = counts(&text);
    Ok(Cleaned {
        plugin: name.to_string(),
        before: String::new(),
        after,
        removed,
        undeleted,
        navmeshes,
        seconds: started.elapsed().as_secs(),
    })
}

/// From SSEEdit's log: records removed and references undeleted (every pass added up), and the deleted navmeshes it
/// can't fix.
fn counts(log: &str) -> (u32, u32, u32) {
    let number_after = |line: &str, key: &str| -> u32 {
        line.find(key)
            .map(|i| line[i + key.len()..].trim_start().chars().take_while(char::is_ascii_digit).collect::<String>())
            .and_then(|d| d.parse().ok())
            .unwrap_or(0)
    };
    let (mut removed, mut undeleted, mut navmeshes) = (0, 0, 0);
    for line in log.lines() {
        if line.contains("Removing \"Identical to Master\" records done") {
            removed += number_after(line, "Removed Records:");
        } else if line.contains("Undeleting and Disabling References done") {
            undeleted += number_after(line, "Undeleted Records:");
        } else if line.contains("deleted NavMeshes") {
            navmeshes = navmeshes.max(number_after(line, "Plugin contains"));
        }
    }
    (removed, undeleted, navmeshes)
}

// --- The mod -------------------------------------------------------------------------------

/// Make [`MOD_NAME`] hold exactly `kept` (plugin, cleaned copy, hash), and record it.
fn fill_mod(layout: &Layout, kept: &[(String, PathBuf, String)], spec: Option<&Clean>) -> Result<()> {
    let folder = layout.mo2_mods().join(MOD_NAME);
    let staging = layout.mo2_mods().join(format!("{MOD_NAME}.new"));
    if staging.exists() {
        std::fs::remove_dir_all(&staging).at(&staging)?;
    }
    std::fs::create_dir_all(&staging).at(&staging)?;
    for (name, from, _) in kept {
        let to = staging.join(name);
        std::fs::copy(from, &to).at(&to)?;
    }
    let meta = staging.join("meta.ini");
    std::fs::write(
        &meta,
        "[General]\r\nmodid=0\r\nversion=\r\nnotes=\"Bethesda's plugins, cleaned by Sovngarde with SSEEdit on this PC.\"\r\n",
    )
    .at(&meta)?;
    if folder.exists() {
        std::fs::remove_dir_all(&folder).at(&folder)?;
    }
    std::fs::rename(&staging, &folder).at(&folder)?;
    let files = kept.iter().map(|(name, _, hash)| (name.clone(), hash.clone())).collect();
    write_state(layout, &State { spec: spec.cloned(), files })
}

fn write_state(layout: &Layout, state: &State) -> Result<()> {
    let path = layout.internal().join(STATE_FILE);
    std::fs::write(&path, serde_json::to_string_pretty(state)?).at(&path)
}

/// Whether the cleaning is what `clean` asks for, cheaply, for the list's status: the state file says the mod was
/// made for it and its files are there, or the list cleans nothing and there's no mod. [`apply`] checks the hashes.
pub fn is_current(layout: &Layout, clean: Option<&Clean>) -> bool {
    let folder = layout.mo2_mods().join(MOD_NAME);
    match clean {
        None => !folder.is_dir(),
        Some(clean) => read_state(layout).is_some_and(|state| {
            state_matches(&state, clean) && state.files.iter().all(|(name, _)| find_file(&folder, name).is_some())
        }),
    }
}

/// Take [`MOD_NAME`] out of `profile` and delete its folder (Sovngarde made every file in it).
fn remove_mod(layout: &Layout, profile: &Path) -> Result<()> {
    mo2::remove_mod_in(profile, MOD_NAME)?;
    let folder = layout.mo2_mods().join(MOD_NAME);
    if folder.is_dir() {
        std::fs::remove_dir_all(&folder).at(&folder)?;
    }
    let state = layout.internal().join(STATE_FILE);
    if state.exists() {
        std::fs::remove_file(&state).at(&state)?;
    }
    Ok(())
}

fn read_state(layout: &Layout) -> Option<State> {
    let text = std::fs::read_to_string(layout.internal().join(STATE_FILE)).ok()?;
    serde_json::from_str(&text).ok()
}

/// `dir/name`, matched without case.
fn find_file(dir: &Path, name: &str) -> Option<PathBuf> {
    let exact = dir.join(name);
    if exact.is_file() {
        return Some(exact);
    }
    std::fs::read_dir(dir)
        .ok()?
        .flatten()
        .find(|e| e.file_name().to_string_lossy().eq_ignore_ascii_case(name) && e.path().is_file())
        .map(|e| e.path())
}

#[cfg(test)]
mod tests;
