//! The curation lab: MO2's `Curation` profile, where a curator installs and sorts trial mods
//! before they go into the list. The process: docs/curation/README.md.
//!
//! | Function | What it does |
//! |---|---|
//! | [`install`] | Installs a file `curate get` downloaded as an MO2 mod, enabled in `Curation`, running its FOMOD installer with recorded choices. |
//! | [`fomod`] | Shows a downloaded file's FOMOD installer, and what a set of choices would install. |
//! | [`place`] | Moves a mod in `Curation`'s priority order, where the list will put it. |
//! | [`sort`] | Sorts `Curation`'s plugins with LOOT and the list's rules, through the separate `sovngarde-loot` program. |
//! | [`candidate`] | The release candidate: `Curation` and its trial mods, for the app's second Play button. |
//! | [`select_profile`] | Picks the profile MO2 opens when started by hand. |
//!
//! The `modlist` step owns `Default`; nothing here writes to it. MO2 must be closed: it
//! rewrites the profile files when it exits.

use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use serde::{Deserialize, Serialize};

use crate::constants::{
    LAB_PROFILE, LOOT_EXE, LOOT_MASTERLIST_URL, LOOT_PRELUDE_URL, SKSE_VERSION, TARGET_GAME_VERSION, USER_AGENT,
};
use crate::curate::{self, Flag, GetPlan, Transport, info_flag, warn_flag};
use crate::error::IoContext;
use crate::events::StepContext;
use crate::manifest::{self, FomodChoice, Install};
use crate::workspace::Layout;
use crate::{Error, Result, archive, fomod, launch, mo2, modlist, plugin, rootbuilder};

/// Marks the mod folders [`install`] made, so a re-install may replace them.
const LAB_NOTE: &str = "Curation trial";

pub fn profile(layout: &Layout) -> PathBuf {
    layout.mo2().join("profiles").join(LAB_PROFILE)
}

fn ensure_mo2_closed(layout: &Layout) -> Result<()> {
    if launch::mo2_running(layout) {
        return Err(Error::Precondition(
            "Close Mod Organizer 2 first: it rewrites the profile files when it exits, which would undo this.".into(),
        ));
    }
    Ok(())
}

/// Create `Curation` from `Default` (its files, not its saves) when it doesn't exist yet.
/// Returns true when it was created.
pub fn ensure_profile(layout: &Layout) -> Result<bool> {
    let lab = profile(layout);
    if lab.join("modlist.txt").is_file() {
        return Ok(false);
    }
    let default = layout.profile();
    if !default.join("modlist.txt").is_file() {
        return Err(Error::Precondition("MO2's Default profile isn't set up yet. Run Sovngarde's setup first.".into()));
    }
    std::fs::create_dir_all(lab.join("saves")).at(&lab)?;
    for entry in std::fs::read_dir(&default).at(&default)?.flatten() {
        let from = entry.path();
        if from.is_file() {
            let to = lab.join(entry.file_name());
            std::fs::copy(&from, &to).at(&to)?;
        }
    }
    Ok(true)
}

/// Make MO2 open the profile `name` next time it starts. Sovngarde's Play buttons pick their
/// own profile, so this only matters for MO2 started by hand.
pub fn select_profile(layout: &Layout, name: &str) -> Result<()> {
    ensure_mo2_closed(layout)?;
    mo2::select_profile(layout, name)
}

/// The release candidate: the `Curation` profile, which Sovngarde's "Play release candidate"
/// button starts.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Candidate {
    /// The enabled trial mods ([`install`] made them), highest MO2 priority first.
    pub trial: Vec<String>,
}

/// The release candidate, or `None` when there's no `Curation` profile.
pub fn candidate(layout: &Layout) -> Option<Candidate> {
    let lab = profile(layout);
    if !lab.join("modlist.txt").is_file() {
        return None;
    }
    let trial = mo2::read_modlist_in(&lab)
        .into_iter()
        .filter(|m| m.enabled && m.managed && is_lab_mod(&layout.mo2_mods().join(&m.name)))
        .map(|m| m.name)
        .collect();
    Some(Candidate { trial })
}

// --- Install -----------------------------------------------------------------------------

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LabInstall {
    pub mod_id: u64,
    pub file_id: u64,
    pub mod_name: String,
    pub version: String,
    /// Folder under `MO2/mods/`. It is enabled with the highest priority in `Curation`.
    pub folder: String,
    pub files: u64,
    pub plugins: Vec<PluginCheck>,
    /// BSA archives. Never extract them.
    pub archives: Vec<String>,
    /// INI files at the top of the mod. The game reads `<plugin>.ini` next to its plugin.
    pub inis: Vec<String>,
    /// The mod has a `Root/` folder for Root Builder.
    pub root_files: bool,
    /// `Curation` didn't exist and was copied from `Default`.
    pub profile_created: bool,
    /// The FOMOD choices it was installed with: the mod's `[[install.choices]]`.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub choices: Vec<FomodChoice>,
    pub flags: Vec<Flag>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PluginCheck {
    pub name: String,
    #[serde(flatten)]
    pub header: plugin::Header,
    /// Masters that neither the game nor an enabled mod of `Curation` has.
    pub missing_masters: Vec<String>,
}

/// Install file `file_id` of mod `mod_id`, already in MO2's downloads (`curate get`), as the MO2
/// mod `folder` (default: the Nexus mod name). Enables it on top of `Curation` (created from
/// `Default` when missing), adds its plugins, checks their headers and selects `Curation`. With
/// `choices`, it runs the archive's FOMOD installer with them, as the list's installer will.
pub fn install(
    ctx: &StepContext,
    t: &dyn Transport,
    layout: &Layout,
    mod_id: u64,
    file_id: u64,
    folder: Option<&str>,
    choices: Option<&[FomodChoice]>,
) -> Result<LabInstall> {
    ensure_mo2_closed(layout)?;
    let plan = curate::plan_get(t, layout, mod_id, file_id)?;
    if !plan.downloaded {
        return Err(Error::Precondition(format!(
            "File {file_id} isn't in MO2's downloads yet. Download it first with `curate get {mod_id} {file_id}`, after \
             the owner's yes."
        )));
    }
    let folder = folder.map(str::trim).unwrap_or(plan.mod_name.trim()).to_string();
    if !manifest::is_safe_name(&folder) {
        return Err(Error::Precondition(format!(
            "'{folder}' can't be a Windows folder name. Pick one with --name (MCP: name)."
        )));
    }
    if modlist::load_lock(layout).is_some_and(|l| l.mods.iter().any(|m| m.folder.eq_ignore_ascii_case(&folder))) {
        return Err(Error::Precondition(format!(
            "'{folder}' is a mod the list already installs. The lab doesn't replace list mods: change it through the \
             manifest."
        )));
    }
    let target = layout.mo2_mods().join(&folder);
    if target.exists() && !is_lab_mod(&target) {
        return Err(Error::Precondition(format!(
            "MO2 already has a mod folder '{folder}' that `curate install` didn't make. Pick another name with --name, \
             or remove that folder."
        )));
    }
    let profile_created = ensure_profile(layout)?;
    let lab = profile(layout);

    ctx.progress(None, format!("Extracting {}", plan.file.file_name));
    let staging = format!("lab-{mod_id}-{file_id}");
    let install = match choices {
        Some(choices) => Install::Fomod { choices: choices.to_vec() },
        None => Install::default(),
    };
    let files = modlist::unpack(layout, &plan.destination, &install, &facts(layout), &target, &folder, &staging)?;
    write_meta(&target, &plan)?;
    mark_download_installed(&plan.destination);
    mo2::enable_mod_in(&lab, &folder)?;

    let (mut plugins, mut archives, mut inis) = (Vec::new(), Vec::new(), Vec::new());
    for entry in std::fs::read_dir(&target).at(&target)?.flatten() {
        let path = entry.path();
        let name = entry.file_name().to_string_lossy().into_owned();
        if !path.is_file() {
            continue;
        } else if plugin::is_plugin(&path) {
            plugins.push(name);
        } else if has_ext(&path, "bsa") {
            archives.push(name);
        } else if has_ext(&path, "ini") && !name.eq_ignore_ascii_case("meta.ini") {
            inis.push(name);
        }
    }
    for list in [&mut plugins, &mut archives, &mut inis] {
        list.sort_by_key(|n| n.to_lowercase());
    }
    add_plugins(&lab, &plugins)?;

    let available = available_plugins(layout, &lab);
    let mut flags = Vec::new();
    let mut checks = Vec::new();
    for name in &plugins {
        let header = plugin::read_header(&target.join(name))?;
        let missing: Vec<String> = header.masters.iter().filter(|m| !contains(&available, m)).cloned().collect();
        for m in &missing {
            flags.push(warn_flag(format!(
                "{name} needs the master {m}, which neither the game nor an enabled mod in {LAB_PROFILE} has. Install \
                 that requirement first."
            )));
        }
        if header.version > 1.705 {
            flags.push(info_flag(format!(
                "{name} has a 1.71 header (Anniversary Edition Creation Kit): it needs BEES, which the list has."
            )));
        }
        if header.form_version < 44 {
            flags.push(info_flag(format!(
                "{name} has form version {}: the old Skyrim format. A reason to look closer in SSEEdit, not an error.",
                header.form_version
            )));
        }
        if header.light {
            flags.push(info_flag(format!("{name} is a light plugin: it takes no full load order slot.")));
        }
        checks.push(PluginCheck { name: name.clone(), header, missing_masters: missing });
    }
    let root_files = target.join(rootbuilder::ROOT_DIR).is_dir();
    if root_files {
        flags.push(info_flag(
            "Has a Root/ folder: Root Builder puts those files next to SkyrimSE.exe while the game runs.",
        ));
    }
    if !archives.is_empty() {
        flags.push(info_flag(format!("{} BSA archive(s): never extract them.", archives.len())));
    }
    for ini in &inis {
        flags.push(info_flag(format!("{ini}: read it, and note any setting the list should change.")));
    }
    if !plugins.is_empty() {
        flags.push(info_flag("Sort the load order next: `curate sort`."));
    }

    ctx.success(format!("Installed {folder} {} in the {LAB_PROFILE} profile ({files} files)", plan.file.version));
    Ok(LabInstall {
        mod_id,
        file_id,
        mod_name: plan.mod_name.clone(),
        version: plan.file.version.clone(),
        folder,
        files,
        plugins: checks,
        archives,
        inis,
        root_files,
        profile_created,
        choices: choices.map(<[FomodChoice]>::to_vec).unwrap_or_default(),
        flags,
    })
}

/// A downloaded file's FOMOD installer, gone through with a set of choices.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FomodPreview {
    pub mod_id: u64,
    pub file_id: u64,
    /// The archive's name in MO2's downloads.
    pub archive: String,
    pub installer: fomod::Run,
    /// The files the choices install, as paths in the mod folder. Empty while there are problems.
    pub installed: Vec<String>,
}

/// Read the FOMOD installer of a file `curate get` downloaded, and go through it with `choices`
/// (none: it lists every step, group and option, and which groups need a choice). Installs nothing and
/// needs no network: the archive is found through MO2's `.meta` file.
pub fn fomod(layout: &Layout, mod_id: u64, file_id: u64, choices: &[FomodChoice]) -> Result<FomodPreview> {
    let archive = curate::local_archive(layout, mod_id, file_id).ok_or_else(|| {
        Error::Precondition(format!(
            "File {file_id} of mod {mod_id} isn't in MO2's downloads. Download it first with \
             `curate get {mod_id} {file_id}`, after the owner's yes."
        ))
    })?;
    let staging = layout.downloads().join("_extract").join(format!("fomod-{mod_id}-{file_id}"));
    let _ = std::fs::remove_dir_all(&staging);
    archive::extract(&archive, &staging)?;
    let preview =
        modlist::fomod_run(&staging, choices, &facts(layout)).map_err(Error::Archive).and_then(|(root, run)| {
            let installed = if run.problems.is_empty() { fomod::file_list(&root, &run)? } else { Vec::new() };
            let name = archive.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
            Ok(FomodPreview { mod_id, file_id, archive: name, installer: run, installed })
        });
    let _ = std::fs::remove_dir_all(&staging);
    preview
}

/// What FOMOD conditions see in the lab: the game, SKSE, `Curation`'s enabled plugins, and its Data
/// folder (the Stock Game's and the enabled mods).
fn facts(layout: &Layout) -> fomod::Facts {
    let lab = profile(layout);
    let mut active_plugins = modlist::primary_plugins(layout);
    active_plugins.extend(
        read_lines(&lab.join("plugins.txt")).iter().filter_map(|l| l.trim().strip_prefix('*')).map(String::from),
    );
    let mut data_dirs = vec![layout.stock_game().join("Data")];
    data_dirs.extend(data_paths(layout, &lab));
    fomod::Facts {
        game_version: TARGET_GAME_VERSION.to_string(),
        script_extender: Some(SKSE_VERSION.into()),
        active_plugins,
        data_dirs,
    }
}

pub(crate) fn is_lab_mod(dir: &Path) -> bool {
    std::fs::read_to_string(dir.join("meta.ini")).is_ok_and(|m| m.contains(&format!("notes={LAB_NOTE}")))
}

/// MO2's `meta.ini` for the mod folder. No commas in values: QSettings would read a list.
fn write_meta(target: &Path, plan: &GetPlan) -> Result<()> {
    let archive = plan.destination.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let meta = format!(
        "[General]\r\ngameName=SkyrimSE\r\nmodid={mod_id}\r\nversion={version}\r\nnewestVersion={version}\r\n\
         installationFile={archive}\r\nrepository=Nexus\r\n\
         url=https://www.nexusmods.com/skyrimspecialedition/mods/{mod_id}\r\n\
         notes={LAB_NOTE}: file {file_id} (sovngarde curate install)\r\n\r\n\
         [installedFiles]\r\n1\\modid={mod_id}\r\n1\\fileid={file_id}\r\nsize=1\r\n",
        mod_id = plan.mod_id,
        file_id = plan.file.file_id,
        version = plan.file.version.replace(',', "."),
    );
    let path = target.join("meta.ini");
    std::fs::write(&path, meta).at(&path)
}

/// Mark the archive installed in its MO2 `.meta`, as MO2's own install does.
fn mark_download_installed(archive: &Path) {
    let mut path = archive.as_os_str().to_owned();
    path.push(".meta");
    let path = PathBuf::from(path);
    if let Ok(meta) = std::fs::read_to_string(&path)
        && meta.contains("installed=false")
    {
        let _ = std::fs::write(&path, meta.replacen("\ninstalled=false", "\ninstalled=true", 1));
    }
}

/// Enable `names` in the profile: added at the end of `plugins.txt` and `loadorder.txt` until
/// [`sort`] places them.
fn add_plugins(lab: &Path, names: &[String]) -> Result<()> {
    let path = lab.join("plugins.txt");
    let mut lines = read_lines(&path);
    for name in names {
        lines.retain(|l| !l.trim_start_matches('*').eq_ignore_ascii_case(name));
        lines.push(format!("*{name}"));
    }
    write_lines(&path, &lines)?;

    let path = lab.join("loadorder.txt");
    let mut lines = read_lines(&path);
    for name in names {
        if !lines.iter().any(|l| l.eq_ignore_ascii_case(name)) {
            lines.push(name.clone());
        }
    }
    write_lines(&path, &lines)
}

/// Plugins the game or an enabled mod of the profile provides.
fn available_plugins(layout: &Layout, lab: &Path) -> Vec<String> {
    let mut dirs = vec![layout.stock_game().join("Data")];
    dirs.extend(data_paths(layout, lab));
    dirs.iter()
        .flat_map(|d| std::fs::read_dir(d).into_iter().flatten().flatten())
        .filter(|e| plugin::is_plugin(&e.path()))
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .collect()
}

/// What MO2's virtual Data folder stacks on the game's own: Overwrite first, then the
/// enabled mods, highest priority first.
fn data_paths(layout: &Layout, lab: &Path) -> Vec<PathBuf> {
    let mut paths = vec![layout.mo2().join("overwrite")];
    paths.extend(
        mo2::read_modlist_in(lab)
            .into_iter()
            .filter(|m| m.enabled && m.managed)
            .map(|m| layout.mo2_mods().join(m.name)),
    );
    paths.retain(|p| p.is_dir());
    paths
}

// --- Place -------------------------------------------------------------------------------

/// Where a mod sits in `Curation` after [`place`].
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Placed {
    pub name: String,
    /// Its section (MO2 separator). `None`: under every separator.
    pub section: Option<String>,
    /// The next mod with a lower priority: this one wins its file conflicts.
    pub after: Option<String>,
    /// The next mod with a higher priority: it wins this one's file conflicts.
    pub before: Option<String>,
}

/// Move the mod `name` in `Curation`'s priority order, as the list will place it. MO2 must be
/// closed.
pub fn place(layout: &Layout, name: &str, to: &mo2::Place) -> Result<Placed> {
    ensure_mo2_closed(layout)?;
    let lab = profile(layout);
    if !lab.join("modlist.txt").is_file() {
        return Err(Error::Precondition(format!(
            "There's no {LAB_PROFILE} profile yet. Install a trial mod with `curate install` first."
        )));
    }
    mo2::move_mod_in(&lab, name, to)?;
    let mods = mo2::read_modlist_in(&lab);
    let sections = mo2::section_of_each(&mods);
    let i = mods.iter().position(|m| m.name.eq_ignore_ascii_case(name)).unwrap_or_default();
    let is_mod = |m: &&mo2::ModEntry| m.managed && !m.separator;
    Ok(Placed {
        name: mods[i].name.clone(),
        section: sections[i].clone(),
        after: mods[i + 1..].iter().find(is_mod).map(|m| m.name.clone()),
        before: mods[..i].iter().rev().find(is_mod).map(|m| m.name.clone()),
    })
}

// --- Sort --------------------------------------------------------------------------------

/// The list's own LOOT rules, in the list's source folder (next to `modlist.toml`).
pub const USERLIST: &str = "loot/userlist.yaml";

/// LOOT's masterlist groups for Bethesda's own plugins.
const OFFICIAL_GROUPS: [&str; 2] = ["Main Plugins", "Creation Club"];

/// A LOOT note.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LootNote {
    /// `info`, `warn` or `error`.
    pub level: String,
    /// `message` (from the masterlist), `dirty`, `master`, `requirement` or `incompatibility`.
    #[serde(default)]
    pub kind: String,
    pub text: String,
    /// Game-folder files (`../`) the message checks that a mod's `Root/` folder has, as `<file> (<mod>)`.
    /// Root Builder copies them there only while the game runs, so LOOT doesn't see them and the message
    /// may be wrong.
    #[serde(default, rename = "rootFiles", skip_serializing_if = "Vec::is_empty")]
    pub root_files: Vec<String>,
}

/// LOOT's notes on one active plugin, and its masterlist group when not `default`.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LootPlugin {
    pub name: String,
    pub group: Option<String>,
    pub notes: Vec<LootNote>,
}

/// One of the list's LOOT rules (`modlist/loot/userlist.yaml`) on an installed plugin.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UserRule {
    pub plugin: String,
    /// `after`, `requirement`, `incompatibility` or `group`.
    pub kind: String,
    /// The other plugin, or the group.
    pub target: String,
    /// Why the rule exists (its `detail`).
    pub reason: String,
    /// The other plugin is installed (always true for a group).
    pub installed: bool,
}

/// What `sovngarde-loot` prints.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
struct LootReport {
    order: Vec<String>,
    active: Vec<String>,
    general: Vec<LootNote>,
    plugins: Vec<LootPlugin>,
    #[serde(default = "yes")]
    stable: bool,
    #[serde(default)]
    moved_again: Vec<String>,
    #[serde(default)]
    user_rules: Vec<UserRule>,
}

fn yes() -> bool {
    true
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LabSort {
    /// The active plugins after the base game and Creation Club, in their new order.
    pub order: Vec<String>,
    /// The order differs from the one before.
    pub changed: bool,
    /// Installed plugins the profile leaves off.
    pub inactive: Vec<String>,
    pub general: Vec<LootNote>,
    /// LOOT's notes on the active plugins, except the dirty notes on Bethesda's own.
    pub plugins: Vec<LootPlugin>,
    /// Bethesda's own plugins (base game, Creation Club) that LOOT finds dirty. Cleaning them
    /// is a decision for the whole list, not for one mod.
    pub official_dirty: Vec<String>,
    /// Where LOOT's masterlist came from.
    pub masterlist: String,
    /// The list's LOOT rules file, when there is one.
    pub userlist: Option<String>,
    /// Its rules on the installed plugins.
    pub user_rules: Vec<UserRule>,
    /// A second sort, from the new order, changes nothing.
    pub stable: bool,
    /// The plugins a second sort moves.
    pub moved_again: Vec<String>,
}

/// Sort `Curation`'s plugins with LOOT and write its load order. Downloads LOOT's
/// masterlist first (an older copy is used, with a warning, when that fails). `list` is the
/// list's source folder (`modlist/`): its [`USERLIST`] holds the list's own rules. LOOT sorts
/// twice, and the second sort must change nothing.
pub fn sort(ctx: &StepContext, layout: &Layout, list: &Path) -> Result<LabSort> {
    ensure_mo2_closed(layout)?;
    let lab = profile(layout);
    if !lab.join("modlist.txt").is_file() {
        return Err(Error::Precondition(format!(
            "There's no {LAB_PROFILE} profile yet. Install a trial mod with `curate install` first."
        )));
    }
    let exe = loot_exe()?;
    let (masterlist, prelude, source) = loot_metadata(ctx, layout)?;
    let userlist = list.join("loot").join("userlist.yaml");
    let userlist = if userlist.is_file() {
        Some(userlist)
    } else {
        if !list.join("modlist.toml").is_file() {
            ctx.warn(format!(
                "No list at {} (no modlist.toml): sorted without the list's LOOT rules. Run from the repository, or \n                 pass the list's folder.",
                list.display()
            ));
        }
        None
    };
    let request = serde_json::json!({
        "gamePath": layout.stock_game(),
        "localPath": lab,
        "dataPaths": data_paths(layout, &lab),
        "masterlist": masterlist,
        "prelude": prelude,
        "userlist": userlist,
    });
    ctx.progress(None, "Sorting with LOOT");
    let report = run_loot(&exe, &request)?;

    let primary = modlist::primary_plugins(layout);
    let extras = modlist::creation_club_extras(layout);
    // The list keeps all Anniversary content, so its plugins stay on whatever the profile said.
    let mut active = report.active.clone();
    active.extend(extras.iter().filter(|p| !contains(&report.active, p)).cloned());
    let sorted = players_order(&report.order, &primary, &extras);
    let before: Vec<String> = mo2::read_plugins_in(&lab).into_iter().filter(|p| p.enabled).map(|p| p.name).collect();
    write_load_order(&lab, &primary, &sorted, &active)?;
    let order: Vec<String> =
        sorted.iter().filter(|p| contains(&active, p) && !contains(&primary, p)).cloned().collect();
    let changed = before != order;
    let inactive = sorted.iter().filter(|p| !contains(&active, p)).cloned().collect();
    let (official_dirty, plugins) = split_official_dirty(report.plugins);
    if !report.stable {
        ctx.warn(format!(
            "A second sort moves {}: LOOT's rules don't settle on one order. Find the rule that pulls them both ways.",
            report.moved_again.join(", ")
        ));
    }
    for rule in report.user_rules.iter().filter(|r| !r.installed) {
        ctx.warn(format!(
            "The list's LOOT rule on {} names {}, which isn't installed. Drop it if that mod left the list.",
            rule.plugin, rule.target
        ));
    }
    ctx.success(format!(
        "Sorted {} plugins with LOOT{}",
        report.order.len(),
        if changed { "" } else { " (no change)" }
    ));
    Ok(LabSort {
        order,
        changed,
        inactive,
        general: report.general,
        plugins,
        official_dirty,
        masterlist: source,
        userlist: userlist.map(|p| p.display().to_string()),
        user_rules: report.user_rules,
        stable: report.stable,
        moved_again: report.moved_again,
    })
}

/// LOOT's order as players get it: the plugins the game loads by itself, then the other Anniversary
/// plugins by name, then the rest in LOOT's order. The `modlist` step writes the Anniversary plugins
/// that way (`modlist::write_load_order`), so the lab tests the same order.
fn players_order(loot: &[String], primary: &[String], extras: &[String]) -> Vec<String> {
    let mut order: Vec<String> = loot.iter().filter(|p| contains(primary, p)).cloned().collect();
    order.extend(extras.iter().filter(|p| contains(loot, p)).cloned());
    order.extend(loot.iter().filter(|p| !contains(primary, p) && !contains(extras, p)).cloned());
    order
}

/// Bethesda's own plugins that LOOT finds dirty, and the plugins' other notes.
fn split_official_dirty(plugins: Vec<LootPlugin>) -> (Vec<String>, Vec<LootPlugin>) {
    let mut dirty = Vec::new();
    let mut rest = Vec::new();
    for mut p in plugins {
        if p.group.as_deref().is_some_and(|g| OFFICIAL_GROUPS.contains(&g)) && p.notes.iter().any(|n| n.kind == "dirty")
        {
            dirty.push(p.name.clone());
            p.notes.retain(|n| n.kind != "dirty");
        }
        if !p.notes.is_empty() {
            rest.push(p);
        }
    }
    (dirty, rest)
}

/// `sovngarde-loot.exe` next to this program (where cargo builds it), or on the PATH.
fn loot_exe() -> Result<PathBuf> {
    let beside = std::env::current_exe().ok().and_then(|e| e.parent().map(|d| d.join(LOOT_EXE)));
    let on_path = std::env::var_os("PATH")
        .into_iter()
        .flat_map(|p| std::env::split_paths(&p).collect::<Vec<_>>())
        .map(|d| d.join(LOOT_EXE));
    beside.into_iter().chain(on_path).find(|p| p.is_file()).ok_or_else(|| {
        Error::Precondition(format!(
            "{LOOT_EXE} isn't built. LOOT's library is GPL, so it's a separate program: build it with `cargo build -p \
             sovngarde-loot`. It lands next to the sovngarde CLI."
        ))
    })
}

fn loot_metadata(ctx: &StepContext, layout: &Layout) -> Result<(PathBuf, PathBuf, String)> {
    let dir = layout.internal().join("loot");
    std::fs::create_dir_all(&dir).at(&dir)?;
    let mut fresh = true;
    let mut paths = Vec::new();
    for (url, name) in [(LOOT_MASTERLIST_URL, "masterlist.yaml"), (LOOT_PRELUDE_URL, "prelude.yaml")] {
        let path = dir.join(name);
        match fetch_text(url) {
            Ok(text) => std::fs::write(&path, text).at(&path)?,
            Err(e) if path.is_file() => {
                fresh = false;
                ctx.warn(format!("Couldn't update LOOT's {name} ({e}): using the copy downloaded before"));
            }
            Err(e) => return Err(Error::Other(format!("Couldn't download LOOT's {name}: {e}"))),
        }
        paths.push(path);
    }
    let source = if fresh {
        format!("{LOOT_MASTERLIST_URL}, downloaded now")
    } else {
        "a copy downloaded before (the update failed)".to_string()
    };
    Ok((paths[0].clone(), paths[1].clone(), source))
}

fn fetch_text(url: &str) -> Result<String> {
    let mut response = ureq::get(url).header("User-Agent", USER_AGENT).call()?;
    Ok(response.body_mut().with_config().limit(64 << 20).read_to_string()?)
}

fn run_loot(exe: &Path, request: &serde_json::Value) -> Result<LootReport> {
    let mut command = Command::new(exe);
    command.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        command.creation_flags(CREATE_NO_WINDOW);
    }
    let fail = |e: std::io::Error| Error::Other(format!("Couldn't run {}: {e}", exe.display()));
    let mut child = command.spawn().map_err(fail)?;
    if let Some(mut stdin) = child.stdin.take() {
        stdin.write_all(request.to_string().as_bytes()).map_err(fail)?;
    }
    let out = child.wait_with_output().map_err(fail)?;
    if !out.status.success() {
        return Err(Error::Other(format!("LOOT couldn't sort: {}", String::from_utf8_lossy(&out.stderr).trim())));
    }
    Ok(serde_json::from_slice(&out.stdout)?)
}

/// `plugins.txt` lists the plugins the game doesn't load by itself, in order, `*` for active;
/// `loadorder.txt` lists every plugin in order.
fn write_load_order(lab: &Path, primary: &[String], order: &[String], active: &[String]) -> Result<()> {
    let mut lines = vec![mo2::PROFILE_HEADER.to_string()];
    for name in order.iter().filter(|n| !contains(primary, n)) {
        lines.push(if contains(active, name) { format!("*{name}") } else { name.clone() });
    }
    write_lines(&lab.join("plugins.txt"), &lines)?;
    let mut all = vec![mo2::PROFILE_HEADER.to_string()];
    all.extend(order.iter().cloned());
    write_lines(&lab.join("loadorder.txt"), &all)
}

// --- Helpers -----------------------------------------------------------------------------

fn contains(list: &[String], name: &str) -> bool {
    list.iter().any(|p| p.eq_ignore_ascii_case(name))
}

fn has_ext(path: &Path, ext: &str) -> bool {
    path.extension().is_some_and(|e| e.eq_ignore_ascii_case(ext))
}

fn read_lines(path: &Path) -> Vec<String> {
    let raw = std::fs::read_to_string(path).unwrap_or_else(|_| mo2::PROFILE_HEADER.to_string());
    raw.lines().map(str::trim_end).filter(|l| !l.is_empty()).map(String::from).collect()
}

fn write_lines(path: &Path, lines: &[String]) -> Result<()> {
    std::fs::write(path, lines.join("\r\n") + "\r\n").at(path)
}

#[cfg(test)]
mod tests;
