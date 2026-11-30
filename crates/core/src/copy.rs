//! Creating the "Stock Game" copy and auditing it for non-vanilla files.

use std::io::{Read, Write};
use std::path::{Path, PathBuf};

use crate::download::human_bytes;
use crate::error::IoContext;
use crate::events::StepContext;
use crate::game::{VANILLA_MASTERS, is_creation_club_file};
use crate::{Error, Result};

#[derive(Debug, Clone)]
pub struct CopyPlan {
    pub files: Vec<(PathBuf, u64)>,
    pub total_bytes: u64,
}

/// Folders never copied from the source (Steam/DepotDownloader bookkeeping).
const SKIPPED_DIRS: [&str; 1] = [".depotdownloader"];

pub fn plan(src: &Path) -> Result<CopyPlan> {
    let mut files = Vec::new();
    let mut total_bytes = 0;
    let walker = walkdir::WalkDir::new(src).into_iter().filter_entry(|e| {
        !(e.file_type().is_dir() && SKIPPED_DIRS.contains(&e.file_name().to_string_lossy().to_lowercase().as_str()))
    });
    for entry in walker {
        let entry = entry.map_err(|e| Error::Other(e.to_string()))?;
        if !entry.file_type().is_file() {
            continue;
        }
        let size = entry.metadata().map(|m| m.len()).unwrap_or(0);
        let rel = entry.path().strip_prefix(src).unwrap_or(entry.path()).to_path_buf();
        total_bytes += size;
        files.push((rel, size));
    }
    Ok(CopyPlan { files, total_bytes })
}

#[derive(Debug, Clone, Default)]
pub struct CopyStats {
    pub copied_files: usize,
    pub skipped_files: usize,
    pub copied_bytes: u64,
}

/// Copy `plan` from `src` to `dst`. Files already present with the same size are
/// skipped, which makes an interrupted copy resumable (DepotDownloader validates
/// contents afterwards anyway).
pub fn copy_tree(ctx: &StepContext, src: &Path, dst: &Path, plan: &CopyPlan) -> Result<CopyStats> {
    std::fs::create_dir_all(dst).at(dst)?;
    let mut stats = CopyStats::default();
    let mut done_bytes: u64 = 0;
    let mut buffer = vec![0u8; 8 << 20];
    let total = plan.total_bytes.max(1);

    for (rel, size) in &plan.files {
        ctx.check_cancelled()?;
        let from = src.join(rel);
        let to = dst.join(rel);
        if std::fs::metadata(&to).map(|m| m.len() == *size).unwrap_or(false) {
            stats.skipped_files += 1;
            done_bytes += size;
            continue;
        }
        if let Some(parent) = to.parent() {
            std::fs::create_dir_all(parent).at(parent)?;
        }
        let mut reader = std::fs::File::open(&from).at(&from)?;
        let mut writer = std::fs::File::create(&to).at(&to)?;
        loop {
            ctx.check_cancelled()?;
            let n = reader.read(&mut buffer).at(&from)?;
            if n == 0 {
                break;
            }
            writer.write_all(&buffer[..n]).at(&to)?;
            done_bytes += n as u64;
            ctx.progress(
                Some(done_bytes as f64 / total as f64),
                format!("{} — {} / {}", rel.display(), human_bytes(done_bytes), human_bytes(plan.total_bytes)),
            );
        }
        writer.flush().at(&to)?;
        stats.copied_files += 1;
        stats.copied_bytes += size;
    }
    ctx.progress(Some(1.0), format!("Copied {}", human_bytes(plan.total_bytes)));
    Ok(stats)
}

/// Why a file in the stock copy should be moved to quarantine.
///
/// Anniversary Edition content (`cc*` files and `_ResourcePack.*`) is never a reason:
/// Sovngarde targets Anniversary Edition with all of its content, made loadable on
/// 1.5.97 by Backported Extended ESL Support (see docs/MODLIST.md).
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum QuarantineReason {
    /// Looks like a mod, ENB, SKSE, or other leftover from a modded install.
    NonVanilla,
    /// A game file that only newer versions (1.6) ship; 1.5.97 never uses it.
    NewerGame,
}

/// Files in `Data/` that only Skyrim 1.6 ships. The 1.5.97 depots don't remove them, and the
/// 1.5.97 game never loads them. `MarketplaceTextures.bsa` holds the art of the in-game
/// Creations store, which needs the 1.6 executable.
const NEWER_GAME_FILES: [&str; 1] = ["MarketplaceTextures.bsa"];

/// Root-level files that indicate a modded install (proxy DLLs, ENB, SKSE, ...).
const ROOT_MOD_PATTERNS: [&str; 12] = [
    "skse64_",
    "d3d11.dll",
    "dxgi.dll",
    "dinput8.dll",
    "d3dcompiler_46e.dll",
    "enb",
    "reshade",
    "version.dll",
    "winmm.dll",
    "enblocal.ini",
    "enbseries",
    ".asi",
];

/// Loose-file folders in `Data/` that vanilla 1.5.97 never has.
const DATA_MOD_DIRS: [&str; 16] = [
    "skse",
    "meshes",
    "textures",
    "scripts",
    "interface",
    "sound",
    "music",
    "seq",
    "shadersfx",
    "lodsettings",
    "grass",
    "materials",
    "strings",
    "calientetools",
    "netscriptframework",
    "dyndolod",
];

/// Return `(relative path, reason)` for every entry that should not be in a stock
/// 1.5.97 game with its Anniversary content. Nothing is moved here — see
/// [`crate::downgrade::quarantine`].
pub fn audit(stock: &Path) -> Vec<(String, QuarantineReason)> {
    let mut findings = Vec::new();

    if let Ok(entries) = std::fs::read_dir(stock) {
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().to_string();
            let lower = name.to_lowercase();
            if ROOT_MOD_PATTERNS.iter().any(|p| lower.starts_with(p) || lower.ends_with(p)) {
                findings.push((name, QuarantineReason::NonVanilla));
            }
        }
    }

    let data = stock.join("Data");
    if let Ok(entries) = std::fs::read_dir(&data) {
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().to_string();
            let lower = name.to_lowercase();
            let rel = format!("Data\\{name}");
            let is_dir = entry.file_type().map(|t| t.is_dir()).unwrap_or(false);
            if is_dir {
                if DATA_MOD_DIRS.contains(&lower.as_str()) {
                    findings.push((rel, QuarantineReason::NonVanilla));
                }
                continue;
            }
            if NEWER_GAME_FILES.iter().any(|f| f.eq_ignore_ascii_case(&name)) {
                findings.push((rel, QuarantineReason::NewerGame));
                continue;
            }
            if !(lower.starts_with("_resourcepack.") || is_creation_club_file(&lower)) {
                let mod_plugin = lower.ends_with(".esp")
                    || ((lower.ends_with(".esm") || lower.ends_with(".esl"))
                        && !VANILLA_MASTERS.iter().any(|m| m.eq_ignore_ascii_case(&name)));
                let mod_archive = lower.ends_with(".bsa")
                    && !lower.starts_with("skyrim - ")
                    && !VANILLA_MASTERS
                        .iter()
                        .any(|m| lower.starts_with(&m.to_lowercase().trim_end_matches(".esm").to_string()));
                if mod_plugin || mod_archive {
                    findings.push((rel, QuarantineReason::NonVanilla));
                }
            }
        }
    }
    findings
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn audit_flags_mods_and_keeps_ae_content() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        std::fs::create_dir_all(root.join("Data/SKSE")).unwrap();
        std::fs::create_dir_all(root.join("Data/Video")).unwrap();
        for f in [
            "SkyrimSE.exe",
            "d3d11.dll",
            "skse64_loader.exe",
            "Data/Skyrim.esm",
            "Data/Skyrim - Textures0.bsa",
            "Data/ccBGSSSE001-Fish.esm",
            "Data/ccBGSSSE001-Fish.bsa",
            "Data/_ResourcePack.esl",
            "Data/_ResourcePack.bsa",
            "Data/SomeMod.esp",
            "Data/SomeMod.bsa",
            "Data/MarketplaceTextures.bsa",
        ] {
            std::fs::write(root.join(f), b"x").unwrap();
        }
        let findings = audit(root);
        assert!(
            findings.contains(&("Data\\MarketplaceTextures.bsa".into(), QuarantineReason::NewerGame)),
            "{findings:?}"
        );
        let found: Vec<String> = findings.into_iter().map(|(p, _)| p).collect();
        for expected in ["d3d11.dll", "skse64_loader.exe", "Data\\SKSE", "Data\\SomeMod.esp", "Data\\SomeMod.bsa"] {
            assert!(found.iter().any(|f| f == expected), "missing {expected} in {found:?}");
        }
        assert!(!found.iter().any(|f| f == "Data\\Skyrim.esm" || f == "SkyrimSE.exe"));
        assert!(!found.iter().any(|f| f.contains("Textures0") || f.contains("Video")));
        // Anniversary content stays: it is part of the target game.
        assert!(!found.iter().any(|f| f.contains("ccBGSSSE001") || f.contains("_ResourcePack")), "{found:?}");
    }
}
