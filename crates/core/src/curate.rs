//! Curator tools: the Nexus facts a curator reads before a mod goes into the list.
//!
//! They serve the curation process in `docs/curation/`: discovery and research (stages 1
//! and 2), then the download for the lab install. Everything but [`get`] reads Nexus's
//! public GraphQL API: no API key and no download. The flags are leads for the curator,
//! never verdicts. A curator still reads the mod page and checks the files.
//!
//! | Function     | Answers                                                              |
//! |--------------|----------------------------------------------------------------------|
//! | [`search`]   | Which mods match a name?                                              |
//! | [`info`]     | What is this mod, what does it need (recursively), which file to pin? |
//! | [`files`]    | Every file of a mod, newest first, with 1.5.97 hints                  |
//! | [`describe`] | The mod's description as plain text                                   |
//! | [`preview`]  | What one file contains, without downloading it                        |
//! | [`plan_get`] | What [`get`] would download, and where                                |
//! | [`get`]      | Download one file into MO2's downloads, checked against Nexus's MD5   |

use std::collections::{HashMap, HashSet};
use std::io::Read;
use std::path::{Path, PathBuf};

use chrono::{DateTime, Utc};
use serde::Serialize;
use serde_json::{Value, json};

use crate::download;
use crate::error::IoContext;
use crate::events::StepContext;
use crate::manifest::Manifest;
use crate::nexus::{self, GAME_DOMAIN, GAME_ID};
use crate::workspace::Layout;
use crate::{Error, Result};

/// Skyrim 1.6.318, the Anniversary Edition update, came out on 2021-11-11 (00:00 UTC).
/// A file uploaded before then was built for Skyrim SE 1.5.
pub const AE_RELEASE_UNIX: i64 = 1_636_588_800;
/// How many levels of requirements [`info`] follows.
pub const MAX_REQUIREMENT_DEPTH: u32 = 6;
/// At most this many mods are looked up while following requirements.
const MAX_REQUIREMENTS: usize = 100;
/// `legacyModsByDomain` page size.
const MODS_PAGE: usize = 50;
const CONTENTS_PAGE: u64 = 500;
const MAX_CONTENTS: u64 = 5_000;
/// [`info`] reads the contents of at most this many main files.
const MAX_MAIN_PREVIEWS: usize = 3;

/// Sends one GraphQL query and returns its `data`. [`Nexus`] asks the real API; tests
/// replay recorded answers.
pub trait Transport {
    fn data(&self, query: &str, variables: Value) -> Result<Value>;
}

/// Nexus's public GraphQL API.
pub struct Nexus;

impl Transport for Nexus {
    fn data(&self, query: &str, variables: Value) -> Result<Value> {
        nexus::graphql(query, variables)
    }
}

// --- Flags -------------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Level {
    /// A fact worth knowing.
    Info,
    /// Something to check before the mod can go in.
    Warn,
}

/// A lead for the curator.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Flag {
    pub level: Level,
    pub message: String,
}

pub(crate) fn info_flag(message: impl Into<String>) -> Flag {
    Flag { level: Level::Info, message: message.into() }
}

pub(crate) fn warn_flag(message: impl Into<String>) -> Flag {
    Flag { level: Level::Warn, message: message.into() }
}

// --- Ids and links -----------------------------------------------------------------------

pub fn mod_page_url(mod_id: u64) -> String {
    format!("https://www.nexusmods.com/{GAME_DOMAIN}/mods/{mod_id}")
}

pub fn file_page_url(mod_id: u64, file_id: u64) -> String {
    format!("https://www.nexusmods.com/{GAME_DOMAIN}/mods/{mod_id}?tab=files&file_id={file_id}")
}

/// A mod id, or a Nexus link to a Skyrim Special Edition mod.
pub fn parse_mod_ref(input: &str) -> Result<u64> {
    let input = input.trim();
    if let Ok(id) = input.parse::<u64>() {
        return Ok(id);
    }
    let lower = input.to_ascii_lowercase();
    if lower.contains("nexusmods.com/") {
        if !lower.contains(&format!("/{GAME_DOMAIN}/")) {
            return Err(Error::Precondition(format!(
                "That link is for another game. Sovngarde's list is for Skyrim Special Edition ({GAME_DOMAIN})."
            )));
        }
        if let Some(rest) = lower.split("/mods/").nth(1) {
            let digits: String = rest.chars().take_while(char::is_ascii_digit).collect();
            if let Ok(id) = digits.parse::<u64>() {
                return Ok(id);
            }
        }
    }
    Err(Error::Precondition(format!("'{input}' is not a Nexus mod id or a link to a Skyrim Special Edition mod")))
}

/// A file id, or a Nexus link with `file_id=` in it.
pub fn parse_file_ref(input: &str) -> Result<u64> {
    let input = input.trim();
    if let Ok(id) = input.parse::<u64>() {
        return Ok(id);
    }
    if let Some(rest) = input.split("file_id=").nth(1) {
        let digits: String = rest.chars().take_while(char::is_ascii_digit).collect();
        if let Ok(id) = digits.parse::<u64>() {
            return Ok(id);
        }
    }
    Err(Error::Precondition(format!("'{input}' is not a Nexus file id or a link with a file_id")))
}

// --- Search ------------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SearchSort {
    Endorsements,
    Downloads,
    Relevance,
    Updated,
}

impl SearchSort {
    pub const NAMES: [&'static str; 4] = ["endorsements", "downloads", "relevance", "updated"];

    pub fn parse(name: &str) -> Option<Self> {
        match name.trim().to_ascii_lowercase().as_str() {
            "endorsements" => Some(Self::Endorsements),
            "downloads" => Some(Self::Downloads),
            "relevance" => Some(Self::Relevance),
            "updated" => Some(Self::Updated),
            _ => None,
        }
    }

    fn field(self) -> &'static str {
        match self {
            Self::Endorsements => "endorsements",
            Self::Downloads => "downloads",
            Self::Relevance => "relevance",
            Self::Updated => "updatedAt",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SearchHit {
    pub mod_id: u64,
    pub name: String,
    pub summary: String,
    pub version: String,
    pub author: String,
    pub status: String,
    pub adult: bool,
    pub endorsements: u64,
    pub downloads: u64,
    pub updated_at: String,
    pub page_url: String,
    /// The bundled mod list already uses this mod.
    pub in_list: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SearchResults {
    pub query: String,
    /// Matches on Nexus; `hits` holds the first page.
    pub total: u64,
    pub hits: Vec<SearchHit>,
}

/// Skyrim Special Edition mods whose name matches `text` (stemmed words, so "lives"
/// finds "Live"). At most 50 hits.
pub fn search(
    t: &dyn Transport,
    text: &str,
    sort: SearchSort,
    count: u32,
    list: Option<&Manifest>,
) -> Result<SearchResults> {
    let text = text.trim();
    if text.is_empty() {
        return Err(Error::Precondition("Type some words of the mod's name to search for.".into()));
    }
    let query = format!(
        "query($text: String!, $count: Int) {{ mods(filter: {{ op: AND, gameDomainName: [{{ value: \"{GAME_DOMAIN}\" }}], \
         nameStemmed: [{{ value: $text }}] }}, sort: {{ {}: {{ direction: DESC }} }}, count: $count) {{ totalCount \
         nodes {{ modId name summary version author status adultContent endorsements downloads updatedAt }} }} }}",
        sort.field()
    );
    let data = t.data(&query, json!({ "text": text, "count": count.clamp(1, 50) }))?;
    let listed = list_mod_ids(list);
    let hits = array(&data, "/mods/nodes")
        .iter()
        .filter_map(|n| {
            let mod_id = num(&n["modId"])?;
            Some(SearchHit {
                mod_id,
                name: text_of(&n["name"]),
                summary: text_of(&n["summary"]),
                version: text_of(&n["version"]),
                author: text_of(&n["author"]),
                status: text_of(&n["status"]),
                adult: n["adultContent"].as_bool().unwrap_or(false),
                endorsements: num(&n["endorsements"]).unwrap_or(0),
                downloads: num(&n["downloads"]).unwrap_or(0),
                updated_at: text_of(&n["updatedAt"]),
                page_url: mod_page_url(mod_id),
                in_list: listed.contains(&mod_id),
            })
        })
        .collect();
    Ok(SearchResults {
        query: text.to_string(),
        total: data.pointer("/mods/totalCount").and_then(num).unwrap_or(0),
        hits,
    })
}

// --- Files -------------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ModFile {
    pub file_id: u64,
    pub name: String,
    pub version: String,
    /// `MAIN`, `UPDATE`, `OPTIONAL`, `OLD_VERSION`, `MISCELLANEOUS`, `ARCHIVED`, `REMOVED`.
    pub category: String,
    /// Bytes, or 0 when Nexus lists no size.
    pub size: u64,
    /// False when Nexus lists the size in KB only (the real size is within a KB of `size`) or
    /// not at all. Then only the MD5 check proves a download.
    pub size_exact: bool,
    pub uploaded: DateTime<Utc>,
    /// The file the mod page's download button gives.
    pub primary: bool,
    /// The file's description, as plain text.
    pub description: String,
    /// `zip`, `7z`, `rar`, when Nexus detected it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub archive_type: Option<String>,
    /// The archive's name on Nexus, e.g. `SkyUI_5_2_SE-12604-5-2SE.7z`. Files uploaded since
    /// mid-2026 have a storage path here instead, e.g. `1f/61/76/<uuid>`.
    pub file_name: String,
    pub page_url: String,
    pub flags: Vec<Flag>,
}

impl ModFile {
    /// Uploaded before Skyrim 1.6 came out, so built for Skyrim SE 1.5.
    pub fn before_ae(&self) -> bool {
        self.uploaded.timestamp() < AE_RELEASE_UNIX
    }

    fn is_mainline(&self) -> bool {
        matches!(self.category.as_str(), "MAIN" | "OLD_VERSION" | "ARCHIVED")
    }

    /// The size as Nexus lists it, for people: `"7973497 bytes"`, `"about 41009152 bytes …"`.
    pub fn size_label(&self) -> String {
        match (self.size, self.size_exact) {
            (0, _) => "unknown (Nexus lists none; the MD5 check decides)".into(),
            (size, true) => format!("{size} bytes"),
            (size, false) => format!("about {size} bytes (Nexus lists KB only; the MD5 check decides)"),
        }
    }

    /// An archive of `len` bytes has the size Nexus lists, as far as Nexus lists it.
    fn size_matches(&self, len: u64) -> bool {
        match (self.size, self.size_exact) {
            (0, _) => len > 0,
            (size, true) => len == size,
            (size, false) => len.abs_diff(size) < 1024,
        }
    }
}

const FILES_QUERY: &str = "query($id: ID!, $game: ID!) { modFiles(modId: $id, gameId: $game) { fileId name version \
                           category sizeInBytes size date primary description detectedFileExtension uri } }";

/// Every file of a mod, newest first, removed ones included.
pub fn files(t: &dyn Transport, mod_id: u64) -> Result<Vec<ModFile>> {
    let data = t.data(FILES_QUERY, json!({ "id": mod_id, "game": GAME_ID }))?;
    let mut files: Vec<ModFile> = array(&data, "/modFiles").iter().filter_map(|f| parse_file(mod_id, f)).collect();
    if files.is_empty() {
        return Err(Error::Precondition(format!(
            "Nexus Mods has no files for mod {mod_id}. Check the id: it may be wrong, hidden or deleted."
        )));
    }
    files.sort_by(|a, b| b.uploaded.cmp(&a.uploaded).then(b.file_id.cmp(&a.file_id)));
    Ok(files)
}

fn parse_file(mod_id: u64, f: &Value) -> Option<ModFile> {
    let file_id = num(&f["fileId"])?;
    // `sizeInBytes` can be missing; `size` is in KB.
    let (size, size_exact) = match num(&f["sizeInBytes"]).filter(|&b| b > 0) {
        Some(bytes) => (bytes, true),
        None => (num(&f["size"]).unwrap_or(0) * 1024, false),
    };
    let uploaded = DateTime::from_timestamp(num(&f["date"]).unwrap_or(0) as i64, 0).unwrap_or_default();
    let mut file = ModFile {
        file_id,
        name: text_of(&f["name"]),
        version: text_of(&f["version"]),
        category: text_of(&f["category"]),
        size,
        size_exact,
        uploaded,
        primary: num(&f["primary"]).unwrap_or(0) != 0 || f["primary"].as_bool().unwrap_or(false),
        description: plain_text(f["description"].as_str().unwrap_or_default()),
        archive_type: f["detectedFileExtension"]
            .as_str()
            .map(|s| s.trim_start_matches('.').to_ascii_lowercase())
            .filter(|s| !s.is_empty()),
        file_name: f["uri"].as_str().unwrap_or_default().trim().to_string(),
        page_url: file_page_url(mod_id, file_id),
        flags: Vec::new(),
    };
    file.flags = file_flags(&file);
    Some(file)
}

fn file_flags(file: &ModFile) -> Vec<Flag> {
    let mut flags = Vec::new();
    match file.category.as_str() {
        "REMOVED" => flags.push(warn_flag("Removed: it can't be downloaded any more.")),
        "ARCHIVED" => flags.push(info_flag(
            "Archived: still downloadable by id, but hidden on the Files tab. Keep a backup if the list pins it.",
        )),
        _ => {}
    }
    if file.before_ae() {
        flags.push(info_flag("Uploaded before Skyrim 1.6 came out (2021-11-11): built for Skyrim SE 1.5."));
    } else {
        flags.extend(version_flags(&file.description, "The file description"));
    }
    if file.archive_type.as_deref() == Some("rar") {
        flags.push(info_flag("RAR archive: Sovngarde extracts it with Windows' own tar.exe."));
    }
    if file.size == 0 {
        flags.push(info_flag("Nexus lists no size for this file: only the MD5 check can prove a download."));
    }
    flags
}

// --- Info --------------------------------------------------------------------------------

/// Something a mod needs, found by following requirements.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Requirement {
    /// The Nexus mod id; `None` for a requirement outside Nexus.
    pub mod_id: Option<u64>,
    pub name: String,
    /// The note the requiring mod's author wrote.
    pub notes: String,
    pub url: String,
    pub external: bool,
    /// 1 for a direct requirement, 2 for a requirement of a requirement, …
    pub depth: u32,
    /// The mod that lists this requirement.
    pub needed_by: u64,
    /// Filled in when the requirement is a Skyrim SE mod that Nexus returned.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub version: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub status: Option<String>,
    pub adult: bool,
    /// The bundled mod list already uses this mod.
    pub in_list: bool,
}

/// DLC or Creation Club content a mod needs.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DlcRequirement {
    pub name: String,
    pub notes: String,
    pub needed_by: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ModInfo {
    pub mod_id: u64,
    pub name: String,
    pub summary: String,
    pub version: String,
    pub author: String,
    pub uploader: String,
    pub category: String,
    pub status: String,
    pub adult: bool,
    pub endorsements: u64,
    pub downloads: u64,
    pub created_at: String,
    pub updated_at: String,
    pub page_url: String,
    /// The bundled mod list already uses this mod.
    pub in_list: bool,
    /// Requirements, followed recursively, in the order they were found.
    pub requirements: Vec<Requirement>,
    pub dlc_requirements: Vec<DlcRequirement>,
    /// How many Nexus mods list this one as a requirement.
    pub required_by: u64,
    /// The current MAIN files. Their flags include what their contents show.
    pub main_files: Vec<ModFile>,
    /// The newest main-line file from before Skyrim 1.6, when the main files are newer.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub newest_pre_ae_file: Option<ModFile>,
    pub flags: Vec<Flag>,
}

const MOD_FIELDS: &str = "modId name summary version author status adultContent category endorsements downloads \
                          createdAt updatedAt uploader { name } description";
const REQUIREMENT_FIELDS: &str = "modId name version status adultContent";
const REQUIREMENTS: &str = "modRequirements { dlcRequirements { gameExpansion { name } notes } nexusRequirements { \
                            nodes { modId modName notes url externalRequirement gameId } } modsRequiringThisMod { \
                            totalCount } }";

/// A mod's facts, its requirements (followed recursively), its main files and what they
/// contain, and flags for the curator. `list` marks mods the list already has.
pub fn info(t: &dyn Transport, mod_id: u64, list: Option<&Manifest>) -> Result<ModInfo> {
    let listed = list_mod_ids(list);
    let root =
        fetch_mods(t, &[mod_id], &format!("{MOD_FIELDS} {REQUIREMENTS}"))?.into_iter().next().ok_or_else(|| {
            Error::Precondition(format!(
                "Nexus Mods has no Skyrim Special Edition mod {mod_id}. Check the id: it may be wrong, hidden or \
                 deleted."
            ))
        })?;

    let mut flags = Vec::new();
    let status = text_of(&root["status"]);
    if status != "published" {
        flags.push(warn_flag(format!("The mod's status is '{status}': it may not be downloadable.")));
    }
    let adult = root["adultContent"].as_bool().unwrap_or(false);
    if adult {
        flags.push(info_flag("Adult content: it goes behind the allowAdultContent setting (CRITERIA.md, point 8)."));
    }
    if listed.contains(&mod_id) {
        flags.push(info_flag("The list already has this mod."));
    }
    if text_of(&root["category"]).eq_ignore_ascii_case("vr") {
        flags.push(warn_flag("Nexus files it under VR: it may be made for Skyrim VR, not Skyrim SE 1.5.97."));
    }
    flags.extend(version_flags(&plain_text(root["description"].as_str().unwrap_or_default()), "The description"));

    let (requirements, dlc_requirements, requirement_flags) = follow_requirements(t, mod_id, &root, &listed)?;
    flags.extend(requirement_flags);

    let all_files = files(t, mod_id)?;
    let mut main_files: Vec<ModFile> = all_files.iter().filter(|f| f.category == "MAIN").cloned().collect();
    if main_files.is_empty() {
        flags.push(warn_flag("The mod has no MAIN file. Read the Files tab to see which file to pin."));
    }
    for file in main_files.iter_mut().take(MAX_MAIN_PREVIEWS) {
        let (entries, total) = contents(t, mod_id, file.file_id)?;
        let before_ae = file.before_ae();
        file.flags.extend(contents_flags(&entries, total, before_ae));
    }
    let newest_pre_ae_file = if !main_files.is_empty() && main_files.iter().all(|f| !f.before_ae()) {
        newest_pre_ae(&all_files, &main_files)
    } else {
        None
    };

    Ok(ModInfo {
        mod_id,
        name: text_of(&root["name"]),
        summary: text_of(&root["summary"]),
        version: text_of(&root["version"]),
        author: text_of(&root["author"]),
        uploader: text_of(&root["uploader"]["name"]),
        category: text_of(&root["category"]),
        status,
        adult,
        endorsements: num(&root["endorsements"]).unwrap_or(0),
        downloads: num(&root["downloads"]).unwrap_or(0),
        created_at: text_of(&root["createdAt"]),
        updated_at: text_of(&root["updatedAt"]),
        page_url: mod_page_url(mod_id),
        in_list: listed.contains(&mod_id),
        requirements,
        dlc_requirements,
        required_by: root.pointer("/modRequirements/modsRequiringThisMod/totalCount").and_then(num).unwrap_or(0),
        main_files,
        newest_pre_ae_file,
        flags,
    })
}

/// The newest MAIN, OLD_VERSION or ARCHIVED file from before Skyrim 1.6. A file with the
/// same name as a current main file wins over others.
fn newest_pre_ae(all: &[ModFile], main: &[ModFile]) -> Option<ModFile> {
    let main_names: HashSet<String> = main.iter().map(|f| f.name.to_lowercase()).collect();
    let candidates: Vec<&ModFile> = all.iter().filter(|f| f.before_ae() && f.is_mainline()).collect();
    let same_name = candidates.iter().find(|f| main_names.contains(&f.name.to_lowercase()));
    // `all` is sorted newest first.
    same_name.or(candidates.first()).map(|f| (*f).clone())
}

type Followed = (Vec<Requirement>, Vec<DlcRequirement>, Vec<Flag>);

/// Breadth-first through the requirement graph, one batched query per level.
fn follow_requirements(t: &dyn Transport, root_id: u64, root: &Value, listed: &HashSet<u64>) -> Result<Followed> {
    let mut requirements: Vec<Requirement> = Vec::new();
    let mut dlc: Vec<DlcRequirement> = Vec::new();
    let mut flags = Vec::new();
    let mut seen: HashSet<u64> = HashSet::from([root_id]);
    let mut seen_dlc: HashSet<String> = HashSet::new();
    let mut level: Vec<(u64, Value)> = vec![(root_id, root.clone())];
    let mut depth = 1;

    while !level.is_empty() {
        let mut next_ids: Vec<u64> = Vec::new();
        for (owner, node) in &level {
            for d in array(node, "/modRequirements/dlcRequirements") {
                let name = text_of(&d["gameExpansion"]["name"]);
                if !name.is_empty() && seen_dlc.insert(name.to_lowercase()) {
                    dlc.push(DlcRequirement { name, notes: text_of(&d["notes"]), needed_by: *owner });
                }
            }
            for r in array(node, "/modRequirements/nexusRequirements/nodes") {
                let name = text_of(&r["modName"]);
                let external = r["externalRequirement"].as_bool().unwrap_or(false);
                let game = num(&r["gameId"]).unwrap_or(u64::from(GAME_ID));
                let id = num(&r["modId"]).filter(|id| *id != 0 && !external);
                if let Some(id) = id
                    && game == u64::from(GAME_ID)
                    && !seen.insert(id)
                {
                    continue;
                }
                let url = match (text_of(&r["url"]), id) {
                    (url, _) if !url.is_empty() => url,
                    (_, Some(id)) if game == u64::from(GAME_ID) => mod_page_url(id),
                    _ => String::new(),
                };
                if external {
                    flags.push(info_flag(format!("Needs {name} from outside Nexus: {url}")));
                } else if game != u64::from(GAME_ID) {
                    flags.push(warn_flag(format!(
                        "Needs {name}, which is a mod for another game on Nexus (game id {game}). Ask why."
                    )));
                }
                if let Some(id) = id
                    && game == u64::from(GAME_ID)
                {
                    next_ids.push(id);
                }
                requirements.push(Requirement {
                    mod_id: id,
                    name,
                    notes: text_of(&r["notes"]),
                    url,
                    external,
                    depth,
                    needed_by: *owner,
                    version: None,
                    status: None,
                    adult: false,
                    in_list: id.is_some_and(|id| listed.contains(&id)),
                });
            }
        }
        if next_ids.is_empty() {
            break;
        }
        if depth >= MAX_REQUIREMENT_DEPTH || seen.len() > MAX_REQUIREMENTS {
            flags.push(warn_flag(format!(
                "Stopped following requirements at depth {depth}. Read the rest on the mod pages."
            )));
            break;
        }
        let nodes = fetch_mods(t, &next_ids, &format!("{REQUIREMENT_FIELDS} {REQUIREMENTS}"))?;
        level = Vec::new();
        for id in &next_ids {
            let node = nodes.iter().find(|n| num(&n["modId"]) == Some(*id));
            let Some(requirement) = requirements.iter_mut().find(|r| r.mod_id == Some(*id)) else { continue };
            match node {
                Some(node) => {
                    let status = text_of(&node["status"]);
                    if status != "published" {
                        flags.push(warn_flag(format!(
                            "Requirement {} has status '{status}': it may not be downloadable.",
                            requirement.name
                        )));
                    }
                    requirement.version = Some(text_of(&node["version"]));
                    requirement.status = Some(status);
                    requirement.adult = node["adultContent"].as_bool().unwrap_or(false);
                    level.push((*id, node.clone()));
                }
                None => flags.push(warn_flag(format!(
                    "Requirement {} ({id}) wasn't found on Nexus: hidden, deleted, or for another game.",
                    requirement.name
                ))),
            }
        }
        depth += 1;
    }
    if !dlc.is_empty() {
        let names = dlc.iter().map(|d| d.name.as_str()).collect::<Vec<_>>().join(", ");
        flags.push(info_flag(format!(
            "Needs DLC or Creation Club content: {names}. Check the Stock Game has it (CRITERIA.md, point 3)."
        )));
    }
    Ok((requirements, dlc, flags))
}

/// Look mods up by id, in pages. Mods Nexus doesn't return are left out.
fn fetch_mods(t: &dyn Transport, ids: &[u64], fields: &str) -> Result<Vec<Value>> {
    let query = format!(
        "query($ids: [CompositeDomainWithIdInput!]!, $count: Int) {{ legacyModsByDomain(ids: $ids, count: $count) \
         {{ nodes {{ {fields} }} }} }}"
    );
    let mut out = Vec::new();
    for chunk in ids.chunks(MODS_PAGE) {
        let ids: Vec<Value> = chunk.iter().map(|id| json!({ "gameDomain": GAME_DOMAIN, "modId": id })).collect();
        let data = t.data(&query, json!({ "ids": ids, "count": chunk.len() }))?;
        out.extend(array(&data, "/legacyModsByDomain/nodes").iter().cloned());
    }
    Ok(out)
}

// --- Describe ----------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Description {
    pub mod_id: u64,
    pub name: String,
    pub page_url: String,
    /// Plain text, or the author's BBCode when asked for it raw.
    pub text: String,
}

/// The mod page's description, as plain text (or the raw BBCode).
pub fn describe(t: &dyn Transport, mod_id: u64, raw: bool) -> Result<Description> {
    let node = fetch_mods(t, &[mod_id], "modId name description")?
        .into_iter()
        .next()
        .ok_or_else(|| Error::Precondition(format!("Nexus Mods has no Skyrim Special Edition mod {mod_id}.")))?;
    let source = node["description"].as_str().unwrap_or_default();
    Ok(Description {
        mod_id,
        name: text_of(&node["name"]),
        page_url: mod_page_url(mod_id),
        text: if raw { source.to_string() } else { plain_text(source) },
    })
}

// --- Preview -----------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Entry {
    pub path: String,
    pub size: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Preview {
    pub mod_id: u64,
    /// The file, with flags from its contents added.
    pub file: ModFile,
    /// Entries in the archive, as Nexus indexed them.
    pub total: u64,
    pub entries: Vec<Entry>,
}

/// What one file holds, from Nexus's index of archive contents. Nothing is downloaded.
pub fn preview(t: &dyn Transport, mod_id: u64, file_id: u64) -> Result<Preview> {
    let mut file = find_file(t, mod_id, file_id)?;
    let (entries, total) = contents(t, mod_id, file_id)?;
    let before_ae = file.before_ae();
    file.flags.extend(contents_flags(&entries, total, before_ae));
    Ok(Preview { mod_id, file, total, entries })
}

/// The archive's entries, sorted by path, and how many Nexus says there are.
fn contents(t: &dyn Transport, mod_id: u64, file_id: u64) -> Result<(Vec<Entry>, u64)> {
    const QUERY: &str = "query($filter: ModFileContentSearchFilter, $offset: Int, $count: Int) { \
                         modFileContents(filter: $filter, offset: $offset, count: $count) { totalCount nodes { \
                         filePath fileSize } } }";
    let filter = json!({
        "op": "AND",
        "gameId": [{ "value": GAME_ID }],
        "modId": [{ "value": mod_id }],
        "fileId": [{ "value": file_id }],
    });
    let mut entries = Vec::new();
    let mut total = 0;
    let mut offset = 0;
    loop {
        let data = t.data(QUERY, json!({ "filter": filter, "offset": offset, "count": CONTENTS_PAGE }))?;
        total = data.pointer("/modFileContents/totalCount").and_then(num).unwrap_or(total);
        let page = array(&data, "/modFileContents/nodes");
        entries.extend(page.iter().map(|n| Entry {
            path: n["filePath"].as_str().unwrap_or_default().replace('\\', "/"),
            size: num(&n["fileSize"]).unwrap_or(0),
        }));
        offset += CONTENTS_PAGE;
        if page.is_empty() || offset >= total || offset >= MAX_CONTENTS {
            break;
        }
    }
    entries.sort_by_cached_key(|e| e.path.to_lowercase());
    Ok((entries, total))
}

/// Leads from an archive's file list.
pub fn contents_flags(entries: &[Entry], total: u64, before_ae: bool) -> Vec<Flag> {
    let mut flags = Vec::new();
    if entries.is_empty() {
        flags.push(info_flag("Nexus has no content list for this file. Look inside it after downloading."));
        return flags;
    }
    if (entries.len() as u64) < total {
        flags.push(info_flag(format!("Only the first {} of {total} entries were read.", entries.len())));
    }
    let lower: Vec<String> = entries.iter().map(|e| e.path.to_lowercase()).collect();
    let file_name = |i: usize| entries[i].path.rsplit('/').next().unwrap_or_default().to_string();
    let matching = |test: &dyn Fn(&str) -> bool| -> Vec<usize> {
        lower.iter().enumerate().filter(|(_, p)| test(p.as_str())).map(|(i, _)| i).collect()
    };
    // File names, each once, in path order.
    let names = |found: &[usize], limit: usize| -> String {
        let mut seen = HashSet::new();
        let unique: Vec<String> =
            found.iter().map(|i| file_name(*i)).filter(|n| seen.insert(n.to_lowercase())).collect();
        let more = unique.len().saturating_sub(limit);
        let shown = unique.into_iter().take(limit).collect::<Vec<_>>().join(", ");
        if more > 0 { format!("{shown} and {more} more") } else { shown }
    };

    if lower.iter().any(|p| p == "fomod/moduleconfig.xml" || p.ends_with("/fomod/moduleconfig.xml")) {
        flags.push(info_flag(
            "FOMOD installer: list its options with `curate fomod`, then install and pin it with recorded choices.",
        ));
    }
    let skse_dlls = matching(&|p: &str| p.ends_with(".dll") && p.contains("skse/plugins/"));
    if !skse_dlls.is_empty() {
        let names = names(&skse_dlls, 8);
        flags.push(if before_ae {
            info_flag(format!(
                "SKSE plugin ({names}), uploaded before Skyrim 1.6: built for SE 1.5. Check it's for 1.5.97."
            ))
        } else {
            warn_flag(format!(
                "SKSE plugin ({names}) in a file uploaded after Skyrim 1.6 came out: check it has a 1.5.97 build \
                 (CRITERIA.md, point 1)."
            ))
        });
    }
    let root_files = matching(&|p: &str| (p.ends_with(".dll") || p.ends_with(".exe")) && !p.contains("skse/plugins/"));
    if !root_files.is_empty() {
        flags.push(info_flag(format!(
            "Program files outside SKSE/Plugins ({}): files for the game folder go in the mod's Root/ \
             (`game_root` in the TOML).",
            names(&root_files, 5)
        )));
    }
    let plugins = matching(&|p: &str| p.ends_with(".esp") || p.ends_with(".esm") || p.ends_with(".esl"));
    if !plugins.is_empty() {
        flags.push(info_flag(format!("Plugins: {}.", names(&plugins, 12))));
    }
    let bsas = matching(&|p: &str| p.ends_with(".bsa"));
    if !bsas.is_empty() {
        flags.push(info_flag(format!("{} BSA archive(s): never extract them.", bsas.len())));
    }
    let numbered = lower.iter().filter_map(|p| p.split_once('/').map(|(top, _)| top)).any(|top| {
        let digits = top.chars().take_while(char::is_ascii_digit).count();
        (1..=3).contains(&digits) && top[digits..].starts_with([' ', '_', '-', '.'])
    });
    if numbered {
        flags.push(info_flag("Numbered folders (BAIN style): the TOML needs `data` set to the right one."));
    }
    flags
}

fn find_file(t: &dyn Transport, mod_id: u64, file_id: u64) -> Result<ModFile> {
    files(t, mod_id)?.into_iter().find(|f| f.file_id == file_id).ok_or_else(|| {
        Error::Precondition(format!("Mod {mod_id} has no file {file_id}. List its files with `curate files {mod_id}`."))
    })
}

// --- Get ---------------------------------------------------------------------------------

/// Downloads with the owner's Nexus account. [`PremiumDownloader`] uses the real API; tests
/// write made-up archives.
pub trait Downloader {
    /// Download one Nexus file to `dest`. `size` is its exact size, when Nexus lists it.
    fn download(&self, ctx: &StepContext, mod_id: u64, file_id: u64, dest: &Path, size: Option<u64>) -> Result<()>;
    /// The (mod id, file id) pairs Nexus lists for this MD5.
    fn files_with_md5(&self, md5: &str) -> Result<Vec<(u64, u64)>>;
}

/// The owner's stored Nexus key. Nexus gives download links to Premium accounts only.
pub struct PremiumDownloader {
    key: String,
}

impl PremiumDownloader {
    pub fn from_stored_key() -> Result<Self> {
        nexus::stored_key().map(|key| Self { key }).ok_or_else(|| {
            Error::Precondition(
                "No Nexus Mods account is connected. Connect one in the desktop app's Nexus stage: downloads need a \
                 Premium account."
                    .into(),
            )
        })
    }
}

impl Downloader for PremiumDownloader {
    fn download(&self, ctx: &StepContext, mod_id: u64, file_id: u64, dest: &Path, size: Option<u64>) -> Result<()> {
        let url = nexus::download_link(&self.key, mod_id, file_id)?;
        download::download_file(ctx, &url, dest, size)
    }

    fn files_with_md5(&self, md5: &str) -> Result<Vec<(u64, u64)>> {
        nexus::md5_search(&self.key, md5)
    }
}

/// What [`get`] would download. Show it to the owner first: downloads need their yes on the
/// exact file and size.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GetPlan {
    pub mod_id: u64,
    pub mod_name: String,
    pub file: ModFile,
    /// In MO2's downloads folder, so the curator installs it from MO2's Downloads tab.
    pub destination: PathBuf,
    /// The archive is already there with the right size: [`get`] only checks it.
    pub downloaded: bool,
}

/// A downloaded and checked archive.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Download {
    #[serde(flatten)]
    pub plan: GetPlan,
    /// The archive's size in bytes, for the manifest's `size`. Nexus may list it in KB only.
    pub bytes: u64,
    pub md5: String,
    /// The archive's BLAKE3, for the manifest's `blake3`.
    pub blake3: String,
    /// Nexus lists this MD5 for this file.
    pub verified: bool,
    /// What the checks found. The file's own flags are in `file.flags`.
    pub flags: Vec<Flag>,
}

/// What [`get`] would download for this file, and where. Downloads nothing and needs no key.
pub fn plan_get(t: &dyn Transport, layout: &Layout, mod_id: u64, file_id: u64) -> Result<GetPlan> {
    if !layout.mo2_exe().is_file() {
        return Err(Error::Precondition(format!(
            "Mod Organizer 2 isn't set up in {} yet. Run Sovngarde's setup first: the lab is its Curation profile.",
            layout.root.display()
        )));
    }
    let file = find_file(t, mod_id, file_id)?;
    if file.category == "REMOVED" {
        return Err(Error::Precondition(format!(
            "Nexus removed file {file_id} of mod {mod_id}: it can't be downloaded. Pick another one with \
             `curate files {mod_id}`."
        )));
    }
    let mod_name = fetch_mods(t, &[mod_id], "modId name")?.first().map(|m| text_of(&m["name"])).unwrap_or_default();
    let mut destination = layout.mo2().join("downloads").join(archive_name(mod_id, &file));
    if !destination.exists() && file.archive_type.is_none() {
        // The archive type shows only after a download (`get` renames to match it).
        if let Some(other) = ARCHIVE_TYPES.iter().map(|ext| destination.with_extension(ext)).find(|p| p.exists()) {
            destination = other;
        }
    }
    let downloaded = std::fs::metadata(&destination).is_ok_and(|m| file.size_matches(m.len()));
    Ok(GetPlan { mod_id, mod_name, file, destination, downloaded })
}

/// Download one file into MO2's downloads folder and check it against the size and the MD5
/// that Nexus lists. `confirmed_size` is the size the owner said yes to: when Nexus now lists
/// another, nothing is downloaded. An archive already there is checked, not downloaded again.
/// Writes MO2's `.meta` next to a new archive, so MO2 installs it with the Nexus ids.
pub fn get(
    ctx: &StepContext,
    t: &dyn Transport,
    d: &dyn Downloader,
    layout: &Layout,
    mod_id: u64,
    file_id: u64,
    confirmed_size: u64,
) -> Result<Download> {
    let mut plan = plan_get(t, layout, mod_id, file_id)?;
    let size = plan.file.size;
    if confirmed_size != size {
        return Err(Error::Precondition(format!(
            "Nexus lists file {file_id} at {size} bytes, not the {confirmed_size} bytes the owner said yes to. Show \
             them the file again."
        )));
    }
    let name = |p: &Path| p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    if plan.downloaded {
        ctx.info(format!("{} is already in MO2's downloads. Checking it.", name(&plan.destination)));
    } else {
        let dest = &plan.destination;
        if let Some(parent) = dest.parent() {
            std::fs::create_dir_all(parent).at(parent)?;
        }
        d.download(ctx, mod_id, file_id, dest, plan.file.size_exact.then_some(size))?;
        // Name it for its real type, so MO2's Downloads tab lists it.
        if let Some(ext) = sniff_archive_type(dest)
            && !dest.extension().is_some_and(|e| e.eq_ignore_ascii_case(ext))
        {
            let renamed = dest.with_extension(ext);
            std::fs::rename(dest, &renamed).at(&renamed)?;
            plan.destination = renamed;
        }
    }
    let dest = &plan.destination;
    let bytes = std::fs::metadata(dest).at(dest)?.len();
    if !plan.file.size_matches(bytes) {
        let _ = std::fs::remove_file(dest);
        return Err(Error::Other(format!(
            "{}: downloaded {bytes} bytes, but Nexus lists {size}. Try again.",
            name(dest)
        )));
    }

    ctx.progress(None, format!("Checking {}", name(dest)));
    let (md5, blake3) = hash_archive(dest)?;
    let known = d.files_with_md5(&md5)?;
    let verified = known.contains(&(mod_id, file_id));
    if !verified && !plan.file.size_exact {
        let _ = std::fs::remove_file(dest);
        return Err(Error::Other(format!(
            "{}: Nexus doesn't list its exact size, so the MD5 is the only check, and Nexus doesn't list this MD5 \
             for file {file_id}. Deleted it. Try again.",
            name(dest)
        )));
    }
    let flag = if verified {
        info_flag(format!("Nexus lists this MD5 for file {file_id}: the archive is the one on Nexus."))
    } else if known.is_empty() {
        warn_flag("Nexus has no file with this MD5: the archive may be damaged. Delete it and run `curate get` again.")
    } else {
        let others: Vec<String> = known.iter().map(|(m, f)| format!("mod {m} file {f}")).collect();
        warn_flag(format!(
            "Nexus lists this MD5 for {}, not for file {file_id}. Check it's the file you meant.",
            others.join(", ")
        ))
    };
    let mut flags = vec![flag];
    if dest.extension().is_some_and(|e| e.eq_ignore_ascii_case("rar"))
        && plan.file.archive_type.as_deref() != Some("rar")
    {
        flags.push(info_flag("RAR archive: Sovngarde extracts it with Windows' own tar.exe."));
    }
    write_download_meta(&plan)?;
    ctx.success(format!("{} is in MO2's downloads ({})", name(&plan.destination), download::human_bytes(bytes)));
    Ok(Download { plan, bytes, md5, blake3, verified, flags })
}

/// The archive types Sovngarde tells apart, by extension.
const ARCHIVE_TYPES: [&str; 3] = ["7z", "zip", "rar"];

/// A file already in MO2's downloads, found through the `.meta` file next to it (written by [`get`] or
/// MO2), so no network is needed.
pub fn local_archive(layout: &Layout, mod_id: u64, file_id: u64) -> Option<PathBuf> {
    nexus_downloads(layout).find_map(|(ids, archive)| (ids == (mod_id, file_id)).then_some(archive))
}

/// Every Nexus file in MO2's downloads, by mod and file id: [`local_archive`] for many files, reading the
/// folder once.
pub fn local_archives(layout: &Layout) -> HashMap<(u64, u64), PathBuf> {
    nexus_downloads(layout).collect()
}

/// The files in MO2's downloads whose `.meta` names a Nexus mod and file: `((mod id, file id), archive)`.
fn nexus_downloads(layout: &Layout) -> impl Iterator<Item = ((u64, u64), PathBuf)> {
    let downloads = layout.mo2().join("downloads");
    std::fs::read_dir(&downloads).into_iter().flatten().flatten().filter_map(move |entry| {
        let name = entry.file_name().to_string_lossy().into_owned();
        let archive = downloads.join(name.strip_suffix(".meta")?);
        let meta = std::fs::read_to_string(entry.path()).ok()?;
        let value = |key: &str| {
            meta.lines()
                .find_map(|l| l.trim().strip_prefix(key).and_then(|v| v.strip_prefix('=')).map(str::trim))
                .and_then(|v| v.parse::<u64>().ok())
        };
        let ids = (value("modID")?, value("fileID")?);
        archive.is_file().then_some((ids, archive))
    })
}

/// A safe Windows file name for the archive: Nexus's name without folders or reserved
/// characters. Files uploaded since mid-2026 have only a storage id there, so they get
/// `<file name>-<mod>-<version>-<file>.<type>`, close to Nexus's own names. The type is a guess
/// (`7z`) until [`get`] reads the downloaded archive.
fn archive_name(mod_id: u64, file: &ModFile) -> String {
    let safe = |s: &str| -> String {
        let clean: String =
            s.chars().map(|c| if c.is_control() || "<>:\"/\\|?*".contains(c) { '_' } else { c }).collect();
        clean.trim().trim_end_matches(['.', ' ']).to_string()
    };
    let base = safe(file.file_name.rsplit(['/', '\\']).next().unwrap_or_default());
    let typed = base
        .rsplit_once('.')
        .is_some_and(|(stem, ext)| !stem.is_empty() && ARCHIVE_TYPES.iter().any(|t| ext.eq_ignore_ascii_case(t)));
    if typed {
        return base;
    }
    let kind = file.archive_type.as_deref().filter(|t| ARCHIVE_TYPES.contains(t)).unwrap_or("7z");
    let parts = [safe(&file.name), mod_id.to_string(), safe(&file.version).replace('.', "-"), file.file_id.to_string()];
    let stem: Vec<&str> = parts.iter().map(String::as_str).filter(|p| !p.is_empty()).collect();
    format!("{}.{kind}", stem.join("-"))
}

/// The archive's type from its first bytes, or `None` when it's none of [`ARCHIVE_TYPES`].
fn sniff_archive_type(path: &Path) -> Option<&'static str> {
    let mut head = [0u8; 6];
    let n = std::fs::File::open(path).ok()?.read(&mut head).ok()?;
    let head = &head[..n];
    if head.starts_with(&[0x37, 0x7A, 0xBC, 0xAF, 0x27, 0x1C]) {
        Some("7z")
    } else if head.starts_with(b"PK\x03\x04") || head.starts_with(b"PK\x05\x06") {
        Some("zip")
    } else if head.starts_with(b"Rar!\x1A\x07") {
        Some("rar")
    } else {
        None
    }
}

/// MD5 (for Nexus) and BLAKE3 (for the manifest) in one read.
fn hash_archive(path: &Path) -> Result<(String, String)> {
    use md5::{Digest, Md5};
    let mut md5 = Md5::new();
    let mut blake3 = blake3::Hasher::new();
    let mut file = std::fs::File::open(path).at(path)?;
    let mut buffer = vec![0u8; 1 << 20];
    loop {
        let n = file.read(&mut buffer).at(path)?;
        if n == 0 {
            break;
        }
        md5.update(&buffer[..n]);
        blake3.update(&buffer[..n]);
    }
    let md5: String = md5.finalize().iter().map(|b| format!("{b:02x}")).collect();
    Ok((md5, blake3.finalize().to_hex().to_string()))
}

/// MO2's `<archive>.meta`: its Downloads tab then shows the mod, and an install keeps the Nexus
/// ids. An existing one belongs to MO2 and is kept.
fn write_download_meta(plan: &GetPlan) -> Result<()> {
    let mut path = plan.destination.clone().into_os_string();
    path.push(".meta");
    let path = PathBuf::from(path);
    if path.exists() {
        return Ok(());
    }
    let file = &plan.file;
    let meta = format!(
        "[General]\r\ngameName=SkyrimSE\r\nmodID={}\r\nfileID={}\r\nurl=\r\nname={}\r\ndescription=\r\nmodName={}\r\n\
         version={}\r\nnewestVersion=\r\nrepository=Nexus\r\ninstalled=false\r\nuninstalled=false\r\npaused=false\r\n\
         removed=false\r\n",
        plan.mod_id,
        file.file_id,
        ini_string(&file.name),
        ini_string(&plan.mod_name),
        ini_string(&file.version),
    );
    std::fs::write(&path, meta).at(&path)
}

/// A quoted INI value, as MO2 (Qt) reads it: without quotes, a comma makes a list.
fn ini_string(s: &str) -> String {
    let clean: String = s.chars().filter(|c| !c.is_control()).collect();
    format!("\"{}\"", clean.replace('\\', "\\\\").replace('"', "\\\""))
}

// --- Text helpers ------------------------------------------------------------------------

/// What a text says about Skyrim versions: the first words that show it, if any.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
struct Markers {
    /// Mentions 1.5.97 (or "1.5.x", "pre-AE").
    se_1597: Option<String>,
    /// Mentions a newer game: 1.6 or later, AE, "the latest version of the game".
    newer: Option<String>,
}

const NEWER_GAME_PHRASES: [&str; 10] = [
    "anniversary edition",
    "anniversary upgrade",
    "requires the latest",
    "latest release of the game",
    "latest version of the game",
    "latest release of skyrim",
    "latest version of skyrim",
    "latest game version",
    "latest runtime",
    "current version of the game",
];

fn markers(text: &str) -> Markers {
    let lower = text.to_lowercase();
    let mut found = Markers::default();
    for v in game_versions(&lower) {
        if v.minor == 5 && (v.patch == Some(97) || v.wildcard) {
            found.se_1597.get_or_insert_with(|| v.text.clone());
        }
        // "1.6.1170" is a game version; "1.7.3" only counts next to words about the game,
        // because a mod's own version looks the same.
        let about_game = ["skyrim", "edition", "game", "runtime"].iter().any(|w| v.before.contains(w));
        let runtime_16 = v.minor == 6 && (v.wildcard || v.patch.is_some_and(|p| p >= 300));
        if v.minor >= 6 && (runtime_16 || about_game) {
            found.newer.get_or_insert_with(|| v.text.clone());
        }
    }
    if found.se_1597.is_none() {
        found.se_1597 =
            ["pre-ae", "pre ae", "pre-anniversary"].iter().find(|p| lower.contains(*p)).map(|p| p.to_string());
    }
    if found.newer.is_none() {
        found.newer = NEWER_GAME_PHRASES.iter().find(|p| lower.contains(*p)).map(|p| p.to_string());
    }
    if found.newer.is_none() && has_word(&lower.replace("pre-ae", "").replace("pre ae", ""), "ae") {
        found.newer = Some("AE".into());
    }
    found
}

fn version_flags(text: &str, what: &str) -> Vec<Flag> {
    match markers(text) {
        Markers { se_1597: Some(_), newer: Some(newer) } => vec![info_flag(format!(
            "{what} mentions both 1.5.97 and a newer game (\"{newer}\"): read which file is for which."
        ))],
        Markers { se_1597: None, newer: Some(newer) } => vec![warn_flag(format!(
            "{what} mentions a newer game (\"{newer}\") and not 1.5.97: check it works on 1.5.97 (CRITERIA.md, \
             point 1)."
        ))],
        Markers { se_1597: Some(_), newer: None } => vec![info_flag(format!("{what} mentions 1.5.97."))],
        Markers { se_1597: None, newer: None } => Vec::new(),
    }
}

/// A number shaped like a Skyrim version ("1.5.97", "1.6.1170", "1.6.x", "1.6+").
struct GameVersion {
    minor: u32,
    patch: Option<u32>,
    /// "1.6.x" or a trailing "+".
    wildcard: bool,
    text: String,
    /// Up to 40 bytes of text before it.
    before: String,
}

/// Version numbers that start with "1." in a lowercase text. A number glued to a digit,
/// a dot or a "v" before it ("v1.6.2", "11.6.0") is skipped: that's a mod's version.
fn game_versions(lower: &str) -> Vec<GameVersion> {
    let bytes = lower.as_bytes();
    let digits = |from: usize| bytes.get(from..).map_or(0, |b| b.iter().take_while(|c| c.is_ascii_digit()).count());
    let mut out = Vec::new();
    let mut i = 0;
    while let Some(pos) = lower[i..].find("1.") {
        let start = i + pos;
        i = start + 2;
        if lower[..start].chars().next_back().is_some_and(|c| c.is_ascii_digit() || c == '.' || c == 'v') {
            continue;
        }
        let minor_len = digits(start + 2);
        if minor_len == 0 || minor_len > 2 {
            continue;
        }
        let minor: u32 = lower[start + 2..start + 2 + minor_len].parse().unwrap_or(0);
        let mut end = start + 2 + minor_len;
        let (mut patch, mut wildcard) = (None, false);
        match bytes.get(end) {
            Some(b'.') => {
                let patch_len = digits(end + 1);
                if (1..=4).contains(&patch_len) {
                    patch = lower[end + 1..end + 1 + patch_len].parse().ok();
                    end += 1 + patch_len;
                } else if bytes.get(end + 1) == Some(&b'x') {
                    wildcard = true;
                    end += 2;
                } else {
                    continue;
                }
            }
            Some(b'+') => {}
            _ => continue,
        }
        if bytes.get(end) == Some(&b'+') {
            wildcard = true;
            end += 1;
        }
        if bytes.get(end).is_some_and(u8::is_ascii_digit) {
            continue;
        }
        let mut from = start.saturating_sub(40);
        while !lower.is_char_boundary(from) {
            from -= 1;
        }
        out.push(GameVersion {
            minor,
            patch,
            wildcard,
            text: lower[start..end].to_string(),
            before: lower[from..start].to_string(),
        });
        i = end;
    }
    out
}

fn has_word(hay: &str, word: &str) -> bool {
    hay.split(|c: char| !c.is_alphanumeric()).any(|w| w == word)
}

/// Nexus BBCode (with its `<br />` line breaks and HTML entities) as plain text. Links
/// keep their address, images and formatting go, list items become "- " lines.
pub fn plain_text(source: &str) -> String {
    let mut s = source.replace("\r\n", "\n");
    for br in ["<br />", "<br/>", "<br>", "<BR />", "<BR>"] {
        s = s.replace(br, "\n");
    }
    let mut out = String::with_capacity(s.len());
    // Open [url] tags: where their text starts in `out`, and their address.
    let mut links: Vec<(usize, Option<String>)> = Vec::new();
    let mut rest = s.as_str();
    while let Some(start) = rest.find('[') {
        out.push_str(&rest[..start]);
        let tail = &rest[start..];
        let Some((tag, len)) = parse_tag(tail) else {
            out.push('[');
            rest = &tail[1..];
            continue;
        };
        rest = &tail[len..];
        match (tag.closing, tag.name.as_str()) {
            (false, "img") => rest = skip_past_close(rest, "img"),
            (false, "youtube") => {
                let (id, after) = take_until_close(rest, "youtube");
                out.push_str(&format!("(video: https://www.youtube.com/watch?v={})", id.trim()));
                rest = after;
            }
            (false, "url" | "email") => links.push((out.len(), tag.arg)),
            (true, "url" | "email") => {
                if let Some((from, Some(address))) = links.pop() {
                    let label = out[from..].trim().to_string();
                    if label.is_empty() {
                        out.push_str(&address);
                    } else if label != address {
                        out.push_str(&format!(" ({address})"));
                    }
                }
            }
            (false, "*") => out.push_str("\n- "),
            (false, "line" | "hr") => out.push_str("\n----\n"),
            (_, "list" | "center" | "left" | "right" | "quote" | "spoiler" | "heading" | "code" | "table" | "tr") => {
                out.push('\n')
            }
            (false, "td" | "th") => out.push(' '),
            _ => {}
        }
    }
    out.push_str(rest);
    tidy_lines(&decode_entities(&out))
}

struct Tag {
    name: String,
    arg: Option<String>,
    closing: bool,
}

const TAGS: &[&str] = &[
    "b",
    "i",
    "u",
    "s",
    "size",
    "color",
    "font",
    "center",
    "left",
    "right",
    "quote",
    "code",
    "spoiler",
    "list",
    "*",
    "heading",
    "line",
    "hr",
    "img",
    "url",
    "email",
    "youtube",
    "sup",
    "sub",
    "strike",
    "indent",
    "table",
    "tr",
    "td",
    "th",
    "ol",
    "ul",
    "li",
    "highlight",
];

/// A known BBCode tag at the start of `s`, and its length.
fn parse_tag(s: &str) -> Option<(Tag, usize)> {
    let end = s.find(']')?;
    let inner = &s[1..end];
    if inner.is_empty() || inner.len() > 400 || inner.contains('[') || inner.contains('\n') {
        return None;
    }
    let (closing, body) = match inner.strip_prefix('/') {
        Some(body) => (true, body),
        None => (false, inner),
    };
    let (name, arg) = match body.split_once('=') {
        Some((name, arg)) => (name, Some(arg.trim_matches(['"', '\'', ' ']).to_string())),
        None => (body, None),
    };
    let name = name.trim().to_ascii_lowercase();
    TAGS.contains(&name.as_str()).then_some((Tag { name, arg, closing }, end + 1))
}

/// The text before `[/name]` (case-insensitive) and what follows the close tag.
fn take_until_close<'a>(s: &'a str, name: &str) -> (&'a str, &'a str) {
    let close = format!("[/{name}]");
    match s.to_ascii_lowercase().find(&close) {
        Some(i) => (&s[..i], &s[i + close.len()..]),
        None => (s, ""),
    }
}

fn skip_past_close<'a>(s: &'a str, name: &str) -> &'a str {
    take_until_close(s, name).1
}

fn decode_entities(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    while let Some(i) = rest.find('&') {
        out.push_str(&rest[..i]);
        let tail = &rest[i..];
        let decoded = tail.find(';').filter(|end| *end <= 10).and_then(|end| {
            let entity = &tail[1..end];
            let c = match entity {
                "amp" => Some('&'),
                "lt" => Some('<'),
                "gt" => Some('>'),
                "quot" => Some('"'),
                "apos" => Some('\''),
                "nbsp" => Some(' '),
                _ => entity.strip_prefix('#').and_then(|n| {
                    let code = match n.strip_prefix(['x', 'X']) {
                        Some(hex) => u32::from_str_radix(hex, 16).ok(),
                        None => n.parse().ok(),
                    };
                    code.and_then(char::from_u32)
                }),
            };
            c.map(|c| (c, end + 1))
        });
        match decoded {
            Some((c, len)) => {
                out.push(c);
                rest = &tail[len..];
            }
            None => {
                out.push('&');
                rest = &tail[1..];
            }
        }
    }
    out.push_str(rest);
    out
}

/// Trim line ends and keep at most one blank line in a row.
fn tidy_lines(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut blank = 0;
    for line in s.lines().map(str::trim_end) {
        if line.trim().is_empty() {
            blank += 1;
            if blank > 1 {
                continue;
            }
            out.push('\n');
        } else {
            blank = 0;
            out.push_str(line);
            out.push('\n');
        }
    }
    out.trim().to_string()
}

// --- JSON helpers ------------------------------------------------------------------------

/// Nexus sends large numbers and ids as strings sometimes.
fn num(v: &Value) -> Option<u64> {
    v.as_u64().or_else(|| v.as_str().and_then(|s| s.trim().parse().ok()))
}

fn text_of(v: &Value) -> String {
    decode_entities(v.as_str().unwrap_or_default().trim())
}

fn array<'a>(v: &'a Value, pointer: &str) -> &'a [Value] {
    v.pointer(pointer).and_then(Value::as_array).map(Vec::as_slice).unwrap_or_default()
}

fn list_mod_ids(list: Option<&Manifest>) -> HashSet<u64> {
    list.map(|m| m.mods.iter().filter_map(|m| m.nexus().map(|f| f.mod_id)).collect()).unwrap_or_default()
}

/// A mod's name on Nexus.
pub fn mod_name(t: &dyn Transport, mod_id: u64) -> Result<String> {
    fetch_mods(t, &[mod_id], "modId name")?
        .first()
        .map(|m| text_of(&m["name"]))
        .filter(|name| !name.is_empty())
        .ok_or_else(|| Error::Precondition(format!("Nexus has no Skyrim Special Edition mod {mod_id}.")))
}

// --- Files from a link -------------------------------------------------------------------

/// A file from a link outside Nexus (a manifest `url` source), and where `get_url` puts it.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UrlPlan {
    pub link: String,
    pub file_name: String,
    /// The size the server gives.
    pub size: u64,
    /// In MO2's downloads folder, by the link's file name.
    pub destination: PathBuf,
    /// The archive is already there with that size.
    pub downloaded: bool,
}

/// A file from a link, downloaded and hashed.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UrlDownload {
    #[serde(flatten)]
    pub plan: UrlPlan,
    pub bytes: u64,
    /// For the manifest's `blake3`: nothing else vouches for the file.
    pub blake3: String,
}

/// Where a file from `link` would go, and its size, from the server. Downloads nothing.
pub fn plan_get_url(layout: &Layout, link: &str) -> Result<UrlPlan> {
    let url = crate::manifest::UrlFile { link: link.trim().to_string(), version: String::new() };
    let file_name = url.file_name();
    if !url.link.starts_with("https://") || !crate::manifest::is_safe_name(&file_name) {
        return Err(Error::Precondition(format!("'{link}' must be an https:// link to a file.")));
    }
    if !layout.mo2_exe().is_file() {
        return Err(Error::Precondition(format!(
            "Mod Organizer 2 isn't set up in {} yet. Run Sovngarde's setup first: the lab is its Curation profile.",
            layout.root.display()
        )));
    }
    let response = ureq::head(&url.link).header("User-Agent", crate::constants::USER_AGENT).call()?;
    let size = response
        .headers()
        .get("content-length")
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.trim().parse::<u64>().ok())
        .filter(|size| *size > 0)
        .ok_or_else(|| {
            Error::Precondition(format!(
                "{} doesn't say how large {file_name} is, so the owner can't say yes to a size. Put it in MO2's \
                 downloads by hand.",
                url.link
            ))
        })?;
    let destination = layout.mo2().join("downloads").join(&file_name);
    let downloaded = std::fs::metadata(&destination).is_ok_and(|m| m.len() == size);
    Ok(UrlPlan { link: url.link, file_name, size, destination, downloaded })
}

/// Download a file from a link into MO2's downloads, for the lab and for the manifest's BLAKE3. `confirmed_size`
/// is the size the owner said yes to.
pub fn get_url(ctx: &StepContext, layout: &Layout, link: &str, confirmed_size: u64) -> Result<UrlDownload> {
    let plan = plan_get_url(layout, link)?;
    if plan.size != confirmed_size {
        return Err(Error::Precondition(format!(
            "{} is {} bytes now, not the {confirmed_size} bytes the owner said yes to. Show them the file again.",
            plan.file_name, plan.size
        )));
    }
    let dest = &plan.destination;
    if !plan.downloaded {
        download::download_file(ctx, &plan.link, dest, Some(plan.size))?;
    }
    let bytes = std::fs::metadata(dest).at(dest)?.len();
    if bytes != plan.size {
        let _ = std::fs::remove_file(dest);
        return Err(Error::Other(format!(
            "{}: downloaded {bytes} bytes, expected {}. Try again.",
            plan.file_name, plan.size
        )));
    }
    let (_, blake3) = hash_archive(dest)?;
    let mut meta_path = dest.as_os_str().to_owned();
    meta_path.push(".meta");
    let meta_path = PathBuf::from(meta_path);
    if !meta_path.exists() {
        let meta = format!(
            "[General]\r\ngameName=SkyrimSE\r\nmodID=0\r\nfileID=0\r\nname={}\r\nurl={}\r\ninstalled=false\r\n",
            plan.file_name.replace(',', "."),
            plan.link.replace(',', "%2C"),
        );
        std::fs::write(&meta_path, meta).at(&meta_path)?;
    }
    ctx.success(format!("{} is in MO2's downloads ({})", plan.file_name, download::human_bytes(bytes)));
    Ok(UrlDownload { plan, bytes, blake3 })
}

/// A URL source's archive in MO2's downloads (`get_url` names it after the link).
pub fn local_url_archive(layout: &Layout, url: &crate::manifest::UrlFile) -> Option<PathBuf> {
    let name = url.file_name();
    let path = layout.mo2().join("downloads").join(&name);
    (crate::manifest::is_safe_name(&name) && path.is_file()).then_some(path)
}

#[cfg(test)]
mod tests;
