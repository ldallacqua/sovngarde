use super::*;
use crate::hardware::{Gpu, Monitor};
use crate::settings::{DisplaySettings, UpscalingSettings};

fn pc(gpu: &str, vendor: u32, width: u32, height: u32, hz: u32, max_hz: u32) -> Hardware {
    Hardware {
        monitor: Some(Monitor { width, height, refresh_rate: hz, max_refresh_rate: max_hz }),
        gpu: Some(Gpu::from_adapter(gpu, vendor, 16000)),
    }
}

fn rtx_4k() -> Hardware {
    pc("NVIDIA GeForce RTX 4080", 0x10DE, 3840, 2160, 144, 144)
}

fn with(display: DisplaySettings, upscaling: UpscalingSettings) -> Settings {
    Settings { display, upscaling, ..Settings::default() }
}

#[test]
fn automatic_settings_on_an_rtx_card_at_4k_144_hz() {
    let plan = plan(&Settings::default(), &rtx_4k());
    assert_eq!((plan.width, plan.height, plan.refresh_rate), (3840, 2160, Some(144)));
    assert_eq!(plan.method, Method::Dlss);
    assert_eq!(plan.quality, Some(UpscaleQuality::Performance));
    assert_eq!((plan.render_width, plan.render_height), (1920, 1080));
    assert_eq!(plan.dlss_preset, Some(DlssPreset::Default));
    assert!(plan.frame_generation && plan.vsync);
    assert_eq!(plan.fps_limit, Some(144));
    assert_eq!(plan.mode, WindowMode::Borderless);
    assert!(plan.notes.is_empty(), "{:?}", plan.notes);
}

#[test]
fn automatic_settings_on_an_amd_card_at_1440p_60_hz() {
    let plan = plan(&Settings::default(), &pc("AMD Radeon RX 6800", 0x1002, 2560, 1440, 60, 165));
    assert_eq!(plan.method, Method::Fsr);
    assert_eq!(plan.quality, Some(UpscaleQuality::Quality));
    assert_eq!((plan.render_width, plan.render_height), (1707, 960));
    assert_eq!(plan.dlss_preset, None);
    assert!(!plan.frame_generation);
    assert_eq!(plan.notes, [Note::FrameGenRefresh { refresh: 60, max: 165 }]);
    assert!(plan.notes[0].message().contains("165 Hz"));
}

#[test]
fn dlss_on_a_card_without_it_falls_back_to_fsr() {
    let settings = with(
        DisplaySettings::default(),
        UpscalingSettings { upscaler: Upscaler::Dlss, ..UpscalingSettings::default() },
    );
    let plan = plan(&settings, &pc("NVIDIA GeForce GTX 1080", 0x10DE, 1920, 1080, 144, 144));
    assert_eq!(plan.method, Method::Fsr);
    assert_eq!(plan.notes, [Note::DlssUnavailable { gpu: Some("NVIDIA GeForce GTX 1080".into()) }]);
}

#[test]
fn exclusive_fullscreen_turns_frame_generation_off() {
    let display = DisplaySettings { mode: WindowMode::Fullscreen, ..DisplaySettings::default() };
    let plan = plan(&with(display, UpscalingSettings::default()), &rtx_4k());
    assert!(!plan.frame_generation);
    assert_eq!(plan.notes, [Note::FrameGenFullscreen]);
    // Turned off by the player: nothing to explain.
    let off = UpscalingSettings { frame_generation: false, ..UpscalingSettings::default() };
    assert!(super::plan(&with(display, off), &rtx_4k()).notes.is_empty());
}

#[test]
fn taa_and_off_render_at_the_full_resolution() {
    for upscaler in [Upscaler::Taa, Upscaler::Off] {
        let settings = with(
            DisplaySettings::default(),
            UpscalingSettings {
                upscaler,
                quality: Some(UpscaleQuality::UltraPerformance),
                ..UpscalingSettings::default()
            },
        );
        let plan = plan(&settings, &rtx_4k());
        assert_eq!(plan.quality, None);
        assert_eq!((plan.render_width, plan.render_height), (3840, 2160));
        assert_eq!(plan.dlss_preset, None);
    }
}

#[test]
fn the_player_resolution_and_quality_win() {
    let display = DisplaySettings { width: Some(2560), height: Some(1440), ..DisplaySettings::default() };
    let upscaling = UpscalingSettings {
        quality: Some(UpscaleQuality::Balanced),
        dlss_preset: DlssPreset::K,
        ..UpscalingSettings::default()
    };
    let plan = plan(&with(display, upscaling), &rtx_4k());
    assert_eq!((plan.width, plan.height), (2560, 1440));
    assert_eq!(plan.quality, Some(UpscaleQuality::Balanced));
    assert_eq!((plan.render_width, plan.render_height), (1506, 847));
    assert_eq!(plan.dlss_preset, Some(DlssPreset::K));
}

#[test]
fn the_frame_rate_cap_follows_the_monitor() {
    let vsync_off = DisplaySettings { vsync: false, ..DisplaySettings::default() };
    assert_eq!(plan(&with(vsync_off, UpscalingSettings::default()), &rtx_4k()).fps_limit, Some(141));
    let capped = DisplaySettings { fps_limit: Some(90), ..vsync_off };
    assert_eq!(plan(&with(capped, UpscalingSettings::default()), &rtx_4k()).fps_limit, Some(90));
}

#[test]
fn unknown_hardware_leaves_the_decisions_to_the_game() {
    let plan = plan(&Settings::default(), &Hardware::default());
    assert_eq!((plan.width, plan.height, plan.refresh_rate, plan.fps_limit), (1920, 1080, None, None));
    assert_eq!(plan.method, Method::Fsr);
    assert!(plan.frame_generation);
    assert_eq!(plan.notes, [Note::GpuUnknown, Note::RefreshUnknown]);
}

#[test]
fn display_tweaks_ini_matches_the_plan() {
    let borderless_no_vsync = DisplaySettings { vsync: false, ..DisplaySettings::default() };
    let text = display_tweaks_ini(&plan(&with(borderless_no_vsync, UpscalingSettings::default()), &rtx_4k()));
    for line in [
        "[Render]",
        "Fullscreen=false",
        "Borderless=true",
        "Resolution=3840x2160",
        "EnableVSync=false",
        "EnableTearing=true",
        "FramerateLimit=141",
    ] {
        assert!(text.contains(&format!("{line}\r\n")), "{line} missing from:\n{text}");
    }
    let fullscreen = DisplaySettings { mode: WindowMode::Fullscreen, vsync: false, ..DisplaySettings::default() };
    let text = display_tweaks_ini(&plan(&with(fullscreen, UpscalingSettings::default()), &rtx_4k()));
    assert!(text.contains("Fullscreen=true\r\n") && text.contains("Borderless=false\r\n"));
    assert!(!text.contains("Resolution=") && text.contains("EnableTearing=false\r\n"));
    let unknown = display_tweaks_ini(&plan(&Settings::default(), &Hardware::default()));
    assert!(!unknown.contains("FramerateLimit"));
}

#[test]
fn community_shaders_keeps_everything_else() {
    let current = json!({
        "Menu": { "Toggle Key": 207 },
        "Upscaling": { "qualityMode": 4, "sharpnessFSR": 0.5, "frameGenerationAllowInMenus": true }
    });
    let settings = Settings::default();
    let merged = merge_cs_settings(&current, &settings, &plan(&settings, &rtx_4k()));
    assert_eq!(merged["Menu"], current["Menu"]);
    let up = &merged["Upscaling"];
    assert_eq!((up["upscaleMethod"].as_u64(), up["upscaleMethodNoDLSS"].as_u64()), (Some(3), Some(2)));
    assert_eq!(up["qualityMode"], 3);
    assert_eq!(up["presetDLSS"], 0);
    assert_eq!(up["frameGenerationMode"], 1);
    assert_eq!(up["sharpnessFSR"], 0.5);
    assert_eq!(up["frameGenerationAllowInMenus"], true);

    let taa = with(
        DisplaySettings::default(),
        UpscalingSettings {
            upscaler: Upscaler::Taa,
            dlss_preset: DlssPreset::M,
            frame_generation: false,
            ..UpscalingSettings::default()
        },
    );
    let merged = merge_cs_settings(&json!([]), &taa, &plan(&taa, &rtx_4k()));
    let up = &merged["Upscaling"];
    assert_eq!((up["upscaleMethod"].as_u64(), up["upscaleMethodNoDLSS"].as_u64()), (Some(1), Some(1)));
    assert!(up.get("qualityMode").is_none());
    assert_eq!((up["presetDLSS"].as_u64(), up["frameGenerationMode"].as_u64()), (Some(4), Some(0)));
}

/// A workspace whose `Curation` profile has Community Shaders, Upscaling and Display Tweaks.
fn workspace() -> (tempfile::TempDir, Layout) {
    let dir = tempfile::tempdir().unwrap();
    let layout = Layout::new(dir.path());
    let file = |rel: &str, text: &str| {
        let path = layout.mo2().join(rel);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    };
    file(
        "profiles/Curation/modlist.txt",
        "# header\r\n+Upscaling - Community Shaders\r\n+Community Shaders\r\n+SSE Display Tweaks\r\n-Base_separator\r\n*DLC: Dawnguard\r\n",
    );
    file("profiles/Curation/SkyrimPrefs.ini", "[Display]\r\niSize W=1920\r\niSize H=1080\r\nbFull Screen=1\r\n");
    file("profiles/Default/modlist.txt", "# header\r\n+SKSE64\r\n");
    file("profiles/Default/SkyrimPrefs.ini", "[Display]\r\niSize W=1920\r\niSize H=1080\r\n");
    file("mods/Community Shaders/SKSE/Plugins/CommunityShaders.dll", "");
    file("mods/Upscaling - Community Shaders/Shaders/Features/Upscaling.ini", "");
    file("mods/SSE Display Tweaks/SKSE/Plugins/SSEDisplayTweaks.dll", "");
    (dir, layout)
}

#[test]
fn apply_writes_the_settings_once_and_absorbs_what_the_game_saved() {
    let (_dir, layout) = workspace();
    let mo2 = layout.mo2();
    // The game saved Community Shaders' settings; under MO2 they landed in overwrite.
    let saved = mo2.join("overwrite").join(CS_SETTINGS);
    std::fs::create_dir_all(saved.parent().unwrap()).unwrap();
    std::fs::write(&saved, r#"{"Menu":{"Toggle Key":207},"Upscaling":{"qualityMode":4,"sharpnessFSR":0.5}}"#).unwrap();

    let applied = apply(&layout, "Curation", &Settings::default(), &rtx_4k()).unwrap();
    assert!(!applied.closed_mo2);
    assert_eq!(
        applied.support,
        ProfileSupport {
            profile: "Curation".into(),
            candidate: true,
            display_tweaks: true,
            community_shaders: true,
            upscaling: true,
            applied_preset: None,
        }
    );
    assert_eq!(
        applied.written,
        [
            "profiles/Curation/SkyrimPrefs.ini",
            "mods/Sovngarde Player Settings/meta.ini",
            "mods/Sovngarde Player Settings/SKSE/Plugins/SSEDisplayTweaks_Custom.ini",
            "mods/Sovngarde Player Settings/SKSE/Plugins/CommunityShaders/SettingsUser.json",
            "profiles/Curation/modlist.txt",
        ]
    );
    let prefs = IniDocument::load(&mo2.join("profiles/Curation/SkyrimPrefs.ini")).unwrap();
    assert_eq!(prefs.get("Display", "iSize W"), Some("3840"));
    assert_eq!((prefs.get("Display", "bFull Screen"), prefs.get("Display", "bBorderless")), (Some("0"), Some("1")));
    let backups: Vec<_> = std::fs::read_dir(layout.backups().join("ini")).unwrap().flatten().collect();
    assert_eq!(backups.len(), 1);
    assert!(backups[0].file_name().to_string_lossy().ends_with(" Curation"));

    assert!(!saved.exists(), "the overwrite copy moves into the player mod");
    let cs: Value =
        serde_json::from_str(&std::fs::read_to_string(layout.mo2_mods().join(PLAYER_MOD).join(CS_SETTINGS)).unwrap())
            .unwrap();
    assert_eq!(cs["Menu"]["Toggle Key"], 207);
    assert_eq!(
        (cs["Upscaling"]["qualityMode"].as_u64(), cs["Upscaling"]["sharpnessFSR"].as_f64()),
        (Some(3), Some(0.5))
    );
    let mods = mo2::read_modlist_in(&mo2.join("profiles/Curation"));
    let names: Vec<_> = mods.iter().filter(|m| m.managed).map(|m| m.name.as_str()).collect();
    assert_eq!(names.last(), Some(&PLAYER_MOD), "lowest priority, below the sections: {names:?}");

    // Nothing changed: nothing is written.
    let again = apply(&layout, "Curation", &Settings::default(), &rtx_4k()).unwrap();
    assert!(again.written.is_empty(), "{:?}", again.written);

    // A new choice only rewrites what it touches.
    let mut settings = Settings::default();
    settings.upscaling.quality = Some(UpscaleQuality::Quality);
    let changed = apply(&layout, "Curation", &settings, &rtx_4k()).unwrap();
    assert_eq!(changed.written, ["mods/Sovngarde Player Settings/SKSE/Plugins/CommunityShaders/SettingsUser.json"]);
}

#[test]
fn a_profile_without_the_mods_only_gets_its_resolution() {
    let (_dir, layout) = workspace();
    let applied = apply(&layout, "Default", &Settings::default(), &rtx_4k()).unwrap();
    assert_eq!(applied.written, ["profiles/Default/SkyrimPrefs.ini"]);
    assert!(!layout.mo2_mods().join(PLAYER_MOD).exists());
    assert!(!mo2::read_modlist_in(&layout.profile()).iter().any(|m| m.name == PLAYER_MOD));
    assert!(apply(&layout, "Missing", &Settings::default(), &rtx_4k()).is_err());
    // Without the game's preset INIs there is no preset to record or switch.
    assert!(applied.rebased_preset.is_none() && recorded_presets(&layout).is_empty());
}

#[test]
fn broken_community_shaders_settings_are_left_alone() {
    let (_dir, layout) = workspace();
    let saved = layout.mo2().join("overwrite").join(CS_SETTINGS);
    std::fs::create_dir_all(saved.parent().unwrap()).unwrap();
    std::fs::write(&saved, "{ not json").unwrap();
    let applied = apply(&layout, "Curation", &Settings::default(), &rtx_4k()).unwrap();
    assert!(saved.is_file());
    assert_eq!(
        applied.plan.notes,
        [Note::CsSettingsUnreadable { path: "overwrite/SKSE/Plugins/CommunityShaders/SettingsUser.json".into() }]
    );
    assert!(!applied.written.iter().any(|w| w.ends_with("SettingsUser.json")));
}

#[test]
fn info_lists_the_profiles_and_what_they_have() {
    let (_dir, layout) = workspace();
    let info = info(&layout, &Settings::default());
    let profiles: Vec<_> = info.profiles.iter().map(|p| (p.profile.as_str(), p.candidate, p.upscaling)).collect();
    assert_eq!(profiles, [("Default", false, false), ("Curation", true, true)]);
}

/// The game's preset INIs, each with its own shadow, grass and decal values.
fn stock_presets(layout: &Layout) {
    let stock = layout.stock_game();
    std::fs::create_dir_all(&stock).unwrap();
    for (file, shadows, grass, decals) in [
        ("Low.ini", 512, 2000, 10),
        ("Medium.ini", 1024, 3000, 50),
        ("High.ini", 2048, 3500, 100),
        ("Ultra.ini", 4096, 7000, 1000),
    ] {
        let text = format!(
            "[Display]
iShadowMapResolution={shadows}
fShadowDistance={}.0000
[Grass]
fGrassStartFadeDistance={grass}.0000
[Decals]
uMaxDecals={decals}
",
            shadows * 2
        );
        std::fs::write(stock.join(file), text).unwrap();
    }
}

#[test]
fn a_new_preset_is_applied_when_the_game_starts() {
    let (_dir, layout) = workspace();
    stock_presets(&layout);
    // Built from High by the ini step, with the high-quality shadows tweak on and mouse acceleration off.
    let path = layout.profile().join("SkyrimPrefs.ini");
    std::fs::write(
        &path,
        "[Display]
iSize W=1920
iSize H=1080
iShadowMapResolution=4096
fShadowDistance=8000.0000
[Grass]
         fGrassStartFadeDistance=3500.0000
[Decals]
uMaxDecals=100
[Controls]
bMouseAcceleration=0
",
    )
    .unwrap();
    record_preset(&layout, "Default", GraphicsPreset::High).unwrap();
    let low = Settings { graphics_preset: GraphicsPreset::Low, ..Settings::default() };

    // Picked, not applied yet: the screen says it applies at the next start.
    let pending = info(&layout, &low);
    assert_eq!(
        (pending.plan.preset, pending.profiles[0].applied_preset),
        (GraphicsPreset::Low, Some(GraphicsPreset::High))
    );

    let applied = apply(&layout, "Default", &low, &rtx_4k()).unwrap();
    assert_eq!(applied.rebased_preset, Some(GraphicsPreset::Low));
    assert_eq!(applied.written, ["profiles/Default/SkyrimPrefs.ini"]);
    let prefs = IniDocument::load(&path).unwrap();
    assert_eq!(prefs.get("Grass", "fGrassStartFadeDistance"), Some("2000.0000"));
    assert_eq!(prefs.get("Decals", "uMaxDecals"), Some("10"));
    // The tweak that is on keeps its values; so do the resolution and the other settings.
    assert_eq!(prefs.get("Display", "iShadowMapResolution"), Some("4096"));
    assert_eq!(prefs.get("Display", "fShadowDistance"), Some("8000.0000"));
    assert_eq!(prefs.get("Display", "iSize W"), Some("3840"));
    assert_eq!(prefs.get("Controls", "bMouseAcceleration"), Some("0"));
    assert_eq!(applied_preset(&layout, "Default"), Some(GraphicsPreset::Low));

    // Applied once: the next start changes nothing.
    let again = apply(&layout, "Default", &low, &rtx_4k()).unwrap();
    assert!(again.written.is_empty() && again.rebased_preset.is_none(), "{:?}", again.written);

    // Auto follows the card: 16 GB gets Ultra.
    let auto = apply(&layout, "Default", &Settings::default(), &rtx_4k()).unwrap();
    assert_eq!((auto.plan.preset, auto.rebased_preset), (GraphicsPreset::Ultra, Some(GraphicsPreset::Ultra)));
    assert_eq!(IniDocument::load(&path).unwrap().get("Decals", "uMaxDecals"), Some("1000"));
}

#[test]
fn a_profile_from_before_the_record_is_matched_by_its_values() {
    let (_dir, layout) = workspace();
    stock_presets(&layout);
    // Curation's SkyrimPrefs.ini has Medium's values, and nothing is recorded.
    let path = layout.mo2().join("profiles/Curation/SkyrimPrefs.ini");
    std::fs::write(
        &path,
        "[Display]
iShadowMapResolution=1024
fShadowDistance=2048.0000
[Grass]
fGrassStartFadeDistance=3000.0000
",
    )
    .unwrap();
    assert_eq!(applied_preset(&layout, "Curation"), Some(GraphicsPreset::Medium));

    let medium = Settings { graphics_preset: GraphicsPreset::Medium, ..Settings::default() };
    let applied = apply(&layout, "Curation", &medium, &rtx_4k()).unwrap();
    assert_eq!(applied.rebased_preset, None);
    assert_eq!(recorded_presets(&layout).get("Curation"), Some(&GraphicsPreset::Medium));
    assert_eq!(IniDocument::load(&path).unwrap().get("Grass", "fGrassStartFadeDistance"), Some("3000.0000"));
}
