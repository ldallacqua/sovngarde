//! SKSE64 2.0.20 (the build for runtime 1.5.97), installed as one MO2 mod.
//!
//! The loader and runtime DLLs must sit next to `SkyrimSE.exe`, which MO2's virtual
//! file system cannot provide, so they go in the mod's `Root/` folder and Root Builder
//! deploys them while the game runs (see [`crate::rootbuilder`]). The Papyrus scripts
//! sit at the mod's top level like any other mod. The Stock Game stays vanilla.

use std::path::{Path, PathBuf};

use crate::archive;
use crate::constants::*;
use crate::download;
use crate::error::IoContext;
use crate::events::StepContext;
use crate::mo2;
use crate::rootbuilder::ROOT_DIR;
use crate::workspace::Layout;
use crate::{Error, Result};

/// Files SKSE needs next to `SkyrimSE.exe`.
pub const ROOT_FILES: [&str; 3] = ["skse64_loader.exe", "skse64_1_5_97.dll", "skse64_steam_loader.dll"];

pub fn mod_dir(layout: &Layout) -> PathBuf {
    layout.mo2_mods().join(SKSE_MOD)
}

/// The loader inside the mod. MO2's SKSE executable points here; Root Builder runs it
/// from the game folder.
pub fn loader(layout: &Layout) -> PathBuf {
    mod_dir(layout).join(ROOT_DIR).join(ROOT_FILES[0])
}

pub fn is_installed(layout: &Layout) -> bool {
    let root = mod_dir(layout).join(ROOT_DIR);
    ROOT_FILES.iter().all(|f| root.join(f).is_file())
}

/// SKSE files an older Sovngarde copied straight into the Stock Game. Empty once the
/// SKSE mod exists: from then on, SKSE files in the game folder are Root Builder's build.
pub fn legacy_root_files(layout: &Layout) -> Vec<&'static str> {
    if mod_dir(layout).exists() {
        return vec![];
    }
    let stock = layout.stock_game();
    ROOT_FILES.into_iter().filter(|f| stock.join(f).is_file()).collect()
}

pub fn install(ctx: &StepContext, layout: &Layout) -> Result<()> {
    let archive_path = layout.downloads().join(SKSE_ARCHIVE);
    download::download_file(ctx, SKSE_URL, &archive_path, None)?;

    ctx.progress(None, "Extracting SKSE64");
    let staging = layout.downloads().join("_extract").join("skse");
    let _ = std::fs::remove_dir_all(&staging);
    archive::extract(&archive_path, &staging)?;
    let base = archive::find_dir_containing(&staging, ROOT_FILES[0])
        .ok_or_else(|| Error::Archive("skse64_loader.exe not found in the SKSE archive".into()))?;
    install_from(ctx, layout, &base)?;
    let _ = std::fs::remove_dir_all(&staging);
    Ok(())
}

/// Arrange an extracted SKSE folder as the MO2 mod `SKSE64`: `.exe` / `.dll` into `Root/`,
/// the `Data` content (scripts) at the mod's top level.
fn install_from(ctx: &StepContext, layout: &Layout, base: &Path) -> Result<()> {
    let dir = mod_dir(layout);
    if dir.exists() {
        std::fs::remove_dir_all(&dir).at(&dir)?;
    }
    let root = dir.join(ROOT_DIR);
    std::fs::create_dir_all(&root).at(&root)?;
    let mut root_files = 0;
    for entry in std::fs::read_dir(base).at(base)?.flatten() {
        let name = entry.file_name().to_string_lossy().to_lowercase();
        if entry.file_type().is_ok_and(|t| t.is_file()) && (name.ends_with(".exe") || name.ends_with(".dll")) {
            let target = root.join(entry.file_name());
            std::fs::copy(entry.path(), &target).at(&target)?;
            root_files += 1;
        }
    }

    let data = base.join("Data");
    let scripts = if data.is_dir() {
        archive::copy_dir(&data, &dir)?
    } else {
        ctx.warn("SKSE archive has no Data folder; scripts were not installed");
        0
    };
    let meta = format!(
        "[General]\r\ngameName=SkyrimSE\r\nmodid=30379\r\nversion={SKSE_VERSION}\r\ninstallationFile={SKSE_ARCHIVE}\r\nnotes=Installed by Sovngarde\r\n"
    );
    std::fs::write(dir.join("meta.ini"), meta).at(dir.join("meta.ini"))?;
    mo2::enable_mod(layout, SKSE_MOD)?;
    ctx.info(format!(
        "Installed SKSE as MO2 mod '{SKSE_MOD}': {root_files} files in Root/ (Root Builder deploys them while the game \
         runs), {scripts} script files"
    ));

    // Older versions of Sovngarde kept the scripts in a mod of their own.
    let legacy = layout.mo2_mods().join(LEGACY_SKSE_SCRIPTS_MOD);
    if legacy.is_dir() {
        std::fs::remove_dir_all(&legacy).at(&legacy)?;
        mo2::remove_mod(layout, LEGACY_SKSE_SCRIPTS_MOD)?;
        ctx.info(format!("Removed the old '{LEGACY_SKSE_SCRIPTS_MOD}' mod (its scripts are part of '{SKSE_MOD}' now)"));
    }

    if !is_installed(layout) {
        return Err(Error::Other("SKSE files are missing after installation".into()));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn arranges_skse_for_root_builder_and_replaces_the_old_layout() {
        let dir = tempfile::tempdir().unwrap();
        let layout = Layout::new(dir.path());
        let ctx = StepContext::detached(crate::events::StepId::Skse);
        std::fs::create_dir_all(layout.profile()).unwrap();

        // What an older Sovngarde left: loader in the Stock Game, scripts in their own mod.
        std::fs::create_dir_all(layout.stock_game()).unwrap();
        std::fs::write(layout.stock_game().join("skse64_loader.exe"), "old").unwrap();
        std::fs::create_dir_all(layout.mo2_mods().join(LEGACY_SKSE_SCRIPTS_MOD).join("Scripts")).unwrap();
        mo2::enable_mod(&layout, LEGACY_SKSE_SCRIPTS_MOD).unwrap();
        assert_eq!(legacy_root_files(&layout), ["skse64_loader.exe"]);

        let base = dir.path().join("skse64_2_00_20");
        std::fs::create_dir_all(base.join("Data/Scripts/Source")).unwrap();
        std::fs::create_dir_all(base.join("src")).unwrap();
        for f in ROOT_FILES {
            std::fs::write(base.join(f), "bin").unwrap();
        }
        std::fs::write(base.join("skse64_readme.txt"), "doc").unwrap();
        std::fs::write(base.join("Data/Scripts/Game.pex"), "pex").unwrap();
        install_from(&ctx, &layout, &base).unwrap();

        assert!(is_installed(&layout));
        assert!(loader(&layout).is_file());
        assert!(mod_dir(&layout).join("Scripts/Game.pex").is_file());
        assert!(!mod_dir(&layout).join("Root/skse64_readme.txt").exists());
        assert!(!mod_dir(&layout).join("Root/src").exists());
        assert!(!layout.mo2_mods().join(LEGACY_SKSE_SCRIPTS_MOD).exists());
        let mods = mo2::read_modlist(&layout);
        assert_eq!(mods.iter().map(|m| m.name.as_str()).collect::<Vec<_>>(), [SKSE_MOD]);
        // The SKSE mod exists now, so SKSE files in the game folder belong to Root Builder.
        assert!(legacy_root_files(&layout).is_empty());
    }
}
