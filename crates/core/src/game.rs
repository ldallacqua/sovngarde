//! Inspecting a Skyrim Special Edition folder.

use std::collections::HashSet;
use std::path::{Component, Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::constants::TARGET_GAME_VERSION;
use crate::error::IoContext;
use crate::{Error, Result};

pub const GAME_EXE: &str = "SkyrimSE.exe";
pub const VANILLA_MASTERS: [&str; 5] =
    ["Skyrim.esm", "Update.esm", "Dawnguard.esm", "HearthFires.esm", "Dragonborn.esm"];

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct GameVersion {
    pub major: u16,
    pub minor: u16,
    pub patch: u16,
    pub build: u16,
}

impl GameVersion {
    pub const fn new(major: u16, minor: u16, patch: u16, build: u16) -> Self {
        Self { major, minor, patch, build }
    }

    pub fn parse(value: &str) -> Option<Self> {
        let parts: Vec<u16> = value.trim().split('.').map(|p| p.parse().ok()).collect::<Option<_>>()?;
        match parts.as_slice() {
            [a, b, c] => Some(Self::new(*a, *b, *c, 0)),
            [a, b, c, d] => Some(Self::new(*a, *b, *c, *d)),
            _ => None,
        }
    }
}

impl std::fmt::Display for GameVersion {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}.{}.{}.{}", self.major, self.minor, self.patch, self.build)
    }
}

impl Serialize for GameVersion {
    fn serialize<S: serde::Serializer>(&self, s: S) -> std::result::Result<S::Ok, S::Error> {
        s.serialize_str(&self.to_string())
    }
}

impl<'de> Deserialize<'de> for GameVersion {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> std::result::Result<Self, D::Error> {
        let raw = String::deserialize(d)?;
        GameVersion::parse(&raw).ok_or_else(|| serde::de::Error::custom(format!("invalid version '{raw}'")))
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub enum GameStore {
    Steam,
    Manual,
    Workspace,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub enum Edition {
    SpecialEdition,
    AnniversaryEdition,
    Unknown,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GameInstall {
    pub path: PathBuf,
    pub version: Option<GameVersion>,
    pub store: GameStore,
    pub edition: Edition,
    /// Number of Creation Club plugin files (`Data/cc*.esm|esl|esp`).
    pub creation_club_plugins: usize,
    /// True when `Data/_ResourcePack.esl` exists (added by the 1.6 "AE" update).
    pub has_resource_pack: bool,
    pub is_target_version: bool,
    pub size_bytes: u64,
}

/// A folder looks like Skyrim SE when it has the executable and the main master.
pub fn looks_like_skyrim_se(path: &Path) -> bool {
    path.join(GAME_EXE).is_file() && path.join("Data").join("Skyrim.esm").is_file()
}

#[derive(Debug, Clone, Copy, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AnniversaryFiles {
    pub present: usize,
    pub total: usize,
}

impl AnniversaryFiles {
    pub fn complete(self) -> bool {
        self.present == self.total
    }
}

/// Count files from the game's own Creation Club list. An absent, unreadable or
/// empty list cannot establish what the Upgrade is meant to contain.
pub fn anniversary_files(path: &Path) -> Option<AnniversaryFiles> {
    let manifest = std::fs::read_to_string(path.join("Skyrim.ccc")).ok()?;
    let data = path.join("Data");
    let mut seen = HashSet::new();
    let mut counts = AnniversaryFiles { present: 0, total: 0 };
    for line in manifest.trim_start_matches('\u{feff}').lines().map(str::trim) {
        if line.is_empty() || line.starts_with(['#', ';']) {
            continue;
        }
        let mut components = Path::new(line).components();
        if !matches!(components.next(), Some(Component::Normal(name)) if name == line)
            || components.next().is_some()
            || line.contains(['\\', '/', ':'])
        {
            return None;
        }
        if seen.insert(line.to_ascii_lowercase()) {
            counts.total += 1;
            if data.join(line).is_file() {
                counts.present += 1;
            }
        }
    }
    (counts.total > 0).then_some(counts)
}

pub fn inspect(path: &Path, store: GameStore) -> Result<GameInstall> {
    if !looks_like_skyrim_se(path) {
        return Err(Error::GameNotFound(format!(
            "'{}' does not contain {GAME_EXE} and Data\\Skyrim.esm.",
            path.display()
        )));
    }
    let version = read_exe_version(&path.join(GAME_EXE)).ok();
    let data = path.join("Data");
    let mut cc = 0usize;
    if let Ok(entries) = std::fs::read_dir(&data) {
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().to_lowercase();
            if is_creation_club_file(&name) && is_plugin_name(&name) {
                cc += 1;
            }
        }
    }
    let has_resource_pack = data.join("_ResourcePack.esl").is_file();
    let edition = if anniversary_files(path).is_some_and(AnniversaryFiles::complete) {
        Edition::AnniversaryEdition
    } else if version.is_some() {
        Edition::SpecialEdition
    } else {
        Edition::Unknown
    };
    Ok(GameInstall {
        path: path.to_path_buf(),
        is_target_version: version == Some(TARGET_GAME_VERSION),
        version,
        store,
        edition,
        creation_club_plugins: cc,
        has_resource_pack,
        size_bytes: dir_size(path),
    })
}

pub fn is_plugin_name(lower_name: &str) -> bool {
    lower_name.ends_with(".esm") || lower_name.ends_with(".esl") || lower_name.ends_with(".esp")
}

/// Creation Club files are prefixed `cc` (e.g. `ccBGSSSE001-Fish.esm`).
pub fn is_creation_club_file(lower_name: &str) -> bool {
    lower_name.starts_with("cc") && (is_plugin_name(lower_name) || lower_name.ends_with(".bsa"))
}

pub fn dir_size(path: &Path) -> u64 {
    walkdir::WalkDir::new(path)
        .into_iter()
        .filter_map(|e| e.ok())
        .filter(|e| e.file_type().is_file())
        .filter_map(|e| e.metadata().ok())
        .map(|m| m.len())
        .sum()
}

/// Read the `FileVersion` from a PE file's `VS_FIXEDFILEINFO` block.
///
/// Instead of walking the resource directory we scan for the structure's signature
/// (`0xFEEF04BD`), which is unique enough in practice and dependency-free.
pub fn read_exe_version(exe: &Path) -> Result<GameVersion> {
    let bytes = std::fs::read(exe).at(exe)?;
    parse_fixed_file_info(&bytes)
        .ok_or_else(|| Error::Other(format!("No version resource found in '{}'", exe.display())))
}

pub(crate) fn parse_fixed_file_info(bytes: &[u8]) -> Option<GameVersion> {
    const SIGNATURE: [u8; 4] = 0xFEEF_04BDu32.to_le_bytes();
    let read_u32 =
        |at: usize| -> Option<u32> { bytes.get(at..at + 4).map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]])) };
    // Resources are usually near the end of the file: search backwards.
    let mut i = bytes.len().checked_sub(16)?;
    loop {
        if bytes[i..i + 4] == SIGNATURE {
            // dwSignature, dwStrucVersion, dwFileVersionMS, dwFileVersionLS
            let ms = read_u32(i + 8)?;
            let ls = read_u32(i + 12)?;
            return Some(GameVersion::new(
                (ms >> 16) as u16,
                (ms & 0xFFFF) as u16,
                (ls >> 16) as u16,
                (ls & 0xFFFF) as u16,
            ));
        }
        if i == 0 {
            return None;
        }
        i -= 1;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_version_strings() {
        assert_eq!(GameVersion::parse("1.5.97.0"), Some(GameVersion::new(1, 5, 97, 0)));
        assert_eq!(GameVersion::parse("1.6.1170"), Some(GameVersion::new(1, 6, 1170, 0)));
        assert_eq!(GameVersion::parse("nope"), None);
        assert!(GameVersion::new(1, 5, 97, 0) < GameVersion::new(1, 6, 0, 0));
    }

    #[test]
    fn finds_fixed_file_info() {
        let mut blob = vec![0u8; 64];
        blob.extend_from_slice(&0xFEEF_04BDu32.to_le_bytes());
        blob.extend_from_slice(&0x0001_0000u32.to_le_bytes());
        blob.extend_from_slice(&((1u32 << 16) | 5).to_le_bytes());
        blob.extend_from_slice(&(97u32 << 16).to_le_bytes());
        blob.extend_from_slice(&[0u8; 32]);
        assert_eq!(parse_fixed_file_info(&blob), Some(GameVersion::new(1, 5, 97, 0)));
    }

    #[test]
    fn anniversary_counts_the_list_even_with_extra_plugins_in_data() {
        let dir = tempfile::tempdir().unwrap();
        let data = dir.path().join("Data");
        std::fs::create_dir(&data).unwrap();
        for name in ["ccOne.esl", "ccExtra.esl", "ccOther.esm"] {
            std::fs::write(data.join(name), []).unwrap();
        }
        assert!(anniversary_files(dir.path()).is_none());
        let manifest = dir.path().join("Skyrim.ccc");
        std::fs::write(&manifest, "\u{feff}ccOne.esl\r\n\r\nccTwo.esm\r\nccOne.esl\r\n").unwrap();
        let files = anniversary_files(dir.path()).unwrap();
        assert_eq!((files.present, files.total), (1, 2));
        assert!(!files.complete());

        std::fs::create_dir(data.join("ccTwo.esm")).unwrap();
        assert!(!anniversary_files(dir.path()).unwrap().complete());
        std::fs::remove_dir(data.join("ccTwo.esm")).unwrap();
        std::fs::write(data.join("ccTwo.esm"), []).unwrap();
        assert!(anniversary_files(dir.path()).unwrap().complete());

        std::fs::write(&manifest, "ccOne.esl\n../outside.esl\n").unwrap();
        assert!(anniversary_files(dir.path()).is_none());
        std::fs::write(&manifest, "\r\n").unwrap();
        assert!(anniversary_files(dir.path()).is_none());
    }

    #[test]
    fn detects_cc_files() {
        assert!(is_creation_club_file("ccbgssse001-fish.esm"));
        assert!(is_creation_club_file("ccbgssse001-fish.bsa"));
        assert!(!is_creation_club_file("skyrim.esm"));
    }
}
