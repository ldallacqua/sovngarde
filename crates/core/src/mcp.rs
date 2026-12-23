//! Minimal Model Context Protocol server over stdio (newline-delimited JSON-RPC 2.0).
//!
//! This is the "AI bridge": an MCP client such as Claude Code can inspect the setup
//! and change it (INI tweaks, settings, pipeline steps) through typed tools.
//! Register it with the repo's `.mcp.json`, or:
//! `claude mcp add sovngarde -- <path>/sovngarde.exe mcp`
//! (the desktop executable accepts the same `mcp` argument).
//!
//! Only stdout carries protocol messages; diagnostics go to stderr.

use std::io::{BufRead, Write};
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::AtomicBool;

use serde_json::{Value, json};

use crate::downgrade::LoginSurface;
use crate::events::{BufferReporter, PipelineEvent, StepContext, StepId};
use crate::pipeline::{self, RunOptions};
use crate::settings;
use crate::workspace::Layout;
use crate::{Error, Result};
use crate::{
    clean, conflicts, context, coverage, curate, gametest, graphics, lab, launch, lint, lod, manifest, mo2, pgpatcher,
    promote, reverts, snapshot, sseedit, status, tweaks, usage,
};

const SUPPORTED_PROTOCOLS: [&str; 4] = ["2025-11-25", "2025-06-18", "2025-03-26", "2024-11-05"];

const INSTRUCTIONS: &str = "Sovngarde manages a Skyrim Special Edition 1.5.97 install with a portable Mod Organizer 2 \
instance. Start with get_status (or get_ai_context for a readable briefing). The Stock Game folder must stay vanilla: \
change the game through MO2 mods and the profile INIs (Skyrim.ini, SkyrimPrefs.ini, SkyrimCustom.ini). Files that \
belong next to SkyrimSE.exe go in a mod's Root/ folder, which the Root Builder plugin deploys while the game runs. Prefer the \
curated tweaks (list_tweaks / set_tweaks) over raw INI edits. Every INI write is backed up automatically. Respect the \
player's preferences in settings (allowAdultContent, graphicsPreset, display, upscaling). Sovngarde writes the graphics \
settings (resolution, VSync, frame rate cap, upscaler, frame generation) each time it starts the game: read them with \
get_graphics, change them with update_setting, never by editing the files it writes. The 'downgrade' step needs the USER: by \
default they paste three download_depot commands into the Steam console (no sign-in; the commands are in the step \
log), or they sign in to Steam for DepotDownloader. Prefer asking them to run it from the Sovngarde desktop app, \
which shows the commands or the QR code. The 'modlist' step downloads the curated mod list from Nexus Mods and needs the user's Nexus Premium account connected in the desktop app. Never ask the user for passwords or API keys. \
To research a mod for the curated list, follow docs/curation in the Sovngarde repository and use the curate_* tools \
(curate_search, curate_info, curate_files, curate_describe, curate_preview, curate_usage for the Wabbajack lists \
that use a mod, curate_coverage for the game's textures and meshes the lab's mods replace; curate_get downloads one \
file for the lab, from Nexus or a link, only after the owner's yes on its exact size). The research tools read Nexus \
without an API key and download no mod. Their flags are leads, not verdicts. curate_install and curate_sort set up the Curation profile for \
the owner's in-game test; ask them to close MO2 first. curate_conflicts and curate_records (SSEEdit, no click) review \
conflicts, curate_reverts shows the fixes and river water the load order undoes (after every curate_sort), and \
test_game with world and visit goes to a place in the game and photographs it; curate_sseedit installs SSEEdit after the owner's yes on its size; curate_clean cleans Bethesda's dirty \
plugins with it. curate_pgpatcher runs PGPatcher for the Curation profile after curate_sort (its output is made \
on each PC, never shipped in the list). curate_lod makes the release candidate's distant world, also on each PC. \
curate_order puts the lab's load \
order into modlist.toml and curate_diff checks the one-click install against the lab; curate_place makes a section \
the lab lacks. modlist_lint runs the list health checks before a release. The owner launches the game, \
with the app's \"Play release candidate\" button.";

pub fn serve(workspace: Option<PathBuf>) -> Result<()> {
    let stdin = std::io::stdin();
    let mut stdout = std::io::stdout();
    eprintln!("sovngarde MCP server ready (stdio)");
    for line in stdin.lock().lines() {
        let line = line.map_err(Error::IoPlain)?;
        let line = line.trim().trim_start_matches('\u{feff}');
        if line.is_empty() {
            continue;
        }
        let message: Value = match serde_json::from_str(line) {
            Ok(v) => v,
            Err(e) => {
                write_message(&mut stdout, &error_response(Value::Null, -32700, &format!("Parse error: {e}")))?;
                continue;
            }
        };
        // Notifications (no id) need no response.
        let Some(id) = message.get("id").cloned() else { continue };
        let method = message.get("method").and_then(Value::as_str).unwrap_or_default();
        let params = message.get("params").cloned().unwrap_or_else(|| json!({}));
        let response = match method {
            "initialize" => ok_response(id, initialize(&params)),
            "ping" => ok_response(id, json!({})),
            "tools/list" => ok_response(id, json!({ "tools": tool_definitions() })),
            "tools/call" => ok_response(id, call_tool(&workspace, &params)),
            "resources/list" => ok_response(id, json!({ "resources": [] })),
            "prompts/list" => ok_response(id, json!({ "prompts": [] })),
            other => error_response(id, -32601, &format!("Method not found: {other}")),
        };
        write_message(&mut stdout, &response)?;
    }
    Ok(())
}

fn write_message(out: &mut impl Write, message: &Value) -> Result<()> {
    writeln!(out, "{}", serde_json::to_string(message)?)?;
    out.flush()?;
    Ok(())
}

fn ok_response(id: Value, result: Value) -> Value {
    json!({ "jsonrpc": "2.0", "id": id, "result": result })
}

fn error_response(id: Value, code: i64, message: &str) -> Value {
    json!({ "jsonrpc": "2.0", "id": id, "error": { "code": code, "message": message } })
}

fn initialize(params: &Value) -> Value {
    let requested = params.get("protocolVersion").and_then(Value::as_str).unwrap_or_default();
    let version = SUPPORTED_PROTOCOLS.iter().find(|v| **v == requested).copied().unwrap_or(SUPPORTED_PROTOCOLS[0]);
    json!({
        "protocolVersion": version,
        "capabilities": { "tools": { "listChanged": false } },
        "serverInfo": { "name": "sovngarde", "title": "Sovngarde", "version": env!("CARGO_PKG_VERSION") },
        "instructions": INSTRUCTIONS,
    })
}

fn tool(name: &str, description: &str, properties: Value, required: &[&str]) -> Value {
    json!({
        "name": name,
        "description": description,
        "inputSchema": { "type": "object", "properties": properties, "required": required, "additionalProperties": false },
    })
}

fn ini_file_schema() -> Value {
    json!({ "type": "string", "enum": mo2::PROFILE_INIS, "description": "Profile INI file" })
}

fn tool_definitions() -> Vec<Value> {
    let steps: Vec<&str> = StepId::ALL.iter().map(|s| s.as_str()).collect();
    vec![
        tool(
            "get_status",
            "Full status: source game, Stock Game version, MO2/SKSE, setup steps, readiness, settings and paths.",
            json!({}),
            &[],
        ),
        tool(
            "get_ai_context",
            "Readable Markdown briefing of the whole setup (mods, plugins, tweaks, quarantine).",
            json!({}),
            &[],
        ),
        tool("list_tweaks", "List curated INI tweaks with their current enabled state.", json!({}), &[]),
        tool(
            "set_tweaks",
            "Enable and/or disable curated INI tweaks by id. Returns the updated list.",
            json!({
                "enable": { "type": "array", "items": { "type": "string" } },
                "disable": { "type": "array", "items": { "type": "string" } }
            }),
            &[],
        ),
        tool("read_ini", "Return the full text of a profile INI.", json!({ "file": ini_file_schema() }), &["file"]),
        tool(
            "get_ini_value",
            "Read one value from a profile INI.",
            json!({ "file": ini_file_schema(), "section": { "type": "string" }, "key": { "type": "string" } }),
            &["file", "section", "key"],
        ),
        tool(
            "set_ini_value",
            "Set a raw value in a profile INI (null removes the key). Backed up first. Prefer set_tweaks when a tweak exists.",
            json!({
                "file": ini_file_schema(),
                "section": { "type": "string" },
                "key": { "type": "string" },
                "value": { "type": ["string", "null"] }
            }),
            &["file", "section", "key", "value"],
        ),
        tool(
            "list_mods",
            "Mods in the MO2 profile (highest priority first). Entries with `separator: true` are section headings (MO2 separators); each sits just below its section's mods.",
            json!({}),
            &[],
        ),
        tool("list_plugins", "Plugins in the MO2 profile, in load order.", json!({}), &[]),
        tool("verify_stock", "Hash-check the Stock Game against its sealed 1.5.97 manifest.", json!({}), &[]),
        tool(
            "update_setting",
            "Change a Sovngarde setting. Values are strings. graphics-preset: Auto|Low|Medium|High|Ultra (Auto picks \
             from the graphics card's memory); window-mode: \
             fullscreen|borderless|windowed; display-width/height: pixels or 'auto'; fps-limit: 30-500 or 'auto'; \
             upscaler: auto|dlss|fsr|taa|off; upscale-quality: auto|native-aa|quality|balanced|performance|\
             ultra-performance; dlss-preset: default|j|k|l|m; booleans (vsync, frame-generation, \
             allow-adult-content): true|false; language: en-US|pt-BR|auto. Resolution, window mode, VSync, the frame \
             rate cap and the upscaling keys apply the next time Sovngarde starts the game (get_graphics shows the \
             result). So does a preset change: Play rewrites the graphics values in SkyrimPrefs.ini and keeps the \
             tweaks, resolution and window mode.",
            json!({
                "key": { "type": "string", "enum": settings::KEYS },
                "value": { "type": "string" }
            }),
            &["key", "value"],
        ),
        tool(
            "get_graphics",
            "The graphics settings the game gets: this PC's monitor and graphics card, the plan (resolution, window \
             mode, VSync, frame rate cap, upscaler, quality mode, render resolution, DLSS preset, frame generation) \
             with notes where it differs from the player's choices, and which profiles have SSE Display Tweaks, \
             Community Shaders and its Upscaling. Sovngarde writes them (SkyrimPrefs.ini, SSEDisplayTweaks_Custom.ini \
             and Community Shaders' Upscaling keys, in the 'Sovngarde Player Settings' mod) each time it starts the \
             game. Change them with update_setting, never by editing those files.",
            json!({}),
            &[],
        ),
        tool(
            "run_setup_steps",
            "Run pipeline steps in order and return their log. 'downgrade' waits for the user: they paste commands \
             into the Steam console (or sign in to Steam for DepotDownloader) — prefer asking them to use the desktop \
             app for it. 'distant-world' takes about an hour and opens its programs' windows. If it says the saves use \
             the plugins it would replace, ask the user, and pass changeSaves only after their yes.",
            json!({
                "steps": { "type": "array", "items": { "type": "string", "enum": steps } },
                "changeSaves": { "type": "boolean", "description": "Default: false" }
            }),
            &["steps"],
        ),
        tool(
            "launch_game",
            "Start Skyrim through MO2 + SKSE (starts Steam if needed), with the installed list. candidate: true starts \
             the release candidate (the curation lab's Curation profile) instead.",
            json!({ "candidate": { "type": "boolean", "description": "Default: false" } }),
            &[],
        ),
        tool(
            "test_game",
            "Startup test: start the installed list (or, with candidate, the release candidate) the way Play does, \
             wait for the main menu and for the plugins' start-up work (Community Shaders compiles its shaders on \
             the first start after a change), close the game, and report: the outcome (mainMenu, notStarted, \
             quitBeforeMenu, quitAtMenu, noMenu), seconds to the main menu, the SKSE plugins that loaded or not, \
             errors and warnings in the plugins' logs, new crash logs, and new files in MO2's Overwrite. Verdict: \
             passed, warnings or failed. Takes 1 to 20 minutes, blocks until done, and the game opens on screen, so \
             the PC must be free (its window needn't stay in front). It doesn't enter the world: a new game, places and saves are not covered. With \
             world, the in-world test instead: a throwaway game in a hidden copy of the profile, where AutoTest (a \
             test-only mod) visits towns and dungeons and photographs NPCs, the game is started again after a crash \
             or a freeze, then the game saves and starts once more to load the save. When Community Shaders' shader \
             cache is out of date, a start before the tour stays at the main menu until it has compiled (warmUp, \
             shadersSecs). Report: each test (passed, \
             crashed, frozen, notRun) with its seconds and pictures (files in shotsDir: read them to see the place), \
             oddPictures (black, or the purple of a missing texture), the save check (loaded, notSaved, notLoaded, \
             crashed, frozen, notRun), each start of the game, halt (why the run stopped early), noScreen (no screen \
             was on, so the NPC stops were left out: without one each screenshot takes minutes and saves nothing), \
             SKSE \
             plugins that didn't load, crash logs, log errors, Overwrite, and the mods the test profile turned off. \
             Takes 5 to 40 minutes. With visit, only the places asked for, each with 8 pictures, and no save check: \
             the way to look at a place after a change (2 minutes). With still too, the player stands at one spot and \
             looks one way per picture (still-<place>-<heading>.jpg), the same in every run: compare a place before \
             and after a change.",
            json!({
                "candidate": { "type": "boolean", "description": "Test the release candidate (Curation profile). Default: false" },
                "world": { "type": "boolean", "description": "Run the in-world test instead. Default: false" },
                "visit": { "type": "array", "items": { "type": "string" }, "description": "With world: go only to these. A stop of the tour (Riverwood), an outdoor cell (Tamriel/4/-12), a cell's editor ID, or an NPC (Skyrim.esm/0x13BA1)" },
                "hour": { "type": "number", "description": "With world: the hour the new game starts at, 0 to 24" },
                "still": { "type": "boolean", "description": "With visit: the four sides of each place from one fixed spot, at noon (or hour) in clear weather (or weather). Or choose the view: Place@heading (0 north, 90 east), or stand at an object: Place@0xID, Place@0xID,heading" },
                "weather": { "type": "string", "description": "With still: the weather outdoors: clear (default), cloudy, fog, rain, storm, snow, snowstorm, or a weather's form ID (0x10A241)" },
                "load": { "type": "string", "description": "With world: only load a copy of this save (the path of an .ess file) and photograph it, to see whether an older save still works. Not with visit or hour" }
            }),
            &[],
        ),
        tool(
            "curate_search",
            "Find Skyrim Special Edition mods on Nexus by name (stemmed words). Marks mods the list already has.",
            json!({
                "query": { "type": "string", "description": "Words from the mod's name" },
                "sort": { "type": "string", "enum": curate::SearchSort::NAMES, "description": "Default: endorsements" },
                "count": { "type": "integer", "minimum": 1, "maximum": 50, "description": "Default: 10" }
            }),
            &["query"],
        ),
        tool(
            "curate_info",
            "A Nexus mod's facts, its requirements followed recursively (with DLC/Creation Club needs), its MAIN \
             files and what they contain, the newest file from before Skyrim 1.6, and flags about 1.5.97, FOMOD, \
             SKSE plugins, status and adult content. Flags are leads, not verdicts.",
            json!({ "mod": mod_schema() }),
            &["mod"],
        ),
        tool(
            "curate_files",
            "Every file of a Nexus mod, newest first: id, version, category, size, upload date, description and \
             flags (archived, uploaded before Skyrim 1.6, mentions of 1.5.97 or AE).",
            json!({
                "mod": mod_schema(),
                "includeRemoved": { "type": "boolean", "description": "Also list removed files. Default: false" }
            }),
            &["mod"],
        ),
        tool(
            "curate_describe",
            "A Nexus mod's description as plain text (raw: the author's BBCode).",
            json!({ "mod": mod_schema(), "raw": { "type": "boolean" } }),
            &["mod"],
        ),
        tool(
            "curate_preview",
            "What one Nexus file contains, from Nexus's index of archive contents, with flags (FOMOD installer, \
             SKSE plugins, files for the game folder, plugins, BSAs). Nothing is downloaded.",
            json!({
                "mod": mod_schema(),
                "file": { "type": ["integer", "string"], "description": "File id, or a link with file_id=" }
            }),
            &["mod", "file"],
        ),
        tool(
            "curate_usage",
            "The Wabbajack lists that use a Nexus mod, and the files each pins, from Wabbajack's published reports              (cached for a day). Lists are found by the mod's Nexus name in Wabbajack's index. A list with BEES most              likely runs Skyrim 1.5.97, as Sovngarde does, so the files those lists pin are leads for a 1.5.97 file.              Reads at most limit list reports (default 10, at most 40).",
            json!({
                "mod": mod_schema(),
                "limit": { "type": "integer", "description": "How many list reports to read (1-40, default 10)" },
                "refresh": { "type": "boolean", "description": "Download the reports again instead of the day's copy" }
            }),
            &["mod"],
        ),
        tool(
            "curate_coverage",
            "Which of the game's textures and meshes the Curation profile's mods replace (Default without a lab),              folder by folder, from the Stock Game's archives and the mods as the game reads them. With mods (MO2              folders, enabled or not) or mod and file (a Nexus file, from Nexus's index of its archive, nothing              downloaded): how many of the game's files those replace, and how many no other enabled mod replaces.              Counts files, not looks.",
            json!({
                "mods": { "type": "array", "items": { "type": "string" }, "description": "MO2 mod folders to measure" },
                "mod": mod_schema(),
                "file": { "type": ["integer", "string"], "description": "With mod: a Nexus file id to measure" },
                "under": { "type": "string", "description": "Only folders under this one, e.g. textures/architecture" },
                "depth": { "type": "integer", "description": "Folder levels per group (default 2: textures/architecture)" }
            }),
            &[],
        ),
        tool(
            "curate_get",
            "Download one Nexus file into MO2's downloads folder for the lab install, then check its size and its \
             MD5 against Nexus. With url instead of mod and file: a file from a link outside Nexus (a manifest url \
             source), with its BLAKE3 for the manifest. Without confirmSize it downloads nothing and returns the \
             file, its size in bytes and where it would go: show these to the owner and ask. Only after their yes, \
             call again with confirmSize set to that size. A Nexus file needs the owner's Nexus Premium account \
             connected in the desktop app.",
            json!({
                "mod": mod_schema(),
                "file": { "type": ["integer", "string"], "description": "File id, or a link with file_id=" },
                "url": { "type": "string", "description": "An https:// link to a file outside Nexus, instead of mod and file" },
                "confirmSize": {
                    "type": "integer",
                    "description": "The size in bytes the owner said yes to. Leave it out to see the plan."
                }
            }),
            &[],
        ),
        tool(
            "curate_install",
            "Install a file curate_get downloaded as an MO2 mod in the Curation profile (created from Default when \
             missing), on top of its mods, with its plugins enabled. Give mod and file, or url (a file curate_get \
             downloaded from a link), or bundled (the list's own files, files/<folder> of the list). Reports each \
             plugin's masters, ESL flag and form version, missing masters, BSAs and INIs. The owner tests it with \
             the app's \"Play release candidate\" button. MO2 must be closed. For a FOMOD installer, pass the \
             choices (see curate_fomod): it runs the installer with them, as the list's installer will. hide renames \
             the files it names to .mohidden, as the manifest's hide leaves them out.",
            json!({
                "mod": mod_schema(),
                "file": { "type": ["integer", "string"], "description": "File id, or a link with file_id=" },
                "url": { "type": "string", "description": "The link of a file curate_get downloaded, instead of mod and file" },
                "bundled": { "type": "string", "description": "The list's own files: the folder under files/ of the list" },
                "list": list_schema(),
                "name": { "type": "string", "description": "MO2 folder name (default: the Nexus mod name, the link's file name, or the list mod's name)" },
                "choices": choices_schema(),
                "hide": {
                    "type": "array",
                    "items": { "type": "string" },
                    "description": "Files to hide: paths in the mod folder with '/'; * and ** work"
                }
            }),
            &[],
        ),
        tool(
            "curate_fomod",
            "Read the FOMOD installer of a file curate_get downloaded: its steps, groups and options (with their \
             type for this game, such as Recommended), which groups need a choice, and problems. With choices, \
             also the files they install. Installs nothing; no network. Every shown group that offers a real \
             choice needs one: nothing is taken from the installer's defaults. Choose each option on purpose, \
             then record the choices in the mod's TOML as [[install.choices]].",
            json!({
                "mod": mod_schema(),
                "file": { "type": ["integer", "string"], "description": "File id, or a link with file_id=" },
                "choices": choices_schema()
            }),
            &["mod", "file"],
        ),
        tool(
            "curate_sort",
            "Sort the Curation profile's plugins with LOOT and write its load order, with the list's own rules \
             (modlist/loot/userlist.yaml). Returns the new order, LOOT's messages (missing masters, dirty plugins, \
             incompatibilities), the list's rules that apply, and whether a second sort changes nothing (stable). \
             Downloads LOOT's masterlist. MO2 must be closed. Needs the curator-only sovngarde-loot program next to \
             this one.",
            json!({ "list": list_schema() }),
            &[],
        ),
        tool(
            "curate_conflicts",
            "The files and records the trial mods (or the mods named) share with other mods in the Curation \
             profile, and which copy wins: loose files beat BSAs, then MO2 priority or the plugin order; for records, \
             the plugin that loads later. Flags scripts, SKSE plugins and menus that lose. Reads files only: no \
             program opens. What a record loses, field by field: curate_records.",
            json!({
                "mods": focus_schema(),
                "all": { "type": "boolean", "description": "Check every mod instead" },
                "paths": { "type": "boolean", "description": "Every path and record, not the first few" }
            }),
            &[],
        ),
        tool(
            "curate_reverts",
            "Changes the load order undoes, in every active plugin of a profile: fields that are Skyrim.esm's again \
             after an earlier plugin changed them, counted per pair of plugins (fix: true for Bethesda's and the \
             unofficial patch's fixes, listed first), and seams: neighboring outdoor cells whose water type no longer matches, which show as a straight \
             line on a river. Reads files only, in seconds: no program opens. Run it after every curate_sort. An \
             undone fix is a lead: some mods mean it.",
            json!({
                "profile": { "type": "string", "description": "The MO2 profile. Default: Curation" },
                "plugin": { "type": "string", "description": "Also list, one by one, the records this plugin puts back" }
            }),
            &[],
        ),
        tool(
            "curate_sseedit",
            "SSEEdit for the lab, from xEdit's official GitHub release, into the workspace's Tools folder. Without \
             confirmSize it downloads nothing and returns the version, URL and size: show them to the owner and ask, \
             unless they already said yes to SSEEdit (the list's owner has, for curating the list). Then call again \
             with confirmSize set to that size. With open: true, starts SSEEdit with its window on the Curation \
             profile, for a look by hand or through computer use; don't save there.",
            json!({
                "confirmSize": {
                    "type": "integer",
                    "description": "The size in bytes the owner said yes to. Leave it out to see the plan."
                },
                "open": { "type": "boolean", "description": "Start SSEEdit with its window instead" }
            }),
            &[],
        ),
        tool(
            "curate_records",
            "Compare records with SSEEdit, without a click: for each record the trial mods' plugins (or the mods \
             named) take part in, every plugin's verdict (master, loses, wins) and, for each losing plugin, the \
             fields the winner doesn't keep. SSEEdit's window opens and closes by itself in about 15 seconds. It \
             needs curate_sseedit first. Use it after curate_conflicts shows records two plugins change.",
            json!({
                "mods": focus_schema(),
                "all": { "type": "boolean", "description": "Check the plugins of every mod instead" }
            }),
            &[],
        ),
        tool(
            "curate_clean",
            "Clean Bethesda's dirty plugins (base game, Creation Club) with SSEEdit's Quick Auto Clean, as decision \
             0002 says: into the mod \"Sovngarde Clean Masters\" at the bottom of Curation, from the Stock Game's \
             files, which stay as they are. Without plugins, cleans the ones LOOT finds dirty. Reports each plugin's \
             counts and hashes, and what LOOT still flags after. With write: true, puts the hashes into modlist.toml \
             as [clean], which the player's modlist step repeats. SSEEdit runs minimized, nothing to click, about 6 \
             minutes for the base game. It needs curate_sseedit first, and MO2 closed.",
            json!({
                "plugins": { "type": "array", "items": { "type": "string" }, "description": "Plugins to clean; default: the ones LOOT finds dirty" },
                "write": { "type": "boolean", "description": "Write the hashes into modlist.toml as [clean]" },
                "list": list_schema()
            }),
            &[],
        ),
        tool(
            "curate_pgpatcher",
            "Run PGPatcher for the release candidate, as decision 0003 says: through MO2, nothing to click, into the              mod \"Sovngarde PGPatcher (RC)\" at the top of Curation, its plugins last. It patches the winning meshes              so PBR textures, parallax and complex materials show; without it most of the PBR set doesn't show. Run              it after curate_sort. It takes minutes, and closes MO2 first. Reports the files, the TruePBR entries,              the warnings and errors, and the log's path. When PGPatcher isn't installed and confirmSize is left              out, downloads nothing and returns its version, URL and size: show them to the owner and ask, then call              again with confirmSize set to that size.",
            json!({
                "confirmSize": {
                    "type": "integer",
                    "description": "The size in bytes the owner said yes to, to install PGPatcher first."
                },
                "check": {
                    "type": "boolean",
                    "description": "Don't run: whether the output is up to date with the lab's mods and load order"
                }
            }),
            &[],
        ),
        tool(
            "curate_lod",
            "Make the release candidate's distant world, as decision 0004 says: the grass cache (FasterNGIO), the \
             ground (xLODGen), the far textures (TexGen), then the trees, mountains and buildings (DynDOLOD), each \
             through MO2 with nothing to click, each into its own (RC) mod at the top of Curation. PGPatcher runs \
             before the textures when its output is out of date. Run it after curate_sort. The whole takes a long \
             time, so name one step at a time; a step that is up to date is not made again. It closes MO2 first, \
             and opens windows on the owner's screen. The programs must be in the workspace's Tools folder.",
            json!({
                "steps": {
                    "type": "array",
                    "items": { "type": "string", "enum": ["grass", "ground", "textures", "objects"] },
                    "description": "Only these; default: all"
                },
                "check": {
                    "type": "boolean",
                    "description": "Don't run: which steps are up to date with the lab's mods and load order"
                }
            }),
            &[],
        ),
        tool(
            "curate_place",
            "Move a mod in the Curation profile's priority order, where the list will put it: after (a higher \
             priority, it wins the other mod's file conflicts) or before another mod, or at the end of a section \
             (its highest priority). A section the lab doesn't have yet is made: where modlist.toml puts it, or \
             where afterSection or beforeSection say. curate_install puts a trial on top; place it before the \
             owner's test. MO2 must be closed.",
            json!({
                "mod": { "type": "string", "description": "The mod's MO2 folder name" },
                "after": { "type": "string", "description": "Just after this mod (a higher priority)" },
                "before": { "type": "string", "description": "Just before this mod (a lower priority)" },
                "section": { "type": "string", "description": "At the end of this section (MO2 separator)" },
                "afterSection": { "type": "string", "description": "A new section goes just after this one (a higher priority)" },
                "beforeSection": { "type": "string", "description": "A new section goes just before this one (a lower priority)" },
                "list": list_schema()
            }),
            &["mod"],
        ),
        tool(
            "curate_order",
            "Compare the Curation profile's load order with plugins = [...] in modlist.toml: plugins new, gone and \
             moved, and active plugins left out because their mod isn't in the list yet (add its mods/<id>.toml \
             first). With write: true, puts the lab's order into modlist.toml (comments stay). Use it after \
             curate_sort and the owner's test, when promoting to the manifest.",
            json!({
                "list": list_schema(),
                "write": { "type": "boolean", "description": "Write the lab's order into modlist.toml" }
            }),
            &[],
        ),
        tool(
            "modlist_lint",
            "The list health review's mechanical checks (docs/curation/TESTING.md): modlist.toml and the mod files              load, manifest.json matches them, every archive has its BLAKE3, each mod file has its review comments,              CHANGELOG.md has the version's entry, the app's Portuguese covers the list's text, the decision records'              Check lines hold, and the Curation lab is clean (Overwrite empty, Default selected, curate_order agrees).              An error means the list isn't ready to release. With nexus: true, also asks Nexus about every pinned              file.",
            json!({
                "list": list_schema(),
                "nexus": { "type": "boolean", "description": "Also check every pinned file on Nexus" }
            }),
            &[],
        ),
        tool(
            "curate_diff",
            "Compare the Curation profile with the one-click install (Default): enabled mods in MO2 order, active \
             plugins in load order, trial mods left, and each mod's files against a record. With record: true, \
             records the files of the mods Curation enables instead: do that before the Mod list stage, which \
             replaces mod folders of the same name, then call it again without record.",
            json!({ "record": { "type": "boolean", "description": "Record the lab's files for a later comparison" } }),
            &[],
        ),
    ]
}

fn list_schema() -> Value {
    json!({
        "type": "string",
        "description": "The list's folder, with modlist.toml. Default: modlist, in the folder the server started in (the repository)."
    })
}

/// The `list` argument: the list's source folder.
fn list_dir_arg(args: &Value) -> PathBuf {
    PathBuf::from(args.get("list").and_then(Value::as_str).unwrap_or("modlist"))
}

fn focus_schema() -> Value {
    json!({
        "type": "array",
        "items": { "type": "string" },
        "description": "MO2 folder names of the mods to check. Leave it out for the trial mods (the ones curate_install made)."
    })
}

fn focus_arg(args: &Value) -> conflicts::Focus {
    let mods: Vec<String> = args
        .get("mods")
        .and_then(Value::as_array)
        .map(|a| a.iter().filter_map(Value::as_str).map(String::from).collect())
        .unwrap_or_default();
    if args.get("all").and_then(Value::as_bool).unwrap_or(false) {
        conflicts::Focus::All
    } else if mods.is_empty() {
        conflicts::Focus::Trial
    } else {
        conflicts::Focus::Mods(mods)
    }
}

fn choices_schema() -> Value {
    json!({
        "type": "array",
        "description": "FOMOD choices: in each step and group, the options to select (names exactly as the installer shows them; [] for none)",
        "items": {
            "type": "object",
            "properties": {
                "step": { "type": "string" },
                "group": { "type": "string" },
                "select": { "type": "array", "items": { "type": "string" } }
            },
            "required": ["step", "group", "select"]
        }
    })
}

/// The `choices` argument, when given.
fn choices_arg(args: &Value) -> Result<Option<Vec<manifest::FomodChoice>>> {
    match args.get("choices") {
        None | Some(Value::Null) => Ok(None),
        Some(value) => {
            let choices: Vec<manifest::FomodChoice> =
                serde_json::from_value(value.clone()).map_err(|e| Error::Precondition(format!("choices: {e}")))?;
            manifest::validate_choices("choices", &choices)?;
            Ok(Some(choices))
        }
    }
}

fn mod_schema() -> Value {
    json!({ "type": ["integer", "string"], "description": "Nexus mod id, or a link to a Skyrim Special Edition mod" })
}

/// An id given as a number or as text (an id or a link).
fn id_arg(args: &Value, key: &str, parse: fn(&str) -> Result<u64>) -> Result<u64> {
    match args.get(key) {
        Some(Value::Number(n)) => n.as_u64().ok_or_else(|| Error::Other(format!("'{key}' must be a positive id"))),
        Some(Value::String(s)) => parse(s),
        _ => Err(Error::Other(format!("missing argument '{key}'"))),
    }
}

fn text_result(text: String, is_error: bool) -> Value {
    json!({ "content": [{ "type": "text", "text": text }], "isError": is_error })
}

fn call_tool(workspace: &Option<PathBuf>, params: &Value) -> Value {
    let name = params.get("name").and_then(Value::as_str).unwrap_or_default();
    let args = params.get("arguments").cloned().unwrap_or_else(|| json!({}));
    match run_tool(workspace, name, &args) {
        Ok(value) => {
            let text = match value {
                Value::String(s) => s,
                other => serde_json::to_string_pretty(&other).unwrap_or_default(),
            };
            text_result(text, false)
        }
        Err(e) => text_result(format!("Error: {e}"), true),
    }
}

fn str_arg<'a>(args: &'a Value, key: &str) -> Result<&'a str> {
    args.get(key).and_then(Value::as_str).ok_or_else(|| Error::Other(format!("missing string argument '{key}'")))
}

fn list_arg(args: &Value, key: &str) -> Vec<String> {
    args.get(key)
        .and_then(Value::as_array)
        .map(|a| a.iter().filter_map(|v| v.as_str().map(str::to_string)).collect())
        .unwrap_or_default()
}

fn run_tool(workspace: &Option<PathBuf>, name: &str, args: &Value) -> Result<Value> {
    // Reload settings on every call: the desktop app may have changed them.
    let settings = settings::load_for(workspace.as_deref());
    let layout = Layout::new(&settings.workspace_root);
    Ok(match name {
        "get_status" => serde_json::to_value(status::collect(&settings))?,
        "get_ai_context" => Value::String(context::markdown(&status::collect(&settings))),
        "list_tweaks" => serde_json::to_value(tweaks::list(&layout)?)?,
        "set_tweaks" => {
            let states =
                tweaks::set(&layout, settings.graphics_preset, &list_arg(args, "enable"), &list_arg(args, "disable"))?;
            serde_json::to_value(states)?
        }
        "read_ini" => Value::String(tweaks::read_file(&layout, str_arg(args, "file")?)?),
        "get_ini_value" => {
            json!(tweaks::get_value(&layout, str_arg(args, "file")?, str_arg(args, "section")?, str_arg(args, "key")?)?)
        }
        "set_ini_value" => {
            let (file, section, key) = (str_arg(args, "file")?, str_arg(args, "section")?, str_arg(args, "key")?);
            let value = args.get("value").and_then(Value::as_str);
            tweaks::set_value(&layout, file, section, key, value)?;
            json!({ "ok": true, "file": file, "section": section, "key": key, "value": value })
        }
        "list_mods" => serde_json::to_value(mo2::read_modlist(&layout))?,
        "list_plugins" => serde_json::to_value(mo2::read_plugins(&layout))?,
        "verify_stock" => serde_json::to_value(snapshot::verify(&StepContext::detached(StepId::Finalize), &layout)?)?,
        "update_setting" => {
            let mut s = settings::load();
            settings::apply_key(&mut s, str_arg(args, "key")?, str_arg(args, "value")?)?;
            settings::save(&s)?;
            serde_json::to_value(s)?
        }
        "get_graphics" => serde_json::to_value(graphics::info(&layout, &settings))?,
        "run_setup_steps" => {
            let steps = list_arg(args, "steps")
                .iter()
                .map(|s| StepId::parse(s).ok_or_else(|| Error::Other(format!("unknown step '{s}'"))))
                .collect::<Result<Vec<_>>>()?;
            let reporter = Arc::new(BufferReporter::default());
            let options = RunOptions {
                login_surface: LoginSurface::Console,
                change_saves: args.get("changeSaves").and_then(Value::as_bool).unwrap_or(false),
                ..RunOptions::default()
            };
            let result =
                pipeline::run_steps(&steps, &settings, &options, reporter.clone(), Arc::new(AtomicBool::new(false)));
            let log: Vec<String> = reporter
                .events
                .lock()
                .map(|events| {
                    events
                        .iter()
                        .filter_map(|e| match e {
                            PipelineEvent::Log { level, message, step, .. } => {
                                Some(format!("[{}] {:?}: {message}", step.map(|s| s.as_str()).unwrap_or("-"), level))
                            }
                            _ => None,
                        })
                        .collect()
                })
                .unwrap_or_default();
            json!({ "ok": result.is_ok(), "error": result.err().map(|e| e.to_string()), "log": log })
        }
        "launch_game" => {
            if args.get("candidate").and_then(Value::as_bool).unwrap_or(false) {
                launch::play_candidate(&layout)?;
                json!({ "ok": true, "message": "The release candidate (Curation profile) is launching through MO2 + SKSE" })
            } else {
                launch::play(&layout)?;
                json!({ "ok": true, "message": "Skyrim is launching through MO2 + SKSE" })
            }
        }
        "test_game" => {
            let candidate = args.get("candidate").and_then(Value::as_bool).unwrap_or(false);
            let build = if candidate { gametest::Build::Candidate } else { gametest::Build::List };
            if args.get("world").and_then(Value::as_bool).unwrap_or(false) {
                let options = gametest::world::Options {
                    visit: list_arg(args, "visit"),
                    hour: args.get("hour").and_then(Value::as_f64).map(|h| h as f32),
                    still: args.get("still").and_then(Value::as_bool).unwrap_or(false),
                    weather: args.get("weather").and_then(Value::as_str).map(Into::into),
                    load: args.get("load").and_then(Value::as_str).map(Into::into),
                };
                let report = gametest::world::run(&layout, build, &options, &|_| {}, &AtomicBool::new(false))?;
                let mut value = serde_json::to_value(&report)?;
                value["shotsDir"] = json!(gametest::world::shots_dir(&layout, &report));
                value
            } else {
                serde_json::to_value(gametest::run(&layout, build, &|_| {}, &AtomicBool::new(false))?)?
            }
        }
        "curate_search" => {
            let sort = match args.get("sort").and_then(Value::as_str) {
                Some(name) => {
                    curate::SearchSort::parse(name).ok_or_else(|| Error::Other(format!("unknown sort '{name}'")))?
                }
                None => curate::SearchSort::Endorsements,
            };
            let count = args.get("count").and_then(Value::as_u64).unwrap_or(10).min(50) as u32;
            let list = crate::listfeed::current().ok();
            serde_json::to_value(curate::search(&curate::Nexus, str_arg(args, "query")?, sort, count, list.as_ref())?)?
        }
        "curate_info" => {
            let list = crate::listfeed::current().ok();
            serde_json::to_value(curate::info(
                &curate::Nexus,
                id_arg(args, "mod", curate::parse_mod_ref)?,
                list.as_ref(),
            )?)?
        }
        "curate_files" => {
            let mut files = curate::files(&curate::Nexus, id_arg(args, "mod", curate::parse_mod_ref)?)?;
            if !args.get("includeRemoved").and_then(Value::as_bool).unwrap_or(false) {
                files.retain(|f| f.category != "REMOVED");
            }
            serde_json::to_value(files)?
        }
        "curate_describe" => {
            let raw = args.get("raw").and_then(Value::as_bool).unwrap_or(false);
            let description = curate::describe(&curate::Nexus, id_arg(args, "mod", curate::parse_mod_ref)?, raw)?;
            Value::String(format!(
                "{} ({}) {}\n\n{}",
                description.name, description.mod_id, description.page_url, description.text
            ))
        }
        "curate_preview" => serde_json::to_value(curate::preview(
            &curate::Nexus,
            id_arg(args, "mod", curate::parse_mod_ref)?,
            id_arg(args, "file", curate::parse_file_ref)?,
        )?)?,
        "curate_get" if args.get("url").and_then(Value::as_str).is_some() => {
            let link = str_arg(args, "url")?;
            match args.get("confirmSize").and_then(Value::as_u64) {
                None => {
                    let plan = curate::plan_get_url(&layout, link)?;
                    let note = format!(
                        "Nothing was downloaded. Show the owner the file name, the link and the size ({} bytes). Only \
                         after their yes, call curate_get again with confirmSize = {}.",
                        plan.size, plan.size
                    );
                    json!({ "plan": plan, "note": note })
                }
                Some(size) => serde_json::to_value(curate::get_url(
                    &StepContext::detached(StepId::Modlist),
                    &layout,
                    link,
                    size,
                )?)?,
            }
        }
        "curate_get" => {
            let mod_id = id_arg(args, "mod", curate::parse_mod_ref)?;
            let file_id = id_arg(args, "file", curate::parse_file_ref)?;
            match args.get("confirmSize").and_then(Value::as_u64) {
                None => {
                    let plan = curate::plan_get(&curate::Nexus, &layout, mod_id, file_id)?;
                    let note = format!(
                        "Nothing was downloaded. Show the owner the file name, version and size ({}). Only after \
                         their yes, call curate_get again with confirmSize = {}.",
                        plan.file.size_label(),
                        plan.file.size
                    );
                    json!({ "plan": plan, "note": note })
                }
                Some(size) => {
                    let downloader = curate::PremiumDownloader::from_stored_key()?;
                    // Progress events would flood the result; the outcome is in the return value.
                    let ctx = StepContext::detached(StepId::Modlist);
                    serde_json::to_value(curate::get(
                        &ctx,
                        &curate::Nexus,
                        &downloader,
                        &layout,
                        mod_id,
                        file_id,
                        size,
                    )?)?
                }
            }
        }
        "curate_install" => {
            let ctx = StepContext::detached(StepId::Modlist);
            let list = list_dir_arg(args);
            let source = if let Some(link) = args.get("url").and_then(Value::as_str) {
                lab::LabSource::Url(link)
            } else if let Some(folder) = args.get("bundled").and_then(Value::as_str) {
                lab::LabSource::Bundled { list: &list, folder }
            } else {
                lab::LabSource::Nexus {
                    mod_id: id_arg(args, "mod", curate::parse_mod_ref)?,
                    file_id: id_arg(args, "file", curate::parse_file_ref)?,
                }
            };
            serde_json::to_value(lab::install(
                &ctx,
                &curate::Nexus,
                &layout,
                source,
                args.get("name").and_then(Value::as_str),
                choices_arg(args)?.as_deref(),
                &list_arg(args, "hide"),
            )?)?
        }
        "curate_fomod" => serde_json::to_value(lab::fomod(
            &layout,
            id_arg(args, "mod", curate::parse_mod_ref)?,
            id_arg(args, "file", curate::parse_file_ref)?,
            &choices_arg(args)?.unwrap_or_default(),
        )?)?,
        "curate_sort" => {
            serde_json::to_value(lab::sort(&StepContext::detached(StepId::Modlist), &layout, &list_dir_arg(args))?)?
        }
        "curate_conflicts" => serde_json::to_value(conflicts::lab(
            &layout,
            &focus_arg(args),
            args.get("paths").and_then(Value::as_bool).unwrap_or(false),
        )?)?,
        "curate_reverts" => {
            let profile = args.get("profile").and_then(Value::as_str).unwrap_or(crate::constants::LAB_PROFILE);
            let mut got = reverts::check(&layout, profile)?;
            // Thousands of records: only the counts, and the records of the plugin asked for.
            let plugin = args.get("plugin").and_then(Value::as_str);
            got.undone.retain(|u| plugin.is_some_and(|p| u.plugin.eq_ignore_ascii_case(p)));
            serde_json::to_value(got)?
        }
        "curate_sseedit" => {
            if args.get("open").and_then(Value::as_bool).unwrap_or(false) {
                let root = sseedit::open(&layout)?;
                json!({ "started": true, "dataFolder": root.join("Data"), "note": "Look, don't save: saving changes the mod's own plugin. Every 14 days SSEEdit first shows a message from its developer: the person at the screen closes it." })
            } else {
                match args.get("confirmSize").and_then(Value::as_u64) {
                    None => {
                        let plan = sseedit::plan(&layout);
                        let note = if plan.installed {
                            "Already installed.".to_string()
                        } else {
                            format!(
                                "Nothing was downloaded. Show the owner SSEEdit {}, from {}, {} bytes. Only after \
                                 their yes, call curate_sseedit again with confirmSize = {}.",
                                plan.version, plan.url, plan.size, plan.size
                            )
                        };
                        json!({ "plan": plan, "note": note })
                    }
                    Some(size) => {
                        serde_json::to_value(sseedit::install(&StepContext::detached(StepId::Modlist), &layout, size)?)?
                    }
                }
            }
        }
        "curate_records" => {
            serde_json::to_value(sseedit::records(&StepContext::detached(StepId::Modlist), &layout, &focus_arg(args))?)?
        }
        "curate_clean" => {
            let plugins: Vec<String> = args
                .get("plugins")
                .and_then(Value::as_array)
                .map(|a| a.iter().filter_map(Value::as_str).map(String::from).collect())
                .unwrap_or_default();
            serde_json::to_value(clean::curate(
                &StepContext::detached(StepId::Modlist),
                &layout,
                &list_dir_arg(args),
                &plugins,
                args.get("write").and_then(Value::as_bool).unwrap_or(false),
            )?)?
        }
        "curate_pgpatcher" if args.get("check").and_then(Value::as_bool).unwrap_or(false) => serde_json::to_value(
            pgpatcher::status(&layout, crate::constants::LAB_PROFILE, &pgpatcher::DEFAULT_PATCHERS)?,
        )?,
        "curate_pgpatcher" => {
            let plan = pgpatcher::plan(&layout);
            let ctx = StepContext::detached(StepId::Modlist);
            match (plan.installed, args.get("confirmSize").and_then(Value::as_u64)) {
                (false, None) => {
                    let note = format!(
                        "Nothing was downloaded. Show the owner PGPatcher {}, from {}, {} bytes. Only after their                          yes, call curate_pgpatcher again with confirmSize = {}.",
                        plan.version, plan.url, plan.size, plan.size
                    );
                    json!({ "plan": plan, "note": note })
                }
                (installed, size) => {
                    if !installed {
                        pgpatcher::install(&ctx, &layout, size.unwrap_or_default())?;
                    }
                    serde_json::to_value(pgpatcher::run(
                        &ctx,
                        &layout,
                        crate::constants::LAB_PROFILE,
                        &pgpatcher::DEFAULT_PATCHERS,
                    )?)?
                }
            }
        }
        "curate_lod" => {
            let steps: Vec<lod::Step> = match args.get("steps") {
                Some(steps) => serde_json::from_value(steps.clone())?,
                None => Vec::new(),
            };
            if args.get("check").and_then(Value::as_bool).unwrap_or(false) {
                serde_json::to_value(lod::curate::check(&layout, &steps)?)?
            } else {
                serde_json::to_value(lod::curate::make(&StepContext::detached(StepId::Modlist), &layout, &steps)?)?
            }
        }
        "curate_place" => {
            let to = if let Some(m) = args.get("after").and_then(Value::as_str) {
                mo2::Place::After(m.into())
            } else if let Some(m) = args.get("before").and_then(Value::as_str) {
                mo2::Place::Before(m.into())
            } else if let Some(s) = args.get("section").and_then(Value::as_str) {
                mo2::Place::EndOf(s.into())
            } else {
                return Err(Error::Precondition("Say where: after, before or section.".into()));
            };
            let new_at = if let Some(s) = args.get("afterSection").and_then(Value::as_str) {
                Some(mo2::SectionAt::After(s.into()))
            } else {
                args.get("beforeSection").and_then(Value::as_str).map(|s| mo2::SectionAt::Before(s.into()))
            };
            serde_json::to_value(lab::place(
                &layout,
                str_arg(args, "mod")?,
                &to,
                new_at.as_ref(),
                &list_dir_arg(args),
            )?)?
        }
        "curate_order" => serde_json::to_value(promote::order(
            &layout,
            &list_dir_arg(args),
            args.get("write").and_then(Value::as_bool).unwrap_or(false),
        )?)?,
        "modlist_lint" => {
            let nexus = args.get("nexus").and_then(Value::as_bool).unwrap_or(false);
            let t = curate::Nexus;
            serde_json::to_value(lint::lint(
                &list_dir_arg(args),
                Some(&layout),
                nexus.then_some(&t as &dyn curate::Transport),
            ))?
        }
        "curate_usage" => serde_json::to_value(usage::usage(
            &curate::Nexus,
            &usage::Http,
            &layout.internal().join("wabbajack"),
            id_arg(args, "mod", curate::parse_mod_ref)?,
            args.get("limit").and_then(Value::as_u64).unwrap_or(10) as usize,
            args.get("refresh").and_then(Value::as_bool).unwrap_or(false),
        )?)?,
        "curate_coverage" => {
            let file = match args.get("file") {
                Some(_) => {
                    Some((id_arg(args, "mod", curate::parse_mod_ref)?, id_arg(args, "file", curate::parse_file_ref)?))
                }
                None => None,
            };
            let mods = args
                .get("mods")
                .and_then(Value::as_array)
                .map(|a| a.iter().filter_map(Value::as_str).map(String::from).collect())
                .unwrap_or_default();
            let query = coverage::Query {
                mods,
                file,
                under: args.get("under").and_then(Value::as_str).map(String::from),
                depth: args.get("depth").and_then(Value::as_u64).unwrap_or(2) as usize,
            };
            serde_json::to_value(coverage::coverage(&layout, &curate::Nexus, &query)?)?
        }
        "curate_diff" => {
            if args.get("record").and_then(Value::as_bool).unwrap_or(false) {
                serde_json::to_value(promote::record(&layout)?)?
            } else {
                serde_json::to_value(promote::diff(&layout)?)?
            }
        }
        other => return Err(Error::Other(format!("unknown tool '{other}'"))),
    })
}
