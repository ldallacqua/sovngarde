//! Graphics settings: resolution, window mode, VSync and frame rate cap, and Community Shaders'
//! Upscaling (DLSS, FSR or TAA, the quality mode, the DLSS preset and frame generation).
//!
//! Sovngarde decides from the player's choices and the PC ([`crate::hardware`]), and writes the
//! result every time it starts the game, for the profile it starts ([`apply`], called by
//! `launch::play` and `launch::play_candidate`):
//!
//! | File | What Sovngarde sets |
//! |---|---|
//! | `<profile>/SkyrimPrefs.ini` | `[Display]` resolution and window mode. Backed up first. |
//! | `SKSE/Plugins/SSEDisplayTweaks_Custom.ini` | Window mode, resolution, VSync, tearing and the frame rate cap. SSE Display Tweaks reads it after its own INI, so its values win. |
//! | `SKSE/Plugins/CommunityShaders/SettingsUser.json` | The `Upscaling` keys below. Everything else stays as the player set it in game (END). A list option picks its preset pack, once ([`use_pack`]). |
//!
//! The last two live in the MO2 mod [`PLAYER_MOD`], enabled at the lowest priority of the profiles
//! that have the mods they configure. Community Shaders saves with a temporary file and a rename, so
//! under MO2 its saves land in `overwrite`: before it writes, Sovngarde moves that copy into
//! [`PLAYER_MOD`], so changes made in game are kept and both profiles share them.
//!
//! Upscaling keys (Community Shaders 2.0, `Upscaling.cpp`): `upscaleMethod` (0 none, 1 TAA, 2 FSR,
//! 3 DLSS) is used on cards with DLSS, `upscaleMethodNoDLSS` on the others; `qualityMode` (0 native
//! AA, 1 Quality, 2 Balanced, 3 Performance, 4 Ultra Performance); `presetDLSS` (0 default, then
//! J, K, L, M); `frameGenerationMode` (0 or 1). Frame generation only starts in a windowed swap chain
//! (borderless or windowed) on a monitor at 120 Hz or more; Community Shaders checks both at launch.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::time::Duration;

use serde::Serialize;
use serde_json::{Value, json};

use crate::constants::{LAB_PROFILE, MO2_PROFILE};
use crate::error::IoContext;
use crate::hardware::{self, Hardware};
use crate::ini::IniDocument;
use crate::settings::{DlssPreset, GraphicsPreset, Settings, UpscaleQuality, Upscaler, WindowMode};
use crate::workspace::Layout;
use crate::{Error, Result, launch, mo2, tweaks};

/// The MO2 mod that holds the player's settings files.
pub const PLAYER_MOD: &str = "Sovngarde Player Settings";
/// `notes` in [`PLAYER_MOD`]'s meta.ini.
const PLAYER_MOD_NOTE: &str = "Sovngarde player settings: rewritten each time Sovngarde starts the game. Change \
                               them in Sovngarde (Game options).";
/// Frame generation needs at least this refresh rate.
pub const FRAME_GEN_MIN_HZ: u32 = 120;

const DISPLAY_TWEAKS_DLL: &str = "SKSE/Plugins/SSEDisplayTweaks.dll";
const DISPLAY_TWEAKS_CUSTOM: &str = "SKSE/Plugins/SSEDisplayTweaks_Custom.ini";
const COMMUNITY_SHADERS_DLL: &str = "SKSE/Plugins/CommunityShaders.dll";
/// Community Shaders counts a feature as installed when its INI is there.
const UPSCALING_INI: &str = "Shaders/Features/Upscaling.ini";
pub(crate) const CS_SETTINGS: &str = "SKSE/Plugins/CommunityShaders/SettingsUser.json";
const MO2_CLOSE_TIMEOUT: Duration = Duration::from_secs(15);

/// The upscaler that will run.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Method {
    Dlss,
    Fsr,
    Taa,
    Off,
}

/// Why the plan differs from what the player picked, or what Sovngarde couldn't check.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "code", rename_all = "kebab-case", rename_all_fields = "camelCase")]
pub enum Note {
    /// DLSS was picked, but the card isn't an NVIDIA RTX: Community Shaders uses FSR.
    DlssUnavailable { gpu: Option<String> },
    /// The graphics card couldn't be read. The plan says FSR; Community Shaders still picks DLSS on RTX cards.
    GpuUnknown,
    /// Frame generation doesn't run in exclusive fullscreen.
    FrameGenFullscreen,
    /// Frame generation needs 120 Hz. `max`: the best the monitor offers at this resolution.
    FrameGenRefresh { refresh: u32, max: u32 },
    /// The refresh rate couldn't be read: Community Shaders decides about frame generation at launch.
    RefreshUnknown,
    /// Community Shaders' `SettingsUser.json` isn't valid JSON, so Sovngarde left it alone.
    CsSettingsUnreadable { path: String },
}

impl Note {
    pub fn message(&self) -> String {
        match self {
            Note::DlssUnavailable { gpu } => format!(
                "DLSS needs an NVIDIA RTX card{}: Community Shaders uses FSR instead.",
                gpu.as_deref().map(|g| format!(" ({g} isn't one)")).unwrap_or_default()
            ),
            Note::GpuUnknown => {
                "The graphics card couldn't be read: shown as FSR. Community Shaders still uses DLSS on an RTX card."
                    .into()
            }
            Note::FrameGenFullscreen => {
                "Frame generation doesn't run in exclusive fullscreen: pick borderless or windowed.".into()
            }
            Note::FrameGenRefresh { refresh, max } if *max >= FRAME_GEN_MIN_HZ => format!(
                "Frame generation needs {FRAME_GEN_MIN_HZ} Hz. Windows runs the monitor at {refresh} Hz; it can do {max} \
                 Hz (Windows Settings > Display > Advanced display)."
            ),
            Note::FrameGenRefresh { refresh, .. } => {
                format!("Frame generation needs a {FRAME_GEN_MIN_HZ} Hz monitor; this one runs at {refresh} Hz.")
            }
            Note::RefreshUnknown => {
                "The monitor's refresh rate couldn't be read: Community Shaders turns frame generation on at launch if it \
                 runs at 120 Hz or more."
                    .into()
            }
            Note::CsSettingsUnreadable { path } => format!(
                "{path} isn't valid JSON, so Sovngarde didn't change it. Delete it and Community Shaders makes a new one."
            ),
        }
    }
}

/// What the game will run with: the player's choices, resolved against the PC.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Plan {
    /// The output resolution.
    pub width: u32,
    pub height: u32,
    /// The monitor's refresh rate, when Windows reports it.
    pub refresh_rate: Option<u32>,
    pub mode: WindowMode,
    pub vsync: bool,
    /// The frame rate cap SSE Display Tweaks applies. `None`: its own default (240).
    pub fps_limit: Option<u32>,
    pub method: Method,
    /// DLSS and FSR only.
    pub quality: Option<UpscaleQuality>,
    /// The resolution the game renders at before upscaling.
    pub render_width: u32,
    pub render_height: u32,
    /// DLSS only.
    pub dlss_preset: Option<DlssPreset>,
    /// Frame generation will run: wanted, not exclusive fullscreen, and 120 Hz or more.
    pub frame_generation: bool,
    /// The game preset `SkyrimPrefs.ini` is built from (Auto resolved for the card).
    pub preset: GraphicsPreset,
    pub notes: Vec<Note>,
}

/// The quality mode "automatic" picks: Performance from 4K up (what NVIDIA and AMD recommend
/// there), Quality below (Community Shaders' default).
pub fn auto_quality(height: u32) -> UpscaleQuality {
    if height >= 2160 { UpscaleQuality::Performance } else { UpscaleQuality::Quality }
}

/// The render resolution of a quality mode, as a share of the output on each axis. DLSS and FSR
/// use the same ratios.
pub fn render_scale(quality: UpscaleQuality) -> f64 {
    match quality {
        UpscaleQuality::NativeAa => 1.0,
        UpscaleQuality::Quality => 1.0 / 1.5,
        UpscaleQuality::Balanced => 1.0 / 1.7,
        UpscaleQuality::Performance => 0.5,
        UpscaleQuality::UltraPerformance => 1.0 / 3.0,
    }
}

pub fn plan(settings: &Settings, hardware: &Hardware) -> Plan {
    let display = &settings.display;
    let upscaling = &settings.upscaling;
    let monitor = hardware.monitor;
    let width = display.width.or(monitor.map(|m| m.width)).unwrap_or(1920);
    let height = display.height.or(monitor.map(|m| m.height)).unwrap_or(1080);
    let refresh_rate = monitor.map(|m| m.refresh_rate);
    let mut notes = Vec::new();

    let dlss = hardware.gpu.as_ref().map(|g| g.dlss);
    let method = match upscaling.upscaler {
        Upscaler::Auto => match dlss {
            Some(true) => Method::Dlss,
            Some(false) => Method::Fsr,
            None => {
                notes.push(Note::GpuUnknown);
                Method::Fsr
            }
        },
        Upscaler::Dlss if dlss == Some(false) => {
            notes.push(Note::DlssUnavailable { gpu: hardware.gpu.as_ref().map(|g| g.name.clone()) });
            Method::Fsr
        }
        Upscaler::Dlss => Method::Dlss,
        Upscaler::Fsr => Method::Fsr,
        Upscaler::Taa => Method::Taa,
        Upscaler::Off => Method::Off,
    };
    let quality =
        matches!(method, Method::Dlss | Method::Fsr).then(|| upscaling.quality.unwrap_or_else(|| auto_quality(height)));
    let scale = quality.map(render_scale).unwrap_or(1.0);
    let render = |n: u32| ((f64::from(n) * scale).round() as u32).max(1);

    let frame_generation = if !upscaling.frame_generation {
        false
    } else if display.mode == WindowMode::Fullscreen {
        notes.push(Note::FrameGenFullscreen);
        false
    } else {
        match monitor {
            Some(m) if m.refresh_rate < FRAME_GEN_MIN_HZ => {
                notes.push(Note::FrameGenRefresh { refresh: m.refresh_rate, max: m.max_refresh_rate });
                false
            }
            Some(_) => true,
            None => {
                notes.push(Note::RefreshUnknown);
                true
            }
        }
    };
    let fps_limit =
        display.fps_limit.or_else(|| refresh_rate.map(|r| if display.vsync { r } else { r.saturating_sub(3).max(30) }));

    Plan {
        width,
        height,
        refresh_rate,
        mode: display.mode,
        vsync: display.vsync,
        fps_limit,
        method,
        quality,
        render_width: render(width),
        render_height: render(height),
        dlss_preset: (method == Method::Dlss).then_some(upscaling.dlss_preset),
        frame_generation,
        preset: settings.graphics_preset.resolve(hardware.gpu.as_ref()),
        notes,
    }
}

/// The game preset each profile's `SkyrimPrefs.ini` was last built from (profile → preset), so a
/// new choice is applied the next time the game starts.
fn presets_file(layout: &Layout) -> PathBuf {
    layout.internal().join("applied-presets.json")
}

fn recorded_presets(layout: &Layout) -> BTreeMap<String, GraphicsPreset> {
    std::fs::read_to_string(presets_file(layout))
        .ok()
        .and_then(|raw| serde_json::from_str(&raw).ok())
        .unwrap_or_default()
}

/// Remember that `profile`'s `SkyrimPrefs.ini` is built from `preset`.
pub fn record_preset(layout: &Layout, profile: &str, preset: GraphicsPreset) -> Result<()> {
    let mut presets = recorded_presets(layout);
    if presets.get(profile) == Some(&preset) {
        return Ok(());
    }
    presets.insert(profile.to_string(), preset);
    let path = presets_file(layout);
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).at(parent)?;
    }
    std::fs::write(&path, serde_json::to_string_pretty(&presets)? + "\n").at(&path)
}

/// The game preset a profile's `SkyrimPrefs.ini` uses: as recorded, or else the one its values are
/// closest to. `None` when it has no `SkyrimPrefs.ini` or the game folder has no preset INIs.
pub fn applied_preset(layout: &Layout, profile: &str) -> Option<GraphicsPreset> {
    let path = profile_dir(layout, profile).join("SkyrimPrefs.ini");
    if !path.is_file() {
        return None;
    }
    if let Some(preset) = recorded_presets(layout).get(profile) {
        return Some(*preset);
    }
    tweaks::closest_preset(layout, &IniDocument::load(&path).ok()?)
}

/// The mods a profile has that the graphics settings configure.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProfileSupport {
    pub profile: String,
    /// The release candidate (the curation lab's profile), not the installed list.
    pub candidate: bool,
    pub display_tweaks: bool,
    pub community_shaders: bool,
    pub upscaling: bool,
    /// The game preset its `SkyrimPrefs.ini` uses now. When it isn't the plan's, the plan's is
    /// applied the next time the game starts.
    pub applied_preset: Option<GraphicsPreset>,
}

fn profile_dir(layout: &Layout, profile: &str) -> PathBuf {
    layout.mo2().join("profiles").join(profile)
}

pub fn support(layout: &Layout, profile: &str) -> ProfileSupport {
    let mods = mo2::read_modlist_in(&profile_dir(layout, profile));
    let has = |file: &str| {
        mods.iter()
            .filter(|m| m.enabled && m.managed && !m.separator && m.name != PLAYER_MOD)
            .any(|m| layout.mo2_mods().join(&m.name).join(file).is_file())
    };
    ProfileSupport {
        profile: profile.to_string(),
        candidate: profile == LAB_PROFILE,
        display_tweaks: has(DISPLAY_TWEAKS_DLL),
        community_shaders: has(COMMUNITY_SHADERS_DLL),
        upscaling: has(UPSCALING_INI),
        applied_preset: applied_preset(layout, profile),
    }
}

/// Everything the Game options screen shows: the PC, the plan and what each profile has.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GraphicsInfo {
    pub hardware: Hardware,
    pub plan: Plan,
    /// The installed list, then the release candidate when there is one. Profiles MO2 doesn't have yet are left out.
    pub profiles: Vec<ProfileSupport>,
    /// The game preset Auto picks for this card, whichever preset is chosen.
    pub auto_preset: GraphicsPreset,
}

pub fn info(layout: &Layout, settings: &Settings) -> GraphicsInfo {
    let hardware = hardware::detect();
    let plan = plan(settings, &hardware);
    let profiles = [MO2_PROFILE, LAB_PROFILE]
        .into_iter()
        .filter(|p| profile_dir(layout, p).join("modlist.txt").is_file())
        .map(|p| support(layout, p))
        .collect();
    let auto_preset = GraphicsPreset::for_gpu(hardware.gpu.as_ref());
    GraphicsInfo { hardware, plan, profiles, auto_preset }
}

/// `SSEDisplayTweaks_Custom.ini` for a plan.
pub fn display_tweaks_ini(plan: &Plan) -> String {
    let fullscreen = plan.mode == WindowMode::Fullscreen;
    let mut lines = vec![
        "; Written by Sovngarde each time it starts the game. Change these in Sovngarde (Game options).".to_string(),
        "; SSE Display Tweaks reads this file after SSEDisplayTweaks.ini, so these values win.".into(),
        String::new(),
        "[Render]".into(),
        format!("Fullscreen={fullscreen}"),
        format!("Borderless={}", plan.mode == WindowMode::Borderless),
    ];
    if !fullscreen {
        lines.push(format!("Resolution={}x{}", plan.width, plan.height));
    }
    lines.push(format!("EnableVSync={}", plan.vsync));
    // VSync off in borderless and windowed mode needs tearing allowed (DXGI flip model).
    lines.push(format!("EnableTearing={}", !plan.vsync && !fullscreen));
    if let Some(fps) = plan.fps_limit {
        lines.push(format!("FramerateLimit={fps}"));
    }
    lines.join("\r\n") + "\r\n"
}

/// `current` (Community Shaders' `SettingsUser.json`) with the `Upscaling` keys Sovngarde owns set.
/// Every other key stays.
pub fn merge_cs_settings(current: &Value, settings: &Settings, plan: &Plan) -> Value {
    let mut root = current.as_object().cloned().unwrap_or_default();
    let section = root.entry("Upscaling").or_insert_with(|| json!({}));
    if !section.is_object() {
        *section = json!({});
    }
    let upscaling = section.as_object_mut().expect("an object, set just above");
    // The first is used on cards with DLSS, the second on the others.
    let (method, without_dlss) = match settings.upscaling.upscaler {
        Upscaler::Auto | Upscaler::Dlss => (3, 2),
        Upscaler::Fsr => (2, 2),
        Upscaler::Taa => (1, 1),
        Upscaler::Off => (0, 0),
    };
    upscaling.insert("upscaleMethod".into(), json!(method));
    upscaling.insert("upscaleMethodNoDLSS".into(), json!(without_dlss));
    if let Some(quality) = plan.quality {
        let mode = match quality {
            UpscaleQuality::NativeAa => 0,
            UpscaleQuality::Quality => 1,
            UpscaleQuality::Balanced => 2,
            UpscaleQuality::Performance => 3,
            UpscaleQuality::UltraPerformance => 4,
        };
        upscaling.insert("qualityMode".into(), json!(mode));
    }
    let preset = match settings.upscaling.dlss_preset {
        DlssPreset::Default => 0,
        DlssPreset::J => 1,
        DlssPreset::K => 2,
        DlssPreset::L => 3,
        DlssPreset::M => 4,
    };
    upscaling.insert("presetDLSS".into(), json!(preset));
    // The player's wish; Community Shaders checks the window mode and refresh rate itself at launch.
    upscaling.insert("frameGenerationMode".into(), json!(u32::from(settings.upscaling.frame_generation)));
    Value::Object(root)
}

/// Where Community Shaders looks for preset packs, one folder per pack.
const CS_PACKS: &str = "SKSE/Plugins/CommunityShaders/Presets";
/// The packs Community Shaders' features bring. It applies the first one it finds, once, on a first start
/// (`UnifiedPresetCatalog::ApplyDefaultPackIfNew`, 2.0.8), so one of these in use isn't the player's choice.
const CS_DEFAULT_PACKS: [&str; 2] = ["Default Physical Sky", "Default Post Processing"];

/// `current` (Community Shaders' `SettingsUser.json`) with the preset pack `pack` in use, as its Presets page would
/// save it. `manifest` is the pack's own JSON file. `None` when `pack` is in use already or the player picked
/// another one.
pub fn use_pack(current: &Value, pack: &str, manifest: &Value) -> Option<Value> {
    let is_default = |id: &str| CS_DEFAULT_PACKS.contains(&id);
    let presets = &current["Presets"];
    let active = presets["activePackId"].as_str().unwrap_or_default();
    let baselines: Vec<&str> =
        presets["baselinePackIds"].as_array().into_iter().flatten().filter_map(Value::as_str).collect();
    if !(active.is_empty() || is_default(active)) || !baselines.iter().all(|id| is_default(id)) {
        return None;
    }
    let mut root = current.as_object().cloned().unwrap_or_default();
    let mut section = presets.as_object().cloned().unwrap_or_default();
    let revision = section.get("pipelineRevision").and_then(Value::as_u64).unwrap_or(0);
    section.insert("activePackId".into(), json!(pack));
    section.insert("baselinePackIds".into(), json!([pack]));
    // Without these, the next start would take the features' packs for new ones.
    section.insert("defaultPacksSeen".into(), json!(CS_DEFAULT_PACKS));
    section.insert("pipeline".into(), json!("PostProcessing"));
    section.insert("pipelineRevision".into(), json!(revision + 1));
    root.insert("Presets".into(), Value::Object(section));
    // The features the pack needs, which may be off by default.
    if let Some(toggles) = manifest["disableAtBoot"].as_object() {
        let boot = root.entry("Disable at Boot").or_insert_with(|| json!({}));
        if !boot.is_object() {
            *boot = json!({});
        }
        let boot = boot.as_object_mut().expect("an object, set just above");
        boot.extend(toggles.iter().filter(|(_, v)| v.is_boolean()).map(|(k, v)| (k.clone(), v.clone())));
    }
    Some(Value::Object(root))
}

/// The list's preset packs this workspace already got. Each is picked once, so the player's later choice stays.
fn packs_file(layout: &Layout) -> PathBuf {
    layout.internal().join("shader-packs.json")
}

fn given_packs(layout: &Layout) -> Vec<String> {
    std::fs::read_to_string(packs_file(layout)).ok().and_then(|raw| serde_json::from_str(&raw).ok()).unwrap_or_default()
}

/// The files to write to put the list's preset pack in use: the player's settings, when they change, and the record
/// that says the pack was given. Empty when it was given before, when no folder in `mods` (the profile's enabled
/// mods) has the pack, or when the player's settings aren't in [`PLAYER_MOD`] yet: Play puts them there first.
pub(crate) fn pack_files(layout: &Layout, mods: &[PathBuf], pack: &str) -> Result<Vec<(PathBuf, String)>> {
    let mut given = given_packs(layout);
    let player = layout.mo2_mods().join(PLAYER_MOD);
    let settings = player.join(CS_SETTINGS);
    let saved_since = layout.mo2().join("overwrite").join(CS_SETTINGS).is_file();
    if given.iter().any(|p| p == pack) || !mods.contains(&player) || saved_since {
        return Ok(Vec::new());
    }
    let manifest = mods.iter().map(|m| m.join(CS_PACKS).join(pack).join(format!("{pack}.json"))).find(|p| p.is_file());
    let Some(Ok(Some(manifest))) = manifest.map(|p| read_json(&p)) else { return Ok(Vec::new()) };
    let Ok(current) = read_json(&settings) else { return Ok(Vec::new()) };
    let mut files = Vec::new();
    if let Some(changed) = use_pack(&current.unwrap_or_else(|| json!({})), pack, &manifest) {
        files.push((settings, serde_json::to_string_pretty(&changed)? + "\n"));
    }
    given.push(pack.to_string());
    files.push((packs_file(layout), serde_json::to_string_pretty(&given)? + "\n"));
    Ok(files)
}

/// What [`apply`] did.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Applied {
    pub profile: String,
    pub plan: Plan,
    pub support: ProfileSupport,
    /// Files written, relative to the MO2 folder. Empty when everything already matched.
    pub written: Vec<String>,
    /// Mod Organizer 2 was open and closed first.
    pub closed_mo2: bool,
    /// `SkyrimPrefs.ini` was switched to this game preset (the player picked another one).
    pub rebased_preset: Option<GraphicsPreset>,
}

/// `Ok(None)` for a missing file; `Err` for one that isn't a JSON object.
fn read_json(path: &Path) -> std::result::Result<Option<Value>, ()> {
    match std::fs::read_to_string(path) {
        Err(_) => Ok(None),
        Ok(text) => match serde_json::from_str::<Value>(text.trim_start_matches('\u{feff}')) {
            Ok(value) if value.is_object() => Ok(Some(value)),
            _ => Err(()),
        },
    }
}

/// Write the graphics settings for `profile` (a folder under `MO2/profiles`). Only files whose
/// content changes are written. MO2 rebuilds its view of the mods only when it starts, so when
/// something changes while it is open, it is closed first, the way its close button does.
pub fn apply(layout: &Layout, profile: &str, settings: &Settings, hardware: &Hardware) -> Result<Applied> {
    let dir = profile_dir(layout, profile);
    if !dir.join("modlist.txt").is_file() {
        return Err(Error::Precondition(format!("MO2 has no profile named '{profile}'.")));
    }
    let mut plan = plan(settings, hardware);
    let support = support(layout, profile);
    let mo2 = layout.mo2();
    let rel = |path: &Path| path.strip_prefix(&mo2).unwrap_or(path).to_string_lossy().replace('\\', "/");

    let prefs_path = dir.join("SkyrimPrefs.ini");
    let mut prefs = None;
    let mut rebased_preset = None;
    let mut record = None;
    if prefs_path.is_file() {
        let mut doc = IniDocument::load(&prefs_path)?;
        let mut changed = false;
        // A preset picked after the INIs were made: switch the graphics values now.
        match support.applied_preset {
            Some(current) if current != plan.preset => {
                if let Some(rebased) = tweaks::rebase_prefs(layout, &mut doc, plan.preset) {
                    changed |= rebased;
                    rebased_preset = Some(plan.preset);
                    record = Some(plan.preset);
                }
            }
            Some(current) => record = Some(current),
            None => {}
        }
        changed |= tweaks::set_display(&mut doc, plan.width, plan.height, plan.mode);
        if changed {
            prefs = Some(doc);
        }
    }

    let mod_dir = layout.mo2_mods().join(PLAYER_MOD);
    let mut files: Vec<(PathBuf, String)> = Vec::new();
    let mut absorbed: Option<PathBuf> = None;
    if support.display_tweaks {
        let path = mod_dir.join(DISPLAY_TWEAKS_CUSTOM);
        let text = display_tweaks_ini(&plan);
        if std::fs::read_to_string(&path).ok().as_deref() != Some(text.as_str()) {
            files.push((path, text));
        }
    }
    if support.community_shaders {
        let in_mod = mod_dir.join(CS_SETTINGS);
        let in_overwrite = mo2.join("overwrite").join(CS_SETTINGS);
        let from_overwrite = in_overwrite.is_file();
        let source = if from_overwrite { &in_overwrite } else { &in_mod };
        match read_json(source) {
            Err(()) => plan.notes.push(Note::CsSettingsUnreadable { path: rel(source) }),
            Ok(current) => {
                let current = current.unwrap_or_else(|| json!({}));
                let merged =
                    if support.upscaling { merge_cs_settings(&current, settings, &plan) } else { current.clone() };
                let on_disk = read_json(&in_mod).ok().flatten();
                if from_overwrite || (on_disk.as_ref() != Some(&merged) && merged != json!({})) {
                    files.push((in_mod, serde_json::to_string_pretty(&merged)? + "\n"));
                    absorbed = from_overwrite.then_some(in_overwrite);
                }
            }
        }
    }
    let needs_mod = support.display_tweaks || support.community_shaders;
    let meta = mod_dir.join("meta.ini");
    let write_meta = needs_mod && !meta.is_file();
    let enable = needs_mod && !mo2::read_modlist_in(&dir).iter().any(|m| m.enabled && m.name == PLAYER_MOD);

    let changes = prefs.is_some() || !files.is_empty() || write_meta || enable;
    let mut closed_mo2 = false;
    if changes && launch::mo2_running(layout) {
        launch::close_mo2(layout, MO2_CLOSE_TIMEOUT);
        if launch::mo2_running(layout) {
            return Err(Error::Precondition(
                "Mod Organizer 2 is open and didn't close. Close it and start the game again: Sovngarde writes the \
                 graphics settings first."
                    .into(),
            ));
        }
        closed_mo2 = true;
    }

    let mut written = Vec::new();
    if let Some(doc) = prefs {
        tweaks::backup_inis_in(layout, &dir)?;
        doc.save(&prefs_path)?;
        written.push(rel(&prefs_path));
    }
    if write_meta {
        std::fs::create_dir_all(&mod_dir).at(&mod_dir)?;
        let text = format!(
            "[General]\r\nmodid=0\r\nversion=\r\nnewestVersion=\r\ncategory=\r\ninstallationFile=\r\nnotes={PLAYER_MOD_NOTE}\r\n"
        );
        std::fs::write(&meta, text).at(&meta)?;
        written.push(rel(&meta));
    }
    for (path, text) in files {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).at(parent)?;
        }
        std::fs::write(&path, text).at(&path)?;
        written.push(rel(&path));
    }
    if let Some(path) = absorbed {
        std::fs::remove_file(&path).at(&path)?;
    }
    if enable && mo2::ensure_enabled_at_bottom(&dir, PLAYER_MOD)? {
        written.push(rel(&dir.join("modlist.txt")));
    }
    if let Some(preset) = record {
        record_preset(layout, profile, preset)?;
    }
    Ok(Applied { profile: profile.to_string(), plan, support, written, closed_mo2, rebased_preset })
}

#[cfg(test)]
mod tests;
