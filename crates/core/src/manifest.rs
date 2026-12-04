//! The curated mod list manifest (docs/MODLIST.md, "Manifest format").
//!
//! - Curators edit TOML sources: `modlist.toml` plus one `mods/<id>.toml` per mod.
//! - `sovngarde modlist build` asks Nexus about each pinned file (version, size) and
//!   writes the published form: one canonical `manifest.json`.
//! - The app only reads the JSON. For now the list is compiled into the app
//!   ([`bundled`], from `modlist/` in this repository); downloading signed releases
//!   from a separate modlist repository comes later.

use std::collections::{BTreeMap, HashSet};
use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::error::IoContext;
use crate::{Error, Result};

/// Version of the published JSON format. An app refuses manifests with a newer one.
pub const SCHEMA_VERSION: u32 = 1;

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

/// Where a mod's archive comes from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Source {
    Nexus(NexusFile),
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
    },
    /// Run the archive's FOMOD installer (`fomod/ModuleConfig.xml`) with these choices instead of
    /// its dialog. Every shown group that offers a real choice needs one ([`crate::fomod`]).
    Fomod { choices: Vec<FomodChoice> },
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
        Install::Plain { data: None, game_root: None }
    }
}

/// A setting the list makes, with the choices the player can switch between in Game options. Sovngarde picks
/// one by itself ([`ListOption::auto_choice`]) and writes it each time it starts the game
/// ([`crate::listoptions`]). The same shape in `modlist.toml` (`[[option]]`, `[[option.choice]]`) and in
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

/// One choice of a [`ListOption`]: the INI values it writes. Every choice of an option sets the same keys, so
/// switching never leaves another choice's value behind.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OptionChoice {
    pub id: String,
    pub name: String,
    pub ini: Vec<IniValue>,
}

/// One INI value. `file` is a profile INI (`Skyrim.ini`, `SkyrimPrefs.ini`, `SkyrimCustom.ini`) or a file
/// under the game's Data folder (`SKSE/Plugins/GrassControl.ini`), which Sovngarde writes into its own mod.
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
                o.choices.iter().map(|c| (c.id.clone(), c.ini.clone())).collect::<Vec<_>>(),
            )
        };
        effect(self) == effect(other)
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
    pub game: GameTarget,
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
}

/// Read `modlist.toml` and every mod file it lists. A file in `mods/` that the list
/// does not name is an error, so a mod cannot be silently left out.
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
    Ok(Sources { list, mods })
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
    /// File version, as Nexus lists it.
    pub version: String,
    /// Archive size in bytes, as Nexus lists it.
    pub size: u64,
    /// BLAKE3 of the archive, once someone has checked it. Without it the installer
    /// checks the size only.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub blake3: Option<String>,
}

impl ManifestMod {
    pub fn nexus(&self) -> NexusFile {
        match self.source {
            Source::Nexus(file) => file,
        }
    }
}

impl Manifest {
    pub fn total_size(&self) -> u64 {
        self.mods.iter().map(|m| m.size).sum()
    }
}

/// What Nexus says about a pinned file (see `nexus::file_info`).
#[derive(Debug, Clone)]
pub struct ResolvedFile {
    pub version: String,
    pub size: u64,
    pub category: String,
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

/// Build the published manifest from the sources. `resolve` asks Nexus about a file;
/// checksums already in `previous` are kept for files that did not change. Returns the
/// manifest and warnings for the curator.
pub fn build(
    sources: &Sources,
    previous: Option<&Manifest>,
    resolve: &mut dyn FnMut(&NexusFile) -> Result<ResolvedFile>,
) -> Result<(Manifest, Vec<String>)> {
    let mut warnings = Vec::new();
    let mut mods = Vec::new();
    for (id, source) in &sources.mods {
        let Source::Nexus(file) = source.source;
        let info = resolve(&file).map_err(|e| invalid(format!("{id}: {e}")))?;
        if !matches!(info.category.as_str(), "MAIN" | "OPTIONAL" | "UPDATE" | "MISCELLANEOUS") {
            warnings.push(format!("{id}: Nexus lists file {} as {}", file.file_id, info.category));
        }
        let blake3 = previous
            .and_then(|p| p.mods.iter().find(|m| m.source == source.source && m.size == info.size))
            .and_then(|m| m.blake3.clone());
        mods.push(ManifestMod {
            id: id.clone(),
            name: source.name.clone(),
            why: source.why.clone(),
            source: source.source,
            install: source.install.clone(),
            version: info.version,
            size: info.size,
            blake3,
        });
    }
    let list = &sources.list;
    let manifest = Manifest {
        schema: SCHEMA_VERSION,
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
    };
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
    }
    Ok(())
}

fn validate(manifest: &Manifest) -> Result<()> {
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
            && (hash.len() != 64 || !hash.chars().all(|c| c.is_ascii_hexdigit()))
        {
            return Err(invalid(format!("{}: blake3 must be 64 hex characters", m.id)));
        }
        match &m.install {
            Install::Plain { data, game_root } => {
                for path in [data, game_root].into_iter().flatten() {
                    if !(path == "." || is_safe_relative(path)) {
                        return Err(invalid(format!(
                            "{}: install path '{path}' must be a relative path inside the archive",
                            m.id
                        )));
                    }
                }
            }
            Install::Fomod { choices } => validate_choices(&m.id, choices)?,
        }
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
    validate_options(&manifest.options)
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
        let mut choice_ids = HashSet::new();
        for choice in &option.choices {
            if choice.id.trim().is_empty() || choice.name.trim().is_empty() || !choice_ids.insert(choice.id.as_str()) {
                return Err(invalid(format!("option '{id}': each choice needs its own id and a name")));
            }
            if choice.ini.is_empty() {
                return Err(invalid(format!("option '{id}', choice '{}': no INI values", choice.id)));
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

fn validate_ini_value(option: &str, value: &IniValue) -> Result<()> {
    let profile_ini = crate::mo2::PROFILE_INIS.iter().any(|f| f.eq_ignore_ascii_case(&value.file));
    let data_ini = is_safe_relative(&value.file)
        && !value.file.contains('\\')
        && value.file.to_lowercase().ends_with(".ini")
        && !value.file.to_lowercase().starts_with("root/");
    if !(profile_ini || data_ini) {
        return Err(invalid(format!(
            "option '{option}': '{}' must be a profile INI or an .ini path under Data, with '/'",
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
        assert_eq!(manifest.schema, SCHEMA_VERSION);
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
        manifest.mods[0].install = Install::Plain { data: None, game_root: Some("../outside".into()) };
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
        let mut resolve = |f: &NexusFile| {
            assert_eq!((f.mod_id, f.file_id), (1, 2));
            Ok(ResolvedFile { version: "1.0".into(), size: 10, category: "OLD_VERSION".into() })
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
        let Install::Fomod { choices } = &source.install else { panic!("not a FOMOD install") };
        assert_eq!(choices.len(), 2);
        assert!(choices[1].select.is_empty());

        let mut manifest = bundled().unwrap();
        manifest.mods[0].install = source.install.clone();
        let json = to_json(&manifest).unwrap();
        assert!(json.contains("\"kind\": \"fomod\"") && json.contains("\"group\": \"Remove Fake Glow\""), "{json}");
        assert_eq!(parse(&json).unwrap().mods[0].install, source.install);

        // A choice needs a step and a group, once each, and `select` is written out, even when empty.
        let repeated = Install::Fomod { choices: vec![choices[0].clone(), choices[0].clone()] };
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
        let mut resolve = |_: &NexusFile| Ok(ResolvedFile { version: "1".into(), size: 1, category: "MAIN".into() });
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
