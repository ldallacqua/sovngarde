//! HTTP downloads with progress, resumable-by-cache and cancellation.

use std::io::{Read, Write};
use std::path::Path;

use serde::Deserialize;

use crate::constants::USER_AGENT;
use crate::error::IoContext;
use crate::events::StepContext;
use crate::{Error, Result};

#[derive(Debug, Clone, Deserialize)]
pub struct GithubRelease {
    pub tag_name: String,
    pub assets: Vec<GithubAsset>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct GithubAsset {
    pub name: String,
    pub browser_download_url: String,
    pub size: u64,
}

pub fn github_latest_release(repo: &str) -> Result<GithubRelease> {
    let url = format!("https://api.github.com/repos/{repo}/releases/latest");
    let mut response =
        ureq::get(&url).header("User-Agent", USER_AGENT).header("Accept", "application/vnd.github+json").call()?;
    Ok(response.body_mut().read_json::<GithubRelease>()?)
}

/// Download `url` to `dest`. Writes to `dest.<ext>.part` first and renames on
/// success, so an existing `dest` is always complete and is reused as a cache
/// (as long as it matches `expected_size`, when known).
pub fn download_file(ctx: &StepContext, url: &str, dest: &Path, expected_size: Option<u64>) -> Result<()> {
    if let Ok(meta) = std::fs::metadata(dest)
        && meta.len() > 0
        && expected_size.is_none_or(|size| meta.len() == size)
    {
        ctx.info(format!("Using cached {}", file_name(dest)));
        return Ok(());
    }
    if let Some(parent) = dest.parent() {
        std::fs::create_dir_all(parent).at(parent)?;
    }
    ctx.info(format!("Downloading {url}"));
    let response = ureq::get(url).header("User-Agent", USER_AGENT).call()?;
    let total = response
        .headers()
        .get("content-length")
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.parse::<u64>().ok())
        .or(expected_size);

    let part = dest.with_extension(format!("{}.part", dest.extension().and_then(|e| e.to_str()).unwrap_or("bin")));
    let mut file = std::fs::File::create(&part).at(&part)?;
    let mut reader = response.into_body().into_reader();
    let mut buffer = vec![0u8; 1 << 20];
    let mut received: u64 = 0;
    let name = file_name(dest);
    loop {
        ctx.check_cancelled()?;
        let n = reader.read(&mut buffer).map_err(|e| Error::Http(e.to_string()))?;
        if n == 0 {
            break;
        }
        file.write_all(&buffer[..n]).at(&part)?;
        received += n as u64;
        let fraction = total.map(|t| received as f64 / t.max(1) as f64);
        ctx.progress(fraction, format!("{name} — {}", human_progress(received, total)));
    }
    file.flush().at(&part)?;
    drop(file);
    if let Some(t) = total
        && received != t
    {
        return Err(Error::Http(format!("Incomplete download of {name}: {received} of {t} bytes")));
    }
    std::fs::rename(&part, dest).at(dest)?;
    ctx.progress(Some(1.0), format!("{name} downloaded"));
    Ok(())
}

fn file_name(path: &Path) -> String {
    path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()
}

pub fn human_bytes(bytes: u64) -> String {
    const UNITS: [&str; 5] = ["B", "KB", "MB", "GB", "TB"];
    let mut value = bytes as f64;
    let mut unit = 0;
    while value >= 1024.0 && unit < UNITS.len() - 1 {
        value /= 1024.0;
        unit += 1;
    }
    if unit == 0 { format!("{bytes} B") } else { format!("{value:.1} {}", UNITS[unit]) }
}

fn human_progress(received: u64, total: Option<u64>) -> String {
    match total {
        Some(t) => format!("{} / {}", human_bytes(received), human_bytes(t)),
        None => human_bytes(received),
    }
}
