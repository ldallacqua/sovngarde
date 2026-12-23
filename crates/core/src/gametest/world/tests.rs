use super::*;
use crate::plugin::tests::plugin_bytes;

const LAL_MOD: &str = "Alternate Start - Live Another Life - SSE";
const LAL: &str = "Alternate Start - Live Another Life.esp";

fn write(path: &Path, text: impl AsRef<[u8]>) {
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, text).unwrap();
}

fn read(path: &Path) -> String {
    std::fs::read_to_string(path).unwrap()
}

/// A workspace whose Curation profile has Alternate Start, a patch that needs it, and another mod.
fn workspace() -> (tempfile::TempDir, Layout) {
    let dir = tempfile::tempdir().unwrap();
    let layout = Layout::new(dir.path());
    let mods = layout.mo2_mods();
    write(&mods.join(LAL_MOD).join(LAL), plugin_bytes(0, 1.7, &["Skyrim.esm"]));
    write(&mods.join("LAL Patch").join("LAL Patch.esp"), plugin_bytes(0, 1.7, &["Skyrim.esm", LAL]));
    write(&mods.join("Other").join("Other.esp"), plugin_bytes(0, 1.7, &["Skyrim.esm"]));
    let profile = layout.mo2().join("profiles").join(Build::Candidate.profile());
    write(
        &profile.join("modlist.txt"),
        format!(
            "{}\r\n+{LAL_MOD}\r\n+LAL Patch\r\n+Other\r\n-Gameplay_separator\r\n*DLC: Dawnguard\r\n",
            mo2::PROFILE_HEADER
        ),
    );
    write(&profile.join("plugins.txt"), format!("# header\r\n*{LAL}\r\n*LAL Patch.esp\r\n*Other.esp\r\n"));
    write(&profile.join("loadorder.txt"), format!("Skyrim.esm\r\n{LAL}\r\nLAL Patch.esp\r\nOther.esp\r\n"));
    write(&profile.join("lockedorder.txt"), format!("{LAL}|5\r\nOther.esp|7\r\n"));
    write(&profile.join("settings.ini"), "[General]\r\nLocalSaves=false\r\n");
    write(&profile.join("SkyrimCustom.ini"), "[Display]\r\nfGamma=1.0\r\n");
    write(&profile.join("saves").join("Real.ess"), "not copied");
    (dir, layout)
}

#[test]
fn test_profile_drops_new_game_starts_and_adds_the_tools() {
    let (_dir, layout) = workspace();
    let shots = layout.internal().join("game-tests").join("shots").join("run");
    let disabled = prepare_profile(&layout, Build::Candidate, &shots, &Options::default()).unwrap();
    assert_eq!(disabled.mods, [LAL_MOD]);
    assert_eq!(disabled.plugins, [LAL, "LAL Patch.esp"]);

    let profile = test_profile(&layout);
    let mods: Vec<(String, bool)> =
        mo2::read_modlist_in(&profile).into_iter().filter(|m| m.managed).map(|m| (m.name, m.enabled)).collect();
    assert_eq!(
        mods,
        [
            (RUN_MOD.to_owned(), true),
            (LAL_MOD.to_owned(), false),
            ("LAL Patch".to_owned(), true),
            ("Other".to_owned(), true),
            ("Gameplay_separator".to_owned(), false),
            (TOOLS_MOD.to_owned(), true),
        ]
    );
    assert_eq!(read(&profile.join("plugins.txt")), "# header\r\n*Other.esp\r\n*AutoTest.esp\r\n");
    assert_eq!(read(&profile.join("loadorder.txt")), "Skyrim.esm\r\nOther.esp\r\nAutoTest.esp\r\n");
    assert_eq!(read(&profile.join("lockedorder.txt")), "Other.esp|7\r\n");

    let settings = IniDocument::load(&profile.join("settings.ini")).unwrap();
    assert_eq!(settings.get("General", "LocalSaves"), Some("true"));
    assert_eq!(read(&profile.join("SkyrimCustom.ini")), "[Display]\r\nfGamma=1.0\r\n");
    let skyrim = IniDocument::load(&profile.join("Skyrim.ini")).unwrap();
    assert_eq!(skyrim.get("General", "bAlwaysActive"), Some("1"));
    assert_eq!(skyrim.get("Papyrus", "bEnableLogging"), Some("1"));
    assert_eq!(skyrim.get("Display", "SScreenShotBaseName"), Some(format!("{}\\Shot", shots.display()).as_str()));
    assert_eq!(skyrim.get("General", "sStartingCell"), None);
    // Local saves start empty, and the build's own profile is left alone.
    assert_eq!(std::fs::read_dir(profile.join("saves")).unwrap().count(), 0);
    let source = layout.mo2().join("profiles").join(Build::Candidate.profile());
    assert!(read(&source.join("plugins.txt")).contains(LAL));
}

#[test]
fn test_profile_is_made_new_at_each_run() {
    let (_dir, layout) = workspace();
    let shots = layout.internal().join("shots");
    prepare_profile(&layout, Build::Candidate, &shots, &Options::default()).unwrap();
    write(&test_profile(&layout).join("saves").join("auto_test.ess"), "old");
    prepare_profile(&layout, Build::Candidate, &shots, &Options::default()).unwrap();
    let plugins = read(&test_profile(&layout).join("plugins.txt"));
    assert_eq!(plugins.matches("AutoTest.esp").count(), 1);
    assert!(!test_profile(&layout).join("saves").join("auto_test.ess").exists());
}

#[test]
fn test_profile_needs_the_builds_profile() {
    let dir = tempfile::tempdir().unwrap();
    let layout = Layout::new(dir.path());
    let err = prepare_profile(&layout, Build::List, &dir.path().join("shots"), &Options::default()).unwrap_err();
    assert!(matches!(err, Error::Precondition(_)), "{err}");
}

fn run_mod(layout: &Layout, screen: bool) {
    let options = Options::default();
    write_run_mod(layout, screen, &stops(&options, screen).unwrap(), &options).unwrap();
}

#[test]
fn run_mod_holds_every_autotest_file_up_front() {
    let (_dir, layout) = workspace();
    run_mod(&layout, true);
    let storage = run_storage(&layout);
    let config = strings(&read_json(&layout, CONFIG_FILE).unwrap());
    assert_eq!(config.get("on_start").map(String::as_str), Some("run"));
    assert_eq!(config.get("on_stop").map(String::as_str), Some("exit"));
    // The tour goes on with the tests at once: AutoTest saves only when it starts a session.
    assert_eq!(config.get("tests_execution").map(String::as_str), Some("run"));
    let run: Value = serde_json::from_str(&read(&storage.join("AutoTest_NPCs_Run.json"))).unwrap();
    assert_eq!(run["stringList"]["tests_to_run"][0], "Skyrim.esm/666766");
    let locations = strings(&read_json(&layout, "AutoTest_Locations_Config.json").unwrap());
    assert_eq!(locations.get("panoramic_time_secs").map(String::as_str), Some("5.0"));
    assert!(storage.join("AutoTest_Locations_Statuses.json").is_file());
    let sos = read(&layout.mo2_mods().join(RUN_MOD).join(START_ON_SAVE_INI));
    // Start On Save never starts the vanilla intro.
    assert!(sos.contains("bStartNewGame = false") && sos.contains("bDisableMissingContentWarning = true"));
    let shaders: Value = serde_json::from_str(&read(&layout.mo2_mods().join(RUN_MOD).join(SHADERS_SETTINGS))).unwrap();
    assert_eq!(shaders.pointer("/Menu/FirstTimeSetupCompleted"), Some(&Value::Bool(true)));
    // Community Shaders' own Print Screen picture is off: it would land in Overwrite's Root.
    assert_eq!(shaders.pointer("/Menu/ScreenshotKey"), Some(&json!(SHADERS_SCREENSHOT_KEY)));

    // COC On Load starts no game until asked. Without a save, it starts a new one in the start cell; with
    // one, Start On Save loads it.
    let coc = |layout: &Layout| IniDocument::load(&layout.mo2_mods().join(RUN_MOD).join(COC_ON_LOAD_INI)).unwrap();
    assert_eq!(coc(&layout).get("Main", "sCocLocation"), Some(""));
    set_new_game(&layout, true).unwrap();
    let ini = coc(&layout);
    assert_eq!(ini.get("Main", "sCocLocation"), Some("RiverwoodSleepingGiantInn"));
    assert_eq!(ini.get("Main", "bAutoExecute"), Some("1"));
    assert_eq!(ini.get("Main", "bAutoSetCocLocation"), Some("0"));
    set_new_game(&layout, false).unwrap();
    assert_eq!(coc(&layout).get("Main", "sCocLocation"), Some(""));
}

#[test]
fn run_mod_keeps_the_players_shader_settings() {
    let (_dir, layout) = workspace();
    let shots = layout.internal().join("shots");
    let player =
        r#"{"Menu":{"FirstTimeSetupCompleted":false,"ScreenshotKey":44},"Upscaling":{"Frame Generation":true}}"#;
    let own = layout.mo2_mods().join("Player Settings").join(SHADERS_SETTINGS);
    write(&own, player);
    mo2::enable_mod_in(&layout.mo2().join("profiles").join(Build::Candidate.profile()), "Player Settings").unwrap();
    prepare_profile(&layout, Build::Candidate, &shots, &Options::default()).unwrap();
    run_mod(&layout, true);
    let copy: Value = serde_json::from_str(&read(&layout.mo2_mods().join(RUN_MOD).join(SHADERS_SETTINGS))).unwrap();
    assert_eq!(copy["Menu"], json!({ "FirstTimeSetupCompleted": true, "ScreenshotKey": SHADERS_SCREENSHOT_KEY }));
    assert_eq!(copy["Upscaling"]["Frame Generation"], true);
    // The build's own file is left alone.
    assert_eq!(read(&own), player);
}

#[test]
fn without_a_screen_the_npc_stops_are_left_out() {
    let (_dir, layout) = workspace();
    run_mod(&layout, false);
    let npcs: Value = serde_json::from_str(&read(&run_storage(&layout).join(Suite::Npcs.file("Run")))).unwrap();
    assert_eq!(npcs["stringList"]["tests_to_run"], json!([]));
    let places: Value = serde_json::from_str(&read(&run_storage(&layout).join(Suite::Locations.file("Run")))).unwrap();
    assert_eq!(places["stringList"]["tests_to_run"].as_array().unwrap().len(), 12);
    let progress = |_: &WorldProgress| {};
    let ctx = Ctx::new(&layout, layout.root.join("logs"), &progress, false, stops(&Options::default(), false).unwrap());
    assert_eq!(ctx.tests.len(), 12);
    assert!(ctx.tests.iter().all(|t| t.suite == Suite::Locations));
}

#[test]
fn without_a_screen_engine_fixes_save_screenshots_are_off() {
    let (_dir, layout) = workspace();
    let shots = layout.internal().join("shots");
    let toml = "[Fixes]\nbSaveScreenshots = true      # blank screenshots\nbTreeReflections = true\n";
    let own = layout.mo2_mods().join("SSE Engine Fixes").join(ENGINE_FIXES_TOML);
    write(&own, toml);
    mo2::enable_mod_in(&layout.mo2().join("profiles").join(Build::Candidate.profile()), "SSE Engine Fixes").unwrap();
    prepare_profile(&layout, Build::Candidate, &shots, &Options::default()).unwrap();
    let copy = layout.mo2_mods().join(RUN_MOD).join(ENGINE_FIXES_TOML);
    // With a screen, the build's own setting is tested.
    run_mod(&layout, true);
    assert!(!copy.exists());
    run_mod(&layout, false);
    assert_eq!(read(&copy), "[Fixes]\nbSaveScreenshots = false # blank screenshots\nbTreeReflections = true\n");
    // The build's own file is left alone.
    assert_eq!(read(&own), toml);
}

#[test]
fn run_plugin_answers_survival_modes_prompt() {
    let (_dir, layout) = workspace();
    let shots = layout.internal().join("shots");
    prepare_profile(&layout, Build::Candidate, &shots, &Options::default()).unwrap();
    let profile = test_profile(&layout);
    let esp = layout.mo2_mods().join(RUN_MOD).join(RUN_PLUGIN);
    // Without Survival Mode, there is nothing to answer.
    run_mod(&layout, true);
    assert!(!esp.exists());
    assert!(!read(&profile.join("plugins.txt")).contains(RUN_PLUGIN));

    // The Creation Club plugin sits in the game's Data folder, not in a mod.
    let (survival, global) = PROMPT_GLOBALS[0];
    let globals = [(0x0200_0801, "Survival_ModeEnabled"), (0x0200_0802, global)];
    write(
        &layout.stock_game().join("Data").join(survival),
        crate::plugin::tests::plugin_with_globals(&["Skyrim.esm", "Update.esm"], &globals),
    );
    run_mod(&layout, true);
    let header = plugin::read_header(&esp).unwrap();
    assert!(header.light);
    assert_eq!(header.masters, [survival]);
    assert_eq!(plugin::find_global(&esp, global).unwrap(), Some(plugin::Global { form_id: 0x0000_0802, kind: b'f' }));
    assert_eq!(crate::plugin::tests::first_global_value(&std::fs::read(&esp).unwrap()), 1.0);
    // It loads last, after AutoTest's plugin, once however often the run mod is made.
    run_mod(&layout, true);
    let plugins = read(&profile.join("plugins.txt"));
    assert!(plugins.ends_with(&format!("*{AUTOTEST_ESP}\r\n*{RUN_PLUGIN}\r\n")), "{plugins}");
    assert_eq!(plugins.matches(RUN_PLUGIN).count(), 1);
    assert!(read(&profile.join("loadorder.txt")).ends_with(&format!("{AUTOTEST_ESP}\r\n{RUN_PLUGIN}\r\n")));
    // The build's profile is left alone.
    let build = layout.mo2().join("profiles").join(Build::Candidate.profile());
    assert!(!read(&build.join("plugins.txt")).contains(RUN_PLUGIN));
}

#[test]
fn an_old_save_is_loaded_from_a_copy_with_every_mod_on() {
    let (dir, layout) = workspace();
    let save = dir.path().join("mine").join("Save7.ess");
    write(&save, "save");
    write(&save.with_extension("skse"), "skse");
    let options = Options { load: Some(save.clone()), ..Options::default() };
    assert_eq!(stops(&options, true).unwrap(), []);

    // A save made with Live Another Life needs it.
    let shots = layout.internal().join("shots");
    assert_eq!(prepare_profile(&layout, Build::Candidate, &shots, &options).unwrap(), Disabled::default());
    assert_ne!(prepare_profile(&layout, Build::Candidate, &shots, &Options::default()).unwrap(), Disabled::default());

    let saves = test_profile(&layout).join("saves");
    copy_save(&save, &saves).unwrap();
    assert_eq!((read(&saves.join("Save7.ess")), read(&saves.join("Save7.skse"))), ("save".into(), "skse".into()));
    assert!(save.is_file());

    let refused = |options: Options| assert!(stops(&options, true).is_err(), "{options:?}");
    refused(Options { load: Some(save.with_extension("skse")), ..Options::default() });
    refused(Options { load: Some(dir.path().join("gone.ess")), ..Options::default() });
    refused(Options { visit: vec!["Riverwood".into()], ..options.clone() });
    refused(Options { hour: Some(12.0), ..options });
}

#[test]
fn a_visit_goes_only_where_asked_at_the_hour_asked() {
    let (_dir, layout) = workspace();
    prepare_profile(&layout, Build::Candidate, &layout.internal().join("shots"), &Options::default()).unwrap();
    write(
        &layout.stock_game().join("Data").join("Skyrim.esm"),
        crate::plugin::tests::plugin_with_globals(&[], &[(0x38, HOUR_GLOBAL)]),
    );
    let visit = ["riverwood", "Tamriel/-14/15", "Tamriel/4/-12", "Skyrim.esm/0x13BA1"].map(String::from).to_vec();
    let options = Options { visit, hour: Some(22.0), ..Options::default() };
    let tests = stops(&options, true).unwrap();
    // Riverwood by its label and by its cell is one stop, and Belethor is the tour's own once the id is read.
    let names: Vec<(&str, &str)> = tests.iter().map(|t| (t.name.as_str(), t.label.as_str())).collect();
    assert_eq!(
        names,
        [
            ("Tamriel/4/-12", "Riverwood"),
            ("Tamriel/-14/15", "Tamriel/-14/15"),
            ("Skyrim.esm/80801", "Skyrim.esm/0x13BA1")
        ]
    );
    write_run_mod(&layout, true, &tests, &options).unwrap();
    let run = read_json(&layout, &Suite::Locations.file("Run")).unwrap();
    assert_eq!(run["stringList"]["tests_to_run"], json!(["Tamriel/4/-12", "Tamriel/-14/15"]));
    let config = strings(&read_json(&layout, &Suite::Locations.file("Config")).unwrap());
    assert_eq!(config["panoramic_time_secs"], "15.0");
    let esp = layout.mo2_mods().join(RUN_MOD).join(RUN_PLUGIN);
    assert_eq!(plugin::find_global(&esp, HOUR_GLOBAL).unwrap().unwrap().form_id, 0x38);
    assert_eq!(crate::plugin::tests::first_global_value(&std::fs::read(&esp).unwrap()), 22.0);

    // The name ends up in a console command.
    for bad in ["", "coc Riverwood", "Tamriel/1", "Tamriel/a/b", "a;qqq", "Skyrim.esm/x", "../a.esp/1"] {
        assert!(stops(&Options { visit: vec![bad.into()], ..Options::default() }, true).is_err(), "{bad}");
    }
    let npc = Options { visit: vec!["Lydia".into()], ..Options::default() };
    assert!(stops(&npc, true).is_ok() && stops(&npc, false).is_err());
}

#[test]
fn each_stop_gets_the_pictures_taken_while_the_camera_turned() {
    let (_ws, layout) = workspace();
    let dir = tempfile::tempdir().unwrap();
    let base = SystemTime::now() - Duration::from_secs(600);
    let at = |secs: u64| base + Duration::from_secs(secs);
    let frames: Vec<Frame> = (0..60)
        .map(|i| {
            let file = format!("{}{i:02}.jpg", camera::PREFIX);
            write(&dir.path().join(&file), "x");
            // Black at a loading screen, and one with a hole.
            let oddity = match i {
                0..10 => Some(Oddity::Black),
                12 => Some(Oddity::Purple),
                _ => None,
            };
            Frame { at: at(i), file, oddity }
        })
        .collect();
    let progress = |_: &WorldProgress| {};
    let mut ctx = ctx(&layout, &progress);
    // Riverwood loads for 10 seconds, then the camera turns for 5. The bridge hangs.
    (ctx.began[0], ctx.ended[0], ctx.tests[0].outcome) = (Some(at(0)), Some(at(15)), TestOutcome::Passed);
    (ctx.began[1], ctx.ended[1], ctx.tests[1].outcome) = (Some(at(20)), Some(at(50)), TestOutcome::Frozen);
    let odd = give_pictures(&mut ctx.tests, &ctx.began, &ctx.ended, &frames, dir.path(), &Options::default());
    assert_eq!(ctx.tests[0].pictures, ["window-12.jpg", "window-13.jpg", "window-14.jpg"]);
    assert_eq!(ctx.tests[0].screenshot.as_deref(), Some("window-13.jpg"));
    assert_eq!(ctx.tests[1].pictures, ["window-47.jpg", "window-48.jpg", "window-49.jpg"]);
    assert_eq!(odd, [OddPicture { label: "Riverwood".into(), file: "window-12.jpg".into(), oddity: Oddity::Purple }]);
    // The others are gone, and the window's pictures aren't taken for AutoTest's.
    let left = match_shots(&mut ctx.tests, &ctx.began, dir.path());
    assert_eq!(left.len(), 6);
    assert_eq!(ctx.tests[0].screenshot.as_deref(), Some("window-13.jpg"));
}

#[test]
fn reads_overwrites_copy_first_and_ignores_case() {
    let (_dir, layout) = workspace();
    run_mod(&layout, true);
    write(&overwrite_storage(&layout).join("AutoTest_Config.json"), r#"{"string":{"Tests_Execution":"End"}}"#);
    assert_eq!(config_value(&layout, "tests_execution").as_deref(), Some("end"));
    // A half-written file reads as nothing.
    write(&overwrite_storage(&layout).join("AutoTest_Config.json"), r#"{"string":{"tests_exe"#);
    assert_eq!(config_value(&layout, "tests_execution"), None);
}

#[test]
fn take_back_moves_only_autotests_files() {
    let (_dir, layout) = workspace();
    run_mod(&layout, true);
    let over = overwrite_storage(&layout);
    write(&over.join("AutoTest_NPCs_Statuses.json"), r#"{"string":{"skyrim.esm/666766":"ok"}}"#);
    write(&over.join("OtherMod.json"), "{}");
    take_back(&layout).unwrap();
    assert!(!over.join("AutoTest_NPCs_Statuses.json").exists());
    assert!(over.join("OtherMod.json").is_file());
    assert!(read(&run_storage(&layout).join("AutoTest_NPCs_Statuses.json")).contains("ok"));

    std::fs::remove_file(over.join("OtherMod.json")).unwrap();
    take_back(&layout).unwrap();
    // Empty folders go, up to Overwrite itself.
    assert!(!layout.mo2().join("overwrite").join("SKSE").exists());
    assert!(layout.mo2().join("overwrite").is_dir());
}

fn ctx<'a>(layout: &'a Layout, progress: &'a dyn Fn(&WorldProgress)) -> Ctx<'a> {
    Ctx::new(layout, layout.root.join("logs"), progress, true, stops(&Options::default(), true).unwrap())
}

#[test]
fn follows_autotests_statuses() {
    let (_dir, layout) = workspace();
    run_mod(&layout, true);
    let seen = std::cell::RefCell::new(Vec::new());
    let progress = |p: &WorldProgress| seen.borrow_mut().push((p.phase, p.done, p.current.clone()));
    let mut ctx = ctx(&layout, &progress);
    ctx.show(WorldPhase::Loading);
    assert!(!ctx.update());

    let statuses = overwrite_storage(&layout).join("AutoTest_Locations_Statuses.json");
    write(&statuses, r#"{"string":{"tamriel/4/-12":"started"}}"#);
    assert!(ctx.update());
    ctx.show(WorldPhase::Testing);
    assert!(!ctx.update());
    // The game writes strings with the case it saw first.
    write(&statuses, r#"{"string":{"tamriel/4/-12":"OK","tamriel/5/-10":"Started"}}"#);
    assert!(ctx.update());
    ctx.show(WorldPhase::Testing);
    assert_eq!(ctx.tests[0].outcome, TestOutcome::Passed);
    assert_eq!(ctx.tests[0].secs, Some(0));
    assert_eq!(ctx.current, Some(1));
    assert_eq!(
        *seen.borrow(),
        [
            (WorldPhase::Loading, 0, None),
            (WorldPhase::Testing, 0, Some("Riverwood".to_owned())),
            (WorldPhase::Testing, 1, Some("Riverwood bridge".to_owned())),
        ]
    );

    // The game crashed: the started test is marked so AutoTest skips it.
    take_back(&layout).unwrap();
    assert!(ctx.mark_broken(TestOutcome::Crashed).unwrap());
    assert_eq!(ctx.tests[1].outcome, TestOutcome::Crashed);
    assert_eq!(ctx.current, None);
    let saved = strings(&read_json(&layout, "AutoTest_Locations_Statuses.json").unwrap());
    assert_eq!(saved.get("tamriel/5/-10").map(String::as_str), Some("failed_ctd"));
    assert_eq!(saved.get("tamriel/4/-12").map(String::as_str), Some("ok"));
    assert!(!ctx.mark_broken(TestOutcome::Crashed).unwrap());
}

#[test]
fn sets_values_in_the_run_mods_copy() {
    let (_dir, layout) = workspace();
    run_mod(&layout, true);
    write(&run_storage(&layout).join(CONFIG_FILE), r#"{"string":{"on_start":"nothing","tests_execution":"end"}}"#);
    set_string(&layout, CONFIG_FILE, "On_Start", "run").unwrap();
    let config: Value = serde_json::from_str(&read(&run_storage(&layout).join(CONFIG_FILE))).unwrap();
    assert_eq!(config["string"], json!({ "on_start": "run", "tests_execution": "end" }));
    set_string(&layout, "AutoTest_New.json", "key", "value").unwrap();
    assert_eq!(config_value(&layout, "on_start").as_deref(), Some("run"));
    assert_eq!(
        strings(&read_json(&layout, "AutoTest_New.json").unwrap()).get("key").map(String::as_str),
        Some("value")
    );
}

#[test]
fn matches_each_npc_with_the_screenshot_taken_while_it_ran() {
    let dir = tempfile::tempdir().unwrap();
    let base = SystemTime::now() - Duration::from_secs(600);
    let at = |secs: u64| base + Duration::from_secs(secs);
    for (name, secs) in [("Shot0.png", 15), ("Shot1.png", 34)] {
        let file = std::fs::File::create(dir.path().join(name)).unwrap();
        file.set_modified(at(secs)).unwrap();
    }
    let (_ws, layout) = workspace();
    let progress = |_: &WorldProgress| {};
    let mut ctx = ctx(&layout, &progress);
    let npcs = ctx.indices(Suite::Npcs);
    ctx.began[npcs[0]] = Some(at(10));
    ctx.began[npcs[1]] = Some(at(20));
    ctx.began[npcs[2]] = Some(at(30));
    let shots = match_shots(&mut ctx.tests, &ctx.began, dir.path());
    assert_eq!(shots, ["Shot0.png", "Shot1.png"]);
    let got: Vec<Option<&str>> = npcs.iter().map(|&i| ctx.tests[i].screenshot.as_deref()).collect();
    assert_eq!(got, [Some("Shot0.png"), None, Some("Shot1.png"), None]);
}

/// The owner's run on 2026-12-04: NPC stops about 2 seconds apart, looks a second apart, and each picture
/// went to the next NPC. The times now come from AutoTest's file.
#[test]
fn npc_stops_are_timed_by_autotests_file() {
    let (_dir, layout) = workspace();
    run_mod(&layout, true);
    let progress = |_: &WorldProgress| {};
    let mut ctx = ctx(&layout, &progress);
    let base = SystemTime::now() - Duration::from_secs(600);
    let at = |millis: u64| base + Duration::from_millis(millis);
    let storage = overwrite_storage(&layout);
    let status = |suite: Suite, json: &str, written: SystemTime| {
        let path = storage.join(suite.file("Statuses"));
        write(&path, json);
        std::fs::File::options().write(true).open(&path).unwrap().set_modified(written).unwrap();
    };
    let npcs = ctx.indices(Suite::Npcs);
    let (lydia, belethor) = (npcs[0], npcs[1]);

    // Each look is a second after the last; the statuses were written earlier than they were seen.
    ctx.looked = Some(at(0));
    status(Suite::Npcs, r#"{"string":{"skyrim.esm/666766":"started"}}"#, at(100));
    assert!(ctx.update());
    assert_eq!(ctx.began[lydia], Some(at(100)));
    ctx.looked = Some(at(1_000));
    status(Suite::Npcs, r#"{"string":{"skyrim.esm/666766":"OK","skyrim.esm/80801":"started"}}"#, at(2_300));
    assert!(ctx.update());
    assert_eq!(ctx.tests[lydia].secs, Some(2));
    assert_eq!(ctx.began[belethor], Some(at(2_300)));

    // The last NPC ends and the first place starts in the same look: the place's start is read first.
    ctx.looked = Some(at(3_000));
    status(Suite::Npcs, r#"{"string":{"skyrim.esm/666766":"OK","skyrim.esm/80801":"OK"}}"#, at(4_500));
    status(Suite::Locations, r#"{"string":{"tamriel/4/-12":"started"}}"#, at(4_600));
    assert!(ctx.update());
    assert_eq!(ctx.tests[belethor].outcome, TestOutcome::Passed);
    assert_eq!(ctx.tests[belethor].secs, Some(2));
    assert_eq!(ctx.current, Some(0));

    // A status written before the last look can't be older than it.
    ctx.looked = Some(at(9_000));
    status(Suite::Npcs, r#"{"string":{"skyrim.esm/82253":"started"}}"#, at(5_000));
    assert!(ctx.update());
    assert_eq!(ctx.began[npcs[2]], Some(at(9_000)));

    // Each picture goes to the NPC that stood when the game began the file.
    let dir = tempfile::tempdir().unwrap();
    for (name, millis) in [("Shot0.png", 1_700), ("Shot1.png", 3_900)] {
        let file = std::fs::File::create(dir.path().join(name)).unwrap();
        file.set_modified(at(millis)).unwrap();
    }
    match_shots(&mut ctx.tests, &ctx.began, dir.path());
    assert_eq!(ctx.tests[lydia].screenshot.as_deref(), Some("Shot0.png"));
    assert_eq!(ctx.tests[belethor].screenshot.as_deref(), Some("Shot1.png"));
}

fn report() -> WorldReport {
    let tests = TOUR
        .iter()
        .map(|s| WorldTest {
            suite: s.suite,
            name: s.name.into(),
            label: s.label.into(),
            outcome: TestOutcome::Passed,
            secs: Some(6),
            screenshot: None,
            pictures: vec![],
            still: None,
        })
        .collect();
    WorldReport {
        build: Build::Candidate,
        profile: "Curation".into(),
        started_at: Local::now(),
        verdict: Verdict::Passed,
        visit: false,
        total_secs: 400,
        halt: None,
        warm_up: None,
        shaders_secs: None,
        launches: vec![Launch { start: GameStart::NewGame, end: GameEnd::Finished, secs: 300 }],
        tests,
        save_load: SaveLoad::Loaded,
        no_screen: false,
        shots: "20261203-120000".into(),
        screenshots: vec![],
        odd_pictures: vec![],
        failed_plugins: vec![],
        crash_logs: vec![],
        issues: vec![],
        overwrite: vec![],
        disabled_mods: vec![],
        disabled_plugins: vec![],
    }
}

#[test]
fn verdict_weighs_tests_the_save_and_the_logs() {
    assert_eq!(verdict(&report()), Verdict::Passed);

    let mut not_saved = report();
    not_saved.save_load = SaveLoad::NotSaved;
    assert_eq!(verdict(&not_saved), Verdict::Warnings);

    // Without a screen, the NPC stops are left out: a part of the test is missing, so it can't pass.
    let mut no_screen = report();
    no_screen.no_screen = true;
    assert_eq!(verdict(&no_screen), Verdict::Warnings);

    let mut odd = report();
    odd.odd_pictures.push(OddPicture { label: "Riverwood".into(), file: "a.jpg".into(), oddity: Oddity::Purple });
    assert_eq!(verdict(&odd), Verdict::Warnings);
    // A visit has no save check.
    let mut visit = report();
    visit.save_load = SaveLoad::NotRun;
    assert_eq!(verdict(&visit), Verdict::Warnings);
    visit.visit = true;
    assert_eq!(verdict(&visit), Verdict::Passed);

    let mut error = report();
    error.issues.push(LogIssue { log: "x.log".into(), level: Level::Error, text: "bad".into(), count: 1 });
    assert_eq!(verdict(&error), Verdict::Warnings);

    let mut crashed = report();
    crashed.tests[3].outcome = TestOutcome::Crashed;
    assert_eq!(verdict(&crashed), Verdict::Failed);

    let mut halted = report();
    halted.halt = Some(Halt::NoTests);
    assert_eq!(verdict(&halted), Verdict::Failed);

    let mut not_loaded = report();
    not_loaded.save_load = SaveLoad::NotLoaded;
    assert_eq!(verdict(&not_loaded), Verdict::Failed);

    // The start for Community Shaders' shaders: done is nothing to look at, a crash at the main menu fails, and
    // a compile still running at the limit is a point to look at.
    let warm_up = |end| {
        let mut report = report();
        report.warm_up = Some(Launch { start: GameStart::Neither, end, secs: 400 });
        report.shaders_secs = Some(380);
        verdict(&report)
    };
    assert_eq!(warm_up(GameEnd::Finished), Verdict::Passed);
    assert_eq!(warm_up(GameEnd::Crashed), Verdict::Failed);
    assert_eq!(warm_up(GameEnd::Frozen), Verdict::Warnings);
}

#[test]
fn reports_from_before_the_shader_start_still_load() {
    let mut json = serde_json::to_value(report()).unwrap();
    let fields = json.as_object_mut().unwrap();
    assert!(fields.remove("warmUp").is_some() && fields.remove("shadersSecs").is_some());
    let old: WorldReport = serde_json::from_value(json).unwrap();
    assert_eq!((old.warm_up, old.shaders_secs), (None, None));
}

/// A DLL whose version resource says 2.0.5.0, like Community Shaders 2.0.5's.
fn shaders_dll() -> Vec<u8> {
    let mut blob = vec![0u8; 64];
    blob.extend_from_slice(&0xFEEF_04BDu32.to_le_bytes());
    blob.extend_from_slice(&0x0001_0000u32.to_le_bytes());
    blob.extend_from_slice(&(2u32 << 16).to_le_bytes());
    blob.extend_from_slice(&(5u32 << 16).to_le_bytes());
    blob.extend_from_slice(&[0u8; 32]);
    blob
}

#[test]
fn a_start_for_the_shaders_only_when_community_shaders_cache_is_out_of_date() {
    let (_dir, layout) = workspace();
    let shots = layout.internal().join("shots");
    let profile = layout.mo2().join("profiles").join(Build::Candidate.profile());
    // No Community Shaders: nothing compiles.
    prepare_profile(&layout, Build::Candidate, &shots, &Options::default()).unwrap();
    assert!(!shaders_outdated(&layout));

    let mods = layout.mo2_mods();
    write(&mods.join("Community Shaders").join(SHADERS_DLL), shaders_dll());
    write(&mods.join("Community Shaders").join(SHADERS_FEATURES).join("TruePBR.ini"), "[Info]\r\nVersion = 1-3-0\r\n");
    let skylighting = mods.join("Skylighting - Community Shaders").join(SHADERS_FEATURES).join("Skylighting.ini");
    write(&skylighting, "[Info]\r\nVersion = 1-6-2\r\n");
    mo2::enable_mod_in(&profile, "Community Shaders").unwrap();
    mo2::enable_mod_in(&profile, "Skylighting - Community Shaders").unwrap();
    prepare_profile(&layout, Build::Candidate, &shots, &Options::default()).unwrap();
    // No cache yet.
    assert!(shaders_outdated(&layout));

    // The cache an earlier start (the startup test, say) left in Overwrite, for every profile.
    write(
        &layout.mo2().join("overwrite").join(SHADERS_CACHE_INFO),
        "\u{feff}[Cache]\r\nPluginVersion = 2-0-5-0\r\n\r\n\r\n[TruePBR]\r\nEnabled = true\r\nVersion = 1-3-0\r\n\r\n\r\n\
         [Skylighting]\r\nEnabled = true\r\nVersion = 1-6-2\r\n\r\n\r\n[HDRDisplay]\r\nEnabled = false\r\nVersion = \r\n",
    );
    assert!(!shaders_outdated(&layout));

    // A feature updated.
    write(&skylighting, "[Info]\r\nVersion = 1-7-0\r\n");
    assert!(shaders_outdated(&layout));
}

#[test]
fn reports_are_kept_apart_from_the_startup_tests() {
    let (_dir, layout) = workspace();
    let mut first = report();
    save(&layout, &first).unwrap();
    first.shots = "20261203-130000".into();
    first.verdict = Verdict::Failed;
    save(&layout, &first).unwrap();
    assert_eq!(latest(&layout, Build::Candidate).unwrap().verdict, Verdict::Failed);
    // A visit doesn't take the whole test's place.
    let visit = WorldReport { visit: true, verdict: Verdict::Passed, shots: "20261203-140000".into(), ..report() };
    save(&layout, &visit).unwrap();
    assert_eq!(latest(&layout, Build::Candidate).unwrap().verdict, Verdict::Failed);
    assert!(latest(&layout, Build::List).is_none());
    assert!(super::super::latest(&layout, Build::Candidate).is_none());
}

#[test]
fn tells_a_new_game_from_a_loaded_save() {
    assert_eq!(
        game_start("dispatch message (8) to plugin listeners\ndispatch message (7) to plugin listeners"),
        GameStart::NewGame
    );
    assert_eq!(
        game_start("dispatch message (2) to plugin listeners\ndispatch message (3) to plugin listeners"),
        GameStart::LoadedSave
    );
    assert_eq!(game_start("dispatch message (-1707140088) to plugin listeners"), GameStart::Neither);
}

#[test]
fn missing_tools_name_their_downloads() {
    let (_dir, layout) = workspace();
    assert_eq!(missing_tools(&layout).len(), TOOLS.len());
    let err = ensure_tools(&layout).unwrap_err().to_string();
    assert!(err.contains("`sovngarde curate get 42520 344239 --yes`"), "{err}");

    // A file with the right name but other bytes is refused.
    let downloads = layout.mo2().join("downloads");
    for tool in &TOOLS {
        write(&downloads.join(tool.archive), "not the archive");
    }
    assert!(missing_tools(&layout).is_empty());
    let err = ensure_tools(&layout).unwrap_err().to_string();
    assert!(err.contains("isn't the file the owner said yes to"), "{err}");
}

#[test]
fn tools_mod_leaves_out_sources_and_readmes() {
    assert!(keep_tool_file(Path::new("SKSE/Plugins/PapyrusUtil.dll")));
    assert!(keep_tool_file(Path::new("Scripts/JsonUtil.pex")));
    assert!(keep_tool_file(Path::new("AutoTest.esp")));
    assert!(!keep_tool_file(Path::new("Scripts/Source")));
    assert!(!keep_tool_file(Path::new("Source/Scripts/AutoTest_Log.psc")));
    assert!(!keep_tool_file(Path::new("Readme - PapyrusUtilSE.txt")));
    assert!(is_test_mod("sovngarde test tools") && !is_test_mod("SkyUI"));
}

#[test]
fn a_still_visit_runs_batch_files_and_names_its_pictures_by_the_view() {
    let (_ws, layout) = workspace();
    let options = Options { visit: vec!["Bleak Falls Barrow@90".into()], still: true, ..Options::default() };
    prepare_profile(&layout, Build::Candidate, &layout.internal().join("shots"), &options).unwrap();
    let ini = IniDocument::load(&test_profile(&layout).join("Skyrim.ini")).unwrap();
    assert_eq!(ini.get("Controls", "fMouseHeadingXScale"), Some("0"));
    assert_eq!(options.hour(), Some(still::HOUR));
    let mut tests = stops(&options, true).unwrap();
    let names: Vec<(&str, &str)> = tests.iter().map(|t| (t.name.as_str(), t.label.as_str())).collect();
    assert_eq!(
        names,
        [
            ("coc BleakFallsBarrow01", "Bleak Falls Barrow"),
            ("player.setangle x 0", "Bleak Falls Barrow"),
            ("player.setangle z 90", "Bleak Falls Barrow, 90°")
        ]
    );
    for bad in ["Lydia", "Riverwood@up"] {
        assert!(stops(&Options { visit: vec![bad.into()], ..options.clone() }, true).is_err(), "{bad}");
    }
    assert!(stops(&Options { visit: Vec::new(), ..options.clone() }, true).is_err());
    let storm = |still| Options {
        visit: vec!["Riverwood@90".into()],
        still,
        weather: Some("storm".into()),
        ..Options::default()
    };
    assert_eq!(stops(&storm(true), true).unwrap()[1].name, "fw 000c8220");
    assert!(stops(&storm(false), true).is_err());

    // Without AutoTest's own script there is nothing to change.
    assert!(write_run_mod(&layout, true, &tests, &options).is_err());
    let path = layout.mo2_mods().join(TOOLS_MOD).join(still::SCRIPT);
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(&path, still::tests::autotest_script()).unwrap();
    write(
        &layout.stock_game().join("Data").join("Skyrim.esm"),
        crate::plugin::tests::plugin_with_globals(&[], &[(0x38, HOUR_GLOBAL), (0x3A, still::TIME_SCALE.0)]),
    );
    write_run_mod(&layout, true, &tests, &options).unwrap();
    let run = layout.mo2_mods().join(RUN_MOD);
    assert_eq!(
        std::fs::read(run.join(still::SCRIPT)).unwrap(),
        still::patch(&still::tests::autotest_script()).unwrap()
    );
    assert_eq!(plugin::find_global(&run.join(RUN_PLUGIN), still::TIME_SCALE.0).unwrap().unwrap().form_id, 0x3A);

    // One picture per view: the last before the next step turns the player.
    let dir = tempfile::tempdir().unwrap();
    let base = SystemTime::now() - Duration::from_secs(60);
    let at = |secs: u64| Some(base + Duration::from_secs(secs));
    let frames: Vec<Frame> = (0..8)
        .map(|i| {
            let file = format!("{}{i}.jpg", camera::PREFIX);
            write(&dir.path().join(&file), i.to_string());
            Frame { at: at(i).unwrap(), file, oddity: None }
        })
        .collect();
    tests.iter_mut().for_each(|t| t.outcome = TestOutcome::Passed);
    let odd = give_pictures(&mut tests, &[at(0), at(2), at(4)], &[at(2), at(4), at(8)], &frames, dir.path(), &options);
    assert!(odd.is_empty() && tests[0].pictures.is_empty() && tests[1].pictures.is_empty());
    assert_eq!(tests[2].pictures, ["still-bleakfallsbarrow01-090.jpg"]);
    assert_eq!(read(&dir.path().join("still-bleakfallsbarrow01-090.jpg")), "7");
    assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 1);
}
