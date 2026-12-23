//! # sovngarde-core
//!
//! All Skyrim / Mod Organizer 2 automation lives here. The crate is UI-agnostic:
//! the Tauri desktop app (`src-tauri`) and the CLI / MCP server (`crates/cli`)
//! are thin shells around it.
//!
//! Module map (see `docs/ARCHITECTURE.md` for the full picture):
//!
//! | Module        | Responsibility                                                    |
//! |---------------|-------------------------------------------------------------------|
//! | [`constants`] | Pinned versions, depot manifests, download URLs, folder names     |
//! | [`settings`]  | User settings persisted in the OS config dir                      |
//! | [`workspace`] | Workspace folder layout + machine-readable state (`sovngarde.json`)|
//! | [`steam`]     | Steam / library / app manifest discovery (VDF parser)             |
//! | [`game`]      | Inspecting a Skyrim SE install (version, edition, CC content)     |
//! | [`copy`]      | Creating the "Stock Game" copy with progress                      |
//! | [`downgrade`] | DepotDownloader orchestration (in-app QR login) + quarantine      |
//! | [`snapshot`]  | BLAKE3 manifest of the pristine stock game, verification          |
//! | [`mo2`]       | Portable Mod Organizer 2 install + instance configuration         |
//! | [`skse`]      | SKSE64 install for 1.5.97, as an MO2 mod with a `Root/` folder     |
//! | [`rootbuilder`] | Root Builder MO2 plugin: keeps root files out of the Stock Game |
//! | [`manifest`]  | Curated mod list: TOML sources, published JSON, bundled list      |
//! | [`modlist`]   | Mod list installer: Nexus downloads, MO2 mods, pinned load order  |
//! | [`ini`]       | Format-preserving INI editor                                      |
//! | [`tweaks`]    | Curated INI tweak catalog (`data/ini-tweaks.json`)                |
//! | [`hardware`]  | The primary monitor's mode and the graphics card                  |
//! | [`graphics`]  | Resolution, frame rate, upscaler and frame generation, written at Play |
//! | [`pipeline`]  | Ordered setup steps and the runner                                |
//! | [`events`]    | Progress / log events emitted to any frontend                     |
//! | [`launch`]    | Launching the game through MO2, the running game, closing MO2     |
//! | [`compat`]    | Windows compatibility settings (high-DPI override) for the game   |
//! | [`context`]   | Markdown summary of the setup for AI agents                       |
//! | [`status`]    | One-call snapshot of everything (used by UI, CLI and MCP)         |
//! | [`nexus`]     | Nexus Mods API key validation + Windows Credential Manager        |
//! | [`curate`]    | Curator tools: Nexus search, mod facts, requirements, file previews |
//! | [`lab`]       | Curation lab: trial installs in the `Curation` profile, LOOT sorting |
//! | [`conflicts`] | Curation lab: files and records two mods both change, without a program |
//! | [`reverts`]   | Fixes the load order undoes and water seams, without a program      |
//! | [`sseedit`]   | Curation lab: SSEEdit installed and run without a click, record by record |
//! | [`clean`]     | Bethesda's dirty plugins cleaned with SSEEdit, on the player's PC and in the lab |
//! | [`pgpatcher`] | PGPatcher run through MO2 without a click, one output mod per profile |
//! | [`lod`]       | The grass cache and the distant world, made by the tools without a click |
//! | [`generated`] | What the generators share: their output mods, plugins and fingerprint |
//! | [`promote`]   | Curation lab to list: the load order into modlist.toml, the lab against the install |
//! | [`coverage`]  | Curation lab: the game's textures and meshes the mods replace, by folder |
//! | [`usage`]     | Curator research: the Wabbajack lists that use a mod, and their files |
//! | [`lint`]      | `modlist lint`: the list health review's mechanical checks         |
//! | [`bsa`]       | The files inside a Skyrim SE archive (`.bsa`)                     |
//! | [`builds`]    | The installed list and the release candidate, side by side        |
//! | [`plugin`]    | Plugin headers: flags, form version, masters                      |
//! | [`mcp`]       | MCP server (stdio JSON-RPC): the AI bridge                        |
//! | [`update`]    | Self-update of the installed app: signed setups from GitHub releases |

pub mod archive;
pub mod bsa;
pub mod builds;
pub mod clean;
pub mod compat;
pub mod conflicts;
pub mod constants;
pub mod context;
pub mod copy;
pub mod coverage;
pub mod curate;
pub mod downgrade;
pub mod download;
pub mod error;
pub mod events;
pub mod fomod;
pub mod game;
pub mod gametest;
pub mod generated;
pub mod graphics;
pub mod hardware;
pub mod ini;
pub mod lab;
pub mod launch;
pub mod lint;
pub mod listfeed;
pub mod listoptions;
pub mod lod;
pub mod manifest;
pub mod mcp;
pub mod mo2;
pub mod modlist;
pub mod nexus;
pub mod pgpatcher;
pub mod pipeline;
pub mod plugin;
pub mod promote;
pub mod reverts;
pub mod rootbuilder;
pub mod settings;
pub mod skse;
pub mod snapshot;
pub mod sseedit;
pub mod status;
pub mod steam;
pub mod steam_console;
pub mod tweaks;
pub mod update;
mod update_records;
pub mod usage;
pub mod vcruntime;
mod winui;
pub mod workspace;

pub use error::{Error, Result};
