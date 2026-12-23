//! Pinned versions, Steam depot manifests, download locations and folder names.
//!
//! Everything that might need a bump when the modding ecosystem moves lives here,
//! so a human or an AI agent can update it in one place.

use crate::game::GameVersion;

pub const APP_NAME: &str = "Sovngarde";
pub const USER_AGENT: &str = concat!("Sovngarde/", env!("CARGO_PKG_VERSION"));

/// Steam app id of The Elder Scrolls V: Skyrim Special Edition.
pub const SKYRIM_SE_APP_ID: u32 = 489_830;

/// Steam app id of the Skyrim Anniversary Upgrade (DLC of the app above).
pub const SKYRIM_AE_UPGRADE_APP_ID: u32 = 1_746_860;

/// The game version every Sovngarde workspace targets.
pub const TARGET_GAME_VERSION: GameVersion = GameVersion::new(1, 5, 97, 0);

/// Sovngarde supports Anniversary Edition only, with all of its Creation Club content
/// (made loadable on 1.5.97 by Backported Extended ESL Support). See docs/MODLIST.md.
pub const ANNIVERSARY_REQUIRED: &str = "Sovngarde needs Skyrim Anniversary Edition, and the Anniversary Upgrade content \
     was not found in the game folder. Get the Anniversary Upgrade on Steam, start the game once so Steam downloads \
     all of its content, then run this step again.";

/// A Steam depot pinned to a specific manifest.
#[derive(Debug, Clone, Copy, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DepotPin {
    pub depot_id: u32,
    pub manifest_id: u64,
    pub description: &'static str,
}

/// Depot manifests that make up Skyrim SE 1.5.97 (released 2019-11-21).
///
/// Sources: the community "Skyrim Manifest List (SSE/AE)" on Nexus Mods and SteamDB
/// depot history. The exe depot manifest yields a `SkyrimSE.exe` of 34,769,792 bytes.
pub const DOWNGRADE_DEPOTS: [DepotPin; 3] = [
    DepotPin {
        depot_id: 489_831,
        manifest_id: 7_848_722_008_564_294_070,
        description: "Skyrim Special Edition - disk content (BSAs)",
    },
    DepotPin {
        depot_id: 489_832,
        manifest_id: 8_702_665_189_575_304_780,
        description: "Skyrim Special Edition - core (masters, launcher, INIs)",
    },
    DepotPin {
        depot_id: 489_833,
        manifest_id: 2_289_561_010_626_853_674,
        description: "Skyrim Special Edition - executable (SkyrimSE.exe)",
    },
];

/// Expected size of the 1.5.97 `SkyrimSE.exe`, used as a cheap sanity check.
pub const SKYRIM_SE_1597_EXE_SIZE: u64 = 34_769_792;

// --- Tools -------------------------------------------------------------------------------

pub const DEPOTDOWNLOADER_REPO: &str = "SteamRE/DepotDownloader";
pub const DEPOTDOWNLOADER_ASSET: &str = "DepotDownloader-windows-x64.zip";

pub const MO2_REPO: &str = "ModOrganizer2/modorganizer";
/// Used when the GitHub API is unreachable (rate limit, offline mirror, ...).
pub const MO2_FALLBACK_VERSION: &str = "2.5.2";

/// SKSE64 build for runtime 1.5.97. This version will never change.
pub const SKSE_VERSION: &str = "2.0.20";
/// SKSE64 2.0.20 on Nexus Mods: mod 30379, file 233411 (listed under "Old files"). Downloaded
/// with the player's Premium key, like the mod list.
pub const SKSE_NEXUS_MOD: u64 = 30379;
pub const SKSE_NEXUS_FILE: u64 = 233411;
/// Size of that archive in bytes, as Nexus lists it. Checked after every download.
pub const SKSE_ARCHIVE_SIZE: u64 = 813_935;
/// Name of the MO2 mod that holds SKSE: loader + DLLs in `Root/` (Root Builder), scripts beside it.
pub const SKSE_MOD: &str = "SKSE64";
/// Where older versions of Sovngarde put SKSE's scripts (the loader went into the Stock Game).
pub const LEGACY_SKSE_SCRIPTS_MOD: &str = "SKSE64 Scripts";

/// Root Builder (Kezyma's MO2 plugin) deploys mods' `Root/` folders into the game folder while
/// a program runs through MO2. Pinned like SKSE; its GitHub release tag holds every version.
pub const ROOT_BUILDER_VERSION: &str = "5.1.1";
pub const ROOT_BUILDER_ARCHIVE: &str = "rootbuilder.5.1.1.zip";
pub const ROOT_BUILDER_URL: &str =
    "https://github.com/Kezyma/ModOrganizer-Plugins/releases/download/rootbuilder/rootbuilder.5.1.1.zip";
pub const ROOT_BUILDER_SIZE: u64 = 957_191;

// --- Workspace layout --------------------------------------------------------------------

pub const STOCK_GAME_DIR: &str = "Stock Game";
pub const MO2_DIR: &str = "MO2";
pub const TOOLS_DIR: &str = "Tools";
pub const DOWNLOADS_DIR: &str = "Downloads";
pub const QUARANTINE_DIR: &str = "Quarantine";
pub const BACKUPS_DIR: &str = "Backups";
pub const STATE_DIR: &str = ".sovngarde";
pub const STATE_FILE: &str = "sovngarde.json";
pub const AI_CONTEXT_FILE: &str = "AI_CONTEXT.md";
pub const MO2_PROFILE: &str = "Default";
/// The curators' lab profile (docs/curation/README.md, "The lab").
pub const LAB_PROFILE: &str = "Curation";

/// SSEEdit for the curation lab (`curate sseedit`, `curate records`): xEdit's official release on
/// GitHub, the same version as Nexus's SSEEdit page (mod 164). Curator-only: it goes in the
/// workspace's `Tools` folder, never in a profile or the list.
pub const SSEEDIT_VERSION: &str = "4.1.5f";
pub const SSEEDIT_URL: &str = "https://github.com/TES5Edit/TES5Edit/releases/download/xedit-4.1.5f/xEdit.4.1.5f.7z";
pub const SSEEDIT_SIZE: u64 = 31_345_110;
pub const SSEEDIT_BLAKE3: &str = "a7ad84d6ff5f28c9a2217952329aebecffd67d73d22e644e5a26f60919026817";
/// The 64-bit xEdit for the Elder Scrolls games; `-SSE` picks Skyrim SE.
pub const SSEEDIT_EXE: &str = "xTESEdit64.exe";
/// Under the workspace's `Tools` folder.
pub const SSEEDIT_DIR: &str = "SSEEdit";

/// PGPatcher, run on the player's PC after the mods are installed (decision 0003, `crate::pgpatcher`): the
/// official release on GitHub (GPL-3.0). It carries its own .NET and Visual C++ files. The list's
/// `[pgpatcher]` names this version.
pub const PGPATCHER_VERSION: &str = "2.5.0";
pub const PGPATCHER_URL: &str = "https://github.com/hakasapl/PGPatcher/releases/download/2.5.0/PGPatcher-2.5.0.zip";
pub const PGPATCHER_SIZE: u64 = 99_045_789;
pub const PGPATCHER_BLAKE3: &str = "87a3a1524ca768a54fc313ad051bb8d168013cb60bbe2e5fe03e20be012a7d47";
pub const PGPATCHER_EXE: &str = "PGPatcher.exe";
/// Under the workspace's `Tools` folder. Its `cfg` and `log` folders are there too.
pub const PGPATCHER_DIR: &str = "PGPatcher";
/// LOOT's metadata for Skyrim SE. The branch matches the libloot version in `crates/loot`.
pub const LOOT_MASTERLIST_URL: &str = "https://raw.githubusercontent.com/loot/skyrimse/v0.29/masterlist.yaml";
pub const LOOT_PRELUDE_URL: &str = "https://raw.githubusercontent.com/loot/prelude/v0.29/prelude.yaml";
/// The curator-only LOOT program (`crates/loot`, GPL). Never shipped with the app.
pub const LOOT_EXE: &str = "sovngarde-loot.exe";
/// Title of the MO2 executable entry used by the Play button.
pub const MO2_SKSE_EXECUTABLE: &str = "SKSE";
/// Title of the MO2 executable entry that runs PGPatcher (`crate::pgpatcher`).
pub const MO2_PGPATCHER_EXECUTABLE: &str = "Sovngarde PGPatcher";
/// Title of the MO2 executable entry that runs one of the LOD tools (`crate::lod`), written for each run.
pub const MO2_TOOL_EXECUTABLE: &str = "Sovngarde tool";
