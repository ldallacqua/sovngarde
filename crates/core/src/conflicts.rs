//! Conflicts in the curation lab, found without opening a program: the files two mods both ship
//! (loose or inside BSAs) and the records two plugins both change. The winner follows MO2 and the
//! game (docs/curation/CONFLICTS.md):
//!
//! - loose against loose: the higher MO2 priority wins;
//! - loose against a file in a BSA: the loose file wins;
//! - BSA against BSA: the BSA whose plugin loads later wins;
//! - record against record: the plugin that loads later wins the whole record.
//!
//! This says where to look. [`crate::sseedit::records`] then shows what each record loses.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::{Path, PathBuf};

use serde::Serialize;

use crate::constants::LAB_PROFILE;
use crate::curate::{Flag, info_flag, warn_flag};
use crate::workspace::Layout;
use crate::{Error, Result, bsa, lab, mo2, modlist, plugin};

/// The game's own files: the Stock Game's Data folder.
pub const GAME: &str = "Stock Game";
/// MO2's Overwrite folder.
pub const OVERWRITE: &str = "Overwrite";
/// Paths or records kept per conflict, unless all were asked for.
const EXAMPLES: usize = 5;

/// Which mods a report is about.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Focus {
    /// The trial mods: the ones `curate install` made.
    Trial,
    /// These mods (MO2 folder names, case ignored).
    Mods(Vec<String>),
    /// Every mod.
    All,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LabConflicts {
    /// The mods the report is about.
    pub focus: Vec<String>,
    /// Their active plugins.
    pub focus_plugins: Vec<String>,
    /// Enabled mods read.
    pub mods: usize,
    /// Active plugins read.
    pub plugins: usize,
    /// Files two sources both have, one entry per winner and loser, most files first.
    pub files: Vec<FileConflict>,
    /// Records two plugins both change, one entry per winner and loser, most records first.
    pub records: Vec<RecordOverlap>,
    /// What each focus plugin adds and changes.
    pub edits: Vec<PluginEdits>,
    pub flags: Vec<Flag>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FileConflict {
    /// Whose copy the game uses: an MO2 mod, [`GAME`] or [`OVERWRITE`].
    pub winner: String,
    /// The BSA the winning copy is in. None: a loose file.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub winner_archive: Option<String>,
    pub loser: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub loser_archive: Option<String>,
    pub count: usize,
    /// Files by kind: `meshes`, `textures`, `scripts` (`.pex`), `SKSE plugins` (`.dll`), …
    pub kinds: BTreeMap<String, usize>,
    /// The first paths in order, or all of them when asked.
    pub paths: Vec<String>,
    pub flags: Vec<Flag>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RecordOverlap {
    /// The plugin that loads later: its version of each record is the one the game uses.
    pub winner: String,
    pub loser: String,
    pub count: usize,
    /// Records by type (`CELL`, `REFR`, `NPC_`, …).
    pub kinds: BTreeMap<String, usize>,
    /// The first records in order, as `CELL Skyrim.esm:01A26F`, or all of them when asked.
    pub records: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PluginEdits {
    pub plugin: String,
    /// The MO2 mod that has it.
    pub source: String,
    /// Records it adds.
    pub new: usize,
    /// Records of other plugins it changes, by the plugin that made them.
    pub changes: BTreeMap<String, usize>,
}

/// One place files come from, lowest priority first: the Stock Game, the enabled mods, Overwrite.
pub(crate) struct Source {
    pub(crate) name: String,
    pub(crate) dir: PathBuf,
}

/// A copy of a file: loose in a source, or inside one of its BSAs.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
struct Place {
    source: usize,
    archive: Option<String>,
}

/// A file in a loaded BSA, and where that BSA loads.
struct Packed {
    place: Place,
    rank: i64,
}

/// Records both plugins change, keyed by winner and loser (indexes into the plugin list).
type Overlaps = HashMap<(usize, usize), (BTreeMap<String, usize>, Vec<String>)>;
/// The plugins that change each record (by its origin and object id), in load order, with the
/// record's type.
type Owners = HashMap<(u32, u32), Vec<(usize, [u8; 4])>>;

/// The conflicts of `Curation` that involve the mods in `focus`. `all_paths` keeps every path
/// and record instead of the first few.
pub fn lab(layout: &Layout, focus: &Focus, all_paths: bool) -> Result<LabConflicts> {
    let profile = lab::profile(layout);
    if !profile.join("modlist.txt").is_file() {
        return Err(Error::Precondition(format!(
            "There's no {LAB_PROFILE} profile yet. Install a trial mod with `curate install` first."
        )));
    }
    let sources = sources(layout, &profile);
    let focus_mods = focus_mods(layout, focus, &sources)?;
    let in_focus: Vec<bool> = sources
        .iter()
        .enumerate()
        .map(|(i, s)| match focus {
            Focus::All => i > 0,
            _ => focus_mods.iter().any(|m| m.eq_ignore_ascii_case(&s.name)),
        })
        .collect();
    let mut flags = Vec::new();

    // Loose files, and the original names of the top-level ones (plugins, BSAs).
    let mut loose: HashMap<String, Vec<usize>> = HashMap::new();
    let mut top_level: HashMap<String, String> = HashMap::new();
    for (i, source) in sources.iter().enumerate() {
        for (lower, original) in walk(&source.dir, i > 0) {
            if !lower.contains('\\') {
                top_level.entry(lower.clone()).or_insert(original);
            }
            loose.entry(lower).or_default().push(i);
        }
    }
    if let Some(i) = sources.iter().position(|s| s.name == OVERWRITE) {
        let count = loose.values().filter(|owners| owners.contains(&i)).count();
        flags.push(warn_flag(format!(
            "Overwrite isn't empty ({count} files). Find the mod or tool that wrote them, then move or delete them."
        )));
    }

    let order = load_order(layout, &profile);
    let rank: HashMap<String, usize> = order.iter().enumerate().map(|(i, p)| (p.to_ascii_lowercase(), i)).collect();

    // Files inside the BSAs the game loads. A BSA is itself a file: the winning copy is the one read.
    let mut packed: HashMap<String, Vec<Packed>> = HashMap::new();
    for (lower, owners) in &loose {
        if lower.contains('\\') || !lower.ends_with(".bsa") {
            continue;
        }
        let source = *owners.last().unwrap();
        let name = top_level.get(lower).cloned().unwrap_or_else(|| lower.clone());
        let Some(archive_rank) = archive_rank(lower, source == 0, &rank) else {
            if in_focus[source] {
                flags.push(info_flag(format!(
                    "{name} in {} isn't loaded: no active plugin has its name.",
                    sources[source].name
                )));
            }
            continue;
        };
        match bsa::list(&sources[source].dir.join(&name)) {
            Ok(files) => {
                for file in files {
                    let place = Place { source, archive: Some(name.clone()) };
                    packed.entry(file).or_default().push(Packed { place, rank: archive_rank });
                }
            }
            Err(e) => flags.push(warn_flag(format!("Couldn't read {name} in {}: {e}", sources[source].name))),
        }
    }

    let files = file_conflicts(&sources, &in_focus, &loose, &packed, all_paths);
    let official = official(layout);
    let (records, edits, plugins, focus_plugins) =
        record_conflicts(&sources, &in_focus, &loose, &order, &official, all_paths, &mut flags);
    if !records.is_empty() {
        flags.push(info_flag(
            "Two plugins changing a record is normal. What matters is what the loser's version loses: `sovngarde \
             curate records` shows it, field by field, with SSEEdit.",
        ));
    }
    Ok(LabConflicts {
        focus: focus_mods,
        focus_plugins,
        mods: sources.len().saturating_sub(1),
        plugins,
        files,
        records,
        edits,
        flags,
    })
}

/// Where the game's files come from with `profile`, lowest priority first.
pub(crate) fn sources(layout: &Layout, profile: &Path) -> Vec<Source> {
    let mut out = vec![Source { name: GAME.into(), dir: layout.stock_game().join("Data") }];
    for entry in mo2::read_modlist_in(profile).into_iter().rev() {
        if entry.enabled && entry.managed && !entry.separator {
            let dir = layout.mo2_mods().join(&entry.name);
            if dir.is_dir() {
                out.push(Source { name: entry.name, dir });
            }
        }
    }
    let overwrite = layout.mo2().join("overwrite");
    if std::fs::read_dir(&overwrite).is_ok_and(|mut d| d.next().is_some()) {
        out.push(Source { name: OVERWRITE.into(), dir: overwrite });
    }
    out
}

/// The focus mods, and their active plugins in load order: the plugins whose winning copy is in one
/// of them. Bethesda's own plugins never count.
pub(crate) fn focus_plugins(layout: &Layout, focus: &Focus) -> Result<(Vec<String>, Vec<String>)> {
    let profile = lab::profile(layout);
    if !profile.join("modlist.txt").is_file() {
        return Err(Error::Precondition(format!(
            "There's no {LAB_PROFILE} profile yet. Install a trial mod with `curate install` first."
        )));
    }
    let sources = sources(layout, &profile);
    let mods = focus_mods(layout, focus, &sources)?;
    let official = official(layout);
    let mut plugins = Vec::new();
    for name in load_order(layout, &profile) {
        if official.contains(&name.to_ascii_lowercase()) {
            continue;
        }
        let Some(owner) = sources.iter().rposition(|s| s.dir.join(&name).is_file()) else { continue };
        let in_focus = match focus {
            Focus::All => owner > 0,
            _ => mods.iter().any(|m| m.eq_ignore_ascii_case(&sources[owner].name)),
        };
        if in_focus {
            plugins.push(name);
        }
    }
    Ok((mods, plugins))
}

/// Bethesda's own plugins, in lowercase: the base game and every Creation Club plugin.
fn official(layout: &Layout) -> HashSet<String> {
    modlist::primary_plugins(layout)
        .into_iter()
        .chain(modlist::creation_club_extras(layout))
        .map(|p| p.to_ascii_lowercase())
        .collect()
}

fn focus_mods(layout: &Layout, focus: &Focus, sources: &[Source]) -> Result<Vec<String>> {
    let mods: Vec<String> = sources.iter().skip(1).map(|s| s.name.clone()).collect();
    match focus {
        Focus::All => Ok(mods),
        Focus::Trial => {
            let trial = lab::candidate(layout).map(|c| c.trial).unwrap_or_default();
            if trial.is_empty() {
                return Err(Error::Precondition(format!(
                    "{LAB_PROFILE} has no trial mods. Name the mods to check, or check them all."
                )));
            }
            Ok(trial)
        }
        Focus::Mods(names) => {
            let mut out = Vec::new();
            for name in names {
                match mods.iter().find(|m| m.eq_ignore_ascii_case(name)) {
                    Some(m) => out.push(m.clone()),
                    None => {
                        return Err(Error::Precondition(format!("{name} isn't an enabled mod of {LAB_PROFILE}.")));
                    }
                }
            }
            Ok(out)
        }
    }
}

/// Every file under `dir`: its path in lowercase with backslashes, and as written. A mod's own
/// `meta.ini` is MO2's, not the game's, and MO2 leaves out the files it hides (`.mohidden`).
pub(crate) fn walk(dir: &Path, is_mod: bool) -> Vec<(String, String)> {
    walkdir::WalkDir::new(dir)
        .into_iter()
        .flatten()
        .filter(|e| e.file_type().is_file())
        .filter_map(|e| {
            let rel = e.path().strip_prefix(dir).ok()?.to_string_lossy().replace('/', "\\");
            let lower = rel.to_ascii_lowercase();
            (!(is_mod && (lower == "meta.ini" || lower.ends_with(modlist::MOHIDDEN)))).then_some((lower, rel))
        })
        .collect()
}

/// The active plugins in load order: `loadorder.txt`, keeping those the game loads by itself
/// and those `plugins.txt` marks active.
pub(crate) fn load_order(layout: &Layout, profile: &Path) -> Vec<String> {
    let mut active: HashSet<String> =
        modlist::primary_plugins(layout).into_iter().map(|p| p.to_ascii_lowercase()).collect();
    active.extend(mo2::read_plugins_in(profile).into_iter().filter(|p| p.enabled).map(|p| p.name.to_ascii_lowercase()));
    let raw = std::fs::read_to_string(profile.join("loadorder.txt")).unwrap_or_default();
    let mut order: Vec<String> = raw
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
        .filter(|l| active.contains(&l.to_ascii_lowercase()))
        .map(String::from)
        .collect();
    for p in mo2::read_plugins_in(profile).into_iter().filter(|p| p.enabled) {
        if !order.iter().any(|o| o.eq_ignore_ascii_case(&p.name)) {
            order.push(p.name);
        }
    }
    order
}

/// Where a BSA loads: the game's own archives (`Skyrim - *.bsa`, listed in its INI) first, then
/// each with its plugin. None: no active plugin has its name, so the game doesn't load it.
pub(crate) fn archive_rank(lower: &str, from_game: bool, rank: &HashMap<String, usize>) -> Option<i64> {
    let stem = lower.strip_suffix(".bsa")?;
    if from_game && stem.starts_with("skyrim - ") {
        return Some(-1);
    }
    let stem = stem.strip_suffix(" - textures").unwrap_or(stem);
    ["esm", "esp", "esl"].iter().find_map(|ext| rank.get(&format!("{stem}.{ext}")).map(|i| *i as i64))
}

fn file_conflicts(
    sources: &[Source],
    in_focus: &[bool],
    loose: &HashMap<String, Vec<usize>>,
    packed: &HashMap<String, Vec<Packed>>,
    all_paths: bool,
) -> Vec<FileConflict> {
    let mut pairs: HashMap<(Place, Place), Vec<String>> = HashMap::new();
    let paths: HashSet<&String> = loose.keys().chain(packed.keys()).collect();
    for path in paths {
        // (tier, rank): a loose copy beats any BSA; then MO2 priority, or the BSA's load position.
        let mut copies: Vec<(Place, (u8, i64))> = Vec::new();
        for s in loose.get(path).into_iter().flatten() {
            copies.push((Place { source: *s, archive: None }, (1, *s as i64)));
        }
        for p in packed.get(path).into_iter().flatten() {
            copies.push((p.place.clone(), (0, p.rank)));
        }
        if copies.len() < 2 {
            continue;
        }
        let winner = copies.iter().max_by_key(|(_, key)| *key).unwrap().0.clone();
        for (copy, _) in &copies {
            if copy.source == winner.source || !(in_focus[copy.source] || in_focus[winner.source]) {
                continue;
            }
            pairs.entry((winner.clone(), copy.clone())).or_default().push(path.clone());
        }
    }
    let mut out: Vec<FileConflict> = pairs
        .into_iter()
        .map(|((winner, loser), mut paths)| {
            paths.sort();
            let mut kinds = BTreeMap::new();
            for p in &paths {
                *kinds.entry(file_kind(p)).or_insert(0) += 1;
            }
            let count = paths.len();
            if !all_paths {
                paths.truncate(EXAMPLES);
            }
            FileConflict {
                winner: sources[winner.source].name.clone(),
                winner_archive: winner.archive,
                loser: sources[loser.source].name.clone(),
                loser_archive: loser.archive,
                count,
                flags: file_flags(&kinds),
                kinds,
                paths,
            }
        })
        .collect();
    let key = |f: &FileConflict| (f.winner.clone(), f.winner_archive.clone(), f.loser.clone(), f.loser_archive.clone());
    out.sort_by(|a, b| b.count.cmp(&a.count).then_with(|| key(a).cmp(&key(b))));
    out
}

fn file_kind(path: &str) -> String {
    if path.starts_with("root\\") {
        return "game folder (Root)".into();
    }
    let ext = path.rsplit_once('.').map(|(_, e)| e).unwrap_or("");
    match ext {
        "pex" => "scripts".into(),
        "psc" => "script sources".into(),
        "dll" => "SKSE plugins".into(),
        "swf" => "interface (menus)".into(),
        _ => match path.split_once('\\') {
            Some((top, _)) => top.into(),
            None => "top level".into(),
        },
    }
}

fn file_flags(kinds: &BTreeMap<String, usize>) -> Vec<Flag> {
    let mut flags = Vec::new();
    if let Some(n) = kinds.get("scripts") {
        flags.push(warn_flag(format!(
            "{n} scripts: the losing mod's script loses its features, often silently. Each needs an author's patch or \
             a deliberate order."
        )));
    }
    if let Some(n) = kinds.get("SKSE plugins") {
        flags.push(warn_flag(format!("{n} SKSE plugins: make sure the newest build that works on 1.5.97 wins.")));
    }
    if let Some(n) = kinds.get("interface (menus)") {
        flags.push(warn_flag(format!(
            "{n} menus: a menu replaces the other whole. Check that the winner is the one the list wants, built for \
             its SkyUI."
        )));
    }
    flags
}

/// Who changes which record: (overlaps, focus plugins' edits, active plugins read, focus plugins).
fn record_conflicts(
    sources: &[Source],
    in_focus: &[bool],
    loose: &HashMap<String, Vec<usize>>,
    order: &[String],
    official: &HashSet<String>,
    all_paths: bool,
    flags: &mut Vec<Flag>,
) -> (Vec<RecordOverlap>, Vec<PluginEdits>, usize, Vec<String>) {
    // Each active plugin, read from the source whose copy wins.
    let mut plugins: Vec<(String, usize)> = Vec::new();
    for name in order {
        match loose.get(&name.to_ascii_lowercase()).and_then(|o| o.last()) {
            Some(source) => plugins.push((name.clone(), *source)),
            None if official.contains(&name.to_ascii_lowercase()) => {}
            None => flags.push(warn_flag(format!("{name} is active, but no mod has it."))),
        }
    }
    // Plugin names as small numbers, so each record's key stays small.
    let mut origins: Vec<String> = Vec::new();
    let mut origin_ids: HashMap<String, u32> = HashMap::new();
    let mut owners: Owners = HashMap::new();
    let mut edits = Vec::new();
    for (index, (name, source)) in plugins.iter().enumerate() {
        let path = sources[*source].dir.join(name);
        let masters = match plugin::read_header(&path) {
            Ok(h) => h.masters,
            Err(e) => {
                flags.push(warn_flag(format!("Couldn't read {name}: {e}")));
                continue;
            }
        };
        let focus = in_focus[*source];
        // A plugin without masters only adds records: nothing to overlap.
        if masters.is_empty() && !focus {
            continue;
        }
        let master_ids: Vec<u32> = masters
            .iter()
            .map(|m| {
                *origin_ids.entry(m.to_ascii_lowercase()).or_insert_with(|| {
                    origins.push(m.clone());
                    origins.len() as u32 - 1
                })
            })
            .collect();
        let (mut new, mut changes) = (0usize, HashMap::<u32, usize>::new());
        let read = plugin::each_record(&path, |r| {
            if r.origin == master_ids.len() {
                new += 1;
                return;
            }
            let origin = master_ids[r.origin];
            if focus {
                *changes.entry(origin).or_default() += 1;
            }
            owners.entry((origin, r.id)).or_default().push((index, r.signature));
        });
        if let Err(e) = read {
            flags.push(warn_flag(format!("Couldn't read {name}'s records: {e}")));
            continue;
        }
        if focus {
            edits.push(PluginEdits {
                plugin: name.clone(),
                source: sources[*source].name.clone(),
                new,
                changes: changes.into_iter().map(|(o, n)| (origins[o as usize].clone(), n)).collect(),
            });
        }
    }

    let mut overlaps: Overlaps = HashMap::new();
    for ((origin, id), list) in &owners {
        for (a, (loser, _)) in list.iter().enumerate() {
            for (winner, signature) in &list[a + 1..] {
                let (w, l) = (&plugins[*winner], &plugins[*loser]);
                if winner == loser || !(in_focus[w.1] || in_focus[l.1]) {
                    continue;
                }
                if official.contains(&w.0.to_ascii_lowercase()) && official.contains(&l.0.to_ascii_lowercase()) {
                    continue;
                }
                let kind = String::from_utf8_lossy(signature).into_owned();
                let (kinds, records) = overlaps.entry((*winner, *loser)).or_default();
                *kinds.entry(kind.clone()).or_insert(0) += 1;
                records.push(format!("{kind} {}:{id:06X}", origins[*origin as usize]));
            }
        }
    }
    let mut out: Vec<RecordOverlap> = overlaps
        .into_iter()
        .map(|((winner, loser), (kinds, mut records))| {
            records.sort();
            let count = records.len();
            if !all_paths {
                records.truncate(EXAMPLES);
            }
            RecordOverlap { winner: plugins[winner].0.clone(), loser: plugins[loser].0.clone(), count, kinds, records }
        })
        .collect();
    out.sort_by(|a, b| b.count.cmp(&a.count).then_with(|| (&a.winner, &a.loser).cmp(&(&b.winner, &b.loser))));
    let focus_plugins = plugins.iter().filter(|(_, s)| in_focus[*s]).map(|(n, _)| n.clone()).collect();
    (out, edits, plugins.len(), focus_plugins)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bsa::tests::archive;
    use crate::plugin::tests::{plugin_bytes, plugin_with_globals};

    fn write(path: &Path, bytes: &[u8]) {
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, bytes).unwrap();
    }

    /// A lab where B (highest priority) and A both ship a mesh and a script, and both change
    /// Skyrim.esm's global 0x801.
    fn lab_fixture() -> (tempfile::TempDir, Layout) {
        let dir = tempfile::tempdir().unwrap();
        let layout = Layout::new(dir.path());
        let data = layout.stock_game().join("Data");
        write(&data.join("Skyrim.esm"), &plugin_bytes(1, 1.7, &[]));
        write(&data.join("Skyrim - Meshes0.bsa"), &archive(&[("meshes", &["a.nif"])]));
        let mods = layout.mo2_mods();
        write(&mods.join("A/meshes/a.nif"), b"a");
        write(&mods.join("A/meta.ini"), b"[General]");
        write(&mods.join("A/A.esp"), &plugin_with_globals(&["Skyrim.esm"], &[(0x0000_0801, "X")]));
        write(&mods.join("A/A.bsa"), &archive(&[("scripts", &["foo.pex"]), ("textures", &["only.dds"])]));
        write(&mods.join("B/Meshes/A.nif"), b"b");
        write(&mods.join("B/meta.ini"), b"[General]");
        write(&mods.join("B/scripts/foo.pex"), b"b");
        write(&mods.join("B/B.esp"), &plugin_with_globals(&["Skyrim.esm"], &[(0x0000_0801, "X")]));
        let lab = lab::profile(&layout);
        write(&lab.join("modlist.txt"), b"# header\r\n+B\r\n-C\r\n+A\r\n");
        write(&lab.join("plugins.txt"), b"*A.esp\r\n*B.esp\r\n");
        write(&lab.join("loadorder.txt"), b"Skyrim.esm\r\nA.esp\r\nB.esp\r\n");
        (dir, layout)
    }

    #[test]
    fn finds_the_files_and_records_a_mod_shares() {
        let (_dir, layout) = lab_fixture();
        let report = lab(&layout, &Focus::Mods(vec!["a".into()]), false).unwrap();
        assert_eq!(report.focus, ["A"]);
        assert_eq!(report.focus_plugins, ["A.esp"]);
        assert_eq!(report.mods, 2);

        let copy = |m: &str, a: &Option<String>| a.as_ref().map_or(m.to_string(), |a| format!("{m} ({a})"));
        let pairs: Vec<String> = report
            .files
            .iter()
            .map(|f| {
                format!("{} > {}: {}", copy(&f.winner, &f.winner_archive), copy(&f.loser, &f.loser_archive), f.count)
            })
            .collect();
        // The mesh: B's loose copy wins over A's. The script: B's loose copy wins over A's BSA.
        // The game's BSA loses too, but that pair doesn't involve A.
        assert_eq!(pairs, ["B > A: 1", "B > A (A.bsa): 1"]);
        assert_eq!(report.files[1].paths, ["scripts\\foo.pex"]);
        assert!(report.files[1].flags.iter().any(|f| f.message.contains("1 scripts")));
        assert!(report.files[0].flags.is_empty());

        assert_eq!(report.records.len(), 1);
        let overlap = &report.records[0];
        assert_eq!((&overlap.winner[..], &overlap.loser[..], overlap.count), ("B.esp", "A.esp", 1));
        assert_eq!(overlap.records, ["GLOB Skyrim.esm:000801"]);
        assert_eq!(report.edits.len(), 1);
        assert_eq!(report.edits[0].new, 1); // its keyword
        assert_eq!(report.edits[0].changes.get("Skyrim.esm"), Some(&1));
    }

    #[test]
    fn checks_the_game_files_a_mod_replaces_and_unloaded_archives() {
        let (_dir, layout) = lab_fixture();
        // A's BSA loads only with A.esp active.
        write(&lab::profile(&layout).join("plugins.txt"), b"A.esp\r\n*B.esp\r\n");
        let report = lab(&layout, &Focus::Mods(vec!["B".into()]), false).unwrap();
        let game = report.files.iter().find(|f| f.loser == GAME).unwrap();
        assert_eq!((&game.winner[..], game.loser_archive.as_deref()), ("B", Some("Skyrim - Meshes0.bsa")));
        // With A.esp off, A.bsa isn't loaded: B's script wins over nothing.
        assert!(!report.files.iter().any(|f| f.loser_archive.as_deref() == Some("A.bsa")));
        assert!(report.records.is_empty());

        let report = lab(&layout, &Focus::Mods(vec!["A".into()]), false).unwrap();
        assert!(report.flags.iter().any(|f| f.message.contains("A.bsa in A isn't loaded")));
    }

    #[test]
    fn names_the_mods_it_knows_and_reports_overwrite() {
        let (_dir, layout) = lab_fixture();
        assert!(lab(&layout, &Focus::Mods(vec!["C".into()]), false).is_err()); // disabled
        assert!(lab(&layout, &Focus::Trial, false).is_err()); // no trial mods
        write(&layout.mo2().join("overwrite/SKSE/Plugins/log.txt"), b"x");
        let report = lab(&layout, &Focus::All, true).unwrap();
        assert_eq!(report.focus, ["A", "B", OVERWRITE]);
        assert!(report.flags.iter().any(|f| f.message.starts_with("Overwrite isn't empty (1 files)")));
        // Everything is in focus: the game's BSA losing to B shows too.
        assert!(report.files.iter().any(|f| f.loser == GAME));
    }
}
