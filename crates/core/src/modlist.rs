//! Installs the curated mod list ([`crate::manifest`]) into the portable MO2 instance.
//!
//! For each mod: a Nexus Premium download link (or a URL source's link) → the archive cached in
//! `Downloads/Nexus/` (`Downloads/Url/`) → size check (and BLAKE3, when the manifest has one) → extract →
//! copy its data folder to `MO2/mods/<name>/` with a `meta.ini`, leaving out its `hide` files. On a
//! curator's PC, the lab's copy in MO2's downloads goes into the cache instead of a download, when its
//! BLAKE3 is the list's ([`reuse_lab_archive`]). A bundled mod's files come from the manifest itself.
//! Then the profile's `modlist.txt`, `plugins.txt` and `loadorder.txt` are written from the manifest, and
//! `.sovngarde/modlist.lock.json` records what is installed, so the next run only
//! touches mods that changed.
//!
//! Load order is pinned by the manifest, never computed on the user's machine (see
//! "Load order" in docs/MODLIST.md).

use std::collections::HashMap;
use std::io::Read;
use std::path::{Path, PathBuf};

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

use crate::archive;
use crate::constants::{SKSE_MOD, SKSE_VERSION};
use crate::download;
use crate::error::IoContext;
use crate::events::StepContext;
use crate::fomod;
use crate::game;
use crate::manifest::{self, GameTarget, Install, ListOption, Manifest, ManifestMod, Source};
use crate::mo2;
use crate::nexus;
use crate::rootbuilder;
use crate::workspace::Layout;
use crate::{Error, Result};

/// Plugins the game always loads first, in this order, before the ones in `Skyrim.ccc`.
pub const BASE_MASTERS: [&str; 5] = ["Skyrim.esm", "Update.esm", "Dawnguard.esm", "HearthFires.esm", "Dragonborn.esm"];

/// Top-level folders that mark a mod's data root.
const DATA_DIRS: [&str; 17] = [
    "skse",
    "interface",
    "scripts",
    "meshes",
    "textures",
    "sound",
    "music",
    "strings",
    "seq",
    "video",
    "shadersfx",
    // Community Shaders and its features.
    "shaders",
    "lodsettings",
    "grass",
    "dialogueviews",
    "source",
    "calientetools",
];
/// Top-level files that mark a mod's data root.
const DATA_EXTS: [&str; 4] = ["esp", "esm", "esl", "bsa"];
/// Endings of the INIs that SKSE frameworks read from the top of Data: Base Object Swapper, Spell Perk Item
/// Distributor and Keyword Item Distributor. Some mods are only one of these.
const DATA_INI_ENDINGS: [&str; 3] = ["_swap.ini", "_distr.ini", "_kid.ini"];
/// Files that may sit next to a wrapper folder without being mod data.
const DOC_EXTS: [&str; 9] = ["txt", "md", "pdf", "png", "jpg", "jpeg", "url", "html", "htm"];

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Lockfile {
    pub name: String,
    pub version: String,
    pub installed_at: DateTime<Utc>,
    pub mods: Vec<LockedMod>,
    pub plugins: Vec<String>,
    /// Set while an install or update to this list version runs; an interrupted one leaves it set.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub updating_to: Option<String>,
    /// The installed list's settings ([`crate::listoptions`]), which Sovngarde writes at every Play.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub options: Vec<ListOption>,
    /// Options the last update added or changed that the player hasn't looked at in Game options yet.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub options_unseen: Vec<String>,
}

/// The options an update adds or changes, by id: what the player should look at. A first install has none to
/// point out: the player picks them while setting up. An option with one choice has nothing to look at.
pub fn changed_options(previous: Option<&Lockfile>, offered: &[ListOption]) -> Vec<String> {
    let Some(previous) = previous.filter(|p| !p.version.is_empty()) else { return Vec::new() };
    offered
        .iter()
        .filter(|o| o.shown())
        .filter(|o| {
            previous.options_unseen.contains(&o.id)
                || !previous.options.iter().any(|old| old.id == o.id && old.same_effect(o))
        })
        .map(|o| o.id.clone())
        .collect()
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LockedMod {
    pub id: String,
    /// Folder under `MO2/mods/`.
    pub folder: String,
    pub source: Source,
    pub version: String,
    /// BLAKE3 of the archive that was installed (a bundled mod: of its files, [`manifest::bundle_hash`]).
    pub blake3: String,
    pub files: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum ModState {
    Installed,
    /// Installed, but the list now pins another file or folder name.
    Changed,
    Pending,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ModView {
    pub id: String,
    pub name: String,
    pub why: String,
    pub version: String,
    pub size: u64,
    /// The Nexus mod and file. `None`: a file from a link, or the list's own files.
    pub mod_id: Option<u64>,
    pub file_id: Option<u64>,
    /// The mod's Nexus page. `None` for other sources.
    pub page_url: Option<String>,
    pub source: SourceKind,
    pub state: ModState,
}

/// Where a mod's files come from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum SourceKind {
    Nexus,
    /// A link outside Nexus.
    Url,
    /// The list's own files, inside the manifest.
    Bundled,
}

/// The list and how much of it is installed. Shown by the Mod list stage.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ModlistStatus {
    pub name: String,
    pub version: String,
    pub channel: String,
    pub game: GameTarget,
    pub mods: Vec<ModView>,
    pub plugins: Vec<String>,
    pub total_size: u64,
    /// Bytes the step will download: mods not installed yet or changed whose archive isn't on this PC already
    /// ([`archive_on_pc`]).
    pub download_size: u64,
    /// List version recorded in the lockfile.
    pub installed_version: Option<String>,
    /// The lockfile matches the list, every mod is installed, Bethesda's plugins are cleaned as the list says, and
    /// PGPatcher's output matches the mods.
    pub up_to_date: bool,
    /// All of that but PGPatcher's output: what the `modlist` step installs is there. Not sent to the app.
    #[serde(skip)]
    pub mods_current: bool,
    /// Bethesda's plugins the list cleans, each with its state (`crate::clean::view`). None: the list cleans none.
    pub clean: Option<crate::clean::CleanView>,
    /// PGPatcher's run after the mods (`crate::pgpatcher::view`). None: the list doesn't run it.
    pub pgpatcher: Option<crate::pgpatcher::View>,
}

#[derive(Debug, Clone, Default)]
pub struct InstallReport {
    pub installed: usize,
    pub kept: usize,
    pub removed: usize,
}

pub fn lock_path(layout: &Layout) -> PathBuf {
    layout.internal().join("modlist.lock.json")
}

pub fn load_lock(layout: &Layout) -> Option<Lockfile> {
    let raw = std::fs::read_to_string(lock_path(layout)).ok()?;
    serde_json::from_str(&raw).ok()
}

pub(crate) fn save_lock(layout: &Layout, lock: &Lockfile) -> Result<()> {
    let path = lock_path(layout);
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).at(parent)?;
    }
    std::fs::write(&path, serde_json::to_string_pretty(lock)? + "\n").at(&path)
}

/// A list is installed and whole: an install finished, none was interrupted since, and every mod folder is there.
/// It may be an older version than the one the app offers: that's an update, not a broken install.
pub fn is_installed(layout: &Layout) -> bool {
    load_lock(layout).is_some_and(|lock| {
        !lock.version.is_empty()
            && lock.updating_to.is_none()
            && lock.mods.iter().all(|m| layout.mo2_mods().join(&m.folder).is_dir())
    })
}

fn mod_state(layout: &Layout, lock: Option<&Lockfile>, m: &ManifestMod) -> ModState {
    match lock.and_then(|l| l.mods.iter().find(|x| x.id == m.id)) {
        Some(locked) if layout.mo2_mods().join(&locked.folder).is_dir() => {
            // A bundled mod's source names its folder only: its files' hash says whether they changed.
            let same_files = !matches!(m.source, Source::Bundled(_)) || m.blake3.as_deref() == Some(&locked.blake3);
            if locked.source == m.source && locked.folder == m.name && same_files {
                ModState::Installed
            } else {
                ModState::Changed
            }
        }
        _ => ModState::Pending,
    }
}

pub fn status(layout: &Layout, manifest: &Manifest) -> ModlistStatus {
    let lock = load_lock(layout);
    let states: Vec<ModState> = manifest.mods.iter().map(|m| mod_state(layout, lock.as_ref(), m)).collect();
    let mods: Vec<ModView> = manifest
        .mods
        .iter()
        .zip(&states)
        .map(|(m, state)| ModView {
            id: m.id.clone(),
            name: m.name.clone(),
            why: m.why.clone(),
            version: m.version.clone(),
            size: m.size,
            mod_id: m.nexus().map(|f| f.mod_id),
            file_id: m.nexus().map(|f| f.file_id),
            page_url: m.page_url(),
            source: match m.source {
                Source::Nexus(_) => SourceKind::Nexus,
                Source::Url(_) => SourceKind::Url,
                Source::Bundled(_) => SourceKind::Bundled,
            },
            state: *state,
        })
        .collect();
    let mut lab = None;
    let mut download_size = 0;
    for (m, state) in manifest.mods.iter().zip(&states) {
        if *state != ModState::Installed && !archive_on_pc(layout, m, &mut lab) {
            download_size += m.download_size();
        }
    }
    let mods_current = lock
        .as_ref()
        .is_some_and(|l| l.name == manifest.name && l.version == manifest.version && l.plugins == manifest.plugins)
        && mods.iter().all(|m| m.state == ModState::Installed)
        && crate::clean::is_current(layout, manifest.clean.as_ref());
    let pgpatcher = crate::pgpatcher::view(layout, manifest.pgpatcher.as_ref());
    let up_to_date = mods_current && pgpatcher.as_ref().is_none_or(|p| p.current);
    ModlistStatus {
        name: manifest.name.clone(),
        version: manifest.version.clone(),
        channel: manifest.channel.clone(),
        game: manifest.game.clone(),
        mods,
        plugins: manifest.plugins.clone(),
        total_size: manifest.total_size(),
        download_size,
        installed_version: lock.map(|l| l.version),
        up_to_date,
        mods_current,
        clean: crate::clean::view(layout, manifest.clean.as_ref()),
        pgpatcher,
    }
}

/// Install (or update to) `manifest`. `api_key` is only used for mods whose archive is
/// not in the download cache yet.
pub fn install(ctx: &StepContext, layout: &Layout, manifest: &Manifest, api_key: &str) -> Result<InstallReport> {
    std::fs::create_dir_all(layout.mo2_mods()).at(layout.mo2_mods())?;
    let previous = load_lock(layout);
    let mut report = InstallReport::default();
    let mut lock = previous.clone().unwrap_or_else(|| Lockfile {
        name: manifest.name.clone(),
        version: String::new(),
        installed_at: Utc::now(),
        mods: Vec::new(),
        plugins: Vec::new(),
        updating_to: None,
        options: Vec::new(),
        options_unseen: Vec::new(),
    });
    lock.updating_to = Some(manifest.version.clone());
    save_lock(layout, &lock)?;

    // Mods that left the list, or whose folder name changed.
    for old in previous.iter().flat_map(|p| &p.mods) {
        if manifest.mods.iter().any(|m| m.id == old.id && m.name == old.folder) {
            continue;
        }
        let dir = layout.mo2_mods().join(&old.folder);
        if manifest::is_safe_name(&old.folder) && dir.is_dir() {
            std::fs::remove_dir_all(&dir).at(&dir)?;
        }
        mo2::remove_mod(layout, &old.folder)?;
        lock.mods.retain(|l| l.id != old.id);
        save_lock(layout, &lock)?;
        ctx.info(format!("Removed {} (no longer in the list)", old.folder));
        report.removed += 1;
    }

    // Bethesda's dirty plugins, cleaned into their own mod (decision 0002). Problems are warnings.
    crate::clean::apply(ctx, layout, manifest.clean.as_ref(), &layout.profile())?;

    let total = manifest.mods.len();
    for (i, m) in manifest.mods.iter().enumerate() {
        ctx.check_cancelled()?;
        let label = format!("[{}/{total}] {} {}", i + 1, m.name, m.version);
        if mod_state(layout, previous.as_ref(), m) == ModState::Installed {
            ctx.info(format!("{label} — already installed"));
            report.kept += 1;
            continue;
        }
        ctx.info(label);
        let entry = install_mod(ctx, layout, manifest, m, api_key)?;
        lock.mods.retain(|l| l.id != entry.id);
        lock.mods.push(entry);
        save_lock(layout, &lock)?;
        report.installed += 1;
    }

    order_mods(layout, manifest)?;
    write_load_order(layout, &manifest.plugins)?;
    for plugin in &manifest.plugins {
        if !manifest.mods.iter().any(|m| layout.mo2_mods().join(&m.name).join(plugin).is_file()) {
            ctx.warn(format!("{plugin} is in the load order, but no mod in the list contains it"));
        }
    }
    ctx.info(format!("Load order: {} list plugins after the base game and Creation Club", manifest.plugins.len()));

    lock.mods.sort_by_key(|l| manifest.mods.iter().position(|m| m.id == l.id));
    lock.name = manifest.name.clone();
    lock.version = manifest.version.clone();
    lock.plugins = manifest.plugins.clone();
    lock.installed_at = Utc::now();
    lock.updating_to = None;
    lock.options_unseen = changed_options(previous.as_ref(), &manifest.options);
    lock.options = manifest.options.clone();
    save_lock(layout, &lock)?;
    Ok(report)
}

/// Lowest priority first: each mod goes on top, so the last one wins conflicts. With sections, each
/// section's separator goes in first, so it sits under its mods in MO2. SKSE64 (the `skse` step's mod)
/// joins the first section, so no mod is left outside a section.
fn order_mods(layout: &Layout, manifest: &Manifest) -> Result<()> {
    if manifest.sections.is_empty() {
        for m in &manifest.mods {
            mo2::enable_mod(layout, &m.name)?;
        }
    } else {
        let name_of = |id: &str| manifest.mods.iter().find(|m| m.id == id).map(|m| m.name.as_str());
        let skse = mo2::read_modlist(layout).iter().any(|m| m.managed && m.name == SKSE_MOD);
        for (i, section) in manifest.sections.iter().enumerate() {
            mo2::add_separator(layout, &section.name)?;
            if i == 0 && skse {
                mo2::enable_mod(layout, SKSE_MOD)?;
            }
            for name in section.mods.iter().filter_map(|id| name_of(id)) {
                mo2::enable_mod(layout, name)?;
            }
        }
    }
    let keep: Vec<String> = manifest.sections.iter().map(|s| s.name.clone()).collect();
    mo2::remove_stale_separators(layout, &keep)?;
    // On only while the far ground is made (`crate::lod`): its plugin must not be in the game.
    if let Some(m) = manifest.ground_only() {
        mo2::set_mods_enabled_in(&layout.profile(), &[(m.name.clone(), false)])?;
    }
    Ok(())
}

fn install_mod(
    ctx: &StepContext,
    layout: &Layout,
    manifest: &Manifest,
    m: &ManifestMod,
    api_key: &str,
) -> Result<LockedMod> {
    let target = layout.mo2_mods().join(&m.name);
    if let Source::Bundled(folder) = &m.source {
        let files = write_bundled(manifest, folder, &target)?;
        write_meta(&target, manifest, m, None)?;
        ctx.success(format!("Installed {} {} ({files} files from the list)", m.name, m.version));
        return Ok(LockedMod {
            id: m.id.clone(),
            folder: m.name.clone(),
            source: m.source.clone(),
            version: m.version.clone(),
            blake3: m.blake3.clone().unwrap_or_default(),
            files,
        });
    }
    let archive_path = cached_archive(layout, m);
    // The lab's copy is checked before it's used: its BLAKE3 needn't be read a second time.
    let mut checked = None;
    if std::fs::metadata(&archive_path).is_ok_and(|meta| meta.len() == m.size) {
        ctx.info(format!("Using the downloaded archive of {}", m.name));
    } else if let Some(hash) = reuse_lab_archive(ctx, layout, m, &archive_path)? {
        checked = Some(hash);
    } else {
        match &m.source {
            Source::Nexus(file) => {
                ctx.progress(None, format!("Asking Nexus Mods for {}", m.name));
                let url = nexus::download_link(api_key, file.mod_id, file.file_id)?;
                download::download_file(ctx, &url, &archive_path, Some(m.size))?;
            }
            Source::Url(url) => download::download_file(ctx, &url.link, &archive_path, Some(m.size))?,
            Source::Bundled(_) => unreachable!("bundled mods have no archive"),
        }
    }

    let hash = match checked {
        Some(hash) => hash,
        None => check_archive(ctx, m, &archive_path)?,
    };

    ctx.progress(None, format!("Extracting {}", m.name));
    let facts = list_facts(layout, manifest, &m.id);
    let files = unpack(layout, &archive_path, &m.install, &facts, &target, &m.name, &m.id, Hidden::LeftOut)?;
    write_meta(&target, manifest, m, Some(&archive_path))?;
    ctx.success(format!("Installed {} {} ({files} files)", m.name, m.version));
    Ok(LockedMod {
        id: m.id.clone(),
        folder: m.name.clone(),
        source: m.source.clone(),
        version: m.version.clone(),
        blake3: hash,
        files,
    })
}

/// Check the cached archive's size and the list's BLAKE3, if it has one. A wrong archive is dropped, so the
/// next run downloads it again. Returns its BLAKE3.
fn check_archive(ctx: &StepContext, m: &ManifestMod, archive_path: &Path) -> Result<String> {
    ctx.progress(None, format!("Checking {}", m.name));
    let size = std::fs::metadata(archive_path).at(archive_path)?.len();
    if size != m.size {
        let _ = std::fs::remove_file(archive_path);
        return Err(Error::Other(format!("{}: downloaded {size} bytes, expected {}", m.name, m.size)));
    }
    let hash = hash_file(archive_path)?;
    if let Some(expected) = &m.blake3
        && !expected.eq_ignore_ascii_case(&hash)
    {
        let _ = std::fs::remove_file(archive_path);
        return Err(Error::Other(format!(
            "{}: the archive does not match the list's checksum. Run the step again; if it keeps failing, \
             the file changed on Nexus Mods and the list needs an update.",
            m.name
        )));
    }
    Ok(hash)
}

/// The lab's copy of a mod's archive, in MO2's downloads: where `curate get` puts it. A Nexus file is found
/// through its `.meta`, a link's file by its name. None for the list's own files, and on a player's PC, which
/// has no lab.
fn lab_archive(layout: &Layout, m: &ManifestMod) -> Option<PathBuf> {
    match &m.source {
        Source::Nexus(file) => crate::curate::local_archive(layout, file.mod_id, file.file_id),
        Source::Url(url) => crate::curate::local_url_archive(layout, url),
        Source::Bundled(_) => None,
    }
}

/// The step won't download `m`'s archive: the cache has it with the list's size, or the lab has a copy with that
/// size and the list a BLAKE3 to check it against ([`reuse_lab_archive`]). Sizes only: a status reads no archive,
/// so a lab copy whose BLAKE3 turns out wrong is still downloaded. `lab` holds MO2's Nexus downloads, read the
/// first time a mod needs them.
fn archive_on_pc(layout: &Layout, m: &ManifestMod, lab: &mut Option<HashMap<(u64, u64), PathBuf>>) -> bool {
    let has_size = |p: &Path| std::fs::metadata(p).is_ok_and(|meta| meta.len() == m.size);
    if matches!(m.source, Source::Bundled(_)) {
        return false; // In the manifest: nothing to download.
    }
    if has_size(&cached_archive(layout, m)) {
        return true;
    }
    if m.blake3.is_none() {
        return false;
    }
    let copy = match &m.source {
        Source::Nexus(file) => {
            lab.get_or_insert_with(|| crate::curate::local_archives(layout)).get(&(file.mod_id, file.file_id)).cloned()
        }
        _ => lab_archive(layout, m),
    };
    copy.is_some_and(|p| has_size(&p))
}

/// On a curator's PC, put the lab's copy of the archive ([`lab_archive`]) in the installer's cache at `cache`
/// instead of downloading it again. Only a copy with the list's size and BLAKE3 counts: without a BLAKE3 in the
/// list, the step downloads as before. The cache gets a hard link to the lab's file, or a copy where a link
/// can't be made (another drive). The lab's file is never moved, deleted or written: the installer only reads a
/// cached archive or deletes its own entry, and a download goes to a `.part` file that replaces the entry.
/// Returns the archive's BLAKE3 when the lab's copy is used.
fn reuse_lab_archive(ctx: &StepContext, layout: &Layout, m: &ManifestMod, cache: &Path) -> Result<Option<String>> {
    let Some(expected) = m.blake3.as_deref() else {
        return Ok(None);
    };
    let Some(lab) = lab_archive(layout, m).filter(|p| std::fs::metadata(p).is_ok_and(|meta| meta.len() == m.size))
    else {
        return Ok(None);
    };
    let file_name = lab.file_name().unwrap_or_default().to_string_lossy().into_owned();
    ctx.progress(None, format!("Checking the lab's archive of {}", m.name));
    match hash_file(&lab) {
        Ok(hash) if hash.eq_ignore_ascii_case(expected) => {
            if let Some(parent) = cache.parent() {
                std::fs::create_dir_all(parent).at(parent)?;
            }
            // An archive of another size in the cache is an unfinished or stale download.
            let _ = std::fs::remove_file(cache);
            if std::fs::hard_link(&lab, cache).is_err() {
                std::fs::copy(&lab, cache).at(cache)?;
            }
            ctx.info(format!("Using the lab's archive of {} ({file_name} in MO2's downloads)", m.name));
            Ok(Some(hash))
        }
        Ok(_) => {
            ctx.info(format!("{file_name} in MO2's downloads doesn't match the list's BLAKE3: not using it"));
            Ok(None)
        }
        Err(e) => {
            ctx.info(format!("Couldn't read {file_name} in MO2's downloads ({e}): not using it"));
            Ok(None)
        }
    }
}

/// Where the installer keeps a mod's archive: `Downloads/Nexus/<id>-<file>.archive`, or for a URL source
/// `Downloads/Url/<id>-<BLAKE3's start>.archive`.
pub fn cached_archive(layout: &Layout, m: &ManifestMod) -> PathBuf {
    match &m.source {
        Source::Nexus(file) => layout.downloads().join("Nexus").join(format!("{}-{}.archive", m.id, file.file_id)),
        _ => {
            let hash = m.blake3.as_deref().unwrap_or_default();
            layout.downloads().join("Url").join(format!("{}-{}.archive", m.id, &hash[..hash.len().min(16)]))
        }
    }
}

/// Write a bundled mod's files from the manifest into `target`, replacing what was there. Returns how many.
pub(crate) fn write_bundled(manifest: &Manifest, folder: &str, target: &Path) -> Result<u64> {
    reset_dir(target)?;
    let mut files = 0;
    for file in manifest.bundled_files(folder) {
        let path = target.join(file.split().1);
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).at(parent)?;
        }
        std::fs::write(&path, file.bytes()?).at(&path)?;
        files += 1;
    }
    rootbuilder::check_mod(target).map_err(|e| Error::Archive(format!("{folder}: {e}")))?;
    Ok(files)
}

/// What [`unpack`] does with the files an install's `hide` names.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Hidden {
    /// The list's install: they stay out of the mod folder.
    LeftOut,
    /// The lab: renamed to `<name>.mohidden`, as MO2 hides a file, so the curator can see and undo it.
    MoHidden,
}

/// MO2's suffix for a hidden file: its virtual Data folder leaves it out.
pub const MOHIDDEN: &str = ".mohidden";

/// Extract `archive_path` and build the MO2 mod folder `target` from it, replacing what was there.
/// A plain install copies the data folder, and the `game_root` folder into `Root/`. A FOMOD install
/// runs the archive's installer with the recorded choices, checked against `facts`. Then the files the
/// install's `hide` names go, as `hidden` says. `label` names the mod in errors; `staging` names its
/// extraction folder. Returns how many files the mod has (hidden ones aside).
#[allow(clippy::too_many_arguments)]
pub(crate) fn unpack(
    layout: &Layout,
    archive_path: &Path,
    install: &Install,
    facts: &fomod::Facts,
    target: &Path,
    label: &str,
    staging: &str,
    hidden: Hidden,
) -> Result<u64> {
    let staging = layout.downloads().join("_extract").join(staging);
    let _ = std::fs::remove_dir_all(&staging);
    archive::extract(archive_path, &staging)?;
    let fail = |e: String| Error::Archive(format!("{label}: {e}"));
    let files = match install {
        Install::Plain { data, game_root, .. } => {
            copy_plain(&staging, data.as_deref(), game_root.as_deref(), target, fail)?
        }
        Install::Fomod { choices, .. } => {
            let (root, run) = fomod_run(&staging, choices, facts).map_err(fail)?;
            if !run.problems.is_empty() {
                return Err(fail(format!("its FOMOD choices don't fit the installer: {}", run.problems.join("; "))));
            }
            reset_dir(target)?;
            fomod::install(&root, &run, target)?
        }
    };
    let _ = std::fs::remove_dir_all(&staging);
    // A pattern that hides nothing fails the install, and no half-made folder stays behind.
    let hid = match hide_files(target, install.hide(), hidden) {
        Ok(hid) => hid,
        Err(e) => {
            let _ = std::fs::remove_dir_all(target);
            return Err(fail(e));
        }
    };
    rootbuilder::check_mod(target).map_err(fail)?;
    Ok(files - hid)
}

/// Hide the files of the mod folder `dir` that a pattern matches ([`manifest::hide_matches`]). Each pattern must
/// match a file: one that matches nothing is out of date. Returns how many files went.
pub(crate) fn hide_files(dir: &Path, patterns: &[String], hidden: Hidden) -> std::result::Result<u64, String> {
    if patterns.is_empty() {
        return Ok(0);
    }
    let files: Vec<(PathBuf, String)> = walkdir::WalkDir::new(dir)
        .into_iter()
        .flatten()
        .filter(|e| e.file_type().is_file())
        .filter_map(|e| {
            let rel = e.path().strip_prefix(dir).ok()?.to_string_lossy().replace('\\', "/");
            let hidden_already = rel.to_lowercase().ends_with(MOHIDDEN);
            (!hidden_already && !rel.eq_ignore_ascii_case("meta.ini")).then(|| (e.path().to_path_buf(), rel))
        })
        .collect();
    // Every pattern is checked before a file moves.
    let unused: Vec<&str> = patterns
        .iter()
        .filter(|p| !files.iter().any(|(_, rel)| manifest::hide_matches(p, rel)))
        .map(String::as_str)
        .collect();
    if !unused.is_empty() {
        return Err(format!("hide matches no file: {} (the archive changed? update `hide`)", unused.join(", ")));
    }
    let mut gone = 0;
    for pattern in patterns {
        for (path, _) in files.iter().filter(|(_, rel)| manifest::hide_matches(pattern, rel)) {
            if !path.exists() {
                continue; // Another pattern took it.
            }
            let result = match hidden {
                Hidden::LeftOut => std::fs::remove_file(path),
                Hidden::MoHidden => {
                    let mut to = path.as_os_str().to_owned();
                    to.push(MOHIDDEN);
                    std::fs::rename(path, PathBuf::from(to))
                }
            };
            result.map_err(|e| format!("couldn't hide {}: {e}", path.display()))?;
            gone += 1;
        }
    }
    Ok(gone)
}

/// Find, read and run the FOMOD installer in an extracted archive.
pub(crate) fn fomod_run(
    staging: &Path,
    choices: &[manifest::FomodChoice],
    facts: &fomod::Facts,
) -> std::result::Result<(PathBuf, fomod::Run), String> {
    let root = fomod::find_root(staging)
        .ok_or("the archive has no FOMOD installer (fomod/ModuleConfig.xml): install it as a plain archive")?;
    let installer = fomod::load(&root).map_err(|e| match e {
        Error::Archive(message) => message,
        other => other.to_string(),
    })?;
    let run = fomod::run(&installer, choices, facts);
    Ok((root, run))
}

/// `modlist build --hash`: pin each archive found on this PC (the installer's cache, or MO2's downloads
/// through `curate get`) with the size the list has. It records the archive's BLAKE3, and runs a FOMOD
/// mod's installer with its choices, so choices that no longer fit fail the build. An archive that
/// doesn't match a BLAKE3 the list already has fails it too. Returns one line per mod.
pub fn pin_archives(layout: &Layout, manifest: &mut Manifest) -> Result<Vec<String>> {
    let (mut lines, mut problems) = (Vec::new(), Vec::new());
    for i in 0..manifest.mods.len() {
        let m = manifest.mods[i].clone();
        if matches!(m.source, Source::Bundled(_)) {
            lines.push(format!("{}: the list's own files, pinned by the build", m.id));
            continue;
        }
        let found = [Some(cached_archive(layout, &m)), lab_archive(layout, &m)]
            .into_iter()
            .flatten()
            .find(|p| std::fs::metadata(p).is_ok_and(|meta| meta.len() == m.size));
        let Some(archive) = found else {
            let get = match &m.source {
                Source::Nexus(file) => format!("sovngarde curate get {} {}", file.mod_id, file.file_id),
                Source::Url(url) => format!("sovngarde curate get --url {}", url.link),
                Source::Bundled(_) => unreachable!(),
            };
            lines.push(format!("{}: not on this PC, not pinned (`{get}` downloads it)", m.id));
            continue;
        };
        let hash = hash_file(&archive)?;
        if m.blake3.as_ref().is_some_and(|old| !old.eq_ignore_ascii_case(&hash)) {
            problems.push(format!("{}: {} doesn't match the list's BLAKE3", m.id, archive.display()));
            continue;
        }
        manifest.mods[i].blake3 = Some(hash);
        let needs_run = matches!(m.install, Install::Fomod { .. }) || !m.install.hide().is_empty();
        if !needs_run {
            lines.push(format!("{}: pinned", m.id));
            continue;
        }
        // Install it in a scratch folder: the FOMOD choices must fit, and each `hide` pattern must match a file.
        let scratch = layout.downloads().join("_extract").join(format!("pin-{}-mod", m.id));
        let facts = list_facts(layout, manifest, &m.id);
        let staging = format!("pin-{}", m.id);
        let checked = unpack(layout, &archive, &m.install, &facts, &scratch, &m.id, &staging, Hidden::LeftOut);
        let _ = std::fs::remove_dir_all(&scratch);
        match checked {
            Ok(files) if matches!(m.install, Install::Fomod { .. }) => {
                lines.push(format!("{}: pinned; its FOMOD choices install {files} files", m.id))
            }
            Ok(files) => lines.push(format!("{}: pinned; {files} files once its hidden files are out", m.id)),
            Err(e) => problems.push(match e {
                Error::Archive(message) => message,
                other => format!("{}: {other}", m.id),
            }),
        }
    }
    if problems.is_empty() { Ok(lines) } else { Err(Error::Precondition(problems.join("\n"))) }
}

/// What a FOMOD installer's conditions see for the list's mod `id`: the list's game version, SKSE, the
/// list's whole load order (every plugin enabled), and the Stock Game's Data plus the mods below it. The
/// same on every PC, so every player gets the same files.
pub fn list_facts(layout: &Layout, manifest: &Manifest, id: &str) -> fomod::Facts {
    let mut active_plugins = primary_plugins(layout);
    active_plugins.extend(creation_club_extras(layout));
    active_plugins.extend(manifest.plugins.iter().cloned());
    let mut data_dirs = vec![layout.stock_game().join("Data"), layout.mo2_mods().join(SKSE_MOD)];
    data_dirs.extend(manifest.mods.iter().take_while(|m| m.id != id).map(|m| layout.mo2_mods().join(&m.name)));
    fomod::Facts {
        game_version: manifest.game.version.clone(),
        script_extender: Some(SKSE_VERSION.into()),
        active_plugins,
        data_dirs,
    }
}

/// An empty folder at `dir`.
fn reset_dir(dir: &Path) -> Result<()> {
    if dir.exists() {
        std::fs::remove_dir_all(dir).at(dir)?;
    }
    std::fs::create_dir_all(dir).at(dir)
}

fn copy_plain(
    staging: &Path,
    data: Option<&str>,
    game_root: Option<&str>,
    target: &Path,
    fail: impl Fn(String) -> Error,
) -> Result<u64> {
    // A mod with only `gameRoot` has no data files.
    let data_dir =
        if data.is_none() && game_root.is_some() { None } else { Some(data_root(staging, data).map_err(&fail)?) };
    let game_root_dir = match game_root {
        Some(path) => {
            let dir = staging.join(path);
            if !dir.is_dir() {
                return Err(fail(format!("the archive has no folder '{path}'")));
            }
            Some(dir)
        }
        None => None,
    };

    reset_dir(target)?;
    let mut files = 0;
    if let Some(dir) = &data_dir {
        files += archive::copy_dir_filtered(dir, target, |rel| !is_installer_file(rel))?;
    }
    if let Some(dir) = &game_root_dir {
        files += archive::copy_dir_filtered(dir, &target.join(rootbuilder::ROOT_DIR), |rel| !is_installer_file(rel))?;
    }
    Ok(files)
}

/// Vortex's note for its own installer (Engine Fixes' preloader has one).
const VORTEX_NOTE: &str = "vortex_override_instructions.json";

/// A file for an installer, not for the game: the FOMOD folder, or Vortex's note.
fn is_installer_file(rel: &Path) -> bool {
    rel.components().next().is_some_and(|c| c.as_os_str().eq_ignore_ascii_case("fomod"))
        || rel.file_name().is_some_and(|name| name.eq_ignore_ascii_case(VORTEX_NOTE))
}

/// The folder inside an extracted archive that becomes the MO2 mod folder: it maps onto
/// the game's `Data` folder, and a `Root/` folder in it goes to Root Builder.
fn data_root(staging: &Path, data: Option<&str>) -> std::result::Result<PathBuf, String> {
    if let Some(path) = data {
        let dir = staging.join(path);
        return if dir.is_dir() { Ok(dir) } else { Err(format!("the archive has no folder '{path}'")) };
    }
    let mut dir = staging.to_path_buf();
    for _ in 0..4 {
        if dir.join("fomod").join("ModuleConfig.xml").is_file() {
            return Err("this archive has a FOMOD installer: install it with its choices (kind = \"fomod\"; \
                        `sovngarde curate fomod <mod> <file>` lists them)"
                .into());
        }
        let (dirs, files) = list_dir(&dir);
        // Already arranged for Root Builder: data files at this level, root files in Root/.
        if dirs.iter().any(|d| file_name_is(d, rootbuilder::ROOT_DIR)) {
            return Ok(dir);
        }
        if let Some(data) = dirs.iter().find(|d| file_name_is(d, "data"))
            && looks_like_data(data)
        {
            return Ok(data.clone());
        }
        if looks_like_data(&dir) {
            return Ok(dir);
        }
        let wrappers: Vec<&PathBuf> = dirs.iter().filter(|d| !file_name_is(d, "fomod")).collect();
        let only_docs = files.iter().all(|f| has_ext(f, &DOC_EXTS));
        match wrappers.as_slice() {
            [single] if only_docs => dir = (*single).clone(),
            _ => break,
        }
    }
    Err("could not find the mod's data files in the archive; set `data` (or `game_root` for files that go next \
         to SkyrimSE.exe) in its TOML file"
        .into())
}

fn looks_like_data(dir: &Path) -> bool {
    let (dirs, files) = list_dir(dir);
    files.iter().any(|f| has_ext(f, &DATA_EXTS) || is_framework_ini(f))
        || dirs.iter().any(|d| DATA_DIRS.iter().any(|n| file_name_is(d, n)))
}

fn is_framework_ini(path: &Path) -> bool {
    path.file_name()
        .and_then(|n| n.to_str())
        .is_some_and(|n| DATA_INI_ENDINGS.iter().any(|end| n.to_ascii_lowercase().ends_with(end)))
}

fn list_dir(dir: &Path) -> (Vec<PathBuf>, Vec<PathBuf>) {
    let (mut dirs, mut files) = (Vec::new(), Vec::new());
    for entry in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        match entry.file_type() {
            Ok(t) if t.is_dir() => dirs.push(entry.path()),
            Ok(t) if t.is_file() => files.push(entry.path()),
            _ => {}
        }
    }
    (dirs, files)
}

fn file_name_is(path: &Path, name: &str) -> bool {
    path.file_name().is_some_and(|n| n.eq_ignore_ascii_case(name))
}

fn has_ext(path: &Path, exts: &[&str]) -> bool {
    path.extension().is_some_and(|e| exts.iter().any(|x| e.eq_ignore_ascii_case(x)))
}

/// The BLAKE3 of a file, as the manifest pins archives.
pub fn hash_archive(path: &Path) -> Result<String> {
    hash_file(path)
}

pub(crate) fn hash_file(path: &Path) -> Result<String> {
    let mut hasher = blake3::Hasher::new();
    let mut file = std::fs::File::open(path).at(path)?;
    let mut buffer = vec![0u8; 1 << 20];
    loop {
        let n = file.read(&mut buffer).at(path)?;
        if n == 0 {
            break;
        }
        hasher.update(&buffer[..n]);
    }
    Ok(hasher.finalize().to_hex().to_string())
}

/// MO2's `meta.ini` for a list mod. No commas in values: QSettings would read a list.
fn write_meta(target: &Path, manifest: &Manifest, m: &ManifestMod, archive_path: Option<&Path>) -> Result<()> {
    let archive =
        archive_path.and_then(|p| p.file_name()).map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let version = m.version.replace(',', ".");
    let notes = format!("Installed by Sovngarde ({} {})", manifest.name, manifest.version).replace(',', ".");
    let meta = match &m.source {
        Source::Nexus(file) => format!(
            "[General]\r\ngameName=SkyrimSE\r\nmodid={}\r\nversion={version}\r\nnewestVersion={version}\r\n\
             installationFile={archive}\r\nrepository=Nexus\r\nurl={}\r\nnotes={notes}\r\n\r\n[installedFiles]\r\n\
             1\\modid={}\r\n1\\fileid={}\r\nsize=1\r\n",
            file.mod_id,
            file.page_url(),
            file.mod_id,
            file.file_id,
        ),
        Source::Url(url) => format!(
            "[General]\r\ngameName=SkyrimSE\r\nmodid=0\r\nversion={version}\r\nnewestVersion={version}\r\n\
             installationFile={archive}\r\nrepository=\r\nurl={}\r\nnotes={notes}\r\n",
            url.link.replace(',', "%2C"),
        ),
        Source::Bundled(_) => format!(
            "[General]\r\ngameName=SkyrimSE\r\nmodid=0\r\nversion={version}\r\nnewestVersion={version}\r\n\
             installationFile=\r\nrepository=\r\nnotes={notes}. The list's own files.\r\n"
        ),
    };
    let path = target.join("meta.ini");
    std::fs::write(&path, meta).at(&path)
}

/// The plugins the game loads by itself, in order: the base masters, then each Creation
/// Club plugin in `Skyrim.ccc` that the Stock Game has.
pub fn primary_plugins(layout: &Layout) -> Vec<String> {
    let stock = layout.stock_game();
    let mut primary: Vec<String> = BASE_MASTERS.iter().map(|s| s.to_string()).collect();
    if let Ok(ccc) = std::fs::read_to_string(stock.join("Skyrim.ccc")) {
        for line in ccc.lines().map(str::trim).filter(|l| !l.is_empty()) {
            if stock.join("Data").join(line).is_file() && !primary.iter().any(|p| p.eq_ignore_ascii_case(line)) {
                primary.push(line.to_string());
            }
        }
    }
    primary
}

/// The Anniversary plugins the game doesn't load by itself: the Creation Club plugins (and
/// `_ResourcePack.esl`) in the Stock Game that 1.5.97's `Skyrim.ccc` doesn't list. They came
/// with the Anniversary Upgrade, after 1.5.97. Sovngarde keeps all Anniversary content, so
/// every profile enables them (BEES lets 1.5.97 load them). Sorted by name: each of them needs
/// only the base masters.
pub fn creation_club_extras(layout: &Layout) -> Vec<String> {
    let primary = primary_plugins(layout);
    let data = layout.stock_game().join("Data");
    let mut extras: Vec<String> = std::fs::read_dir(&data)
        .into_iter()
        .flatten()
        .flatten()
        .filter(|e| e.path().is_file())
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .filter(|name| {
            let lower = name.to_ascii_lowercase();
            game::is_plugin_name(&lower) && (game::is_creation_club_file(&lower) || lower == "_resourcepack.esl")
        })
        .filter(|name| !primary.iter().any(|p| p.eq_ignore_ascii_case(name)))
        .collect();
    extras.sort_by_key(|name| name.to_ascii_lowercase());
    extras
}

/// Write the profile's `plugins.txt` and `loadorder.txt`: the base game, the Creation
/// Club plugins in `Skyrim.ccc` order, the other Anniversary plugins, then the list's
/// plugins exactly as pinned. Plugins the user added themselves are kept after those.
pub fn write_load_order(layout: &Layout, plugins: &[String]) -> Result<()> {
    let contains = |list: &[String], name: &str| list.iter().any(|p| p.eq_ignore_ascii_case(name));
    let primary = primary_plugins(layout);
    let extras = creation_club_extras(layout);
    let ours = |name: &str| contains(&primary, name) || contains(&extras, name) || contains(plugins, name);
    let profile = layout.profile();

    // plugins.txt lists what is enabled (`*`); the game loads the primary plugins by itself.
    let mut lines = vec![mo2::PROFILE_HEADER.to_string()];
    lines.extend(extras.iter().chain(plugins).map(|p| format!("*{p}")));
    for entry in mo2::read_plugins(layout).into_iter().filter(|e| !ours(&e.name)) {
        lines.push(if entry.enabled { format!("*{}", entry.name) } else { entry.name });
    }
    let path = profile.join("plugins.txt");
    std::fs::write(&path, lines.join("\r\n") + "\r\n").at(&path)?;

    let path = profile.join("loadorder.txt");
    let previous = std::fs::read_to_string(&path).unwrap_or_default();
    let mut order = vec![mo2::PROFILE_HEADER.to_string()];
    order.extend(primary.iter().cloned());
    order.extend(extras.iter().cloned());
    order.extend(plugins.iter().cloned());
    order.extend(
        previous.lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with('#') && !ours(l)).map(String::from),
    );
    std::fs::write(&path, order.join("\r\n") + "\r\n").at(&path)
}

#[cfg(test)]
mod tests {
    use std::io::Write;

    use super::*;
    use crate::events::StepId;
    use crate::manifest::NexusFile;

    fn touch(path: &Path) {
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, "x").unwrap();
    }

    #[test]
    fn plain_installs_leave_out_installer_files() {
        assert!(is_installer_file(Path::new("fomod/ModuleConfig.xml")));
        assert!(is_installer_file(Path::new("FOMOD/info.xml")));
        assert!(is_installer_file(Path::new("vortex_override_instructions.json")));
        assert!(is_installer_file(Path::new("sub/Vortex_Override_Instructions.json")));
        assert!(!is_installer_file(Path::new("SKSE/Plugins/fomod/x.ini")));
        assert!(!is_installer_file(Path::new("d3dx9_42.dll")));
    }

    #[test]
    fn finds_the_data_root() {
        let dir = tempfile::tempdir().unwrap();

        let a = dir.path().join("a");
        touch(&a.join("SkyUI_SE.esp"));
        touch(&a.join("readme.txt"));
        assert_eq!(data_root(&a, None).unwrap(), a);

        let b = dir.path().join("b");
        touch(&b.join("Mod 1.0/SKSE/Plugins/x.dll"));
        touch(&b.join("Mod 1.0/fomod/info.xml"));
        touch(&b.join("readme.md"));
        assert_eq!(data_root(&b, None).unwrap(), b.join("Mod 1.0"));

        let c = dir.path().join("c");
        touch(&c.join("Data/Scripts/x.pex"));
        touch(&c.join("SkyrimSE.exe-patch.txt"));
        assert_eq!(data_root(&c, None).unwrap(), c.join("Data"));

        let d = dir.path().join("d");
        touch(&d.join("fomod/ModuleConfig.xml"));
        touch(&d.join("Option A/x.esp"));
        assert!(data_root(&d, None).unwrap_err().contains("FOMOD"));

        let e = dir.path().join("e");
        touch(&e.join("Main/x.esp"));
        touch(&e.join("Optional/y.esp"));
        assert!(data_root(&e, None).is_err());
        assert_eq!(data_root(&e, Some("Main")).unwrap(), e.join("Main"));

        // Arranged for Root Builder: the folder holding Root/ is the mod folder.
        let f = dir.path().join("f");
        touch(&f.join("ENB Helper/Root/d3d11.dll"));
        touch(&f.join("readme.txt"));
        assert_eq!(data_root(&f, None).unwrap(), f.join("ENB Helper"));

        // A Community Shaders feature has only shader files.
        let g = dir.path().join("g");
        touch(&g.join("Shaders/Features/Skin.ini"));
        assert_eq!(data_root(&g, None).unwrap(), g);

        // A Base Object Swapper mod can be one INI, inside a wrapper folder or not. Any other INI isn't data.
        let h = dir.path().join("h");
        touch(&h.join("Fix 1.4/Northern Roads - Floating Objects Fix BOS_SWAP.ini"));
        assert_eq!(data_root(&h, None).unwrap(), h.join("Fix 1.4"));
        let i = dir.path().join("i");
        touch(&i.join("Weapons_DISTR.ini"));
        assert_eq!(data_root(&i, None).unwrap(), i);
        let j = dir.path().join("j");
        touch(&j.join("settings.ini"));
        assert!(data_root(&j, None).is_err());
    }

    #[test]
    fn root_files_go_to_root_builder() {
        let dir = tempfile::tempdir().unwrap();
        let layout = Layout::new(dir.path());
        std::fs::create_dir_all(layout.profile()).unwrap();
        let archive = layout.downloads().join("Nexus/fixes-7.archive");
        std::fs::create_dir_all(archive.parent().unwrap()).unwrap();
        let mut zip = zip::ZipWriter::new(std::fs::File::create(&archive).unwrap());
        for name in ["Preloader/d3dx9_42.dll", "Preloader/tbb.dll", "Data/SKSE/Plugins/EngineFixes.dll"] {
            zip.start_file(name, zip::write::SimpleFileOptions::default()).unwrap();
            zip.write_all(b"bin").unwrap();
        }
        zip.finish().unwrap();

        let mut manifest = manifest::bundled().unwrap();
        manifest.plugins.clear();
        manifest.mods = vec![ManifestMod {
            id: "fixes".into(),
            name: "Engine Fixes".into(),
            why: "Test".into(),
            source: Source::Nexus(NexusFile { mod_id: 1, file_id: 7 }),
            install: Install::Plain { data: Some("Data".into()), game_root: Some("Preloader".into()), hide: vec![] },
            version: "7".into(),
            size: std::fs::metadata(&archive).unwrap().len(),
            blake3: None,
        }];
        let ctx = StepContext::detached(StepId::Modlist);
        install(&ctx, &layout, &manifest, "unused").unwrap();
        let mod_dir = layout.mo2_mods().join("Engine Fixes");
        assert!(mod_dir.join("SKSE/Plugins/EngineFixes.dll").is_file());
        assert!(mod_dir.join("Root/d3dx9_42.dll").is_file() && mod_dir.join("Root/tbb.dll").is_file());
        assert!(rootbuilder::deployable_paths(&layout).contains(&"tbb.dll".to_string()));

        // Root Builder would skip the whole mod; refuse it instead.
        manifest.mods[0].install = Install::Plain { data: None, game_root: Some(".".into()), hide: vec![] };
        manifest.mods[0].source = Source::Nexus(NexusFile { mod_id: 1, file_id: 8 });
        std::fs::copy(&archive, layout.downloads().join("Nexus/fixes-8.archive")).unwrap();
        let err = install(&ctx, &layout, &manifest, "unused").unwrap_err();
        assert!(err.to_string().contains("Root Builder would ignore"), "{err}");
    }

    #[test]
    fn load_order_pins_the_list_after_creation_club() {
        let dir = tempfile::tempdir().unwrap();
        let layout = Layout::new(dir.path());
        std::fs::create_dir_all(layout.profile()).unwrap();
        touch(&layout.stock_game().join("Data/ccBGSSSE001-Fish.esm"));
        // Anniversary plugins 1.5.97's Skyrim.ccc doesn't list; the BSA isn't a plugin.
        touch(&layout.stock_game().join("Data/ccbgssse005-goldbrand.esl"));
        touch(&layout.stock_game().join("Data/ccbgssse005-goldbrand.bsa"));
        touch(&layout.stock_game().join("Data/_ResourcePack.esl"));
        std::fs::write(layout.stock_game().join("Skyrim.ccc"), "ccBGSSSE001-Fish.esm\r\nccMissing.esl\r\n").unwrap();
        std::fs::write(
            layout.profile().join("plugins.txt"),
            "*Mine.esp\r\n*SkyUI_SE.esp\r\nOff.esp\r\nccbgssse005-goldbrand.esl\r\n",
        )
        .unwrap();

        assert_eq!(creation_club_extras(&layout), ["_ResourcePack.esl", "ccbgssse005-goldbrand.esl"]);
        write_load_order(&layout, &["SkyUI_SE.esp".to_string()]).unwrap();
        let plugins = std::fs::read_to_string(layout.profile().join("plugins.txt")).unwrap();
        let lines: Vec<&str> = plugins.lines().skip(1).collect();
        assert_eq!(
            lines,
            ["*_ResourcePack.esl", "*ccbgssse005-goldbrand.esl", "*SkyUI_SE.esp", "*Mine.esp", "Off.esp"]
        );
        let order = std::fs::read_to_string(layout.profile().join("loadorder.txt")).unwrap();
        let order: Vec<&str> = order.lines().skip(1).collect();
        let expected: Vec<&str> = BASE_MASTERS
            .iter()
            .copied()
            .chain(["ccBGSSSE001-Fish.esm", "_ResourcePack.esl", "ccbgssse005-goldbrand.esl", "SkyUI_SE.esp"])
            .collect();
        assert_eq!(order[..expected.len()], expected[..]);
        assert!(!order.contains(&"ccMissing.esl"));
    }

    /// The whole install from a cached archive: no network involved.
    #[test]
    fn runs_fomod_installers_against_the_lists_load_order() {
        let dir = tempfile::tempdir().unwrap();
        let layout = Layout::new(dir.path());
        std::fs::create_dir_all(layout.profile()).unwrap();
        // The Stock Game has a Creation Club plugin that 1.5.97's Skyrim.ccc doesn't list.
        let data = layout.stock_game().join("Data");
        std::fs::create_dir_all(&data).unwrap();
        std::fs::write(data.join("ccQDRSSE002-Firewood.esl"), b"cc").unwrap();

        let archive = layout.downloads().join("Nexus/particles-5.archive");
        std::fs::create_dir_all(archive.parent().unwrap()).unwrap();
        let mut zip = zip::ZipWriter::new(std::fs::File::create(&archive).unwrap());
        let config = r#"<config><installSteps order="Explicit"><installStep name="Installation">
            <optionalFileGroups order="Explicit"><group name="Format" type="SelectExactlyOne"><plugins order="Explicit">
              <plugin name="BSA"><description/><conditionFlags><flag name="bsa">on</flag></conditionFlags></plugin>
              <plugin name="Loose"><description/><conditionFlags><flag name="bsa">off</flag></conditionFlags></plugin>
            </plugins></group></optionalFileGroups></installStep></installSteps>
            <conditionalFileInstalls><patterns>
              <pattern><dependencies><flagDependency flag="bsa" value="on"/></dependencies>
                <files><folder source="bsa" destination=""/></files></pattern>
              <pattern><dependencies><fileDependency file="ccQDRSSE002-Firewood.esl" state="Active"/></dependencies>
                <files><folder source="campfire" destination=""/></files></pattern>
              <pattern><dependencies><fileDependency file="ccbgssse069-contest.esl" state="Active"/></dependencies>
                <files><folder source="contest" destination=""/></files></pattern>
            </patterns></conditionalFileInstalls></config>"#;
        let files: [(&str, &[u8]); 5] = [
            ("fomod/ModuleConfig.xml", config.as_bytes()),
            ("bsa/Particles.esp", b"esp"),
            ("bsa/Particles.bsa", b"bsa"),
            ("campfire/meshes/campfire.nif", b"nif"),
            ("contest/meshes/web.nif", b"nif"),
        ];
        for (name, bytes) in files {
            zip.start_file(name, zip::write::SimpleFileOptions::default()).unwrap();
            zip.write_all(bytes).unwrap();
        }
        zip.finish().unwrap();

        let mut manifest = manifest::bundled().unwrap();
        manifest.plugins = vec!["Particles.esp".into()];
        manifest.sections.clear();
        let choices = vec![manifest::FomodChoice {
            step: "Installation".into(),
            group: "Format".into(),
            select: vec!["BSA".into()],
        }];
        manifest.mods = vec![ManifestMod {
            id: "particles".into(),
            name: "Particles".into(),
            why: "Test".into(),
            source: Source::Nexus(NexusFile { mod_id: 1, file_id: 5 }),
            install: Install::Fomod { choices, hide: vec![] },
            version: "1".into(),
            size: std::fs::metadata(&archive).unwrap().len(),
            blake3: None,
        }];
        let facts = list_facts(&layout, &manifest, "particles");
        assert!(facts.active_plugins.iter().any(|p| p == "ccQDRSSE002-Firewood.esl"));

        let ctx = StepContext::detached(StepId::Modlist);
        let report = install(&ctx, &layout, &manifest, "unused").unwrap();
        assert_eq!(report.installed, 1);
        let mod_dir = layout.mo2_mods().join("Particles");
        assert!(mod_dir.join("Particles.esp").is_file() && mod_dir.join("Particles.bsa").is_file());
        assert!(mod_dir.join("meshes/campfire.nif").is_file(), "the Creation Club plugin is in the load order");
        assert!(!mod_dir.join("meshes/web.nif").exists() && !mod_dir.join("fomod").exists());
        assert_eq!(load_lock(&layout).unwrap().mods[0].files, 3);

        // `modlist build --hash` pins the archive it finds and checks the choices against it.
        let mut pinned = manifest.clone();
        let lines = pin_archives(&layout, &mut pinned).unwrap();
        assert_eq!(lines, ["particles: pinned; its FOMOD choices install 3 files"]);
        assert_eq!(pinned.mods[0].blake3.as_deref(), Some(hash_file(&archive).unwrap().as_str()));
        let mut stale = manifest.clone();
        stale.mods[0].install = Install::Fomod { choices: vec![], hide: vec![] };
        let err = pin_archives(&layout, &mut stale).unwrap_err().to_string();
        assert!(err.contains("particles: its FOMOD choices don't fit"), "{err}");
        let mut wrong = pinned.clone();
        wrong.mods[0].blake3 = Some("0".repeat(64));
        assert!(pin_archives(&layout, &mut wrong).unwrap_err().to_string().contains("doesn't match the list's BLAKE3"));
        let mut elsewhere = manifest.clone();
        elsewhere.mods[0].source = Source::Nexus(NexusFile { mod_id: 1, file_id: 99 });
        let lines = pin_archives(&layout, &mut elsewhere).unwrap();
        assert!(lines[0].contains("not on this PC") && elsewhere.mods[0].blake3.is_none(), "{lines:?}");

        // Choices that no longer fit stop the install, with the installer's options.
        manifest.mods[0].install = Install::Fomod { choices: vec![], hide: vec![] };
        manifest.mods[0].source = Source::Nexus(NexusFile { mod_id: 1, file_id: 6 });
        std::fs::copy(&archive, layout.downloads().join("Nexus/particles-6.archive")).unwrap();
        let err = install(&ctx, &layout, &manifest, "unused").unwrap_err().to_string();
        assert!(err.contains("Installation / Format: needs a choice") && err.contains("'Loose'"), "{err}");
    }

    #[test]
    fn installs_from_the_cache_and_tracks_changes() {
        let dir = tempfile::tempdir().unwrap();
        let layout = Layout::new(dir.path());
        std::fs::create_dir_all(layout.profile()).unwrap();

        let archive = layout.downloads().join("Nexus/skyui-2.archive");
        std::fs::create_dir_all(archive.parent().unwrap()).unwrap();
        let mut zip = zip::ZipWriter::new(std::fs::File::create(&archive).unwrap());
        for name in ["SkyUI_SE.esp", "SkyUI_SE.bsa", "fomod/info.xml"] {
            zip.start_file(name, zip::write::SimpleFileOptions::default()).unwrap();
            zip.write_all(b"data").unwrap();
        }
        zip.finish().unwrap();

        let mut manifest = manifest::bundled().unwrap();
        // Up to date means the mods here; PGPatcher's run has its own tests (pgpatcher/tests.rs).
        manifest.pgpatcher = None;
        manifest.mods = vec![ManifestMod {
            id: "skyui".into(),
            name: "SkyUI".into(),
            why: "Test".into(),
            source: Source::Nexus(NexusFile { mod_id: 1, file_id: 2 }),
            install: Install::default(),
            version: "6.11".into(),
            size: std::fs::metadata(&archive).unwrap().len(),
            blake3: None,
        }];
        let st = status(&layout, &manifest);
        assert_eq!(st.mods[0].state, ModState::Pending);
        assert_eq!(st.download_size, 0, "the cache has the archive: nothing to download");

        let ctx = StepContext::detached(StepId::Modlist);
        let report = install(&ctx, &layout, &manifest, "unused").unwrap();
        assert_eq!((report.installed, report.kept), (1, 0));
        let mod_dir = layout.mo2_mods().join("SkyUI");
        assert!(mod_dir.join("SkyUI_SE.esp").is_file() && mod_dir.join("meta.ini").is_file());
        assert!(!mod_dir.join("fomod").exists());
        assert!(mo2::read_modlist(&layout).iter().any(|m| m.name == "SkyUI" && m.enabled));
        let st = status(&layout, &manifest);
        assert!(st.up_to_date && st.download_size == 0);

        assert_eq!(install(&ctx, &layout, &manifest, "unused").unwrap().kept, 1);

        // The list pins another file: the mod shows as changed, and a wrong checksum is
        // refused (the cached archive is dropped so the next run downloads it again).
        manifest.mods[0].source = Source::Nexus(NexusFile { mod_id: 1, file_id: 3 });
        manifest.mods[0].blake3 = Some("0".repeat(64));
        assert_eq!(status(&layout, &manifest).mods[0].state, ModState::Changed);
        let newer = layout.downloads().join("Nexus/skyui-3.archive");
        std::fs::copy(&archive, &newer).unwrap();
        let err = install(&ctx, &layout, &manifest, "unused").unwrap_err();
        assert!(err.to_string().contains("checksum"), "{err}");
        assert!(!newer.exists());

        // Leaving the list removes the mod.
        manifest.mods.clear();
        assert_eq!(install(&ctx, &layout, &manifest, "unused").unwrap().removed, 1);
        assert!(!mod_dir.exists());
    }

    #[test]
    fn installs_from_the_labs_archive_when_it_matches() {
        let dir = tempfile::tempdir().unwrap();
        let layout = Layout::new(dir.path());
        std::fs::create_dir_all(layout.profile()).unwrap();

        // `curate get` put the file in MO2's downloads under Nexus's name, with a `.meta` naming it.
        let lab_downloads = layout.mo2().join("downloads");
        std::fs::create_dir_all(&lab_downloads).unwrap();
        let lab = lab_downloads.join("SkyUI_5_2_SE-12604-5-2SE.zip");
        let mut zip = zip::ZipWriter::new(std::fs::File::create(&lab).unwrap());
        for name in ["SkyUI_SE.esp", "SkyUI_SE.bsa"] {
            zip.start_file(name, zip::write::SimpleFileOptions::default()).unwrap();
            zip.write_all(b"data").unwrap();
        }
        zip.finish().unwrap();
        std::fs::write(lab_downloads.join("SkyUI_5_2_SE-12604-5-2SE.zip.meta"), "[General]\r\nmodID=1\r\nfileID=2\r\n")
            .unwrap();
        let lab_bytes = std::fs::read(&lab).unwrap();

        let mut manifest = manifest::bundled().unwrap();
        manifest.pgpatcher = None;
        manifest.mods = vec![ManifestMod {
            id: "skyui".into(),
            name: "SkyUI".into(),
            why: "Test".into(),
            source: Source::Nexus(NexusFile { mod_id: 1, file_id: 2 }),
            install: Install::default(),
            version: "5.2".into(),
            size: lab_bytes.len() as u64,
            blake3: Some("0".repeat(64)),
        }];
        let cache = cached_archive(&layout, &manifest.mods[0]);
        let ctx = StepContext::detached(StepId::Modlist);

        // A lab archive that doesn't match the list's BLAKE3 is ignored: the step would download the file.
        assert_eq!(reuse_lab_archive(&ctx, &layout, &manifest.mods[0], &cache).unwrap(), None);
        assert!(!cache.exists());
        // So is one when the list has no BLAKE3 to check it against.
        let mut unpinned = manifest.clone();
        unpinned.mods[0].blake3 = None;
        assert_eq!(reuse_lab_archive(&ctx, &layout, &unpinned.mods[0], &cache).unwrap(), None);
        assert!(!cache.exists());
        assert_eq!(status(&layout, &unpinned).download_size, unpinned.mods[0].size, "the status counts it too");

        // A matching one installs with no download (the API key is no key), and the lab keeps its copy.
        manifest.mods[0].blake3 = Some(blake3::hash(&lab_bytes).to_hex().to_string());
        assert_eq!(status(&layout, &manifest).download_size, 0, "the status counts the lab's copy as there");
        let report = install(&ctx, &layout, &manifest, "unused").unwrap();
        assert_eq!(report.installed, 1);
        assert!(layout.mo2_mods().join("SkyUI/SkyUI_SE.esp").is_file());
        assert_eq!(std::fs::read(&cache).unwrap(), lab_bytes, "the installer's cache has the archive");
        assert_eq!(std::fs::read(&lab).unwrap(), lab_bytes, "the lab's copy stays as it was");
        assert_eq!(load_lock(&layout).unwrap().mods[0].blake3, manifest.mods[0].blake3.clone().unwrap());

        // Dropping the cache's entry leaves the lab's file.
        std::fs::remove_file(&cache).unwrap();
        assert_eq!(std::fs::read(&lab).unwrap(), lab_bytes);
    }

    #[test]
    fn installs_the_lists_own_files_links_and_hidden_files() {
        let dir = tempfile::tempdir().unwrap();
        let layout = Layout::new(dir.path());
        std::fs::create_dir_all(layout.profile()).unwrap();

        // A file from a link, already in the installer's cache, with a texture to hide.
        let mut zip_bytes = Vec::new();
        {
            let mut zip = zip::ZipWriter::new(std::io::Cursor::new(&mut zip_bytes));
            for name in ["Tool.esp", "textures/tool/a.dds", "textures/tool/b.dds", "textures/keep.dds"] {
                zip.start_file(name, zip::write::SimpleFileOptions::default()).unwrap();
                zip.write_all(b"x").unwrap();
            }
            zip.finish().unwrap();
        }
        let blake3 = blake3::hash(&zip_bytes).to_hex().to_string();
        let mut manifest = manifest::bundled().unwrap();
        manifest.min_app_version = manifest::SCHEMA_2_MIN_APP.into();
        manifest.schema = 2;
        manifest.clean = None;
        manifest.pgpatcher = None;
        manifest.lod = None;
        manifest.sections.clear();
        manifest.plugins = vec!["Tool.esp".into(), "Patch.esp".into()];
        manifest.options.clear();
        let tool = ManifestMod {
            id: "tool".into(),
            name: "Tool".into(),
            why: "Test".into(),
            source: Source::Url(manifest::UrlFile { link: "https://example.com/Tool.zip".into(), version: "1".into() }),
            install: Install::Plain { data: None, game_root: None, hide: vec!["textures/tool/*.dds".into()] },
            version: "1".into(),
            size: zip_bytes.len() as u64,
            blake3: Some(blake3),
        };
        let cached = cached_archive(&layout, &tool);
        std::fs::create_dir_all(cached.parent().unwrap()).unwrap();
        std::fs::write(&cached, &zip_bytes).unwrap();

        // The list's own patch, in the manifest.
        let file = manifest::ListFile {
            path: "patch/Patch.esp".into(),
            size: 5,
            blake3: blake3::hash(b"patch").to_hex().to_string(),
            data: "cGF0Y2g=".into(),
        };
        let hash = manifest::bundle_hash([("Patch.esp", file.blake3.as_str())]);
        manifest.files = vec![file];
        let patch = ManifestMod {
            id: "patch".into(),
            name: "Sovngarde Patch".into(),
            why: "Test".into(),
            source: Source::Bundled("patch".into()),
            install: Install::default(),
            version: "1.0.0".into(),
            size: 5,
            blake3: Some(hash),
        };
        manifest.mods = vec![tool, patch];
        let manifest = manifest::parse(&manifest::to_json(&manifest).unwrap()).unwrap();
        let st = status(&layout, &manifest);
        assert_eq!(
            st.download_size, 0,
            "the link's archive is in the cache, and the list's own files download nothing"
        );
        assert_eq!((st.mods[1].mod_id, st.mods[1].page_url.as_deref()), (None, None));

        let ctx = StepContext::detached(StepId::Modlist);
        let report = install(&ctx, &layout, &manifest, "unused").unwrap();
        assert_eq!(report.installed, 2);
        let tool_dir = layout.mo2_mods().join("Tool");
        assert!(tool_dir.join("Tool.esp").is_file() && tool_dir.join("textures/keep.dds").is_file());
        assert!(!tool_dir.join("textures/tool/a.dds").exists(), "hidden files stay out");
        assert_eq!(load_lock(&layout).unwrap().mods[0].files, 2);
        let patch_dir = layout.mo2_mods().join("Sovngarde Patch");
        assert_eq!(std::fs::read(patch_dir.join("Patch.esp")).unwrap(), b"patch");
        assert!(std::fs::read_to_string(patch_dir.join("meta.ini")).unwrap().contains("The list's own files"));
        assert!(status(&layout, &manifest).up_to_date);

        // New bytes for the patch: it shows as changed and installs again.
        let mut changed = manifest.clone();
        changed.files[0].data = "cGF0Y2gy".into();
        changed.files[0].size = 6;
        changed.files[0].blake3 = blake3::hash(b"patch2").to_hex().to_string();
        changed.mods[1].size = 6;
        changed.mods[1].blake3 = Some(manifest::bundle_hash([("Patch.esp", changed.files[0].blake3.as_str())]));
        assert_eq!(status(&layout, &changed).mods[1].state, ModState::Changed);
        assert_eq!(install(&ctx, &layout, &changed, "unused").unwrap().installed, 1);
        assert_eq!(std::fs::read(patch_dir.join("Patch.esp")).unwrap(), b"patch2");

        // A hide pattern that matches nothing is out of date.
        let mut stale = changed.clone();
        stale.mods[0].install = Install::Plain { data: None, game_root: None, hide: vec!["textures/gone/*".into()] };
        stale.mods[0].source =
            Source::Url(manifest::UrlFile { link: "https://example.com/Tool.zip".into(), version: "2".into() });
        let err = install(&ctx, &layout, &stale, "unused").unwrap_err().to_string();
        assert!(err.contains("hide matches no file: textures/gone/*"), "{err}");
    }
}
