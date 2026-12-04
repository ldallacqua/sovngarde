//! The Microsoft Visual C++ runtime that the list's SKSE plugins need.
//!
//! Community Shaders, Crash Logger, NGIO, Terrain Helper and Display Tweaks link to `msvcp140.dll` and the
//! other runtime DLLs instead of carrying them. Without the runtime, or with one older than the compiler that
//! built them, Windows can't load them and SKSE skips them. The newest linker among them is 14.52; 14.40 is the
//! oldest runtime they were checked with (`modlist/research/crash-logger.md`).
//!
//! The runtime's installer records its version under
//! `HKLM\SOFTWARE\Microsoft\VisualStudio\14.0\VC\Runtimes\x64` (`Installed`, `Major`, `Minor`, `Bld`).
//! Installing it changes Windows, so Sovngarde only links to Microsoft's installer; the player runs it.

use std::cmp::Ordering;

use serde::Serialize;

use crate::update::compare_versions;
use crate::{Error, Result};

/// The oldest runtime the list's plugins work with.
pub const MIN_VERSION: &str = "14.40";
/// Microsoft's permanent link to the latest x64 installer.
pub const DOWNLOAD_URL: &str = "https://aka.ms/vs/17/release/vc_redist.x64.exe";

/// What is installed, and whether it is enough.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct VcRuntime {
    /// `Major.Minor.Build`, when the x64 runtime is installed.
    pub version: Option<String>,
    pub minimum: &'static str,
    pub ok: bool,
    pub download_url: &'static str,
}

/// Read the installed runtime from the registry.
pub fn check() -> VcRuntime {
    evaluate(installed_version())
}

/// Stop with a clear message when the runtime is missing or too old.
pub fn require() -> Result<()> {
    problem(&check()).map_or(Ok(()), |message| Err(Error::Precondition(message)))
}

fn problem(runtime: &VcRuntime) -> Option<String> {
    if runtime.ok {
        return None;
    }
    let found = match &runtime.version {
        Some(version) => format!("Version {version} is installed."),
        None => "It isn't installed.".to_string(),
    };
    Some(format!(
        "The list's SKSE plugins need the Microsoft Visual C++ 2015-2022 runtime (x64), {MIN_VERSION} or newer. \
         {found} Get it from {DOWNLOAD_URL}, run it, then try again."
    ))
}

fn evaluate(version: Option<String>) -> VcRuntime {
    let ok = version.as_deref().is_some_and(|v| compare_versions(v, MIN_VERSION) != Ordering::Less);
    VcRuntime { version, minimum: MIN_VERSION, ok, download_url: DOWNLOAD_URL }
}

#[cfg(windows)]
fn installed_version() -> Option<String> {
    use winreg::RegKey;
    use winreg::enums::{HKEY_LOCAL_MACHINE, KEY_READ, KEY_WOW64_32KEY, KEY_WOW64_64KEY};

    const KEY: &str = r"SOFTWARE\Microsoft\VisualStudio\14.0\VC\Runtimes\x64";
    // The x64 installer writes to the 64-bit view; some versions also (or only) to the 32-bit one.
    [KEY_WOW64_64KEY, KEY_WOW64_32KEY].into_iter().find_map(|view| {
        let key = RegKey::predef(HKEY_LOCAL_MACHINE).open_subkey_with_flags(KEY, KEY_READ | view).ok()?;
        let installed: u32 = key.get_value("Installed").ok()?;
        if installed != 1 {
            return None;
        }
        let part = |name: &str| key.get_value::<u32, _>(name).ok();
        match (part("Major"), part("Minor"), part("Bld")) {
            (Some(major), Some(minor), Some(build)) => Some(format!("{major}.{minor}.{build}")),
            // Older installers only wrote `Version`, as "v14.29.30133.00".
            _ => key.get_value::<String, _>("Version").ok().map(|v| v.trim_start_matches('v').to_string()),
        }
    })
}

#[cfg(not(windows))]
fn installed_version() -> Option<String> {
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn judges_the_version_against_the_minimum() {
        assert!(evaluate(Some("14.51.36247".into())).ok);
        assert!(evaluate(Some("14.40.33810".into())).ok);
        assert!(evaluate(Some("14.40".into())).ok);
        assert!(!evaluate(Some("14.38.33135".into())).ok);
        assert!(!evaluate(Some("14.29.30133.00".into())).ok);
        assert!(!evaluate(None).ok);
        assert_eq!(evaluate(None).minimum, MIN_VERSION);
    }

    #[test]
    fn the_message_says_what_to_do() {
        assert_eq!(problem(&evaluate(Some("14.51.36247".into()))), None);
        let missing = problem(&evaluate(None)).unwrap();
        assert!(missing.contains("isn't installed") && missing.contains(DOWNLOAD_URL), "{missing}");
        let old = problem(&evaluate(Some("14.38.33135".into()))).unwrap();
        assert!(old.contains("Version 14.38.33135 is installed") && old.contains(MIN_VERSION), "{old}");
    }
}
