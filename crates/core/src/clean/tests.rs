use super::*;

const A: &str = "1111111111111111111111111111111111111111111111111111111111111111";
const B: &str = "2222222222222222222222222222222222222222222222222222222222222222";
const C: &str = "3333333333333333333333333333333333333333333333333333333333333333";

fn spec() -> Clean {
    Clean {
        sseedit: "4.1.5f".into(),
        plugins: vec![
            CleanPlugin { plugin: "Update.esm".into(), before: A.into(), after: B.into() },
            CleanPlugin { plugin: "ccbgssse001-fish.esm".into(), before: B.into(), after: C.into() },
        ],
    }
}

#[test]
fn sseedit_numbers_its_builds() {
    assert_eq!(delphi_version("4.1.5f"), Some(4_010_506));
    assert_eq!(delphi_version("4.1.5"), Some(4_010_500));
    assert_eq!(delphi_version("4.0.4a"), Some(4_000_401));
    assert_eq!(delphi_version("4.1"), None);
    assert_eq!(delphi_version("4.1.5F"), None);
    assert_eq!(delphi_version("4.1.5ff"), None);
}

#[test]
fn settings_answer_the_first_start_the_tip_and_the_developer_message() {
    // 2026-12-05 is day 20792 since 1970, 46361 in Delphi's count.
    assert_eq!(delphi_date(20_792), 46_361);
    let text = settings_text("4.1.5f", 46_361);
    assert!(text.contains("[Init]\r\nFirst64Start=0\r\n"));
    assert!(text.contains("[Options]\r\nShowTip=0\r\n"));
    assert!(text.contains("[DeveloperMessage]\r\nLastShownOn=46361\r\nVersion=4010506\r\n"));
    // A version SSEEdit wouldn't number: the message's fallback closes it instead.
    assert!(!settings_text("next", 46_361).contains("DeveloperMessage"));
}

#[test]
fn counts_add_up_every_pass() {
    let log = "\
[00:00] Removing \"Identical to Master\" records from [00] Dawnguard.esm
[Removing \"Identical to Master\" records done]  Processed Records: 30000, Removed Records: 759, Elapsed Time: 00:00
[Undeleting and Disabling References done]  Processed Records: 30000, Undeleted Records: 82, Elapsed Time: 00:00
<Warning: Plugin contains 57 deleted NavMeshes which can not be undeleted>
[Removing \"Identical to Master\" records done]  Processed Records: 29241, Removed Records: 7, Elapsed Time: 00:00
<Warning: Plugin contains 57 deleted NavMeshes which can not be undeleted>
[Removing \"Identical to Master\" records done]  Processed Records: 29234, Removed Records: 0, Elapsed Time: 00:00
";
    assert_eq!(counts(log), (766, 82, 57));
    assert_eq!(counts(""), (0, 0, 0));
}

#[test]
fn clean_table_goes_before_game_and_replaces_itself() {
    let toml = "name = \"T\"\nplugins = [\n  \"A.esp\",\n]\n\n# The game.\n[game]\nid = \"skyrimse\"\n";
    let added = with_clean_table(toml, &spec());
    assert!(added.contains(&format!(
        "]\n\n[clean]\nsseedit = \"4.1.5f\"\nplugins = [\n  {{ plugin = \"Update.esm\", before = \"{A}\", after = \"{B}\" }},\n"
    )));
    let clean_at = added.find("[clean]").unwrap();
    assert!(clean_at < added.find("# The game.").unwrap(), "{added}");
    let parsed: toml::Value = toml::from_str(&added).unwrap();
    assert_eq!(parsed["clean"]["plugins"].as_array().unwrap().len(), 2);

    let mut smaller = spec();
    smaller.plugins.truncate(1);
    let replaced = with_clean_table(&added, &smaller);
    assert_eq!(replaced.matches("[clean]").count(), 1);
    assert!(!replaced.contains("fish"));
    assert!(replaced.contains("# The game.\n[game]"), "{replaced}");
    assert_eq!(with_clean_table(&replaced, &smaller), replaced);

    let crlf = with_clean_table(&toml.replace('\n', "\r\n"), &spec());
    assert!(!crlf.replace("\r\n", "").contains('\n'));
}

#[test]
fn a_state_matches_its_list_or_the_lab_copies() {
    let spec = spec();
    let files = vec![("Update.esm".to_string(), B.to_string()), ("ccbgssse001-fish.esm".to_string(), C.to_string())];
    assert!(state_matches(&State { spec: Some(spec.clone()), files: files.clone() }, &spec));
    // Made for this list, one plugin left as it was: done until the list changes.
    assert!(state_matches(&State { spec: Some(spec.clone()), files: files[..1].to_vec() }, &spec));
    let mut other = spec.clone();
    other.plugins[0].after = C.into();
    assert!(!state_matches(&State { spec: Some(spec.clone()), files: files.clone() }, &other));
    // Made by `curate clean`: exactly the list's copies.
    assert!(state_matches(&State { spec: None, files: files.clone() }, &spec));
    assert!(!state_matches(&State { spec: None, files: files[..1].to_vec() }, &spec));
    assert!(!state_matches(&State { spec: None, files: files.clone() }, &other));
}

#[test]
fn the_status_sees_a_missing_or_stale_cleaning() {
    let dir = tempfile::tempdir().unwrap();
    let layout = Layout::new(dir.path());
    std::fs::create_dir_all(layout.internal()).unwrap();
    let folder = layout.mo2_mods().join(MOD_NAME);
    let spec = spec();
    // A list that cleans nothing, and no mod: current.
    assert!(is_current(&layout, None));
    assert!(!is_current(&layout, Some(&spec)));

    std::fs::create_dir_all(&folder).unwrap();
    std::fs::write(folder.join("Update.esm"), b"x").unwrap();
    std::fs::write(folder.join("ccbgssse001-fish.esm"), b"x").unwrap();
    let files = vec![("Update.esm".to_string(), B.to_string()), ("ccbgssse001-fish.esm".to_string(), C.to_string())];
    write_state(&layout, &State { spec: Some(spec.clone()), files }).unwrap();
    assert!(is_current(&layout, Some(&spec)));
    // The list dropped the cleaning, or changed it: the step must run.
    assert!(!is_current(&layout, None));
    let mut other = spec.clone();
    other.plugins[0].after = C.into();
    assert!(!is_current(&layout, Some(&other)));
    // A copy was deleted by hand.
    std::fs::remove_file(folder.join("Update.esm")).unwrap();
    assert!(!is_current(&layout, Some(&spec)));

    // An install that couldn't clean anything: no mod, and done until the list changes.
    std::fs::remove_dir_all(&folder).unwrap();
    write_state(&layout, &State { spec: Some(spec.clone()), files: vec![] }).unwrap();
    assert!(is_current(&layout, Some(&spec)));
    assert!(is_done(&layout, &spec));
}

#[test]
fn the_stage_follows_each_plugin_of_the_lists_cleaning() {
    let dir = tempfile::tempdir().unwrap();
    let layout = Layout::new(dir.path());
    std::fs::create_dir_all(layout.internal()).unwrap();
    let spec = spec();
    assert_eq!(view(&layout, None), None);
    let fresh = view(&layout, Some(&spec)).unwrap();
    assert!(!fresh.done);
    assert!(fresh.plugins.iter().all(|p| p.state == PluginState::Pending));

    let mut live = Live::start(&layout, &spec);
    live.set("Update.esm", PluginState::Working, None, None);
    let now = view(&layout, Some(&spec)).unwrap();
    assert_eq!((now.plugins[0].state, now.plugins[1].state), (PluginState::Working, PluginState::Pending));

    let counts = Counts { removed: 334, undeleted: 92, navmeshes: 3 };
    live.set("Update.esm", PluginState::Cleaned, Some(counts), None);
    live.skip_rest(SkipReason::Different, None);
    let after = view(&layout, Some(&spec)).unwrap();
    assert_eq!(after.plugins[0].counts, Some(counts));
    assert_eq!((after.plugins[1].state, after.plugins[1].reason), (PluginState::Skipped, Some(SkipReason::Different)));
    let json = serde_json::to_string(&after).unwrap();
    assert!(json.contains("\"state\":\"skipped\"") && json.contains("\"reason\":\"different\""), "{json}");

    // A report for another list is not this one's.
    let mut other = spec.clone();
    other.plugins.truncate(1);
    assert!(view(&layout, Some(&other)).unwrap().plugins.iter().all(|p| p.state == PluginState::Pending));
}

#[test]
fn the_report_lists_what_changed_for_the_toml() {
    let done = |plugin: &str, before: &str, after: &str| Cleaned {
        plugin: plugin.into(),
        before: before.into(),
        after: after.into(),
        removed: 1,
        undeleted: 0,
        navmeshes: 0,
        seconds: 7,
    };
    let report = LabReport {
        sseedit: "4.1.5f".into(),
        cleaned: vec![done("Update.esm", A, B), done("ccbgssse001-fish.esm", B, C)],
        unchanged: vec!["cceejsse005-cave.esm".into()],
        seconds: 20,
    };
    assert_eq!(report.clean(), Some(spec()));
    let empty = LabReport { sseedit: "4.1.5f".into(), cleaned: vec![], unchanged: vec![], seconds: 1 };
    assert_eq!(empty.clean(), None);
}

#[test]
fn find_file_ignores_case() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("Update.esm"), b"x").unwrap();
    assert!(find_file(dir.path(), "update.ESM").is_some());
    assert!(find_file(dir.path(), "Dawnguard.esm").is_none());
}
