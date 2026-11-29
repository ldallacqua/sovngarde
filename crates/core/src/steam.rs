//! Steam discovery: install root, library folders and app manifests.
//!
//! Sovngarde only ever *reads* from the Steam installation. The game is copied
//! into the workspace before anything is modified.

use std::path::{Path, PathBuf};

use serde::Serialize;

use crate::constants::SKYRIM_SE_APP_ID;

/// Steam install folder, from the registry with sensible fallbacks.
pub fn steam_root() -> Option<PathBuf> {
    #[cfg(windows)]
    {
        use winreg::RegKey;
        use winreg::enums::{HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE};

        let from_hkcu = RegKey::predef(HKEY_CURRENT_USER)
            .open_subkey("Software\\Valve\\Steam")
            .and_then(|k| k.get_value::<String, _>("SteamPath"))
            .ok();
        let from_hklm = RegKey::predef(HKEY_LOCAL_MACHINE)
            .open_subkey("SOFTWARE\\WOW6432Node\\Valve\\Steam")
            .and_then(|k| k.get_value::<String, _>("InstallPath"))
            .ok();
        for candidate in [from_hkcu, from_hklm].into_iter().flatten() {
            let path = PathBuf::from(candidate.replace('/', "\\"));
            if path.join("steamapps").is_dir() {
                return Some(path);
            }
        }
    }
    let fallback = PathBuf::from("C:\\Program Files (x86)\\Steam");
    fallback.join("steamapps").is_dir().then_some(fallback)
}

/// All Steam library folders (each contains a `steamapps` directory).
pub fn library_folders(steam_root: &Path) -> Vec<PathBuf> {
    let mut libraries = vec![steam_root.to_path_buf()];
    let vdf_path = steam_root.join("steamapps").join("libraryfolders.vdf");
    if let Ok(raw) = std::fs::read_to_string(&vdf_path)
        && let Some(root) = vdf::parse(&raw)
        && let Some(folders) = root.get("libraryfolders")
    {
        for (_, entry) in folders.entries() {
            if let Some(path) = entry.get("path").and_then(|p| p.as_str()) {
                let path = PathBuf::from(path.replace("\\\\", "\\"));
                if !libraries
                    .iter()
                    .any(|l| crate::workspace::is_within(l, &path) && crate::workspace::is_within(&path, l))
                {
                    libraries.push(path);
                }
            }
        }
    }
    libraries
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SteamApp {
    pub app_id: u32,
    pub name: String,
    pub library: PathBuf,
    pub install_path: PathBuf,
    pub build_id: Option<String>,
    pub installed_depots: Vec<u32>,
    /// Raw `StateFlags` from the app manifest (4 = fully installed).
    pub state_flags: Option<u32>,
}

impl SteamApp {
    /// Steam reports the app as fully installed with no pending update.
    pub fn is_fully_installed(&self) -> bool {
        self.state_flags.is_none_or(|f| f == 4)
    }
}

pub fn find_app(app_id: u32) -> Option<SteamApp> {
    let root = steam_root()?;
    for library in library_folders(&root) {
        let manifest = library.join("steamapps").join(format!("appmanifest_{app_id}.acf"));
        let Ok(raw) = std::fs::read_to_string(&manifest) else { continue };
        let Some(doc) = vdf::parse(&raw) else { continue };
        let Some(state) = doc.get("AppState") else { continue };
        let Some(install_dir) = state.get("installdir").and_then(|v| v.as_str()) else { continue };
        let install_path = library.join("steamapps").join("common").join(install_dir);
        if !install_path.is_dir() {
            continue;
        }
        let installed_depots = state
            .get("InstalledDepots")
            .map(|d| d.entries().iter().filter_map(|(k, _)| k.parse().ok()).collect())
            .unwrap_or_default();
        return Some(SteamApp {
            app_id,
            name: state.get("name").and_then(|v| v.as_str()).unwrap_or("Unknown").to_string(),
            library: library.clone(),
            install_path,
            build_id: state.get("buildid").and_then(|v| v.as_str()).map(str::to_string),
            installed_depots,
            state_flags: state.get("StateFlags").and_then(|v| v.as_str()).and_then(|v| v.parse().ok()),
        });
    }
    None
}

pub fn find_skyrim_se() -> Option<SteamApp> {
    find_app(SKYRIM_SE_APP_ID)
}

/// Steam writes its PID to the registry while running.
pub fn is_steam_running() -> bool {
    #[cfg(windows)]
    {
        use winreg::RegKey;
        use winreg::enums::HKEY_CURRENT_USER;
        return RegKey::predef(HKEY_CURRENT_USER)
            .open_subkey("Software\\Valve\\Steam\\ActiveProcess")
            .and_then(|k| k.get_value::<u32, _>("pid"))
            .map(|pid| pid != 0)
            .unwrap_or(false);
    }
    #[allow(unreachable_code)]
    false
}

/// Start Steam minimized to the tray. Skyrim needs it running to launch.
pub fn start_steam() -> bool {
    let Some(root) = steam_root() else { return false };
    std::process::Command::new(root.join("steam.exe")).arg("-silent").spawn().is_ok()
}

/// Minimal parser for Valve's KeyValues text format (`.vdf` / `.acf`).
pub mod vdf {
    #[derive(Debug, Clone, PartialEq)]
    pub enum Value {
        Str(String),
        Obj(Vec<(String, Value)>),
    }

    impl Value {
        /// Case-insensitive child lookup.
        pub fn get(&self, key: &str) -> Option<&Value> {
            match self {
                Value::Obj(entries) => entries.iter().find(|(k, _)| k.eq_ignore_ascii_case(key)).map(|(_, v)| v),
                Value::Str(_) => None,
            }
        }

        pub fn as_str(&self) -> Option<&str> {
            match self {
                Value::Str(s) => Some(s),
                Value::Obj(_) => None,
            }
        }

        pub fn entries(&self) -> &[(String, Value)] {
            match self {
                Value::Obj(entries) => entries,
                Value::Str(_) => &[],
            }
        }
    }

    #[derive(Debug, PartialEq)]
    enum Token {
        Str(String),
        Open,
        Close,
    }

    fn tokenize(input: &str) -> Vec<Token> {
        let mut tokens = Vec::new();
        let mut chars = input.chars().peekable();
        while let Some(c) = chars.next() {
            match c {
                '{' => tokens.push(Token::Open),
                '}' => tokens.push(Token::Close),
                '"' => {
                    let mut s = String::new();
                    while let Some(c) = chars.next() {
                        match c {
                            '\\' => match chars.next() {
                                Some('n') => s.push('\n'),
                                Some('t') => s.push('\t'),
                                Some(other) => s.push(other),
                                None => break,
                            },
                            '"' => break,
                            other => s.push(other),
                        }
                    }
                    tokens.push(Token::Str(s));
                }
                '/' if chars.peek() == Some(&'/') => {
                    for c in chars.by_ref() {
                        if c == '\n' {
                            break;
                        }
                    }
                }
                c if c.is_whitespace() => {}
                other => {
                    // Unquoted token (rare, but legal).
                    let mut s = String::from(other);
                    while let Some(&c) = chars.peek() {
                        if c.is_whitespace() || c == '{' || c == '}' || c == '"' {
                            break;
                        }
                        s.push(c);
                        chars.next();
                    }
                    tokens.push(Token::Str(s));
                }
            }
        }
        tokens
    }

    /// Parse a document into a root object.
    pub fn parse(input: &str) -> Option<Value> {
        let tokens = tokenize(input);
        let mut pos = 0;
        let entries = parse_entries(&tokens, &mut pos)?;
        Some(Value::Obj(entries))
    }

    fn parse_entries(tokens: &[Token], pos: &mut usize) -> Option<Vec<(String, Value)>> {
        let mut entries = Vec::new();
        while *pos < tokens.len() {
            match &tokens[*pos] {
                Token::Close => {
                    *pos += 1;
                    return Some(entries);
                }
                Token::Str(key) => {
                    *pos += 1;
                    match tokens.get(*pos)? {
                        Token::Str(value) => {
                            *pos += 1;
                            entries.push((key.clone(), Value::Str(value.clone())));
                        }
                        Token::Open => {
                            *pos += 1;
                            let children = parse_entries(tokens, pos)?;
                            entries.push((key.clone(), Value::Obj(children)));
                        }
                        Token::Close => return None,
                    }
                }
                Token::Open => return None,
            }
        }
        Some(entries)
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn parses_library_folders() {
            let raw = r#"
            "libraryfolders"
            {
                "0"
                {
                    "path"		"C:\\Program Files (x86)\\Steam"
                    "apps" { "489830" "123" }
                }
                "1" { "path" "D:\\SteamLibrary" }
            }"#;
            let doc = parse(raw).unwrap();
            let folders = doc.get("libraryfolders").unwrap();
            assert_eq!(folders.entries().len(), 2);
            assert_eq!(folders.get("0").unwrap().get("path").unwrap().as_str(), Some("C:\\Program Files (x86)\\Steam"));
            assert_eq!(folders.get("1").unwrap().get("PATH").unwrap().as_str(), Some("D:\\SteamLibrary"));
            assert!(folders.get("0").unwrap().get("apps").unwrap().get("489830").is_some());
        }
    }
}
