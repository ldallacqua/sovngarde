//! BLAKE3 manifest of the pristine stock game.
//!
//! Sealed right after the downgrade, before SKSE or anything else touches the
//! folder. It is the foundation for "restore to stock" and, later, Wabbajack-style
//! snapshots (see `docs/ROADMAP.md`).

use std::io::Read;
use std::path::Path;

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

use crate::Result;
use crate::copy;
use crate::download::human_bytes;
use crate::error::IoContext;
use crate::events::StepContext;
use crate::workspace::Layout;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FileEntry {
    /// Relative path with backslashes.
    pub path: String,
    pub size: u64,
    pub blake3: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StockManifest {
    pub game_version: String,
    pub created_at: DateTime<Utc>,
    pub total_bytes: u64,
    pub files: Vec<FileEntry>,
}

#[derive(Debug, Clone, Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct VerifyReport {
    pub checked: usize,
    pub missing: Vec<String>,
    pub modified: Vec<String>,
    pub ok: bool,
}

fn hash_file(path: &Path, buffer: &mut [u8]) -> Result<String> {
    let mut hasher = blake3::Hasher::new();
    let mut file = std::fs::File::open(path).at(path)?;
    loop {
        let n = file.read(buffer).at(path)?;
        if n == 0 {
            break;
        }
        hasher.update(&buffer[..n]);
    }
    Ok(hasher.finalize().to_hex().to_string())
}

/// Hash every file of the stock game. `exclude` lists relative paths that are not
/// part of the vanilla game (e.g. SKSE files Sovngarde installs).
pub fn seal(ctx: &StepContext, layout: &Layout, game_version: &str, exclude: &[&str]) -> Result<StockManifest> {
    let stock = layout.stock_game();
    let mut plan = copy::plan(&stock)?;
    plan.files.retain(|(rel, _)| !exclude.iter().any(|e| rel.to_string_lossy().eq_ignore_ascii_case(e)));
    plan.total_bytes = plan.files.iter().map(|(_, s)| s).sum();
    let mut buffer = vec![0u8; 4 << 20];
    let mut files = Vec::with_capacity(plan.files.len());
    let mut done: u64 = 0;
    for (rel, size) in &plan.files {
        ctx.check_cancelled()?;
        let blake3 = hash_file(&stock.join(rel), &mut buffer)?;
        done += size;
        ctx.progress(
            Some(done as f64 / plan.total_bytes.max(1) as f64),
            format!("Hashing stock files — {} / {}", human_bytes(done), human_bytes(plan.total_bytes)),
        );
        files.push(FileEntry { path: rel.display().to_string().replace('/', "\\"), size: *size, blake3 });
    }
    let manifest = StockManifest {
        game_version: game_version.to_string(),
        created_at: Utc::now(),
        total_bytes: plan.total_bytes,
        files,
    };
    let path = layout.stock_manifest();
    std::fs::create_dir_all(layout.internal()).at(layout.internal())?;
    std::fs::write(&path, serde_json::to_string(&manifest)?).at(&path)?;
    ctx.success(format!("Sealed stock manifest ({} files)", manifest.files.len()));
    Ok(manifest)
}

pub fn load(layout: &Layout) -> Option<StockManifest> {
    let raw = std::fs::read_to_string(layout.stock_manifest()).ok()?;
    serde_json::from_str(&raw).ok()
}

/// Compare the stock game against the sealed manifest. Extra files (SKSE etc.) are
/// expected and ignored; only missing or modified vanilla files are reported.
pub fn verify(ctx: &StepContext, layout: &Layout) -> Result<VerifyReport> {
    let Some(manifest) = load(layout) else {
        return Err(crate::Error::Precondition("No stock manifest yet — run the downgrade step first.".into()));
    };
    let stock = layout.stock_game();
    let mut report = VerifyReport::default();
    let mut buffer = vec![0u8; 4 << 20];
    let mut done: u64 = 0;
    for entry in &manifest.files {
        ctx.check_cancelled()?;
        let path = stock.join(&entry.path);
        report.checked += 1;
        done += entry.size;
        ctx.progress(Some(done as f64 / manifest.total_bytes.max(1) as f64), format!("Verifying {}", entry.path));
        match std::fs::metadata(&path) {
            Err(_) => report.missing.push(entry.path.clone()),
            Ok(meta) if meta.len() != entry.size => report.modified.push(entry.path.clone()),
            Ok(_) => {
                if hash_file(&path, &mut buffer)? != entry.blake3 {
                    report.modified.push(entry.path.clone());
                }
            }
        }
    }
    report.ok = report.missing.is_empty() && report.modified.is_empty();
    Ok(report)
}
