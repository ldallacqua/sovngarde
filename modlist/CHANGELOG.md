# Changelog

Each version says whether it's safe for an existing save. Changes are marked **Added**, **Updated**, **Moved**,
**Removed**, **Fixed** or **Changed** (settings), with the review's results under each one. How to write an entry:
"Write the changelog" in [../docs/curation/MANIFEST.md](../docs/curation/MANIFEST.md).

## 0.4.0 (2026-12-05): new game required

Lighting made for Community Shaders: Lux for interiors, Lux Orbis for towns, Lux Via for roads, Lux CS, CS Light
and Embers XD. 16 new files, 2.65 GB; the list is now 3.21 GB. Bethesda's dirty plugins are now cleaned on the
player's PC. The manifest says `savesFrom = "0.4.0"`. Research:
[lighting.md](research/lighting.md).

- **Added, new Lighting section** (between Shaders and Interface): Lux Via 2.2
  ([Nexus 63588](https://www.nexusmods.com/skyrimspecialedition/mods/63588), file 490662) with its meshes update,
  plugin update and resources plugin update, and its patch hub ([Nexus 116722](https://www.nexusmods.com/skyrimspecialedition/mods/116722),
  file 490655); Lux 7.0 ([Nexus 43158](https://www.nexusmods.com/skyrimspecialedition/mods/43158), file 649989) with
  its 7.1 plugin update and its patch hub 7.2 ([Nexus 113002](https://www.nexusmods.com/skyrimspecialedition/mods/113002),
  file 810478); Lux Orbis 4.5 ([Nexus 56095](https://www.nexusmods.com/skyrimspecialedition/mods/56095), file
  567228) and its patch hub 4.7 ([Nexus 114169](https://www.nexusmods.com/skyrimspecialedition/mods/114169), file
  695720); Lux CS 2.6.0 ([Nexus 153919](https://www.nexusmods.com/skyrimspecialedition/mods/153919), file 785223);
  CS Light 2.0.1 ([Nexus 138443](https://www.nexusmods.com/skyrimspecialedition/mods/138443), file 756910); First
  person magic hand light fix 1.0.0 ([Nexus 142757](https://www.nexusmods.com/skyrimspecialedition/mods/142757),
  file 598605); Embers XD 3.3.0 ([Nexus 37085](https://www.nexusmods.com/skyrimspecialedition/mods/37085), file
  821729). Why: the lighting Community Shaders lists use most; Lux CS is the only way to convert Lux to it.
  - **Files:** each update sits right above its main file. Lux CS 2.6.0 is older than Community Shaders 2.0.
  - **Installer:** FOMODs with the lab's recorded choices, in each mod file. Lux Orbis hides its 109
    vanilla-path meshes (`hide`), as Lux CS's page says. The taste choices: CS Light's dim potions and regular soul
    gems, Lux CS's Default templates, Embers XD's Community Shaders flames with subtle smoke.
  - **Conflicts:** Lux Via's light plugin wins over 7 USSEP navmeshes and 1 of HearthFires around the bridges it
    rebuilt, on purpose. Lux Orbis CS wins over Lux Orbis on 479 references. Lux's Farmer patch wins over Embers
    XD's Goldenhills Plantation patch on 4 fires. Embers XD wins over Particle Patch on 14 fire meshes, and the hand
    light fix on 16 hand meshes. Details in each mod file.
- **Added to Foundation:** Light Placer 5.2.0 ([Nexus 127557](https://www.nexusmods.com/skyrimspecialedition/mods/127557),
  file 845452), its 1.5.97 DLL. **Added to Shaders:** ISL Helper SKSE 1.0.6
  ([Nexus 179132](https://www.nexusmods.com/skyrimspecialedition/mods/179132), file 804622). Why: Lux CS and CS
  Light place lights with Light Placer, and ISL Helper gives every light inverse square falloff.
- **Changed, particles** (`particles`, a setting the list always makes): `iMaxDesired = 10000` under
  `[Particles]` in SkyrimPrefs.ini, as Embers XD asks. Every game preset has 750.
- **Load order:** LOOT (masterlist v0.29) with the list's first rule: `Lux Orbis.esp` after `Lux Via -
  plugin.esp`, as Lux Via's author asks (`modlist/loot/userlist.yaml`). A second sort changes nothing.
- **Plugins:** 58 of the list's own: 5 full and 53 light, after the base game and the Anniversary plugins.
- **Changed, Bethesda's plugins are cleaned** ([decision 0002](decisions/0002-clean-official-plugins.md)): the
  `modlist` step cleans 43 of the 44 official plugins LOOT finds dirty (the four masters and 39 Creation Club
  plugins) with SSEEdit 4.1.5f's Quick Auto Clean, on the player's PC, into the mod "Sovngarde Clean Masters" at the
  lowest priority. The Stock Game stays as it is. About 8 minutes, once. SSEEdit (31 MB) comes from xEdit's GitHub
  release.
  - **What it changes:** it removes records identical to their master (`Update.esm` 334, `Dawnguard.esm` 766,
    `HearthFires.esm` 221, `Dragonborn.esm` 82, a Creation Club plugin 0 to 117) and turns deleted references into
    disabled ones (`Update.esm` 92, `Dawnguard.esm` 82). Deleted navmeshes stay: SSEEdit can't fix them.
  - **LOOT:** with the cleaned copies, it flags only `cceejsse005-cave.esm`, which SSEEdit leaves as it is.
  - **Checked:** each copy counts only when its BLAKE3 is the one in `[clean]`. Two lab runs wrote the same bytes.
    The in-world test passed on the release candidate with the cleaned copies: 16 of 16 stops, save and load, no
    crash log.
- **Needs:** Sovngarde 0.1.5 or newer (`minAppVersion`), which cleans Bethesda's plugins (manifest schema 3).
- **Saves:** a new game. Lux, Lux Orbis and Lux Via add references and change cells, which a running save may have
  stored, and no old save was tested with them.
- **Not tested:** the look by eye (the owner left it to the curator), Lux CS without Community Shaders' HDR, an
  existing save. CS Light 2.0.2 came out on 2026-12-05, after the lab work; the list keeps the tested 2.0.1, which
  Nexus has archived (still downloadable by id).

## 0.3.2 (2026-12-05): safe for saves from 0.2.0 on

Fixes the freeze at Riverwood bridge. No mod changes. The manifest still says `savesFrom = "0.2.0"`. Research:
"2026-12-05" in [community-shaders.md](research/community-shaders.md).

- **Fixed, the game froze at Riverwood bridge.** NGIO 2.3.1 turns on grass on cliffs by default, and it deadlocks
  the game there: the window stops answering. The list now sets `SKSE/Plugins/GrassControl.ini` `[RayCastConfig]`
  `Grass-cliffs-enabled = false`.
  - **Found by:** the in-world test, in the release profile (0.3.1) and the candidate. Dumps of the hang show the
    main thread waiting forever and an NGIO grass worker blocked in its cliff code.
  - **Tested:** the bridge froze in 9 of 9 runs with NGIO's defaults. It passed with NGIO off, and with grass on
    cliffs off. Then the full in-world test passed: 16 of 16 stops, save and load, no crash log.
- **Fixed, NGIO asked about ray cast warnings at every start.** Its message box waits for a key, and the game
  waited with it. NGIO saves the answer in `GrassControl.ini`, but Sovngarde rebuilds the list's copy of that file
  at every Play. The list now writes the answer: `[Debug] Asked-Enable-Raycast-Warning = true` and
  `[RayCastConfig] Ray-cast-error-message = true`, NGIO's default.
  - **Found by:** the in-world test froze at the first stop of every start once the list's copy counted. The owner
    saw the question; a key press let the test go on.
  - **Tested:** the full in-world test with the game in the background and no one at the keys: 16 of 16 stops,
    the save loaded, no crash log, 171 seconds.
- **Changed, grass distance** (`grass-distance`): only the game's distance. The "Far" choice (extended grass to
  100000, without a grass cache) crashed in NGIO and in Grass Optimizations, or sat 5 minutes at a stop, in the
  same tests. It comes back once the list ships a grass cache. A player who picked Far gets the game's distance.
  - The option now has one choice. Sovngarde 0.1.4 doesn't show such an option in the Game tab, and an update
    doesn't name it. Sovngarde 0.1.3 shows it with its one choice, "Game default".
- **Needs:** Sovngarde 0.1.3 or newer, as before. On a PC where MO2's Overwrite has an old `GrassControl.ini`, only
  Sovngarde 0.1.4 makes the list's settings count: it moves that copy to `Backups/overwrite/`.

## 0.3.1 (2026-12-04): safe for saves from 0.2.0 on

The list's first settings: NGIO's grass distance and the number of trees that move in the wind, the two settings
0.3.0 couldn't ship. No mod changes. The manifest still says `savesFrom = "0.2.0"`. Format: "Options" in
[../docs/MODLIST.md](../docs/MODLIST.md).

- **Changed, new list settings** (`[[option]]` in `modlist.toml`). Sovngarde picks each one for the PC from the
  graphics preset and writes it at every Play. The player can pick another in the Game tab. A list update names
  the settings it adds or changes, and the Ready screen points to the Game tab after it.
  - **Grass distance** (`grass-distance`): "Far" sets `SKSE/Plugins/GrassControl.ini` `[GrassConfig]`
    `Extend-grass-distance = true`, `Overwrite-grass-distance = 100000`, `Overwrite-grass-fade-range = 0`,
    `DynDOLOD-Grass-Mode = 0`, the simplest setup from Grass Optimizations' page. "Game default" writes NGIO's own
    defaults (false, -1, -1, 0). Auto picks Far, and Game default on the Low preset. The file goes into the mod
    "Sovngarde List Settings", above the list's mods. NGIO's archive has no `GrassControl.ini`; NGIO fills in its
    other settings on the first start.
  - **Trees in the wind** (`swaying-trees`): `SkyrimPrefs.ini` `[Trees] uiMaxSkinnedTreesToRender`, 200 ("Many",
    the tip on Tree Wind's page) or the game's 40. Auto picks Many, and the game's 40 on Low. Tree Wind itself
    stays off until turned on in the Community Shaders menu.
- **Needs:** Sovngarde 0.1.3 or newer (`minAppVersion`), which reads list settings. An older app says the list
  waits for a Sovngarde update.
- **Lab:** the `Curation` profile had lost NGIO's `GrassControl.ini`, so 0.3.0's in-world tests most likely ran
  with the game's grass distance. Play on `Curation` now writes the candidate's settings, so the next test runs
  with them.
- **Tested:** the manifest checks and Sovngarde's tests (writing the settings, a mod that saves its INI in place,
  the base copy from another mod, keeping the mod's place, removing it, the update notes). Not yet tested in game.

## 0.3.0 (2026-12-04): safe for saves from 0.2.0 on

Community Shaders 2.0 with the features its page recommends, the engine fixes it needs, and Crash Logger. 24 new
files, 533.8 MB for the whole list. The manifest says `savesFrom = "0.2.0"`: a save made on 0.2.0 or 0.2.1 keeps
working. Research: [community-shaders.md](research/community-shaders.md) and
[crash-logger.md](research/crash-logger.md).

- **Added to Foundation:** SSE Engine Fixes 7.0.20 ([Nexus 17230](https://www.nexusmods.com/skyrimspecialedition/mods/17230),
  file 725753) and its preloader 7 (file 725261), powerofthree's Tweaks 1.18.0
  ([Nexus 51073](https://www.nexusmods.com/skyrimspecialedition/mods/51073), file 839485), SSE Display Tweaks 0.5.25
  ([Nexus 34705](https://www.nexusmods.com/skyrimspecialedition/mods/34705), file 797175) and Crash Logger 1.27.0
  ([Nexus 59818](https://www.nexusmods.com/skyrimspecialedition/mods/59818), file 825684). Why: engine bug fixes
  that Community Shaders needs, small engine tweaks, display fixes Sovngarde tunes to the screen, and a log when
  the game crashes.
  - **Files:** each has a 1.5.97 build. Engine Fixes and powerofthree's Tweaks ship one DLL per game version.
    Crash Logger 1.28.0 is quarantined on Nexus, so the list takes 1.27.0.
  - **Installer:** Engine Fixes and powerofthree's Tweaks are FOMODs, choice `SSE v1.5.97 ("Special Edition")`.
    The preloader is plain and goes next to `SkyrimSE.exe` (`game_root`). The others are plain.
  - **Conflicts:** no file in common with any other mod.
- **Added to Fixes:** Particle Patch 1.4.6 ([Nexus 65720](https://www.nexusmods.com/skyrimspecialedition/mods/65720),
  file 790711) and Assorted Mesh Fixes 0.148
  ([Nexus 32117](https://www.nexusmods.com/skyrimspecialedition/mods/32117), file 825109). Why: better particle
  effects, and hundreds of broken meshes fixed.
  - **Installer:** Particle Patch is a FOMOD: BSA, plugin "Particle Patch", light shafts on, fake glow as particle
    light, custom textures on. The last two are taste: the owner decides. Assorted Mesh Fixes is plain.
  - **Conflicts:** Assorted Mesh Fixes wins over USSEP on 114 meshes and over Particle Patch on 21, on purpose.
    Particle Patch's BSA wins over USSEP's on 38 meshes; whether they carry USSEP's fixes is not verified.
- **Added, new Shaders section** (between Fixes and Interface): Community Shaders 2.0.2
  ([Nexus 86492](https://www.nexusmods.com/skyrimspecialedition/mods/86492), file 849117), Terrain Helper 1.1.0
  ([Nexus 143149](https://www.nexusmods.com/skyrimspecialedition/mods/143149), file 795969), No Grass In Objects
  2.3.1 ([Nexus 42161](https://www.nexusmods.com/skyrimspecialedition/mods/42161), file 848975) and 14 feature
  files: Upscaling, Advanced Skin (beta), Hair Specular, Screen Space GI, Skylighting, Wetness Effects, Terrain
  Blending, Terrain Variation, Grass Optimizations, Post Processing, Exponential Height Fog, Physical Sky (beta),
  Procedural Aurora and Tree Wind. Why: modern light and shading, set up the way Community Shaders recommends.
  - **Installer:** plain archives. The features sit above Community Shaders, as their pages ask.
  - **Conflicts:** no Community Shaders file conflicts with another mod.
  - **Settings:** the shipped defaults. Community Shaders applies its "Default Physical Sky" pack on the first
    start. Sovngarde writes the upscaling and frame rate settings at every Play. Tree Wind is off until turned on
    in the menu.
  - **Not shipped yet:** the lab's NGIO grass distance (`GrassControl.ini`) and Tree Wind's
    `uiMaxSkinnedTreesToRender=200`. The manifest can't ship list files or INI settings yet.
- **Load order:** LOOT (masterlist v0.29) put `Particle Patch.esp` and `TerrainHelper.esp` after `SkyUI_SE.esp`
  and before `Alternate Start - Live Another Life.esp`. No rule needed. A second sort changes nothing.
- **Plugins:** 5 of the list's own: 3 full and 2 light, after the base game and the Anniversary plugins.
- **Needs:** Sovngarde 0.1.2 or newer (`minAppVersion`), which checks the Visual C++ 2022 runtime. Community
  Shaders, Crash Logger, NGIO, Terrain Helper and Display Tweaks link to it; 14.40 or newer.
- **Tested** on the release candidate (`Curation`):
  - 2026-12-03: startup test, the main menu in 17 s; the first start compiles the shaders (2 min 15 s).
  - 2026-12-04, run 9 (the owner, game in front): the in-world test, 16 of 16 stops, the save loaded.
  - 2026-12-04, with Crash Logger: the startup test (8 of 8 SKSE plugins loaded) and the in-world test, 16 of 16
    stops, the save loaded. SKSE logs that Crash Logger's `msdia140.dll` isn't a plugin, which is expected.
- **Known:** `CommunityShaders.log` has one error, "Legacy FullScreenBlur stage-count opcode contexts do not
  match", so the menus' background blur is off. The game runs. Crash Logger and powerofthree's Tweaks write their
  INIs into Overwrite on the first start, and Community Shaders its shader cache; all three are expected.
- **Not tested:** an existing 0.2.x save loaded with 0.3.0; the graphics by eye on other cards and screens.
- **Older files on Nexus:** when the manifest was built, Nexus listed Community Shaders, Crash Logger, Grass
  Optimizations, Physical Sky, Procedural Aurora, Skylighting and Wetness Effects files as `OLD_VERSION`. Newer
  files came out after the lab work. Crash Logger's newer file is quarantined; the others are for the next
  version, after their own review.

## 0.2.1 (2026-12-02): safe for existing saves

The list's mods in four sections, shown as MO2 separators. No mod, file or plugin changes.

- **Changed:** `modlist.toml` groups the mods in sections: Foundation (Address Library, BEES, BEES Papyrus
  Scripts), Fixes (USSEP), Interface (SkyUI) and Gameplay (Live Another Life). The `modlist` step writes a
  separator under each section's mods; SKSE64 sits in Foundation. Same priority order as 0.2.0.
- **Load order:** unchanged.
- **Verified:** the `modlist` step added the four separators to `Default` on the real install without downloads.
  MO2 shows them, the mods keep their order, and `plugins.txt` is unchanged.

## 0.2.0 (2026-12-02): new game required

A new start for every character, and the base bug-fix patch it needs.

- **Added:** Unofficial Skyrim Special Edition Patch (USSEP) 4.2.5b
  ([Nexus 266](https://www.nexusmods.com/skyrimspecialedition/mods/266), file 209150), after BEES. Why: fixes
  thousands of bugs in the base game and its DLCs, and Live Another Life needs it.
  - **Files:** the last file before the Anniversary Edition, built for the 1.5.97 masters the Stock Game has. Newer
    files need 1.6.1130+ or 1.7.99+ ([decision 0001](decisions/0001-ussep-version.md)). Archived on Nexus.
  - **Installer:** plain archive.
  - **Conflicts:** no file in common with any other mod. No record conflicts with the list, except Live Another
    Life's on purpose.
  - **Not covered:** the Anniversary Edition's Creation Club content. USCCCP needs USSEP 4.3.9, so it stays out.
- **Added:** Alternate Start - Live Another Life 4.1.4
  ([Nexus 272](https://www.nexusmods.com/skyrimspecialedition/mods/272), file 175926), on top of the list. Why: start
  a new game as one of many lives instead of the Helgen cart ride.
  - **Files:** the last file before the Anniversary Edition; its readme asks for 1.5.97 or greater and USSEP 4.2.4
    or greater. 4.2.6a needs 1.7.99 and USSEP 4.3.9. Archived on Nexus.
  - **Installer:** plain archive.
  - **Conflicts:** wins over USSEP on MQ101 and MQ102, on purpose (USSEP is its master). No other mod edits the
    Abandoned Prison cell or the Helgen quests. No loose copies of its quest scripts.
  - **Settings:** its own INI turns off the leftover Helgen tutorials. It needs subtitles on; the list's
    `subtitles` tweak is on.
- **Load order:** LOOT (masterlist v0.29) put `Unofficial Skyrim Special Edition Patch.esp` first among the list's
  plugins and `Alternate Start - Live Another Life.esp` after `SkyUI_SE.esp`. No rule needed.
- **Plugins:** 3 of the list's own, all full, after the base game, the Creation Club plugins in `Skyrim.ccc` and the
  17 other Anniversary plugins (on in every profile since this version's lab work).
- **Tested:** the owner started a new character on the release candidate on 2026-12-02 (`skse64.log`: data loaded,
  new game, no errors), and gave the go-ahead.
- **Not tested:** save and reload; each of the starts.
- **Verified:** the `modlist` step installed both mods into `Default` from the lab's archives. The same files as in
  the lab, the same plugins and load order. In MO2's priority USSEP sits under SkyUI, not above it as in the lab;
  they share no files, so nothing changes.

## 0.1.0 (2026-11-29): first version, new install only

The starter list: the smallest list that exercises the installer (a Nexus Premium download, extraction, MO2 mod
folders, the load order). SKSE 2.0.20 itself comes from the `skse` step, not from the list.

- **Added:** Address Library for SKSE Plugins 13 ([Nexus 32444](https://www.nexusmods.com/skyrimspecialedition/mods/32444),
  file 795954). SKSE plugins find game code through it; BEES and SkyUI need it. The "All in One" file covers every
  game version up to 1.7.104, 1.5.97 included.
- **Added:** Backported Extended ESL Support (BEES) 1.4 ([Nexus 106441](https://www.nexusmods.com/skyrimspecialedition/mods/106441),
  file 795184). Lets 1.5.97 load the Anniversary Edition's Creation Club plugins.
- **Added:** BEES Papyrus Scripts 1.4 (Nexus 106441, file 795185). Scripts the Anniversary content calls that 1.5.97
  lacks.
- **Added:** SkyUI 6.11 ([Nexus 12604](https://www.nexusmods.com/skyrimspecialedition/mods/12604), file 749043). PC
  menus and the Mod Configuration Menu.
- **Load order:** `SkyUI_SE.esp`, after the base game and every Creation Club plugin in `Skyrim.ccc`.
- **Installed** on the owner's game on 2026-11-29, which then started through Sovngarde's Play button.
- **Not reviewed with the curation process,** which was written after this version: no conflict review or test
  protocol was run. The next health review covers it.
