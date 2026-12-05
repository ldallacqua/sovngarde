//! `curate usage`: the Wabbajack lists that use a Nexus mod, and the files they pin. From the reports Wabbajack
//! publishes in its `mod-lists` repository, cached for a day in the workspace.
//!
//! Wabbajack's search index names each list's mods by their Nexus name, so the lists to read are found by the mod's
//! name; each list's report then gives the exact mod and file ids it pins. A list that pinned the mod under an older
//! name is missed.

use std::collections::BTreeMap;
use std::path::Path;
use std::time::{Duration, SystemTime};

use serde::Serialize;
use serde_json::Value;

use crate::constants::USER_AGENT;
use crate::curate::{self, Flag, Transport, info_flag, warn_flag};
use crate::error::IoContext;
use crate::{Error, Result};

/// The root of Wabbajack's `mod-lists` repository, where its reports are.
pub const MOD_LISTS: &str = "https://raw.githubusercontent.com/wabbajack-tools/mod-lists/master";
/// How long a downloaded report stays fresh.
const FRESH: Duration = Duration::from_secs(24 * 60 * 60);
/// Reports read in one call, at most.
pub const MAX_LISTS: usize = 40;
/// BEES (Backported Extended ESL Support): a list that has it most likely runs Skyrim 1.5.97 with the Anniversary
/// Edition content, as Sovngarde does.
const BEES_MOD: u64 = 106441;
const GAME: &str = "SkyrimSpecialEdition";

/// Reads a web page as text.
pub trait Web {
    fn text(&self, url: &str) -> Result<String>;
}

/// The internet.
pub struct Http;

impl Web for Http {
    fn text(&self, url: &str) -> Result<String> {
        let mut response = ureq::get(url).header("User-Agent", USER_AGENT).call()?;
        Ok(response.body_mut().with_config().limit(64 << 20).read_to_string()?)
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Usage {
    pub mod_id: u64,
    /// Its name on Nexus, which Wabbajack's index uses.
    pub mod_name: String,
    /// The lists in Wabbajack's reports.
    pub lists: usize,
    /// The lists whose index names the mod.
    pub named_in: usize,
    /// The lists read, with the files of this mod each pins.
    pub checked: Vec<ListUse>,
    /// Lists that name the mod but weren't read (over the limit).
    pub not_checked: Vec<String>,
    /// How many of the lists read pin each file, most pinned first.
    pub files: Vec<FileUse>,
    pub flags: Vec<Flag>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ListUse {
    pub name: String,
    /// Wabbajack's id of the list: `<author>/<list>`.
    pub machine_url: String,
    /// The files of the mod it pins. Empty: another mod has the same name.
    pub files: Vec<PinnedFile>,
    /// The list has BEES: it most likely runs Skyrim 1.5.97 with the Anniversary content, as Sovngarde does.
    pub bees: bool,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct PinnedFile {
    pub file_id: u64,
    pub version: String,
    /// The archive's name.
    pub archive: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FileUse {
    pub file_id: u64,
    pub version: String,
    /// Lists read that pin it.
    pub lists: usize,
    /// Of those, lists with BEES.
    pub bees_lists: usize,
}

/// Which Wabbajack lists use Nexus mod `mod_id`, reading at most `limit` list reports ([`MAX_LISTS`]). Reports are
/// cached in `cache` for a day; `refresh` downloads them again.
pub fn usage(
    t: &dyn Transport,
    web: &dyn Web,
    cache: &Path,
    mod_id: u64,
    limit: usize,
    refresh: bool,
) -> Result<Usage> {
    let mod_name = curate::mod_name(t, mod_id)?;
    let mut flags = Vec::new();
    let mut stale = Vec::new();
    let mut get = |file: &str, url: &str| -> Result<Value> {
        let (text, old) = cached(web, &cache.join(file), url, refresh)?;
        if old {
            stale.push(file.to_string());
        }
        serde_json::from_str(&text).map_err(|e| Error::Other(format!("Wabbajack's {file} didn't parse: {e}")))
    };

    let summary = get("modListSummary.json", &format!("{MOD_LISTS}/reports/modListSummary.json"))?;
    let index = get("searchIndex.json", &format!("{MOD_LISTS}/reports/searchIndex.json"))?;
    let lists = summary.as_array().cloned().unwrap_or_default();
    let per_list = index.get("ModsPerList").and_then(Value::as_object).cloned().unwrap_or_default();
    let wanted = mod_name.trim().to_lowercase();
    let mut named: Vec<(String, String, String)> = lists
        .iter()
        .filter_map(|l| {
            let machine = l["machineURL"].as_str()?;
            let key = machine.rsplit('/').next()?;
            let mods = per_list.get(key)?.as_array()?;
            mods.iter().any(|m| m.as_str().is_some_and(|m| m.trim().to_lowercase() == wanted)).then(|| {
                let link = l["link"].as_str().map_or_else(|| format!("reports/{machine}/status.json"), String::from);
                (l["name"].as_str().unwrap_or(machine).to_string(), machine.to_string(), link)
            })
        })
        .collect();
    named.sort_by_key(|(name, ..)| name.to_lowercase());
    let named_in = named.len();
    let limit = limit.clamp(1, MAX_LISTS);
    let not_checked: Vec<String> = named.iter().skip(limit).map(|(name, ..)| name.clone()).collect();

    let mut checked = Vec::new();
    for (name, machine, link) in named.into_iter().take(limit) {
        if !link.starts_with("reports/") || link.contains("..") {
            continue;
        }
        let file = format!("status-{}.json", machine.replace(|c: char| !c.is_ascii_alphanumeric() && c != '-', "_"));
        let report = match get(&file, &format!("{MOD_LISTS}/{link}")) {
            Ok(report) => report,
            Err(e) => {
                flags.push(warn_flag(format!("{name}: its report couldn't be read ({e}).")));
                continue;
            }
        };
        let (files, bees) = pins(&report, mod_id);
        checked.push(ListUse { name, machine_url: machine, files, bees });
    }

    let mut by_file: BTreeMap<u64, FileUse> = BTreeMap::new();
    for list in &checked {
        for f in &list.files {
            let entry = by_file.entry(f.file_id).or_insert(FileUse {
                file_id: f.file_id,
                version: f.version.clone(),
                lists: 0,
                bees_lists: 0,
            });
            entry.lists += 1;
            entry.bees_lists += usize::from(list.bees);
        }
    }
    let mut files: Vec<FileUse> = by_file.into_values().collect();
    files.sort_by(|a, b| b.lists.cmp(&a.lists).then(b.file_id.cmp(&a.file_id)));

    let using = checked.iter().filter(|l| !l.files.is_empty()).count();
    flags.push(info_flag(format!(
        "{named_in} of {} Wabbajack lists name \"{mod_name}\"; {using} of the {} read pin mod {mod_id}. Lists are found \
         by the mod's name in Wabbajack's index: one that pinned it under an older name is missed.",
        lists.len(),
        checked.len()
    )));
    if !not_checked.is_empty() {
        flags.push(info_flag(format!(
            "{} more lists name it and weren't read: raise the limit (at most {MAX_LISTS}).",
            not_checked.len()
        )));
    }
    if let Some(top) = files.first() {
        flags.push(info_flag(format!(
            "The most pinned file: {} (version {}), in {} list(s), {} of them with BEES (1.5.97). A lead for which \
             file works on 1.5.97, not proof: read the file's description.",
            top.file_id, top.version, top.lists, top.bees_lists
        )));
    }
    if !stale.is_empty() {
        flags.push(warn_flag(format!(
            "Wabbajack's reports couldn't be downloaded; an older copy was used for {}.",
            stale.join(", ")
        )));
    }
    Ok(Usage { mod_id, mod_name, lists: lists.len(), named_in, checked, not_checked, files, flags })
}

/// The files of Nexus mod `mod_id` a list report pins, and whether the list has BEES.
fn pins(report: &Value, mod_id: u64) -> (Vec<PinnedFile>, bool) {
    let num = |v: &Value| v.as_u64().or_else(|| v.as_str().and_then(|s| s.trim().parse().ok()));
    let mut files = Vec::new();
    let mut bees = false;
    for archive in report["Archives"].as_array().map(Vec::as_slice).unwrap_or_default() {
        let original = &archive["Original"];
        let state = &original["State"];
        let nexus = state["$type"].as_str().is_some_and(|t| t.starts_with("NexusDownloader"));
        if !nexus || !state["GameName"].as_str().is_some_and(|g| g.eq_ignore_ascii_case(GAME)) {
            continue;
        }
        match num(&state["ModID"]) {
            Some(BEES_MOD) => bees = true,
            Some(id) if id == mod_id => {
                let Some(file_id) = num(&state["FileID"]) else { continue };
                let file = PinnedFile {
                    file_id,
                    version: state["Version"].as_str().unwrap_or_default().to_string(),
                    archive: original["Name"].as_str().unwrap_or_default().to_string(),
                };
                if !files.contains(&file) {
                    files.push(file);
                }
            }
            _ => {}
        }
    }
    if mod_id == BEES_MOD {
        bees = true;
    }
    (files, bees)
}

/// `url`'s text, from `path` when it's less than a day old. Returns whether an older copy stood in for a failed
/// download.
fn cached(web: &dyn Web, path: &Path, url: &str, refresh: bool) -> Result<(String, bool)> {
    let fresh = std::fs::metadata(path)
        .and_then(|m| m.modified())
        .is_ok_and(|t| SystemTime::now().duration_since(t).is_ok_and(|age| age < FRESH));
    if fresh
        && !refresh
        && let Ok(text) = std::fs::read_to_string(path)
    {
        return Ok((text, false));
    }
    match web.text(url) {
        Ok(text) => {
            if let Some(dir) = path.parent() {
                std::fs::create_dir_all(dir).at(dir)?;
            }
            std::fs::write(path, &text).at(path)?;
            Ok((text, false))
        }
        Err(e) => std::fs::read_to_string(path).map(|text| (text, true)).map_err(|_| e),
    }
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;

    use serde_json::json;

    use super::*;

    struct Lux;

    impl Transport for Lux {
        fn data(&self, _query: &str, _vars: Value) -> Result<Value> {
            Ok(json!({ "legacyModsByDomain": { "nodes": [{ "modId": 7, "name": "Lux" }] } }))
        }
    }

    /// Three lists name "Lux": two pin mod 7 (one with BEES), one pins another mod of that name.
    struct Reports {
        asked: RefCell<Vec<String>>,
        down: bool,
    }

    fn archive(mod_id: u64, file_id: u64, version: &str) -> Value {
        json!({ "Status": "Valid", "Original": { "Name": format!("a-{file_id}.7z"), "State": {
            "$type": "NexusDownloader, Wabbajack.Lib", "GameName": "SkyrimSpecialEdition",
            "ModID": mod_id, "FileID": file_id, "Version": version, "Name": "Lux" } } })
    }

    impl Web for Reports {
        fn text(&self, url: &str) -> Result<String> {
            self.asked.borrow_mut().push(url.to_string());
            if self.down {
                return Err(Error::Http("offline".into()));
            }
            let report = |archives: Vec<Value>| json!({ "Archives": archives }).to_string();
            Ok(match url.rsplit_once("/reports/").map(|(_, rest)| rest).unwrap_or_default() {
                "modListSummary.json" => json!([
                    { "name": "Alpha", "machineURL": "a/Alpha", "link": "reports/a/Alpha/status.json" },
                    { "name": "Beta", "machineURL": "b/Beta", "link": "reports/b/Beta/status.json" },
                    { "name": "Gamma", "machineURL": "c/Gamma", "link": "reports/c/Gamma/status.json" },
                    { "name": "Delta", "machineURL": "d/Delta", "link": "reports/d/Delta/status.json" },
                ])
                .to_string(),
                "searchIndex.json" => json!({ "ModsPerList": {
                    "Alpha": ["Lux", "SkyUI"], "Beta": ["lux "], "Gamma": ["Lux"], "Delta": ["SkyUI"] } })
                .to_string(),
                "a/Alpha/status.json" => report(vec![archive(7, 70, "1.0"), archive(BEES_MOD, 1, "1")]),
                "b/Beta/status.json" => report(vec![archive(7, 70, "1.0"), archive(7, 71, "1.1")]),
                "c/Gamma/status.json" => report(vec![archive(8, 80, "2.0")]),
                other => panic!("unexpected {other}"),
            })
        }
    }

    #[test]
    fn finds_lists_by_name_and_reads_the_files_they_pin() {
        let dir = tempfile::tempdir().unwrap();
        let web = Reports { asked: RefCell::new(Vec::new()), down: false };
        let got = usage(&Lux, &web, dir.path(), 7, 10, false).unwrap();
        assert_eq!((got.mod_name.as_str(), got.lists, got.named_in), ("Lux", 4, 3));
        let names: Vec<&str> = got.checked.iter().map(|l| l.name.as_str()).collect();
        assert_eq!(names, ["Alpha", "Beta", "Gamma"]);
        assert!(got.checked[0].bees && !got.checked[1].bees);
        assert_eq!(got.checked[1].files.len(), 2);
        assert!(got.checked[2].files.is_empty(), "another mod named Lux");
        assert_eq!((got.files[0].file_id, got.files[0].lists, got.files[0].bees_lists), (70, 2, 1));
        assert!(got.flags[0].message.contains("3 of 4 Wabbajack lists name \"Lux\"; 2 of the 3 read pin mod 7"));
        assert_eq!(web.asked.borrow().len(), 5);

        // A day's cache: nothing downloaded again, and a limit leaves lists out.
        let again = usage(&Lux, &web, dir.path(), 7, 1, false).unwrap();
        assert_eq!(web.asked.borrow().len(), 5);
        assert_eq!(again.not_checked, ["Beta", "Gamma"]);

        // Offline with --refresh: the older copy, said so.
        let offline = Reports { asked: RefCell::new(Vec::new()), down: true };
        let got = usage(&Lux, &offline, dir.path(), 7, 10, true).unwrap();
        assert_eq!(got.checked.len(), 3);
        assert!(got.flags.iter().any(|f| f.message.contains("older copy")));
        let empty = tempfile::tempdir().unwrap();
        assert!(usage(&Lux, &offline, empty.path(), 7, 10, false).is_err());
    }
}
