//! The list's settings ([`ListOption`]): INI values the list makes, each option with a few choices the player can
//! switch between in Game options. Sovngarde picks a choice by itself (the option's default, or the one for the
//! graphics preset in use) and writes the choices each time it starts the game, for the profile it starts:
//!
//! | File | Where Sovngarde writes it |
//! |---|---|
//! | A profile INI (`Skyrim.ini`, `SkyrimPrefs.ini`, `SkyrimCustom.ini`) | The profile's own file, backed up first. A missing one is left for the `ini` step. |
//! | A file under Data (`SKSE/Plugins/GrassControl.ini`) | The MO2 mod [`LIST_MOD`]: the copy the other mods provide (or the Stock Game's), with the choices set. |
//! | A `.json` file under Data | The same, but only when a mod has the file. `section` is the path to the object, with `/`. |
//! | Community Shaders' `SettingsUser.json` | The player's own settings: the preset pack to use, once ([`graphics::use_pack`]). |
//!
//! - [`LIST_MOD`] sits above the list's mods, so its files win. The `modlist` step puts it on top after it orders
//!   the list. Play only adds it on top when the profile doesn't have it, so a mod placed above it on purpose (the
//!   in-world test's) stays there.
//! - A mod that saves its INI in place (NGIO fills in its missing settings) saves into [`LIST_MOD`]'s copy. The next
//!   Play builds the file again from the other mods' copy.
//! - MO2's Overwrite wins over every mod, [`LIST_MOD`] too. A copy of the same file there (a start before the list
//!   mod existed left it) would make the choices do nothing, so [`apply`] moves it to `Backups/overwrite/`.
//! - An option with one choice is a setting the list always makes: Game options don't show it and updates don't
//!   name it ([`ListOption::shown`]).
//! - `Default` gets the installed list's options (the lockfile). Other profiles (the curation lab, the in-world
//!   test) get the list the app offers: the release candidate.
//! - An update that adds or changes an option records it in the lockfile (`optionsUnseen`) until the player opens
//!   Game options, which show it as new.
//! - An option can also turn the list's optional mods on and off: each choice names the mods it turns on
//!   (`mods`). The list installs every optional mod, so a switch downloads nothing: [`apply`] enables the mods of
//!   the choice in use and disables the option's other mods, and makes their plugins active or not. A plugin
//!   another enabled mod (or the Stock Game) also has stays active. Only mods the profile lists are touched.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::time::Duration;

use serde::Serialize;
use serde_json::{Value, json};

use crate::constants::MO2_PROFILE;
use crate::error::IoContext;
use crate::ini::IniDocument;
use crate::manifest::{IniValue, ListOption, Manifest, OptionChoice};
use crate::mo2::{self, PROFILE_INIS};
use crate::settings::{GraphicsPreset, Settings};
use crate::workspace::Layout;
use crate::{Error, Result, graphics, launch, listfeed, modlist, tweaks};

/// The MO2 mod that holds the list's settings files.
pub const LIST_MOD: &str = "Sovngarde List Settings";
/// `notes` in [`LIST_MOD`]'s meta.ini.
const LIST_MOD_NOTE: &str = "Sovngarde list settings: rewritten each time Sovngarde starts the game. Change them in \
                             Sovngarde (Game options).";
const MO2_CLOSE_TIMEOUT: Duration = Duration::from_secs(15);

/// An option as Game options show it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OptionState {
    pub id: String,
    pub name: String,
    pub why: String,
    /// The automatic choice: `default`, unless `presets` names another one for the graphics preset in use.
    pub default: String,
    pub presets: BTreeMap<String, String>,
    pub choices: Vec<ChoiceState>,
    /// The player's choice. `None`: Auto.
    pub chosen: Option<String>,
    /// The last update added or changed it, and the player hasn't opened Game options since.
    pub unseen: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ChoiceState {
    pub id: String,
    pub name: String,
}

/// An option named in an update's summary.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OptionName {
    pub id: String,
    pub name: String,
}

/// What [`apply`] did.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Applied {
    pub profile: String,
    /// The choice each option got, by option id.
    pub choices: BTreeMap<String, String>,
    /// Files written or removed, relative to the MO2 folder. Empty when everything already matched.
    pub written: Vec<String>,
    /// Profile INIs the options name that the profile doesn't have yet. The `ini` step makes them.
    pub missing: Vec<String>,
    /// JSON files the options set that no mod of the profile has: nothing to change.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub absent: Vec<String>,
    /// Copies in MO2's Overwrite that hid the list's Data files (relative to the MO2 folder; in `written` too). They
    /// went to `overwrite_backup`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub moved_from_overwrite: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub overwrite_backup: Option<PathBuf>,
    /// Optional mods (MO2 folders) this run enabled, and the ones it disabled.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub enabled_mods: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub disabled_mods: Vec<String>,
    /// Mod Organizer 2 was open and closed first.
    pub closed_mo2: bool,
}

/// The options Play writes for `profile`: the installed list's for `Default`, the offered list's for the others.
pub fn for_profile(layout: &Layout, profile: &str) -> Vec<ListOption> {
    if profile == MO2_PROFILE {
        modlist::load_lock(layout).map(|lock| lock.options).unwrap_or_default()
    } else {
        listfeed::current().map(|m| m.options).unwrap_or_default()
    }
}

/// The MO2 folder of each list mod, by id, for `profile`: the installed list's for `Default`, the offered list's for
/// the others (as [`for_profile`]).
pub fn mod_folders(layout: &Layout, profile: &str) -> BTreeMap<String, String> {
    if profile == MO2_PROFILE {
        modlist::load_lock(layout).map(|l| l.mods.into_iter().map(|m| (m.id, m.folder)).collect()).unwrap_or_default()
    } else {
        listfeed::current().map(|m| m.mods.into_iter().map(|m| (m.id, m.name)).collect()).unwrap_or_default()
    }
}

/// The player's choice for `option`, when it is one of its choices.
pub fn chosen<'a>(option: &ListOption, settings: &'a Settings) -> Option<&'a str> {
    settings.list_options.get(&option.id).map(String::as_str).filter(|id| option.choice(id).is_some())
}

/// The choice Sovngarde writes: the player's, or the automatic one for `preset`.
pub fn resolve<'a>(option: &'a ListOption, settings: &Settings, preset: GraphicsPreset) -> &'a OptionChoice {
    chosen(option, settings)
        .and_then(|id| option.choice(id))
        .unwrap_or_else(|| option.auto_choice(&preset_name(preset)))
}

fn preset_name(preset: GraphicsPreset) -> String {
    format!("{:?}", preset.concrete())
}

/// What Game options show: the installed list's options, or before a list is installed, the offered list's (the
/// player can pick before the `modlist` step). Options with one choice aren't shown.
pub fn states(layout: &Layout, settings: &Settings, offered: Option<&Manifest>) -> Vec<OptionState> {
    let lock = modlist::load_lock(layout).filter(|lock| !lock.version.is_empty());
    let (options, unseen) = match lock {
        Some(lock) => (lock.options, lock.options_unseen),
        None => (offered.map(|m| m.options.clone()).unwrap_or_default(), Vec::new()),
    };
    options
        .iter()
        .filter(|o| o.shown())
        .map(|o| OptionState {
            id: o.id.clone(),
            name: o.name.clone(),
            why: o.why.clone(),
            default: o.default.clone(),
            presets: o.presets.clone(),
            choices: o.choices.iter().map(|c| ChoiceState { id: c.id.clone(), name: c.name.clone() }).collect(),
            chosen: chosen(o, settings).map(str::to_string),
            unseen: unseen.contains(&o.id),
        })
        .collect()
}

/// The options an update to `offered` adds, and the ones it changes (what they write, not their wording). Only
/// options the player can pick in.
pub fn update_changes(installed: &[ListOption], offered: &[ListOption]) -> (Vec<OptionName>, Vec<OptionName>) {
    let name = |o: &ListOption| OptionName { id: o.id.clone(), name: o.name.clone() };
    let shown = || offered.iter().filter(|o| o.shown());
    let added = shown().filter(|o| !installed.iter().any(|i| i.id == o.id)).map(name).collect();
    let changed = shown().filter(|o| installed.iter().any(|i| i.id == o.id && !i.same_effect(o))).map(name).collect();
    (added, changed)
}

/// The player opened Game options: no option is new any more. Returns true when something changed.
pub fn mark_seen(layout: &Layout) -> Result<bool> {
    match modlist::load_lock(layout) {
        Some(mut lock) if !lock.options_unseen.is_empty() => {
            lock.options_unseen.clear();
            modlist::save_lock(layout, &lock)?;
            Ok(true)
        }
        _ => Ok(false),
    }
}

/// Write `options` for `profile`, with the player's choices from `settings` and the automatic ones for `preset`.
pub fn apply(
    layout: &Layout,
    profile: &str,
    options: &[ListOption],
    settings: &Settings,
    preset: GraphicsPreset,
) -> Result<Applied> {
    let dir = layout.mo2().join("profiles").join(profile);
    if !dir.join("modlist.txt").is_file() {
        return Err(Error::Precondition(format!("MO2 has no profile named '{profile}'.")));
    }
    let mo2_dir = layout.mo2();
    let rel = |path: &Path| path.strip_prefix(&mo2_dir).unwrap_or(path).to_string_lossy().replace('\\', "/");

    // The values to write, by file.
    let mut choices = BTreeMap::new();
    let mut profile_values: BTreeMap<&'static str, Vec<&IniValue>> = BTreeMap::new();
    let mut data_values: BTreeMap<String, (String, Vec<&IniValue>)> = BTreeMap::new();
    let mut packs: Vec<&str> = Vec::new();
    for option in options {
        let choice = resolve(option, settings, preset);
        choices.insert(option.id.clone(), choice.id.clone());
        for value in &choice.ini {
            if value.file.eq_ignore_ascii_case(graphics::CS_SETTINGS) {
                packs.push(&value.value);
                continue;
            }
            match PROFILE_INIS.iter().find(|f| f.eq_ignore_ascii_case(&value.file)) {
                Some(file) => profile_values.entry(file).or_default().push(value),
                None => data_values
                    .entry(value.file.to_lowercase())
                    .or_insert_with(|| (value.file.clone(), Vec::new()))
                    .1
                    .push(value),
            }
        }
    }

    // Profile INIs: only the keys the options set.
    let mut profile_docs = Vec::new();
    let mut missing = Vec::new();
    for (file, values) in &profile_values {
        let path = dir.join(file);
        if !path.is_file() {
            missing.push((*file).to_string());
            continue;
        }
        let mut doc = IniDocument::load(&path)?;
        let mut changed = false;
        for v in values {
            if doc.get(&v.section, &v.key) != Some(v.value.as_str()) {
                doc.set(&v.section, &v.key, &v.value);
                changed = true;
            }
        }
        if changed {
            profile_docs.push((path, doc));
        }
    }

    // Optional mods: the choice in use turns its mods on, and the option's other mods off.
    let folders = mod_folders(layout, profile);
    let (mut want_on, mut want_off) = (Vec::new(), Vec::new());
    for option in options {
        let choice = resolve(option, settings, preset);
        for id in option.mods() {
            if let Some(folder) = folders.get(id) {
                if choice.mods.iter().any(|m| m == id) { &mut want_on } else { &mut want_off }.push(folder.clone());
            }
        }
    }
    let wanted = |name: &str, list: &[String]| list.iter().any(|f| f.eq_ignore_ascii_case(name));
    let before = mo2::read_modlist_in(&dir);
    let modlist: Vec<mo2::ModEntry> = before
        .iter()
        .cloned()
        .map(|mut m| {
            if m.managed && !m.separator {
                if wanted(&m.name, &want_on) {
                    m.enabled = true;
                } else if wanted(&m.name, &want_off) {
                    m.enabled = false;
                }
            }
            m
        })
        .collect();
    let toggled: Vec<(String, bool)> = before
        .iter()
        .zip(&modlist)
        .filter(|(a, b)| a.enabled != b.enabled)
        .map(|(_, b)| (b.name.clone(), b.enabled))
        .collect();
    // Their plugins: active while an enabled mod (or the Stock Game) has them.
    let enabled_dirs: Vec<PathBuf> = modlist
        .iter()
        .filter(|m| m.enabled && m.managed && !m.separator)
        .map(|m| layout.mo2_mods().join(&m.name))
        .chain([layout.stock_game().join("Data")])
        .collect();
    let plugins_now = mo2::read_plugins_in(&dir);
    let mut plugin_changes: Vec<(String, bool)> = Vec::new();
    for m in modlist.iter().filter(|m| wanted(&m.name, &want_on) || wanted(&m.name, &want_off)) {
        for plugin in top_plugins(&layout.mo2_mods().join(&m.name)) {
            let active = enabled_dirs.iter().any(|d| d.join(&plugin).is_file());
            let listed = plugins_now.iter().find(|p| p.name.eq_ignore_ascii_case(&plugin));
            if listed.is_some_and(|p| p.enabled != active)
                && !plugin_changes.iter().any(|(p, _)| p.eq_ignore_ascii_case(&plugin))
            {
                plugin_changes.push((plugin, active));
            }
        }
    }

    // Data files: the copy the profile's other mods provide (or the Stock Game's), with the choices set.
    let mod_dir = layout.mo2_mods().join(LIST_MOD);
    let mut files: Vec<(PathBuf, String)> = Vec::new();
    let mut absent = Vec::new();
    for (path, values) in data_values.values() {
        let base = modlist
            .iter()
            .filter(|m| m.enabled && m.managed && !m.separator && !m.name.eq_ignore_ascii_case(LIST_MOD))
            .map(|m| layout.mo2_mods().join(&m.name).join(path))
            .find(|p| p.is_file())
            .or_else(|| Some(layout.stock_game().join("Data").join(path)).filter(|p| p.is_file()));
        if path.to_lowercase().ends_with(".json") {
            match base {
                Some(base) => files.push((mod_dir.join(path), json_with(&base, values)?)),
                None => absent.push(path.clone()),
            }
            continue;
        }
        let mut doc = match base {
            Some(base) => IniDocument::load(&base)?,
            None => IniDocument::default(),
        };
        for v in values {
            doc.set(&v.section, &v.key, &v.value);
        }
        files.push((mod_dir.join(path), doc.to_string()));
    }
    // A copy of the same file in MO2's Overwrite wins over every mod, ours too: it goes to the backups.
    let overwrite = layout.mo2().join("overwrite");
    let shadowing: Vec<(&str, PathBuf)> = data_values
        .values()
        .filter(|(path, _)| !absent.contains(path))
        .map(|(path, _)| (path.as_str(), overwrite.join(path)))
        .filter(|(_, p)| p.is_file())
        .collect();
    let needs_mod = !files.is_empty();
    let keep: BTreeSet<PathBuf> = files.iter().map(|(p, _)| normalized(p)).collect();
    let stale: Vec<PathBuf> = if needs_mod {
        files_in(&mod_dir).into_iter().filter(|p| !keep.contains(&normalized(p)) && !is_meta(&mod_dir, p)).collect()
    } else {
        Vec::new()
    };
    let changed_files: Vec<(PathBuf, String)> =
        files.into_iter().filter(|(p, text)| std::fs::read_to_string(p).ok().as_deref() != Some(text)).collect();
    // The preset pack of Community Shaders goes into the player's settings.
    let mut pack_files = Vec::new();
    for pack in packs {
        pack_files.extend(graphics::pack_files(layout, &enabled_dirs, pack)?);
    }
    let meta = mod_dir.join("meta.ini");
    let write_meta = needs_mod && !meta.is_file();
    let listed = modlist.iter().find(|m| m.name.eq_ignore_ascii_case(LIST_MOD));
    let enable = needs_mod && !listed.is_some_and(|m| m.enabled);
    // No file to write: the mod goes, when it is ours.
    let ours_or_gone = !mod_dir.is_dir() || is_ours(&meta);
    let remove = !needs_mod && ours_or_gone && (listed.is_some() || mod_dir.is_dir());

    let changes = !profile_docs.is_empty()
        || !changed_files.is_empty()
        || !pack_files.is_empty()
        || !shadowing.is_empty()
        || !stale.is_empty()
        || write_meta
        || enable
        || remove
        || !toggled.is_empty()
        || !plugin_changes.is_empty();
    let mut closed_mo2 = false;
    if changes && launch::mo2_running(layout) {
        launch::close_mo2(layout, MO2_CLOSE_TIMEOUT);
        if launch::mo2_running(layout) {
            return Err(Error::Precondition(
                "Mod Organizer 2 is open and didn't close. Close it and start the game again: Sovngarde writes the \
                 list's settings first."
                    .into(),
            ));
        }
        closed_mo2 = true;
    }

    let mut written = Vec::new();
    if !toggled.is_empty() {
        mo2::set_mods_enabled_in(&dir, &toggled)?;
        written.push(rel(&dir.join("modlist.txt")));
    }
    if !plugin_changes.is_empty() {
        mo2::set_plugins_active_in(&dir, &plugin_changes)?;
        written.push(rel(&dir.join("plugins.txt")));
    }
    let enabled_mods = toggled.iter().filter(|(_, on)| *on).map(|(n, _)| n.clone()).collect();
    let disabled_mods = toggled.iter().filter(|(_, on)| !*on).map(|(n, _)| n.clone()).collect();
    if !profile_docs.is_empty() {
        tweaks::backup_inis_in(layout, &dir)?;
        for (path, doc) in &profile_docs {
            doc.save(path)?;
            written.push(rel(path));
        }
    }
    if write_meta {
        std::fs::create_dir_all(&mod_dir).at(&mod_dir)?;
        let text = format!(
            "[General]\r\nmodid=0\r\nversion=\r\nnewestVersion=\r\ncategory=\r\ninstallationFile=\r\nnotes={LIST_MOD_NOTE}\r\n"
        );
        std::fs::write(&meta, text).at(&meta)?;
        written.push(rel(&meta));
    }
    for (path, text) in changed_files.iter().chain(&pack_files) {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).at(parent)?;
        }
        std::fs::write(path, text).at(path)?;
        written.push(rel(path));
    }
    for path in &stale {
        std::fs::remove_file(path).at(path)?;
        written.push(rel(path));
    }
    let mut moved_from_overwrite = Vec::new();
    let mut overwrite_backup = None;
    if !shadowing.is_empty() {
        let stamp = chrono::Local::now().format("%Y-%m-%d_%H-%M-%S%.3f").to_string();
        let backup = layout.backups().join("overwrite").join(stamp);
        for (path, from) in &shadowing {
            let to = backup.join(path);
            if let Some(parent) = to.parent() {
                std::fs::create_dir_all(parent).at(parent)?;
            }
            std::fs::rename(from, &to).at(from)?;
            written.push(rel(from));
            moved_from_overwrite.push(rel(from));
        }
        overwrite_backup = Some(backup);
    }
    if enable {
        if listed.is_some() {
            mo2::ensure_enabled_at_bottom(&dir, LIST_MOD)?;
        } else {
            mo2::enable_at_top(&dir, LIST_MOD)?;
        }
        written.push(rel(&dir.join("modlist.txt")));
    }
    if remove {
        if listed.is_some() {
            mo2::remove_mod_in(&dir, LIST_MOD)?;
            written.push(rel(&dir.join("modlist.txt")));
        }
        if mod_dir.is_dir() {
            std::fs::remove_dir_all(&mod_dir).at(&mod_dir)?;
            written.push(rel(&mod_dir));
        }
    }
    let mut seen = BTreeSet::new();
    written.retain(|w| seen.insert(w.clone()));
    Ok(Applied {
        profile: profile.to_string(),
        choices,
        written,
        missing,
        absent,
        moved_from_overwrite,
        overwrite_backup,
        enabled_mods,
        disabled_mods,
        closed_mo2,
    })
}

/// The JSON file `base` with `values` set. A value that reads as JSON (a number, `true`) is written as one.
fn json_with(base: &Path, values: &[&IniValue]) -> Result<String> {
    let text = std::fs::read_to_string(base).at(base)?;
    let mut root: Value = serde_json::from_str(text.trim_start_matches('\u{feff}'))?;
    for v in values {
        let mut at = &mut root;
        for step in v.section.split('/').chain([v.key.as_str()]) {
            if !at.is_object() {
                return Err(Error::Other(format!("{}: {} isn't an object there", base.display(), v.section)));
            }
            at = &mut at[step];
            if at.is_null() && step != v.key {
                *at = json!({});
            }
        }
        *at = serde_json::from_str(&v.value).unwrap_or_else(|_| json!(v.value));
    }
    Ok(serde_json::to_string_pretty(&root)? + "\n")
}

/// The plugins at the top of a mod folder.
fn top_plugins(dir: &Path) -> Vec<String> {
    std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .filter(|e| e.path().is_file() && crate::plugin::is_plugin(&e.path()))
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .collect()
}

/// Put [`LIST_MOD`] above every mod of `profile`, when the profile has it. The `modlist` step calls this after it
/// orders the list, which puts each list mod on top.
pub fn raise(layout: &Layout, profile: &str) -> Result<()> {
    let dir = layout.mo2().join("profiles").join(profile);
    if mo2::read_modlist_in(&dir).iter().any(|m| m.enabled && m.name.eq_ignore_ascii_case(LIST_MOD)) {
        mo2::enable_at_top(&dir, LIST_MOD)?;
    }
    Ok(())
}

fn is_ours(meta: &Path) -> bool {
    IniDocument::load(meta).is_ok_and(|ini| ini.get("General", "notes").is_some_and(|n| n.trim() == LIST_MOD_NOTE))
}

fn is_meta(mod_dir: &Path, path: &Path) -> bool {
    normalized(path) == normalized(&mod_dir.join("meta.ini"))
}

/// Windows paths compare without case.
fn normalized(path: &Path) -> PathBuf {
    PathBuf::from(path.to_string_lossy().replace('\\', "/").to_lowercase())
}

fn files_in(dir: &Path) -> Vec<PathBuf> {
    let mut out = Vec::new();
    let mut stack = vec![dir.to_path_buf()];
    while let Some(next) = stack.pop() {
        let Ok(entries) = std::fs::read_dir(&next) else { continue };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                stack.push(path);
            } else {
                out.push(path);
            }
        }
    }
    out
}

#[cfg(test)]
mod tests;
