//! User settings, shared by the desktop app and the CLI.
//!
//! Stored as JSON at `%APPDATA%\Sovngarde\settings.json`. Set the
//! `SOVNGARDE_CONFIG_DIR` environment variable to use another folder (tests, sandboxes).

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::constants::APP_NAME;
use crate::error::IoContext;
use crate::hardware::{self, Gpu};
use crate::nexus::NexusAccount;
use crate::{Error, Result};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct Settings {
    /// Folder that holds the Stock Game, MO2 and everything else Sovngarde manages.
    pub workspace_root: PathBuf,
    /// Use this Skyrim folder instead of auto-detecting the Steam install.
    pub game_path_override: Option<PathBuf>,
    /// How the 1.5.97 depots are downloaded: the Steam app's console (no sign-in) or
    /// DepotDownloader with a QR or username sign-in.
    pub steam_login: SteamLogin,
    /// Only used with [`SteamLogin::Username`]. The password is typed by the user
    /// directly into DepotDownloader's console — Sovngarde never sees it.
    pub steam_username: Option<String>,
    /// Graphics preset used as the base for `SkyrimPrefs.ini`.
    pub graphics_preset: GraphicsPreset,
    pub display: DisplaySettings,
    /// Community Shaders' Upscaling: method, quality and frame generation. Written each time
    /// Sovngarde starts the game (see `graphics.rs`).
    pub upscaling: UpscalingSettings,
    /// The NSFW switch: whether the mod list installs adult mods (for example CBBE
    /// instead of CBBE NeverNude). The AI follows it too. Off by default. Not wired
    /// into the installer yet; the starter list has no adult variants.
    pub allow_adult_content: bool,
    /// UI language (`en-US` or `pt-BR`). `None` = follow the system language.
    pub language: Option<String>,
    /// The connected Nexus Mods account (public profile only; the API key itself
    /// lives in Windows Credential Manager, never in this file).
    pub nexus: Option<NexusAccount>,
    /// The player's choice for each of the list's options (`crate::listoptions`), by option id. A missing one is
    /// on Auto: Sovngarde picks it.
    pub list_options: BTreeMap<String, String>,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            workspace_root: default_workspace_root(),
            game_path_override: None,
            steam_login: SteamLogin::SteamConsole,
            steam_username: None,
            graphics_preset: GraphicsPreset::Auto,
            display: DisplaySettings::default(),
            upscaling: UpscalingSettings::default(),
            allow_adult_content: false,
            language: None,
            nexus: None,
            list_options: BTreeMap::new(),
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "kebab-case")]
pub enum SteamLogin {
    /// The Steam client's console (`download_depot`): it is already signed in, so there
    /// is no sign-in at all. See `steam_console.rs`.
    #[default]
    SteamConsole,
    /// DepotDownloader; scan a QR code with the Steam mobile app. No password involved.
    Qr,
    /// Username + password + Steam Guard, typed into DepotDownloader's console.
    Username,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
pub enum GraphicsPreset {
    /// Picked from the graphics card's memory: see [`GraphicsPreset::for_gpu`].
    #[default]
    Auto,
    Low,
    Medium,
    High,
    Ultra,
}

impl GraphicsPreset {
    /// The preset Auto picks for a card. The game's own presets are light for today's cards, so
    /// the rule only steps down on cards with little memory. No card read: High.
    pub fn for_gpu(gpu: Option<&Gpu>) -> GraphicsPreset {
        match gpu.map(|g| g.vram_mb) {
            None => GraphicsPreset::High,
            Some(mb) if mb >= 7000 => GraphicsPreset::Ultra,
            Some(mb) if mb >= 3500 => GraphicsPreset::High,
            Some(mb) if mb >= 1800 => GraphicsPreset::Medium,
            Some(_) => GraphicsPreset::Low,
        }
    }

    /// The preset itself, or for Auto the one it picks for `gpu`.
    pub fn resolve(self, gpu: Option<&Gpu>) -> GraphicsPreset {
        match self {
            GraphicsPreset::Auto => GraphicsPreset::for_gpu(gpu),
            other => other,
        }
    }

    /// The preset itself, or for Auto the one it picks for this PC's card.
    pub fn concrete(self) -> GraphicsPreset {
        match self {
            GraphicsPreset::Auto => GraphicsPreset::for_gpu(hardware::gpu_cached()),
            other => other,
        }
    }

    /// Name of the preset INI shipped in the game folder (Auto: the one it picks for this PC).
    pub fn ini_file_name(self) -> &'static str {
        match self {
            GraphicsPreset::Auto => self.concrete().ini_file_name(),
            GraphicsPreset::Low => "Low.ini",
            GraphicsPreset::Medium => "Medium.ini",
            GraphicsPreset::High => "High.ini",
            GraphicsPreset::Ultra => "Ultra.ini",
        }
    }

    /// The four presets the game ships, from lowest to highest.
    pub const CONCRETE: [GraphicsPreset; 4] =
        [GraphicsPreset::Low, GraphicsPreset::Medium, GraphicsPreset::High, GraphicsPreset::Ultra];
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "kebab-case")]
pub enum WindowMode {
    Fullscreen,
    #[default]
    Borderless,
    Windowed,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", default)]
pub struct DisplaySettings {
    /// `None` = the primary monitor's resolution.
    pub width: Option<u32>,
    pub height: Option<u32>,
    pub mode: WindowMode,
    /// Wait for the monitor's refresh, so the picture never tears.
    pub vsync: bool,
    /// Frames per second cap. `None` = automatic: the monitor's refresh rate (3 below it
    /// without VSync, which keeps variable refresh rate monitors in range).
    pub fps_limit: Option<u32>,
}

impl Default for DisplaySettings {
    fn default() -> Self {
        Self { width: None, height: None, mode: WindowMode::default(), vsync: true, fps_limit: None }
    }
}

/// The upscaler Community Shaders' Upscaling uses.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "kebab-case")]
pub enum Upscaler {
    /// DLSS on an NVIDIA RTX card, FSR on any other.
    #[default]
    Auto,
    Dlss,
    Fsr,
    /// Temporal anti-aliasing at the full resolution: no upscaling.
    Taa,
    /// No upscaling and no anti-aliasing.
    Off,
}

/// How far below the output resolution DLSS or FSR renders. Community Shaders has no
/// "Ultra Quality" mode.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub enum UpscaleQuality {
    /// The full resolution, anti-aliased (DLAA with DLSS).
    NativeAa,
    Quality,
    Balanced,
    Performance,
    UltraPerformance,
}

/// The DLSS model preset. `Default` lets DLSS pick the one NVIDIA recommends for the quality mode.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "kebab-case")]
pub enum DlssPreset {
    #[default]
    Default,
    J,
    K,
    L,
    M,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", default)]
pub struct UpscalingSettings {
    pub upscaler: Upscaler,
    /// `None` = automatic: Performance from 4K up, Quality below.
    pub quality: Option<UpscaleQuality>,
    pub dlss_preset: DlssPreset,
    /// AMD FSR 3 frame generation. It only runs in borderless or windowed mode, at 120 Hz or more.
    pub frame_generation: bool,
}

impl Default for UpscalingSettings {
    fn default() -> Self {
        Self { upscaler: Upscaler::Auto, quality: None, dlss_preset: DlssPreset::Default, frame_generation: true }
    }
}

pub fn default_workspace_root() -> PathBuf {
    let drive = std::env::var("SystemDrive").unwrap_or_else(|_| "C:".to_string());
    PathBuf::from(format!("{drive}\\")).join("Games").join(APP_NAME)
}

pub fn config_dir() -> PathBuf {
    if let Some(dir) = std::env::var_os("SOVNGARDE_CONFIG_DIR") {
        return PathBuf::from(dir);
    }
    dirs::config_dir().unwrap_or_else(|| PathBuf::from(".")).join(APP_NAME)
}

pub fn settings_path() -> PathBuf {
    config_dir().join("settings.json")
}

/// Load settings, falling back to defaults when the file is missing or invalid.
pub fn load() -> Settings {
    std::fs::read_to_string(settings_path()).ok().and_then(|raw| serde_json::from_str(&raw).ok()).unwrap_or_default()
}

/// Load settings, optionally pointing them at another workspace folder.
pub fn load_for(workspace: Option<&Path>) -> Settings {
    let mut settings = load();
    if let Some(root) = workspace {
        settings.workspace_root = root.to_path_buf();
    }
    settings
}

pub fn save(settings: &Settings) -> Result<()> {
    let path = settings_path();
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).at(parent)?;
    }
    let json = serde_json::to_string_pretty(settings)?;
    std::fs::write(&path, json).at(&path)
}

/// Keys accepted by [`apply_key`] (CLI `config set`, MCP `update_setting`).
pub const KEYS: [&str; 16] = [
    "workspace-root",
    "game-path",
    "steam-login",
    "steam-username",
    "graphics-preset",
    "display-width",
    "display-height",
    "window-mode",
    "vsync",
    "fps-limit",
    "upscaler",
    "upscale-quality",
    "dlss-preset",
    "frame-generation",
    "allow-adult-content",
    "language",
];

/// Change one setting from a string value. Empty values clear optional settings.
pub fn apply_key(settings: &mut Settings, key: &str, value: &str) -> Result<()> {
    let value = value.trim();
    let optional = |v: &str| (!v.is_empty() && !v.eq_ignore_ascii_case("auto")).then(|| v.to_string());
    let boolean = |v: &str| match v.to_ascii_lowercase().as_str() {
        "true" | "yes" | "on" | "1" => Ok(true),
        "false" | "no" | "off" | "0" => Ok(false),
        _ => Err(Error::Other(format!("'{key}' expects true or false"))),
    };
    let dimension = |v: &str| -> Result<Option<u32>> {
        match optional(v) {
            None => Ok(None),
            Some(v) => v
                .parse::<u32>()
                .ok()
                .filter(|n| (320..=16384).contains(n))
                .map(Some)
                .ok_or_else(|| Error::Other(format!("'{key}' expects a number of pixels or 'auto'"))),
        }
    };
    match key {
        "workspace-root" if !value.is_empty() => settings.workspace_root = PathBuf::from(value),
        "game-path" => settings.game_path_override = optional(value).map(PathBuf::from),
        "steam-login" => {
            settings.steam_login = match value {
                "steam-console" => SteamLogin::SteamConsole,
                "qr" => SteamLogin::Qr,
                "username" => SteamLogin::Username,
                other => {
                    return Err(Error::Other(format!("unknown steam-login '{other}' (steam-console | qr | username)")));
                }
            }
        }
        "steam-username" => settings.steam_username = optional(value),
        "graphics-preset" => {
            settings.graphics_preset = match value.to_ascii_lowercase().as_str() {
                "auto" => GraphicsPreset::Auto,
                "low" => GraphicsPreset::Low,
                "medium" => GraphicsPreset::Medium,
                "high" => GraphicsPreset::High,
                "ultra" => GraphicsPreset::Ultra,
                _ => return Err(Error::Other("graphics-preset expects Auto, Low, Medium, High or Ultra".into())),
            }
        }
        "display-width" => settings.display.width = dimension(value)?,
        "display-height" => settings.display.height = dimension(value)?,
        "window-mode" => {
            settings.display.mode = match value.to_ascii_lowercase().as_str() {
                "fullscreen" => WindowMode::Fullscreen,
                "borderless" => WindowMode::Borderless,
                "windowed" => WindowMode::Windowed,
                _ => return Err(Error::Other("window-mode expects fullscreen, borderless or windowed".into())),
            }
        }
        "vsync" => settings.display.vsync = boolean(value)?,
        "fps-limit" => {
            settings.display.fps_limit = match optional(value) {
                None => None,
                Some(v) => Some(
                    v.parse::<u32>()
                        .ok()
                        .filter(|n| (30..=500).contains(n))
                        .ok_or_else(|| Error::Other("fps-limit expects 30 to 500 or 'auto'".into()))?,
                ),
            }
        }
        "upscaler" => {
            settings.upscaling.upscaler = match value.to_ascii_lowercase().as_str() {
                "auto" => Upscaler::Auto,
                "dlss" => Upscaler::Dlss,
                "fsr" => Upscaler::Fsr,
                "taa" => Upscaler::Taa,
                "off" | "none" => Upscaler::Off,
                _ => return Err(Error::Other("upscaler expects auto, dlss, fsr, taa or off".into())),
            }
        }
        "upscale-quality" => {
            settings.upscaling.quality = match value.to_ascii_lowercase().as_str() {
                "auto" | "" => None,
                "native-aa" => Some(UpscaleQuality::NativeAa),
                "quality" => Some(UpscaleQuality::Quality),
                "balanced" => Some(UpscaleQuality::Balanced),
                "performance" => Some(UpscaleQuality::Performance),
                "ultra-performance" => Some(UpscaleQuality::UltraPerformance),
                _ => {
                    return Err(Error::Other(
                        "upscale-quality expects auto, native-aa, quality, balanced, performance or ultra-performance"
                            .into(),
                    ));
                }
            }
        }
        "dlss-preset" => {
            settings.upscaling.dlss_preset = match value.to_ascii_lowercase().as_str() {
                "default" | "auto" | "" => DlssPreset::Default,
                "j" => DlssPreset::J,
                "k" => DlssPreset::K,
                "l" => DlssPreset::L,
                "m" => DlssPreset::M,
                _ => return Err(Error::Other("dlss-preset expects default, j, k, l or m".into())),
            }
        }
        "frame-generation" => settings.upscaling.frame_generation = boolean(value)?,
        "allow-adult-content" => settings.allow_adult_content = boolean(value)?,
        "language" => {
            settings.language = match optional(value) {
                None => None,
                Some(v) if v.eq_ignore_ascii_case("en-US") => Some("en-US".into()),
                Some(v) if v.eq_ignore_ascii_case("pt-BR") => Some("pt-BR".into()),
                Some(v) => return Err(Error::Other(format!("unsupported language '{v}' (en-US | pt-BR | auto)"))),
            }
        }
        other => return Err(Error::Other(format!("unknown setting '{other}'. Known: {}", KEYS.join(", ")))),
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn older_settings_files_get_the_new_defaults() {
        let s: Settings =
            serde_json::from_str(r#"{"display":{"width":null,"height":null,"mode":"fullscreen"}}"#).unwrap();
        assert_eq!(s.display.mode, WindowMode::Fullscreen);
        assert!(s.display.vsync && s.display.fps_limit.is_none());
        assert_eq!(s.upscaling, UpscalingSettings::default());
        assert!(s.upscaling.frame_generation);
    }

    #[test]
    fn apply_key_parses_values() {
        let mut s = Settings::default();
        apply_key(&mut s, "graphics-preset", "ultra").unwrap();
        apply_key(&mut s, "display-width", "2560").unwrap();
        apply_key(&mut s, "display-height", "auto").unwrap();
        apply_key(&mut s, "window-mode", "Windowed").unwrap();
        apply_key(&mut s, "allow-adult-content", "yes").unwrap();
        apply_key(&mut s, "language", "pt-br").unwrap();
        assert_eq!(s.graphics_preset, GraphicsPreset::Ultra);
        assert_eq!(s.display.width, Some(2560));
        assert_eq!(s.display.height, None);
        assert_eq!(s.display.mode, WindowMode::Windowed);
        assert!(s.allow_adult_content);
        assert_eq!(s.language.as_deref(), Some("pt-BR"));
        assert!(apply_key(&mut s, "display-width", "12").is_err());
        apply_key(&mut s, "upscaler", "FSR").unwrap();
        apply_key(&mut s, "upscale-quality", "ultra-performance").unwrap();
        apply_key(&mut s, "dlss-preset", "k").unwrap();
        apply_key(&mut s, "frame-generation", "off").unwrap();
        apply_key(&mut s, "vsync", "false").unwrap();
        apply_key(&mut s, "fps-limit", "141").unwrap();
        assert_eq!(s.upscaling.upscaler, Upscaler::Fsr);
        assert_eq!(s.upscaling.quality, Some(UpscaleQuality::UltraPerformance));
        assert_eq!(s.upscaling.dlss_preset, DlssPreset::K);
        assert!(!s.upscaling.frame_generation && !s.display.vsync);
        assert_eq!(s.display.fps_limit, Some(141));
        apply_key(&mut s, "upscale-quality", "auto").unwrap();
        apply_key(&mut s, "fps-limit", "auto").unwrap();
        assert_eq!((s.upscaling.quality, s.display.fps_limit), (None, None));
        assert!(apply_key(&mut s, "upscale-quality", "ultra-quality").is_err());
        assert!(apply_key(&mut s, "fps-limit", "5").is_err());
        assert!(apply_key(&mut s, "nope", "1").is_err());
        apply_key(&mut s, "graphics-preset", "Auto").unwrap();
        assert_eq!(s.graphics_preset, GraphicsPreset::Auto);
    }

    #[test]
    fn auto_preset_follows_the_cards_memory() {
        let card = |mb| Gpu::from_adapter("Some card", 0x10DE, mb);
        let auto = |mb| GraphicsPreset::Auto.resolve(Some(&card(mb)));
        assert_eq!(auto(24_560), GraphicsPreset::Ultra);
        assert_eq!(auto(8_192), GraphicsPreset::Ultra);
        assert_eq!(auto(6_144), GraphicsPreset::High);
        assert_eq!(auto(4_096), GraphicsPreset::High);
        assert_eq!(auto(2_048), GraphicsPreset::Medium);
        assert_eq!(auto(128), GraphicsPreset::Low);
        assert_eq!(GraphicsPreset::Auto.resolve(None), GraphicsPreset::High);
        assert_eq!(GraphicsPreset::Low.resolve(Some(&card(24_560))), GraphicsPreset::Low);
        assert_ne!(GraphicsPreset::Auto.concrete(), GraphicsPreset::Auto);
        // Settings saved before Auto existed keep their preset; new ones start on Auto.
        let old: Settings = serde_json::from_str(r#"{"graphicsPreset":"Ultra"}"#).unwrap();
        assert_eq!(old.graphics_preset, GraphicsPreset::Ultra);
        assert_eq!(Settings::default().graphics_preset, GraphicsPreset::Auto);
    }
}
