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

/// Read a PE file's version: the `FileVersion` text of its version resource, else the
/// binary `VS_FIXEDFILEINFO` block.
///
/// The text comes first because Skyrim SE 1.5.97's `SkyrimSE.exe` has a binary version of
/// 1.0.0.0; only the text says 1.5.97.0 (it is also what Windows shows in Properties).
/// The Anniversary exe has the same version in both places.
pub fn read_exe_version(exe: &Path) -> Result<GameVersion> {
    let bytes = std::fs::read(exe).at(exe)?;
    parse_version_string(&bytes)
        .or_else(|| parse_fixed_file_info(&bytes))
        .ok_or_else(|| Error::Other(format!("No version resource found in '{}'", exe.display())))
}

/// The `FileVersion` entry of a version resource's `StringFileInfo` table.
///
/// Each entry is a `String` structure: `wLength`, `wValueLength` (UTF-16 units), `wType`
/// (1 = text), the UTF-16 key, padding to 32 bits, then the UTF-16 value. Like
/// `parse_fixed_file_info`, this scans for the key instead of walking the resource
/// directory; the header checks skip other places where the same text appears.
pub(crate) fn parse_version_string(bytes: &[u8]) -> Option<GameVersion> {
    let key: Vec<u8> = "FileVersion\0".encode_utf16().flat_map(u16::to_le_bytes).collect();
    let u16_at = |at: usize| bytes.get(at..at + 2).map(|b| u16::from_le_bytes([b[0], b[1]]));
    // Header (6 bytes) + key, rounded up to 32 bits: where the value starts.
    let value_offset = (6 + key.len()).next_multiple_of(4);
    let last = bytes.len().checked_sub(key.len())?;
    // Resources are usually near the end of the file: search backwards.
    for pos in (6..=last).rev() {
        if bytes[pos] != b'F' || !bytes[pos..].starts_with(&key) {
            continue;
        }
        let header = pos - 6;
        let (Some(length), Some(units), Some(kind)) = (u16_at(header), u16_at(header + 2), u16_at(header + 4)) else {
            continue;
        };
        let units = usize::from(units);
        if kind > 1 || !(1..=64).contains(&units) || usize::from(length) < value_offset + 2 || length > 512 {
            continue;
        }
        let text: Vec<u16> =
            (0..units).map_while(|n| u16_at(header + value_offset + 2 * n)).take_while(|&c| c != 0).collect();
        let text = String::from_utf16_lossy(&text);
        // "1.5.97.0", sometimes "1, 5, 97, 0" or followed by a note after a space.
        let normalized = text.trim().replace(", ", ".").replace(',', ".");
        if let Some(version) = normalized.split_whitespace().next().and_then(GameVersion::parse) {
            return Some(version);
        }
    }
    None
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

    fn utf16(text: &str) -> Vec<u8> {
        text.encode_utf16().flat_map(u16::to_le_bytes).collect()
    }

    /// A `String` structure from a `StringFileInfo` table, as resource compilers write it.
    fn string_entry(key: &str, value: &str) -> Vec<u8> {
        let key = utf16(&format!("{key}\0"));
        let value = utf16(&format!("{value}\0"));
        let mut entry = vec![0u8; 6];
        entry.extend_from_slice(&key);
        while !entry.len().is_multiple_of(4) {
            entry.push(0);
        }
        entry.extend_from_slice(&value);
        let length = entry.len() as u16;
        entry[0..2].copy_from_slice(&length.to_le_bytes());
        entry[2..4].copy_from_slice(&((value.len() / 2) as u16).to_le_bytes());
        entry[4..6].copy_from_slice(&1u16.to_le_bytes());
        entry
    }

    #[test]
    fn prefers_the_version_text_over_the_binary_version() {
        // Skyrim SE 1.5.97: binary version 1.0.0.0, text 1.5.97.0.
        let mut blob = vec![0u8; 64];
        blob.extend_from_slice(&0xFEEF_04BDu32.to_le_bytes());
        blob.extend_from_slice(&0x0001_0000u32.to_le_bytes());
        blob.extend_from_slice(&(1u32 << 16).to_le_bytes());
        blob.extend_from_slice(&0u32.to_le_bytes());
        blob.extend_from_slice(&[0u8; 32]);
        assert_eq!(parse_fixed_file_info(&blob), Some(GameVersion::new(1, 0, 0, 0)));
        blob.extend_from_slice(&string_entry("CompanyName", "Bethesda Softworks"));
        blob.extend_from_slice(&string_entry("FileVersion", "1.5.97.0"));
        // The same text elsewhere, as code passes it to VerQueryValue, is skipped.
        blob.extend_from_slice(&utf16("\\StringFileInfo\\040904b0\\FileVersion\0"));
        blob.extend_from_slice(&[0u8; 16]);
        assert_eq!(parse_version_string(&blob), Some(GameVersion::new(1, 5, 97, 0)));

        let mut commas = vec![0u8; 8];
        commas.extend_from_slice(&string_entry("FileVersion", "1, 6, 1170, 0"));
        assert_eq!(parse_version_string(&commas), Some(GameVersion::new(1, 6, 1170, 0)));
        assert_eq!(parse_version_string(&[0u8; 64]), None);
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
