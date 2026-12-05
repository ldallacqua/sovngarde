//! `curate coverage`: which of the game's textures and meshes a profile's mods replace, folder by folder, and how many
//! a candidate would replace. Read from the Stock Game's archives and the mod folders, as the game reads them
//! (loose files, and the BSAs an active plugin loads).

use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::Path;

use serde::Serialize;

use crate::constants::{LAB_PROFILE, MO2_PROFILE};
use crate::curate::{self, Flag, Transport, info_flag, warn_flag};
use crate::workspace::Layout;
use crate::{Error, Result, bsa, conflicts, lab};

/// The asset folders that make what the game looks like.
const ASSET_ROOTS: [&str; 2] = ["textures", "meshes"];

/// What to measure.
#[derive(Debug, Clone, Default)]
pub struct Query {
    /// MO2 folder names of mods to measure, enabled or not.
    pub mods: Vec<String>,
    /// A Nexus file to measure without downloading it: `(mod id, file id)`.
    pub file: Option<(u64, u64)>,
    /// Only folders under this one (`textures/architecture`).
    pub under: Option<String>,
    /// How many folder levels a group has (`textures/architecture` is 2). At least one below `under`.
    pub depth: usize,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Coverage {
    /// The profile read: `Curation` when the lab has one, else `Default`.
    pub profile: String,
    /// The game's textures and meshes (in the folders shown).
    pub vanilla: usize,
    /// Of those, the ones an enabled mod of the profile replaces.
    pub replaced: usize,
    /// What was measured: the mods, and `<mod>/<file>` for a Nexus file.
    pub measured: Vec<String>,
    /// Of the game's files, the ones the measured mods or file have.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub measured_replace: Option<usize>,
    /// Of those, the ones no other enabled mod replaces: what they would change on screen.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub measured_only: Option<usize>,
    pub groups: Vec<Group>,
    pub flags: Vec<Flag>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Group {
    /// `textures/architecture`.
    pub folder: String,
    pub vanilla: usize,
    /// Replaced by an enabled mod of the profile.
    pub replaced: usize,
    /// The game's files the measured mods or file have.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub measured: Option<usize>,
    /// Of those, the ones no other enabled mod replaces.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub measured_only: Option<usize>,
}

/// Measure the game's textures and meshes against the lab's profile (`Default` without a lab). With `query.mods` or
/// `query.file`, also what those would replace. `t` is only asked for a Nexus file.
pub fn coverage(layout: &Layout, t: &dyn Transport, query: &Query) -> Result<Coverage> {
    let lab_profile = lab::profile(layout);
    let (profile, profile_name) = if lab_profile.join("modlist.txt").is_file() {
        (lab_profile, LAB_PROFILE)
    } else {
        (layout.profile(), MO2_PROFILE)
    };
    let data = layout.stock_game().join("Data");
    if !data.is_dir() {
        return Err(Error::Precondition(format!(
            "There's no Stock Game at {}. Run setup first: coverage reads the game's own archives.",
            data.display()
        )));
    }
    let under = query.under.as_deref().map(|u| u.trim_matches(['/', '\\']).replace('/', "\\").to_ascii_lowercase());
    let depth = query.depth.max(1).max(under.as_deref().map_or(0, |u| u.split('\\').count() + 1));
    let wanted = |path: &str| {
        ASSET_ROOTS.iter().any(|r| path.starts_with(r) && path[r.len()..].starts_with('\\'))
            && under.as_deref().is_none_or(|u| path.starts_with(u) && path[u.len()..].starts_with('\\'))
    };

    let mut flags = Vec::new();
    let sources = conflicts::sources(layout, &profile);
    let order = conflicts::load_order(layout, &profile);
    let rank: HashMap<String, usize> = order.iter().enumerate().map(|(i, p)| (p.to_ascii_lowercase(), i)).collect();

    // What each source gives the game: loose files, and the files of the BSAs it loads.
    let files_of = |i: usize, all_archives: bool, flags: &mut Vec<Flag>| -> HashSet<String> {
        let dir = &sources[i].dir;
        files_in(dir, i > 0, |lower| all_archives || conflicts::archive_rank(lower, i == 0, &rank).is_some(), flags)
            .into_iter()
            .filter(|p| wanted(p))
            .collect()
    };
    let vanilla = files_of(0, false, &mut flags);
    if vanilla.is_empty() {
        flags.push(warn_flag("The Stock Game has none of the game's textures or meshes in the folders asked for."));
    }

    let measured_names: Vec<&str> = query.mods.iter().map(String::as_str).collect();
    let is_measured = |name: &str| measured_names.iter().any(|m| m.eq_ignore_ascii_case(name));
    let mut replaced: HashSet<&String> = HashSet::new();
    let mut by_others: HashSet<&String> = HashSet::new();
    let mut mod_files = Vec::new();
    for i in 1..sources.len() {
        mod_files.push((i, files_of(i, false, &mut flags)));
    }
    for (i, files) in &mod_files {
        for f in files.iter().filter(|f| vanilla.contains(*f)) {
            replaced.insert(f);
            if !is_measured(&sources[*i].name) {
                by_others.insert(f);
            }
        }
    }

    // The measured mods (enabled or not) and the Nexus file.
    let mut measured: Option<HashSet<String>> = None;
    let mut labels = Vec::new();
    for name in &query.mods {
        let dir = layout.mo2_mods().join(name);
        if !dir.is_dir() {
            return Err(Error::Precondition(format!("MO2 has no mod folder '{name}'.")));
        }
        let files = files_in(&dir, true, |_| true, &mut flags);
        measured.get_or_insert_with(HashSet::new).extend(files.into_iter().filter(|p| wanted(p)));
        labels.push(name.clone());
    }
    if let Some((mod_id, file_id)) = query.file {
        let preview = curate::preview(t, mod_id, file_id)?;
        let (files, notes) = data_paths(&preview.entries);
        flags.extend(notes);
        if preview.total > preview.entries.len() as u64 {
            flags.push(warn_flag(format!(
                "Nexus indexed {} of the archive's {} entries: the count is short.",
                preview.entries.len(),
                preview.total
            )));
        }
        measured.get_or_insert_with(HashSet::new).extend(files.into_iter().filter(|p| wanted(p)));
        labels.push(format!("{mod_id}/{file_id}"));
    }

    // A group is a folder: a file in a shallower folder groups under that folder.
    let group_of = |path: &str| {
        let parts: Vec<&str> = path.split('\\').collect();
        parts[..depth.min(parts.len() - 1)].join("/")
    };
    let mut groups: BTreeMap<String, Group> = BTreeMap::new();
    for f in &vanilla {
        let g = groups.entry(group_of(f)).or_insert_with_key(|k| Group {
            folder: k.clone(),
            vanilla: 0,
            replaced: 0,
            measured: measured.as_ref().map(|_| 0),
            measured_only: measured.as_ref().map(|_| 0),
        });
        g.vanilla += 1;
        g.replaced += usize::from(replaced.contains(f));
        if measured.as_ref().is_some_and(|m| m.contains(f)) {
            *g.measured.get_or_insert(0) += 1;
            *g.measured_only.get_or_insert(0) += usize::from(!by_others.contains(f));
        }
    }
    let groups: Vec<Group> = groups.into_values().collect();
    let measured_replace = measured.as_ref().map(|_| groups.iter().filter_map(|g| g.measured).sum());
    let measured_only = measured.as_ref().map(|_| groups.iter().filter_map(|g| g.measured_only).sum());
    if let (Some(m), Some(total)) = (&measured, measured_replace) {
        let new = m.iter().filter(|f| !vanilla.contains(*f)).count();
        flags.push(info_flag(format!(
            "The measured files replace {total} of the game's textures and meshes, and add {new} new ones (for new \
             things, or for other mods)."
        )));
    }
    flags.push(info_flag(
        "Counts files, not looks: a replaced file can still look vanilla, and one texture can cover many objects. \
         Look in game before calling a folder done.",
    ));
    Ok(Coverage {
        profile: profile_name.to_string(),
        vanilla: vanilla.len(),
        replaced: replaced.len(),
        measured: labels,
        measured_replace,
        measured_only,
        groups,
        flags,
    })
}

/// A folder's files as the game sees them (lowercase, backslashes): loose files, and the files of each top-level BSA
/// `load` accepts.
fn files_in(dir: &Path, is_mod: bool, load: impl Fn(&str) -> bool, flags: &mut Vec<Flag>) -> HashSet<String> {
    let mut out = HashSet::new();
    for (lower, original) in conflicts::walk(dir, is_mod) {
        if !lower.contains('\\') && lower.ends_with(".bsa") {
            if load(&lower) {
                match bsa::list(&dir.join(&original)) {
                    Ok(files) => out.extend(files),
                    Err(e) => flags.push(warn_flag(format!("Couldn't read {}: {e}", dir.join(&original).display()))),
                }
            }
        } else {
            out.insert(lower);
        }
    }
    out
}

/// Where an archive's entries land in Data: from their `textures` or `meshes` folder on, wherever the archive puts
/// that folder (`Data/`, `00 Core/`). Notes what the count can't see.
fn data_paths(entries: &[curate::Entry]) -> (HashSet<String>, Vec<Flag>) {
    let mut out = HashSet::new();
    let (mut archives, mut fomod) = (0, false);
    for e in entries {
        let lower = e.path.replace('/', "\\").to_ascii_lowercase();
        let parts: Vec<&str> = lower.split('\\').filter(|p| !p.is_empty()).collect();
        if parts.last().is_some_and(|p| p.ends_with(".bsa")) {
            archives += 1;
        }
        if parts.first() == Some(&"fomod") {
            fomod = true;
        }
        if let Some(at) = parts.iter().position(|p| ASSET_ROOTS.contains(p)) {
            out.insert(parts[at..].join("\\"));
        }
    }
    let mut flags = Vec::new();
    if archives > 0 {
        flags.push(warn_flag(format!(
            "The archive has {archives} BSA(s): Nexus doesn't index what's inside, so the count misses their files."
        )));
    }
    if fomod {
        flags.push(info_flag(
            "The archive has a FOMOD installer: the count adds up every option's files. Install it in the lab with \
             its choices, then measure the mod folder (--mod).",
        ));
    }
    (out, flags)
}

#[cfg(test)]
mod tests;
