//! `modlist lint` on a small list in a temp folder.

use serde_json::{Value, json};

use super::*;
use crate::manifest::ResolvedFile;

fn write(path: &Path, text: &str) {
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, text).unwrap();
}

const LIST: &str = "name = \"Test\"\nversion = \"0.2.0\"\nchannel = \"beta\"\nmin_app_version = \"0.1.0\"\n\
                    plugins = [\"USSEP.esp\", \"SkyUI_SE.esp\"]\n\n[[section]]\nname = \"Base\"\nblurb = \"The base.\"\n\
                    mods = [\"ussep\", \"skyui\"]\n\n[game]\nid = \"skyrimse\"\nversion = \"1.5.97\"\nedition = \
                    \"anniversary\"\n";

const REVIEW: &str = "# Conflicts (checked 2026-12-01, list 0.2.0): none.\n# Load order: LOOT.\n# Save safety: safe.\n";

/// The repository: `modlist/` with two reviewed mods, its manifest, a changelog, two decision records and the
/// Portuguese in `src/lib/i18n.ts`.
fn repo() -> (tempfile::TempDir, std::path::PathBuf) {
    let dir = tempfile::tempdir().unwrap();
    let list = dir.path().join("modlist");
    write(&list.join("modlist.toml"), LIST);
    write(
        &list.join("mods/ussep.toml"),
        &format!(
            "name = \"Unofficial Patch\"\nwhy = \"x\"\n[source]\nnexus = {{ mod = 266, file = 209150 }}\n{REVIEW}"
        ),
    );
    write(
        &list.join("mods/skyui.toml"),
        &format!("name = \"SkyUI\"\nwhy = \"x\"\n[source]\nnexus = {{ mod = 12604, file = 4 }}\n{REVIEW}"),
    );
    build(&list);
    write(&list.join("CHANGELOG.md"), "# Changelog\n\n## 0.2.0 (2026-12-01): new game\n\n- **Added** SkyUI.\n");
    write(
        &list.join("decisions/README.md"),
        "| [0001](0001-ussep.md) | USSEP | accepted |\n| [0002](0002-ui.md) | UI | proposed |\n",
    );
    write(&list.join("decisions/0000-template.md"), "- **Status:** proposed\n- **Check:** `nonsense`\n");
    write(
        &list.join("decisions/0001-ussep.md"),
        "# 0001\n\n- **Status:** accepted\n\n## Confirmation\n\n- **Check:** `pin ussep 209150`\n- **Check:** \
         `loads-before \"USSEP.esp\" \"SkyUI_SE.esp\"`\n",
    );
    write(&list.join("decisions/0002-ui.md"), "- **Status:** proposed\n- **Check:** `no-mod skyui`\n");
    write(
        &dir.path().join("src/lib/i18n.ts"),
        "const modDescriptionsPt: Record<string, string> = {\n  ussep: \"Corrige.\",\n  skyui: \"Menus.\",\n};\n\n\
         const sectionBlurbsPt: Record<string, string> = {\n  base: \"A base.\",\n};\n",
    );
    (dir, list)
}

/// `modlist build`, with made-up Nexus facts and checksums.
fn build(list: &Path) {
    let sources = manifest::load_sources(list).unwrap();
    let mut resolve = |_: &Source| {
        Ok(ResolvedFile { version: "1.0".into(), size: 10, category: "MAIN".into(), blake3: Some("a".repeat(64)) })
    };
    let (built, _) = manifest::build(&sources, None, &mut resolve).unwrap();
    write(&list.join("manifest.json"), &manifest::to_json(&built).unwrap());
}

#[test]
fn reads_keys_in_typescript_objects() {
    let ts = "const other = { far: 1 };\nconst listOptionsPt = {\n  \"grass\": {\n    name: \"Grama: longe\",\n    \
              choices: { far: \"Longe\", 'game': \"Jogo\" },\n  },\n  trees: {\n    choices: {},\n  },\n};\n";
    let block = ts_block(ts, "listOptionsPt");
    let grass = ts_key_body(block, "grass").unwrap();
    assert!(ts_has_key(grass, "far") && ts_has_key(grass, "game"));
    assert!(!ts_has_key(grass, "longe") && !ts_has_key(grass, "many"));
    assert!(!ts_has_key(ts_key_body(block, "trees").unwrap(), "far"), "only the option's own choices");
    assert!(ts_key_body(block, "lux").is_none());
}

fn messages(lint: &Lint, level: Severity) -> Vec<String> {
    lint.findings.iter().filter(|f| f.level == level).map(|f| format!("{}: {}", f.check, f.message)).collect()
}

#[test]
fn a_reviewed_list_passes_and_each_slip_is_named() {
    let (dir, list) = repo();
    let got = lint(&list, None, None);
    assert_eq!(got.version.as_deref(), Some("0.2.0"));
    assert_eq!(got.errors, 0, "{:?}", messages(&got, Severity::Error));
    // The proposed record's check fails: a warning, and a reminder that it waits for the owner.
    assert_eq!(got.warnings, 1, "{:?}", messages(&got, Severity::Warn));
    let warn = &got.findings[0];
    assert_eq!((warn.check, warn.decision.as_deref()), ("decisions", Some("0002-ui.md")));
    assert!(warn.message.contains("the list has the mod `skyui`"), "{}", warn.message);
    assert!(messages(&got, Severity::Info).iter().any(|m| m.contains("waits for the owner")));
    for check in ["sources", "manifest", "review", "changelog", "translations", "decisions"] {
        assert!(got.checks.contains(&check), "{check} ran");
    }

    // Each slip.
    write(
        &list.join("mods/skyui.toml"),
        "name = \"SkyUI\"\nwhy = \"y\"\n[source]\nnexus = { mod = 12604, file = 4 }\n",
    );
    write(&list.join("CHANGELOG.md"), "# Changelog\n\n## 0.1.0 (2026-11-01): safe\n");
    write(
        &list.join("decisions/0001-ussep.md"),
        "- **Status:** accepted\n- **Check:** `pin ussep 1`\n- **Check:** `pins`\n",
    );
    write(&list.join("decisions/0003-new.md"), "- **Status:** accepted\n");
    write(&dir.path().join("src/lib/i18n.ts"), "const modDescriptionsPt = {\n  ussep: \"x\",\n};\n");
    let got = lint(&list, None, None);
    let errors = messages(&got, Severity::Error).join("\n");
    assert!(errors.contains("manifest.json is out of date (mods/skyui.toml changed)"), "{errors}");
    assert!(errors.contains("changelog: CHANGELOG.md has no `## 0.2.0` section"), "{errors}");
    assert!(errors.contains("`pin ussep 1` fails: `ussep` pins file 209150 of mod 266"), "{errors}");
    assert!(errors.contains("can't read `pins`"), "{errors}");
    let warnings = messages(&got, Severity::Warn).join("\n");
    assert!(
        warnings.contains("mods/skyui.toml has no `# Conflicts:`, `# Load order:`, `# Save safety:`"),
        "{warnings}"
    );
    assert!(warnings.contains("mod `skyui` (modDescriptionsPt), section `Base` (sectionBlurbsPt)"), "{warnings}");
    assert!(warnings.contains("0003-new.md isn't in decisions/README.md"), "{warnings}");
    assert_eq!(got.errors, 4);

    // A list that doesn't load stops there.
    std::fs::remove_file(list.join("modlist.toml")).unwrap();
    let got = lint(&list, None, None);
    assert_eq!((got.errors, got.checks.as_slice()), (1, ["sources"].as_slice()));
}

#[test]
fn a_list_that_runs_pgpatcher_was_tested_with_this_apps_pgpatcher() {
    let (_dir, list) = repo();
    let with = |version: &str| {
        let spec = format!(
            "[pgpatcher]
version = \"{version}\"
patchers = [\"truepbr\", \"parallax\"]

[game]"
        );
        write(&list.join("modlist.toml"), &LIST.replace("0.1.0", "0.1.6").replace("[game]", &spec));
        build(&list);
        lint(&list, None, None)
    };
    let got = with(crate::constants::PGPATCHER_VERSION);
    assert!(got.checks.contains(&"pgpatcher"));
    assert!(!got.findings.iter().any(|f| f.check == "pgpatcher"), "{:?}", messages(&got, Severity::Error));
    let got = with("2.4.0");
    let errors = messages(&got, Severity::Error).join(
        "
",
    );
    assert!(errors.contains("tested with PGPatcher 2.4.0, but this app runs"), "{errors}");
}

#[test]
fn decision_checks_read_mods_pins_sections_and_the_load_order() {
    let (_dir, list) = repo();
    let sources = manifest::load_sources(&list).unwrap();
    for ok in [
        "mod skyui",
        "no-mod lux",
        "pin ussep 209150",
        "section skyui Base",
        "plugin \"SkyUI_SE.esp\"",
        "loads-before USSEP.esp \"SkyUI_SE.esp\"",
    ] {
        assert_eq!(run_check(ok, &sources), Ok(()), "{ok}");
    }
    for (bad, why) in [
        ("mod lux", "no mod `lux`"),
        ("pin ussep x", "can't read"),
        ("section skyui \"Other\"", "is in the section Base"),
        ("loads-before SkyUI_SE.esp USSEP.esp", "loads after"),
        ("plugin \"Lux.esp\"", "isn't in the load order"),
    ] {
        let err = run_check(bad, &sources).unwrap_err();
        assert!(err.contains(why), "{bad}: {err}");
    }
    assert_eq!(checks_in("- **Check:** `mod a` (the base)\n- Check: `mod b`\n**Check:**`mod c`"), ["mod a", "mod c"]);
    assert_eq!(
        status_of("# T\n\n- **Status:** Superseded by [0002](x.md)\n").as_deref(),
        Some("superseded by [0002](x.md)")
    );
}

#[test]
fn the_lab_part_reads_overwrite_the_selected_profile_and_the_order() {
    let (dir, list) = repo();
    let layout = Layout::new(dir.path().join("ws"));
    let mods = layout.mo2_mods();
    write(&mods.join("Unofficial Patch/USSEP.esp"), "x");
    write(&mods.join("SkyUI/SkyUI_SE.esp"), "x");
    write(&mods.join("Trial/meta.ini"), "[General]\r\nnotes=Curation trial: file 1\r\n");
    let lab = lab::profile(&layout);
    write(&lab.join("modlist.txt"), "# h\r\n+Trial\r\n+SkyUI\r\n+Unofficial Patch\r\n-Base_separator\r\n");
    write(&lab.join("plugins.txt"), "# h\r\n*SkyUI_SE.esp\r\n*USSEP.esp\r\n");
    write(&layout.mo2().join("overwrite/SKSE/Plugins/new.log"), "x");
    write(&layout.mo2_ini(), "[General]\r\nselected_profile=@ByteArray(Curation)\r\n");

    let got = lint(&list, Some(&layout), None);
    let warnings = messages(&got, Severity::Warn).join("\n");
    assert!(warnings.contains("Overwrite has 1 file(s) (SKSE/Plugins/new.log)"), "{warnings}");
    assert!(warnings.contains("MO2 opens the Curation profile"), "{warnings}");
    assert!(warnings.contains("load order isn't modlist.toml's (moved: "), "{warnings}");
    let infos = messages(&got, Severity::Info).join("\n");
    assert!(infos.contains("Trial mods in the lab: Trial."), "{infos}");
    assert!(infos.contains("2 plugins in the list's load order: 0 full, 0 light, 2 not on this PC"), "{infos}");
}

#[test]
fn a_list_that_makes_the_distant_world_was_tested_with_the_labs() {
    let (dir, list) = repo();
    let tool = |program: &str, id: u32| {
        format!(
            "[[lod.tool]]\nprogram = \"{program}\"\nversion = \"1\"\nsource = {{ nexus = {{ mod = {id}, file = 1 }} \
             }}\nsize = 1\nblake3 = \"{}\"\n",
            "a".repeat(64)
        )
    };
    let spec = format!("[lod]\n{}{}{}\n[game]", tool("faster-ngio", 1), tool("xlodgen", 2), tool("dyndolod", 3));
    write(&list.join("modlist.toml"), &LIST.replace("0.1.0", "0.1.8").replace("[game]", &spec));
    build(&list);

    // No lab on this PC: nothing to compare.
    let layout = Layout::new(dir.path().join("ws"));
    let got = lint(&list, Some(&layout), None);
    assert!(!got.checks.contains(&"lod"), "{:?}", messages(&got, Severity::Error));

    write(&lab::profile(&layout).join("modlist.txt"), "# h\r\n+SkyUI\r\n");
    let got = lint(&list, Some(&layout), None);
    assert!(got.checks.contains(&"lod"));
    let warnings = messages(&got, Severity::Warn).join("\n");
    assert!(warnings.contains("distant world isn't from the lab as it is now (grass, ground, "), "{warnings}");
}

/// Mod 266 lists its pinned file as archived; mod 12604 no longer lists file 4.
struct Pins;

impl Transport for Pins {
    fn data(&self, _query: &str, vars: Value) -> crate::Result<Value> {
        let file = |id: u64, category: &str| {
            json!({ "fileId": id, "name": "f", "version": "1", "category": category, "sizeInBytes": "10",
                    "date": 1_600_000_000, "primary": 1, "description": "", "uri": "f.7z" })
        };
        Ok(match vars["id"].as_u64() {
            Some(266) => json!({ "modFiles": [file(209150, "ARCHIVED")] }),
            _ => json!({ "modFiles": [file(5, "MAIN")] }),
        })
    }
}

#[test]
fn with_nexus_it_flags_archived_and_removed_pins() {
    let (_dir, list) = repo();
    let got = lint(&list, None, Some(&Pins));
    let errors = messages(&got, Severity::Error).join("\n");
    assert!(errors.contains("skyui: Nexus no longer lists file 4 of mod 12604"), "{errors}");
    let warnings = messages(&got, Severity::Warn).join("\n");
    assert!(warnings.contains("ussep: file 209150 is ARCHIVED"), "{warnings}");
}
