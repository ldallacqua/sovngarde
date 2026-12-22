use super::*;
use crate::manifest::{IniValue, OptionChoice};
use crate::modlist::Lockfile;

fn value(file: &str, section: &str, key: &str, value: &str) -> IniValue {
    IniValue { file: file.into(), section: section.into(), key: key.into(), value: value.into() }
}

fn grass() -> ListOption {
    let ini = |extend: &str, distance: &str| {
        vec![
            value("SKSE/Plugins/GrassControl.ini", "GrassConfig", "Extend-grass-distance", extend),
            value("SKSE/Plugins/GrassControl.ini", "GrassConfig", "Overwrite-grass-distance", distance),
        ]
    };
    ListOption {
        id: "grass-distance".into(),
        name: "Grass distance".into(),
        why: "How far away grass is drawn.".into(),
        default: "far".into(),
        presets: BTreeMap::from([("Low".to_string(), "game".to_string())]),
        choices: vec![
            OptionChoice { id: "far".into(), name: "Far".into(), ini: ini("true", "100000"), mods: vec![] },
            OptionChoice { id: "game".into(), name: "Game".into(), ini: ini("false", "-1"), mods: vec![] },
        ],
    }
}

fn trees() -> ListOption {
    let ini = |n: &str| vec![value("SkyrimPrefs.ini", "Trees", "uiMaxSkinnedTreesToRender", n)];
    ListOption {
        id: "swaying-trees".into(),
        name: "Trees in the wind".into(),
        why: "How many trees move in the wind.".into(),
        default: "many".into(),
        presets: BTreeMap::new(),
        choices: vec![
            OptionChoice { id: "many".into(), name: "Many".into(), ini: ini("200"), mods: vec![] },
            OptionChoice { id: "game".into(), name: "Game".into(), ini: ini("40"), mods: vec![] },
        ],
    }
}

fn workspace() -> (tempfile::TempDir, Layout) {
    let dir = tempfile::tempdir().unwrap();
    let layout = Layout::new(dir.path());
    let file = |rel: &str, text: &str| {
        let path = layout.mo2().join(rel);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    };
    file("profiles/Default/modlist.txt", "# header\r\n+No Grass In Objects\r\n+SKSE64\r\n");
    file(
        "profiles/Default/SkyrimPrefs.ini",
        "[Display]\r\niSize W=1920\r\n\r\n[Trees]\r\nuiMaxSkinnedTreesToRender=40\r\n",
    );
    file("mods/No Grass In Objects/SKSE/Plugins/NGIO-NG.dll", "");
    (dir, layout)
}

fn read(layout: &Layout, rel: &str) -> String {
    std::fs::read_to_string(layout.mo2().join(rel)).unwrap()
}

fn modlist_lines(layout: &Layout) -> Vec<String> {
    read(layout, "profiles/Default/modlist.txt").lines().map(str::to_string).collect()
}

#[test]
fn the_automatic_choice_follows_the_preset_and_the_player_wins() {
    let option = grass();
    let mut settings = Settings::default();
    assert_eq!(resolve(&option, &settings, GraphicsPreset::High).id, "far");
    assert_eq!(resolve(&option, &settings, GraphicsPreset::Low).id, "game");
    settings.list_options.insert("grass-distance".into(), "far".into());
    assert_eq!(resolve(&option, &settings, GraphicsPreset::Low).id, "far");
    // A choice the list no longer has is Auto again.
    settings.list_options.insert("grass-distance".into(), "gone".into());
    assert_eq!(resolve(&option, &settings, GraphicsPreset::Low).id, "game");
    assert_eq!(chosen(&option, &settings), None);
}

#[test]
fn apply_writes_profile_inis_and_data_files_once() {
    let (_dir, layout) = workspace();
    let settings = Settings::default();
    let options = [grass(), trees()];

    let applied = apply(&layout, "Default", &options, &settings, GraphicsPreset::High).unwrap();
    assert_eq!(applied.choices.get("grass-distance").map(String::as_str), Some("far"));
    assert_eq!(applied.choices.get("swaying-trees").map(String::as_str), Some("many"));

    let prefs = read(&layout, "profiles/Default/SkyrimPrefs.ini");
    assert!(prefs.contains("uiMaxSkinnedTreesToRender=200"), "{prefs}");
    assert!(prefs.contains("iSize W=1920"), "the rest of the file stays: {prefs}");
    assert!(layout.backups().join("ini").is_dir(), "the profile INIs were backed up");

    let grass_ini = read(&layout, "mods/Sovngarde List Settings/SKSE/Plugins/GrassControl.ini");
    assert!(grass_ini.contains("[GrassConfig]"));
    assert!(grass_ini.contains("Extend-grass-distance=true"));
    assert!(grass_ini.contains("Overwrite-grass-distance=100000"));
    assert!(read(&layout, "mods/Sovngarde List Settings/meta.ini").contains(LIST_MOD_NOTE));
    // Missing from the profile: it goes on top, above every mod.
    assert_eq!(modlist_lines(&layout)[1], "+Sovngarde List Settings");

    // The same choices again: nothing to write.
    let again = apply(&layout, "Default", &options, &settings, GraphicsPreset::High).unwrap();
    assert!(again.written.is_empty(), "{:?}", again.written);
}

#[test]
fn a_mod_that_saved_its_ini_in_place_gets_the_choices_again() {
    let (_dir, layout) = workspace();
    let mut settings = Settings::default();
    apply(&layout, "Default", &[grass()], &settings, GraphicsPreset::High).unwrap();
    // NGIO filled in its other settings and saved into our copy.
    let ours = layout.mo2_mods().join(LIST_MOD).join("SKSE/Plugins/GrassControl.ini");
    std::fs::write(
        &ours,
        "[GrassConfig]\r\nExtend-grass-distance=true\r\nOverwrite-grass-distance=100000\r\nUse-grass-cache=false\r\n",
    )
    .unwrap();

    settings.list_options.insert("grass-distance".into(), "game".into());
    apply(&layout, "Default", &[grass()], &settings, GraphicsPreset::High).unwrap();
    let text = std::fs::read_to_string(&ours).unwrap();
    assert!(text.contains("Extend-grass-distance=false"), "{text}");
    assert!(text.contains("Overwrite-grass-distance=-1"), "{text}");
    assert!(!text.contains("Use-grass-cache"), "built again from the other mods' copy: {text}");
}

#[test]
fn the_base_is_the_copy_the_other_mods_provide() {
    let (_dir, layout) = workspace();
    let theirs = layout.mo2_mods().join("No Grass In Objects/SKSE/Plugins/GrassControl.ini");
    std::fs::write(&theirs, "; NGIO\r\n[GrassConfig]\r\nUse-grass-cache=true\r\nExtend-grass-distance=false\r\n")
        .unwrap();
    apply(&layout, "Default", &[grass()], &Settings::default(), GraphicsPreset::High).unwrap();
    let text = read(&layout, "mods/Sovngarde List Settings/SKSE/Plugins/GrassControl.ini");
    assert!(text.contains("Use-grass-cache=true"), "{text}");
    assert!(text.contains("Extend-grass-distance=true"), "{text}");
    // Their copy is untouched.
    assert!(std::fs::read_to_string(&theirs).unwrap().contains("Extend-grass-distance=false"));
}

#[test]
fn play_keeps_the_mods_place_and_raise_puts_it_on_top() {
    let (_dir, layout) = workspace();
    apply(&layout, "Default", &[grass()], &Settings::default(), GraphicsPreset::High).unwrap();
    // The in-world test put its own mod above, and a list install put a mod on top.
    let path = layout.mo2().join("profiles/Default/modlist.txt");
    std::fs::write(&path, "# header\r\n+Run Mod\r\n-Sovngarde List Settings\r\n+No Grass In Objects\r\n").unwrap();
    apply(&layout, "Default", &[grass()], &Settings::default(), GraphicsPreset::High).unwrap();
    assert_eq!(modlist_lines(&layout)[1..3], ["+Run Mod".to_string(), "+Sovngarde List Settings".to_string()]);

    raise(&layout, "Default").unwrap();
    assert_eq!(modlist_lines(&layout)[1], "+Sovngarde List Settings");
}

#[test]
fn without_data_files_the_mod_goes() {
    let (_dir, layout) = workspace();
    apply(&layout, "Default", &[grass(), trees()], &Settings::default(), GraphicsPreset::High).unwrap();
    let applied = apply(&layout, "Default", &[trees()], &Settings::default(), GraphicsPreset::High).unwrap();
    assert!(!layout.mo2_mods().join(LIST_MOD).exists(), "{:?}", applied.written);
    assert!(!modlist_lines(&layout).iter().any(|l| l.contains(LIST_MOD)));
    // A folder of the same name that isn't ours stays.
    let theirs = layout.mo2_mods().join(LIST_MOD);
    std::fs::create_dir_all(&theirs).unwrap();
    std::fs::write(theirs.join("meta.ini"), "[General]\r\nnotes=mine\r\n").unwrap();
    apply(&layout, "Default", &[trees()], &Settings::default(), GraphicsPreset::High).unwrap();
    assert!(theirs.join("meta.ini").is_file());
}

#[test]
fn a_copy_in_overwrite_goes_to_the_backups() {
    let (_dir, layout) = workspace();
    // A start before the list mod existed left NGIO's file in Overwrite, where it wins over every mod.
    let stale = layout.mo2().join("overwrite/SKSE/Plugins/GrassControl.ini");
    std::fs::create_dir_all(stale.parent().unwrap()).unwrap();
    std::fs::write(&stale, "[GrassConfig]\r\nExtend-grass-distance = false\r\n").unwrap();
    let other = layout.mo2().join("overwrite/SKSE/Plugins/po3_Tweaks.ini");
    std::fs::write(&other, "[Tweaks]\r\n").unwrap();

    let applied = apply(&layout, "Default", &[grass(), trees()], &Settings::default(), GraphicsPreset::High).unwrap();
    assert!(!stale.exists());
    assert_eq!(applied.moved_from_overwrite, ["overwrite/SKSE/Plugins/GrassControl.ini"]);
    assert!(applied.written.contains(&"overwrite/SKSE/Plugins/GrassControl.ini".to_string()));
    let backup = applied.overwrite_backup.expect("a backup folder");
    assert!(backup.starts_with(layout.backups().join("overwrite")), "{}", backup.display());
    let kept = std::fs::read_to_string(backup.join("SKSE/Plugins/GrassControl.ini")).unwrap();
    assert!(kept.contains("Extend-grass-distance = false"), "{kept}");
    // The list's copy has the choices; files no option writes stay where they are.
    let ours = read(&layout, "mods/Sovngarde List Settings/SKSE/Plugins/GrassControl.ini");
    assert!(ours.contains("Extend-grass-distance=true"), "{ours}");
    assert!(other.is_file());

    // Nothing in Overwrite: nothing moves.
    let again = apply(&layout, "Default", &[grass(), trees()], &Settings::default(), GraphicsPreset::High).unwrap();
    assert!(again.moved_from_overwrite.is_empty() && again.overwrite_backup.is_none());
    assert!(again.written.is_empty(), "{:?}", again.written);
}

#[test]
fn an_option_with_one_choice_is_written_but_not_shown() {
    let (_dir, layout) = workspace();
    let mut fixed = grass();
    fixed.choices.remove(0);
    fixed.default = "game".into();
    fixed.presets.clear();
    assert!(!fixed.shown() && grass().shown());

    // Written like any other, whatever the player once picked.
    let mut settings = Settings::default();
    settings.list_options.insert("grass-distance".into(), "far".into());
    let applied = apply(&layout, "Default", &[fixed.clone()], &settings, GraphicsPreset::High).unwrap();
    assert_eq!(applied.choices["grass-distance"], "game");
    let ours = read(&layout, "mods/Sovngarde List Settings/SKSE/Plugins/GrassControl.ini");
    assert!(ours.contains("Extend-grass-distance=false"), "{ours}");

    // Game options don't show it, and an update that turns it into a fixed setting doesn't name it.
    let mut offered = crate::manifest::bundled().unwrap();
    offered.options = vec![fixed.clone(), trees()];
    let shown = states(&layout, &settings, Some(&offered));
    assert_eq!(shown.iter().map(|s| s.id.as_str()).collect::<Vec<_>>(), ["swaying-trees"]);
    let (added, changed) = update_changes(&[grass()], &[fixed.clone()]);
    assert!(added.is_empty() && changed.is_empty(), "{added:?} {changed:?}");
    let previous = Lockfile {
        name: "List".into(),
        version: "0.3.1".into(),
        installed_at: chrono::Utc::now(),
        mods: vec![],
        plugins: vec![],
        updating_to: None,
        options: vec![grass()],
        options_unseen: vec!["grass-distance".into()],
    };
    assert!(modlist::changed_options(Some(&previous), &[fixed]).is_empty());
}

#[test]
fn a_missing_profile_ini_is_left_for_the_ini_step() {
    let (_dir, layout) = workspace();
    std::fs::remove_file(layout.mo2().join("profiles/Default/SkyrimPrefs.ini")).unwrap();
    let applied = apply(&layout, "Default", &[trees()], &Settings::default(), GraphicsPreset::High).unwrap();
    assert_eq!(applied.missing, ["SkyrimPrefs.ini"]);
    assert!(!layout.mo2().join("profiles/Default/SkyrimPrefs.ini").exists());
}

#[test]
fn updates_name_new_and_changed_options() {
    let mut changed = grass();
    changed.choices[0].ini[1].value = "60000".into();
    let mut reworded = trees();
    reworded.why = "Other words.".into();

    let (added, edited) = update_changes(&[grass()], &[changed.clone(), trees()]);
    assert_eq!(added.iter().map(|o| o.id.as_str()).collect::<Vec<_>>(), ["swaying-trees"]);
    assert_eq!(edited.iter().map(|o| o.id.as_str()).collect::<Vec<_>>(), ["grass-distance"]);
    let (added, edited) = update_changes(&[grass(), trees()], &[grass(), reworded]);
    assert!(added.is_empty() && edited.is_empty(), "new wording isn't a change");
}

#[test]
fn the_lockfile_remembers_what_the_player_should_look_at() {
    let lock = |version: &str, options: Vec<ListOption>, unseen: &[&str]| Lockfile {
        name: "List".into(),
        version: version.into(),
        installed_at: chrono::Utc::now(),
        mods: vec![],
        plugins: vec![],
        updating_to: None,
        options,
        options_unseen: unseen.iter().map(|s| s.to_string()).collect(),
    };
    // A first install points at nothing: the player picks while setting up.
    assert!(modlist::changed_options(None, &[grass()]).is_empty());
    assert!(modlist::changed_options(Some(&lock("", vec![], &[])), &[grass()]).is_empty());
    // An update: the new option. One still unseen from before stays.
    let previous = lock("0.3.0", vec![grass()], &["grass-distance"]);
    assert_eq!(modlist::changed_options(Some(&previous), &[grass(), trees()]), ["grass-distance", "swaying-trees"]);
    let previous = lock("0.3.0", vec![grass()], &[]);
    assert_eq!(modlist::changed_options(Some(&previous), &[grass(), trees()]), ["swaying-trees"]);
}

#[test]
fn states_show_the_installed_options_and_mark_seen_clears_them() {
    let (_dir, layout) = workspace();
    let offered = crate::manifest::bundled().unwrap();
    let mut offered = offered;
    offered.options = vec![grass(), trees()];
    let mut settings = Settings::default();
    settings.list_options.insert("swaying-trees".into(), "game".into());

    // Nothing installed: the offered list's options, none new.
    let states_before = states(&layout, &settings, Some(&offered));
    assert_eq!(states_before.len(), 2);
    assert!(states_before.iter().all(|s| !s.unseen));
    assert_eq!(states_before[1].chosen.as_deref(), Some("game"));

    let lock = Lockfile {
        name: "List".into(),
        version: "0.3.1".into(),
        installed_at: chrono::Utc::now(),
        mods: vec![],
        plugins: vec![],
        updating_to: None,
        options: vec![grass()],
        options_unseen: vec!["grass-distance".into()],
    };
    std::fs::create_dir_all(layout.internal()).unwrap();
    modlist::save_lock(&layout, &lock).unwrap();
    let installed = states(&layout, &settings, Some(&offered));
    assert_eq!(installed.len(), 1, "the installed list's options");
    assert!(installed[0].unseen);
    assert_eq!(for_profile(&layout, MO2_PROFILE), vec![grass()]);

    assert!(mark_seen(&layout).unwrap());
    assert!(!states(&layout, &settings, Some(&offered))[0].unseen);
    assert!(!mark_seen(&layout).unwrap());
}

/// An option that turns the optional mod `lux` (folder "Lux") on and off.
fn lighting() -> ListOption {
    let choice = |id: &str, mods: &[&str]| OptionChoice {
        id: id.into(),
        name: id.into(),
        ini: vec![],
        mods: mods.iter().map(|m| m.to_string()).collect(),
    };
    ListOption {
        id: "lighting".into(),
        name: "Lighting".into(),
        why: "Test.".into(),
        default: "lux".into(),
        presets: BTreeMap::from([("Low".to_string(), "vanilla".to_string())]),
        choices: vec![choice("lux", &["lux"]), choice("vanilla", &[])],
    }
}

#[test]
fn options_turn_optional_mods_and_their_plugins_on_and_off() {
    let (_dir, layout) = workspace();
    let file = |rel: &str, text: &str| {
        let path = layout.mo2().join(rel);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    };
    file("profiles/Default/modlist.txt", "# header\r\n+Lux\r\n+Patch\r\n+SKSE64\r\n");
    file("profiles/Default/plugins.txt", "# header\r\n*Lux.esp\r\n*Shared.esp\r\n*Other.esp\r\n");
    file("mods/Lux/Lux.esp", "");
    file("mods/Lux/Shared.esp", "");
    file("mods/Patch/Shared.esp", "");
    let lock = Lockfile {
        name: "List".into(),
        version: "1.0.0".into(),
        installed_at: chrono::Utc::now(),
        mods: ["lux", "patch"]
            .iter()
            .map(|id| modlist::LockedMod {
                id: id.to_string(),
                folder: if *id == "lux" { "Lux".into() } else { "Patch".into() },
                source: crate::manifest::Source::Bundled(id.to_string()),
                version: "1".into(),
                blake3: String::new(),
                files: 1,
            })
            .collect(),
        plugins: vec![],
        updating_to: None,
        options: vec![lighting()],
        options_unseen: vec![],
    };
    modlist::save_lock(&layout, &lock).unwrap();
    let mut settings = Settings::default();

    // The default choice turns Lux on: already on, nothing to write.
    let on = apply(&layout, "Default", &[lighting()], &settings, GraphicsPreset::High).unwrap();
    assert!(on.written.is_empty() && on.enabled_mods.is_empty(), "{on:?}");

    // Low picks vanilla: Lux goes off with its own plugin. Shared.esp stays: Patch has it too.
    let off = apply(&layout, "Default", &[lighting()], &settings, GraphicsPreset::Low).unwrap();
    assert_eq!(off.disabled_mods, ["Lux"]);
    assert_eq!(modlist_lines(&layout)[1], "-Lux");
    let plugins = read(&layout, "profiles/Default/plugins.txt");
    assert!(plugins.contains("\r\nLux.esp\r\n*Shared.esp\r\n*Other.esp"), "{plugins}");

    // The player picks Lux again.
    settings.list_options.insert("lighting".into(), "lux".into());
    let back = apply(&layout, "Default", &[lighting()], &settings, GraphicsPreset::Low).unwrap();
    assert_eq!(back.enabled_mods, ["Lux"]);
    assert!(read(&layout, "profiles/Default/plugins.txt").contains("*Lux.esp"));
    assert_eq!(modlist_lines(&layout)[1], "+Lux");
}

const PACK: &str = "Golden Hour";
const PACK_DIR: &str = "mods/Golden Hour Mod/SKSE/Plugins/CommunityShaders/Presets/Golden Hour";
const EXPOSURE: &str = "SKSE/Plugins/CommunityShaders/Presets/Golden Hour/InteriorOnly/Golden Hour_PostProcessing.json";

fn one_choice(id: &str, ini: Vec<IniValue>) -> ListOption {
    ListOption {
        id: id.into(),
        name: id.into(),
        why: "Why.".into(),
        default: "on".into(),
        presets: BTreeMap::new(),
        choices: vec![OptionChoice { id: "on".into(), name: "On".into(), ini, mods: vec![] }],
    }
}

fn exposure() -> ListOption {
    let at = "Histogram Auto Exposure/settings/AdaptationRange";
    one_choice("interior-exposure", vec![value(EXPOSURE, at, "x", "-2.43"), value(EXPOSURE, at, "y", "0.0")])
}

fn sky() -> ListOption {
    one_choice("sky-preset", vec![value(graphics::CS_SETTINGS, "Presets", "activePackId", PACK)])
}

/// [`workspace`] with a preset pack and the player's settings, which Play puts there first.
fn workspace_with_pack(player_settings: &str) -> (tempfile::TempDir, Layout) {
    let (dir, layout) = workspace();
    let file = |rel: String, text: &str| {
        let path = layout.mo2().join(rel);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    };
    file(format!("{PACK_DIR}/Golden Hour.json"), r#"{ "disableAtBoot": { "PhysicalSky": false, "Skin": false } }"#);
    file(
        format!("mods/Golden Hour Mod/{EXPOSURE}"),
        r#"{ "Histogram Auto Exposure": { "enabled": true, "settings": { "AdaptationRange": { "x": -5.5, "y": 2.5 }, "ExposureCompensation": -0.85 } } }"#,
    );
    file(format!("mods/{}/{}", graphics::PLAYER_MOD, graphics::CS_SETTINGS), player_settings);
    file(
        "profiles/Default/modlist.txt".into(),
        "# header\r\n+Golden Hour Mod\r\n+SKSE64\r\n+Sovngarde Player Settings\r\n",
    );
    (dir, layout)
}

fn player_settings(layout: &Layout) -> Value {
    serde_json::from_str(&read(layout, &format!("mods/{}/{}", graphics::PLAYER_MOD, graphics::CS_SETTINGS))).unwrap()
}

#[test]
fn a_json_file_keeps_everything_but_the_options_values() {
    let (_dir, layout) = workspace_with_pack("{}");
    let settings = Settings::default();
    apply(&layout, "Default", &[exposure()], &settings, GraphicsPreset::High).unwrap();
    let ours: Value = serde_json::from_str(&read(&layout, &format!("mods/{LIST_MOD}/{EXPOSURE}"))).unwrap();
    assert_eq!(
        ours["Histogram Auto Exposure"],
        json!({ "enabled": true, "settings": { "AdaptationRange": { "x": -2.43, "y": 0.0 }, "ExposureCompensation": -0.85 } })
    );
    // A file without the object gets it, and keeps the rest.
    let night = one_choice("night", vec![value(EXPOSURE, "Night/settings/Range", "x", "-2.5")]);
    apply(&layout, "Default", &[exposure(), night], &settings, GraphicsPreset::High).unwrap();
    let ours: Value = serde_json::from_str(&read(&layout, &format!("mods/{LIST_MOD}/{EXPOSURE}"))).unwrap();
    assert_eq!(ours["Night"], json!({ "settings": { "Range": { "x": -2.5 } } }));
    assert_eq!(ours["Histogram Auto Exposure"]["enabled"], true);
    apply(&layout, "Default", &[exposure()], &settings, GraphicsPreset::High).unwrap();
    let again = apply(&layout, "Default", &[exposure()], &settings, GraphicsPreset::High).unwrap();
    assert!(again.written.is_empty(), "{:?}", again.written);
}

#[test]
fn a_json_file_no_mod_has_is_left_out() {
    let (_dir, layout) = workspace();
    let settings = Settings::default();
    let applied = apply(&layout, "Default", &[exposure(), sky()], &settings, GraphicsPreset::High).unwrap();
    assert_eq!(applied.absent, [EXPOSURE]);
    assert!(applied.written.is_empty(), "{:?}", applied.written);
    assert!(!layout.mo2_mods().join(LIST_MOD).exists());
}

#[test]
fn the_lists_preset_pack_is_picked_once() {
    // What a first start leaves: the pack Physical Sky brings.
    let (_dir, layout) = workspace_with_pack(
        r#"{ "Menu": { "ToggleKey": 35 }, "Disable at Boot": { "Upscaling": false },
             "Presets": { "activePackId": "Default Physical Sky", "baselinePackIds": ["Default Physical Sky"], "pipelineRevision": 1 } }"#,
    );
    let settings = Settings::default();
    apply(&layout, "Default", &[sky()], &settings, GraphicsPreset::High).unwrap();
    let saved = player_settings(&layout);
    assert_eq!(saved["Menu"]["ToggleKey"], 35);
    assert_eq!(saved["Presets"]["activePackId"], PACK);
    assert_eq!(saved["Presets"]["baselinePackIds"], json!([PACK]));
    assert_eq!(saved["Presets"]["pipelineRevision"], 2);
    assert_eq!(saved["Disable at Boot"], json!({ "PhysicalSky": false, "Skin": false, "Upscaling": false }));
    assert!(!layout.mo2_mods().join(LIST_MOD).exists(), "the player's file, not the list's");

    // The player goes back to the other pack: it stays.
    let path = layout.mo2_mods().join(graphics::PLAYER_MOD).join(graphics::CS_SETTINGS);
    std::fs::write(&path, r#"{ "Presets": { "activePackId": "Default Physical Sky" } }"#).unwrap();
    let again = apply(&layout, "Default", &[sky()], &settings, GraphicsPreset::High).unwrap();
    assert!(again.written.is_empty(), "{:?}", again.written);
    assert_eq!(player_settings(&layout)["Presets"]["activePackId"], "Default Physical Sky");
}

#[test]
fn a_first_start_gets_the_pack_and_a_players_own_pack_stays() {
    let (_dir, layout) = workspace_with_pack("{}");
    apply(&layout, "Default", &[sky()], &Settings::default(), GraphicsPreset::High).unwrap();
    let saved = player_settings(&layout);
    assert_eq!(saved["Presets"]["activePackId"], PACK);
    assert_eq!(saved["Presets"]["defaultPacksSeen"], json!(["Default Physical Sky", "Default Post Processing"]));

    let own = r#"{ "Presets": { "activePackId": "My Own" } }"#;
    let (_dir, layout) = workspace_with_pack(own);
    apply(&layout, "Default", &[sky()], &Settings::default(), GraphicsPreset::High).unwrap();
    assert_eq!(player_settings(&layout), serde_json::from_str::<Value>(own).unwrap());
}
