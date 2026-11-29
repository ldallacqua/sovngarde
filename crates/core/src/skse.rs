//! SKSE64 2.0.20 (the build for runtime 1.5.97).
//!
//! Loader + runtime DLLs go into the Stock Game root (MO2 can't virtualize the
//! root folder). The Papyrus scripts are installed as an MO2 mod so the Stock
//! Game's `Data` folder stays vanilla.

use crate::archive;
use crate::constants::*;
use crate::download;
use crate::error::IoContext;
use crate::events::StepContext;
use crate::mo2;
use crate::workspace::Layout;
use crate::{Error, Result};

/// Root files SKSE installs. The quarantine step must leave them alone.
pub const MANAGED_ROOT_FILES: [&str; 3] = ["skse64_loader.exe", "skse64_1_5_97.dll", "skse64_steam_loader.dll"];

pub fn is_installed(layout: &Layout) -> bool {
    let stock = layout.stock_game();
    MANAGED_ROOT_FILES.iter().all(|f| stock.join(f).is_file())
}

pub fn install(ctx: &StepContext, layout: &Layout) -> Result<()> {
    let archive_path = layout.downloads().join(SKSE_ARCHIVE);
    download::download_file(ctx, SKSE_URL, &archive_path, None)?;

    ctx.progress(None, "Extracting SKSE64");
    let staging = layout.downloads().join("_extract").join("skse");
    let _ = std::fs::remove_dir_all(&staging);
    archive::extract(&archive_path, &staging)?;
    let base = archive::find_dir_containing(&staging, "skse64_loader.exe")
        .ok_or_else(|| Error::Archive("skse64_loader.exe not found in the SKSE archive".into()))?;

    let stock = layout.stock_game();
    for entry in std::fs::read_dir(&base).at(&base)?.flatten() {
        let name = entry.file_name().to_string_lossy().to_lowercase();
        if entry.file_type().map(|t| t.is_file()).unwrap_or(false) && (name.ends_with(".exe") || name.ends_with(".dll"))
        {
            let target = stock.join(entry.file_name());
            std::fs::copy(entry.path(), &target).at(&target)?;
            ctx.info(format!("Installed {} into the Stock Game", entry.file_name().to_string_lossy()));
        }
    }

    let data = base.join("Data");
    if data.is_dir() {
        let mod_dir = layout.mo2_mods().join(SKSE_SCRIPTS_MOD);
        let _ = std::fs::remove_dir_all(&mod_dir);
        let files = archive::copy_dir(&data, &mod_dir)?;
        let meta = format!(
            "[General]\r\ngameName=SkyrimSE\r\nmodid=30379\r\nversion={SKSE_VERSION}\r\ninstallationFile={SKSE_ARCHIVE}\r\nnotes=Installed by Sovngarde\r\n"
        );
        std::fs::write(mod_dir.join("meta.ini"), meta).at(mod_dir.join("meta.ini"))?;
        mo2::enable_mod(layout, SKSE_SCRIPTS_MOD)?;
        ctx.info(format!("Installed SKSE scripts as MO2 mod '{SKSE_SCRIPTS_MOD}' ({files} files)"));
    } else {
        ctx.warn("SKSE archive has no Data folder; scripts were not installed");
    }

    let _ = std::fs::remove_dir_all(&staging);
    if !is_installed(layout) {
        return Err(Error::Other("SKSE files are missing after installation".into()));
    }
    Ok(())
}
