//! List updates from GitHub, without an app release.
//!
//! A `list-v*` tag runs `.github/workflows/modlist.yml`, which signs `modlist/manifest.json` with the release key
//! and uploads it with its signature to the `modlist` release. The app downloads both, checks the signature
//! against the key compiled in (`updater.pub`, the same as app updates), and keeps them in `<config>/list/`. The
//! signature's trusted comment names the list version (`tauri signer sign --app-version`), so a tampered file
//! can't pass an old list off as new.
//!
//! [`current`] is the list the app offers: the downloaded one when it verifies, fits this app and is newer than
//! the one compiled in; else the compiled-in one. The player installs it from the Mod list stage, so an update
//! never changes their game by itself.

use std::cmp::Ordering;
use std::io::Read;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::constants::USER_AGENT;
use crate::error::IoContext;
use crate::listoptions;
use crate::manifest::{self, Manifest};
use crate::modlist::{self, ModState};
use crate::update::{self, compare_versions};
use crate::workspace::Layout;
use crate::{Error, Result};

/// The latest published list.
pub const FEED_URL: &str = "https://github.com/ldallacqua/sovngarde/releases/download/modlist/manifest.json";
/// A different feed (file path or URL), for tests. Its signature is the same path with `.sig` added.
pub const URL_OVERRIDE_ENV: &str = "SOVNGARDE_LIST_URL";
/// Where a list version's notes are.
const RELEASE_PAGE: &str = "https://github.com/ldallacqua/sovngarde/releases/tag/list-v";
/// A manifest larger than this is not a list.
const MAX_SIZE: usize = 16 * 1024 * 1024;
const MANIFEST_FILE: &str = "manifest.json";
const SIGNATURE_FILE: &str = "manifest.json.sig";

/// The result of a check against GitHub.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FeedCheck {
    /// The published list's version.
    pub version: String,
    /// It needs this Sovngarde version or newer, which this one isn't.
    pub needs_app: Option<String>,
    /// It wasn't in the cache yet.
    pub changed: bool,
}

/// A newer list than the one installed, and what updating to it does.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ListUpdate {
    pub version: String,
    /// The installed version.
    pub from: String,
    /// Saves made on the installed version keep working (the new list's `savesFrom` is that version or older).
    pub saves_safe: bool,
    pub added: usize,
    pub changed: usize,
    pub removed: usize,
    /// Bytes to download.
    pub download_size: u64,
    /// The version's notes on GitHub.
    pub notes_url: String,
    /// Settings the update adds to Game options, and settings it changes: the player may want to look.
    pub options_added: Vec<listoptions::OptionName>,
    pub options_changed: Vec<listoptions::OptionName>,
    /// Bethesda's plugins the update cleans first (SSEEdit, minutes): 0 when the cleaning is already the list's.
    pub clean_plugins: usize,
}

/// A published list that needs a newer Sovngarde.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct NeedsApp {
    pub version: String,
    pub min_app_version: String,
}

/// What a verified feed file holds.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Feed {
    Usable(Box<Manifest>),
    /// A list for a newer app: only its head was read, since its format may be newer too.
    NeedsApp(NeedsApp),
}

/// The fields every manifest version keeps, read before the rest.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Head {
    schema: u32,
    version: String,
    min_app_version: String,
}

pub fn cache_dir() -> PathBuf {
    crate::settings::config_dir().join("list")
}

/// The list this app offers: the newer of the compiled-in list and a verified download.
pub fn current() -> Result<Manifest> {
    let bundled = manifest::bundled()?;
    Ok(choose(bundled, cached_in(&cache_dir(), update::public_key())))
}

/// A published list that this app is too old for, when there is one newer than [`current`].
pub fn needs_app() -> Option<NeedsApp> {
    match read_cache(&cache_dir(), update::public_key()?) {
        Some(Feed::NeedsApp(needs)) => {
            let offered = current().ok()?;
            (compare_versions(&needs.version, &offered.version) == Ordering::Greater).then_some(needs)
        }
        _ => None,
    }
}

/// Download the published list, check it, and keep it when it verifies.
pub fn fetch() -> Result<FeedCheck> {
    let key = update::public_key().ok_or_else(|| Error::Other("This build has no signing key.".into()))?;
    let source = std::env::var(URL_OVERRIDE_ENV).ok().filter(|v| !v.trim().is_empty());
    let source = source.unwrap_or_else(|| FEED_URL.to_string());
    let bytes = read_source(&source)?;
    let signature = String::from_utf8(read_source(&format!("{source}.sig"))?)
        .map_err(|_| Error::Other("The list's signature is not text.".into()))?;
    store_in(&cache_dir(), &bytes, &signature, key)
}

/// What updating from the installed list to `offered` does, when `offered` is newer.
pub fn pending_update(layout: &Layout, offered: &Manifest) -> Option<ListUpdate> {
    let lock = modlist::load_lock(layout)?;
    if lock.version.is_empty() || compare_versions(&offered.version, &lock.version) != Ordering::Greater {
        return None;
    }
    let status = modlist::status(layout, offered);
    let count = |state: ModState| status.mods.iter().filter(|m| m.state == state).count();
    let (options_added, options_changed) = listoptions::update_changes(&lock.options, &offered.options);
    Some(ListUpdate {
        version: offered.version.clone(),
        saves_safe: offered
            .saves_from
            .as_deref()
            .is_some_and(|from| compare_versions(&lock.version, from) != Ordering::Less),
        from: lock.version.clone(),
        added: count(ModState::Pending),
        changed: count(ModState::Changed),
        removed: lock.mods.iter().filter(|l| !offered.mods.iter().any(|m| m.id == l.id)).count(),
        download_size: status.download_size,
        notes_url: format!("{RELEASE_PAGE}{}", offered.version),
        options_added,
        options_changed,
        clean_plugins: offered
            .clean
            .as_ref()
            .filter(|c| !crate::clean::is_current(layout, Some(c)))
            .map_or(0, |c| c.plugins.len()),
    })
}

fn choose(bundled: Manifest, cached: Option<Manifest>) -> Manifest {
    match cached {
        Some(feed)
            if compare_versions(&feed.version, &bundled.version) == Ordering::Greater && feed.game == bundled.game =>
        {
            feed
        }
        _ => bundled,
    }
}

fn cached_in(dir: &Path, key: Option<&str>) -> Option<Manifest> {
    match read_cache(dir, key?)? {
        Feed::Usable(manifest) => Some(*manifest),
        Feed::NeedsApp(_) => None,
    }
}

fn read_cache(dir: &Path, key: &str) -> Option<Feed> {
    let bytes = std::fs::read(dir.join(MANIFEST_FILE)).ok()?;
    let signature = std::fs::read_to_string(dir.join(SIGNATURE_FILE)).ok()?;
    accept(&bytes, &signature, key).ok()
}

fn store_in(dir: &Path, bytes: &[u8], signature: &str, key: &str) -> Result<FeedCheck> {
    let feed = accept(bytes, signature, key)?;
    let (version, needs_app) = match &feed {
        Feed::Usable(manifest) => (manifest.version.clone(), None),
        Feed::NeedsApp(needs) => (needs.version.clone(), Some(needs.min_app_version.clone())),
    };
    let same = std::fs::read(dir.join(MANIFEST_FILE)).is_ok_and(|old| old == bytes)
        && std::fs::read_to_string(dir.join(SIGNATURE_FILE)).is_ok_and(|old| old.trim() == signature.trim());
    if !same {
        std::fs::create_dir_all(dir).at(dir)?;
        write_atomic(&dir.join(SIGNATURE_FILE), signature.trim().as_bytes())?;
        write_atomic(&dir.join(MANIFEST_FILE), bytes)?;
    }
    Ok(FeedCheck { version, needs_app, changed: !same })
}

/// Verify a feed file and read it: the signature, its version, and whether this app can use it.
fn accept(bytes: &[u8], signature: &str, key: &str) -> Result<Feed> {
    if bytes.len() > MAX_SIZE {
        return Err(Error::Other(format!("The published list is {} bytes: too large.", bytes.len())));
    }
    let text = std::str::from_utf8(bytes).map_err(|_| Error::Other("The published list is not text.".into()))?;
    let head: Head =
        serde_json::from_str(text).map_err(|e| Error::Other(format!("The published list is not valid: {e}")))?;
    update::verify_signed(bytes, signature, key, &head.version, "published list", "its manifest")?;
    if head.schema > manifest::SCHEMA_VERSION
        || compare_versions(&head.min_app_version, update::current_version()) == Ordering::Greater
    {
        return Ok(Feed::NeedsApp(NeedsApp { version: head.version, min_app_version: head.min_app_version }));
    }
    Ok(Feed::Usable(Box::new(manifest::parse(text)?)))
}

fn read_source(source: &str) -> Result<Vec<u8>> {
    if source.starts_with("https://") || source.starts_with("http://") {
        let mut response = match ureq::get(source).header("User-Agent", USER_AGENT).call() {
            Ok(response) => response,
            Err(ureq::Error::StatusCode(404)) => {
                return Err(Error::Other(format!("Nothing is published at {source} yet.")));
            }
            Err(e) => return Err(e.into()),
        };
        let mut bytes = Vec::new();
        response.body_mut().as_reader().take(MAX_SIZE as u64 + 1).read_to_end(&mut bytes).at(source)?;
        Ok(bytes)
    } else {
        std::fs::read(source).at(source)
    }
}

fn write_atomic(path: &Path, bytes: &[u8]) -> Result<()> {
    let temp = path.with_extension("part");
    std::fs::write(&temp, bytes).at(&temp)?;
    std::fs::rename(&temp, path).at(path)
}

#[cfg(test)]
mod tests;
