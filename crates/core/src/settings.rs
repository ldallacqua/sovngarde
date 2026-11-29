//! User settings, shared by the desktop app and the CLI.
//!
//! Stored as JSON at `%APPDATA%\Sovngarde\settings.json`. Set the
//! `SOVNGARDE_CONFIG_DIR` environment variable to use another folder (tests, sandboxes).

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::constants::APP_NAME;
use crate::error::IoContext;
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
    /// The NSFW switch: whether the mod list installs adult mods (for example CBBE
    /// instead of CBBE NeverNude). The AI follows it too. Off by default. Not wired
    /// into the installer yet; the starter list has no adult variants.
    pub allow_adult_content: bool,
    /// UI language (`en-US` or `pt-BR`). `None` = follow the system language.
    pub language: Option<String>,
    /// The connected Nexus Mods account (public profile only; the API key itself
    /// lives in Windows Credential Manager, never in this file).
    pub nexus: Option<NexusAccount>,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            workspace_root: default_workspace_root(),
            game_path_override: None,
            steam_login: SteamLogin::SteamConsole,
            steam_username: None,
            graphics_preset: GraphicsPreset::High,
            display: DisplaySettings::default(),
            allow_adult_content: false,
            language: None,
            nexus: None,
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
    Low,
    Medium,
    #[default]
    High,
    Ultra,
}

impl GraphicsPreset {
    /// Name of the preset INI shipped in the game folder.
    pub fn ini_file_name(self) -> &'static str {
        match self {
            GraphicsPreset::Low => "Low.ini",
            GraphicsPreset::Medium => "Medium.ini",
            GraphicsPreset::High => "High.ini",
            GraphicsPreset::Ultra => "Ultra.ini",
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "kebab-case")]
pub enum WindowMode {
    Fullscreen,
    #[default]
    Borderless,
    Windowed,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct DisplaySettings {
    /// `None` = use the primary monitor's resolution (detected by the frontend).
    pub width: Option<u32>,
    pub height: Option<u32>,
    pub mode: WindowMode,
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
pub const KEYS: [&str; 10] = [
    "workspace-root",
    "game-path",
    "steam-login",
    "steam-username",
    "graphics-preset",
    "display-width",
    "display-height",
    "window-mode",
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
                "low" => GraphicsPreset::Low,
                "medium" => GraphicsPreset::Medium,
                "high" => GraphicsPreset::High,
                "ultra" => GraphicsPreset::Ultra,
                _ => return Err(Error::Other("graphics-preset expects Low, Medium, High or Ultra".into())),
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
        assert!(apply_key(&mut s, "nope", "1").is_err());
    }
}
