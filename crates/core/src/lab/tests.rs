//! The lab against a temp workspace and a made-up Nexus. Sorting runs `sovngarde-loot`, so
//! only the load order it writes is tested here.

use serde_json::{Value, json};

use super::*;
use crate::events::StepId;
use crate::plugin::tests::plugin_bytes;

const ARCHIVE: &str = "Lab Mod-9-1-0.zip";

/// Answers `plan_get`'s two queries for mod 9, file 90 of `size` bytes.
struct Nexus9 {
    size: u64,
}

impl Transport for Nexus9 {
    fn data(&self, query: &str, _vars: Value) -> Result<Value> {
        Ok(if query.contains("legacyModsByDomain") {
            json!({ "legacyModsByDomain": { "nodes": [{ "modId": 9, "name": "Lab Mod" }] } })
        } else {
            json!({ "modFiles": [{
                "fileId": 90, "name": "Lab Mod", "version": "1.0", "category": "MAIN",
                "sizeInBytes": self.size.to_string(), "size": 1, "date": 1_600_000_000, "primary": 1,
                "description": "", "detectedFileExtension": "zip", "uri": ARCHIVE
            }] })
        })
    }
}

/// A workspace with MO2, a Default profile, a Stock Game with Skyrim.esm, and the archive of
/// mod 9 in MO2's downloads: a plugin needing Skyrim.esm and Missing.esm, a BSA and an INI.
fn world() -> (tempfile::TempDir, Layout, Nexus9) {
    let dir = tempfile::tempdir().unwrap();
    let layout = Layout::new(dir.path());
    let default = layout.profile();
    std::fs::create_dir_all(default.join("saves")).unwrap();
    std::fs::write(layout.mo2_exe(), b"").unwrap();
    std::fs::write(default.join("modlist.txt"), "# header\r\n+SkyUI\r\n*DLC: Dawnguard\r\n").unwrap();
    std::fs::write(default.join("plugins.txt"), "# header\r\n*SkyUI_SE.esp\r\n").unwrap();
    std::fs::write(default.join("saves").join("save1.ess"), b"save").unwrap();
    std::fs::write(layout.mo2_ini(), "[General]\r\nselected_profile=@ByteArray(Default)\r\n").unwrap();
    let data = layout.stock_game().join("Data");
    std::fs::create_dir_all(&data).unwrap();
    std::fs::write(data.join("Skyrim.esm"), plugin_bytes(1, 1.7, &[])).unwrap();

    let downloads = layout.mo2().join("downloads");
    std::fs::create_dir_all(&downloads).unwrap();
    let archive = downloads.join(ARCHIVE);
    let mut zip = zip::ZipWriter::new(std::fs::File::create(&archive).unwrap());
    let files: [(&str, Vec<u8>); 4] = [
        ("Lab Mod.esp", plugin_bytes(0x200, 1.71, &["Skyrim.esm", "Missing.esm"])),
        ("Lab Mod.bsa", b"BSA".to_vec()),
        ("Lab Mod.ini", b"[General]".to_vec()),
        ("readme.txt", b"hi".to_vec()),
    ];
    for (name, bytes) in files {
        zip.start_file(name, zip::write::SimpleFileOptions::default()).unwrap();
        zip.write_all(&bytes).unwrap();
    }
    zip.finish().unwrap();
    std::fs::write(downloads.join(format!("{ARCHIVE}.meta")), "[General]\r\ninstalled=false\r\nremoved=false\r\n")
        .unwrap();
    let size = std::fs::metadata(&archive).unwrap().len();
    (dir, layout, Nexus9 { size })
}

fn ctx() -> StepContext {
    StepContext::detached(StepId::Modlist)
}

/// `curate install 9 90`, nothing hidden.
fn install9(
    nexus: &Nexus9,
    layout: &Layout,
    name: Option<&str>,
    choices: Option<&[FomodChoice]>,
) -> Result<LabInstall> {
    install(&ctx(), nexus, layout, LabSource::Nexus { mod_id: 9, file_id: 90 }, name, choices, &[])
}

fn has_flag(flags: &[Flag], needle: &str) -> bool {
    flags.iter().any(|f| f.message.contains(needle))
}

#[test]
fn install_puts_the_mod_on_top_of_curation_and_checks_its_plugins() {
    let (_dir, layout, nexus) = world();
    assert_eq!(candidate(&layout), None, "no Curation profile, no release candidate");
    let got = install9(&nexus, &layout, None, None).unwrap();
    assert!(got.profile_created);
    assert_eq!(got.folder, "Lab Mod");
    assert_eq!(got.archives, ["Lab Mod.bsa"]);
    assert_eq!(got.inis, ["Lab Mod.ini"]);
    assert_eq!(got.plugins.len(), 1);
    assert!(got.plugins[0].header.light);
    assert_eq!(got.plugins[0].missing_masters, ["Missing.esm"]);
    assert!(has_flag(&got.flags, "needs the master Missing.esm"));
    assert!(has_flag(&got.flags, "1.71 header"));
    assert!(has_flag(&got.flags, "never extract them"));
    assert!(has_flag(&got.flags, "curate sort"));

    let lab = profile(&layout);
    let modlist = std::fs::read_to_string(lab.join("modlist.txt")).unwrap();
    assert!(modlist.starts_with("# header\r\n+Lab Mod\r\n+SkyUI\r\n"), "{modlist}");
    let plugins = std::fs::read_to_string(lab.join("plugins.txt")).unwrap();
    assert!(plugins.ends_with("*SkyUI_SE.esp\r\n*Lab Mod.esp\r\n"), "{plugins}");
    assert!(std::fs::read_to_string(lab.join("loadorder.txt")).unwrap().contains("Lab Mod.esp"));
    assert!(!lab.join("saves").join("save1.ess").exists(), "saves stay in Default");
    let default_plugins = std::fs::read_to_string(layout.profile().join("plugins.txt")).unwrap();
    assert!(!default_plugins.contains("Lab Mod"), "Default is untouched");

    let mod_dir = layout.mo2_mods().join("Lab Mod");
    let meta = std::fs::read_to_string(mod_dir.join("meta.ini")).unwrap();
    assert!(meta.contains("modid=9\r\n") && meta.contains("1\\fileid=90\r\n"), "{meta}");
    assert!(meta.contains("installationFile=Lab Mod-9-1-0.zip\r\n"), "{meta}");
    let download_meta =
        std::fs::read_to_string(layout.mo2().join("downloads").join(format!("{ARCHIVE}.meta"))).unwrap();
    assert!(download_meta.contains("installed=true"), "{download_meta}");
    let ini = std::fs::read_to_string(layout.mo2_ini()).unwrap();
    assert!(ini.contains("selected_profile=@ByteArray(Default)"), "MO2 keeps opening the list: {ini}");
    assert_eq!(candidate(&layout), Some(Candidate { trial: vec!["Lab Mod".into()] }));

    // Installing again replaces the lab's own folder and keeps one line per mod and plugin.
    let again = install9(&nexus, &layout, None, None).unwrap();
    assert!(!again.profile_created);
    let modlist = std::fs::read_to_string(lab.join("modlist.txt")).unwrap();
    assert_eq!(modlist.matches("Lab Mod").count(), 1, "{modlist}");
    let plugins = std::fs::read_to_string(lab.join("plugins.txt")).unwrap();
    assert_eq!(plugins.matches("Lab Mod.esp").count(), 1, "{plugins}");
}

#[test]
fn install_refuses_folders_it_didnt_make_and_files_not_downloaded() {
    let (_dir, layout, nexus) = world();
    std::fs::create_dir_all(layout.mo2_mods().join("Lab Mod")).unwrap();
    let err = install9(&nexus, &layout, None, None).unwrap_err().to_string();
    assert!(err.contains("didn't make"), "{err}");
    // Another name works.
    let got = install9(&nexus, &layout, Some("Lab Mod (trial)"), None).unwrap();
    assert_eq!(got.folder, "Lab Mod (trial)");
    assert!(install9(&nexus, &layout, Some("bad:name"), None).unwrap_err().to_string().contains("folder name"));

    std::fs::remove_file(layout.mo2().join("downloads").join(ARCHIVE)).unwrap();
    let err = install9(&nexus, &layout, Some("Lab Mod (trial)"), None).unwrap_err().to_string();
    assert!(err.contains("curate get 9 90"), "{err}");
}

/// Mod 9's archive replaced by one with a FOMOD installer: a required plugin, and one SKSE plugin per game
/// version. Its `.meta` names the Nexus ids, as `curate get` writes it.
fn fomod_world() -> (tempfile::TempDir, Layout, Nexus9) {
    let (dir, layout, _) = world();
    let downloads = layout.mo2().join("downloads");
    let archive = downloads.join(ARCHIVE);
    let mut zip = zip::ZipWriter::new(std::fs::File::create(&archive).unwrap());
    let config = r#"<config><moduleName>Lab Mod</moduleName>
      <requiredInstallFiles><folder source="Core" destination=""/></requiredInstallFiles>
      <installSteps order="Explicit"><installStep name="Main"><optionalFileGroups>
        <group name="Version" type="SelectExactlyOne"><plugins order="Explicit">
          <plugin name="SE 1.5.97"><description>Old runtime.</description>
            <files><folder source="SE" destination=""/></files>
            <typeDescriptor><dependencyType><defaultType name="Optional"/><patterns>
              <pattern><dependencies><gameDependency version="1.6.1170"/></dependencies><type name="Optional"/></pattern>
              <pattern><dependencies><gameDependency version="1.5.97"/></dependencies><type name="Recommended"/></pattern>
            </patterns></dependencyType></typeDescriptor></plugin>
          <plugin name="AE 1.6.1170"><description/><files><folder source="AE" destination=""/></files></plugin>
        </plugins></group>
      </optionalFileGroups></installStep></installSteps></config>"#;
    let files: [(&str, Vec<u8>); 4] = [
        ("Lab Mod/fomod/ModuleConfig.xml", config.as_bytes().to_vec()),
        ("Lab Mod/Core/Lab Mod.esp", plugin_bytes(0x200, 1.71, &["Skyrim.esm"])),
        ("Lab Mod/SE/SKSE/Plugins/lab.dll", b"se".to_vec()),
        ("Lab Mod/AE/SKSE/Plugins/lab.dll", b"ae".to_vec()),
    ];
    for (name, bytes) in files {
        zip.start_file(name, zip::write::SimpleFileOptions::default()).unwrap();
        zip.write_all(&bytes).unwrap();
    }
    zip.finish().unwrap();
    std::fs::write(
        downloads.join(format!("{ARCHIVE}.meta")),
        "[General]\r\nmodID=9\r\nfileID=90\r\ninstalled=false\r\n",
    )
    .unwrap();
    let size = std::fs::metadata(&archive).unwrap().len();
    (dir, layout, Nexus9 { size })
}

#[test]
fn fomod_lists_options_and_install_runs_the_recorded_choices() {
    let (_dir, layout, nexus) = fomod_world();

    // Without choices: the options, with their type for this game, and what still needs a choice.
    let preview = fomod(&layout, 9, 90, &[]).unwrap();
    assert_eq!(preview.archive, ARCHIVE);
    let group = &preview.installer.steps[0].groups[0];
    assert!(group.needs_choice && !group.answered);
    assert_eq!(group.options[0].kind, fomod::OptionType::Recommended);
    assert_eq!(preview.installer.problems.len(), 1);
    assert!(preview.installed.is_empty());
    assert!(!layout.downloads().join("_extract").join("fomod-9-90").exists(), "the extraction is cleaned up");

    // A plain install refuses it and says how to go on.
    let err = install9(&nexus, &layout, None, None).unwrap_err().to_string();
    assert!(err.contains("FOMOD installer") && err.contains("curate fomod"), "{err}");

    let choices = [FomodChoice { step: "Main".into(), group: "Version".into(), select: vec!["SE 1.5.97".into()] }];
    let preview = fomod(&layout, 9, 90, &choices).unwrap();
    assert!(preview.installer.problems.is_empty(), "{:?}", preview.installer.problems);
    assert_eq!(preview.installed, ["Lab Mod.esp", "SKSE/Plugins/lab.dll"]);

    let got = install9(&nexus, &layout, None, Some(&choices)).unwrap();
    assert_eq!(got.choices, choices);
    assert_eq!(got.files, 2);
    assert_eq!(got.plugins.len(), 1);
    let mod_dir = layout.mo2_mods().join("Lab Mod");
    assert_eq!(std::fs::read(mod_dir.join("SKSE/Plugins/lab.dll")).unwrap(), b"se");
    assert!(!mod_dir.join("fomod").exists() && !mod_dir.join("AE").exists());

    // Choices that don't fit stop the install with every problem.
    let wrong = [FomodChoice { step: "Main".into(), group: "Version".into(), select: vec!["SE".into()] }];
    let err = install9(&nexus, &layout, None, Some(&wrong)).unwrap_err().to_string();
    assert!(err.contains("no option 'SE'") && err.contains("'SE 1.5.97' (recommended)"), "{err}");

    std::fs::remove_file(layout.mo2().join("downloads").join(format!("{ARCHIVE}.meta"))).unwrap();
    assert!(fomod(&layout, 9, 90, &[]).unwrap_err().to_string().contains("curate get 9 90"));
}

#[test]
fn sorted_order_keeps_the_base_game_out_of_plugins_txt() {
    let dir = tempfile::tempdir().unwrap();
    let names = |l: &[&str]| l.iter().map(|s| s.to_string()).collect::<Vec<_>>();
    let primary = names(&["Skyrim.esm", "Update.esm", "ccbgssse001-fish.esm"]);
    let order = names(&["Skyrim.esm", "Update.esm", "ccbgssse001-fish.esm", "USSEP.esp", "Off.esp", "LAL.esp"]);
    let active = names(&["Skyrim.esm", "Update.esm", "ccbgssse001-fish.esm", "USSEP.esp", "LAL.esp"]);
    write_load_order(dir.path(), &primary, &order, &active).unwrap();
    let plugins = std::fs::read_to_string(dir.path().join("plugins.txt")).unwrap();
    assert_eq!(plugins, format!("{}\r\n*USSEP.esp\r\nOff.esp\r\n*LAL.esp\r\n", mo2::PROFILE_HEADER));
    let all = std::fs::read_to_string(dir.path().join("loadorder.txt")).unwrap();
    assert!(
        all.ends_with("\r\nSkyrim.esm\r\nUpdate.esm\r\nccbgssse001-fish.esm\r\nUSSEP.esp\r\nOff.esp\r\nLAL.esp\r\n")
    );
}

#[test]
fn bethesdas_dirty_plugins_are_set_apart() {
    let note = |kind: &str| LootNote { level: "warn".into(), kind: kind.into(), text: kind.into(), root_files: vec![] };
    let plugin = |name: &str, group: &str, notes: Vec<LootNote>| LootPlugin {
        name: name.into(),
        group: Some(group.into()),
        notes,
    };
    let (dirty, rest) = split_official_dirty(vec![
        plugin("Update.esm", "Main Plugins", vec![note("dirty")]),
        plugin("ccbgssse003-zombies.esl", "Creation Club", vec![note("dirty"), note("message")]),
        plugin("Some Mod.esp", "default", vec![note("dirty")]),
        plugin("SkyUI_SE.esp", "Fixes", vec![note("requirement")]),
    ]);
    assert_eq!(dirty, ["Update.esm", "ccbgssse003-zombies.esl"]);
    let names: Vec<_> = rest.iter().map(|p| p.name.as_str()).collect();
    assert_eq!(names, ["ccbgssse003-zombies.esl", "Some Mod.esp", "SkyUI_SE.esp"]);
    assert_eq!(rest[0].notes[0].kind, "message");
}

#[test]
fn data_paths_follow_mo2_priority() {
    let dir = tempfile::tempdir().unwrap();
    let layout = Layout::new(dir.path());
    let lab = profile(&layout);
    std::fs::create_dir_all(&lab).unwrap();
    for name in ["High", "Low", "Off"] {
        std::fs::create_dir_all(layout.mo2_mods().join(name)).unwrap();
    }
    std::fs::create_dir_all(layout.mo2().join("overwrite")).unwrap();
    std::fs::write(lab.join("modlist.txt"), "# header\r\n+High\r\n-Off\r\n*DLC: Dawnguard\r\n+Low\r\n").unwrap();
    let paths = data_paths(&layout, &lab);
    let names: Vec<_> = paths.iter().map(|p| p.file_name().unwrap().to_string_lossy().into_owned()).collect();
    assert_eq!(names, ["overwrite", "High", "Low"]);
}

#[test]
fn the_lab_loads_the_anniversary_plugins_as_players_do() {
    let names = |l: &[&str]| l.iter().map(|s| s.to_string()).collect::<Vec<_>>();
    let primary = names(&["Skyrim.esm", "Update.esm"]);
    let extras = names(&["ccbgssse001-fish.esm", "cckrtsse001_altar.esl", "ccvsvsse004-beafarmer.esl"]);
    // LOOT puts the masters first; the modlist step writes them by name, before the list's plugins.
    let loot = names(&[
        "Skyrim.esm",
        "Update.esm",
        "ccvsvsse004-beafarmer.esl",
        "USSEP.esp",
        "ccbgssse001-fish.esm",
        "cckrtsse001_altar.esl",
        "SkyUI_SE.esp",
    ]);
    assert_eq!(
        players_order(&loot, &primary, &extras),
        [
            "Skyrim.esm",
            "Update.esm",
            "ccbgssse001-fish.esm",
            "cckrtsse001_altar.esl",
            "ccvsvsse004-beafarmer.esl",
            "USSEP.esp",
            "SkyUI_SE.esp"
        ]
    );
}

#[test]
fn reads_the_list_rules_and_the_second_sort_from_sovngarde_loot() {
    let report: LootReport = serde_json::from_value(json!({
        "order": ["A.esp"], "active": ["A.esp"], "general": [], "plugins": [],
        "stable": false, "movedAgain": ["A.esp"],
        "userRules": [{ "plugin": "A.esp", "kind": "after", "target": "B.esp", "reason": "why", "installed": false }]
    }))
    .unwrap();
    assert!(!report.stable && report.moved_again == ["A.esp"]);
    assert_eq!((report.user_rules[0].target.as_str(), report.user_rules[0].installed), ("B.esp", false));
    // An older sovngarde-loot says nothing about them.
    let old: LootReport =
        serde_json::from_value(json!({ "order": [], "active": [], "general": [], "plugins": [] })).unwrap();
    assert!(old.stable && old.user_rules.is_empty());
}

#[test]
fn loot_metadata_branch_follows_libloot() {
    // LOOT's masterlist and prelude have a branch per libloot minor version (v0.29 for libloot 0.29.x).
    let cargo = include_str!("../../../loot/Cargo.toml");
    let version = cargo
        .lines()
        .find_map(|l| l.trim().strip_prefix("libloot = \""))
        .and_then(|v| v.split('"').next())
        .expect("crates/loot/Cargo.toml names libloot");
    let minor: Vec<&str> = version.split('.').take(2).collect();
    let branch = format!("/v{}/", minor.join("."));
    for url in [LOOT_MASTERLIST_URL, LOOT_PRELUDE_URL] {
        assert!(url.contains(&branch), "{url} doesn't follow libloot {version}: use the {branch} branch");
    }
}

#[test]
fn install_hides_files_and_takes_links_and_the_lists_own_files() {
    let (dir, layout, nexus) = world();
    let downloads = layout.mo2().join("downloads");

    // A link's file in MO2's downloads, with a readme to hide.
    let link = "https://example.com/files/Tool.zip?dl=1";
    let mut zip = zip::ZipWriter::new(std::fs::File::create(downloads.join("Tool.zip")).unwrap());
    for name in ["Tool.esp", "docs/readme.txt", "docs/other.txt"] {
        zip.start_file(name, zip::write::SimpleFileOptions::default()).unwrap();
        let bytes = if name.ends_with(".esp") { plugin_bytes(0, 1.7, &["Skyrim.esm"]) } else { b"hi".to_vec() };
        zip.write_all(&bytes).unwrap();
    }
    zip.finish().unwrap();
    let hide = vec!["docs/readme.txt".to_string()];
    let got = install(&ctx(), &nexus, &layout, LabSource::Url(link), None, None, &hide).unwrap();
    assert_eq!((got.folder.as_str(), got.mod_id, got.link.as_deref()), ("Tool", None, Some(link)));
    assert_eq!(got.hidden, 1);
    assert!(has_flag(&got.flags, "1 file(s) hidden"));
    let tool = layout.mo2_mods().join("Tool");
    assert!(tool.join("docs").join("readme.txt.mohidden").is_file());
    assert!(tool.join("docs").join("other.txt").is_file());
    assert!(std::fs::read_to_string(tool.join("meta.ini")).unwrap().contains("url=https://example.com"));
    // `curate diff` and `curate conflicts` don't see the hidden readme, as MO2 doesn't.
    let files = crate::promote::files_of(&tool);
    assert!(files.keys().any(|k| k.ends_with("other.txt")) && !files.keys().any(|k| k.contains("readme")), "{files:?}");

    // A pattern that hides nothing is an error: the archive changed.
    let none = vec!["docs/*.pdf".to_string()];
    let err = install(&ctx(), &nexus, &layout, LabSource::Url(link), None, None, &none).unwrap_err().to_string();
    assert!(err.contains("matches no file"), "{err}");
    assert!(!tool.exists(), "a failed install leaves no half-made folder");
    let err = install(&ctx(), &nexus, &layout, LabSource::Url("https://example.com/Gone.7z"), None, None, &[])
        .unwrap_err()
        .to_string();
    assert!(err.contains("curate get --url"), "{err}");

    // The list's own files: the list mod names the folder.
    let list = dir.path().join("list");
    std::fs::create_dir_all(list.join("files").join("patch")).unwrap();
    std::fs::write(list.join("files").join("patch").join("Patch.esp"), plugin_bytes(0, 1.7, &["Skyrim.esm"])).unwrap();
    let got =
        install(&ctx(), &nexus, &layout, LabSource::Bundled { list: &list, folder: "patch" }, None, None, &[]).unwrap();
    assert_eq!((got.folder.as_str(), got.bundled.as_deref(), got.files), ("patch", Some("patch"), 1));
    assert_eq!(got.plugins[0].name, "Patch.esp");
    let bundled = LabSource::Bundled { list: &list, folder: "patch" };
    let err = install(&ctx(), &nexus, &layout, bundled, None, None, &hide).unwrap_err().to_string();
    assert!(err.contains("as they are"), "{err}");
    let missing = LabSource::Bundled { list: &list, folder: "nope" };
    assert!(install(&ctx(), &nexus, &layout, missing, None, None, &[]).is_err());
}

#[test]
fn place_makes_a_section_the_lab_lacks() {
    let (dir, layout, nexus) = world();
    install9(&nexus, &layout, None, None).unwrap();
    let lab = profile(&layout);
    // Curation: Lab Mod on top, then the sections Interface (higher) and Base (lower).
    std::fs::write(
        lab.join("modlist.txt"),
        "# header\r\n+Lab Mod\r\n+SkyUI\r\n-Interface_separator\r\n+USSEP\r\n-Base_separator\r\n",
    )
    .unwrap();
    let list = dir.path().join("list");
    std::fs::create_dir_all(&list).unwrap();

    // A section neither the lab nor modlist.toml knows needs a place.
    let to = mo2::Place::EndOf("Lighting".into());
    let err = place(&layout, "Lab Mod", &to, None, &list).unwrap_err().to_string();
    assert!(err.contains("Interface, Base"), "{err}");

    // After Base: between Base and Interface.
    let at = mo2::SectionAt::After("Base".into());
    let placed = place(&layout, "Lab Mod", &to, Some(&at), &list).unwrap();
    assert!(placed.section_created);
    assert_eq!((placed.section.as_deref(), placed.section_at.as_deref()), (Some("Lighting"), Some("after Base")));
    let modlist = std::fs::read_to_string(lab.join("modlist.txt")).unwrap();
    assert_eq!(
        modlist,
        "# header\r\n+SkyUI\r\n-Interface_separator\r\n+Lab Mod\r\n-Lighting_separator\r\n+USSEP\r\n-Base_separator\r\n"
    );
    assert!(layout.mo2_mods().join("Lighting_separator").join("meta.ini").is_file());

    // The section exists now: no place for it, and moving into it needs none.
    let err = place(&layout, "Lab Mod", &to, Some(&at), &list).unwrap_err().to_string();
    assert!(err.contains("already"), "{err}");
    assert!(!place(&layout, "Lab Mod", &to, None, &list).unwrap().section_created);
    let err = place(&layout, "Lab Mod", &mo2::Place::After("SkyUI".into()), Some(&at), &list).unwrap_err().to_string();
    assert!(err.contains("only goes with a section"), "{err}");
}
