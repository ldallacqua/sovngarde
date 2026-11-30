//! Windows compatibility settings for the Stock Game's executable.
//!
//! Skyrim does not declare itself DPI aware, so on a display scaled above 100% Windows scales
//! it: the game window comes out stretched, cropped or blurry. The usual fix is the
//! executable's Properties > Compatibility > "Change high DPI settings" > "Override high DPI
//! scaling behavior", scaling performed by "Application". That checkbox is a per-user registry
//! value under [`LAYERS_KEY`], named after the executable's full path: `~ HIGHDPIAWARE`.
//! Sovngarde writes the same value, so the Properties dialog shows the box ticked.

use std::path::Path;

use crate::Result;

/// Per-user compatibility settings, one value per executable path.
pub const LAYERS_KEY: &str = r"Software\Microsoft\Windows NT\CurrentVersion\AppCompatFlags\Layers";

/// "Scaling performed by: Application".
const HIGH_DPI_AWARE: &str = "HIGHDPIAWARE";

/// The setting's other choices ("System", "System (Enhanced)"); only one can apply.
const OTHER_DPI_MODES: [&str; 2] = ["DPIUNAWARE", "GDIDPISCALING"];

/// The layers string with "Scaling performed by: Application" chosen, other settings kept
/// (for example "Run as administrator" or a Windows version mode).
pub fn with_high_dpi_override(existing: &str) -> String {
    let mut layers: Vec<&str> = existing
        .split_whitespace()
        .filter(|layer| {
            *layer != "~"
                && !layer.eq_ignore_ascii_case(HIGH_DPI_AWARE)
                && !OTHER_DPI_MODES.iter().any(|other| layer.eq_ignore_ascii_case(other))
        })
        .collect();
    layers.push(HIGH_DPI_AWARE);
    format!("~ {}", layers.join(" "))
}

/// Choose "Scaling performed by: Application" for `exe`. Returns whether the setting changed.
pub fn ensure_high_dpi_override(exe: &Path) -> Result<bool> {
    ensure_in(LAYERS_KEY, exe)
}

#[cfg(windows)]
fn ensure_in(key_path: &str, exe: &Path) -> Result<bool> {
    use winreg::RegKey;
    use winreg::enums::HKEY_CURRENT_USER;

    let (key, _) = RegKey::predef(HKEY_CURRENT_USER).create_subkey(key_path)?;
    let name = exe.display().to_string().replace('/', "\\");
    let existing: String = key.get_value(&name).unwrap_or_default();
    let wanted = with_high_dpi_override(&existing);
    if existing == wanted {
        return Ok(false);
    }
    key.set_value(&name, &wanted)?;
    Ok(true)
}

#[cfg(not(windows))]
fn ensure_in(_key_path: &str, _exe: &Path) -> Result<bool> {
    Ok(false)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn application_scaling_replaces_the_other_dpi_choices_and_keeps_the_rest() {
        assert_eq!(with_high_dpi_override(""), "~ HIGHDPIAWARE");
        assert_eq!(with_high_dpi_override("~ HIGHDPIAWARE"), "~ HIGHDPIAWARE");
        assert_eq!(with_high_dpi_override("~ RUNASADMIN"), "~ RUNASADMIN HIGHDPIAWARE");
        assert_eq!(with_high_dpi_override("~ GDIDPISCALING DPIUNAWARE"), "~ HIGHDPIAWARE");
        assert_eq!(with_high_dpi_override("WIN7RTM dpiunaware"), "~ WIN7RTM HIGHDPIAWARE");
    }

    /// Writes under a throwaway key in HKCU, never the real compatibility settings.
    #[cfg(windows)]
    #[test]
    fn the_override_is_written_once() {
        use winreg::RegKey;
        use winreg::enums::HKEY_CURRENT_USER;

        // One level under Software, so deleting it leaves nothing behind.
        let key_path = format!(r"Software\sovngarde-test-layers-{}", std::process::id());
        let exe = Path::new(r"C:\Games\Sovngarde\Stock Game\SkyrimSE.exe");
        let first = ensure_in(&key_path, exe);
        let second = ensure_in(&key_path, exe);
        let value: std::io::Result<String> = RegKey::predef(HKEY_CURRENT_USER)
            .open_subkey(&key_path)
            .and_then(|k| k.get_value(exe.display().to_string()));
        let _ = RegKey::predef(HKEY_CURRENT_USER).delete_subkey_all(&key_path);
        assert!(first.unwrap());
        assert!(!second.unwrap());
        assert_eq!(value.unwrap(), "~ HIGHDPIAWARE");
    }
}
