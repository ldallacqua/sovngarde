//! Curator tools against recorded Nexus answers. No test calls the real API.
//!
//! The fixtures are trimmed from real `api.nexusmods.com/v2/graphql` answers (read on
//! 2026-11-29) or made up for edge cases. Only ids, names, versions and dates are kept.

use std::cell::RefCell;
use std::collections::HashMap;

use super::*;

/// A transport that answers from a closure and records every query.
struct Fake<F: Fn(&str, &Value) -> Value> {
    answer: F,
    calls: RefCell<Vec<(String, Value)>>,
}

impl<F: Fn(&str, &Value) -> Value> Transport for Fake<F> {
    fn data(&self, query: &str, variables: Value) -> Result<Value> {
        let out = (self.answer)(query, &variables);
        self.calls.borrow_mut().push((query.to_string(), variables));
        Ok(out)
    }
}

fn fake<F: Fn(&str, &Value) -> Value>(answer: F) -> Fake<F> {
    Fake { answer, calls: RefCell::new(Vec::new()) }
}

/// A small Nexus: mods by id, files by mod id, archive contents by file id.
#[derive(Default)]
struct World {
    mods: Vec<Value>,
    files: HashMap<u64, Value>,
    contents: HashMap<u64, Vec<Value>>,
}

impl World {
    fn answer(&self, query: &str, vars: &Value) -> Value {
        if query.contains("legacyModsByDomain") {
            let wanted: Vec<u64> =
                vars["ids"].as_array().unwrap().iter().map(|i| i["modId"].as_u64().unwrap()).collect();
            let nodes: Vec<&Value> =
                self.mods.iter().filter(|m| wanted.contains(&m["modId"].as_u64().unwrap())).collect();
            json!({ "legacyModsByDomain": { "nodes": nodes } })
        } else if query.contains("modFileContents") {
            let file = vars["filter"]["fileId"][0]["value"].as_u64().unwrap();
            let all = self.contents.get(&file).cloned().unwrap_or_default();
            let offset = vars["offset"].as_u64().unwrap() as usize;
            let count = vars["count"].as_u64().unwrap() as usize;
            let page: Vec<Value> = all.iter().skip(offset).take(count).cloned().collect();
            json!({ "modFileContents": { "totalCount": all.len(), "nodes": page } })
        } else if query.contains("modFiles") {
            let id = vars["id"].as_u64().unwrap();
            json!({ "modFiles": self.files.get(&id).cloned().unwrap_or_else(|| json!([])) })
        } else {
            panic!("unexpected query: {query}")
        }
    }
}

fn requirement(id: u64, name: &str) -> Value {
    json!({ "modId": id.to_string(), "modName": name, "notes": "", "url": "", "externalRequirement": false,
            "gameId": "1704" })
}

fn mod_node(id: u64, name: &str, requirements: Vec<Value>) -> Value {
    json!({
        "modId": id, "name": name, "summary": "", "version": "1.0", "author": "Someone", "status": "published",
        "adultContent": false, "category": "Utilities", "endorsements": 10, "downloads": "100",
        "createdAt": "2020-01-01T00:00:00Z", "updatedAt": "2024-01-01T00:00:00Z", "uploader": { "name": "Someone" },
        "description": "",
        "modRequirements": { "dlcRequirements": [], "nexusRequirements": { "nodes": requirements },
                             "modsRequiringThisMod": { "totalCount": 0 } }
    })
}

fn file(id: u64, name: &str, version: &str, category: &str, date: i64) -> Value {
    json!({ "fileId": id, "name": name, "version": version, "category": category, "sizeInBytes": "1048576",
            "size": 1024, "date": date, "primary": 0, "description": "", "detectedFileExtension": null })
}

fn entry(path: &str) -> Value {
    json!({ "filePath": path, "fileSize": "100" })
}

fn entries(paths: &[&str]) -> Vec<Entry> {
    paths.iter().map(|p| Entry { path: (*p).into(), size: 1 }).collect()
}

fn has_flag(flags: &[Flag], level: Level, needle: &str) -> bool {
    flags.iter().any(|f| f.level == level && f.message.contains(needle))
}

/// Alternate Start - Live Another Life (272) and the Unofficial Patch (266), trimmed.
fn lal_world() -> World {
    let mut lal = mod_node(
        272,
        "Alternate Start - Live Another Life - SSE",
        vec![requirement(266, "Unofficial Skyrim Special Edition Patch - USSEP")],
    );
    lal["version"] = json!("4.2.6a");
    lal["author"] = json!("Arthmoor");
    lal["category"] = json!("Gameplay");
    lal["modRequirements"]["modsRequiringThisMod"]["totalCount"] = json!(303);
    lal["description"] = json!(
        "[b]Installation Requirements[/b]<br /><br />Skyrim Special Edition 1.7.99 or greater.<br /><br />\
         Unofficial Skyrim Special Edition Patch 4.3.9 or greater."
    );
    let mut ussep = mod_node(266, "Unofficial Skyrim Special Edition Patch - USSEP", vec![]);
    ussep["version"] = json!("4.3.9c");
    ussep["modRequirements"]["dlcRequirements"] = json!([
        { "gameExpansion": { "name": "Saints &amp; Seducers" }, "notes": "" },
        { "gameExpansion": { "name": "Survival Mode" }, "notes": "" }
    ]);
    let mut main = file(729409, "Alternate Start - Live Another Life", "4.2.6a", "MAIN", 1_772_990_000);
    main["primary"] = json!(1);
    World {
        mods: vec![lal, ussep],
        files: HashMap::from([(
            272,
            json!([
                file(119979, "Alternate Start - Live Another Life", "4.1.3", "REMOVED", 1_579_132_800),
                file(175926, "Alternate Start - Live Another Life", "4.1.4", "ARCHIVED", 1_608_766_947),
                file(175927, "ASLAL - City Guard Extension Example", "1.0.1", "ARCHIVED", 1_608_766_950),
                file(400276, "Alternate Start - Live Another Life", "4.2.0", "ARCHIVED", 1_687_500_000),
                main,
            ]),
        )]),
        contents: HashMap::from([(
            729409,
            vec![
                entry("Alternate Start - Live Another Life.bsa"),
                entry("Alternate Start - Live Another Life - Textures.bsa"),
                entry("Alternate Start - Live Another Life.esp"),
                entry("Alternate Start - Live Another Life.txt"),
            ],
        )]),
    }
}

#[test]
fn ae_release_is_2021_11_11() {
    let date = DateTime::from_timestamp(AE_RELEASE_UNIX, 0).unwrap();
    assert_eq!(date.format("%Y-%m-%d %H:%M").to_string(), "2021-11-11 00:00");
}

#[test]
fn mod_and_file_refs_accept_ids_and_links() {
    assert_eq!(parse_mod_ref(" 272 ").unwrap(), 272);
    assert_eq!(parse_mod_ref("https://www.nexusmods.com/skyrimspecialedition/mods/272?tab=files").unwrap(), 272);
    assert_eq!(parse_mod_ref("nexusmods.com/skyrimspecialedition/mods/12604/").unwrap(), 12604);
    assert!(parse_mod_ref("https://www.nexusmods.com/skyrim/mods/9557").unwrap_err().to_string().contains("another"));
    assert!(parse_mod_ref("live another life").is_err());
    assert_eq!(parse_file_ref("175926").unwrap(), 175926);
    assert_eq!(
        parse_file_ref("https://www.nexusmods.com/skyrimspecialedition/mods/272?tab=files&file_id=175926").unwrap(),
        175926
    );
    assert!(parse_file_ref("main").is_err());
}

#[test]
fn search_reads_hits_and_marks_mods_in_the_list() {
    let t = fake(|query, vars| {
        assert!(query.contains("endorsements: { direction: DESC }"));
        assert!(query.contains("nameStemmed"));
        assert_eq!(vars["text"], "skyui");
        assert_eq!(vars["count"], 50, "count is capped at 50");
        json!({ "mods": { "totalCount": 120, "nodes": [
            { "modId": 12604, "name": "SkyUI", "summary": "Elegant, PC-friendly interface mod", "version": "6.11",
              "author": "SkyUI Team", "status": "published", "adultContent": false, "endorsements": 300000,
              "downloads": "40000000", "updatedAt": "2026-05-05T10:00:00Z" },
            { "modId": 99, "name": "SkyUI &amp; Friends", "summary": "", "version": "1", "author": "X",
              "status": "hidden", "adultContent": true, "endorsements": 1, "downloads": 2, "updatedAt": "" }
        ] } })
    });
    let list = crate::manifest::bundled().unwrap();
    let results = search(&t, "  skyui ", SearchSort::Endorsements, 500, Some(&list)).unwrap();
    assert_eq!(results.total, 120);
    assert_eq!(results.query, "skyui");
    assert_eq!(results.hits.len(), 2);
    let skyui = &results.hits[0];
    assert!(skyui.in_list, "SkyUI is in the bundled list");
    assert_eq!(skyui.downloads, 40_000_000);
    assert_eq!(skyui.page_url, "https://www.nexusmods.com/skyrimspecialedition/mods/12604");
    let other = &results.hits[1];
    assert_eq!(other.name, "SkyUI & Friends");
    assert!(other.adult && !other.in_list);
    assert!(search(&t, "   ", SearchSort::Relevance, 10, None).is_err());
    assert_eq!(SearchSort::parse("Updated"), Some(SearchSort::Updated));
    assert_eq!(SearchSort::parse("newest"), None);
}

#[test]
fn info_follows_requirements_and_finds_the_pre_ae_file() {
    let world = lal_world();
    let t = fake(|q, v| world.answer(q, v));
    let info = info(&t, 272, None).unwrap();

    assert_eq!(info.name, "Alternate Start - Live Another Life - SSE");
    assert_eq!(info.version, "4.2.6a");
    assert_eq!(info.downloads, 100, "numbers sent as strings are read");
    assert_eq!(info.required_by, 303);
    assert!(!info.in_list);

    assert_eq!(info.requirements.len(), 1);
    let ussep = &info.requirements[0];
    assert_eq!((ussep.mod_id, ussep.depth, ussep.needed_by), (Some(266), 1, 272));
    assert_eq!(ussep.version.as_deref(), Some("4.3.9c"));
    assert_eq!(ussep.url, "https://www.nexusmods.com/skyrimspecialedition/mods/266");
    let dlc: Vec<&str> = info.dlc_requirements.iter().map(|d| d.name.as_str()).collect();
    assert_eq!(dlc, ["Saints & Seducers", "Survival Mode"]);
    assert!(info.dlc_requirements.iter().all(|d| d.needed_by == 266));

    assert!(has_flag(&info.flags, Level::Warn, "newer game (\"1.7.99\")"));
    assert!(has_flag(&info.flags, Level::Info, "Saints & Seducers, Survival Mode"));

    assert_eq!(info.main_files.len(), 1);
    let main = &info.main_files[0];
    assert!(main.primary && !main.before_ae());
    assert!(has_flag(&main.flags, Level::Info, "Plugins: Alternate Start - Live Another Life.esp."));
    assert!(has_flag(&main.flags, Level::Info, "2 BSA archive(s)"));

    // 175927 is newer by a few seconds, but 175926 has the main file's name.
    let pre_ae = info.newest_pre_ae_file.as_ref().unwrap();
    assert_eq!((pre_ae.file_id, pre_ae.version.as_str()), (175926, "4.1.4"));
    assert!(has_flag(&pre_ae.flags, Level::Info, "Archived"));
    assert!(has_flag(&pre_ae.flags, Level::Info, "before Skyrim 1.6"));

    // One mod lookup, one per requirement level, the file list, one contents page.
    assert_eq!(t.calls.borrow().len(), 4);
}

#[test]
fn info_marks_mods_the_list_already_has() {
    let mut world = World::default();
    world.mods.push(mod_node(32444, "Address Library for SKSE Plugins", vec![]));
    world.files.insert(32444, json!([file(1, "All in one", "13", "MAIN", 1_700_000_000)]));
    let t = fake(|q, v| world.answer(q, v));
    let list = crate::manifest::bundled().unwrap();
    let info = info(&t, 32444, Some(&list)).unwrap();
    assert!(info.in_list);
    assert!(has_flag(&info.flags, Level::Info, "already has this mod"));
    assert!(has_flag(&info.main_files[0].flags, Level::Info, "no content list"));
    assert!(!has_flag(&info.flags, Level::Warn, "VR"));
}

#[test]
fn info_warns_about_vr_mods() {
    let mut patch = mod_node(18631, "VR Body - Vigilant Patch", vec![]);
    patch["category"] = json!("VR");
    let mut world = World { mods: vec![patch], ..World::default() };
    world.files.insert(18631, json!([file(60103, "VR Body - Vigilant Patch", "1", "MAIN", 1_531_612_800)]));
    let t = fake(|q, v| world.answer(q, v));
    let info = info(&t, 18631, None).unwrap();
    assert!(has_flag(&info.flags, Level::Warn, "Skyrim VR"));
}

#[test]
fn requirements_handle_cycles_outside_links_other_games_and_missing_mods() {
    let mut root = mod_node(
        100,
        "Root Mod",
        vec![
            requirement(200, "Middle"),
            json!({
        "modId": "0", "modName": "Outside Tool", "notes": "Get the 1.5.97 build", "url": "https://example.com/tool",
        "externalRequirement": true, "gameId": "1704" }),
        ],
    );
    root["description"] = json!("For Skyrim 1.6.1170 and later.");
    let mut middle = mod_node(200, "Middle", vec![requirement(300, "Leaf"), requirement(100, "Root Mod")]);
    middle["status"] = json!("hidden");
    let mut oldrim = requirement(400, "Oldrim Resource");
    oldrim["gameId"] = json!("110");
    let leaf = mod_node(300, "Leaf", vec![oldrim, requirement(500, "Gone")]);
    let world = World {
        mods: vec![root, middle, leaf],
        files: HashMap::from([(100, json!([file(10, "Root Mod", "2.0", "MAIN", 1_750_000_000)]))]),
        contents: HashMap::from([(
            10,
            vec![entry("fomod/ModuleConfig.xml"), entry("Data/SKSE/Plugins/RootMod.dll"), entry("Data/RootMod.esp")],
        )]),
    };
    let t = fake(|q, v| world.answer(q, v));
    let info = info(&t, 100, None).unwrap();

    let found: Vec<(Option<u64>, &str, u32)> =
        info.requirements.iter().map(|r| (r.mod_id, r.name.as_str(), r.depth)).collect();
    assert_eq!(
        found,
        [
            (Some(200), "Middle", 1),
            (None, "Outside Tool", 1),
            (Some(300), "Leaf", 2),
            (Some(400), "Oldrim Resource", 3),
            (Some(500), "Gone", 3),
        ]
    );
    let outside = &info.requirements[1];
    assert!(outside.external);
    assert_eq!(outside.url, "https://example.com/tool");
    assert_eq!(outside.notes, "Get the 1.5.97 build");
    assert_eq!(info.requirements[3].url, "", "no link is made up for another game's mod");

    assert!(has_flag(&info.flags, Level::Warn, "newer game (\"1.6.1170\")"));
    assert!(has_flag(&info.flags, Level::Info, "Outside Tool from outside Nexus"));
    assert!(has_flag(&info.flags, Level::Warn, "Requirement Middle has status 'hidden'"));
    assert!(has_flag(&info.flags, Level::Warn, "Oldrim Resource, which is a mod for another game"));
    assert!(has_flag(&info.flags, Level::Warn, "Requirement Gone (500) wasn't found"));

    let main = &info.main_files[0];
    assert!(has_flag(&main.flags, Level::Warn, "FOMOD installer"));
    assert!(has_flag(&main.flags, Level::Warn, "SKSE plugin (RootMod.dll) in a file uploaded after Skyrim 1.6"));
    assert!(info.newest_pre_ae_file.is_none(), "there is no file from before 1.6");
}

#[test]
fn requirements_stop_at_the_depth_limit() {
    let depth = MAX_REQUIREMENT_DEPTH as u64 + 2;
    let mut world = World::default();
    for id in 1..=depth {
        let requirements = if id < depth { vec![requirement(id + 1, &format!("Mod {}", id + 1))] } else { vec![] };
        world.mods.push(mod_node(id, &format!("Mod {id}"), requirements));
    }
    world.files.insert(1, json!([file(1, "Mod 1", "1.0", "MAIN", 1_600_000_000)]));
    let t = fake(|q, v| world.answer(q, v));
    let info = info(&t, 1, None).unwrap();
    assert_eq!(info.requirements.len(), MAX_REQUIREMENT_DEPTH as usize);
    assert_eq!(info.requirements.last().unwrap().depth, MAX_REQUIREMENT_DEPTH);
    assert!(has_flag(&info.flags, Level::Warn, "Stopped following requirements"));
}

#[test]
fn unknown_mods_are_clear_errors() {
    let world = World::default();
    let t = fake(|q, v| world.answer(q, v));
    assert!(info(&t, 999, None).unwrap_err().to_string().contains("no Skyrim Special Edition mod 999"));
    assert!(files(&t, 999).unwrap_err().to_string().contains("no files for mod 999"));
    assert!(describe(&t, 999, false).is_err());
}

#[test]
fn files_come_newest_first_with_flags() {
    let mut rar = file(4, "Rar Pack", "2.0", "OPTIONAL", 1_700_000_000);
    rar["detectedFileExtension"] = json!(".RAR");
    rar["description"] = json!("Supports 1.5.97 and 1.6.1170<br />Needs [url=https://example.com]this[/url].");
    let mut old = file(1, "Old", "0.9", "REMOVED", 1_500_000_000);
    old["sizeInBytes"] = Value::Null;
    old["size"] = json!(2);
    let mut ae_only = file(3, "AE build", "1.1", "MAIN", 1_650_000_000);
    ae_only["description"] = json!("Built for the Anniversary Edition.");
    let world = World {
        files: HashMap::from([(7, json!([old, file(2, "SE build", "1.0", "ARCHIVED", 1_600_000_000), ae_only, rar]))]),
        ..World::default()
    };
    let t = fake(|q, v| world.answer(q, v));
    let files = files(&t, 7).unwrap();
    let ids: Vec<u64> = files.iter().map(|f| f.file_id).collect();
    assert_eq!(ids, [4, 3, 2, 1]);

    let rar = &files[0];
    assert_eq!(rar.archive_type.as_deref(), Some("rar"));
    assert_eq!(rar.description, "Supports 1.5.97 and 1.6.1170\nNeeds this (https://example.com).");
    assert!(has_flag(&rar.flags, Level::Warn, "RAR archive"));
    assert!(has_flag(&rar.flags, Level::Info, "mentions both 1.5.97 and a newer game"));
    assert!(has_flag(&files[1].flags, Level::Warn, "newer game (\"anniversary edition\") and not 1.5.97"));
    assert!(has_flag(&files[2].flags, Level::Info, "Archived"));
    assert!(has_flag(&files[2].flags, Level::Info, "before Skyrim 1.6"));
    assert_eq!(files[3].size, 2048, "size in KB is the fallback");
    assert!(!files[3].size_exact);
    assert!(files[0].size_exact);
    assert!(has_flag(&files[3].flags, Level::Warn, "Removed"));
    assert_eq!(files[3].page_url, "https://www.nexusmods.com/skyrimspecialedition/mods/7?tab=files&file_id=1");
}

#[test]
fn preview_reads_every_page_of_contents() {
    let paths: Vec<String> = (0..1200).map(|i| format!("textures/pack/{i:04}.dds")).collect();
    let world = World {
        files: HashMap::from([(8, json!([file(80, "Pack", "1.0", "MAIN", 1_700_000_000)]))]),
        contents: HashMap::from([(80, paths.iter().map(|p| entry(p)).collect())]),
        ..World::default()
    };
    let t = fake(|q, v| world.answer(q, v));
    let preview = preview(&t, 8, 80).unwrap();
    assert_eq!(preview.total, 1200);
    assert_eq!(preview.entries.len(), 1200);
    assert_eq!(preview.entries[0].path, "textures/pack/0000.dds");
    assert!(!has_flag(&preview.file.flags, Level::Info, "Only the first"));
    // The file list, then three pages of contents.
    assert_eq!(t.calls.borrow().len(), 4);
    assert!(preview_err(&t, 8, 81).contains("has no file 81"));
}

fn preview_err(t: &dyn Transport, mod_id: u64, file_id: u64) -> String {
    preview(t, mod_id, file_id).unwrap_err().to_string()
}

#[test]
fn contents_flags_spot_installers_plugins_and_game_folder_files() {
    let archive = entries(&[
        "00 Core/Data/MyMod.esp",
        "00 Core/Data/MyMod.bsa",
        "01 Optional/Data/MyMod - Patch.esp",
        "00 Core/Data/SKSE/Plugins/MyMod.dll",
        "00 Core/Data/SKSE/Plugins/MyMod.ini",
        "Root/d3dx9_42.dll",
        "Mod Name/fomod/ModuleConfig.xml",
    ]);
    let after = contents_flags(&archive, 7, false);
    assert!(has_flag(&after, Level::Warn, "FOMOD installer"));
    assert!(has_flag(&after, Level::Warn, "SKSE plugin (MyMod.dll) in a file uploaded after"));
    assert!(has_flag(&after, Level::Info, "outside SKSE/Plugins (d3dx9_42.dll)"));
    assert!(has_flag(&after, Level::Info, "Plugins: MyMod.esp, MyMod - Patch.esp."));
    assert!(has_flag(&after, Level::Info, "1 BSA archive(s)"));
    assert!(has_flag(&after, Level::Info, "Numbered folders"));

    let before = contents_flags(&archive, 7, true);
    assert!(has_flag(&before, Level::Info, "SKSE plugin (MyMod.dll), uploaded before Skyrim 1.6"));

    let plain = contents_flags(&entries(&["MyMod.esp", "textures/a.dds"]), 2, false);
    assert_eq!(plain, [info_flag("Plugins: MyMod.esp.")]);
    assert!(has_flag(&contents_flags(&entries(&["a.esp"]), 900, false), Level::Info, "first 1 of 900"));
    assert!(has_flag(&contents_flags(&[], 0, false), Level::Info, "no content list"));
}

#[test]
fn version_markers_tell_game_versions_from_mod_versions() {
    let m = markers("Skyrim Special Edition 1.7.99 or greater.");
    assert_eq!(m, Markers { se_1597: None, newer: Some("1.7.99".into()) });
    let m = markers("Supports 1.5.97 and 1.6.1170");
    assert_eq!((m.se_1597.as_deref(), m.newer.as_deref()), (Some("1.5.97"), Some("1.6.1170")));
    assert_eq!(markers("Runtime 1.5.97.0.8 only").se_1597.as_deref(), Some("1.5.97"));
    assert_eq!(markers("Requires SKSE for 1.6.640").newer.as_deref(), Some("1.6.640"));
    assert_eq!(markers("Works on 1.6.x").newer.as_deref(), Some("1.6.x"));
    assert_eq!(markers("Game 1.6+ only").newer.as_deref(), Some("1.6+"));
    assert_eq!(markers("Works on SE and AE.").newer.as_deref(), Some("AE"));
    assert_eq!(
        markers("You must be using the latest release of the game.").newer.as_deref(),
        Some("latest release of the game")
    );
    assert_eq!(markers("The pre-AE build"), Markers { se_1597: Some("pre-ae".into()), newer: None });
    // A mod's own versions.
    assert_eq!(markers("v1.6.2 fixes a typo. Version 1.7.3 adds a spell. 11.6.400"), Markers::default());
    assert_eq!(markers("Changelog 1.6.2: typo"), Markers::default());
    assert_eq!(markers("Maestro, aerial view"), Markers::default());
}

#[test]
fn plain_text_turns_nexus_bbcode_into_readable_text() {
    let source = "[center][size=5][b]My Mod[/b][/size][/center]<br />\
                  [img]https://example.com/banner.png[/img]Read [url=https://example.com/faq]the FAQ[/url] or \
                  [url]https://example.com/docs[/url].<br /><br /><br /><br />\
                  [list][*]First &amp; best[*]Second &#39;one&#39;[/list]\
                  [line]Video: [youtube]abc123[/youtube]<br />Works with [SE] and [Mod X].&nbsp;\
                  [URL=https://example.com/same]https://example.com/same[/URL] [color=red]red[/color]";
    let text = plain_text(source);
    assert_eq!(
        text,
        "My Mod\n\nRead the FAQ (https://example.com/faq) or https://example.com/docs.\n\n- First & best\n- Second \
         'one'\n\n----\nVideo: (video: https://www.youtube.com/watch?v=abc123)\nWorks with [SE] and [Mod X]. \
         https://example.com/same red"
    );
    assert_eq!(plain_text("A & B &unknown; &#x41;"), "A & B &unknown; A");
    assert_eq!(plain_text("[url=https://x.test][/url]"), "https://x.test");
}

#[test]
fn describe_gives_plain_text_or_the_raw_bbcode() {
    let mut node = mod_node(5, "Some Mod", vec![]);
    node["description"] = json!("[b]Bold[/b]<br />Line");
    let world = World { mods: vec![node], ..World::default() };
    let t = fake(|q, v| world.answer(q, v));
    let plain = describe(&t, 5, false).unwrap();
    assert_eq!(plain.text, "Bold\nLine");
    assert_eq!(plain.name, "Some Mod");
    assert_eq!(describe(&t, 5, true).unwrap().text, "[b]Bold[/b]<br />Line");
}

// --- Get ---------------------------------------------------------------------------------

/// A downloader that writes `bytes` and answers MD5 searches with `md5_hits`.
struct FakeDownloader {
    bytes: Vec<u8>,
    md5_hits: Vec<(u64, u64)>,
    downloads: RefCell<u32>,
}

impl Downloader for FakeDownloader {
    fn download(&self, _ctx: &StepContext, _mod_id: u64, _file_id: u64, dest: &Path, _size: Option<u64>) -> Result<()> {
        *self.downloads.borrow_mut() += 1;
        std::fs::write(dest, &self.bytes).unwrap();
        Ok(())
    }

    fn files_with_md5(&self, md5: &str) -> Result<Vec<(u64, u64)>> {
        assert_eq!(md5.len(), 32);
        Ok(self.md5_hits.clone())
    }
}

fn downloader(bytes: &[u8], md5_hits: Vec<(u64, u64)>) -> FakeDownloader {
    FakeDownloader { bytes: bytes.to_vec(), md5_hits, downloads: RefCell::new(0) }
}

const ARCHIVE: &[u8] = b"hello";
const ARCHIVE_MD5: &str = "5d41402abc4b2a76b9719d911017c592";
const ARCHIVE_NAME: &str = "Some Mod-7-2-0-1700000000.7z";

/// A workspace with MO2, and mod 7 with a main file (70) of 5 bytes and a removed one (71).
fn get_world() -> (tempfile::TempDir, Layout, World) {
    let dir = tempfile::tempdir().unwrap();
    let layout = Layout::new(dir.path());
    std::fs::create_dir_all(layout.mo2()).unwrap();
    std::fs::write(layout.mo2_exe(), b"").unwrap();
    let mut main = file(70, "Main, with a comma", "2.0", "MAIN", 1_700_000_000);
    main["sizeInBytes"] = json!("5");
    main["uri"] = json!(ARCHIVE_NAME);
    let world = World {
        mods: vec![mod_node(7, "Some Mod", vec![])],
        files: HashMap::from([(7, json!([main, file(71, "Old", "1.0", "REMOVED", 1_600_000_000)]))]),
        ..World::default()
    };
    (dir, layout, world)
}

fn ctx() -> StepContext {
    StepContext::detached(crate::events::StepId::Modlist)
}

#[test]
fn get_downloads_into_mo2_checks_the_md5_and_writes_the_meta() {
    let (_dir, layout, world) = get_world();
    let t = fake(|q, v| world.answer(q, v));
    let plan = plan_get(&t, &layout, 7, 70).unwrap();
    assert_eq!(plan.destination, layout.mo2().join("downloads").join(ARCHIVE_NAME));
    assert_eq!(plan.mod_name, "Some Mod");
    assert!(!plan.downloaded);

    let d = downloader(ARCHIVE, vec![(7, 70)]);
    let got = get(&ctx(), &t, &d, &layout, 7, 70, 5).unwrap();
    assert_eq!(got.md5, ARCHIVE_MD5);
    assert_eq!(got.blake3, blake3::hash(ARCHIVE).to_hex().to_string());
    assert!(got.verified);
    assert!(has_flag(&got.flags, Level::Info, "the one on Nexus"));
    let meta = std::fs::read_to_string(layout.mo2().join("downloads").join(format!("{ARCHIVE_NAME}.meta"))).unwrap();
    assert!(meta.contains("modID=7\r\nfileID=70\r\n"), "{meta}");
    assert!(meta.contains("name=\"Main, with a comma\""), "{meta}");
    assert!(meta.contains("modName=\"Some Mod\""), "{meta}");

    // A second run checks the archive that is already there.
    let again = get(&ctx(), &t, &d, &layout, 7, 70, 5).unwrap();
    assert!(again.plan.downloaded);
    assert!(again.verified);
    assert_eq!(again.bytes, 5);
    assert_eq!(*d.downloads.borrow(), 1);
}

#[test]
fn get_needs_the_size_the_owner_said_yes_to() {
    let (_dir, layout, world) = get_world();
    let t = fake(|q, v| world.answer(q, v));
    let d = downloader(ARCHIVE, vec![(7, 70)]);
    let err = get(&ctx(), &t, &d, &layout, 7, 70, 4).unwrap_err().to_string();
    assert!(err.contains("not the 4 bytes"), "{err}");
    assert_eq!(*d.downloads.borrow(), 0);
    assert!(!layout.mo2().join("downloads").join(ARCHIVE_NAME).exists());
}

#[test]
fn get_flags_archives_nexus_doesnt_know_and_drops_short_ones() {
    let (_dir, layout, world) = get_world();
    let t = fake(|q, v| world.answer(q, v));
    let got = get(&ctx(), &t, &downloader(ARCHIVE, vec![]), &layout, 7, 70, 5).unwrap();
    assert!(!got.verified);
    assert!(has_flag(&got.flags, Level::Warn, "may be damaged"));
    let other = get(&ctx(), &t, &downloader(ARCHIVE, vec![(7, 69)]), &layout, 7, 70, 5).unwrap();
    assert!(has_flag(&other.flags, Level::Warn, "mod 7 file 69, not for file 70"));

    std::fs::remove_file(&got.plan.destination).unwrap();
    let err = get(&ctx(), &t, &downloader(b"hell", vec![]), &layout, 7, 70, 5).unwrap_err().to_string();
    assert!(err.contains("downloaded 4 bytes"), "{err}");
    assert!(!got.plan.destination.exists());
}

#[test]
fn get_refuses_removed_files_and_a_workspace_without_mo2() {
    let (_dir, layout, world) = get_world();
    let t = fake(|q, v| world.answer(q, v));
    let err = plan_get(&t, &layout, 7, 71).unwrap_err().to_string();
    assert!(err.contains("removed file 71"), "{err}");
    assert!(plan_get(&t, &layout, 7, 72).unwrap_err().to_string().contains("has no file 72"));
    let empty = tempfile::tempdir().unwrap();
    let err = plan_get(&t, &Layout::new(empty.path()), 7, 70).unwrap_err().to_string();
    assert!(err.contains("isn't set up"), "{err}");
}

#[test]
fn archive_names_are_safe_windows_file_names() {
    let mut f = parse_file(1, &file(2, "X", "1", "MAIN", 0)).unwrap();
    f.file_name = r"..\evil/Mod: Part 1?.7z".into();
    assert_eq!(archive_name(1, &f), "Mod_ Part 1_.7z");
    f.file_name = "...".into();
    f.archive_type = Some("zip".into());
    assert_eq!(archive_name(1, &f), "X-1-1-2.zip");
    // Since mid-2026 Nexus gives a storage path, not a name.
    f.file_name = "1f/61/76/1f617678-aa91-49ad-b4a3-ef8f12f92e99".into();
    f.archive_type = None;
    f.name = "Engine: Fixes".into();
    f.version = "7.0.20".into();
    assert_eq!(archive_name(1, &f), "Engine_ Fixes-1-7-0-20-2.7z");
    f.name = String::new();
    f.version = String::new();
    assert_eq!(archive_name(1, &f), "1-2.7z");
}

/// A 7z archive start, padded to `len` bytes.
fn seven_zip(len: usize) -> Vec<u8> {
    let mut bytes = vec![0x37, 0x7A, 0xBC, 0xAF, 0x27, 0x1C];
    bytes.resize(len, 0);
    bytes
}

/// Mod 7 with file 72, uploaded with a storage path for a name and `size_kb` as its only size.
fn storage_world(size_kb: Value) -> (tempfile::TempDir, Layout, World) {
    let (dir, layout, mut world) = get_world();
    let mut new = file(72, "New Build", "3.1", "MAIN", 1_780_000_000);
    new["sizeInBytes"] = Value::Null;
    new["size"] = size_kb;
    new["uri"] = json!("1f/61/76/1f617678-aa91-49ad-b4a3-ef8f12f92e99");
    world.files.insert(7, json!([new]));
    (dir, layout, world)
}

#[test]
fn get_names_new_nexus_uploads_and_trusts_the_md5_for_kb_sizes() {
    let (_dir, layout, world) = storage_world(json!(2));
    let t = fake(|q, v| world.answer(q, v));
    let downloads = layout.mo2().join("downloads");
    let plan = plan_get(&t, &layout, 7, 72).unwrap();
    assert_eq!(plan.destination, downloads.join("New Build-7-3-1-72.7z"));
    assert!(!plan.file.size_exact);

    // 300 bytes more than the KB figure: fine, the MD5 decides.
    let got = get(&ctx(), &t, &downloader(&seven_zip(2348), vec![(7, 72)]), &layout, 7, 72, 2048).unwrap();
    assert!(got.verified);
    assert_eq!(got.bytes, 2348);
    assert!(downloads.join("New Build-7-3-1-72.7z.meta").is_file());
    assert!(plan_get(&t, &layout, 7, 72).unwrap().downloaded);

    // Without an MD5 match there is no proof: the archive goes.
    std::fs::remove_file(&got.plan.destination).unwrap();
    let err = get(&ctx(), &t, &downloader(&seven_zip(2348), vec![]), &layout, 7, 72, 2048).unwrap_err().to_string();
    assert!(err.contains("the MD5 is the only check"), "{err}");
    assert!(!got.plan.destination.exists());
}

#[test]
fn get_renames_an_archive_to_its_real_type_and_finds_it_again() {
    let (_dir, layout, world) = storage_world(json!(1));
    let t = fake(|q, v| world.answer(q, v));
    let mut zip = vec![0x50, 0x4B, 0x03, 0x04];
    zip.resize(1000, 0);
    let got = get(&ctx(), &t, &downloader(&zip, vec![(7, 72)]), &layout, 7, 72, 1024).unwrap();
    let downloads = layout.mo2().join("downloads");
    assert_eq!(got.plan.destination, downloads.join("New Build-7-3-1-72.zip"));
    assert!(!downloads.join("New Build-7-3-1-72.7z").exists());
    assert!(downloads.join("New Build-7-3-1-72.zip.meta").is_file());
    let again = plan_get(&t, &layout, 7, 72).unwrap();
    assert_eq!(again.destination, got.plan.destination);
    assert!(again.downloaded);
}

#[test]
fn get_downloads_files_nexus_lists_no_size_for() {
    let (_dir, layout, world) = storage_world(Value::Null);
    let t = fake(|q, v| world.answer(q, v));
    let plan = plan_get(&t, &layout, 7, 72).unwrap();
    assert_eq!(plan.file.size, 0);
    assert!(plan.file.size_label().starts_with("unknown"));
    assert!(has_flag(&plan.file.flags, Level::Info, "no size"));
    let got = get(&ctx(), &t, &downloader(&seven_zip(64), vec![(7, 72)]), &layout, 7, 72, 0).unwrap();
    assert!(got.verified);
    assert_eq!(got.bytes, 64);
}
