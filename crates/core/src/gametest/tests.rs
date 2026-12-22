use super::*;

const SKSE: &str = r"SKSE64 runtime: initialize (version = 2.0.20 01050610 01DD82311D149F64, os = 6.2 (9200))
plugin directory = C:\Games\Sovngarde\Stock Game\Data\SKSE\Plugins\
checking plugin C:\Games\Sovngarde\Stock Game\Data\SKSE\Plugins\\BackportedESLSupport.dll
plugin 1 allocated 128 bytes from branch pool
plugin C:\Games\Sovngarde\Stock Game\Data\SKSE\Plugins\\BackportedESLSupport.dll (00000001 BackportedESLSupport 01040000) loaded correctly (handle 1)
checking plugin C:\Games\Sovngarde\Stock Game\Data\SKSE\Plugins\\po3_Tweaks.dll
plugin C:\Games\Sovngarde\Stock Game\Data\SKSE\Plugins\\po3_Tweaks.dll (00000001 powerofthree's Tweaks 00000001) loaded correctly (handle 5)
checking plugin C:\Games\Sovngarde\Stock Game\Data\SKSE\Plugins\\NewerOnly.dll
plugin C:\Games\Sovngarde\Stock Game\Data\SKSE\Plugins\\NewerOnly.dll (00000001 NewerOnly 00000001) reported as incompatible during query
checking plugin C:\Games\Sovngarde\Stock Game\Data\SKSE\Plugins\\msdia140.dll
plugin C:\Games\Sovngarde\Stock Game\Data\SKSE\Plugins\\msdia140.dll does not appear to be an SKSE plugin
checking plugin C:\Games\Sovngarde\Stock Game\Data\SKSE\Plugins\\Silent.dll
init complete
dispatch message (8) to plugin listeners
";

#[test]
fn reads_which_skse_plugins_loaded() {
    // msdia140.dll, a library Crash Logger brings along, isn't a plugin and is left out.
    let plugins = plugin_loads(SKSE);
    let summary: Vec<(&str, bool)> = plugins.iter().map(|p| (p.file.as_str(), p.loaded)).collect();
    assert_eq!(
        summary,
        [("BackportedESLSupport.dll", true), ("po3_Tweaks.dll", true), ("NewerOnly.dll", false), ("Silent.dll", false)]
    );
    assert_eq!(plugins[1].name.as_deref(), Some("powerofthree's Tweaks"));
    assert_eq!(
        plugins[2].message.as_deref(),
        Some("plugin NewerOnly.dll (00000001 NewerOnly 00000001) reported as incompatible during query")
    );
    assert_eq!(plugins[3].message, None);
    assert!(SKSE.contains(MAIN_MENU_MARK));
}

#[test]
fn finds_errors_and_warnings_in_each_log_format() {
    let text = "\
[17:21:23.466] [12084] [I] CommunityShaders v2-0-2-0
[17:21:23.648] [12084] [E] Legacy FullScreenBlur stage-count opcode contexts do not match
[17:21:31.931] [12084] [W] [I18n] No supplemental CJK font path candidates for locale display 'es'
[17:21:31.931] [12084] [W] [I18n] No supplemental CJK font path candidates for locale display 'es'
[2026-12-03 17:21:23.644] [log] [critical] ENB is not loaded, TerrainHelper for ENB is disabled. If you use Community Shaders this message is okay.
[2026-12-03 17:21:23.644] [log] [error] Could not read settings
[2026-12-03 17:21:23.434][memory_access_errors.h:108 ][I]: installed misc memory access error fixes
[17:21:32:311][info] Grass Cache is Disabled
[Window] Ghosting disabled
plain line without brackets
";
    let found = issues("CommunityShaders.log", text);
    let summary: Vec<(Level, &str, usize)> = found.iter().map(|i| (i.level, i.text.as_str(), i.count)).collect();
    assert_eq!(
        summary,
        [
            (Level::Error, "Legacy FullScreenBlur stage-count opcode contexts do not match", 1),
            (Level::Warning, "[I18n] No supplemental CJK font path candidates for locale display 'es'", 2),
            (Level::Error, "Could not read settings", 1),
        ]
    );
}

#[test]
fn knows_when_community_shaders_is_compiling() {
    let compiling = "[17:21:23.671] [1] [I] Disk cache outdated: feature validation failed\n\
                     [17:22:30.392] [2] [I] [ShaderTiming] Very slow 15432ms | remaining=2997\n";
    assert!(shaders_compiling(compiling));
    assert_eq!(shader_seconds(compiling), None);
    let done = format!("{compiling}[17:23:37.178] [3] [I] Saved disk cache info (plugin version: 2-0-2-0)\n");
    assert!(!shaders_compiling(&done));
    assert_eq!(shader_seconds(&done), Some(134));
    assert!(!shaders_compiling("[17:21:23.466] [1] [I] CommunityShaders v2-0-2-0\n"));
    let overnight = "[23:59:50.000] [1] [I] Disk cache outdated\n[00:00:20.000] [1] [I] Saved disk cache info\n";
    assert_eq!(shader_seconds(overnight), Some(30));
}

/// Installed features' versions, by `Shaders\Features` INI name.
fn features(installed: &[(&str, &str)]) -> impl Fn(&str) -> Option<String> {
    let installed: Vec<(String, String)> =
        installed.iter().map(|(n, v)| (n.to_ascii_lowercase(), (*v).into())).collect();
    move |name| installed.iter().find(|(n, _)| *n == name.to_ascii_lowercase()).map(|(_, v)| v.clone())
}

#[test]
fn knows_when_community_shaders_cache_is_current() {
    // As Community Shaders 2.0.5 writes it: Horizon Fix is installed but off without its plugin, and Effects11
    // isn't installed.
    let info = IniDocument::parse(
        "\u{feff}[Cache]\r\nPluginVersion = 2-0-5-0\r\n\r\n\r\n[TruePBR]\r\nEnabled = true\r\nVersion = 1-3-0\r\n\r\n\r\n\
         [HorizonFix]\r\nEnabled = false\r\nVersion = 1-1-0\r\n\r\n\r\n[Effects11]\r\nEnabled = false\r\nVersion = \r\n",
    );
    let now = [("TruePBR", "1-3-0"), ("HorizonFix", "1-1-0")];
    assert!(shader_cache_current(&info, "2-0-5-0", &features(&now)));
    // Horizon Fix removed: it was off anyway.
    assert!(shader_cache_current(&info, "2-0-5-0", &features(&[("TruePBR", "1-3-0")])));

    // A new Community Shaders.
    assert!(!shader_cache_current(&info, "2-0-6-0", &features(&now)));
    // A feature updated, removed, or installed.
    assert!(!shader_cache_current(&info, "2-0-5-0", &features(&[("TruePBR", "1-4-0"), ("HorizonFix", "1-1-0")])));
    assert!(!shader_cache_current(&info, "2-0-5-0", &features(&[("HorizonFix", "1-1-0")])));
    let effects = [("TruePBR", "1-3-0"), ("HorizonFix", "1-1-0"), ("Effects11", "1-0-0")];
    assert!(!shader_cache_current(&info, "2-0-5-0", &features(&effects)));
    // An off feature with another version installed.
    assert!(!shader_cache_current(&info, "2-0-5-0", &features(&[("TruePBR", "1-3-0"), ("HorizonFix", "1-2-0")])));
    // No cache yet.
    assert!(!shader_cache_current(&IniDocument::default(), "2-0-5-0", &features(&now)));
}

#[test]
fn groups_new_overwrite_files_by_folder() {
    let then = SystemTime::UNIX_EPOCH;
    let later = then + Duration::from_secs(60);
    let before: BTreeMap<String, (u64, SystemTime)> =
        [("SKSE/Plugins/po3_Tweaks.ini".to_owned(), (10, then)), ("kept.txt".to_owned(), (5, then))].into();
    let after: BTreeMap<String, (u64, SystemTime)> = [
        ("SKSE/Plugins/po3_Tweaks.ini".to_owned(), (12, later)),
        ("kept.txt".to_owned(), (5, then)),
        ("ShaderCache/Lighting/a.pso".to_owned(), (300, later)),
        ("ShaderCache/b.bin".to_owned(), (200, later)),
        ("SKSE/Plugins/CommunityShaders/UnifiedWaterCache/Tamriel_cache.wc".to_owned(), (40, later)),
        ("Root/d3dx9_42.log".to_owned(), (1, later)),
        ("textures/water/flowmaps/Tamriel-Flowmap.91.53.43.26.dds".to_owned(), (30, later)),
        ("textures/stray.dds".to_owned(), (2, later)),
    ]
    .into();
    let groups: Vec<(String, usize, usize, u64, bool)> =
        changes(&before, &after).into_iter().map(|g| (g.path, g.new, g.changed, g.bytes, g.cache)).collect();
    assert_eq!(
        groups,
        [
            ("ShaderCache/".to_owned(), 2, 0, 500, true),
            ("SKSE/Plugins/CommunityShaders/".to_owned(), 1, 0, 40, true),
            ("textures/water/flowmaps/".to_owned(), 1, 0, 30, true),
            ("SKSE/Plugins/po3_Tweaks.ini".to_owned(), 0, 1, 12, false),
            ("textures/".to_owned(), 1, 0, 2, false),
            ("Root/".to_owned(), 1, 0, 1, false),
        ]
    );
}

#[test]
fn the_verdict_weighs_what_was_found() {
    let loaded = PluginLoad { file: "A.dll".into(), name: Some("A".into()), loaded: true, message: None };
    let failed = PluginLoad { loaded: false, name: None, ..loaded.clone() };
    let error = LogIssue { log: "A.log".into(), level: Level::Error, text: "boom".into(), count: 1 };
    let warning = LogIssue { level: Level::Warning, ..error.clone() };
    let files = OverwriteGroup { path: "Root/".into(), new: 3, changed: 0, bytes: 9, cache: false };
    let rewritten = OverwriteGroup { new: 0, changed: 3, ..files.clone() };
    let cache = OverwriteGroup { path: "ShaderCache/".into(), cache: true, ..files.clone() };
    let ok = std::slice::from_ref(&loaded);
    use Outcome::*;
    assert_eq!(verdict(MainMenu, ok, std::slice::from_ref(&warning), &[], &[], false), Verdict::Passed);
    assert_eq!(verdict(MainMenu, ok, std::slice::from_ref(&error), &[], &[], false), Verdict::Warnings);
    assert_eq!(verdict(MainMenu, ok, &[], &[], std::slice::from_ref(&files), false), Verdict::Warnings);
    assert_eq!(verdict(MainMenu, ok, &[], &[], std::slice::from_ref(&rewritten), false), Verdict::Passed);
    assert_eq!(verdict(MainMenu, ok, &[], &[], std::slice::from_ref(&cache), false), Verdict::Passed);
    assert_eq!(verdict(MainMenu, ok, &[], &[], &[], true), Verdict::Warnings);
    assert_eq!(verdict(MainMenu, &[loaded.clone(), failed], &[], &[], &[], false), Verdict::Failed);
    assert_eq!(verdict(MainMenu, ok, &[], &["crash-2026.log".into()], &[], false), Verdict::Failed);
    for outcome in [NotStarted, QuitBeforeMenu, QuitAtMenu, NoMenu] {
        assert_eq!(verdict(outcome, ok, &[], &[], &[], false), Verdict::Failed);
    }
}

#[test]
fn opens_only_logs_inside_the_log_folder() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::create_dir(dir.path().join("Plugins")).unwrap();
    std::fs::write(dir.path().join("skse64.log"), "").unwrap();
    std::fs::write(dir.path().join("Plugins/A.log"), "").unwrap();
    assert_eq!(inside(dir.path(), "skse64.log"), Some(dir.path().join("skse64.log")));
    assert_eq!(inside(dir.path(), "Plugins/A.log"), Some(dir.path().join("Plugins/A.log")));
    for refused in
        ["missing.log", "Plugins", "", "../skse64.log", "Plugins/../skse64.log", "C:/Windows/win.ini", "/etc/hosts"]
    {
        assert_eq!(inside(dir.path(), refused), None, "{refused}");
    }
}

#[test]
fn keeps_the_latest_reports_per_build() {
    let dir = tempfile::tempdir().unwrap();
    let layout = Layout::new(dir.path());
    assert_eq!(latest(&layout, Build::Candidate), None);
    let start = Local::now();
    let report = |minutes: i64, build: Build| Report {
        build,
        profile: build.profile().to_owned(),
        started_at: start + chrono::Duration::minutes(minutes),
        outcome: Outcome::MainMenu,
        verdict: Verdict::Passed,
        main_menu_secs: Some(minutes as u64),
        shaders_secs: None,
        settled: true,
        forced_close: false,
        total_secs: 60,
        plugins: Vec::new(),
        issues: Vec::new(),
        crash_logs: Vec::new(),
        overwrite: Vec::new(),
    };
    for minutes in 0..(KEEP as i64 + 3) {
        save(&layout, &report(minutes, Build::Candidate)).unwrap();
    }
    save(&layout, &report(0, Build::List)).unwrap();
    assert_eq!(saved(&layout, LAB_PROFILE).len(), KEEP);
    assert_eq!(latest(&layout, Build::Candidate).and_then(|r| r.main_menu_secs), Some(KEEP as u64 + 2));
    assert_eq!(latest(&layout, Build::List).map(|r| r.build), Some(Build::List));
}
