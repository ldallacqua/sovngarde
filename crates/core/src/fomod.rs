//! FOMOD installers (`fomod/ModuleConfig.xml`, schema 5.0), run with recorded choices instead of a dialog.
//!
//! - A mod's choices name a step, a group and the options to select, as the installer shows them
//!   ([`FomodChoice`]). Every shown group that offers a real choice needs one. Nothing comes from the
//!   installer's defaults, so a group added in a new file stops the install instead of choosing for us.
//!   A group with no real choice ("select all", only required options, or one usable option where one
//!   is needed) needs none. Required options are always selected.
//! - Selected options set flags. As in MO2's installer, a step sees the flags of the steps before it:
//!   they decide whether it shows and its options' types. The conditional files see every flag.
//! - Files go in by priority, lowest first, so a higher priority wins. Within a priority they keep the
//!   installer's order: required files, the steps' options, then the conditional files.
//! - File conditions are checked against the list's load order ([`Facts`]), not the player's PC, so every
//!   player gets the same files.
//! - Steps, groups and options are sorted by name unless the installer says `order="Explicit"`.

use std::collections::{BTreeMap, HashSet};
use std::path::{Path, PathBuf};

use roxmltree::Node;
use serde::{Deserialize, Serialize};

use crate::error::IoContext;
use crate::game;
use crate::manifest::{self, FomodChoice};
use crate::{Error, Result};

const CONFIG_DIR: &str = "fomod";
const CONFIG_FILE: &str = "ModuleConfig.xml";

/// A parsed `ModuleConfig.xml`.
#[derive(Debug, Clone)]
pub struct Installer {
    pub module: String,
    /// `moduleDependencies`: the installer refuses to run without them.
    pub requires: Option<Condition>,
    pub required_files: Vec<FileEntry>,
    pub steps: Vec<Step>,
    /// `conditionalFileInstalls`, in the installer's order.
    pub conditional_files: Vec<(Condition, Vec<FileEntry>)>,
}

#[derive(Debug, Clone)]
pub struct Step {
    pub name: String,
    pub visible: Option<Condition>,
    pub groups: Vec<Group>,
}

#[derive(Debug, Clone)]
pub struct Group {
    pub name: String,
    pub kind: GroupKind,
    pub options: Vec<OptionDef>,
}

/// An installer option (`<plugin>` in the XML).
#[derive(Debug, Clone)]
pub struct OptionDef {
    pub name: String,
    pub description: String,
    pub files: Vec<FileEntry>,
    /// `conditionFlags`: set when the option is selected.
    pub flags: Vec<(String, String)>,
    pub default_type: OptionType,
    /// `dependencyType` patterns: the first that holds gives the type.
    pub type_patterns: Vec<(Condition, OptionType)>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum GroupKind {
    SelectAny,
    SelectAll,
    SelectExactlyOne,
    SelectAtMostOne,
    SelectAtLeastOne,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum OptionType {
    Required,
    Recommended,
    Optional,
    CouldBeUsable,
    NotUsable,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum FileState {
    Active,
    Inactive,
    Missing,
}

/// A `<file>` or `<folder>`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FileEntry {
    /// Relative to the folder that holds `fomod/`, with `/` separators. Empty: that folder.
    pub source: String,
    /// Relative to the mod folder. Empty: the mod folder itself.
    pub destination: String,
    pub folder: bool,
    pub priority: i64,
    #[serde(skip)]
    pub always_install: bool,
    #[serde(skip)]
    pub install_if_usable: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Condition {
    All(Vec<Condition>),
    Any(Vec<Condition>),
    Flag { name: String, value: String },
    File { name: String, state: FileState },
    Game(String),
    ScriptExtender(String),
    ModManager(String),
}

/// What an installer's conditions are checked against: the list's game and load order, the same on
/// every PC.
#[derive(Debug, Clone, Default)]
pub struct Facts {
    /// The game's version, for example `1.5.97`.
    pub game_version: String,
    /// SKSE's version, for example `2.0.20`.
    pub script_extender: Option<String>,
    /// Plugins the load order enables.
    pub active_plugins: Vec<String>,
    /// The folders that make up `Data` under this mod: the Stock Game's and the mods below it. A plugin
    /// found there that isn't active counts as inactive. Any other file found there counts as active.
    pub data_dirs: Vec<PathBuf>,
}

/// An installer run through with a set of choices.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Run {
    pub module: String,
    pub steps: Vec<StepRun>,
    /// What stops the install. Empty: the choices fit the installer.
    pub problems: Vec<String>,
    /// The flags the selected options set.
    pub flags: BTreeMap<String, String>,
    /// Files and folders to copy, in order: a later one wins.
    pub files: Vec<PlannedFile>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StepRun {
    pub name: String,
    /// The step shows with the choices before it. A hidden step installs nothing.
    pub shown: bool,
    /// The step's condition, in words.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub shown_when: Option<String>,
    pub groups: Vec<GroupRun>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GroupRun {
    pub name: String,
    pub kind: GroupKind,
    /// The group offers a real choice, so the mod needs a recorded one.
    pub needs_choice: bool,
    /// A choice for this group was given.
    pub answered: bool,
    pub options: Vec<OptionRun>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OptionRun {
    pub name: String,
    /// Its type with the choices before it (for example `Recommended` for this game version).
    pub kind: OptionType,
    pub selected: bool,
    pub description: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PlannedFile {
    #[serde(flatten)]
    pub entry: FileEntry,
    /// What put it in: `required files`, `<step> / <group> / <option>` or `conditional files`.
    pub from: String,
}

impl GroupKind {
    fn parse(raw: &str) -> std::result::Result<Self, String> {
        Ok(match raw.trim() {
            "SelectAny" => Self::SelectAny,
            "SelectAll" => Self::SelectAll,
            "SelectExactlyOne" => Self::SelectExactlyOne,
            "SelectAtMostOne" => Self::SelectAtMostOne,
            "SelectAtLeastOne" => Self::SelectAtLeastOne,
            other => return Err(format!("unknown group type '{other}'")),
        })
    }

    /// The rule, in words.
    pub fn rule(self) -> &'static str {
        match self {
            Self::SelectAny => "select any",
            Self::SelectAll => "select all",
            Self::SelectExactlyOne => "select exactly one",
            Self::SelectAtMostOne => "select at most one",
            Self::SelectAtLeastOne => "select at least one",
        }
    }

    fn allows(self, selected: usize, total: usize) -> bool {
        match self {
            Self::SelectAny => true,
            Self::SelectAll => selected == total,
            Self::SelectExactlyOne => selected == 1,
            Self::SelectAtMostOne => selected <= 1,
            Self::SelectAtLeastOne => selected >= 1,
        }
    }
}

impl OptionType {
    fn parse(raw: &str) -> std::result::Result<Self, String> {
        Ok(match raw.trim() {
            "Required" => Self::Required,
            "Recommended" => Self::Recommended,
            "Optional" => Self::Optional,
            "CouldBeUsable" => Self::CouldBeUsable,
            "NotUsable" => Self::NotUsable,
            other => return Err(format!("unknown option type '{other}'")),
        })
    }
}

impl FileState {
    fn parse(raw: &str) -> std::result::Result<Self, String> {
        Ok(match raw.trim() {
            "Active" => Self::Active,
            "Inactive" => Self::Inactive,
            "Missing" => Self::Missing,
            other => return Err(format!("unknown file state '{other}'")),
        })
    }
}

impl Condition {
    pub fn holds(&self, flags: &BTreeMap<String, String>, facts: &Facts) -> bool {
        match self {
            Self::All(parts) => parts.iter().all(|c| c.holds(flags, facts)),
            Self::Any(parts) => parts.iter().any(|c| c.holds(flags, facts)),
            Self::Flag { name, value } => flags.get(name).map_or("", String::as_str) == value,
            Self::File { name, state } => facts.file_state(name) == *state,
            Self::Game(version) => at_least(&facts.game_version, version),
            Self::ScriptExtender(version) => {
                facts.script_extender.as_deref().is_some_and(|have| at_least(have, extender_version(version)))
            }
            // Sovngarde stands in for the mod manager and can do what any installer asks.
            Self::ModManager(_) => true,
        }
    }

    /// The condition in words, for the curator.
    pub fn describe(&self) -> String {
        match self {
            Self::All(parts) | Self::Any(parts) if parts.len() == 1 => parts[0].describe(),
            Self::All(parts) if parts.is_empty() => "always".into(),
            Self::Any(parts) if parts.is_empty() => "never".into(),
            Self::All(parts) => describe_joined(parts, " and "),
            Self::Any(parts) => describe_joined(parts, " or "),
            Self::Flag { name, value } if value.is_empty() => format!("flag {name} unset"),
            Self::Flag { name, value } => format!("flag {name} = {value}"),
            Self::File { name, state } => {
                let state = match state {
                    FileState::Active => "active",
                    FileState::Inactive => "inactive",
                    FileState::Missing => "missing",
                };
                format!("{name} {state}")
            }
            Self::Game(v) => format!("game {v} or later"),
            Self::ScriptExtender(v) => format!("SKSE {v} or later"),
            Self::ModManager(v) => format!("mod manager {v} or later"),
        }
    }
}

fn describe_joined(parts: &[Condition], separator: &str) -> String {
    parts
        .iter()
        .map(|p| match p {
            Condition::All(v) | Condition::Any(v) if v.len() > 1 => format!("({})", p.describe()),
            _ => p.describe(),
        })
        .collect::<Vec<_>>()
        .join(separator)
}

impl OptionDef {
    fn type_now(&self, flags: &BTreeMap<String, String>, facts: &Facts) -> OptionType {
        self.type_patterns.iter().find(|(when, _)| when.holds(flags, facts)).map_or(self.default_type, |(_, t)| *t)
    }
}

impl Facts {
    fn file_state(&self, file: &str) -> FileState {
        let rel = match normalize(file) {
            Ok(rel) if !rel.is_empty() => rel,
            _ => return FileState::Missing,
        };
        let plugin = game::is_plugin_name(&rel.to_ascii_lowercase());
        if plugin && self.active_plugins.iter().any(|p| p.eq_ignore_ascii_case(&rel)) {
            return FileState::Active;
        }
        match (self.data_dirs.iter().any(|d| d.join(&rel).exists()), plugin) {
            (true, true) => FileState::Inactive,
            (true, false) => FileState::Active,
            (false, _) => FileState::Missing,
        }
    }
}

// --- Running ------------------------------------------------------------------------------------

/// Go through the installer with `choices`: which steps show, what is selected, and which files go in.
/// Problems (a missing or unknown choice, a rule broken) are listed in [`Run::problems`], not returned
/// as errors, so a curator sees all of them at once.
pub fn run(installer: &Installer, choices: &[FomodChoice], facts: &Facts) -> Run {
    let mut problems = Vec::new();
    let mut flags = BTreeMap::new();
    if let Some(requires) = &installer.requires
        && !requires.holds(&flags, facts)
    {
        problems.push(format!("the installer needs {}", requires.describe()));
    }
    let mut used = vec![false; choices.len()];
    let mut files: Vec<PlannedFile> = planned(&installer.required_files, "required files");
    let mut steps = Vec::new();

    for step in &installer.steps {
        let shown = step.visible.as_ref().is_none_or(|c| c.holds(&flags, facts));
        let mut step_flags = Vec::new();
        let mut groups = Vec::new();
        for group in &step.groups {
            let label = format!("{} / {}", step.name, group.name);
            let types: Vec<OptionType> = group.options.iter().map(|o| o.type_now(&flags, facts)).collect();
            let forced = forced_selection(group.kind, &types);
            let choice = choices.iter().position(|c| c.step.trim() == step.name && c.group.trim() == group.name);
            let mut selected = vec![false; group.options.len()];
            if shown {
                match (choice, &forced) {
                    (Some(i), _) => {
                        used[i] = true;
                        for name in &choices[i].select {
                            match group.options.iter().position(|o| o.name == name.trim()) {
                                Some(j) if types[j] == OptionType::NotUsable => {
                                    problems.push(format!("{label}: the installer marks '{name}' as not usable"));
                                }
                                Some(j) => selected[j] = true,
                                None => problems.push(format!(
                                    "{label}: no option '{name}' (options: {})",
                                    option_names(group, &types)
                                )),
                            }
                        }
                        for (j, t) in types.iter().enumerate() {
                            if *t == OptionType::Required {
                                selected[j] = true;
                            }
                        }
                    }
                    (None, Some(forced)) => forced.iter().for_each(|&j| selected[j] = true),
                    (None, None) => problems.push(format!(
                        "{label}: needs a choice, {} (options: {})",
                        group.kind.rule(),
                        option_names(group, &types)
                    )),
                }
                let count = selected.iter().filter(|s| **s).count();
                if (choice.is_some() || forced.is_some()) && !group.kind.allows(count, group.options.len()) {
                    problems.push(format!("{label}: {} ({count} selected)", group.kind.rule()));
                }
                for (j, option) in group.options.iter().enumerate() {
                    let from = format!("{label} / {}", option.name);
                    if selected[j] {
                        files.extend(planned(&option.files, &from));
                        step_flags.extend(option.flags.iter().cloned());
                    } else {
                        let usable = types[j] != OptionType::NotUsable;
                        let extra: Vec<FileEntry> = option
                            .files
                            .iter()
                            .filter(|f| f.always_install || (f.install_if_usable && usable))
                            .cloned()
                            .collect();
                        files.extend(planned(&extra, &from));
                    }
                }
            }
            groups.push(GroupRun {
                name: group.name.clone(),
                kind: group.kind,
                needs_choice: forced.is_none(),
                answered: choice.is_some(),
                options: group
                    .options
                    .iter()
                    .zip(&types)
                    .zip(&selected)
                    .map(|((o, t), s)| OptionRun {
                        name: o.name.clone(),
                        kind: *t,
                        selected: *s,
                        description: o.description.clone(),
                    })
                    .collect(),
            });
        }
        flags.extend(step_flags);
        steps.push(StepRun {
            name: step.name.clone(),
            shown,
            shown_when: step.visible.as_ref().map(Condition::describe),
            groups,
        });
    }

    for (choice, _) in choices.iter().zip(&used).filter(|(_, used)| !**used) {
        let exists = installer
            .steps
            .iter()
            .any(|s| s.name == choice.step.trim() && s.groups.iter().any(|g| g.name == choice.group.trim()));
        problems.push(if exists {
            format!("{} / {}: that step isn't shown with these choices", choice.step, choice.group)
        } else {
            format!("{} / {}: the installer has no such step and group", choice.step, choice.group)
        });
    }
    for (when, entries) in &installer.conditional_files {
        if when.holds(&flags, facts) {
            files.extend(planned(entries, "conditional files"));
        }
    }
    // Stable: the installer's order stays within a priority.
    files.sort_by_key(|f| f.entry.priority);
    Run { module: installer.module.clone(), steps, problems, flags, files }
}

/// The selection a group makes by itself, when it offers no real choice.
fn forced_selection(kind: GroupKind, types: &[OptionType]) -> Option<Vec<usize>> {
    let usable: Vec<usize> = (0..types.len()).filter(|&j| types[j] != OptionType::NotUsable).collect();
    let required: Vec<usize> = (0..types.len()).filter(|&j| types[j] == OptionType::Required).collect();
    match kind {
        GroupKind::SelectAll => Some((0..types.len()).collect()),
        _ if required.len() == usable.len() => Some(required),
        GroupKind::SelectExactlyOne | GroupKind::SelectAtLeastOne if usable.len() == 1 => Some(usable),
        _ => None,
    }
}

fn option_names(group: &Group, types: &[OptionType]) -> String {
    group
        .options
        .iter()
        .zip(types)
        .map(|(o, t)| match t {
            OptionType::Recommended => format!("'{}' (recommended)", o.name),
            OptionType::Required => format!("'{}' (required)", o.name),
            OptionType::NotUsable => format!("'{}' (not usable)", o.name),
            _ => format!("'{}'", o.name),
        })
        .collect::<Vec<_>>()
        .join(", ")
}

fn planned(entries: &[FileEntry], from: &str) -> Vec<PlannedFile> {
    entries.iter().map(|e| PlannedFile { entry: e.clone(), from: from.to_string() }).collect()
}

/// Every file a run installs, as paths in the mod folder, sorted. Copies nothing.
pub fn file_list(root: &Path, run: &Run) -> Result<Vec<String>> {
    let mut files = BTreeMap::new();
    each_file(root, run, |_, dest| {
        files.insert(dest.to_lowercase(), dest.to_string());
        Ok(())
    })?;
    Ok(files.into_values().collect())
}

/// Copy a run's files from the extracted archive (`root` holds `fomod/`) into the mod folder `target`.
/// Returns how many files the mod has.
pub fn install(root: &Path, run: &Run, target: &Path) -> Result<u64> {
    let mut written = HashSet::new();
    each_file(root, run, |src, dest| {
        let to = target.join(dest);
        if let Some(parent) = to.parent() {
            std::fs::create_dir_all(parent).at(parent)?;
        }
        std::fs::copy(src, &to).at(&to)?;
        written.insert(dest.to_lowercase());
        Ok(())
    })?;
    Ok(written.len() as u64)
}

/// Each file the run copies, in order, as (path in the archive, path in the mod folder).
fn each_file(root: &Path, run: &Run, mut each: impl FnMut(&Path, &str) -> Result<()>) -> Result<()> {
    for file in &run.files {
        let e = &file.entry;
        let src = root.join(&e.source);
        if e.folder {
            if !src.is_dir() {
                return Err(Error::Archive(format!(
                    "the installer's folder '{}' isn't in the archive ({})",
                    e.source, file.from
                )));
            }
            // The installer's own folder never goes into the mod.
            let walker = walkdir::WalkDir::new(&src).sort_by_file_name().into_iter().filter_entry(|d| {
                !(e.source.is_empty() && d.depth() == 1 && d.file_name().eq_ignore_ascii_case(CONFIG_DIR))
            });
            for entry in walker {
                let entry = entry.map_err(|err| Error::Archive(err.to_string()))?;
                if entry.file_type().is_file() {
                    let rel = entry.path().strip_prefix(&src).unwrap_or(entry.path());
                    let rel: Vec<String> =
                        rel.components().map(|c| c.as_os_str().to_string_lossy().into_owned()).collect();
                    each(entry.path(), &join(&e.destination, &rel.join("/")))?;
                }
            }
        } else if src.is_file() {
            each(&src, &e.destination)?;
        } else {
            return Err(Error::Archive(format!(
                "the installer's file '{}' isn't in the archive ({})",
                e.source, file.from
            )));
        }
    }
    Ok(())
}

fn join(dir: &str, rest: &str) -> String {
    match (dir.is_empty(), rest.is_empty()) {
        (true, _) => rest.to_string(),
        (_, true) => dir.to_string(),
        _ => format!("{dir}/{rest}"),
    }
}

// --- Choices ------------------------------------------------------------------------------------

/// FOMOD choices written as TOML: `[[choices]]` tables, or a mod file's `[[install.choices]]`.
pub fn read_choices(text: &str) -> Result<Vec<FomodChoice>> {
    let value: toml::Value = toml::from_str(text).map_err(|e| Error::Precondition(format!("choices: {e}")))?;
    let list = value
        .get("choices")
        .or_else(|| value.get("install").and_then(|i| i.get("choices")))
        .ok_or_else(|| Error::Precondition("the choices have no [[choices]] (or [[install.choices]]) tables".into()))?;
    let choices: Vec<FomodChoice> =
        list.clone().try_into().map_err(|e: toml::de::Error| Error::Precondition(format!("choices: {e}")))?;
    manifest::validate_choices("choices", &choices)?;
    Ok(choices)
}

// --- Reading ------------------------------------------------------------------------------------

/// The folder that holds `fomod/ModuleConfig.xml` in an extracted archive: the top, or the nearest
/// wrapper folder.
pub fn find_root(dir: &Path) -> Option<PathBuf> {
    walkdir::WalkDir::new(dir)
        .max_depth(5)
        .sort_by_file_name()
        .into_iter()
        .filter_map(|e| e.ok())
        .filter(|e| e.file_type().is_file() && e.file_name().eq_ignore_ascii_case(CONFIG_FILE))
        .filter(|e| e.path().parent().and_then(Path::file_name).is_some_and(|n| n.eq_ignore_ascii_case(CONFIG_DIR)))
        .min_by_key(|e| e.depth())
        .and_then(|e| e.path().parent()?.parent().map(Path::to_path_buf))
}

/// Read the installer in `root` (the folder that holds `fomod/`).
pub fn load(root: &Path) -> Result<Installer> {
    let path = child_named(root, CONFIG_DIR)
        .and_then(|dir| child_named(&dir, CONFIG_FILE))
        .ok_or_else(|| Error::Archive(format!("no fomod/{CONFIG_FILE} in {}", root.display())))?;
    let bytes = std::fs::read(&path).at(&path)?;
    parse(&decode(&bytes)).map_err(|e| Error::Archive(format!("fomod/{CONFIG_FILE}: {e}")))
}

fn child_named(dir: &Path, name: &str) -> Option<PathBuf> {
    std::fs::read_dir(dir).ok()?.flatten().find(|e| e.file_name().eq_ignore_ascii_case(name)).map(|e| e.path())
}

/// Installers come in UTF-8 or UTF-16, with or without a byte order mark. Text that isn't UTF-8 is read
/// as Latin-1.
fn decode(bytes: &[u8]) -> String {
    fn utf16(bytes: &[u8], unit: fn([u8; 2]) -> u16) -> String {
        let units: Vec<u16> = bytes.as_chunks::<2>().0.iter().map(|c| unit(*c)).collect();
        String::from_utf16_lossy(&units)
    }
    match bytes {
        [0xFF, 0xFE, rest @ ..] => utf16(rest, u16::from_le_bytes),
        [0xFE, 0xFF, rest @ ..] => utf16(rest, u16::from_be_bytes),
        [0xEF, 0xBB, 0xBF, rest @ ..] => String::from_utf8_lossy(rest).into_owned(),
        [b'<', 0, ..] => utf16(bytes, u16::from_le_bytes),
        [0, b'<', ..] => utf16(bytes, u16::from_be_bytes),
        _ => match std::str::from_utf8(bytes) {
            Ok(text) => text.to_string(),
            Err(_) => bytes.iter().map(|&b| b as char).collect(),
        },
    }
}

/// Parse `ModuleConfig.xml`'s text.
pub fn parse(xml: &str) -> std::result::Result<Installer, String> {
    // The text is already decoded, so the declaration's encoding no longer applies.
    let xml = xml.trim_start_matches('\u{feff}').trim_start();
    let xml = match xml.strip_prefix("<?xml").and_then(|rest| rest.find("?>").map(|end| &rest[end + 2..])) {
        Some(rest) => rest,
        None => xml,
    };
    let options = roxmltree::ParsingOptions { allow_dtd: true, ..Default::default() };
    let doc = roxmltree::Document::parse_with_options(xml, options).map_err(|e| e.to_string())?;
    let config = doc.root_element();
    if config.tag_name().name() != "config" {
        return Err(format!("the top element is <{}>, not <config>", config.tag_name().name()));
    }

    let mut steps = Vec::new();
    if let Some(list) = child(config, "installSteps") {
        for step in elements(list, "installStep") {
            let mut groups = Vec::new();
            if let Some(list) = child(step, "optionalFileGroups") {
                for group in elements(list, "group") {
                    let mut options = Vec::new();
                    if let Some(list) = child(group, "plugins") {
                        for plugin in elements(list, "plugin") {
                            options.push(option(plugin)?);
                        }
                        sort_by_name(&mut options, list, |o| &o.name);
                    }
                    let kind = GroupKind::parse(group.attribute("type").unwrap_or("SelectAny"))?;
                    groups.push(Group { name: attr(group, "name")?, kind, options });
                }
                sort_by_name(&mut groups, list, |g| &g.name);
            }
            let visible = child(step, "visible").map(condition).transpose()?;
            steps.push(Step { name: attr(step, "name")?, visible, groups });
        }
        sort_by_name(&mut steps, list, |s| &s.name);
    }

    let mut conditional_files = Vec::new();
    if let Some(patterns) = child(config, "conditionalFileInstalls").and_then(|c| child(c, "patterns")) {
        for pattern in elements(patterns, "pattern") {
            let when = child(pattern, "dependencies").map(condition).transpose()?.unwrap_or(Condition::All(vec![]));
            let files = child(pattern, "files").map(file_list_xml).transpose()?.unwrap_or_default();
            conditional_files.push((when, files));
        }
    }

    Ok(Installer {
        module: child(config, "moduleName").map(text).unwrap_or_default(),
        requires: child(config, "moduleDependencies").map(condition).transpose()?,
        required_files: child(config, "requiredInstallFiles").map(file_list_xml).transpose()?.unwrap_or_default(),
        steps,
        conditional_files,
    })
}

fn option(node: Node) -> std::result::Result<OptionDef, String> {
    let mut flags = Vec::new();
    if let Some(list) = child(node, "conditionFlags") {
        for flag in elements(list, "flag") {
            flags.push((attr(flag, "name")?, text(flag)));
        }
    }
    let (mut default_type, mut type_patterns) = (OptionType::Optional, Vec::new());
    if let Some(descriptor) = child(node, "typeDescriptor") {
        if let Some(t) = child(descriptor, "type") {
            default_type = OptionType::parse(&attr(t, "name")?)?;
        } else if let Some(dependent) = child(descriptor, "dependencyType") {
            if let Some(t) = child(dependent, "defaultType") {
                default_type = OptionType::parse(&attr(t, "name")?)?;
            }
            if let Some(patterns) = child(dependent, "patterns") {
                for pattern in elements(patterns, "pattern") {
                    let when =
                        child(pattern, "dependencies").map(condition).transpose()?.unwrap_or(Condition::All(vec![]));
                    let t = child(pattern, "type").ok_or("a type pattern without <type>")?;
                    type_patterns.push((when, OptionType::parse(&attr(t, "name")?)?));
                }
            }
        }
    }
    Ok(OptionDef {
        name: attr(node, "name")?,
        description: child(node, "description").map(text).unwrap_or_default(),
        files: child(node, "files").map(file_list_xml).transpose()?.unwrap_or_default(),
        flags,
        default_type,
        type_patterns,
    })
}

fn file_list_xml(node: Node) -> std::result::Result<Vec<FileEntry>, String> {
    let mut files = Vec::new();
    for n in node.children().filter(Node::is_element) {
        let folder = match n.tag_name().name() {
            "file" => false,
            "folder" => true,
            _ => continue,
        };
        let source = normalize(n.attribute("source").ok_or("a <file> or <folder> without source")?)?;
        // No destination: the same path as the source. An empty one (or one ending in a slash) is a
        // folder: a file keeps its own name in it.
        let destination = match n.attribute("destination") {
            None => source.clone(),
            Some(raw) => {
                let dest = normalize(raw)?;
                let names_a_folder = raw.trim().is_empty() || raw.trim().ends_with(['/', '\\']);
                if !folder && names_a_folder {
                    join(&dest, source.rsplit('/').next().unwrap_or_default())
                } else {
                    dest
                }
            }
        };
        if !folder && destination.is_empty() {
            return Err("a <file> with no file name".into());
        }
        let priority = match n.attribute("priority").map(str::trim) {
            Some(p) if !p.is_empty() => p.parse().map_err(|_| format!("priority '{p}' isn't a number"))?,
            _ => 0,
        };
        let yes = |name: &str| n.attribute(name).is_some_and(|v| matches!(v.trim(), "true" | "1"));
        files.push(FileEntry {
            source,
            destination,
            folder,
            priority,
            always_install: yes("alwaysInstall"),
            install_if_usable: yes("installIfUsable"),
        });
    }
    Ok(files)
}

fn condition(node: Node) -> std::result::Result<Condition, String> {
    let mut parts = Vec::new();
    for n in node.children().filter(Node::is_element) {
        parts.push(match n.tag_name().name() {
            "flagDependency" => Condition::Flag {
                name: attr(n, "flag")?,
                value: n.attribute("value").unwrap_or_default().trim().to_string(),
            },
            "fileDependency" => {
                Condition::File { name: attr(n, "file")?, state: FileState::parse(&attr(n, "state")?)? }
            }
            "gameDependency" => Condition::Game(attr(n, "version")?),
            "foseDependency" => Condition::ScriptExtender(attr(n, "version")?),
            "fommDependency" => Condition::ModManager(attr(n, "version")?),
            "dependencies" => condition(n)?,
            other => return Err(format!("unknown condition <{other}>")),
        });
    }
    let any = node.attribute("operator").is_some_and(|o| o.trim().eq_ignore_ascii_case("Or"));
    Ok(if any { Condition::Any(parts) } else { Condition::All(parts) })
}

/// `order` is `Ascending` (the schema's default), `Descending` or `Explicit` (as written).
fn sort_by_name<T>(items: &mut [T], list: Node, name: impl Fn(&T) -> &str) {
    match list.attribute("order").unwrap_or("Ascending").trim() {
        o if o.eq_ignore_ascii_case("Explicit") => {}
        o if o.eq_ignore_ascii_case("Descending") => {
            items.sort_by_key(|i| std::cmp::Reverse(name(i).to_lowercase()));
        }
        _ => items.sort_by_key(|i| name(i).to_lowercase()),
    }
}

fn child<'a, 'i>(node: Node<'a, 'i>, name: &str) -> Option<Node<'a, 'i>> {
    node.children().find(|n| n.is_element() && n.tag_name().name() == name)
}

fn elements<'a, 'i>(node: Node<'a, 'i>, name: &'a str) -> impl Iterator<Item = Node<'a, 'i>> {
    node.children().filter(move |n| n.is_element() && n.tag_name().name() == name)
}

fn attr(node: Node, name: &str) -> std::result::Result<String, String> {
    node.attribute(name)
        .map(|v| v.trim().to_string())
        .ok_or_else(|| format!("<{}> without {name}", node.tag_name().name()))
}

/// An element's text, each line trimmed.
fn text(node: Node) -> String {
    let raw: String = node.descendants().filter(|n| n.is_text()).filter_map(|n| n.text()).collect();
    raw.lines().map(str::trim).collect::<Vec<_>>().join("\n").trim().to_string()
}

/// A path inside the archive or the mod, with `/` separators and no `.` parts. `..` and drive letters
/// are refused: an installer can't reach outside its archive or the mod.
fn normalize(raw: &str) -> std::result::Result<String, String> {
    let mut parts = Vec::new();
    for part in raw.trim().split(['/', '\\']) {
        match part {
            "" | "." => {}
            ".." => return Err(format!("the path '{raw}' leaves its folder")),
            p if p.contains(':') => return Err(format!("the path '{raw}' isn't relative")),
            p => parts.push(p),
        }
    }
    Ok(parts.join("/"))
}

/// Compare dotted versions part by part; a missing part counts as 0.
fn at_least(have: &str, need: &str) -> bool {
    let parse = |s: &str| -> Vec<u64> {
        s.trim()
            .split('.')
            .map(|p| p.chars().take_while(char::is_ascii_digit).collect::<String>().parse().unwrap_or(0))
            .collect()
    };
    let (have, need) = (parse(have), parse(need));
    for i in 0..have.len().max(need.len()) {
        let (a, b) = (have.get(i).copied().unwrap_or(0), need.get(i).copied().unwrap_or(0));
        if a != b {
            return a > b;
        }
    }
    true
}

/// MO2 reports SKSE's loader file version, `0.2.0.20` for 2.0.20, and installers written for it use
/// that form.
fn extender_version(version: &str) -> &str {
    let version = version.trim();
    match version.strip_prefix("0.") {
        Some(rest) if version.split('.').count() == 4 => rest,
        _ => version,
    }
}

#[cfg(test)]
mod tests;
