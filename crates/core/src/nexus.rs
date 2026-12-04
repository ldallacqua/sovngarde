//! Nexus Mods connection.
//!
//! The user pastes their personal API key (nexusmods.com → Site preferences →
//! API Keys). Sovngarde validates it against the public API and stores it in
//! Windows Credential Manager — never in a file:
//!
//! - `Sovngarde_NexusApiKey` — Sovngarde's own copy.
//! - `ModOrganizer2_APIKEY` — the entry Mod Organizer 2 reads, so MO2 is signed in
//!   to Nexus too (optional, on by default).
//!
//! Only the public profile (name, premium flags) is kept in `settings.json`.
//!
//! Mod list support: [`file_info`] reads a file's public facts (no key needed) for
//! `sovngarde modlist build`; [`download_link`] gets a CDN link, which the API only
//! gives Premium accounts. [`graphql`] sends any query to the public API; the curator
//! tools in [`crate::curate`] use it, and [`md5_search`] to check a download.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

use crate::constants::{APP_NAME, USER_AGENT};
use crate::{Error, Result};

pub const API_BASE: &str = "https://api.nexusmods.com/v1";
pub const GRAPHQL_URL: &str = "https://api.nexusmods.com/v2/graphql";
/// Skyrim Special Edition on Nexus Mods: URL domain and numeric id.
pub const GAME_DOMAIN: &str = "skyrimspecialedition";
pub const GAME_ID: u32 = 1704;
pub const PREMIUM_REQUIRED: &str = "Automatic downloads need a Nexus Mods Premium account. Upgrade on nexusmods.com, then connect your account again in the Nexus stage.";
pub const API_KEYS_PAGE: &str = "https://next.nexusmods.com/settings/api-keys";
const SOVNGARDE_CREDENTIAL: &str = "Sovngarde_NexusApiKey";
const MO2_CREDENTIAL: &str = "ModOrganizer2_APIKEY";

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct NexusAccount {
    pub user_id: u64,
    pub name: String,
    pub is_premium: bool,
    pub is_supporter: bool,
    pub profile_url: Option<String>,
    pub validated_at: DateTime<Utc>,
    /// The key was also written to Mod Organizer 2's credential.
    pub shared_with_mo2: bool,
}

#[derive(Deserialize)]
struct ValidateResponse {
    #[serde(default)]
    user_id: u64,
    #[serde(default)]
    name: String,
    #[serde(default)]
    is_premium: bool,
    #[serde(default)]
    is_supporter: bool,
    #[serde(default)]
    profile_url: Option<String>,
}

fn check_shape(key: &str) -> Result<&str> {
    let key = key.trim();
    if key.len() < 16 || key.len() > 1024 || !key.chars().all(|c| c.is_ascii_graphic()) {
        return Err(Error::Precondition(
            "That doesn't look like a Nexus Mods API key. Copy the personal API key from your Nexus account settings."
                .into(),
        ));
    }
    Ok(key)
}

/// Ask Nexus who this key belongs to. Does not store anything.
pub fn validate(key: &str) -> Result<NexusAccount> {
    let key = check_shape(key)?;
    let mut response = match api_get(key, &format!("{API_BASE}/users/validate.json")) {
        Ok(r) => r,
        Err(ureq::Error::StatusCode(401 | 403)) => {
            return Err(Error::Precondition(
                "Nexus Mods rejected this API key. Check that you copied all of it.".into(),
            ));
        }
        Err(ureq::Error::StatusCode(429)) => {
            return Err(Error::Precondition("Nexus Mods rate limit reached. Try again in a minute.".into()));
        }
        Err(e) => return Err(e.into()),
    };
    let body: ValidateResponse = response.body_mut().read_json()?;
    Ok(NexusAccount {
        user_id: body.user_id,
        name: body.name,
        is_premium: body.is_premium,
        is_supporter: body.is_supporter,
        profile_url: body.profile_url,
        validated_at: Utc::now(),
        shared_with_mo2: false,
    })
}

fn api_get(key: &str, url: &str) -> std::result::Result<ureq::http::Response<ureq::Body>, ureq::Error> {
    ureq::get(url)
        .header("apikey", key)
        .header("Application-Name", APP_NAME)
        .header("Application-Version", env!("CARGO_PKG_VERSION"))
        .header("User-Agent", USER_AGENT)
        .header("Accept", "application/json")
        .call()
}

/// A Nexus file's public facts.
#[derive(Debug, Clone)]
pub struct FileInfo {
    pub name: String,
    pub version: String,
    /// `MAIN`, `OPTIONAL`, `UPDATE`, `MISCELLANEOUS`, `OLD_VERSION`, `ARCHIVED`, …
    pub category: String,
    /// The exact size in bytes. Nexus leaves it out for some files (Upscaling's 1.4.0).
    pub size: Option<u64>,
}

/// Send one query to the public GraphQL API (no API key) and return its `data`.
pub fn graphql(query: &str, variables: serde_json::Value) -> Result<serde_json::Value> {
    let mut response = match ureq::post(GRAPHQL_URL)
        .header("User-Agent", USER_AGENT)
        .header("Accept", "application/json")
        .send_json(serde_json::json!({ "query": query, "variables": variables }))
    {
        Ok(r) => r,
        Err(ureq::Error::StatusCode(429)) => {
            return Err(Error::Precondition("Nexus Mods rate limit reached. Try again in a minute.".into()));
        }
        Err(e) => return Err(e.into()),
    };
    let mut body: serde_json::Value = response.body_mut().read_json()?;
    if let Some(errors) = body.get("errors") {
        return Err(Error::Http(format!("Nexus Mods GraphQL error: {errors}")));
    }
    Ok(body.get_mut("data").map(serde_json::Value::take).unwrap_or_default())
}

/// Look a file up through the public GraphQL API (no API key needed).
pub fn file_info(mod_id: u64, file_id: u64) -> Result<FileInfo> {
    let data = graphql(
        "query($id: ID!) { modFiles(modId: $id, gameId: 1704) { fileId name version category sizeInBytes } }",
        serde_json::json!({ "id": mod_id }),
    )?;
    // Large numbers may come back as strings.
    let number = |v: &serde_json::Value| v.as_u64().or_else(|| v.as_str().and_then(|s| s.parse().ok()));
    let text = |v: &serde_json::Value| v.as_str().unwrap_or_default().to_string();
    let file = data
        .pointer("/modFiles")
        .and_then(|files| files.as_array())
        .and_then(|files| files.iter().find(|f| number(&f["fileId"]) == Some(file_id)))
        .ok_or_else(|| {
            Error::Precondition(format!("Nexus Mods has no file {file_id} for mod {mod_id} (removed or hidden)"))
        })?;
    Ok(FileInfo {
        name: text(&file["name"]),
        version: text(&file["version"]),
        category: text(&file["category"]),
        size: number(&file["sizeInBytes"]).filter(|&bytes| bytes > 0),
    })
}

/// A CDN link for one file. Only Premium accounts get links without visiting the site.
pub fn download_link(key: &str, mod_id: u64, file_id: u64) -> Result<String> {
    #[derive(Deserialize)]
    struct Link {
        #[serde(rename = "URI")]
        uri: String,
    }
    let url = format!("{API_BASE}/games/{GAME_DOMAIN}/mods/{mod_id}/files/{file_id}/download_link.json");
    // Errors are read, not raised: a 403 says why in its body, and Premium is only one reason.
    let mut response = ureq::get(&url)
        .config()
        .http_status_as_error(false)
        .build()
        .header("apikey", key)
        .header("Application-Name", APP_NAME)
        .header("Application-Version", env!("CARGO_PKG_VERSION"))
        .header("User-Agent", USER_AGENT)
        .header("Accept", "application/json")
        .call()?;
    match response.status().as_u16() {
        200..=299 => {}
        401 => {
            return Err(Error::Precondition(
                "Nexus Mods rejected the stored API key. Connect your account again in the Nexus stage.".into(),
            ));
        }
        403 => {
            let body: serde_json::Value = response.body_mut().read_json().unwrap_or_default();
            let message = body["message"].as_str().unwrap_or_default().trim();
            return Err(Error::Precondition(if message.is_empty() || message.to_lowercase().contains("premium") {
                PREMIUM_REQUIRED.into()
            } else {
                format!("Nexus Mods refused file {file_id} of mod {mod_id}: {message}")
            }));
        }
        404 => {
            return Err(Error::Precondition(format!(
                "Nexus Mods no longer offers file {file_id} of mod {mod_id}. The mod list needs an update."
            )));
        }
        429 => return Err(Error::Precondition("Nexus Mods rate limit reached. Try again in a minute.".into())),
        status => {
            return Err(Error::Http(format!("Nexus Mods answered {status} for file {file_id} of mod {mod_id}.")));
        }
    }
    let links: Vec<Link> = response.body_mut().read_json()?;
    links.into_iter().next().map(|l| l.uri).ok_or_else(|| Error::Http("Nexus Mods returned no download link".into()))
}

/// The files Nexus lists for an archive's MD5, as (mod id, file id) pairs. Empty when Nexus
/// knows no file with this MD5. Needs an API key (any account).
pub fn md5_search(key: &str, md5: &str) -> Result<Vec<(u64, u64)>> {
    if md5.len() != 32 || !md5.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err(Error::Other(format!("'{md5}' is not an MD5")));
    }
    let url = format!("{API_BASE}/games/{GAME_DOMAIN}/mods/md5_search/{md5}.json");
    let mut response = match api_get(key, &url) {
        Ok(r) => r,
        Err(ureq::Error::StatusCode(404)) => return Ok(Vec::new()),
        Err(ureq::Error::StatusCode(401)) => {
            return Err(Error::Precondition(
                "Nexus Mods rejected the stored API key. Connect your account again in the Nexus stage.".into(),
            ));
        }
        Err(ureq::Error::StatusCode(429)) => {
            return Err(Error::Precondition("Nexus Mods rate limit reached. Try again in a minute.".into()));
        }
        Err(e) => return Err(e.into()),
    };
    let hits: serde_json::Value = response.body_mut().read_json()?;
    let number = |v: &serde_json::Value| v.as_u64().or_else(|| v.as_str().and_then(|s| s.parse().ok()));
    Ok(hits
        .as_array()
        .map(|hits| {
            hits.iter()
                .filter_map(|h| Some((number(&h["mod"]["mod_id"])?, number(&h["file_details"]["file_id"])?)))
                .collect()
        })
        .unwrap_or_default())
}

/// Validate and store the key. Returns the account to save in settings.
pub fn connect(key: &str, share_with_mo2: bool) -> Result<NexusAccount> {
    let mut account = validate(key)?;
    let key = check_shape(key)?;
    credentials::write(SOVNGARDE_CREDENTIAL, &account.name, key)?;
    if share_with_mo2 {
        credentials::write(MO2_CREDENTIAL, "APIKEY", key)?;
        account.shared_with_mo2 = true;
    }
    Ok(account)
}

/// Remove the stored keys (Sovngarde's, and MO2's when we wrote it).
pub fn disconnect(account: Option<&NexusAccount>) {
    credentials::delete(SOVNGARDE_CREDENTIAL);
    if account.is_none_or(|a| a.shared_with_mo2) {
        credentials::delete(MO2_CREDENTIAL);
    }
}

/// The stored API key, if any (Sovngarde's entry first, then MO2's).
pub fn stored_key() -> Option<String> {
    credentials::read(SOVNGARDE_CREDENTIAL).or_else(|| credentials::read(MO2_CREDENTIAL))
}

pub fn has_stored_key() -> bool {
    stored_key().is_some()
}

/// Generic credentials in Windows Credential Manager. Secrets are stored as
/// UTF-16 (no terminator), the same format Mod Organizer 2 uses.
#[cfg(windows)]
mod credentials {
    use std::ptr::null_mut;

    use windows_sys::Win32::Foundation::FILETIME;
    use windows_sys::Win32::Security::Credentials::{
        CRED_PERSIST_LOCAL_MACHINE, CRED_TYPE_GENERIC, CREDENTIALW, CredDeleteW, CredFree, CredReadW, CredWriteW,
    };

    use crate::{Error, Result};

    fn wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(std::iter::once(0)).collect()
    }

    pub fn write(target: &str, user: &str, secret: &str) -> Result<()> {
        let mut target_w = wide(target);
        let mut user_w = wide(user);
        let mut blob: Vec<u16> = secret.encode_utf16().collect();
        let credential = CREDENTIALW {
            Flags: 0,
            Type: CRED_TYPE_GENERIC,
            TargetName: target_w.as_mut_ptr(),
            Comment: null_mut(),
            LastWritten: FILETIME { dwLowDateTime: 0, dwHighDateTime: 0 },
            CredentialBlobSize: (blob.len() * 2) as u32,
            CredentialBlob: blob.as_mut_ptr().cast(),
            Persist: CRED_PERSIST_LOCAL_MACHINE,
            AttributeCount: 0,
            Attributes: null_mut(),
            TargetAlias: null_mut(),
            UserName: user_w.as_mut_ptr(),
        };
        // SAFETY: every pointer in `credential` refers to a live, NUL-terminated
        // (or length-delimited) buffer owned by this function.
        let ok = unsafe { CredWriteW(&credential, 0) };
        if ok == 0 {
            return Err(Error::Other(format!(
                "Could not save the credential '{target}': {}",
                std::io::Error::last_os_error()
            )));
        }
        Ok(())
    }

    pub fn read(target: &str) -> Option<String> {
        let target_w = wide(target);
        let mut credential: *mut CREDENTIALW = null_mut();
        // SAFETY: `target_w` is NUL-terminated; on success the API allocates
        // `credential`, which is released with CredFree below.
        let ok = unsafe { CredReadW(target_w.as_ptr(), CRED_TYPE_GENERIC, 0, &mut credential) };
        if ok == 0 || credential.is_null() {
            return None;
        }
        // SAFETY: CredReadW succeeded, so `credential` points to a valid CREDENTIALW
        // whose blob holds `CredentialBlobSize` bytes.
        let secret = unsafe {
            let c = &*credential;
            let bytes = if c.CredentialBlob.is_null() {
                &[][..]
            } else {
                std::slice::from_raw_parts(c.CredentialBlob, c.CredentialBlobSize as usize)
            };
            let units: Vec<u16> = bytes.as_chunks::<2>().0.iter().map(|b| u16::from_le_bytes(*b)).collect();
            String::from_utf16(&units).ok()
        };
        // SAFETY: allocated by CredReadW.
        unsafe { CredFree(credential.cast()) };
        secret.filter(|s| !s.is_empty())
    }

    pub fn delete(target: &str) {
        let target_w = wide(target);
        // SAFETY: `target_w` is NUL-terminated. A missing credential is not an error here.
        unsafe { CredDeleteW(target_w.as_ptr(), CRED_TYPE_GENERIC, 0) };
    }
}

#[cfg(not(windows))]
mod credentials {
    use crate::{Error, Result};
    pub fn write(_target: &str, _user: &str, _secret: &str) -> Result<()> {
        Err(Error::Other("Credential storage is only implemented on Windows".into()))
    }
    pub fn read(_target: &str) -> Option<String> {
        None
    }
    pub fn delete(_target: &str) {}
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_obviously_invalid_keys() {
        assert!(check_shape("short").is_err());
        assert!(check_shape("has spaces inside the key value").is_err());
        assert!(check_shape("  abcdefghijklmnopqrstuvwxyz0123456789==--  ").is_ok());
    }
}
