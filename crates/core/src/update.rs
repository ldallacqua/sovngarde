//! Self-update for the installed app.
//!
//! Each GitHub release carries `Sovngarde-Setup.exe` and `latest.json`, which names the version, its notes, the
//! setup's link, size and minisign signature. The installed app reads `latest.json`, downloads a newer setup to
//! `%TEMP%\Sovngarde-Update`, and checks the signature against the public key compiled in (`updater.pub`). The
//! signature also covers the version, so a tampered `latest.json` can't pass an old setup off as new. The
//! setup then runs with `--update` when the player agrees, or by itself when they quit.
//!
//! Copies the setup did not install (`pnpm tauri dev`, a bare `target/release` build) never check, and neither
//! do builds without a key. For a local test, `SOVNGARDE_UPDATE_URL` points at another `latest.json`, a file
//! path or a URL, and `SOVNGARDE_UPDATE_PUBKEY` at build time swaps the key.

use std::cmp::Ordering;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering as AtomicOrdering};

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

use crate::constants::USER_AGENT;
use crate::error::IoContext;
use crate::{Error, Result};

/// The latest release's manifest. GitHub redirects it to the newest non-draft release.
pub const LATEST_URL: &str = "https://github.com/ldallacqua/sovngarde/releases/latest/download/latest.json";
/// Where a release's setup must come from.
const RELEASE_DOWNLOADS: &str = "https://github.com/ldallacqua/sovngarde/releases/download/";
/// Held by the app while it runs, so the setup knows to wait for it. MCP servers don't hold it.
pub const APP_MUTEX: &str = "Local\\Sovngarde.App";
/// What the setup writes next to the app it installs.
pub const INSTALL_MARKER: &str = "install.json";
/// A different `latest.json` (file path or URL), for tests.
pub const URL_OVERRIDE_ENV: &str = "SOVNGARDE_UPDATE_URL";
/// A setup larger than this is not a Sovngarde setup.
const MAX_SETUP_SIZE: u64 = 300 * 1024 * 1024;

/// The release signing key: the base64 line `tauri signer generate` writes to its `.pub` file. Lines starting
/// with `#` are comments; no key line means updates are off.
const BUNDLED_KEY: &str = include_str!("../updater.pub");

/// One release, as `latest.json` describes it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Release {
    pub version: String,
    #[serde(default)]
    pub notes: String,
    /// The notes in Portuguese, when the release has them.
    #[serde(default)]
    pub notes_pt: String,
    #[serde(default)]
    pub pub_date: Option<String>,
    /// The setup's download link.
    pub url: String,
    /// The setup's size in bytes.
    pub size: u64,
    /// `tauri signer sign` output: base64 of the minisign signature file.
    pub signature: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Phase {
    /// Not an installed copy: updates are off.
    Dev,
    /// Built without a signing key: updates are off.
    NotConfigured,
    Idle,
    Checking,
    UpToDate,
    Downloading,
    /// A verified setup is waiting in `%TEMP%`.
    Ready,
    Failed,
}

/// Where the app's self-update stands. One flat shape, so the UI reads it easily.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateStatus {
    /// The running version.
    pub current: String,
    pub phase: Phase,
    /// The newer version found, while downloading and once ready.
    pub version: Option<String>,
    pub notes: Option<String>,
    pub notes_pt: Option<String>,
    pub received: u64,
    pub total: u64,
    pub error: Option<String>,
    /// The last check that reached GitHub.
    pub checked_at: Option<DateTime<Utc>>,
}

impl UpdateStatus {
    /// The status at start: off, or idle until the first check.
    pub fn initial() -> Self {
        UpdateStatus {
            current: current_version().to_string(),
            phase: availability().err().unwrap_or(Phase::Idle),
            version: None,
            notes: None,
            notes_pt: None,
            received: 0,
            total: 0,
            error: None,
            checked_at: None,
        }
    }

    /// Whether updates are on for this copy.
    pub fn enabled(&self) -> bool {
        !matches!(self.phase, Phase::Dev | Phase::NotConfigured)
    }
}

pub fn current_version() -> &'static str {
    env!("CARGO_PKG_VERSION")
}

/// The install folder, when the setup installed this copy (`install.json` next to the exe).
pub fn installed_dir() -> Option<PathBuf> {
    let exe = std::env::current_exe().ok()?;
    let dir = exe.parent()?;
    dir.join(INSTALL_MARKER).is_file().then(|| dir.to_path_buf())
}

/// The signing key compiled in, if any.
pub fn public_key() -> Option<&'static str> {
    option_env!("SOVNGARDE_UPDATE_PUBKEY").and_then(key_line).or_else(|| key_line(BUNDLED_KEY))
}

fn key_line(text: &str) -> Option<&str> {
    text.lines().map(str::trim).find(|l| !l.is_empty() && !l.starts_with('#'))
}

/// `Ok` when this copy checks for updates, else why not (`Dev` or `NotConfigured`).
pub fn availability() -> std::result::Result<(), Phase> {
    if installed_dir().is_none() {
        return Err(Phase::Dev);
    }
    if public_key().is_none() {
        return Err(Phase::NotConfigured);
    }
    Ok(())
}

/// The test override, if set.
fn url_override() -> Option<String> {
    std::env::var(URL_OVERRIDE_ENV).ok().map(|v| v.trim().to_string()).filter(|v| !v.is_empty())
}

/// Version order: numeric parts, a leading `v` ignored, a pre-release before its release. The setup
/// (`crates/setup`) has the same rule.
pub fn compare_versions(a: &str, b: &str) -> Ordering {
    fn parse(v: &str) -> (Vec<u64>, bool) {
        let v = v.trim().trim_start_matches('v');
        let (core, pre) = match v.split_once('-') {
            Some((core, _)) => (core, true),
            None => (v.split('+').next().unwrap_or(v), false),
        };
        (core.split('.').map(|p| p.parse().unwrap_or(0)).collect(), pre)
    }
    let ((mut na, pa), (mut nb, pb)) = (parse(a), parse(b));
    let len = na.len().max(nb.len());
    na.resize(len, 0);
    nb.resize(len, 0);
    na.cmp(&nb).then(pb.cmp(&pa))
}

/// Whether `candidate` is newer than the running version.
pub fn is_newer(candidate: &str) -> bool {
    compare_versions(candidate, current_version()) == Ordering::Greater
}

/// Read and check `latest.json`.
pub fn parse_latest(text: &str) -> Result<Release> {
    let release: Release =
        serde_json::from_str(text).map_err(|e| Error::Other(format!("latest.json is not valid: {e}")))?;
    let version_ok = !release.version.is_empty()
        && release.version.len() <= 32
        && release.version.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '+'));
    if !version_ok {
        return Err(Error::Other(format!("latest.json names an odd version: {:?}", release.version)));
    }
    if release.size == 0 || release.size > MAX_SETUP_SIZE {
        return Err(Error::Other(format!("latest.json gives an odd setup size: {} bytes", release.size)));
    }
    if release.signature.trim().is_empty() {
        return Err(Error::Other("latest.json has no signature".into()));
    }
    Ok(release)
}

/// Fetch the latest release's manifest from GitHub (or the test override).
pub fn fetch_latest() -> Result<Release> {
    let overridden = url_override();
    let source = overridden.clone().unwrap_or_else(|| LATEST_URL.to_string());
    let text = if is_http(&source) {
        let mut response = ureq::get(&source).header("User-Agent", USER_AGENT).call()?;
        response.body_mut().read_to_string()?
    } else {
        std::fs::read_to_string(&source).at(&source)?
    };
    let release = parse_latest(&text)?;
    // The setup comes from this repository's releases, unless a test points elsewhere.
    if overridden.is_none() && !release.url.starts_with(RELEASE_DOWNLOADS) {
        return Err(Error::Other(format!("latest.json points outside Sovngarde's releases: {}", release.url)));
    }
    Ok(release)
}

fn is_http(source: &str) -> bool {
    source.starts_with("https://") || source.starts_with("http://")
}

/// Check a downloaded setup: its size, its signature against `public_key` (base64 of a minisign public key
/// file), and that the signature was made for the version `latest.json` announces.
pub fn verify(bytes: &[u8], release: &Release, public_key: &str) -> Result<()> {
    if bytes.len() as u64 != release.size {
        return Err(Error::Other(format!(
            "The update has {} bytes, but latest.json says {}.",
            bytes.len(),
            release.size
        )));
    }
    verify_signed(bytes, &release.signature, public_key, &release.version, "update", "latest.json")
        .map_err(|e| Error::Other(format!("{e} It was not installed.")))
}

/// Check `bytes` against `signature` (base64 of a minisign signature file, as `tauri signer sign` writes it),
/// and that the signature names `version`. `what` names the file in messages; `claimed_by` names where
/// `version` came from.
pub fn verify_signed(
    bytes: &[u8],
    signature: &str,
    public_key: &str,
    version: &str,
    what: &str,
    claimed_by: &str,
) -> Result<()> {
    let key = minisign_verify::PublicKey::decode(&base64_text(public_key, "signing key")?)
        .map_err(|e| Error::Other(format!("The signing key is not valid: {e}")))?;
    let signature = minisign_verify::Signature::decode(&base64_text(signature, &format!("{what} signature"))?)
        .map_err(|e| Error::Other(format!("The {what}'s signature is not valid: {e}")))?;
    key.verify(bytes, &signature, false)
        .map_err(|e| Error::Other(format!("The {what}'s signature doesn't match ({e}).")))?;
    match signed_version(signature.trusted_comment()) {
        Some(signed) if signed == version => Ok(()),
        Some(signed) => {
            Err(Error::Other(format!("The {what} was signed as {signed}, but {claimed_by} calls it {version}.")))
        }
        None => Err(Error::Other(format!("The {what}'s signature names no version."))),
    }
}

/// `tauri signer sign --app-version` writes `timestamp:…\tfile:…\tversion:0.2.0` as the trusted comment.
fn signed_version(trusted_comment: &str) -> Option<&str> {
    trusted_comment.split('\t').find_map(|field| field.trim().strip_prefix("version:"))
}

fn base64_text(value: &str, what: &str) -> Result<String> {
    let bytes = STANDARD.decode(value.trim()).map_err(|e| Error::Other(format!("The {what} is not base64: {e}")))?;
    String::from_utf8(bytes).map_err(|_| Error::Other(format!("The {what} is not text")))
}

/// Where updates are downloaded.
pub fn download_dir() -> PathBuf {
    std::env::temp_dir().join("Sovngarde-Update")
}

/// Download a release's setup into `dir` and verify it. A setup already there that verifies is reused.
/// `progress(received, total)` follows the download.
pub fn download(
    release: &Release,
    dir: &Path,
    public_key: &str,
    progress: &dyn Fn(u64, u64),
    cancel: &AtomicBool,
) -> Result<PathBuf> {
    let dest = dir.join(format!("Sovngarde-Setup-{}.exe", release.version));
    if let Ok(bytes) = std::fs::read(&dest) {
        if verify(&bytes, release, public_key).is_ok() {
            progress(release.size, release.size);
            return Ok(dest);
        }
        let _ = std::fs::remove_file(&dest);
    }
    std::fs::create_dir_all(dir).at(dir)?;

    let total = release.size;
    let mut bytes = Vec::with_capacity(total as usize);
    if is_http(&release.url) {
        let response = ureq::get(&release.url).header("User-Agent", USER_AGENT).call()?;
        let mut reader = response.into_body().into_reader();
        let mut buffer = vec![0u8; 256 * 1024];
        loop {
            if cancel.load(AtomicOrdering::Relaxed) {
                return Err(Error::Cancelled);
            }
            let n = reader.read(&mut buffer).map_err(|e| Error::Http(e.to_string()))?;
            if n == 0 {
                break;
            }
            bytes.extend_from_slice(&buffer[..n]);
            if bytes.len() as u64 > total {
                return Err(Error::Other(format!("The update is larger than the {total} bytes latest.json says.")));
            }
            progress(bytes.len() as u64, total);
        }
    } else if url_override().is_some() {
        bytes = std::fs::read(&release.url).at(&release.url)?;
        progress(bytes.len() as u64, total);
    } else {
        return Err(Error::Other(format!("The update link is not a web address: {}", release.url)));
    }

    verify(&bytes, release, public_key)?;
    let part = dir.join(format!("Sovngarde-Setup-{}.exe.part", release.version));
    let mut file = std::fs::File::create(&part).at(&part)?;
    file.write_all(&bytes).at(&part)?;
    file.flush().at(&part)?;
    drop(file);
    std::fs::rename(&part, &dest).at(&dest)?;
    Ok(dest)
}

/// One update check from `status`: fetch `latest.json` and, when it names a newer version, download and verify
/// its setup. `publish` gets every new status (progress in whole percents). `ready` is the setup an earlier
/// check left; the return value is the verified setup waiting now, if any.
pub fn check(
    mut status: UpdateStatus,
    ready: Option<PathBuf>,
    cancel: &AtomicBool,
    publish: &dyn Fn(&UpdateStatus),
) -> Option<PathBuf> {
    let Some(key) = public_key() else { return ready };
    if !status.enabled() {
        return ready;
    }
    // With a setup waiting, a check only looks for an even newer one; the dialog keeps showing what's ready.
    let before = status.clone();
    let was_ready = status.phase == Phase::Ready && ready.is_some();
    if !was_ready {
        status.phase = Phase::Checking;
        status.error = None;
        publish(&status);
    }
    let release = match fetch_latest() {
        Ok(release) => release,
        Err(error) => {
            if !was_ready {
                status.phase = Phase::Failed;
                status.error = Some(error.to_string());
                publish(&status);
            }
            return ready;
        }
    };
    status.checked_at = Some(Utc::now());
    let dir = download_dir();
    if !is_newer(&release.version) {
        status = UpdateStatus { phase: Phase::UpToDate, checked_at: status.checked_at, ..UpdateStatus::initial() };
        publish(&status);
        clean_downloads(&dir, None);
        return None;
    }
    if was_ready && status.version.as_deref() == Some(release.version.as_str()) {
        publish(&status);
        return ready;
    }

    status.phase = Phase::Downloading;
    status.version = Some(release.version.clone());
    status.notes = Some(release.notes.trim().to_string()).filter(|n| !n.is_empty());
    status.notes_pt = Some(release.notes_pt.trim().to_string()).filter(|n| !n.is_empty());
    status.received = 0;
    status.total = release.size;
    status.error = None;
    publish(&status);
    let base = status.clone();
    let last_percent = std::sync::atomic::AtomicU64::new(0);
    let progress = |received: u64, total: u64| {
        let percent = received.saturating_mul(100) / total.max(1);
        if last_percent.swap(percent, AtomicOrdering::Relaxed) != percent {
            publish(&UpdateStatus { received, total, ..base.clone() });
        }
    };
    match download(&release, &dir, key, &progress, cancel) {
        Ok(setup) => {
            clean_downloads(&dir, Some(&setup));
            status.phase = Phase::Ready;
            status.received = status.total;
            publish(&status);
            Some(setup)
        }
        Err(_) if was_ready => {
            publish(&before);
            ready
        }
        Err(error) => {
            status.phase = Phase::Failed;
            status.error = Some(error.to_string());
            publish(&status);
            None
        }
    }
}

/// Delete old downloads, keeping `keep`. Files still in use stay until next time.
pub fn clean_downloads(dir: &Path, keep: Option<&Path>) {
    let Ok(entries) = std::fs::read_dir(dir) else { return };
    for entry in entries.flatten() {
        let path = entry.path();
        if keep.is_some_and(|k| k == path) || !path.is_file() {
            continue;
        }
        let name = entry.file_name().to_string_lossy().into_owned();
        if name.starts_with("Sovngarde-Setup-") {
            let _ = std::fs::remove_file(&path);
        }
    }
}

/// The setup's command line for an update.
///
/// `interactive`: its window shows the progress, then it reopens the app. Otherwise it runs silently, the
/// way it does when the player quits with an update ready.
pub fn setup_args(pid: u32, interactive: bool, language: &str) -> Vec<String> {
    let mut args = vec!["--update".to_string(), "--wait-pid".to_string(), pid.to_string()];
    if interactive {
        args.extend(["--relaunch".to_string(), "--lang".to_string(), language.to_string()]);
    } else {
        args.push("--silent".to_string());
    }
    args
}

/// Start the setup on its own, so it outlives the app. It waits for the app to exit.
pub fn launch_setup(setup: &Path, args: &[String]) -> Result<()> {
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let dir = setup.parent().map(Path::to_path_buf).unwrap_or_else(std::env::temp_dir);
    crate::launch::spawn_detached(setup, &args, &dir)
}

/// Take the app's named mutex for the life of the process, so the setup can tell the app runs. Returns
/// `false` where that failed (the setup then relies on the process id it is given).
pub fn hold_app_mutex() -> bool {
    #[cfg(windows)]
    {
        use windows_sys::Win32::System::Threading::CreateMutexW;
        let name: Vec<u16> = APP_MUTEX.encode_utf16().chain(std::iter::once(0)).collect();
        // SAFETY: a valid, nul-terminated name and no security attributes. The handle is never closed on
        // purpose: Windows releases it when the process exits.
        let handle = unsafe { CreateMutexW(std::ptr::null(), 0, name.as_ptr()) };
        !handle.is_null()
    }
    #[cfg(not(windows))]
    {
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // A throwaway key made with `tauri signer generate`, and its signature of PAYLOAD made with
    // `tauri signer sign --app-version 0.1.1`. Not the release key.
    const TEST_KEY: &str = "dW50cnVzdGVkIGNvbW1lbnQ6IG1pbmlzaWduIHB1YmxpYyBrZXk6IDRFMEYzMzA3RjNDMDUwQjgKUldTNFVNRHpCek1QVGl4NWt3R0pzVXA4b3YzTE9RVUJRNG5taWhXQm1xb3FuZ252QU9ZYUc5SFcK";
    const TEST_SIGNATURE: &str = "dW50cnVzdGVkIGNvbW1lbnQ6IHNpZ25hdHVyZSBmcm9tIHRhdXJpIHNlY3JldCBrZXkKUlVTNFVNRHpCek1QVG8xVS9jM3J5UTd0eE5mVTR4ZXQyM2grT2xZM3hIbU8wbFFsL1NqRTM5alF0bzhkNmxwL1JHNjBxWUsyeVFLN0NoTks2THJhV3BaK29iNUxSTzBnYUF3PQp0cnVzdGVkIGNvbW1lbnQ6IHRpbWVzdGFtcDoxNzk2Mzg2OTE3CWZpbGU6cGF5bG9hZC5iaW4JdmVyc2lvbjowLjEuMQoyRHZadDBkNFgwa28rbjlkZU1nMWZjaXVqM2NmdnczejcwVEhEMVVEYnpIU0lRMlI3TDNxQjIrNFA5dXc0TDJNYU5ZWkZZWkRENElra01zaDhxM3hEQT09Cg==";
    const PAYLOAD: &[u8] = b"hello sovngarde";

    fn release(version: &str) -> Release {
        Release {
            version: version.into(),
            notes: String::new(),
            notes_pt: String::new(),
            pub_date: None,
            url: format!("{RELEASE_DOWNLOADS}v{version}/Sovngarde-Setup.exe"),
            size: PAYLOAD.len() as u64,
            signature: TEST_SIGNATURE.into(),
        }
    }

    #[test]
    fn a_good_signature_passes() {
        verify(PAYLOAD, &release("0.1.1"), TEST_KEY).unwrap();
    }

    #[test]
    fn changed_bytes_fail() {
        let error = verify(b"hello sovngardf", &release("0.1.1"), TEST_KEY).unwrap_err();
        assert!(error.to_string().contains("doesn't match"), "{error}");
    }

    #[test]
    fn a_wrong_size_fails_before_the_signature() {
        let mut r = release("0.1.1");
        r.size += 1;
        assert!(verify(PAYLOAD, &r, TEST_KEY).unwrap_err().to_string().contains("bytes"));
    }

    #[test]
    fn the_signed_version_must_match_the_announced_one() {
        let error = verify(PAYLOAD, &release("9.9.9"), TEST_KEY).unwrap_err();
        assert!(error.to_string().contains("signed as 0.1.1"), "{error}");
    }

    #[test]
    fn another_key_fails() {
        // The same key with one byte changed in its id.
        let text = base64_text(TEST_KEY, "key").unwrap().replace("RWS4UMDz", "RWS4UMDy");
        let other = STANDARD.encode(text);
        assert!(verify(PAYLOAD, &release("0.1.1"), &other).is_err());
    }

    #[test]
    fn latest_json_is_checked() {
        let good = r#"{"version":"0.2.0","notes":"Fixes","url":"https://github.com/ldallacqua/sovngarde/releases/download/v0.2.0/Sovngarde-Setup.exe","size":123,"signature":"abc"}"#;
        let r = parse_latest(good).unwrap();
        assert_eq!(r.version, "0.2.0");
        assert_eq!(r.notes, "Fixes");
        assert!(parse_latest(&good.replace("0.2.0\",\"notes", "../x\",\"notes")).is_err());
        assert!(parse_latest(&good.replace("\"size\":123", "\"size\":0")).is_err());
        assert!(parse_latest(&good.replace("\"signature\":\"abc\"", "\"signature\":\" \"")).is_err());
    }

    #[test]
    fn versions_compare_by_number() {
        assert_eq!(compare_versions("0.10.0", "0.9.9"), Ordering::Greater);
        assert_eq!(compare_versions("v1.0", "1.0.0"), Ordering::Equal);
        assert_eq!(compare_versions("1.0.0-beta", "1.0.0"), Ordering::Less);
    }

    #[test]
    fn the_signed_version_is_read_from_the_trusted_comment() {
        assert_eq!(signed_version("timestamp:1\tfile:a.exe\tversion:0.3.0"), Some("0.3.0"));
        assert_eq!(signed_version("timestamp:1\tfile:a.exe"), None);
    }

    #[test]
    fn comments_in_the_key_file_are_skipped() {
        assert_eq!(key_line("# no key yet\n\n"), None);
        assert_eq!(key_line("# release key\nabc\n"), Some("abc"));
    }

    #[test]
    fn the_bundled_key_decodes() {
        // A broken updater.pub would make every update fail its signature check.
        if let Some(line) = key_line(BUNDLED_KEY) {
            let text = base64_text(line, "update key").expect("updater.pub is base64");
            minisign_verify::PublicKey::decode(&text).expect("updater.pub holds a minisign public key");
        }
    }

    #[test]
    fn a_cached_setup_is_reused_and_a_bad_one_replaced() {
        let dir = tempfile::tempdir().unwrap();
        let r = release("0.1.1");
        let cached = dir.path().join("Sovngarde-Setup-0.1.1.exe");
        std::fs::write(&cached, PAYLOAD).unwrap();
        let path = download(&r, dir.path(), TEST_KEY, &|_, _| {}, &AtomicBool::new(false)).unwrap();
        assert_eq!(path, cached);

        // A damaged file is removed, then the link (not reachable here: not a web address) is tried.
        std::fs::write(&cached, b"damaged").unwrap();
        let mut local = r.clone();
        local.url = "C:\\nowhere\\Sovngarde-Setup.exe".into();
        assert!(download(&local, dir.path(), TEST_KEY, &|_, _| {}, &AtomicBool::new(false)).is_err());
        assert!(!cached.exists());
    }

    #[test]
    fn old_downloads_are_cleaned() {
        let dir = tempfile::tempdir().unwrap();
        let keep = dir.path().join("Sovngarde-Setup-0.3.0.exe");
        for name in
            ["Sovngarde-Setup-0.2.0.exe", "Sovngarde-Setup-0.3.0.exe", "Sovngarde-Setup-0.3.0.exe.part", "other.txt"]
        {
            std::fs::write(dir.path().join(name), b"x").unwrap();
        }
        clean_downloads(dir.path(), Some(&keep));
        let mut left: Vec<String> =
            std::fs::read_dir(dir.path()).unwrap().map(|e| e.unwrap().file_name().to_string_lossy().into()).collect();
        left.sort();
        assert_eq!(left, ["Sovngarde-Setup-0.3.0.exe", "other.txt"]);
    }

    #[test]
    fn setup_arguments() {
        assert_eq!(setup_args(42, true, "pt-BR"), ["--update", "--wait-pid", "42", "--relaunch", "--lang", "pt-BR"]);
        assert_eq!(setup_args(42, false, "en-US"), ["--update", "--wait-pid", "42", "--silent"]);
    }
}
