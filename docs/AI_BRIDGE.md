# AI bridge (MCP)

Sovngarde is an MCP server over stdio (newline-delimited JSON-RPC 2.0, protocol versions 2024-11-05 through
2025-11-25). Implementation: `crates/core/src/mcp.rs`.

## Connect

Installed app (the setup installs it here, and updates keep the path):

```powershell
claude mcp add sovngarde -- "$env:LOCALAPPDATA\Programs\Sovngarde\Sovngarde.exe" mcp
```

An MCP server started from the installed app keeps running through an update: the setup swaps the files without
closing it, and the next start runs the new version.

From a checkout (this repo's `.mcp.json` does this for you):

```powershell
claude mcp add sovngarde -- cargo run --quiet -p sovngarde-cli -- mcp
```

Any other client: `{ "command": "<exe>", "args": ["mcp"] }`. The app's **AI Bridge** screen shows the exact
command and JSON for the installed executable.

## Tools

| Tool | Effect |
|------|--------|
| `get_status` | Full status: source game, Stock Game version, MO2/SKSE, steps, readiness, settings, paths. |
| `get_ai_context` | Markdown briefing (mods, plugins, tweaks, quarantine) — same as `AI_CONTEXT.md`. |
| `list_tweaks` | Curated INI tweaks with their state (before the INIs exist: what the setup will apply). |
| `set_tweaks` | Enable/disable tweaks by id (before the INIs exist: kept until the setup creates them). |
| `read_ini` | Full text of `Skyrim.ini`, `SkyrimPrefs.ini` or `SkyrimCustom.ini` in the MO2 profile. |
| `get_ini_value` | One value from a profile INI. |
| `set_ini_value` | Set (or remove, with `null`) a raw value. Backed up first. |
| `list_mods` | MO2 mods, highest priority first. Entries with `separator: true` are the list's sections (MO2 separators), each just below its mods. |
| `list_plugins` | Plugins in load order. |
| `verify_stock` | Hash-check the Stock Game against the sealed manifest. |
| `update_setting` | Change a setting: graphics preset (`auto` picks from the graphics card's memory), resolution, window mode, VSync, frame cap, upscaler, upscale quality, DLSS preset, frame generation, adult preference, language. The preset, display and upscaling keys apply the next time Sovngarde starts the game. |
| `get_graphics` | This PC (monitor, GPU, DLSS support), what the game will run with (upscaler, quality, render resolution, frame generation, frame cap, and notes on why it differs from the settings), and which profiles have Display Tweaks and Community Shaders. |
| `run_setup_steps` | Run pipeline steps; returns the buffered log. |
| `launch_game` | Start Skyrim through MO2 + SKSE with the installed list, or `candidate: true` for the release candidate (the `Curation` profile). |
| `test_game` | The startup test: start the list (or `candidate: true`), wait for the main menu, close the game, and report the outcome, seconds to the menu, SKSE plugins loaded or not, log errors and warnings, crash logs and new files in Overwrite, with a verdict. Takes 1 to 20 minutes and opens the game on screen, so the PC must be free. With `world: true` and `load` (the path of an `.ess`), it only loads a copy of that save and photographs it. With `world: true`, the in-world test instead: a throwaway game in a hidden copy of the profile visits 12 places and 4 NPCs, photographs each (`pictures`, files in `shotsDir`), restarts after a crash, then saves and loads; it reports each stop, each start, the save check and the same logs. When Community Shaders' shader cache is out of date, a start before the tour waits at the main menu until it has compiled (`warmUp`, `shadersSecs`). With no screen on, the NPC stops are left out (`noScreen`). Black pictures and the purple of a missing texture are in `oddPictures`. Takes 5 to 40 minutes. With `visit` (a stop's name, `Tamriel/4/-12`, a cell's editor ID, or an NPC's `plugin/0xid`), only those places, 8 pictures each and no save check, in about 2 minutes; `hour` sets the time of day. With `still` too, one fixed spot and exact directions (`Place@90`, `Place@0xID,90`), the same picture in every run, to compare a change. See [WORLD_TEST.md](WORLD_TEST.md). |
| `curate_search` | Find Skyrim SE mods on Nexus by name; marks mods the list already has. |
| `curate_info` | A mod's facts, requirements (recursive, with DLC needs), MAIN files and their contents, the newest file from before Skyrim 1.6, and flags. |
| `curate_files` | Every file of a mod, newest first, with flags (`includeRemoved` adds removed files). |
| `curate_describe` | A mod's description as plain text (`raw`: the author's BBCode). |
| `curate_preview` | What one file contains, from Nexus's index; nothing is downloaded. |
| `curate_usage` | The Wabbajack lists that use a mod and the files each pins, from Wabbajack's published reports (cached a day; `refresh`). `limit` reports are read (default 10, at most 40). Lists with BEES most likely run 1.5.97. |
| `curate_get` | Without `confirmSize`: the file, its size and where it would go. With `confirmSize` (the size in bytes the owner said yes to): downloads it into MO2's downloads folder and checks its size and MD5 against Nexus. When Nexus lists no exact size (`sizeExact: false`), only a matching MD5 keeps the archive. `bytes` is its exact size. Needs Nexus Premium. With `url` instead of `mod` and `file`: a file from a link outside Nexus (a manifest `url` source), with its BLAKE3. |
| `curate_fomod` | A downloaded file's FOMOD installer: its steps, groups and options (with their type for this game), which groups need a choice, and problems. With `choices` (`[{ step, group, select }]`), also the files they install. Installs nothing; no network. |
| `curate_install` | Installs a downloaded file as an MO2 mod on top of the `Curation` profile, with its plugins; reports plugin headers, missing masters, BSAs and INIs. With `choices`, runs its FOMOD installer with them, as the list's installer will. `url` installs a file from a link, `bundled` the list's own files (`files/<folder>` of `list`), and `hide` renames the files its patterns name to `.mohidden`. The owner tests it with "Play release candidate". MO2 must be closed. |
| `curate_place` | Moves a mod in `Curation`'s priority order: `after` or `before` another mod, or at the end of a `section`. A section the lab lacks is made where `modlist.toml` (`list`) puts it, or at `afterSection` / `beforeSection`. Returns its section and neighbors. MO2 must be closed. |
| `curate_sort` | Sorts `Curation`'s plugins with LOOT and the list's rules (`modlist/loot/userlist.yaml`; `list` names another list folder) and writes its load order; returns the order, LOOT's notes (`rootFiles` marks a note LOOT may get wrong because of Root Builder), the list's rules, and whether a second sort changes nothing (`stable`). MO2 must be closed. Needs the curator-only `sovngarde-loot` program next to the server. |
| `curate_conflicts` | The files and records the trial mods (or `mods`, or `all`) share with other mods in `Curation`, as winner/loser pairs with counts, kinds and examples (`paths`: every path), what their plugins change, and flags. Reads files only; seconds. |
| `curate_sseedit` | SSEEdit for the lab. Without arguments: the pinned release, its size and folder, and whether it's installed. `confirmSize` downloads and installs it (already approved by the owner). `open: true` starts its window on `Curation` for a look by hand. |
| `curate_records` | Runs SSEEdit on `Curation` without a click and returns each record where a plugin's change loses to a later plugin: every version's verdict and the fields lost, a summary per losing plugin, and flags. Same `mods` and `all`. About 15 seconds; a window opens and closes on the owner's screen. |
| `curate_reverts` | What the load order undoes, in every active plugin of a profile (`profile`, default `Curation`): fields that are Skyrim.esm's again after an earlier plugin changed them, per pair of plugins, and `seams`, neighboring outdoor cells whose water no longer matches. `plugin` lists that plugin's records. Reads files only; seconds. |
| `curate_clean` | Cleans Bethesda's dirty plugins with SSEEdit's Quick Auto Clean (decision 0002), from the Stock Game's files, into the mod "Sovngarde Clean Masters" at the bottom of `Curation`. Without `plugins`, the ones LOOT finds dirty. Returns each plugin's counts and hashes and what LOOT still flags; `write: true` puts the hashes into `modlist.toml` as `[clean]` (`list`). SSEEdit runs minimized, nothing to click, about 6 minutes. Needs `curate_sseedit` first and MO2 closed. |
| `curate_pgpatcher` | Runs PGPatcher for `Curation` (decision 0003), after `curate_sort`: through MO2, nothing to click, into the mod "Sovngarde PGPatcher (RC)" at the top, `PGPatcher.esp` after the other masters and its other plugins last. Returns the files, the TruePBR entries, the warnings and errors, and the log's path. Minutes; closes MO2 first. Without PGPatcher installed and without `confirmSize`, returns its version, URL and size and downloads nothing; `confirmSize` installs it first. `check: true` runs nothing and returns whether the output is up to date with the lab's mods and load order, and the last run. |
| `curate_lod` | Makes the distant world for `Curation` (decision 0004), after `curate_sort`: the grass cache, the ground, the far textures, then trees, mountains and buildings, through MO2 with nothing to click, each into its own "(RC)" mod. PGPatcher runs before the textures when its output is out of date. `steps` names the ones to make (`grass`, `ground`, `textures`, `objects`); one that is up to date isn't made again. Returns the files, size, time and worlds of each. Up to an hour or more for all; closes MO2 first. `check: true` runs nothing and returns which steps are up to date. |
| `curate_order` | Compares `Curation`'s load order with `plugins = [...]` in `modlist.toml` (`list`): new, gone and moved plugins, and plugins left out because their mod isn't in the list yet. `write: true` writes the lab's order there. |
| `curate_diff` | Compares `Curation` with the one-click install (`Default`): mods, plugins, trial mods left, and files against a record. `record: true` takes the record; do that before the Mod list stage. |
| `curate_coverage` | How many of the game's textures and meshes `Curation`'s mods replace, by folder (`under`, `depth`). With `mods` or `mod` and `file` (from Nexus's index): how many those replace, and how many no other enabled mod does. Reads files only. |
| `modlist_lint` | The list health checks: sources, `manifest.json`, checksums, review comments, changelog, Portuguese text, decision records' `**Check:**` lines, plugin budget and the lab. `nexus: true` also asks Nexus about every pinned file. Errors mean the list isn't ready to release. |

The research tools (`curate_search` to `curate_usage`) read Nexus's public API and Wabbajack's reports without a key.
All of them serve the curation process in [curation/README.md](curation/README.md) ("Tools").

## Rules the server states to the model

- The Stock Game stays vanilla; change the game through MO2 mods and the profile INIs.
- Files that belong next to `SkyrimSE.exe` go in a mod's `Root/` folder; the Root Builder plugin deploys them
  while the game runs.
- Prefer curated tweaks over raw INI edits; every INI write is backed up.
- Respect the player's settings (`allowAdultContent`, `graphicsPreset`, `display`).
- The `downgrade` step needs the user: they paste three commands into the Steam console (no sign-in), or sign
  in to Steam for DepotDownloader — ask them to run it from the desktop app.
- The `modlist` step needs a Nexus Mods Premium account connected in the desktop app.
- Never ask the user for passwords or API keys.
- To research a mod for the curated list, follow `docs/curation` and use the `curate_*` tools; their flags are
  leads, not verdicts. `curate_get` downloads only after the owner's yes on the exact file and size.
  `curate_install` and `curate_sort` prepare `Curation` for the owner's in-game test; MO2 must be closed, and the
  owner launches the game. `curate_conflicts` and `curate_records` review what the trial mods share and lose;
  `curate_reverts` shows the fixes and the water the load order undoes, after every sort.
  `curate_clean` cleans Bethesda's dirty plugins and records them for the list. `curate_pgpatcher` runs PGPatcher
  for the release candidate after `curate_sort`, and `curate_lod` makes its distant world.
  `curate_order` writes the lab's load order into `modlist.toml`, and `curate_diff` checks the one-click install
  against the lab. `curate_usage` and `curate_coverage` help research; `curate_place` makes a section the lab lacks;
  `modlist_lint` runs the list health checks before a release.

## Context file

`<workspace>/AI_CONTEXT.md` is regenerated by the `finalize` step and on demand. It is written for a model to
read at the start of a conversation: versions, paths, mods, plugins, enabled tweaks, quarantined files and the
player's preferences.
