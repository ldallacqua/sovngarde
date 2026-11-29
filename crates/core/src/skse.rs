//! SKSE64 2.0.20 (the build for runtime 1.5.97), downloaded from Nexus Mods and installed as
//! one MO2 mod.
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
use crate::nexus;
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

/// The SKSE archive, kept with the mod list's Nexus downloads.
fn archive_path(layout: &Layout) -> PathBuf {
    layout.downloads().join("Nexus").join(format!("skse-{SKSE_NEXUS_FILE}.archive"))
}

/// Download SKSE64 2.0.20 from Nexus Mods (`api_key` must belong to a Premium account) and
/// install it as the MO2 mod `SKSE64`.
pub fn install(ctx: &StepContext, layout: &Layout, api_key: &str) -> Result<()> {
    let archive_path = archive_path(layout);
    if std::fs::metadata(&archive_path).is_ok_and(|meta| meta.len() == SKSE_ARCHIVE_SIZE) {
        ctx.info("Using the downloaded SKSE64 archive");
    } else {
        ctx.progress(None, "Asking Nexus Mods for SKSE64");
        let url = nexus::download_link(api_key, SKSE_NEXUS_MOD, SKSE_NEXUS_FILE)?;
        download::download_file(ctx, &url, &archive_path, Some(SKSE_ARCHIVE_SIZE))?;
    }
    let size = std::fs::metadata(&archive_path).at(&archive_path)?.len();
    if size != SKSE_ARCHIVE_SIZE {
        let _ = std::fs::remove_file(&archive_path);
        return Err(Error::Other(format!(
            "SKSE64: downloaded {size} bytes, expected {SKSE_ARCHIVE_SIZE}. Run the step again; if it keeps \
             failing, the file changed on Nexus Mods and Sovngarde needs an update."
        )));
    }

    ctx.progress(None, "Extracting SKSE64");
    let staging = layout.downloads().join("_extract").join("skse");
    let _ = std::fs::remove_dir_all(&staging);
    archive::extract(&archive_path, &staging)?;
    let base = archive::find_dir_containing(&staging, ROOT_FILES[0])
        .ok_or_else(|| Error::Archive("skse64_loader.exe not found in the SKSE archive".into()))?;
    let installation_file = archive_path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    install_from(ctx, layout, &base, &installation_file)?;
    let _ = std::fs::remove_dir_all(&staging);
    Ok(())
}

/// Arrange an extracted SKSE folder as the MO2 mod `SKSE64`: `.exe` / `.dll` into `Root/`,
/// the `Data` content (scripts) at the mod's top level.
fn install_from(ctx: &StepContext, layout: &Layout, base: &Path, installation_file: &str) -> Result<()> {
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
    // Nexus metadata, like the list's mods, so MO2 links the mod to its Nexus page and file.
    let meta = format!(
        "[General]\r\ngameName=SkyrimSE\r\nmodid={SKSE_NEXUS_MOD}\r\nversion={SKSE_VERSION}\r\n\
         newestVersion={SKSE_VERSION}\r\ninstallationFile={installation_file}\r\nrepository=Nexus\r\n\
         url=https://www.nexusmods.com/skyrimspecialedition/mods/{SKSE_NEXUS_MOD}\r\n\
         notes=Installed by Sovngarde. {SKSE_VERSION} is the build for Skyrim 1.5.97; newer SKSE versions \
         are for Skyrim 1.6, so ignore update notices.\r\n\r\n[installedFiles]\r\n\
         1\\modid={SKSE_NEXUS_MOD}\r\n1\\fileid={SKSE_NEXUS_FILE}\r\nsize=1\r\n"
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
        install_from(&ctx, &layout, &base, "skse-233411.archive").unwrap();

        assert!(is_installed(&layout));
        // MO2 links the mod to its Nexus page and file.
        let meta = std::fs::read_to_string(mod_dir(&layout).join("meta.ini")).unwrap();
        for line in [
            "modid=30379",
            "version=2.0.20",
            "repository=Nexus",
            "1\\fileid=233411",
            "installationFile=skse-233411.archive",
        ] {
            assert!(meta.lines().any(|l| l == line), "meta.ini lacks {line}:\n{meta}");
        }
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
