//! The curated mod list manifest (docs/MODLIST.md, "Manifest format").
//!
//! - Curators edit TOML sources: `modlist.toml` plus one `mods/<id>.toml` per mod.
//! - `sovngarde modlist build` asks Nexus about each pinned file (version, size) and
//!   writes the published form: one canonical `manifest.json`.
//! - The app only reads the JSON. The list is compiled into the app ([`bundled`], from
//!   `modlist/` in this repository), and newer signed lists come from GitHub ([`crate::listfeed`]).
//! - Files the list authors (patch plugins, MCM settings, whole INIs under Data) sit in the
//!   sources' `files/<folder>/` and ship inside the manifest (`files`), so the signature covers them.
//!   A mod whose `source` is `bundled = "<folder>"` installs them.

use std::collections::{BTreeMap, HashSet};
use std::path::Path;

use base64::Engine;
use serde::{Deserialize, Serialize};

use crate::error::IoContext;
use crate::{Error, Result};

/// The newest version of the published JSON format this app reads. An app refuses manifests with a newer one.
/// [`build`] writes the oldest schema that can say what the list needs: 1, 2 for the list's own files, sources
/// outside Nexus, hidden files and optional mods, 3 for cleaning Bethesda's plugins (`clean`), 4 for running
/// PGPatcher on the player's PC (`pgpatcher`), or 5 for making the distant world there (`lod`).
pub const SCHEMA_VERSION: u32 = 5;
/// The first Sovngarde that reads schema 2. A list that needs it must ask for it in `min_app_version`.
pub const SCHEMA_2_MIN_APP: &str = "0.1.4";
/// The first Sovngarde that reads schema 3 (`clean`).
pub const SCHEMA_3_MIN_APP: &str = "0.1.5";
/// The first Sovngarde that reads schema 4 (`pgpatcher`).
pub const SCHEMA_4_MIN_APP: &str = "0.1.6";
/// The first Sovngarde that reads schema 5 (`lod`).
pub const SCHEMA_5_MIN_APP: &str = "0.1.8";
/// The first Sovngarde whose options set JSON files and pick a preset pack ([`crate::listoptions`]).
pub const JSON_OPTIONS_MIN_APP: &str = "0.1.7";
/// The sources' folder of the list's own files.
pub const FILES_DIR: &str = "files";
/// The list's own files, all together, ship inside the manifest: keep them small.
pub const MAX_LIST_FILES_SIZE: u64 = 8 * 1024 * 1024;

/// The list this build of the app installs (`modlist/manifest.json`).
const BUNDLED_JSON: &str = include_str!("../../../modlist/manifest.json");

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GameTarget {
    pub id: String,
    pub version: String,
    pub edition: String,
}

/// A file on Nexus Mods. TOML writes `{ mod = …, file = … }`; JSON `{ modId, fileId }`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct NexusFile {
    #[serde(alias = "mod")]
    pub mod_id: u64,
    #[serde(alias = "file")]
    pub file_id: u64,
}

impl NexusFile {
    pub fn page_url(&self) -> String {
        format!("https://www.nexusmods.com/skyrimspecialedition/mods/{}", self.mod_id)
    }
}

/// A file outside Nexus, downloaded from `link` without an account. Nothing vouches for it but the list, so the
/// manifest always pins its size and BLAKE3. TOML writes `url = { link = "https://…", version = "1.2" }`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct UrlFile {
    /// An `https://` link to the archive itself (a GitHub release asset, for example).
    pub link: String,
    /// The file's version, as its author names it. Nothing to ask, so the curator writes it.
    pub version: String,
}

impl UrlFile {
    /// The archive's file name: the link's last segment, without its query.
    pub fn file_name(&self) -> String {
        let path = self.link.split(['?', '#']).next().unwrap_or_default();
        path.rsplit('/').next().unwrap_or_default().to_string()
    }
}

/// Where a mod's files come from.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Source {
    Nexus(NexusFile),
    /// An archive from a link outside Nexus.
    Url(UrlFile),
    /// Files the list authors: the sources' `files/<folder>/`, shipped inside the manifest (`files`). TOML writes
    /// `bundled = "<folder>"`.
    Bundled(String),
}

impl Source {
    pub fn nexus(&self) -> Option<NexusFile> {
        match self {
            Source::Nexus(file) => Some(*file),
            _ => None,
        }
    }

    /// Needs schema 2.
    fn is_new(&self) -> bool {
        !matches!(self, Source::Nexus(_))
    }
}

/// How an archive becomes an MO2 mod folder.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "kebab-case")]
pub enum Install {
    /// Copy the archive's data folder as it is, plus any `Root/` folder beside it (files
    /// Root Builder puts next to `SkyrimSE.exe`).
    Plain {
        /// The folder that maps onto `Data`, when the automatic detection (a `Data` folder,
        /// plugins, `SKSE`, `meshes`, …) is not enough.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        data: Option<String>,
        /// A folder whose content goes next to `SkyrimSE.exe` (into the mod's `Root/`);
        /// `"."` for the archive's top level. Without `data`, the mod has no data files.
        #[serde(default, rename = "gameRoot", alias = "game_root", skip_serializing_if = "Option::is_none")]
        game_root: Option<String>,
        /// Files to leave out of the mod folder ([`hide_matches`]).
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        hide: Vec<String>,
    },
    /// Run the archive's FOMOD installer (`fomod/ModuleConfig.xml`) with these choices instead of
    /// its dialog. Every shown group that offers a real choice needs one ([`crate::fomod`]).
    Fomod {
        choices: Vec<FomodChoice>,
        /// Files to leave out of what the installer put in ([`hide_matches`]).
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        hide: Vec<String>,
    },
}

impl Install {
    /// The patterns of the files this install leaves out.
    pub fn hide(&self) -> &[String] {
        match self {
            Install::Plain { hide, .. } | Install::Fomod { hide, .. } => hide,
        }
    }
}

/// A `hide` pattern against a path in the mod folder (with `/`). No case. `*` stands for any characters but `/`,
/// `**` for any characters, `/` included; a pattern ending in `/` takes a whole folder.
pub fn hide_matches(pattern: &str, path: &str) -> bool {
    fn glob(p: &[u8], s: &[u8]) -> bool {
        match p.first() {
            None => s.is_empty(),
            Some(b'*') if p.get(1) == Some(&b'*') => {
                let rest = &p[2..];
                (0..=s.len()).any(|i| glob(rest, &s[i..]))
            }
            Some(b'*') => {
                let rest = &p[1..];
                (0..=s.len()).take_while(|&i| i == 0 || s[i - 1] != b'/').any(|i| glob(rest, &s[i..]))
            }
            Some(c) => s.first() == Some(c) && glob(&p[1..], &s[1..]),
        }
    }
    let pattern = pattern.to_lowercase();
    let pattern = if pattern.ends_with('/') { format!("{pattern}**") } else { pattern };
    glob(pattern.as_bytes(), path.to_lowercase().replace('\\', "/").as_bytes())
}

/// One answer to a FOMOD installer: in step `step`, group `group`, select these options. Names are
/// written exactly as the installer shows them, so they are part of the pin.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FomodChoice {
    pub step: String,
    pub group: String,
    /// Option names. Empty: nothing in this group (for a group that allows it).
    pub select: Vec<String>,
}

impl Default for Install {
    fn default() -> Self {
        Install::Plain { data: None, game_root: None, hide: Vec::new() }
    }
}

/// A setting the list makes, with the choices the player can switch between in Game options. Sovngarde picks
/// one by itself ([`ListOption::auto_choice`]) and writes it each time it starts the game
/// ([`crate::listoptions`]). An option with one choice is a setting the list always makes: the player has nothing
/// to pick ([`ListOption::shown`]). The same shape in `modlist.toml` (`[[option]]`, `[[option.choice]]`) and in
/// `manifest.json`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ListOption {
    /// a-z, 0-9 and `-`. The player's choice is saved under it.
    pub id: String,
    pub name: String,
    /// One line for the player: what it changes, and what it costs.
    pub why: String,
    /// The choice Sovngarde makes when the player leaves the option on Auto.
    pub default: String,
    /// Graphics presets (`Low`, `Medium`, `High`, `Ultra`) that make another automatic choice.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub presets: BTreeMap<String, String>,
    #[serde(alias = "choice")]
    pub choices: Vec<OptionChoice>,
}

/// One choice of a [`ListOption`]: the INI values it writes, and the optional mods it turns on. Every choice of an
/// option sets the same keys, so switching never leaves another choice's value behind.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OptionChoice {
    pub id: String,
    pub name: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub ini: Vec<IniValue>,
    /// Mod ids this choice turns on. A mod an option names is optional: the list installs it, and Sovngarde
    /// enables it, with its plugins, only while a choice that names it is in use ([`crate::listoptions`]).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub mods: Vec<String>,
}

/// One INI value. `file` is a profile INI (`Skyrim.ini`, `SkyrimPrefs.ini`, `SkyrimCustom.ini`) or a file
/// under the game's Data folder (`SKSE/Plugins/GrassControl.ini`), which Sovngarde writes into its own mod. In a
/// `.json` file, `section` is the path to the object that has the key, with `/`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct IniValue {
    pub file: String,
    pub section: String,
    pub key: String,
    pub value: String,
}

/// The graphics presets an option's `presets` may name.
pub const OPTION_PRESETS: [&str; 4] = ["Low", "Medium", "High", "Ultra"];

impl ListOption {
    pub fn choice(&self, id: &str) -> Option<&OptionChoice> {
        self.choices.iter().find(|c| c.id == id)
    }

    /// The player has something to pick: Game options show the option, and an update that adds or changes it
    /// names it. An option with one choice is written all the same, without a word to the player.
    pub fn shown(&self) -> bool {
        self.choices.len() > 1
    }

    /// The choice Sovngarde makes for a graphics preset (`Low` … `Ultra`).
    pub fn auto_choice(&self, preset: &str) -> &OptionChoice {
        self.presets
            .get(preset)
            .and_then(|id| self.choice(id))
            .or_else(|| self.choice(&self.default))
            .unwrap_or(&self.choices[0])
    }

    /// What the option does, without its wording: an update that changes this tells the player.
    pub fn same_effect(&self, other: &ListOption) -> bool {
        let effect = |o: &ListOption| {
            (
                o.default.clone(),
                o.presets.clone(),
                o.choices.iter().map(|c| (c.id.clone(), c.ini.clone(), c.mods.clone())).collect::<Vec<_>>(),
            )
        };
        effect(self) == effect(other)
    }

    /// Every mod a choice of this option turns on: the option's optional mods.
    pub fn mods(&self) -> Vec<&str> {
        let mut mods: Vec<&str> = Vec::new();
        for id in self.choices.iter().flat_map(|c| c.mods.iter()) {
            if !mods.contains(&id.as_str()) {
                mods.push(id);
            }
        }
        mods
    }
}

// --- TOML sources --------------------------------------------------------------------------

/// `modlist.toml`.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ListSource {
    pub name: String,
    pub version: String,
    pub channel: String,
    pub min_app_version: String,
    /// The oldest list version whose saves still work with this one. See [`Manifest::saves_from`].
    #[serde(default)]
    pub saves_from: Option<String>,
    /// Mod ids (files in `mods/`), lowest MO2 priority first. A list with sections names its mods in
    /// `[[section]]` instead, and this is filled from them.
    #[serde(default)]
    pub mods: Vec<String>,
    /// `[[section]]`: MO2 separators over runs of mods, lowest priority first.
    #[serde(default, rename = "section")]
    pub sections: Vec<Section>,
    /// The list's plugins in load order.
    #[serde(default)]
    pub plugins: Vec<String>,
    /// `[[option]]`: the settings the list makes, which the player can change.
    #[serde(default, rename = "option")]
    pub options: Vec<ListOption>,
    /// `[clean]`: Bethesda's plugins the setup cleans on the player's PC.
    #[serde(default)]
    pub clean: Option<Clean>,
    /// `[pgpatcher]`: PGPatcher runs on the player's PC after the mods.
    #[serde(default)]
    pub pgpatcher: Option<PgPatcherSpec>,
    /// `[lod]`: the distant world and the grass cache, made on the player's PC.
    #[serde(default)]
    pub lod: Option<LodSpec>,
    pub game: GameTarget,
}

/// Bethesda's own plugins that the setup cleans on the player's PC with the pinned SSEEdit, into the MO2 mod
/// [`crate::clean::MOD_NAME`] (decision 0002). The same shape in `modlist.toml` and in `manifest.json`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Clean {
    /// The SSEEdit version that made the hashes. Another build writes other bytes.
    pub sseedit: String,
    /// In the order they are cleaned: load order, so each plugin is cleaned after its masters.
    pub plugins: Vec<CleanPlugin>,
}

/// PGPatcher on the player's PC, after the mods, into the MO2 mod [`crate::pgpatcher::OUTPUT_DEFAULT`] (decision
/// 0003). The list never ships the output: it depends on the player's mods. The same shape in `modlist.toml` and in
/// `manifest.json`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PgPatcherSpec {
    /// The PGPatcher the list was tested with. `modlist lint` wants the one this app pins.
    pub version: String,
    /// The patchers it runs, as `curate pgpatcher` ran them in the lab.
    pub patchers: Vec<crate::pgpatcher::Patcher>,
}

/// The distant world and the grass cache, made on the player's PC by [`crate::lod`] (decision 0004). The list names
/// the programs, not the app: one of them is an alpha that changes often, and a new version needs only a list update.
/// The same shape in `modlist.toml` (`[lod]`, `[[lod.tool]]`) and in `manifest.json`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct LodSpec {
    /// One of each program the steps run.
    #[serde(alias = "tool")]
    pub tools: Vec<LodTool>,
    /// The id of the mod with the ground past Skyrim's borders. The list installs it, and it is on only while the
    /// ground is made.
    #[serde(default, alias = "ground_only", skip_serializing_if = "Option::is_none")]
    pub ground_only: Option<String>,
}

/// A program of the distant world, pinned like a mod: the exact file, its size and its BLAKE3.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct LodTool {
    pub program: crate::lod::Program,
    /// As its author names it.
    pub version: String,
    pub source: Source,
    pub size: u64,
    pub blake3: String,
}

/// One plugin to clean, with the BLAKE3 of the original and of the cleaned copy.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CleanPlugin {
    pub plugin: String,
    pub before: String,
    pub after: String,
}

/// A named run of mods, written to MO2 as a separator (`<name>_separator`) under them, so MO2 and the
/// app show the same groups. The same shape in `modlist.toml` and in `manifest.json`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Section {
    pub name: String,
    /// One line on what the section holds. The app may show it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub blurb: Option<String>,
    /// Mod ids, lowest MO2 priority first.
    pub mods: Vec<String>,
}

/// `mods/<id>.toml`.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ModSource {
    pub name: String,
    pub why: String,
    pub source: Source,
    #[serde(default)]
    pub install: Install,
}

#[derive(Debug, Clone)]
pub struct Sources {
    pub list: ListSource,
    /// `(id, mod)` in install order.
    pub mods: Vec<(String, ModSource)>,
    /// The list's own files (`files/`), by path under it (`<folder>/<path in the mod>`, with `/`), sorted.
    pub files: Vec<SourceFile>,
}

/// One of the list's own files, read from `files/`.
#[derive(Debug, Clone)]
pub struct SourceFile {
    pub path: String,
    pub bytes: Vec<u8>,
}

/// Read `modlist.toml`, every mod file it lists and the list's own files. A file in `mods/` that the list does
/// not name is an error, so a mod cannot be silently left out; so is a file in `files/` that no bundled mod
/// installs.
pub fn load_sources(dir: &Path) -> Result<Sources> {
    let list_path = dir.join("modlist.toml");
    let raw = std::fs::read_to_string(&list_path).at(&list_path)?;
    let mut list: ListSource = toml::from_str(&raw).map_err(|e| invalid(format!("modlist.toml: {e}")))?;
    if !list.sections.is_empty() {
        if !list.mods.is_empty() {
            return Err(invalid("modlist.toml: list the mods in `[[section]]` or in `mods`, not both".into()));
        }
        list.mods = list.sections.iter().flat_map(|s| s.mods.iter().cloned()).collect();
    }

    let mut mods = Vec::new();
    for id in &list.mods {
        let path = dir.join("mods").join(format!("{id}.toml"));
        let raw = std::fs::read_to_string(&path).map_err(|_| invalid(format!("mods/{id}.toml is missing")))?;
        let source: ModSource = toml::from_str(&raw).map_err(|e| invalid(format!("mods/{id}.toml: {e}")))?;
        mods.push((id.clone(), source));
    }

    let mods_dir = dir.join("mods");
    if mods_dir.is_dir() {
        for entry in std::fs::read_dir(&mods_dir).at(&mods_dir)?.flatten() {
            let path = entry.path();
            if path.extension().is_some_and(|e| e == "toml")
                && let Some(stem) = path.file_stem().map(|s| s.to_string_lossy().into_owned())
                && !list.mods.contains(&stem)
            {
                return Err(invalid(format!("mods/{stem}.toml is not listed in modlist.toml")));
            }
        }
    }

    let files = read_list_files(&dir.join(FILES_DIR))?;
    let folders: Vec<&str> = mods
        .iter()
        .filter_map(|(_, m)| match &m.source {
            Source::Bundled(folder) => Some(folder.as_str()),
            _ => None,
        })
        .collect();
    for file in &files {
        let folder = file.path.split('/').next().unwrap_or_default();
        if !folders.iter().any(|f| f.eq_ignore_ascii_case(folder)) {
            return Err(invalid(format!(
                "{FILES_DIR}/{} isn't in a bundled mod's folder: give it a mod (`bundled = \"{folder}\"`) or move it",
                file.path
            )));
        }
    }
    Ok(Sources { list, mods, files })
}

/// Every file under `dir` (the sources' `files/`), sorted by path. Missing: none.
fn read_list_files(dir: &Path) -> Result<Vec<SourceFile>> {
    let mut files = Vec::new();
    if !dir.is_dir() {
        return Ok(files);
    }
    for entry in walkdir::WalkDir::new(dir).sort_by_file_name() {
        let entry = entry.map_err(|e| invalid(format!("{FILES_DIR}/: {e}")))?;
        if !entry.file_type().is_file() {
            continue;
        }
        let rel = entry.path().strip_prefix(dir).unwrap_or(entry.path()).to_string_lossy().replace('\\', "/");
        if !rel.contains('/') {
            return Err(invalid(format!(
                "{FILES_DIR}/{rel}: the list's own files go in a folder per mod, {FILES_DIR}/<folder>/…"
            )));
        }
        let bytes = std::fs::read(entry.path()).at(entry.path())?;
        files.push(SourceFile { path: rel, bytes });
    }
    files.sort_by(|a, b| a.path.cmp(&b.path));
    Ok(files)
}

// --- Published JSON ------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Manifest {
    pub schema: u32,
    pub name: String,
    pub version: String,
    pub channel: String,
    pub game: GameTarget,
    pub min_app_version: String,
    /// The oldest list version whose saves still work with this one: updating from an older list needs a new
    /// game, and the app says so first. None: not stated.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub saves_from: Option<String>,
    /// Lowest MO2 priority first.
    pub mods: Vec<ManifestMod>,
    /// MO2 separators over runs of `mods`, lowest priority first. Empty: no separators.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub sections: Vec<Section>,
    /// The list's plugins in load order (after the base game and Skyrim.ccc).
    pub plugins: Vec<String>,
    /// The settings the list makes, which the player can change in Game options. An app older than the list's
    /// `minAppVersion` can't read them: lists with options need 0.1.3.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub options: Vec<ListOption>,
    /// The list's own files, which its bundled mods install. Their bytes are in the manifest, so its signature
    /// covers them. Sorted by path.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub files: Vec<ListFile>,
    /// Bethesda's plugins the setup cleans (schema 3).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub clean: Option<Clean>,
    /// PGPatcher's run after the mods (schema 4).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pgpatcher: Option<PgPatcherSpec>,
    /// The distant world, made after the mods (schema 5).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lod: Option<LodSpec>,
}

/// One of the list's own files, in the manifest.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ListFile {
    /// `<folder>/<path in the mod>`, with `/`. The folder is a bundled mod's `source`.
    pub path: String,
    pub size: u64,
    pub blake3: String,
    /// The bytes, in base64.
    pub data: String,
}

impl ListFile {
    fn new(path: &str, bytes: &[u8]) -> ListFile {
        ListFile {
            path: path.to_string(),
            size: bytes.len() as u64,
            blake3: blake3::hash(bytes).to_hex().to_string(),
            data: base64::engine::general_purpose::STANDARD.encode(bytes),
        }
    }

    pub fn bytes(&self) -> Result<Vec<u8>> {
        base64::engine::general_purpose::STANDARD
            .decode(&self.data)
            .map_err(|e| invalid(format!("{FILES_DIR}/{}: {e}", self.path)))
    }

    /// The folder (a bundled mod's `source`) and the path in the mod.
    pub fn split(&self) -> (&str, &str) {
        self.path.split_once('/').unwrap_or((&self.path, ""))
    }
}

/// The BLAKE3 of a bundled mod: its files' paths in the mod and their BLAKE3, in path order. It changes when
/// any file is added, removed, renamed or changed.
pub fn bundle_hash<'a>(files: impl IntoIterator<Item = (&'a str, &'a str)>) -> String {
    let mut files: Vec<(&str, &str)> = files.into_iter().collect();
    files.sort();
    let mut hasher = blake3::Hasher::new();
    for (path, hash) in files {
        hasher.update(path.as_bytes()).update(b"\0").update(hash.as_bytes()).update(b"\n");
    }
    hasher.finalize().to_hex().to_string()
}

impl Manifest {
    /// The files of the bundled mod whose folder is `folder`.
    pub fn bundled_files<'a>(&'a self, folder: &'a str) -> impl Iterator<Item = &'a ListFile> + 'a {
        self.files.iter().filter(move |f| f.split().0.eq_ignore_ascii_case(folder))
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ManifestMod {
    pub id: String,
    /// Also the MO2 mod folder name.
    pub name: String,
    pub why: String,
    pub source: Source,
    pub install: Install,
    /// File version, as Nexus lists it (a URL source: as the TOML says; a bundled mod: the list version that last
    /// changed its files).
    pub version: String,
    /// Archive size in bytes, as Nexus lists it (a bundled mod: its files' sizes added up).
    pub size: u64,
    /// BLAKE3 of the archive, once someone has checked it. Without it the installer checks the size only. A URL
    /// source always has one, and a bundled mod's is [`bundle_hash`].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub blake3: Option<String>,
}

impl ManifestMod {
    pub fn nexus(&self) -> Option<NexusFile> {
        self.source.nexus()
    }

    /// The mod's page: its Nexus page. `None` for other sources.
    pub fn page_url(&self) -> Option<String> {
        self.nexus().map(|f| f.page_url())
    }

    /// What installing it downloads. A bundled mod's files are in the manifest already.
    pub fn download_size(&self) -> u64 {
        if matches!(self.source, Source::Bundled(_)) { 0 } else { self.size }
    }
}

impl Manifest {
    pub fn total_size(&self) -> u64 {
        self.mods.iter().map(|m| m.size).sum()
    }

    /// The list uses something only schema 2 can say.
    pub fn needs_schema_2(&self) -> bool {
        !self.files.is_empty()
            || self.mods.iter().any(|m| m.source.is_new() || !m.install.hide().is_empty())
            || self.options.iter().any(|o| !o.mods().is_empty())
    }

    /// The list cleans Bethesda's plugins, which only schema 3 can say.
    pub fn needs_schema_3(&self) -> bool {
        self.clean.is_some()
    }

    /// The list runs PGPatcher, which only schema 4 can say.
    pub fn needs_schema_4(&self) -> bool {
        self.pgpatcher.is_some()
    }

    /// The list makes the distant world, which only schema 5 can say.
    pub fn needs_schema_5(&self) -> bool {
        self.lod.is_some()
    }

    /// The mod that is on only while the far ground is made.
    pub fn ground_only(&self) -> Option<&ManifestMod> {
        let id = self.lod.as_ref()?.ground_only.as_ref()?;
        self.mods.iter().find(|m| &m.id == id)
    }

    /// The option that turns the mod `id` on and off, when it is optional.
    pub fn option_of(&self, id: &str) -> Option<&ListOption> {
        self.options.iter().find(|o| o.mods().contains(&id))
    }
}

/// What the build learns about a pinned archive: from Nexus (see `nexus::file_info`), or for a URL source from
/// the archive on this PC.
#[derive(Debug, Clone)]
pub struct ResolvedFile {
    pub version: String,
    pub size: u64,
    pub category: String,
    /// The archive's BLAKE3, when the resolver read it. A URL source needs one.
    pub blake3: Option<String>,
}

/// The list compiled into this build of the app.
pub fn bundled() -> Result<Manifest> {
    parse(BUNDLED_JSON)
}

/// Parse and check a published manifest.
pub fn parse(json: &str) -> Result<Manifest> {
    #[derive(Deserialize)]
    struct Head {
        schema: u32,
    }
    let head: Head = serde_json::from_str(json).map_err(|e| invalid(format!("manifest.json: {e}")))?;
    if head.schema > SCHEMA_VERSION {
        return Err(Error::Precondition(
            "This mod list needs a newer version of Sovngarde. Update the app first.".into(),
        ));
    }
    let manifest: Manifest = serde_json::from_str(json).map_err(|e| invalid(format!("manifest.json: {e}")))?;
    validate(&manifest)?;
    Ok(manifest)
}

/// Build the published manifest from the sources. `resolve` asks Nexus about a Nexus file, and reads a URL
/// source's archive on this PC; checksums already in `previous` are kept for files that did not change. A bundled
/// mod's files come from the sources. Returns the manifest and warnings for the curator.
pub fn build(
    sources: &Sources,
    previous: Option<&Manifest>,
    resolve: &mut dyn FnMut(&Source) -> Result<ResolvedFile>,
) -> Result<(Manifest, Vec<String>)> {
    let mut warnings = Vec::new();
    let mut mods = Vec::new();
    let list = &sources.list;
    let files: Vec<ListFile> = sources.files.iter().map(|f| ListFile::new(&f.path, &f.bytes)).collect();
    for (id, source) in &sources.mods {
        let base = |version: String, size: u64, blake3: Option<String>| ManifestMod {
            id: id.clone(),
            name: source.name.clone(),
            why: source.why.clone(),
            source: source.source.clone(),
            install: source.install.clone(),
            version,
            size,
            blake3,
        };
        match &source.source {
            Source::Nexus(file) => {
                let info = resolve(&source.source).map_err(|e| invalid(format!("{id}: {e}")))?;
                if !matches!(info.category.as_str(), "MAIN" | "OPTIONAL" | "UPDATE" | "MISCELLANEOUS") {
                    warnings.push(format!("{id}: Nexus lists file {} as {}", file.file_id, info.category));
                }
                let blake3 = info.blake3.clone().or_else(|| {
                    previous
                        .and_then(|p| p.mods.iter().find(|m| m.source == source.source && m.size == info.size))
                        .and_then(|m| m.blake3.clone())
                });
                mods.push(base(info.version, info.size, blake3));
            }
            Source::Url(url) => {
                let info = resolve(&source.source).map_err(|e| invalid(format!("{id}: {e}")))?;
                let blake3 = info.blake3.clone().or_else(|| {
                    previous
                        .and_then(|p| p.mods.iter().find(|m| m.source == source.source && m.size == info.size))
                        .and_then(|m| m.blake3.clone())
                });
                if blake3.is_none() {
                    return Err(invalid(format!(
                        "{id}: a file from a link needs its BLAKE3. Download it first: `sovngarde curate get --url {}`",
                        url.link
                    )));
                }
                mods.push(base(url.version.clone(), info.size, blake3));
            }
            Source::Bundled(folder) => {
                let own: Vec<&ListFile> = files.iter().filter(|f| f.split().0.eq_ignore_ascii_case(folder)).collect();
                if own.is_empty() {
                    return Err(invalid(format!("{id}: {FILES_DIR}/{folder}/ has no files")));
                }
                let hash = bundle_hash(own.iter().map(|f| (f.split().1, f.blake3.as_str())));
                let size = own.iter().map(|f| f.size).sum();
                // The list version that last changed the files: an unchanged mod keeps its version.
                let version = previous
                    .and_then(|p| p.mods.iter().find(|m| &m.id == id && m.blake3.as_deref() == Some(hash.as_str())))
                    .map(|m| m.version.clone())
                    .unwrap_or_else(|| list.version.clone());
                mods.push(base(version, size, Some(hash)));
            }
        }
    }
    let mut manifest = Manifest {
        schema: 1,
        name: list.name.clone(),
        version: list.version.clone(),
        channel: list.channel.clone(),
        game: list.game.clone(),
        min_app_version: list.min_app_version.clone(),
        saves_from: list.saves_from.clone(),
        mods,
        sections: list.sections.clone(),
        plugins: list.plugins.clone(),
        options: list.options.clone(),
        files,
        clean: list.clean.clone(),
        pgpatcher: list.pgpatcher.clone(),
        lod: list.lod.clone(),
    };
    if manifest.needs_schema_5() {
        manifest.schema = 5;
    } else if manifest.needs_schema_4() {
        manifest.schema = 4;
    } else if manifest.needs_schema_3() {
        manifest.schema = 3;
    } else if manifest.needs_schema_2() {
        manifest.schema = 2;
    }
    validate(&manifest)?;
    Ok((manifest, warnings))
}

/// The canonical JSON text: fixed key order, two-space indent, trailing newline.
pub fn to_json(manifest: &Manifest) -> Result<String> {
    Ok(serde_json::to_string_pretty(manifest)? + "\n")
}

/// Check that a built manifest still matches its sources (everything the curator
/// writes; the Nexus facts are not checked). Used by tests and `modlist build --check`.
pub fn matches_sources(manifest: &Manifest, sources: &Sources) -> Result<()> {
    let list = &sources.list;
    let stale = |what: &str| {
        Err(invalid(format!("manifest.json is out of date ({what} changed). Run `sovngarde modlist build`.")))
    };
    if manifest.name != list.name
        || manifest.version != list.version
        || manifest.channel != list.channel
        || manifest.game != list.game
        || manifest.min_app_version != list.min_app_version
        || manifest.saves_from != list.saves_from
    {
        return stale("modlist.toml");
    }
    if manifest.plugins != list.plugins {
        return stale("plugins");
    }
    if manifest.sections != list.sections {
        return stale("sections");
    }
    if manifest.options != list.options {
        return stale("options");
    }
    if manifest.clean != list.clean {
        return stale("clean");
    }
    if manifest.pgpatcher != list.pgpatcher {
        return stale("pgpatcher");
    }
    if manifest.lod != list.lod {
        return stale("lod");
    }
    if manifest.mods.len() != sources.mods.len() {
        return stale("mods");
    }
    for (built, (id, source)) in manifest.mods.iter().zip(&sources.mods) {
        if &built.id != id
            || built.name != source.name
            || built.why != source.why
            || built.source != source.source
            || built.install != source.install
        {
            return stale(&format!("mods/{id}.toml"));
        }
        if let Source::Url(url) = &source.source
            && built.version != url.version
        {
            return stale(&format!("mods/{id}.toml"));
        }
    }
    if manifest.files.len() != sources.files.len()
        || manifest
            .files
            .iter()
            .zip(&sources.files)
            .any(|(built, file)| built.path != file.path || built.blake3 != blake3::hash(&file.bytes).to_hex().as_str())
    {
        return stale(FILES_DIR);
    }
    Ok(())
}

/// Every rule a manifest's values must keep, whoever wrote it.
fn validate(manifest: &Manifest) -> Result<()> {
    if manifest.needs_schema_2() {
        if manifest.schema < 2 {
            return Err(invalid(
                "the list's own files, other sources, hidden files and optional mods need schema 2".into(),
            ));
        }
        if crate::update::compare_versions(&manifest.min_app_version, SCHEMA_2_MIN_APP).is_lt() {
            return Err(invalid(format!(
                "min_app_version must be {SCHEMA_2_MIN_APP} or newer: older apps can't read the list's own files, other \
                 sources, hidden files or optional mods"
            )));
        }
    }
    if manifest.needs_schema_3() {
        if manifest.schema < 3 {
            return Err(invalid("cleaning Bethesda's plugins (`clean`) needs schema 3".into()));
        }
        if crate::update::compare_versions(&manifest.min_app_version, SCHEMA_3_MIN_APP).is_lt() {
            return Err(invalid(format!(
                "min_app_version must be {SCHEMA_3_MIN_APP} or newer: older apps can't clean Bethesda's plugins"
            )));
        }
    }
    if manifest.needs_schema_4() {
        if manifest.schema < 4 {
            return Err(invalid("running PGPatcher (`pgpatcher`) needs schema 4".into()));
        }
        if crate::update::compare_versions(&manifest.min_app_version, SCHEMA_4_MIN_APP).is_lt() {
            return Err(invalid(format!(
                "min_app_version must be {SCHEMA_4_MIN_APP} or newer: older apps can't run PGPatcher"
            )));
        }
    }
    if manifest.needs_schema_5() {
        if manifest.schema < 5 {
            return Err(invalid("making the distant world (`lod`) needs schema 5".into()));
        }
        if crate::update::compare_versions(&manifest.min_app_version, SCHEMA_5_MIN_APP).is_lt() {
            return Err(invalid(format!(
                "min_app_version must be {SCHEMA_5_MIN_APP} or newer: older apps can't make the distant world"
            )));
        }
    }
    let sets_json = manifest.options.iter().flat_map(|o| &o.choices).flat_map(|c| &c.ini).any(|v| is_json(&v.file));
    if sets_json && crate::update::compare_versions(&manifest.min_app_version, JSON_OPTIONS_MIN_APP).is_lt() {
        return Err(invalid(format!(
            "min_app_version must be {JSON_OPTIONS_MIN_APP} or newer: older apps can't set values in JSON files"
        )));
    }
    if let Some(clean) = &manifest.clean {
        validate_clean(clean)?;
    }
    if let Some(pgpatcher) = &manifest.pgpatcher {
        validate_pgpatcher(pgpatcher)?;
    }
    if let Some(lod) = &manifest.lod {
        validate_lod(lod, manifest)?;
    }
    validate_files(manifest)?;
    let mut ids = HashSet::new();
    let mut names = HashSet::new();
    for m in &manifest.mods {
        if m.id.is_empty() || !m.id.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-') {
            return Err(invalid(format!("mod id '{}' must use a-z, 0-9 and '-'", m.id)));
        }
        if !ids.insert(m.id.as_str()) {
            return Err(invalid(format!("mod id '{}' appears twice", m.id)));
        }
        if !is_safe_name(&m.name) {
            return Err(invalid(format!("{}: '{}' cannot be a folder name", m.id, m.name)));
        }
        if !names.insert(m.name.to_lowercase()) {
            return Err(invalid(format!("{}: another mod is also called '{}'", m.id, m.name)));
        }
        if m.size == 0 {
            return Err(invalid(format!("{}: size is missing", m.id)));
        }
        if let Some(hash) = &m.blake3
            && !is_hash(hash)
        {
            return Err(invalid(format!("{}: blake3 must be 64 hex characters", m.id)));
        }
        match &m.install {
            Install::Plain { data, game_root, .. } => {
                for path in [data, game_root].into_iter().flatten() {
                    if !(path == "." || is_safe_relative(path)) {
                        return Err(invalid(format!(
                            "{}: install path '{path}' must be a relative path inside the archive",
                            m.id
                        )));
                    }
                }
            }
            Install::Fomod { choices, .. } => validate_choices(&m.id, choices)?,
        }
        validate_hide(&m.id, m.install.hide())?;
        match &m.source {
            Source::Nexus(_) => {}
            Source::Url(url) => {
                let link = url.link.as_str();
                if !link.starts_with("https://")
                    || link.len() > 2000
                    || link.chars().any(|c| c.is_whitespace() || c.is_control())
                    || !is_safe_name(&url.file_name())
                {
                    return Err(invalid(format!("{}: '{link}' must be an https:// link to a file", m.id)));
                }
                if url.version.trim().is_empty() {
                    return Err(invalid(format!("{}: a file from a link needs its version", m.id)));
                }
                if m.blake3.is_none() {
                    return Err(invalid(format!("{}: a file from a link needs its BLAKE3", m.id)));
                }
            }
            Source::Bundled(folder) => {
                if !is_safe_name(folder) {
                    return Err(invalid(format!("{}: '{folder}' can't be a folder name", m.id)));
                }
                if m.install != Install::default() {
                    return Err(invalid(format!(
                        "{}: a bundled mod installs its files as they are: leave out [install]",
                        m.id
                    )));
                }
                let own: Vec<&ListFile> = manifest.bundled_files(folder).collect();
                let hash = bundle_hash(own.iter().map(|f| (f.split().1, f.blake3.as_str())));
                if own.is_empty()
                    || m.blake3.as_deref() != Some(hash.as_str())
                    || m.size != own.iter().map(|f| f.size).sum::<u64>()
                {
                    return Err(invalid(format!(
                        "{}: its size and blake3 must match its files in {FILES_DIR}/{folder}/",
                        m.id
                    )));
                }
            }
        }
    }
    let bundled: Vec<&str> = manifest
        .mods
        .iter()
        .filter_map(|m| match &m.source {
            Source::Bundled(folder) => Some(folder.as_str()),
            _ => None,
        })
        .collect();
    for file in &manifest.files {
        if !bundled.iter().any(|f| f.eq_ignore_ascii_case(file.split().0)) {
            return Err(invalid(format!("{FILES_DIR}/{}: no bundled mod installs it", file.path)));
        }
    }
    let mut folders = HashSet::new();
    if let Some(folder) = bundled.iter().find(|f| !folders.insert(f.to_lowercase())) {
        return Err(invalid(format!("two mods install {FILES_DIR}/{folder}/")));
    }
    if !manifest.sections.is_empty() {
        let mut section_names = HashSet::new();
        for section in &manifest.sections {
            if section.mods.is_empty() || !is_safe_name(&separator_folder(&section.name)) {
                return Err(invalid(format!(
                    "section '{}' needs a folder-safe name and at least one mod",
                    section.name
                )));
            }
            if !section_names.insert(section.name.to_lowercase()) {
                return Err(invalid(format!("section '{}' appears twice", section.name)));
            }
        }
        let in_sections: Vec<&str> = manifest.sections.iter().flat_map(|s| s.mods.iter().map(String::as_str)).collect();
        let in_mods: Vec<&str> = manifest.mods.iter().map(|m| m.id.as_str()).collect();
        if in_sections != in_mods {
            return Err(invalid("the sections must name every mod once, in the mods' order".into()));
        }
    }
    let mut plugins = HashSet::new();
    for p in &manifest.plugins {
        let ext = Path::new(p).extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
        if !is_safe_name(p) || !matches!(ext.as_str(), "esp" | "esm" | "esl") {
            return Err(invalid(format!("'{p}' is not a plugin file name (.esp, .esm or .esl)")));
        }
        if !plugins.insert(p.to_lowercase()) {
            return Err(invalid(format!("plugin '{p}' appears twice")));
        }
    }
    if let Some(from) = &manifest.saves_from
        && (!from.starts_with(|c: char| c.is_ascii_digit())
            || crate::update::compare_versions(from, &manifest.version).is_gt())
    {
        return Err(invalid(format!("saves_from '{from}' must be a version no newer than {}", manifest.version)));
    }
    validate_options(&manifest.options)?;
    // An optional mod is a mod of the list, and one option turns it on and off.
    let mut optional = HashSet::new();
    for option in &manifest.options {
        for id in option.mods() {
            if !manifest.mods.iter().any(|m| m.id == id) {
                return Err(invalid(format!("option '{}' names the mod '{id}', which isn't in the list", option.id)));
            }
            if !optional.insert(id) {
                return Err(invalid(format!("the mod '{id}' is in two options: one option turns a mod on and off")));
            }
        }
    }
    Ok(())
}

/// The list's own files: safe paths, once each, bytes that match their size and BLAKE3, and not too much in all.
fn validate_files(manifest: &Manifest) -> Result<()> {
    let mut paths = HashSet::new();
    let mut total = 0u64;
    for file in &manifest.files {
        let (folder, rest) = file.split();
        if !is_safe_name(folder) || rest.is_empty() || !is_safe_relative(rest) || file.path.contains('\\') {
            return Err(invalid(format!("{FILES_DIR}/{}: not a safe path in a mod folder, with '/'", file.path)));
        }
        if !paths.insert(file.path.to_lowercase()) {
            return Err(invalid(format!("{FILES_DIR}/{} appears twice", file.path)));
        }
        let bytes = file.bytes()?;
        if bytes.len() as u64 != file.size || blake3::hash(&bytes).to_hex().as_str() != file.blake3 {
            return Err(invalid(format!("{FILES_DIR}/{}: its bytes don't match its size and blake3", file.path)));
        }
        total += file.size;
    }
    if total > MAX_LIST_FILES_SIZE {
        return Err(invalid(format!(
            "the list's own files add up to {total} bytes, more than the {MAX_LIST_FILES_SIZE} the manifest carries"
        )));
    }
    if manifest.files.windows(2).any(|w| w[0].path >= w[1].path) {
        return Err(invalid(format!("{FILES_DIR}: the files must be sorted by path")));
    }
    Ok(())
}

/// A mod's `hide` patterns: relative paths with `/`, no `..`, each once.
pub fn validate_hide(id: &str, patterns: &[String]) -> Result<()> {
    let mut seen = HashSet::new();
    for p in patterns {
        let body = p.trim_end_matches('/');
        let ok = !body.is_empty()
            && !p.starts_with('/')
            && !p.contains('\\')
            && body.split('/').all(|part| !part.is_empty() && part != ".." && part != ".")
            && !p.chars().any(|c| c.is_control() || "<>:\"|?".contains(c));
        if !ok {
            return Err(invalid(format!("{id}: hide pattern '{p}' must be a path in the mod folder, with '/'")));
        }
        if !seen.insert(p.to_lowercase()) {
            return Err(invalid(format!("{id}: hide pattern '{p}' appears twice")));
        }
    }
    Ok(())
}

/// The plugins are Bethesda's own (the base game's masters, Creation Club), each once, with two different hashes.
fn validate_pgpatcher(spec: &PgPatcherSpec) -> Result<()> {
    if spec.version.trim().is_empty() {
        return Err(invalid("pgpatcher: name the PGPatcher version the list was tested with".into()));
    }
    if spec.patchers.is_empty() {
        return Err(invalid("pgpatcher: no patcher; leave `[pgpatcher]` out instead".into()));
    }
    let mut seen = HashSet::new();
    if let Some(twice) = spec.patchers.iter().find(|p| !seen.insert(**p)) {
        return Err(invalid(format!("pgpatcher: {twice:?} appears twice")));
    }
    Ok(())
}

/// Each program once, from outside the list, with a size and a BLAKE3. The ground-only mod is one of the list's, and
/// no option turns it on.
fn validate_lod(spec: &LodSpec, manifest: &Manifest) -> Result<()> {
    for program in crate::lod::Program::ALL {
        let count = spec.tools.iter().filter(|t| t.program == program).count();
        if count != 1 {
            return Err(invalid(format!("lod: name {} once, not {count} times", program.name())));
        }
    }
    for tool in &spec.tools {
        let name = tool.program.name();
        if tool.version.trim().is_empty() {
            return Err(invalid(format!("lod: name {name}'s version")));
        }
        match &tool.source {
            Source::Nexus(_) => {}
            Source::Url(url) if url.link.starts_with("https://") => {}
            Source::Url(_) => return Err(invalid(format!("lod: {name}'s link must start with https://"))),
            Source::Bundled(_) => return Err(invalid(format!("lod: {name} can't ship inside the list"))),
        }
        if tool.size == 0 || tool.blake3.len() != 64 || !tool.blake3.chars().all(|c| c.is_ascii_hexdigit()) {
            return Err(invalid(format!("lod: {name} needs its exact size and BLAKE3")));
        }
    }
    if let Some(id) = &spec.ground_only {
        if !manifest.mods.iter().any(|m| &m.id == id) {
            return Err(invalid(format!("lod: the list has no mod '{id}' (ground_only)")));
        }
        if manifest.option_of(id).is_some() {
            return Err(invalid(format!("lod: '{id}' (ground_only) can't belong to an option too")));
        }
    }
    Ok(())
}

fn validate_clean(clean: &Clean) -> Result<()> {
    if clean.sseedit.trim().is_empty() {
        return Err(invalid("clean: name the SSEEdit version that made the hashes".into()));
    }
    if clean.plugins.is_empty() {
        return Err(invalid("clean: no plugin to clean; leave `[clean]` out instead".into()));
    }
    let mut seen = HashSet::new();
    for p in &clean.plugins {
        let lower = p.plugin.to_ascii_lowercase();
        let official = crate::modlist::BASE_MASTERS.iter().any(|m| m.eq_ignore_ascii_case(&p.plugin))
            || (crate::game::is_plugin_name(&lower) && crate::game::is_creation_club_file(&lower));
        if !official || !is_safe_name(&p.plugin) {
            return Err(invalid(format!("clean: {} isn't one of Bethesda's plugins", p.plugin)));
        }
        if !seen.insert(lower) {
            return Err(invalid(format!("clean: {} appears twice", p.plugin)));
        }
        if !is_hash(&p.before) || !is_hash(&p.after) {
            return Err(invalid(format!("clean: {} needs a BLAKE3 before and after", p.plugin)));
        }
        if p.before == p.after {
            return Err(invalid(format!("clean: SSEEdit leaves {} as it is; leave it out", p.plugin)));
        }
    }
    Ok(())
}

fn is_hash(hash: &str) -> bool {
    hash.len() == 64 && hash.chars().all(|c| c.is_ascii_hexdigit())
}

/// Each option has a kebab-case id, at least one choice, a default and presets that name its choices, and choices
/// that set the same keys in files Sovngarde may write.
fn validate_options(options: &[ListOption]) -> Result<()> {
    let mut ids = HashSet::new();
    for option in options {
        let id = &option.id;
        if id.is_empty() || !id.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-') {
            return Err(invalid(format!("option id '{id}' must use a-z, 0-9 and '-'")));
        }
        if !ids.insert(id.as_str()) {
            return Err(invalid(format!("option '{id}' appears twice")));
        }
        if option.name.trim().is_empty() || option.why.trim().is_empty() {
            return Err(invalid(format!("option '{id}' needs a name and a why")));
        }
        if option.choices.is_empty() {
            return Err(invalid(format!("option '{id}' needs at least one choice")));
        }
        // The pack is picked once, so switching between choices would do nothing.
        let picks_pack =
            |c: &OptionChoice| c.ini.iter().any(|v| v.file.eq_ignore_ascii_case(crate::graphics::CS_SETTINGS));
        if option.choices.len() > 1 && option.choices.iter().any(picks_pack) {
            return Err(invalid(format!("option '{id}': an option that picks a preset pack has one choice")));
        }
        let mut choice_ids = HashSet::new();
        let turns_mods = !option.mods().is_empty();
        for choice in &option.choices {
            if choice.id.trim().is_empty() || choice.name.trim().is_empty() || !choice_ids.insert(choice.id.as_str()) {
                return Err(invalid(format!("option '{id}': each choice needs its own id and a name")));
            }
            if choice.ini.is_empty() && !turns_mods {
                return Err(invalid(format!("option '{id}', choice '{}': no INI values and no mods", choice.id)));
            }
            let mut mods = HashSet::new();
            for m in &choice.mods {
                if m.is_empty() || !m.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-') {
                    return Err(invalid(format!("option '{id}', choice '{}': '{m}' isn't a mod id", choice.id)));
                }
                if !mods.insert(m.as_str()) {
                    return Err(invalid(format!("option '{id}', choice '{}': '{m}' appears twice", choice.id)));
                }
            }
            let mut keys = HashSet::new();
            for value in &choice.ini {
                validate_ini_value(id, value)?;
                if !keys.insert((value.file.to_lowercase(), value.section.to_lowercase(), value.key.to_lowercase())) {
                    return Err(invalid(format!(
                        "option '{id}', choice '{}': [{}] {} is set twice",
                        choice.id, value.section, value.key
                    )));
                }
            }
        }
        let keys = |c: &OptionChoice| {
            let mut k: Vec<_> =
                c.ini.iter().map(|v| (v.file.to_lowercase(), v.section.to_lowercase(), v.key.to_lowercase())).collect();
            k.sort();
            k
        };
        let first = keys(&option.choices[0]);
        if option.choices.iter().any(|c| keys(c) != first) {
            return Err(invalid(format!("option '{id}': every choice must set the same keys")));
        }
        if option.choice(&option.default).is_none() {
            return Err(invalid(format!("option '{id}': default '{}' is not one of its choices", option.default)));
        }
        for (preset, choice) in &option.presets {
            if !OPTION_PRESETS.contains(&preset.as_str()) {
                return Err(invalid(format!("option '{id}': '{preset}' is not a preset (Low, Medium, High, Ultra)")));
            }
            if option.choice(choice).is_none() {
                return Err(invalid(format!(
                    "option '{id}': preset {preset} names '{choice}', not one of its choices"
                )));
            }
        }
    }
    Ok(())
}

fn is_json(file: &str) -> bool {
    file.to_lowercase().ends_with(".json")
}

fn validate_ini_value(option: &str, value: &IniValue) -> Result<()> {
    // The player's own settings: a list may only pick the preset pack.
    if value.file.eq_ignore_ascii_case(crate::graphics::CS_SETTINGS)
        && (value.section != "Presets" || value.key != "activePackId" || !is_pack_name(&value.value))
    {
        return Err(invalid(format!(
            "option '{option}': in {} a list only sets [Presets] activePackId, to a pack's folder name",
            value.file
        )));
    }
    let profile_ini = crate::mo2::PROFILE_INIS.iter().any(|f| f.eq_ignore_ascii_case(&value.file));
    let data_ini = is_safe_relative(&value.file)
        && !value.file.contains('\\')
        && (value.file.to_lowercase().ends_with(".ini") || is_json(&value.file))
        && !value.file.to_lowercase().starts_with("root/");
    if !(profile_ini || data_ini) {
        return Err(invalid(format!(
            "option '{option}': '{}' must be a profile INI, or an .ini or .json path under Data, with '/'",
            value.file
        )));
    }
    let bad = |text: &str| text.contains(['\r', '\n']);
    if value.section.trim().is_empty()
        || value.key.trim().is_empty()
        || bad(&value.section)
        || bad(&value.key)
        || bad(&value.value)
        || value.section.contains([']', '['])
        || value.key.contains('=')
    {
        return Err(invalid(format!("option '{option}': [{}] {} is not a valid INI entry", value.section, value.key)));
    }
    Ok(())
}

fn is_pack_name(name: &str) -> bool {
    is_safe_relative(name) && !name.contains(['/', '\\', ':'])
}

/// The shape of a mod's FOMOD choices. Whether they fit the installer is checked against the archive
/// ([`crate::fomod::run`]).
pub fn validate_choices(id: &str, choices: &[FomodChoice]) -> Result<()> {
    let mut seen = HashSet::new();
    for c in choices {
        if c.step.trim().is_empty() || c.group.trim().is_empty() {
            return Err(invalid(format!("{id}: each FOMOD choice needs a step and a group")));
        }
        if !seen.insert((c.step.trim(), c.group.trim())) {
            return Err(invalid(format!("{id}: two FOMOD choices for {} / {}", c.step, c.group)));
        }
        let mut options = HashSet::new();
        for name in &c.select {
            if name.trim().is_empty() || !options.insert(name.trim()) {
                return Err(invalid(format!("{id}: {} / {} selects an empty or repeated option", c.step, c.group)));
            }
        }
    }
    Ok(())
}

/// MO2's folder for a separator: the name MO2 shows, plus `_separator`.
pub fn separator_folder(name: &str) -> String {
    format!("{name}{SEPARATOR_SUFFIX}")
}

/// What MO2 adds to a separator's name to make its folder name.
pub const SEPARATOR_SUFFIX: &str = "_separator";

/// A single file or folder name that is valid on Windows and cannot escape its parent.
pub fn is_safe_name(name: &str) -> bool {
    const RESERVED: [&str; 4] = ["con", "prn", "aux", "nul"];
    let stem = name.split('.').next().unwrap_or("").to_lowercase();
    let reserved = RESERVED.contains(&stem.as_str())
        || ((stem.starts_with("com") || stem.starts_with("lpt"))
            && stem.len() == 4
            && stem.as_bytes()[3].is_ascii_digit());
    !name.is_empty()
        && name.len() <= 120
        && !name.starts_with(' ')
        && !name.ends_with(['.', ' '])
        && !name.chars().any(|c| c.is_control() || "<>:\"/\\|?*".contains(c))
        && !reserved
}

fn is_safe_relative(path: &str) -> bool {
    !path.is_empty()
        && !path.starts_with(['/', '\\'])
        && path.split(['/', '\\']).all(|part| part != ".." && (part.is_empty() || is_safe_name(part)))
}

fn invalid(message: String) -> Error {
    Error::Precondition(format!("Mod list: {message}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn repo_modlist() -> std::path::PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../modlist")
    }

    #[test]
    fn bundled_manifest_matches_its_sources() {
        let manifest = bundled().unwrap();
        let sources = load_sources(&repo_modlist()).unwrap();
        matches_sources(&manifest, &sources).unwrap();
        let schema = if manifest.needs_schema_5() {
            5
        } else if manifest.needs_schema_4() {
            4
        } else if manifest.needs_schema_3() {
            3
        } else if manifest.needs_schema_2() {
            2
        } else {
            1
        };
        assert_eq!(manifest.schema, schema);
        assert_eq!(manifest.game.version, "1.5.97");
        // The bundled file is in canonical form.
        assert_eq!(to_json(&manifest).unwrap().replace("\r\n", "\n"), BUNDLED_JSON.replace("\r\n", "\n"));
    }

    #[test]
    fn refuses_newer_schema_and_unsafe_values() {
        let mut manifest = bundled().unwrap();
        manifest.schema = SCHEMA_VERSION + 1;
        let err = parse(&to_json(&manifest).unwrap()).unwrap_err();
        assert!(err.to_string().contains("newer version of Sovngarde"));

        let mut manifest = bundled().unwrap();
        manifest.mods[0].name = "..\\evil".into();
        assert!(parse(&to_json(&manifest).unwrap()).is_err());

        let mut manifest = bundled().unwrap();
        manifest.mods[0].install = Install::Plain { data: None, game_root: Some("../outside".into()), hide: vec![] };
        assert!(parse(&to_json(&manifest).unwrap()).is_err());

        assert!(is_safe_name("SkyUI_SE.esp") && is_safe_name("Address Library for SKSE Plugins"));
        assert!(!is_safe_name("CON") && !is_safe_name("com1.txt") && !is_safe_name("a/b") && !is_safe_name("x."));
    }

    #[test]
    fn saves_from_is_a_version_no_newer_than_the_list() {
        let mut manifest = bundled().unwrap();
        for ok in [None, Some("0.1.0"), Some(manifest.version.as_str())] {
            let mut m = manifest.clone();
            m.saves_from = ok.map(String::from);
            parse(&to_json(&m).unwrap()).unwrap();
        }
        for bad in ["99.0.0", "latest", ""] {
            manifest.saves_from = Some(bad.into());
            let err = parse(&to_json(&manifest).unwrap()).unwrap_err();
            assert!(err.to_string().contains("saves_from"), "{bad}: {err}");
        }
    }

    #[test]
    fn build_resolves_files_and_keeps_known_checksums() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(dir.path().join("mods")).unwrap();
        std::fs::write(
            dir.path().join("modlist.toml"),
            "name = \"T\"\nversion = \"1.0.0\"\nchannel = \"beta\"\nmin_app_version = \"0.1.0\"\nmods = [\"a\"]\n\
             plugins = [\"A.esp\"]\n[game]\nid = \"skyrimse\"\nversion = \"1.5.97\"\nedition = \"anniversary\"\n",
        )
        .unwrap();
        std::fs::write(
            dir.path().join("mods/a.toml"),
            "name = \"Mod A\"\nwhy = \"Test\"\n[source]\nnexus = { mod = 1, file = 2 }\n",
        )
        .unwrap();
        let sources = load_sources(dir.path()).unwrap();
        let mut resolve = |s: &Source| {
            let f = s.nexus().unwrap();
            assert_eq!((f.mod_id, f.file_id), (1, 2));
            Ok(ResolvedFile { version: "1.0".into(), size: 10, category: "OLD_VERSION".into(), blake3: None })
        };
        let (first, warnings) = build(&sources, None, &mut resolve).unwrap();
        assert_eq!(first.mods[0].install, Install::default());
        assert_eq!(warnings.len(), 1);
        matches_sources(&first, &sources).unwrap();

        let mut previous = first.clone();
        previous.mods[0].blake3 = Some("a".repeat(64));
        let (second, _) = build(&sources, Some(&previous), &mut resolve).unwrap();
        assert_eq!(second.mods[0].blake3, previous.mods[0].blake3);

        std::fs::write(dir.path().join("mods/stray.toml"), "").unwrap();
        assert!(load_sources(dir.path()).unwrap_err().to_string().contains("stray"));
    }

    #[test]
    fn fomod_choices_go_from_toml_to_json() {
        let toml = "name = \"Particle Patch\"\nwhy = \"Test\"\n[source]\nnexus = { mod = 65720, file = 790711 }\n\
                    [install]\nkind = \"fomod\"\n\
                    [[install.choices]]\nstep = \"Installation\"\ngroup = \"Installation Format\"\nselect = [\"BSA\"]\n\
                    [[install.choices]]\nstep = \"Installation\"\ngroup = \"Remove Fake Glow\"\nselect = []\n";
        let source: ModSource = toml::from_str(toml).unwrap();
        let Install::Fomod { choices, .. } = &source.install else { panic!("not a FOMOD install") };
        assert_eq!(choices.len(), 2);
        assert!(choices[1].select.is_empty());

        let mut manifest = bundled().unwrap();
        manifest.mods[0].install = source.install.clone();
        let json = to_json(&manifest).unwrap();
        assert!(json.contains("\"kind\": \"fomod\"") && json.contains("\"group\": \"Remove Fake Glow\""), "{json}");
        assert_eq!(parse(&json).unwrap().mods[0].install, source.install);

        // A choice needs a step and a group, once each, and `select` is written out, even when empty.
        let repeated = Install::Fomod { choices: vec![choices[0].clone(), choices[0].clone()], hide: vec![] };
        manifest.mods[0].install = repeated;
        assert!(parse(&to_json(&manifest).unwrap()).unwrap_err().to_string().contains("two FOMOD choices"));
        let no_select = toml.replace("select = []\n", "");
        assert!(toml::from_str::<ModSource>(&no_select).is_err());
    }

    #[test]
    fn sections_name_every_mod_in_order() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(dir.path().join("mods")).unwrap();
        for id in ["a", "b"] {
            std::fs::write(
                dir.path().join(format!("mods/{id}.toml")),
                format!(
                    "name = \"Mod {id}\"
why = \"Test\"
[source]
nexus = {{ mod = 1, file = 2 }}
"
                ),
            )
            .unwrap();
        }
        let head = "name = \"T\"
version = \"1.0.0\"
channel = \"beta\"
min_app_version = \"0.1.0\"
";
        let game = "[game]
id = \"skyrimse\"
version = \"1.5.97\"
edition = \"anniversary\"
";
        std::fs::write(
            dir.path().join("modlist.toml"),
            format!(
                "{head}[[section]]
name = \"Base\"
blurb = \"First\"
mods = [\"a\"]
[[section]]
name = \"Top\"
mods = [\"b\"]
{game}"
            ),
        )
        .unwrap();
        let sources = load_sources(dir.path()).unwrap();
        assert_eq!(sources.list.mods, ["a", "b"]);
        let mut resolve =
            |_: &Source| Ok(ResolvedFile { version: "1".into(), size: 1, category: "MAIN".into(), blake3: None });
        let (built, _) = build(&sources, None, &mut resolve).unwrap();
        assert_eq!(built.sections.len(), 2);
        assert_eq!(built.sections[0].blurb.as_deref(), Some("First"));
        matches_sources(&built, &sources).unwrap();
        let reparsed = parse(&to_json(&built).unwrap()).unwrap();
        assert_eq!(reparsed.sections, built.sections);

        let mut wrong = built.clone();
        wrong.sections[1].mods.clear();
        assert!(parse(&to_json(&wrong).unwrap()).is_err());
        let mut out_of_order = built.clone();
        out_of_order.sections.swap(0, 1);
        assert!(parse(&to_json(&out_of_order).unwrap()).is_err());

        std::fs::write(
            dir.path().join("modlist.toml"),
            format!(
                "{head}mods = [\"a\"]
[[section]]
name = \"X\"
mods = [\"b\"]
{game}"
            ),
        )
        .unwrap();
        assert!(load_sources(dir.path()).unwrap_err().to_string().contains("not both"));
    }

    fn option_toml(extra: &str) -> String {
        format!(
            r#"
id = "grass-distance"
name = "Grass distance"
why = "How far away grass is drawn."
default = "far"
presets = {{ Low = "game" }}
{extra}
[[choice]]
id = "far"
name = "Far"
ini = [{{ file = "SKSE/Plugins/GrassControl.ini", section = "GrassConfig", key = "Extend-grass-distance", value = "true" }}]

[[choice]]
id = "game"
name = "Game"
ini = [{{ file = "SKSE/Plugins/GrassControl.ini", section = "GrassConfig", key = "Extend-grass-distance", value = "false" }}]
"#
        )
    }

    #[test]
    fn an_option_sets_json_files_and_only_the_pack_of_the_players_settings() {
        let value = |file: &str, section: &str, key: &str, value: &str| IniValue {
            file: file.into(),
            section: section.into(),
            key: key.into(),
            value: value.into(),
        };
        assert!(validate_ini_value("a", &value("SKSE/Plugins/A/B.json", "One/Two", "x", "-2.43")).is_ok());
        assert!(validate_ini_value("a", &value("../B.json", "One", "x", "1")).is_err());
        assert!(validate_ini_value("a", &value("SKSE/Plugins/B.dll", "One", "x", "1")).is_err());
        let settings = crate::graphics::CS_SETTINGS;
        assert!(validate_ini_value("a", &value(settings, "Presets", "activePackId", "Golden Hour")).is_ok());
        assert!(validate_ini_value("a", &value(settings, "Presets", "activePackId", "../Golden Hour")).is_err());
        assert!(validate_ini_value("a", &value(settings, "Upscaling", "qualityMode", "1")).is_err());

        let mut old_app = bundled().unwrap();
        old_app.lod = None;
        old_app.schema = 4;
        old_app.min_app_version = "0.1.6".into();
        assert!(validate(&old_app).unwrap_err().to_string().contains("0.1.7"));
    }

    #[test]
    fn options_read_from_toml_and_check_their_choices() {
        let option: ListOption = toml::from_str(&option_toml("")).unwrap();
        assert_eq!(option.choices.len(), 2);
        assert_eq!(option.auto_choice("Low").id, "game");
        assert_eq!(option.auto_choice("Ultra").id, "far");
        validate_options(std::slice::from_ref(&option)).unwrap();

        let mut bad = option.clone();
        bad.default = "near".into();
        assert!(validate_options(&[bad]).unwrap_err().to_string().contains("default"));
        let mut bad = option.clone();
        bad.presets.insert("Potato".into(), "far".into());
        assert!(validate_options(&[bad]).unwrap_err().to_string().contains("not a preset"));
        let mut bad = option.clone();
        bad.choices[1].ini[0].key = "Overwrite-grass-distance".into();
        assert!(validate_options(&[bad]).unwrap_err().to_string().contains("same keys"));
        let mut bad = option.clone();
        bad.choices[0].ini[0].file = "../Skyrim.ini".into();
        assert!(validate_options(&[bad]).unwrap_err().to_string().contains("profile INI"));
        let mut bad = option.clone();
        bad.choices[0].ini[0].file = "Root/thing.ini".into();
        assert!(validate_options(&[bad]).is_err());
        let mut profile = option.clone();
        for choice in &mut profile.choices {
            choice.ini[0].file = "skyrimprefs.ini".into();
        }
        validate_options(&[profile]).unwrap();
        assert!(validate_options(&[option.clone(), option]).unwrap_err().to_string().contains("twice"));
    }

    /// A list with its own files, a file from a link, hidden files and an optional mod.
    fn schema_2_list(dir: &Path) {
        std::fs::create_dir_all(dir.join("mods")).unwrap();
        std::fs::create_dir_all(dir.join("files/patch/MCM/Settings")).unwrap();
        std::fs::write(dir.join("files/patch/Sovngarde Patch.esp"), b"TES4 patch").unwrap();
        std::fs::write(dir.join("files/patch/MCM/Settings/SkyUI.ini"), "[General]\r\nb=1\r\n").unwrap();
        let mods = [
            (
                "a",
                "[source]\nnexus = { mod = 1, file = 2 }\n[install]\nkind = \"plain\"\nhide = [\"textures/x/*.dds\"]\n",
            ),
            ("gh", "[source]\nurl = { link = \"https://example.com/dl/Tool-1.2.7z?x=1\", version = \"1.2\" }\n"),
            ("patch", "[source]\nbundled = \"patch\"\n"),
        ];
        for (id, body) in mods {
            std::fs::write(dir.join(format!("mods/{id}.toml")), format!("name = \"Mod {id}\"\nwhy = \"Test\"\n{body}"))
                .unwrap();
        }
        std::fs::write(
            dir.join("modlist.toml"),
            r#"name = "T"
version = "1.0.0"
channel = "beta"
min_app_version = "0.1.4"
mods = ["a", "gh", "patch"]
plugins = ["Sovngarde Patch.esp"]

[[option]]
id = "tool"
name = "Tool"
why = "Test."
default = "on"
[[option.choice]]
id = "on"
name = "On"
mods = ["gh"]
[[option.choice]]
id = "off"
name = "Off"

[game]
id = "skyrimse"
version = "1.5.97"
edition = "anniversary"
"#,
        )
        .unwrap();
    }

    fn resolve_test(source: &Source) -> Result<ResolvedFile> {
        let blake3 = matches!(source, Source::Url(_)).then(|| "b".repeat(64));
        Ok(ResolvedFile { version: "9".into(), size: 7, category: "MAIN".into(), blake3 })
    }

    #[test]
    fn the_lists_own_files_ship_inside_the_manifest() {
        let dir = tempfile::tempdir().unwrap();
        schema_2_list(dir.path());
        let sources = load_sources(dir.path()).unwrap();
        assert_eq!(
            sources.files.iter().map(|f| f.path.as_str()).collect::<Vec<_>>(),
            ["patch/MCM/Settings/SkyUI.ini", "patch/Sovngarde Patch.esp"]
        );
        let (built, _) = build(&sources, None, &mut resolve_test).unwrap();
        assert_eq!(built.schema, 2);
        matches_sources(&built, &sources).unwrap();
        let patch = built.mods.iter().find(|m| m.id == "patch").unwrap();
        assert_eq!((patch.version.as_str(), patch.size, patch.download_size()), ("1.0.0", 10 + 16, 0));
        assert_eq!(built.bundled_files("patch").count(), 2);
        let gh = built.mods.iter().find(|m| m.id == "gh").unwrap();
        assert_eq!((gh.version.as_str(), gh.page_url()), ("1.2", None));
        let Source::Url(url) = &gh.source else { panic!("not a link") };
        assert_eq!(url.file_name(), "Tool-1.2.7z");
        let json = to_json(&built).unwrap();
        let reparsed = parse(&json).unwrap();
        assert_eq!(reparsed, built);
        assert_eq!(reparsed.files[1].bytes().unwrap(), b"TES4 patch");
        assert_eq!(reparsed.option_of("gh").map(|o| o.id.as_str()), Some("tool"));

        // An unchanged bundled mod keeps the version that last changed it.
        let mut next = sources.clone();
        next.list.version = "1.1.0".into();
        let (second, _) = build(&next, Some(&built), &mut resolve_test).unwrap();
        assert_eq!(second.mods[2].version, "1.0.0");
        next.files[1].bytes = b"TES4 patch 2".to_vec();
        let (third, _) = build(&next, Some(&built), &mut resolve_test).unwrap();
        assert_eq!(third.mods[2].version, "1.1.0");
        let mut changed_file = sources.clone();
        changed_file.files[1].bytes = b"TES4 patch 2".to_vec();
        assert!(matches_sources(&built, &changed_file).unwrap_err().to_string().contains("files"));

        // The manifest's bytes must match their hash, and the files their mod.
        let mut tampered = built.clone();
        tampered.files[1].data = base64::engine::general_purpose::STANDARD.encode(b"evil");
        assert!(parse(&to_json(&tampered).unwrap()).unwrap_err().to_string().contains("don't match"));
        let mut old_app = built.clone();
        old_app.min_app_version = "0.1.3".into();
        assert!(parse(&to_json(&old_app).unwrap()).unwrap_err().to_string().contains("0.1.4"));
        let mut old_schema = built.clone();
        old_schema.schema = 1;
        assert!(parse(&to_json(&old_schema).unwrap()).is_err());

        // A file outside a bundled mod's folder is an error.
        std::fs::create_dir_all(dir.path().join("files/stray")).unwrap();
        std::fs::write(dir.path().join("files/stray/x.ini"), "").unwrap();
        assert!(load_sources(dir.path()).unwrap_err().to_string().contains("files/stray/x.ini"));
    }

    #[test]
    fn cleaning_needs_schema_3_and_bethesdas_plugins() {
        let dir = tempfile::tempdir().unwrap();
        schema_2_list(dir.path());
        let path = dir.path().join("modlist.toml");
        let text = std::fs::read_to_string(&path)
            .unwrap()
            .replace("min_app_version = \"0.1.4\"", "min_app_version = \"0.1.5\"");
        let clean = format!(
            "[clean]\nsseedit = \"4.1.5f\"\nplugins = [\n  {{ plugin = \"Update.esm\", before = \"{}\", after = \"{}\" }},\n]\n\n[game]",
            "a".repeat(64),
            "b".repeat(64)
        );
        std::fs::write(&path, text.replace("[game]", &clean)).unwrap();
        let sources = load_sources(dir.path()).unwrap();
        let (built, _) = build(&sources, None, &mut resolve_test).unwrap();
        assert_eq!(built.schema, 3);
        assert_eq!(built.clean.as_ref().map(|c| c.plugins[0].plugin.as_str()), Some("Update.esm"));
        matches_sources(&built, &sources).unwrap();
        let json = to_json(&built).unwrap();
        assert!(json.contains("\"clean\": {"));
        assert_eq!(parse(&json).unwrap(), built);

        let mut old_app = built.clone();
        old_app.min_app_version = "0.1.4".into();
        assert!(parse(&to_json(&old_app).unwrap()).unwrap_err().to_string().contains("0.1.5"));
        let mut old_schema = built.clone();
        old_schema.schema = 2;
        assert!(parse(&to_json(&old_schema).unwrap()).unwrap_err().to_string().contains("schema 3"));
        let mut not_bethesda = built.clone();
        not_bethesda.clean.as_mut().unwrap().plugins[0].plugin = "Lux.esp".into();
        assert!(parse(&to_json(&not_bethesda).unwrap()).unwrap_err().to_string().contains("Bethesda"));
        let mut unchanged = built.clone();
        unchanged.clean.as_mut().unwrap().plugins[0].after = "a".repeat(64);
        assert!(parse(&to_json(&unchanged).unwrap()).unwrap_err().to_string().contains("leave it out"));
        let mut twice = built.clone();
        let first = twice.clean.as_ref().unwrap().plugins[0].clone();
        twice.clean.as_mut().unwrap().plugins.push(CleanPlugin { plugin: "update.ESM".into(), ..first });
        assert!(parse(&to_json(&twice).unwrap()).unwrap_err().to_string().contains("twice"));
        let mut stale = sources.clone();
        stale.list.clean = None;
        assert!(matches_sources(&built, &stale).unwrap_err().to_string().contains("clean"));
    }

    #[test]
    fn pgpatcher_needs_schema_4_and_names_its_version_and_patchers() {
        let dir = tempfile::tempdir().unwrap();
        schema_2_list(dir.path());
        let path = dir.path().join("modlist.toml");
        let text = std::fs::read_to_string(&path)
            .unwrap()
            .replace("min_app_version = \"0.1.4\"", "min_app_version = \"0.1.6\"");
        let spec = "[pgpatcher]
version = \"2.5.0\"
patchers = [\"truepbr\", \"parallax\", \"hair-flow-map\"]

[game]";
        std::fs::write(&path, text.replace("[game]", spec)).unwrap();
        let sources = load_sources(dir.path()).unwrap();
        let (built, _) = build(&sources, None, &mut resolve_test).unwrap();
        assert_eq!(built.schema, 4);
        let patchers = &built.pgpatcher.as_ref().unwrap().patchers;
        assert_eq!(
            patchers,
            &[
                crate::pgpatcher::Patcher::TruePbr,
                crate::pgpatcher::Patcher::Parallax,
                crate::pgpatcher::Patcher::HairFlowMap
            ]
        );
        matches_sources(&built, &sources).unwrap();
        let json = to_json(&built).unwrap();
        assert!(json.contains("\"pgpatcher\": {") && json.contains("\"hair-flow-map\""));
        assert_eq!(parse(&json).unwrap(), built);

        let mut old_app = built.clone();
        old_app.min_app_version = "0.1.5".into();
        assert!(parse(&to_json(&old_app).unwrap()).unwrap_err().to_string().contains("0.1.6"));
        let mut old_schema = built.clone();
        old_schema.schema = 3;
        assert!(parse(&to_json(&old_schema).unwrap()).unwrap_err().to_string().contains("schema 4"));
        let mut no_version = built.clone();
        no_version.pgpatcher.as_mut().unwrap().version = " ".into();
        assert!(parse(&to_json(&no_version).unwrap()).unwrap_err().to_string().contains("version"));
        let mut none = built.clone();
        none.pgpatcher.as_mut().unwrap().patchers.clear();
        assert!(parse(&to_json(&none).unwrap()).unwrap_err().to_string().contains("leave"));
        let mut twice = built.clone();
        twice.pgpatcher.as_mut().unwrap().patchers.push(crate::pgpatcher::Patcher::Parallax);
        assert!(parse(&to_json(&twice).unwrap()).unwrap_err().to_string().contains("twice"));
        let unknown = json.replace("\"hair-flow-map\"", "\"hair-flow\"");
        assert!(parse(&unknown).is_err(), "a patcher this app doesn't know");
        let mut stale = sources.clone();
        stale.list.pgpatcher = None;
        assert!(matches_sources(&built, &stale).unwrap_err().to_string().contains("pgpatcher"));
    }

    #[test]
    fn the_distant_world_needs_schema_5_and_each_program_once() {
        let dir = tempfile::tempdir().unwrap();
        schema_2_list(dir.path());
        let path = dir.path().join("modlist.toml");
        let text = std::fs::read_to_string(&path)
            .unwrap()
            .replace("min_app_version = \"0.1.4\"", "min_app_version = \"0.1.8\"");
        let hash = "a".repeat(64);
        let tool = |program: &str, source: &str| {
            format!(
                "[[lod.tool]]\nprogram = \"{program}\"\nversion = \"1\"\nsource = {{ {source} }}\nsize = 5\n\
                 blake3 = \"{hash}\"\n\n"
            )
        };
        let spec = [
            "[lod]\n\n".to_string(),
            tool("faster-ngio", "nexus = { mod = 1, file = 2 }"),
            tool("xlodgen", "url = { link = \"https://example.com/x.7z\", version = \"1\" }"),
            tool("dyndolod", "nexus = { mod = 3, file = 4 }"),
            "[game]".to_string(),
        ]
        .concat();
        std::fs::write(&path, text.replace("[game]", &spec)).unwrap();
        let sources = load_sources(dir.path()).unwrap();
        let (built, _) = build(&sources, None, &mut resolve_test).unwrap();
        assert_eq!(built.schema, 5);
        matches_sources(&built, &sources).unwrap();
        assert_eq!(parse(&to_json(&built).unwrap()).unwrap(), built);

        let refused = |change: &dyn Fn(&mut Manifest)| {
            let mut other = built.clone();
            change(&mut other);
            parse(&to_json(&other).unwrap()).unwrap_err().to_string()
        };
        assert!(refused(&|m| m.min_app_version = "0.1.7".into()).contains("0.1.8"));
        assert!(refused(&|m| m.schema = 4).contains("schema 5"));
        assert!(refused(&|m| drop(m.lod.as_mut().unwrap().tools.pop())).contains("DynDOLOD once"));
        assert!(refused(&|m| m.lod.as_mut().unwrap().tools[0].blake3 = "ab".into()).contains("BLAKE3"));
        assert!(refused(&|m| m.lod.as_mut().unwrap().ground_only = Some("nowhere".into())).contains("nowhere"));
        let mut stale = sources.clone();
        stale.list.lod = None;
        assert!(matches_sources(&built, &stale).unwrap_err().to_string().contains("lod"));
    }

    #[test]
    fn links_need_https_and_a_checksum() {
        let dir = tempfile::tempdir().unwrap();
        schema_2_list(dir.path());
        let sources = load_sources(dir.path()).unwrap();
        let mut no_hash = |s: &Source| Ok(ResolvedFile { blake3: None, ..resolve_test(s)? });
        assert!(build(&sources, None, &mut no_hash).unwrap_err().to_string().contains("curate get --url"));
        let (mut built, _) = build(&sources, None, &mut resolve_test).unwrap();
        built.mods[1].source = Source::Url(UrlFile { link: "http://example.com/a.7z".into(), version: "1".into() });
        assert!(parse(&to_json(&built).unwrap()).unwrap_err().to_string().contains("https://"));
    }

    #[test]
    fn optional_mods_belong_to_one_option() {
        let dir = tempfile::tempdir().unwrap();
        schema_2_list(dir.path());
        let sources = load_sources(dir.path()).unwrap();
        let (built, _) = build(&sources, None, &mut resolve_test).unwrap();
        let mut gone = built.clone();
        gone.options[0].choices[0].mods = vec!["nope".into()];
        assert!(parse(&to_json(&gone).unwrap()).unwrap_err().to_string().contains("isn't in the list"));
        let mut twice = built.clone();
        let mut other = twice.options[0].clone();
        other.id = "other".into();
        twice.options.push(other);
        assert!(parse(&to_json(&twice).unwrap()).unwrap_err().to_string().contains("two options"));
        // A choice with neither INI values nor mods only makes sense in an option that turns mods on and off.
        let mut plain: ListOption = toml::from_str(&option_toml("")).unwrap();
        plain.choices[0].ini.clear();
        plain.choices[1].ini.clear();
        assert!(validate_options(&[plain]).unwrap_err().to_string().contains("no INI values"));
    }

    #[test]
    fn hide_patterns_match_paths_in_the_mod() {
        assert!(hide_matches("textures/x/*.dds", "Textures/X/a.dds"));
        assert!(!hide_matches("textures/x/*.dds", "textures/x/sub/a.dds"));
        assert!(hide_matches("textures/x/**.dds", "textures/x/sub/a.dds"));
        assert!(hide_matches("textures/x/", "textures/x/sub/a.dds"));
        assert!(hide_matches("SKSE/Plugins/x.ini", "skse\\plugins\\X.INI"));
        assert!(!hide_matches("SKSE/Plugins/x.ini", "skse/plugins/x.ini.bak"));
        validate_hide("m", &["a/*.dds".into(), "b/".into()]).unwrap();
        for bad in ["/a", "a/../b", "a\\b", "", "a//b"] {
            assert!(validate_hide("m", &[bad.to_string()]).is_err(), "{bad}");
        }
        assert!(validate_hide("m", &["a".into(), "A".into()]).is_err());
    }

    #[test]
    fn a_new_effect_is_a_change_and_new_words_are_not() {
        let option: ListOption = toml::from_str(&option_toml("")).unwrap();
        let mut reworded = option.clone();
        reworded.name = "Grass".into();
        reworded.choices[0].name = "Very far".into();
        assert!(option.same_effect(&reworded));
        let mut changed = option.clone();
        changed.default = "game".into();
        assert!(!option.same_effect(&changed));
    }
}
