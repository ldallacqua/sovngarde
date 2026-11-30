//! HTTP downloads with progress, resumable-by-cache and cancellation.

use std::fmt::Write as _;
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
    ctx.info(format!("Downloading {}", without_query(url)));
    let response = ureq::get(encode_url(url)).header("User-Agent", USER_AGENT).call()?;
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

/// Percent-encodes what HTTP clients reject in a URL (spaces, quotes, brackets, non-ASCII…),
/// keeping the characters that give it structure and any existing escapes. Nexus Mods CDN links
/// carry the raw file name, e.g. `Skyrim Script Extender (SKSE64)-30379-2-0-20-….7z`.
fn encode_url(url: &str) -> String {
    let mut out = String::with_capacity(url.len());
    for byte in url.bytes() {
        if byte.is_ascii_alphanumeric() || b"-._~:/?@!$&'()*+,;=%".contains(&byte) {
            out.push(byte as char);
        } else {
            let _ = write!(out, "%{byte:02X}");
        }
    }
    out
}

/// The URL without its query, for the log: CDN links are signed, and the query names the account.
fn without_query(url: &str) -> &str {
    url.split_once('?').map_or(url, |(base, _)| base)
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

#[cfg(test)]
mod tests {
    use super::*;

    const RAW: &str = "https://cdn.example.com/1704/30379/Skyrim Script Extender (SKSE64)-30379-2-0-20-1633684151.7z?expires=1796014024&md5=Lq2M-hV9_z&user_id=1";

    #[test]
    fn nexus_cdn_links_with_spaces_become_valid_urls() {
        assert!(RAW.parse::<ureq::http::Uri>().is_err(), "the raw link is what failed with \"invalid uri character\"");
        let encoded = encode_url(RAW);
        assert_eq!(
            encoded,
            "https://cdn.example.com/1704/30379/Skyrim%20Script%20Extender%20(SKSE64)-30379-2-0-20-1633684151.7z?expires=1796014024&md5=Lq2M-hV9_z&user_id=1"
        );
        assert!(encoded.parse::<ureq::http::Uri>().is_ok());
        assert_eq!(encode_url(&encoded), encoded, "encoding twice changes nothing");
        assert_eq!(encode_url("https://x.test/a[1] é.zip"), "https://x.test/a%5B1%5D%20%C3%A9.zip");
    }

    /// Live check with the Nexus Mods key the app stored (Premium needed). One API call and one
    /// HEAD request to the CDN; downloads nothing and prints no link:
    /// `cargo test -p sovngarde-core -- --ignored live_nexus_link`
    #[test]
    #[ignore = "needs the network and a stored Nexus Mods Premium key"]
    fn live_nexus_link_is_accepted_by_the_cdn() {
        use crate::constants::{SKSE_ARCHIVE_SIZE, SKSE_NEXUS_FILE, SKSE_NEXUS_MOD};
        let key = crate::nexus::stored_key().expect("no Nexus Mods key stored");
        let url = crate::nexus::download_link(&key, SKSE_NEXUS_MOD, SKSE_NEXUS_FILE).expect("no download link");
        let response = ureq::head(encode_url(&url)).header("User-Agent", USER_AGENT).call();
        let response = match response {
            Ok(r) => r,
            Err(e) => panic!("the CDN refused the encoded link: {e}"),
        };
        assert_eq!(response.status(), 200);
        let size =
            response.headers().get("content-length").and_then(|v| v.to_str().ok()).and_then(|v| v.parse::<u64>().ok());
        assert_eq!(size, Some(SKSE_ARCHIVE_SIZE));
    }

    #[test]
    fn the_log_leaves_out_the_signed_query() {
        assert_eq!(
            without_query(RAW),
            "https://cdn.example.com/1704/30379/Skyrim Script Extender (SKSE64)-30379-2-0-20-1633684151.7z"
        );
        assert_eq!(without_query("https://x.test/a.zip"), "https://x.test/a.zip");
    }
}
