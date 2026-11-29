//! Root Builder, the Mod Organizer 2 plugin by Kezyma that keeps the game folder vanilla.
//!
//! Some files must sit next to `SkyrimSE.exe` (the SKSE loader, ENB, engine-fix
//! preloaders), where MO2's virtual file system cannot reach. A mod keeps them in a
//! `Root/` folder instead. When a program starts through MO2, Root Builder copies every
//! enabled mod's `Root/` into the Stock Game; when it closes, Root Builder removes them
//! and restores any game file they replaced. Between play sessions the Stock Game holds
//! only vanilla files.
//!
//! Sovngarde installs the plugin into `MO2/plugins/rootbuilder/` and writes the settings
//! it relies on (copy mode, autobuild, redirect) into `ModOrganizer.ini`.

use std::path::{Path, PathBuf};

use crate::archive;
use crate::constants::*;
use crate::download;
use crate::error::IoContext;
use crate::events::StepContext;
use crate::ini::IniDocument;
use crate::workspace::Layout;
use crate::{Error, Result};

/// The folder inside an MO2 mod whose content Root Builder deploys to the game folder.
pub const ROOT_DIR: &str = "Root";

/// Root Builder's default exclusions. It ignores a whole mod whose `Root/` holds one of them.
pub const EXCLUDED: [&str; 4] = ["Data", "Data Files", "Saves", "Morrowind.ini"];

/// MO2 stores plugin settings as `[Plugins] RootBuilder\<name>=<value>`.
const SETTINGS: [(&str, &str); 8] = [
    ("enabled", "true"),
    // Build when a program starts through MO2, clear when it closes.
    ("autobuild", "true"),
    // An executable registered from a mod's Root/ folder runs from the game folder.
    ("redirect", "true"),
    // Copy mode: real copies work for every file type (USVFS cannot serve loaders and DLLs).
    ("copyfiles", "**"),
    // Back up game files a root mod replaces, and restore them on clear.
    ("backup", "true"),
    ("cache", "true"),
    ("hash", "true"),
    // Sovngarde arranges mod folders itself.
    ("installer", "false"),
];

pub fn plugin_dir(layout: &Layout) -> PathBuf {
    layout.mo2().join("plugins").join("rootbuilder")
}

pub fn is_installed(layout: &Layout) -> bool {
    plugin_dir(layout).join("__init__.py").is_file()
}

/// Version declared by the plugin itself (`mobase.VersionInfo(5, 1, 1)`).
pub fn installed_version(layout: &Layout) -> Option<String> {
    let path = plugin_dir(layout).join("plugin").join("rootbuilder").join("core").join("rootbuilder_plugin.py");
    let source = std::fs::read_to_string(path).ok()?;
    let start = source.find("VersionInfo(")? + "VersionInfo(".len();
    let end = start + source[start..].find(')')?;
    let parts: Vec<&str> = source[start..end].split(',').map(str::trim).collect();
    parts.iter().all(|p| !p.is_empty() && p.bytes().all(|b| b.is_ascii_digit())).then(|| parts.join("."))
}

/// Download and install the pinned Root Builder release unless it is already there.
pub fn ensure_installed(ctx: &StepContext, layout: &Layout) -> Result<String> {
    if installed_version(layout).as_deref() == Some(ROOT_BUILDER_VERSION) {
        ctx.info(format!("Root Builder {ROOT_BUILDER_VERSION} is already installed"));
        return Ok(ROOT_BUILDER_VERSION.into());
    }
    let archive_path = layout.downloads().join(ROOT_BUILDER_ARCHIVE);
    download::download_file(ctx, ROOT_BUILDER_URL, &archive_path, Some(ROOT_BUILDER_SIZE))?;

    ctx.progress(None, "Extracting Root Builder");
    let staging = layout.downloads().join("_extract").join("rootbuilder");
    let _ = std::fs::remove_dir_all(&staging);
    archive::extract(&archive_path, &staging)?;
    install_from(ctx, layout, &staging)?;
    let _ = std::fs::remove_dir_all(&staging);
    Ok(ROOT_BUILDER_VERSION.into())
}

/// Copy an extracted release (`rootbuilder/__init__.py`, `rootbuilder/plugin/…`) into MO2.
fn install_from(ctx: &StepContext, layout: &Layout, staging: &Path) -> Result<()> {
    let base = archive::find_dir_containing(staging, "__init__.py")
        .filter(|dir| dir.join("plugin").join("rootbuilder").is_dir())
        .ok_or_else(|| Error::Archive("Root Builder's plugin folder was not found in its archive".into()))?;
    let target = plugin_dir(layout);
    // Only the plugin's code lives here; its build data and backups are in plugins/data/rootbuilder.
    if target.exists() {
        std::fs::remove_dir_all(&target).at(&target)?;
    }
    let files = archive::copy_dir(&base, &target)?;
    let version = installed_version(layout).unwrap_or_else(|| ROOT_BUILDER_VERSION.into());
    ctx.success(format!("Root Builder {version} installed as an MO2 plugin ({files} files)"));
    Ok(())
}

/// Write the settings Sovngarde relies on into `ModOrganizer.ini`.
pub fn configure(ini: &mut IniDocument) {
    for (name, value) in SETTINGS {
        ini.set("Plugins", &format!("RootBuilder\\{name}"), value);
    }
}

/// Paths (relative to the game folder, `\`-separated) that Root Builder can deploy: every
/// file in any MO2 mod's `Root/` folder, plus each top-level entry. The quarantine and the
/// stock manifest leave them alone, so a build still in place (game running, or MO2 closed
/// before it could clear) is never taken for leftovers of an old modded install.
pub fn deployable_paths(layout: &Layout) -> Vec<String> {
    let mut paths = Vec::new();
    for entry in std::fs::read_dir(layout.mo2_mods()).into_iter().flatten().flatten() {
        let root = entry.path().join(ROOT_DIR);
        if !root.is_dir() {
            continue;
        }
        for item in walkdir::WalkDir::new(&root).min_depth(1).into_iter().filter_map(|e| e.ok()) {
            if (item.depth() == 1 || item.file_type().is_file())
                && let Ok(rel) = item.path().strip_prefix(&root)
            {
                paths.push(rel.display().to_string().replace('/', "\\"));
            }
        }
    }
    paths.sort_by_key(|p| p.to_lowercase());
    paths.dedup_by(|a, b| a.eq_ignore_ascii_case(b));
    paths
}

/// Root Builder silently skips a mod whose `Root/` holds an excluded name; fail instead.
pub fn check_mod(mod_dir: &Path) -> std::result::Result<(), String> {
    let root = mod_dir.join(ROOT_DIR);
    match EXCLUDED.iter().find(|name| root.join(name).exists()) {
        Some(name) => Err(format!("its Root folder contains '{name}', so Root Builder would ignore the whole mod")),
        None => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn installs_configures_and_lists_root_files() {
        let dir = tempfile::tempdir().unwrap();
        let layout = Layout::new(dir.path());
        let ctx = StepContext::detached(crate::events::StepId::ModOrganizer);

        // Release layout: rootbuilder/__init__.py + rootbuilder/plugin/rootbuilder/...
        let staging = dir.path().join("staging");
        let core = staging.join("rootbuilder/plugin/rootbuilder/core");
        std::fs::create_dir_all(&core).unwrap();
        std::fs::create_dir_all(staging.join("rootbuilder/plugin/rootbuilder/ui")).unwrap();
        std::fs::write(staging.join("rootbuilder/__init__.py"), "").unwrap();
        std::fs::write(staging.join("rootbuilder/plugin/__init__.py"), "").unwrap();
        std::fs::write(
            core.join("rootbuilder_plugin.py"),
            "super().__init__(\"RootBuilder\", \"Root Builder\", mobase.VersionInfo(5, 1, 1))",
        )
        .unwrap();
        install_from(&ctx, &layout, &staging).unwrap();
        assert!(is_installed(&layout));
        assert_eq!(installed_version(&layout).as_deref(), Some("5.1.1"));

        let mut ini = IniDocument::default();
        configure(&mut ini);
        assert_eq!(ini.get("Plugins", "RootBuilder\\autobuild"), Some("true"));
        assert_eq!(ini.get("Plugins", "RootBuilder\\copyfiles"), Some("**"));

        let skse = layout.mo2_mods().join("SKSE64/Root");
        std::fs::create_dir_all(skse.join("Plugins")).unwrap();
        std::fs::write(skse.join("skse64_loader.exe"), "x").unwrap();
        std::fs::write(skse.join("Plugins/a.dll"), "x").unwrap();
        std::fs::create_dir_all(layout.mo2_mods().join("SkyUI/interface")).unwrap();
        assert_eq!(deployable_paths(&layout), ["Plugins", "Plugins\\a.dll", "skse64_loader.exe"]);

        assert!(check_mod(&layout.mo2_mods().join("SKSE64")).is_ok());
        std::fs::create_dir_all(skse.join("Data")).unwrap();
        assert!(check_mod(&layout.mo2_mods().join("SKSE64")).unwrap_err().contains("Data"));
    }
}
