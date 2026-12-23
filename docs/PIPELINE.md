# Setup pipeline

Ten ordered, idempotent steps (`crates/core/src/pipeline.rs`). The UI groups them into 11 journey stages
(`src/lib/journey.ts`); stages without a step (Welcome, DLCs, Nexus) are informational or interactive.

| Step | Journey stage | Needs | Result |
|------|---------------|-------|--------|
| `detect` | Skyrim SE | — | Finds the source game (Steam libraries or `gamePathOverride`). |
| `stock-copy` | Sovngarde copy | source game | `Stock Game/` copy. |
| `downgrade` | 1.5.97 depots | Stock Game | Stock Game on 1.5.97. |
| `seal` | Replace & verify | Stock Game on 1.5.97 | Quarantine + BLAKE3 manifest. |
| `mod-organizer` | Mod Organizer 2 | Stock Game | Portable MO2 instance + `Default` profile + Root Builder plugin. |
| `ini` | Game options | MO2 | Profile INIs for the chosen preset/display + tweaks. |
| `skse` | Mod list | Stock Game on 1.5.97, MO2 + Root Builder, Nexus Premium key | SKSE 2.0.20 from Nexus Mods as the MO2 mod `SKSE64`. |
| `modlist` | Mod list | SKSE, Nexus Premium | The curated list's mods in MO2 + pinned load order. |
| `finalize` | Ready | — | Readiness checks + `AI_CONTEXT.md`. |
| `distant-world` | Ready | the list's mods, .NET Desktop Runtime 10 | Grass cache and LOD made on this PC. Only for a list with `[lod]`. |

A step returns `done`, `skipped` (work already present) or fails with a message the user can act on.
Results are recorded in `sovngarde.json`.

## detect

Reads Steam's `libraryfolders.vdf` and `appmanifest_489830.acf`, inspects the folder (`game.rs`): exe
version, edition (Anniversary content), Creation Club plugin count, size. Never writes anything.
Warns when the Anniversary Upgrade content is missing: Sovngarde supports Anniversary Edition only
(see [MODLIST.md](MODLIST.md)). Game inspection reports Anniversary Edition when every file listed in
`Skyrim.ccc` is present in `Data`. Steam discovery reads the manifest even before the game directory exists.

## stock-copy

Before copying, requires Steam's `StateFlags` to be 4 with no remaining download or staging bytes, and every
file listed in `Skyrim.ccc` to be present in the source game's `Data`. The DLC stage enforces the same check.
Copies the source into `Stock Game/`, skipping files already present with the same size, so it resumes.
Checks free space first (game size + ~2 GB headroom). Warns when the workspace is inside `Program Files`
(UAC virtualization); the desktop UI does not let you start the copy there.
Logs how many files (mod leftovers or Skyrim 1.6 files) the seal step will quarantine.

## downgrade

Pinned depot manifests (`constants.rs`):

| Depot | Content | Manifest |
|-------|---------|----------|
| 489831 | Game data (BSAs) | 7848722008564294070 |
| 489832 | Masters, launcher, INIs | 8702665189575304780 |
| 489833 | `SkyrimSE.exe` | 2289561010626853674 |

Two routes, picked in the stage (setting `steamLogin`):

### Steam console (default, `steam-console`) — no sign-in

`steam_console.rs`. The Steam client is already signed in and owns the game, so its console command
`download_depot 489830 <depot> <manifest>` can fetch the old manifests.

1. The Apply stage offers a button to open `steam://open/console` and shows each command with a Copy button.
   The player pastes the commands in the Steam console one at a time.
2. Polls every second: Steam's `logs/console_log.txt` (`Downloading depot … (N MB)`, `Depot download complete
   : "…\depot_<id>" (N files, manifest <id>)`, `Depot download failed : <reason>`) and the download folder
   `<Steam>/steamapps/content/app_489830/depot_<id>`. Progress is the folder size against the announced size.
   A completion with another manifest id fails the step (Steam sent another build). Without any log line, a
   folder that stops changing for 2 minutes counts as finished.
3. When all three are done, moves the files into the Stock Game (rename on the same drive, copy + remove across
   drives) and removes the emptied download folders.

Trade-offs: whole depots (several GB), no resume, and Valve can refuse old manifests. The stage's
`steam_console_status` command drives the per-depot rows; a failure points to the QR route.

### DepotDownloader (`qr` or `username`)

1. Downloads DepotDownloader (GitHub release) into `Tools/`.
2. Runs `DepotDownloader -app 489830 -depot <id> -manifest <id> -dir "Stock Game" -validate -os windows`
   (plus `-qr` for QR sign-in, or `-username <name>`).
   `-validate` hashes the existing files and downloads only differing chunks.
3. **Sign-in.** QR: output is captured, the console QR is parsed and streamed as `steamQr`
   events; the user scans it with the Steam mobile app. Username: a console window opens and the user types
   the password and Steam Guard code into DepotDownloader directly. Sovngarde never sees credentials.

Both routes end by re-inspecting the copy: the step fails unless `SkyrimSE.exe` now reports 1.5.97.
Skipped when the Stock Game is already 1.5.97.

## seal

Requires `SkyrimSE.exe` to report 1.5.97 (and warns if its size is not the expected 34,769,792 bytes).
Moves files that don't belong to 1.5.97 to `Quarantine/` with a reason: leftovers like ENB/ReShade/SKSE,
loose-file folders and mod plugins from the source, and files only Skyrim 1.6 ships, which the 1.5.97 depots
don't remove (`MarketplaceTextures.bsa`, the art of the 1.6 in-game Creations store; 1.5.97 never loads it). Anniversary content — `cc*` plugins and archives, `_ResourcePack.*` — is part
of the target game and stays; Anniversary files that older versions of Sovngarde quarantined are moved back
first. Files that Root Builder deploys (anything in an MO2 mod's `Root/` folder) are neither quarantined nor
hashed: they are in the game folder while the game runs, or after MO2 closed before it could clear them.
Then hashes every file with BLAKE3 into `.sovngarde/stock-manifest.json`. `sovngarde verify` / the UI's "Verify integrity" compare
against it. The manifest is the foundation for future restore-to-stock.

## mod-organizer

Downloads the latest MO2 release (fallback pinned in `constants.rs`), extracts it to `MO2/`, writes
`portable.txt` and `ModOrganizer.ini` (game path = Stock Game, SKSE executable registered), creates
profile `Default` with local INIs and local saves.

Also installs [Root Builder](https://github.com/Kezyma/ModOrganizer-Plugins) 5.1.1 (pinned, from GitHub) into
`MO2/plugins/rootbuilder/` and writes its settings under `[Plugins]` in `ModOrganizer.ini`: copy mode
(`copyfiles=**`), `autobuild` (copy every enabled mod's `Root/` folder into the game folder when a program
starts through MO2, remove it and restore replaced game files when it closes), `redirect` (an executable
registered from a `Root/` folder runs from the game folder) and backups. Between play sessions the Stock Game
holds only vanilla files. See `crates/core/src/rootbuilder.rs`.

## ini

Writes `Skyrim.ini` / `SkyrimPrefs.ini` from the game's own defaults (`Skyrim_Default.ini` and the preset INIs
`Low.ini` … `Ultra.ini` in the game folder; `data/templates/` when the game folder lacks them), applies display
settings (resolution from settings or the primary monitor, window mode) and, the first time, the default-on
tweaks from `data/ini-tweaks.json`. Existing files get a timestamped backup in `Backups/ini/` before any write.

The preset `Auto` (the default) picks one from the graphics card's dedicated memory: Ultra from 7 GB, High from
3.5 GB, Medium from 1.8 GB, Low below; High when the card can't be read (`GraphicsPreset::for_gpu`). The step
records which preset it built `SkyrimPrefs.ini` from in `.sovngarde/applied-presets.json`. A preset picked later
is applied by Play (below).

Tweaks can be chosen before this step runs (the Game options stage shows them right away; the CLI and MCP
`list_tweaks` / `set_tweaks` work too). Until the profile INIs exist, choices are kept in
`.sovngarde/tweak-choices.json`; the first run applies the defaults with those choices on top, then deletes
the file. From then on tweaks are read from and written to the INIs.

Runs before the mod list: the Game options stage is also where the player makes the choices the list depends
on (the NSFW switch, `allowAdultContent`).

It also sets the Stock Game's `SkyrimSE.exe` to "Override high DPI scaling behavior: Application"
(`compat::ensure_high_dpi_override`), so a display scaled above 100% does not stretch or blur the game. That
is the per-user value `~ HIGHDPIAWARE` under `HKCU\Software\Microsoft\Windows NT\CurrentVersion\AppCompatFlags\Layers`,
named after the exe's path, the same value the exe's Properties > Compatibility dialog writes. Other
compatibility layers in that value are kept. Play sets it again, for installs made before this existed.

## skse

Downloads SKSE64 2.0.20 from Nexus Mods (mod 30379, file 233411, under "Old files") with the stored Premium
key, like the mod list, so it needs the Nexus stage done first. The archive is kept as
`downloads/Nexus/skse-233411.archive` and checked against its listed size (813,935 bytes); a mismatch
deletes it and fails the step. It is installed as the MO2 mod `SKSE64` with Nexus metadata (MO2 links it to
its Nexus page; the notes say to ignore update notices, since newer SKSE builds are for Skyrim 1.6): the loader and DLLs go in its `Root/`
folder (they must sit next to `SkyrimSE.exe`, which MO2's virtual file system cannot provide; Root Builder
places them there while the game runs), the Papyrus scripts at the mod's top level. MO2's SKSE executable
points at `mods/SKSE64/Root/skse64_loader.exe`; Root Builder's redirect runs it from the Stock Game.

Workspaces from older versions had the loader in the Stock Game and the scripts in a mod named
`SKSE64 Scripts`. Re-running the step moves those loader files to `Quarantine/` and replaces the old mod.
Needs the `mod-organizer` step to have installed Root Builder. The app runs this step at the start of its
"Mod list" stage: SKSE is an MO2 mod like the list's mods.

## modlist

Installs the curated list the app offers (`listfeed::current`): the one compiled into the app
(`modlist/manifest.json`, format in [MODLIST.md](MODLIST.md)), or a newer one published on GitHub. It needs the
Visual C++ runtime the list's SKSE plugins link to (`vcruntime`, 14.40 or newer), and stops with a link to
Microsoft's installer without it. It never installs an older list than the one installed.
Needs SKSE and a connected Nexus Mods **Premium** account: Nexus only gives apps download links for Premium.

1. Mods that left the list are removed (folder + `modlist.txt` line).
2. Bethesda's dirty plugins the list names are cleaned with SSEEdit into the mod "Sovngarde Clean Masters", at
   the lowest priority (`clean::apply`, "Cleaning" in [MODLIST.md](MODLIST.md)). SSEEdit runs minimized, one
   plugin at a time, 6 to 8 minutes in all. A problem is a warning: that plugin stays as it is. It writes
   `.sovngarde/clean-report.json` after each plugin, with the `clean-plugins` progress phase, so the Mod list stage
   shows the plugin it is on.
3. Each mod, in list order: download into `Downloads/Nexus/<id>-<fileId>.archive` (reused when the size
   matches; on a curator's PC, the lab's copy in MO2's downloads is hard-linked there instead when its BLAKE3 is
   the list's), check size and optional BLAKE3, extract (`.7z` / `.zip`, and `.rar` with Windows' `tar.exe`), build
   `MO2/mods/<name>` (a plain install copies the Data root; a FOMOD install runs the archive's installer with the
   list's recorded choices) with a `meta.ini`, and save the lockfile (`.sovngarde/modlist.lock.json`).
4. Mods are enabled in list order, so the last one has the highest priority.
5. `plugins.txt` / `loadorder.txt`: base masters, Creation Club (`Skyrim.ccc`), then the list's pinned
   plugin order; plugins the user added are kept after them. LOOT is never run (see "Load order" in MODLIST.md).
6. The list's settings are written (`listoptions::apply`, "Options" in [MODLIST.md](MODLIST.md)): keys in the
   profile INIs, and INIs under Data in the mod "Sovngarde List Settings", which goes above every list mod.
7. PGPatcher, when the list has `[pgpatcher]` and `Default`'s output isn't current (`pgpatcher::is_current`):
   it downloads the pinned PGPatcher into `Tools\PGPatcher` if needed and runs it through MO2 into the mod "Sovngarde
   PGPatcher", which goes on top, its master plugin after the other masters and the rest last ("PGPatcher" in [MODLIST.md](MODLIST.md), decision 0003). It
   writes `.sovngarde/pgpatcher/Default.live.json` as the phase changes, with the `pgpatcher` progress phase, so the
   Mod list stage shows the phase, PGPatcher's count and the time so far. A current output is only put back on top;
   a list without `[pgpatcher]` turns it off.

Skipped when the lockfile matches the list, the cleaning is the list's and PGPatcher's output is current. When only
the output is out of date, the step runs PGPatcher alone. FOMOD choices that don't fit the installer stop the step, with every
problem listed ("Manifest format" in [MODLIST.md](MODLIST.md)).

## finalize

Checks: Stock Game on 1.5.97, MO2 installed, Root Builder installed, SKSE installed, mod list installed,
profile ready. Writes
`AI_CONTEXT.md`.

## distant-world

Makes the grass cache and the distant world from the player's own mods (`lod/`,
[decision 0004](../modlist/decisions/0004-generate-lod-on-the-players-pc.md)). It comes after `finalize` on purpose:
it can take long, and neither its time nor a failure holds Play back. A list without `[lod]` skips it.

It runs only the parts that are missing or out of date ([MODLIST.md](MODLIST.md) says what counts), in this order: the
programs the list pins, into `Tools\`; the records Creation Club content needs from the player's Steam copy
(`update_records.rs`); the grass cache (FasterNGIO); the ground (xLODGen); PGPatcher, when its output is out of date;
the far textures (TexGen); then trees, mountains and buildings (DynDOLOD). For each one:

1. The profile's `modlist.txt`, `plugins.txt` and `loadorder.txt` are kept aside, and the old outputs from this part
   on are turned off. `aside.json` names them, so a run cut short is undone before the next run or the next Play
   (`lod::recover`).
2. The program's settings are written first, then it starts through MO2, with every folder on its command line:
   without them it would read the player's Steam install. Sovngarde presses only the buttons it knows
   (`winui.rs`, `lod/drive.rs`); a window it doesn't know stops the part, with the window's words in the error.
3. The program writes to `Tools\Output\<profile>\<part>`. Only output that passed the part's check takes the old
   one's place as an MO2 mod. A failure leaves the old output on.

A new DynDOLOD output replaces plugins that saves remember. When the profile has saves made with them, the step stops
until the player says yes (`RunOptions.change_saves`, `setup --change-saves`). The state is under
`.sovngarde\lod\<profile>\`: a record per part, and `live.json` while one runs.

## Play (not a step)

Before it starts anything, Play writes the player's graphics settings into the profile it launches
(`graphics::apply`):

- `SkyrimPrefs.ini`: resolution and window mode, backed up first. When the player picked another preset since
  the file was made, Play first switches it: every value the new preset INI sets, except those of the tweaks that
  are on (`tweaks::rebase_prefs`). The preset in use comes from `.sovngarde/applied-presets.json`; for a profile
  made before that file existed, from the preset INI whose values it shares most (`tweaks::closest_preset`).
- Where the profile has SSE Display Tweaks: `SKSE/Plugins/SSEDisplayTweaks_Custom.ini`, which overrides the
  mod's INI key by key: window mode, resolution, VSync (and `EnableTearing` to turn it off in borderless) and the
  frame cap.
- Where it has Community Shaders with Upscaling: the `Upscaling` section of
  `SKSE/Plugins/CommunityShaders/SettingsUser.json` (upscaler, quality mode, DLSS preset, frame generation),
  merged into the file's other settings. A file that isn't valid JSON is left alone, with a note.

Both files live in a generated mod, `Sovngarde Player Settings`, enabled at the bottom of the profile and hidden
from the Mods view. The installed list and the release candidate share it, so a setting tested in the candidate
is already there for the release. Community Shaders saves its menu (END in game) to MO2's Overwrite; Play moves
that `SettingsUser.json` into the mod before merging, so in-game edits are kept. Only changed files are written.
MO2 caches the mod folders, so when something changes while MO2 runs, Play closes MO2 first.

Then Play writes the list's settings (`listoptions::apply`): for each option, the player's choice or Auto's for
the preset in use, as in the `modlist` step. One of them can pick Community Shaders' preset pack, once, in the
player's `SettingsUser.json` ([MODLIST.md](MODLIST.md), "Options"). The `Default` profile uses the installed list's options (from the
lockfile); the release candidate uses the list the app offers, so a new option is tested there first. The mod
"Sovngarde List Settings" keeps its place when the profile lists it, so a test mod above it stays above.

`graphics::plan` resolves the automatic values against this PC (`hardware::detect`: the primary monitor's mode
and the main GPU through DXGI):

- Upscaler: DLSS on an NVIDIA RTX card, FSR on any other card.
- Quality: Performance at 2160 lines or more, Quality below. The mod has no "Ultra Quality".
- Frame cap: the refresh rate with VSync, 3 below it without.
- Frame generation (AMD FSR 3) is on by default. Community Shaders runs it only borderless or windowed at
  120 Hz or more; the plan's notes say why it won't run (exclusive fullscreen, a slower monitor, or a faster
  monitor that Windows runs at 60 Hz).

`sovngarde graphics` prints the plan, `sovngarde graphics --apply [--candidate]` writes it without starting the
game, and the MCP tool `get_graphics` returns it.

`launch::play` makes sure Steam runs, then starts MO2 with `moshortcut://:SKSE`: MO2 runs its SKSE executable,
Root Builder deploys the root files, and the loader starts the game. "Open MO2" starts MO2 alone.

MO2 and Steam start through `launch::spawn_detached`, never as plain children. MO2 starts every program with
`CREATE_BREAKAWAY_FROM_JOB`, which fails with error 5 (`ERROR_ACCESS_DENIED`, MO2's "Cannot start
skse64_loader.exe … antivirus" dialog) when MO2 sits in a Windows job object that forbids breakaway. A child
inherits its parent's job, and `cargo run` (so `pnpm tauri dev`) runs the app in such a job; some launchers do
too. `spawn_detached` starts the program with `CREATE_BREAKAWAY_FROM_JOB` itself and, where Sovngarde's job
forbids that, asks Explorer to start it (`IShellDispatch2::ShellExecute`), outside the job. An MO2 already
running inside such a job (started by an older build) keeps failing until it is closed: a new MO2 hands
`moshortcut` to the running instance.

`launch::session` reports whether this workspace's MO2 and game run (processes matched by full path, so
another Skyrim or MO2 on the machine does not count; the game is the Stock Game's `SkyrimSE.exe` or
`skse64_loader.exe`). The Ready stage polls it every 2 s: while the game runs the Play button is locked, and
`play` refuses to start a second copy. "Open MO2" brings an MO2 that is already open to the front instead of
starting another.

Play always starts the installed list: `launch::play` selects MO2's `Default` profile first. A curator with a
`Curation` profile also gets "Play release candidate" (`launch::play_candidate`), which selects `Curation`. MO2
starts the game with the profile it has open, so when an MO2 with the other profile runs, both close it first the
way its close button does (the game isn't running, so nothing loses its mods). `PlaySession.profile` tells the
Ready stage which build runs.

Closing Sovngarde closes this workspace's MO2 (`launch::close_mo2`: `WM_CLOSE` to its windows, ended after
15 s). While the game runs through MO2 that would take the game's mods away, so the window's close asks first
(`sovngarde://close-requested`): stay open, or "close when I quit the game", which minimizes the window and
exits, closing MO2, once `launch::wait_for_game_exit` sees the game gone. Back in the window, a bar says so and
can cancel it (`cancel_quit_after_game`).

### The startup test

`gametest::run` checks that a build starts, with no input and no extra mods, so an AI agent can run it on a free
PC. It starts the list or the release candidate the way Play does (`launch::play` or `play_candidate`), then:

1. Waits for the game to show up (2 minutes), then for the main menu: SKSE writes `dispatch message (8)`
   (data loaded) to `skse64.log` (10 minutes). The game gone for 3 looks in a row before that is a crash while
   loading.
2. At the main menu, waits until Community Shaders has saved its shader cache (its log says "Disk cache
   outdated" until "Saved disk cache info") and no log in `DocumentsMy GamesSkyrim Special EditionSKSE` has
   changed for 20 s. It gives up waiting after 20 minutes.
3. Closes the game the way its close button does (`launch::close_game`, ended after 30 s), and waits for MO2 to
   tidy up and quit.
4. Reports (`gametest::Report`): the outcome, seconds to the main menu, the shader compile time, each SKSE
   plugin from `skse64.log` (loaded, or SKSE's line about it), the error and warning lines of every plugin log
   written during the run (each text once, with a count; known harmless lines are left out), new `crash-*.log`
   files, and the files the run wrote to MO2's Overwrite, new or rewritten, by folder. `ShaderCache/`,
   `SKSE/Plugins/CommunityShaders/` and `textures/water/flowmaps/` (Unified Water's flowmap, 100 MB) are caches: new
   files there are expected.

The verdict is **failed** without a main menu, with a plugin that didn't load, or with a crash log; **warnings**
with a log error, new files in Overwrite outside the caches, or a game that had to be ended; **passed** otherwise.
Reports are kept in `.sovngarde/game-tests/`, the 20 newest per profile. It doesn't enter the world: the
in-world test below does.

CLI: `sovngarde test [--candidate] [--json]`. MCP: `test_game`. The app: a "Startup test" panel on the Ready
screen while a release candidate exists (`test_game`, `cancel_game_test`, `last_game_test`; phases on
`sovngarde://game-test`). While it runs, the Play buttons wait and the top-bar pill says "Testing". Each finding
opens its log (`open_game_log`, only files in SKSE's log folder) or Overwrite.

### The in-world test

A throwaway game in a hidden copy of the build's profile (`SovngardeTest`), with test-only tools (AutoTest,
PapyrusUtil, ConsoleUtil, Start On Save, COC On Load). When Community Shaders' shader cache is out of date (its
`ShaderCache\Info.ini` doesn't match the installed version and features), a first start stays at the main menu
until the shaders are compiled, the way the startup test waits, and the report gives the compile time. COC On
Load starts a new game in Riverwood with no intro. AutoTest visits 12 places and 4 NPCs (with screenshots) on its
own. After a crash or a freeze, Sovngarde marks that
stop and starts a new game again; AutoTest goes on with the rest. Then one start makes a save, and one more loads
it. Without a screen on, the NPC stops are left out: each screenshot takes minutes and saves nothing. A small
test plugin answers first-run prompts (Survival Mode's), since a message box pauses the tour. At the
end the game and MO2 are closed, Overwrite is cleaned, MO2 goes back to its profile and the test
profile is removed. Full design, findings and the verdict: [WORLD_TEST.md](WORLD_TEST.md).

CLI: `sovngarde test --world [--candidate] [--json]`. MCP: `test_game` with `world: true`. The app: an
"In-world test" panel under the startup test (`test_world`, `last_world_test`, `open_world_shots`,
`cancel_game_test`; progress on `sovngarde://world-test`). One game test runs at a time; the Play buttons wait
while it runs.
