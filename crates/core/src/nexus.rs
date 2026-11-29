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

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

use crate::constants::{APP_NAME, USER_AGENT};
use crate::{Error, Result};

pub const API_BASE: &str = "https://api.nexusmods.com/v1";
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
    let response = ureq::get(format!("{API_BASE}/users/validate.json"))
        .header("apikey", key)
        .header("Application-Name", APP_NAME)
        .header("Application-Version", env!("CARGO_PKG_VERSION"))
        .header("User-Agent", USER_AGENT)
        .header("Accept", "application/json")
        .call();
    let mut response = match response {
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
