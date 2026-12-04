//! Sovngarde's installer, updater and uninstaller: one small program, for the current user, no admin rights.
//!
//! - `Sovngarde-Setup-<version>.exe` carries the app inside (a zip appended to the program, see [`payload`]).
//!   It installs, updates or reinstalls, in its own window (`ui/`, the same look as the app).
//! - The app starts it to apply an update: `--update --wait-pid <pid> --relaunch` (window, no clicks) or
//!   `--update --silent --wait-pid <pid>` when Sovngarde closes with an update ready.
//! - `uninstall.exe` in the install folder is the same program without the app inside.
//!
//! Domain logic (Skyrim, MO2, the mod list) is not here: this only puts the app's files in place.
use std::cmp::Ordering;

pub mod payload;

#[cfg(windows)]
pub mod install;
#[cfg(windows)]
pub mod system;
#[cfg(windows)]
pub mod window;

/// The installer's web UI, embedded by `build.rs` from `dist-setup/`.
pub mod ui {
    include!(concat!(env!("OUT_DIR"), "/ui_assets.rs"));

    /// The page, when the UI was built.
    pub fn page() -> Option<&'static [u8]> {
        asset("setup.html")
    }

    pub fn asset(path: &str) -> Option<&'static [u8]> {
        ASSETS.iter().find(|(p, _)| *p == path).map(|(_, bytes)| *bytes)
    }
}

/// This program's version (the workspace's), also the app version inside a release build.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

/// "0.10.0" > "0.9.2". A pre-release tag sorts before its release ("0.2.0-rc.1" < "0.2.0").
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

/// `--name value`
pub fn arg(args: &[String], name: &str) -> Option<String> {
    args.iter().position(|a| a == name).and_then(|i| args.get(i + 1)).cloned()
}

pub fn has(args: &[String], name: &str) -> bool {
    args.iter().any(|a| a == name)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn versions_compare_by_number() {
        assert_eq!(compare_versions("0.10.0", "0.9.2"), Ordering::Greater);
        assert_eq!(compare_versions("0.2.0", "0.2"), Ordering::Equal);
        assert_eq!(compare_versions("v1.0.0", "1.0.0"), Ordering::Equal);
        assert_eq!(compare_versions("0.2.0-rc.1", "0.2.0"), Ordering::Less);
        assert_eq!(compare_versions("0.2.1-rc.1", "0.2.0"), Ordering::Greater);
    }

    #[test]
    fn reads_flags() {
        let args: Vec<String> = ["--update", "--wait-pid", "42"].iter().map(|s| s.to_string()).collect();
        assert!(has(&args, "--update"));
        assert_eq!(arg(&args, "--wait-pid").as_deref(), Some("42"));
        assert_eq!(arg(&args, "--dir"), None);
    }
}
