//! From the lab to the list: the curator's checks between the in-game test and a list release.
//! The process: docs/curation/MANIFEST.md.
//!
//! | Function | What it does |
//! |---|---|
//! | [`order`] | Compares the lab's load order with `plugins = [...]` in `modlist.toml`, and can write it there. |
//! | [`record`] | Records the files of each mod the lab enables, before the one-click install replaces the folders. |
//! | [`diff`] | Compares the lab (`Curation`) with the one-click install (`Default`): mods, plugins and files. |
//!
//! All three only read the profiles, so MO2 may stay open.

use std::collections::{BTreeMap, HashSet};
use std::path::Path;

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

use crate::constants::LAB_PROFILE;
use crate::error::IoContext;
use crate::workspace::Layout;
use crate::{Error, Result, gametest, generated, graphics, lab, listoptions, manifest, mo2, modlist};

/// How many paths [`diff`] keeps per mod and kind of difference.
const SHOWN_PATHS: usize = 10;
/// The lab's recorded files, in the workspace's `.sovngarde` folder.
const LAB_FILES: &str = "lab-files.json";

// --- Order -------------------------------------------------------------------------------

/// The lab's load order against the list's.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ListOrder {
    /// The lab's active plugins that come from the list's mods, in load order.
    pub lab: Vec<String>,
    /// `plugins = [...]` in `modlist.toml`, before any write.
    pub list: Vec<String>,
    /// In the lab, not in the list.
    pub added: Vec<String>,
    /// In the list, not active in the lab.
    pub removed: Vec<String>,
    /// In both, but in another place among the others.
    pub moved: Vec<String>,
    /// Active lab plugins from mods the list doesn't have yet: a trial without its `mods/<id>.toml`, or a tool.
    pub left_out: Vec<LeftOut>,
    /// The lab and the list have the same plugins in the same order.
    pub same: bool,
    /// `modlist.toml` was rewritten with the lab's order.
    pub written: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LeftOut {
    pub plugin: String,
    /// The MO2 mod it comes from. `None`: the game's own Data folder.
    pub provider: Option<String>,
}

/// Compare the lab's load order with `plugins = [...]` in the list at `list_dir`. With `write`,
/// put the lab's order there. Only plugins from mods the list has count: a plugin's mod is the
/// enabled `Curation` mod with the highest priority that has it, and a list mod's MO2 folder is
/// its `name`.
pub fn order(layout: &Layout, list_dir: &Path, write: bool) -> Result<ListOrder> {
    let lab = lab::profile(layout);
    if !lab.join("plugins.txt").is_file() {
        return Err(Error::Precondition(format!(
            "There's no {LAB_PROFILE} profile yet. Install a trial mod with `curate install` first."
        )));
    }
    let sources = manifest::load_sources(list_dir)?;
    let list_mods: HashSet<String> = sources.mods.iter().map(|(_, m)| m.name.to_lowercase()).collect();
    let mods = mo2::read_modlist_in(&lab);
    let enabled: Vec<&str> =
        mods.iter().filter(|m| m.enabled && m.managed && !m.separator).map(|m| m.name.as_str()).collect();
    let primary = modlist::primary_plugins(layout);
    let extras = modlist::creation_club_extras(layout);

    let (mut ours, mut left_out) = (Vec::new(), Vec::new());
    for p in mo2::read_plugins_in(&lab) {
        // Generated plugins are made on each PC after the list's (decisions 0003 and 0004).
        if !p.enabled
            || contains(&primary, &p.name)
            || contains(&extras, &p.name)
            || generated::is_output_plugin(&p.name)
        {
            continue;
        }
        let provider =
            enabled.iter().find(|m| layout.mo2_mods().join(m).join(&p.name).is_file()).map(|m| m.to_string());
        match provider {
            Some(m) if list_mods.contains(&m.to_lowercase()) => ours.push(p.name),
            provider => left_out.push(LeftOut { plugin: p.name, provider }),
        }
    }

    let list = sources.list.plugins.clone();
    let (added, removed, moved) = compare(&ours, &list);
    let same = ours.len() == list.len() && ours.iter().zip(&list).all(|(a, b)| a.eq_ignore_ascii_case(b));
    let mut written = false;
    if write && !same {
        if ours.is_empty() {
            return Err(Error::Precondition(format!(
                "The {LAB_PROFILE} profile has none of the list's plugins active. Nothing written."
            )));
        }
        let path = list_dir.join("modlist.toml");
        let text = std::fs::read_to_string(&path).at(&path)?;
        let new = replace_plugins(&text, &ours)?;
        std::fs::write(&path, new).at(&path)?;
        written = true;
    }
    Ok(ListOrder { lab: ours, list, added, removed, moved, left_out, same, written })
}

/// `modlist.toml` with its top-level `plugins = [...]` replaced by `plugins`, one per line. The rest of the
/// file, comments included, stays as it is.
fn replace_plugins(text: &str, plugins: &[String]) -> Result<String> {
    let bad = |why: &str| Error::Precondition(format!("modlist.toml: {why}"));
    // The key sits at the start of a line, before the first table.
    let mut start = None;
    let mut offset = 0;
    for line in text.split_inclusive('\n') {
        if line.starts_with('[') {
            break;
        }
        let rest = line.strip_prefix("plugins").map(str::trim_start);
        if rest.is_some_and(|r| r.starts_with('=')) {
            start = Some(offset);
            break;
        }
        offset += line.len();
    }
    let start = start.ok_or_else(|| bad("no top-level `plugins = [...]` to replace"))?;
    let open = start + text[start..].find('[').ok_or_else(|| bad("`plugins` isn't an array"))?;
    let end = closing_bracket(text, open).ok_or_else(|| bad("`plugins = [` has no closing `]`"))?;

    let newline = if text.contains("\r\n") { "\r\n" } else { "\n" };
    let mut block = format!("plugins = [{newline}");
    for p in plugins {
        let quoted = p.replace('\\', "\\\\").replace('"', "\\\"");
        block.push_str(&format!("  \"{quoted}\",{newline}"));
    }
    block.push(']');
    let new = format!("{}{block}{}", &text[..start], &text[end + 1..]);

    // The new text must still be a list, with exactly these plugins.
    let check: manifest::ListSource =
        toml::from_str(&new).map_err(|e| bad(&format!("the new text doesn't parse: {e}")))?;
    if check.plugins != plugins {
        return Err(bad("the new `plugins` didn't come out as written"));
    }
    Ok(new)
}

/// The `]` that closes the array opened at `open`, past strings and comments.
fn closing_bracket(text: &str, open: usize) -> Option<usize> {
    let bytes = text.as_bytes();
    let (mut depth, mut i) = (0usize, open);
    while i < bytes.len() {
        match bytes[i] {
            b'[' => depth += 1,
            b']' => {
                depth -= 1;
                if depth == 0 {
                    return Some(i);
                }
            }
            b'#' => {
                while i < bytes.len() && bytes[i] != b'\n' {
                    i += 1;
                }
            }
            quote @ (b'"' | b'\'') => {
                i += 1;
                while i < bytes.len() && bytes[i] != quote {
                    if quote == b'"' && bytes[i] == b'\\' {
                        i += 1;
                    }
                    i += 1;
                }
            }
            _ => {}
        }
        i += 1;
    }
    None
}

// --- Record and diff ---------------------------------------------------------------------

/// The files of the lab's mods, recorded before the one-click install.
#[derive(Debug, Clone, Serialize, Deserialize)]
struct LabFiles {
    taken: DateTime<Utc>,
    /// MO2 mod folder → its files (lowercase paths with `/`) and their sizes. `meta.ini` is left out:
    /// the installer writes its own.
    mods: BTreeMap<String, BTreeMap<String, u64>>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Recorded {
    pub mods: usize,
    pub files: usize,
    pub path: String,
}

/// Record the files of every mod the lab enables, Sovngarde's own mods aside. Run it before the
/// one-click install: it replaces the mod folders of the same name, and [`diff`] compares them
/// with this record.
pub fn record(layout: &Layout) -> Result<Recorded> {
    let lab = lab::profile(layout);
    if !lab.join("modlist.txt").is_file() {
        return Err(Error::Precondition(format!(
            "There's no {LAB_PROFILE} profile yet. Install a trial mod with `curate install` first."
        )));
    }
    let mut mods = BTreeMap::new();
    for m in mo2::read_modlist_in(&lab) {
        if m.enabled && m.managed && !m.separator && !sovngarde_mod(&m.name) {
            mods.insert(m.name.clone(), files_of(&layout.mo2_mods().join(&m.name)));
        }
    }
    let record = LabFiles { taken: Utc::now(), mods };
    let path = layout.internal().join(LAB_FILES);
    std::fs::create_dir_all(layout.internal()).at(layout.internal())?;
    std::fs::write(&path, serde_json::to_string_pretty(&record)?).at(&path)?;
    Ok(Recorded {
        mods: record.mods.len(),
        files: record.mods.values().map(BTreeMap::len).sum(),
        path: path.display().to_string(),
    })
}

/// The lab against the one-click install.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LabDiff {
    /// Enabled mods and separators, in the lab and in the installed list. Sovngarde's own mods aside.
    pub lab_mods: usize,
    pub list_mods: usize,
    pub mods_only_lab: Vec<String>,
    pub mods_only_list: Vec<String>,
    /// In both, but in another place among the others (MO2 priority).
    pub mods_moved: Vec<String>,
    /// Active plugins, in the lab and in the installed list.
    pub lab_plugins: usize,
    pub list_plugins: usize,
    pub plugins_only_lab: Vec<String>,
    pub plugins_only_list: Vec<String>,
    pub plugins_moved: Vec<String>,
    /// Trial mods the lab still enables. The one-click install would have replaced them, so the list
    /// doesn't have them (or the Mod list stage didn't run).
    pub trial: Vec<String>,
    /// When the lab's files were recorded ([`record`]). `None`: never, and files weren't compared.
    pub recorded: Option<DateTime<Utc>>,
    /// The recorded mods whose files differ now.
    pub files: Vec<ModFiles>,
    /// No difference in what was compared.
    pub same: bool,
}

/// How a mod folder differs from the lab's record. The paths are the first few of each kind.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ModFiles {
    pub name: String,
    pub missing: usize,
    pub extra: usize,
    pub resized: usize,
    pub missing_paths: Vec<String>,
    pub extra_paths: Vec<String>,
    pub resized_paths: Vec<String>,
}

/// Compare the lab (`Curation`) with the installed list (`Default`), after the one-click install:
/// the enabled mods in MO2 order, the active plugins in load order, the trial mods left, and each
/// recorded mod's files against the record.
pub fn diff(layout: &Layout) -> Result<LabDiff> {
    let lab = lab::profile(layout);
    if !lab.join("modlist.txt").is_file() {
        return Err(Error::Precondition(format!("There's no {LAB_PROFILE} profile to compare.")));
    }
    let list = layout.profile();
    if !list.join("modlist.txt").is_file() {
        return Err(Error::Precondition("MO2's Default profile isn't set up yet. Run Sovngarde's setup first.".into()));
    }
    let lab_mods = profile_mods(&lab);
    let list_mods = profile_mods(&list);
    let (mods_only_lab, mods_only_list, mods_moved) = compare(&lab_mods, &list_mods);
    let lab_plugins = active_plugins(&lab);
    let list_plugins = active_plugins(&list);
    let (plugins_only_lab, plugins_only_list, plugins_moved) = compare(&lab_plugins, &list_plugins);
    let trial = lab::candidate(layout).map(|c| c.trial).unwrap_or_default();

    let path = layout.internal().join(LAB_FILES);
    let record: Option<LabFiles> = std::fs::read_to_string(&path).ok().and_then(|t| serde_json::from_str(&t).ok());
    let mut files = Vec::new();
    if let Some(record) = &record {
        for (name, before) in &record.mods {
            let now = files_of(&layout.mo2_mods().join(name));
            let missing: Vec<&String> = before.keys().filter(|p| !now.contains_key(*p)).collect();
            let extra: Vec<&String> = now.keys().filter(|p| !before.contains_key(*p)).collect();
            let resized: Vec<&String> =
                before.iter().filter(|(p, size)| now.get(*p).is_some_and(|s| s != *size)).map(|(p, _)| p).collect();
            if missing.is_empty() && extra.is_empty() && resized.is_empty() {
                continue;
            }
            let first = |paths: &[&String]| paths.iter().take(SHOWN_PATHS).map(|p| p.to_string()).collect();
            files.push(ModFiles {
                name: name.clone(),
                missing: missing.len(),
                extra: extra.len(),
                resized: resized.len(),
                missing_paths: first(&missing),
                extra_paths: first(&extra),
                resized_paths: first(&resized),
            });
        }
    }

    let same =
        [&mods_only_lab, &mods_only_list, &mods_moved, &plugins_only_lab, &plugins_only_list, &plugins_moved, &trial]
            .iter()
            .all(|v| v.is_empty())
            && files.is_empty();
    Ok(LabDiff {
        lab_mods: lab_mods.len(),
        list_mods: list_mods.len(),
        mods_only_lab,
        mods_only_list,
        mods_moved,
        lab_plugins: lab_plugins.len(),
        list_plugins: list_plugins.len(),
        plugins_only_lab,
        plugins_only_list,
        plugins_moved,
        trial,
        recorded: record.map(|r| r.taken),
        files,
        same,
    })
}

/// A profile's enabled mods and its separators, highest priority first. MO2 writes separators as
/// disabled entries. Sovngarde's own mods aside.
fn profile_mods(profile: &Path) -> Vec<String> {
    mo2::read_modlist_in(profile)
        .into_iter()
        .filter(|m| m.managed && (m.enabled || m.separator) && !sovngarde_mod(&m.name))
        .map(|m| m.name)
        .collect()
}

/// A profile's active plugins in load order, the generated ones aside: each profile makes its own.
fn active_plugins(profile: &Path) -> Vec<String> {
    mo2::read_plugins_in(profile)
        .into_iter()
        .filter(|p| p.enabled && !generated::is_output_plugin(&p.name))
        .map(|p| p.name)
        .collect()
}

/// Mods Sovngarde writes for itself: the settings mods, the in-world test's, and what the generators make.
fn sovngarde_mod(name: &str) -> bool {
    name.eq_ignore_ascii_case(graphics::PLAYER_MOD)
        || name.eq_ignore_ascii_case(listoptions::LIST_MOD)
        || gametest::world::is_test_mod(name)
        || generated::is_output_mod(name)
}

/// A mod folder's files (lowercase paths with `/`) and sizes, `meta.ini` and hidden files (`.mohidden`) aside.
pub(crate) fn files_of(dir: &Path) -> BTreeMap<String, u64> {
    walkdir::WalkDir::new(dir)
        .into_iter()
        .flatten()
        .filter(|e| e.file_type().is_file())
        .filter_map(|e| {
            let rel = e.path().strip_prefix(dir).ok()?.to_string_lossy().replace('\\', "/").to_lowercase();
            (rel != "meta.ini" && !rel.ends_with(modlist::MOHIDDEN))
                .then(|| (rel, e.metadata().map(|m| m.len()).unwrap_or(0)))
        })
        .collect()
}

// --- Helpers -----------------------------------------------------------------------------

/// What `a` has that `b` lacks, what `b` has that `a` lacks, and the names in both whose place among
/// the others differs (the fewest that explain the change). Names compare without case.
fn compare(a: &[String], b: &[String]) -> (Vec<String>, Vec<String>, Vec<String>) {
    let only_a: Vec<String> = a.iter().filter(|x| !contains(b, x)).cloned().collect();
    let only_b: Vec<String> = b.iter().filter(|x| !contains(a, x)).cloned().collect();
    let common_a: Vec<&String> = a.iter().filter(|x| contains(b, x)).collect();
    let common_b: Vec<&String> = b.iter().filter(|x| contains(a, x)).collect();
    let kept = longest_common(&common_a, &common_b);
    let moved = common_a.into_iter().filter(|x| !kept.iter().any(|k| k.eq_ignore_ascii_case(x))).cloned().collect();
    (only_a, only_b, moved)
}

/// The longest run of names in the same order in both lists (not necessarily next to each other).
fn longest_common<'a>(a: &[&'a String], b: &[&String]) -> Vec<&'a String> {
    let (n, m) = (a.len(), b.len());
    let mut table = vec![vec![0usize; m + 1]; n + 1];
    for i in (0..n).rev() {
        for j in (0..m).rev() {
            table[i][j] = if a[i].eq_ignore_ascii_case(b[j]) {
                table[i + 1][j + 1] + 1
            } else {
                table[i + 1][j].max(table[i][j + 1])
            };
        }
    }
    let (mut i, mut j, mut kept) = (0, 0, Vec::new());
    while i < n && j < m {
        if a[i].eq_ignore_ascii_case(b[j]) {
            kept.push(a[i]);
            i += 1;
            j += 1;
        } else if table[i + 1][j] >= table[i][j + 1] {
            i += 1;
        } else {
            j += 1;
        }
    }
    kept
}

fn contains(list: &[String], name: &str) -> bool {
    list.iter().any(|p| p.eq_ignore_ascii_case(name))
}

#[cfg(test)]
mod tests;
