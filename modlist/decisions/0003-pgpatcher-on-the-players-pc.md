# 0003. Run PGPatcher on the player's PC, through MO2, for each profile

- **Status:** accepted
- **Date:** 2026-12-07
- **Summary:** Sovngarde downloads PGPatcher, runs it through MO2 with no clicks after the mods are installed, and
  keeps one output mod per profile: one for the installed list (`Default`) and one for the release candidate
  (`Curation`).

## Context

The owner wants the PBR set the old list used ([../research/pbr.md](../research/pbr.md)). Almost every mod in it
needs PGPatcher: Faultier's page says that without a run "most of it won't show up in the game". PGPatcher reads
the whole load order and writes patched copies of the winning meshes and a plugin. Its output depends on each
player's exact mods, and it is built from other authors' meshes, so the list can't ship it. It is the list's first
generator, and CONFLICTS.md ("Generated outputs") asks for a record.

What PGPatcher 2.5.0 does, from its source [R]:

- `--autostart` skips the launcher and regenerates the output from scratch. It reads `cfg\settings.json` next to
  `PGPatcher.exe` and logs to `log\PGPatcher.log` there.
- It reads MO2's instance and the selected profile's `modlist.txt`, and refuses to run outside MO2's virtual file
  system.
- It refuses to run while its output mod is enabled (a critical error).
- At the end it logs "PGPatcher took N seconds to complete", then shows a completion window that waits for OK or
  Retry. A critical error shows a "Critical Error" box and exits with code 1.
- Its update cache lives in the output folder.
- Releases are on GitHub (`PGPatcher-2.5.0.zip`, 99 MB), GPL-3.0.

What the old list learned running it unattended [O]: through MO2's `moshortcut`, with the output disabled first;
MO2's "start Steam?" question had to be answered in `[DialogChoices]`; the completion window's OK is a pane UI
Automation can't click, so the window is closed instead; a full run fit in its 10-minute timeout and wrote 15,592
files.

## Options considered

- **Run it on the player's PC during install.** Like the cleaning ([0002](0002-clean-official-plugins.md)). Costs
  minutes per install and per list update, and app work. Gives every player the output of their own load order.
- **Ship the output.** Built on the curator's PC, it would hold copies of many authors' meshes: redistribution,
  ruled out by CRITERIA.md point 9. It also wouldn't match a player who adds a mod.
- **Do without.** Leaves out Faultier's, Tomato's, TomatoRim's and the PBR trees, grass and plants: most of the
  look the owner asked for.

## Decision

Run it on the player's PC. The same core function serves both profiles; only the profile and the output folder
change.

### Where it lives

- `<workspace>\Tools\PGPatcher\`, like `Tools\SSEEdit`. Not an MO2 mod: it isn't in the load order, and its `cfg`
  and `log` folders are real folders, not Overwrite.
- Downloaded by Sovngarde from PGPatcher's GitHub release, which the app pins by URL, size and BLAKE3. No Nexus
  account needed. A changed file stops the install.

### One run, step by step

1. **Preconditions.** The game isn't running. MO2 is closed the way its close button does, as Play does with
   another profile.
2. **Select the profile** in `ModOrganizer.ini` (`Default` or `Curation`).
3. **Register the tool** in `ModOrganizer.ini`: a "Sovngarde PGPatcher" executable (`PGPatcher.exe`, arguments
   `--autostart`), and "no" for MO2's Steam question in `[DialogChoices]`. `mo2::configure` keeps both.
4. **Write `cfg\settings.json`:** the Stock Game as the game folder, MO2 as the mod manager with this instance and
   its loose file order, the profile's output folder, no zip, and the patchers the list names.
5. **Turn the profile's output mod off** in its `modlist.txt`.
6. **Start it:** `ModOrganizer.exe "moshortcut://:Sovngarde PGPatcher"` (`spawn_detached`, as Play). Root Builder
   copies the root files as it does for the game.
7. **Watch the log.** Its step lines feed the progress: the phase (reading the mods' files, loading meshes, patching
   meshes, checking textures, saving) and PGPatcher's own count go into `.sovngarde\pgpatcher\<profile>.live.json`
   with the start time, which the Mod list stage reads each second. A run that stops keeps that file with the reason;
   a finished one removes it. On "PGPatcher took N seconds to complete", close the
   completion window by code (`WM_CLOSE`). On a `[critical]` line, keep the message, close the "Critical Error"
   box the same way, and fail. If the log stops changing for 10 minutes, end PGPatcher and fail.
8. **Wait for PGPatcher and MO2 to exit.** MO2 saves its profile on exit, so the next edits wait for it.
9. **Turn the output on,** at the highest priority, and add its plugins at the end of `plugins.txt` and
   `loadorder.txt`.
10. **Record the run** in `.sovngarde\pgpatcher\<profile>.json`: PGPatcher's version, the settings, the inputs'
    fingerprint, the time, the file count, and the log's warnings and errors.

The inputs' fingerprint: PGPatcher's version, the settings, and the profile's `modlist.txt` and `plugins.txt` with
the output's own lines left out. A different fingerprint means the output is out of date.

### The patchers

The list names them in `[pgpatcher]`; the lab runs the same six (`pgpatcher::DEFAULT_PATCHERS`). PGPatcher's own
names, from its options window:

- **TruePBR**: points meshes at the PBR texture sets the mods ship.
- **Parallax** and **Complex Material**: set up meshes for the height maps and environment masks the mods ship.
- **Upgrade Parallax to Complex Material** (`parallax-to-cm`): turns parallax textures into complex material ones.
- **Fix Vanilla Subsurface Scattering** (`fix-sss`): the game's skin-like materials get subsurface scattering that
  Community Shaders draws. 15 such textures in the lab.
- **Add Hair Flow Map** (`hair-flow-map`): hair meshes get flow maps for Community Shaders' Hair Specular. Vanilla
  Hair Flow Maps (mod 149011) ships them for the base game's hair; 365 meshes in the lab point at them.

With all six on, the lab's run of 2026-12-07 took 44 seconds by PGPatcher's count and wrote 16,134 files, with 2,478 TruePBR
entries and one warning (a voice file with a non-ASCII name in the game's own archive).

### The installed list (`Default`, every player)

- **Output mod:** `Sovngarde PGPatcher`.
- **When:** the `modlist` step, after the mods, the load order and the list settings, when the list has
  `[pgpatcher]` and `Default`'s output is out of date. A list update with any mod change runs it again. When the
  mods are all in and only the output is out of date, the step runs PGPatcher alone. When the output is current,
  the step puts it back on top, since placing the list's mods moves them above it.
- **PGPatcher itself** downloads in the same step, from the pinned GitHub release, without another yes: the list
  asks for it, as it asks for SSEEdit.
- **A list without `[pgpatcher]`** (an older one, after an app update) turns `Default`'s output off and takes its
  plugins out of the load order. The folder stays.
- **What the player sees:** a row in the Mod list stage after the mods, shaped like the cleaning row: the step
  PGPatcher is on with its own count ("12,408 of 26,189 meshes") and the time so far, then the files it patched,
  the time, the TruePBR entries, its plugins and any warnings, in PGPatcher's words, with a credit and a link to
  its source. The rail says "Patching meshes with PGPatcher". There is no overall fraction: PGPatcher's phases
  don't take known shares of the run.
- **The list counts as up to date** only when the output is current. The Mod list stage counts as done once a run
  finished: an output made out of date by changes in MO2 doesn't send the player back.
- **If it fails:** the step stops with PGPatcher's message, and the stage asks for attention. The row says at which
  phase it stopped, that the mods are installed and that "Try again" runs only PGPatcher, with "Open PGPatcher's
  log". The game still starts; the Ready screen says the PBR textures are missing their patched meshes and offers
  "Run PGPatcher".
- **Mods the player changes in MO2:** the fingerprint differs (two small files). The row turns amber with "Run
  PGPatcher again", and the Ready screen shows an amber card with "Run PGPatcher". Play isn't blocked.

### The release candidate (`Curation`, the lab)

- **Output mod:** `Sovngarde PGPatcher (RC)`. Mod folders are shared, so each profile shows the other's output
  disabled, as it does with trial mods. Each profile enables only its own.
- **The curator** runs it with `curate pgpatcher` (MCP `curate_pgpatcher`), after `curate sort`: the run order
  stays LOOT, then PGPatcher. It prints the time, files, TruePBR entries, warnings and errors.
- **Play release candidate and the startup test** should check `Curation`'s fingerprint first and run PGPatcher
  when it's out of date. Not built yet: the curator runs `curate pgpatcher` before testing, and `modlist lint` warns
  when the lab's output isn't current with the list's patchers.
- **Promoting:** `[pgpatcher]` in `modlist.toml` names PGPatcher's version and the patchers, written by hand for now
  (`curate order` doesn't write it). Never the output.
- **The one-click check** (`curate diff`) leaves both outputs out of the mod comparison. Comparing the files
  `Default`'s run wrote with the lab's isn't built yet: check `.sovngarde\pgpatcher\Default.json` against
  `Curation.json` (files, TruePBR entries) by hand.

## Consequences

- **Saves:** PGPatcher's plugin only gives meshes their materials. A run doesn't change what a save stores.
- **The manifest and the installer:** schema 4, with `[pgpatcher]` (`version`, `patchers`); the list needs Sovngarde
  0.1.6 or newer, the first that pins PGPatcher 2.5.0. `modlist lint` fails when the list's version isn't the app's.
  `ProgressPhase` gains `pgpatcher`.
- **Time and disk:** each install and each list update with mod changes adds a run. The old list's fit in 10
  minutes [O]; this list's took 44 seconds in the lab, plus MO2's start and close.
- **Other mods:** texture mods that need PGPatcher are allowed from now on. Prepatched meshes and Auto Parallax
  aren't needed. A second generator (Landscape Fixer, DynDOLOD) needs its own record.

## Confirmation

- After the `modlist` step, `.sovngarde\pgpatcher\Default.json` matches the profile, `Sovngarde PGPatcher` is
  enabled last, and its plugins close `plugins.txt` (but `PGPatcher.esp`, which goes right
  after the other masters: it is flagged as one, and MO2 moves it there).
- The startup test on the candidate passes with `Sovngarde PGPatcher (RC)` enabled, and Overwrite stays empty.
- No PGPatcher window is left open after a run, and nobody clicked one.

## Revisit when

- PGPatcher gets a mode with no completion window, or a command-line program that handles plugins.
- A run takes far longer than the lab's, on a player's PC.
- PGLite (PGPatcher's runtime version) can replace the offline run.

## Evidence

- [../research/pbr.md](../research/pbr.md): the PBR set, and why it needs PGPatcher.
- PGPatcher's source: `PGPatcher/src/main.cpp` (arguments, autostart, completion window),
  `PGLib/include/PGParams.hpp` (settings), `PGLib/src/PGModManager.cpp` (MO2 profile, output check),
  `PGPatcher/include/GUI/WXLoggerSink.hpp` (critical errors), on GitHub, 2.5.0.
- The old list's `tools/mo2-run.ps1`, its AGENTS.md pitfalls and its changelog for 2026-11-03.
