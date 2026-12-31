# Community Shaders and its features

Checked 2026-12-02. Question: the owner asked to install the mods of the old list's Community Shaders setup
([skyrim-modlist-decisions](https://github.com/ldallacqua/skyrim-modlist-decisions), `list/mods.csv`, section
"Shaders"), updated to Community Shaders 2.0. That means every feature its page recommends, Display Tweaks, and
the base plugins they need. Relevant parts of the list: SKSE, Address Library, BEES, USSEP.

Sources:

- [R] The Nexus pages, file lists and descriptions, read with `sovngarde curate info|files|describe`.
- [R] The 23 downloaded archives: FOMOD configs, INIs, plugin headers and DLL exports, read from the files.
- [R] Community Shaders' `Presets/README.md`, and the "Default Physical Sky" pack.
- [R] The NGIO source on GitHub (`DwemerEngineer/No-Grass-In-Objects-NG`, `src/Config.cpp`, `src/Util.cpp`,
  `include/GrassControl/Config.h`, main branch on 2026-12-02).
- [R] The Upscaling source (`community-shaders/skyrim-community-shaders`, `src/Features/Upscaling.h`, dev branch).
- [O] The old list's decisions 0006 (Community Shaders) and 0014 (Grass Optimizations without a cache).

Marks: [R] read in the source, [O] the old list's experience, [S] secondhand.

## Takeaway

- Community Shaders 2.0.2 supports 1.5.97. It needs Address Library and Engine Fixes. Its page strongly recommends
  Crash Logger and Assorted Mesh Fixes [R].
- 2.0 builds several old features into the core (Light Limit Fix with Inverse Square Lighting, Tree Wind's engine,
  …). The separate feature files now only switch a feature on. Old feature overrides are no longer read [R].
- Post Processing and Effects 11 are two exclusive pipelines. We take Post Processing, which Physical Sky needs.
  HDR and Effects 11 stay out: the owner found them buggy before [O].
- With Physical Sky, Exponential Height Fog, Skylighting and Post Processing installed, Community Shaders applies
  the "Default Physical Sky" pack the first time it starts. That pack turns those features on [R].
- The menu key is END [R]. The first launch compiles shaders, with "Compiling Shaders" shown top left. The cache
  lands in `Data/ShaderCache`, which is MO2's Overwrite [R].
- Engine Fixes, powerofthree's Tweaks and Particle Patch are FOMOD installers. They were installed by hand in the
  lab first. Since 2026-12-04 Sovngarde runs FOMOD installers: `curate install --choices` with the choices below
  gave the same files, byte for byte, and the manifest can record them (`kind = "fomod"`). No longer a blocker.
- Crash Logger 1.28.0 is quarantined on Nexus ("This file has been quarantined and is not available for
  download"). It is not installed.

**Recommendation:** all 23 files below, in three sections: Foundation (the base plugins), Fixes (mesh fixes) and a
new Shaders section between Fixes and Interface.

**Needs the owner's decision:**

- Crash Logger 1.27.0 (file 825684, 7.2 MB) instead of the quarantined 1.28.0: a new download, so it needs a yes.
- The subjective Particle Patch choices (custom textures, fake glow as particle light) are on for the test.

**Downloaded (owner's yes on 2026-12-02, 24 files approved, 23 downloaded):**

| Mod | Nexus mod / file | Version | Size | MD5 (Nexus lists it for the file) | BLAKE3 |
|---|---|---|---|---|---|
| Community Shaders | 86492 / 849117 | 2.0.2 | 74,197,109 bytes | `4a5de21920322e4e40e69ff59ce88667` | `280118a04f57d9a20bb885125dce72792cbb27c9454f15e610c50a5cb27985ea` |
| Upscaling - Community Shaders | 156952 / 758189 | 1.4.0 | 41,009,503 bytes | `238124eadcba51f4ad8e431aa50e9df3` | `eaf15f129e6d0cc0cbf5e203539a86bb1d67e21bbcfe116c60bad0c721ecb0b4` |
| Advanced Skin - Community Shaders (BETA) | 187347 / 847411 | 0.3.0 | 1,317,234 bytes | `5049bb1e12de99c98c97c6d6b38452a7` | `6a3a7a4a42b27512b17e289ec4e44422e903a89c08e19f1c1fdc655c70d73213` |
| Hair Specular - Community Shaders | 149011 / 847430 | 1.1.3 | 166,122 bytes | `5f42ca9d6571bfa5b03c4e5e3fa134ed` | `384b107c712d0ec1007d03c69816d94013a7fa283f8d42734b8b2d50a3808ffa` |
| Screen Space Global Illumination (SSGI) - Community Shaders | 130375 / 847425 | 4.3.3 | 2,669,880 bytes | `e4238f803c81203162fda98b38a586e2` | `ce85581d86ea90fc1e55d3951babd9237f2165d9ebf82de9b15742e275ebac0f` |
| Skylighting - Community Shaders | 139352 / 847429 | 1.6.1 | 6,963 bytes | `80bd619222f4b8ec23d5370f7bd03029` | `96690931a11567226fc2b0507c71cd326194f6ed0f54129b61666e3224037576` |
| Wetness Effects - Community Shaders | 112739 / 847431 | 4.0.0 | 13,711 bytes | `daba9099904159d42803261c928cce4f` | `d345dd1e28aea80515fea721111cbe2543b99c4d6262f37243456c05e110afba` |
| Terrain Blending - Community Shaders | 157076 / 763935 | 1.2.0 | 604 bytes | `30405d998d08eaa89ffc7e20bbd180ef` | `068f55d255ecf419024011eac3cf631e65a6661e0e56303b5c608203aeeb051f` |
| Terrain Variation - Community Shaders | 148123 / 847426 | 1.3.0 | 4,752 bytes | `58d91af3334010c3006b369808479054` | `c7eb7ce0b2c47fe1772d8de828d1d2c71ead31f0f577232fbd284a7a3df09552` |
| Grass Optimizations - Community Shaders | 188628 / 847428 | 1.3.0 | 6,108 bytes | `8cb90332177d40e5fd4aa3e26540bbd7` | `c694451ab5381b12313a8ac5e1c8a6254fbdc87e58c12cdb2156af6185eba321` |
| Post Processing - Community Shaders | 180147 / 847413 | 1.0.0 | 1,114,402 bytes | `b2e057b91e9ace1aa0d23e614843ebd4` | `fc7e849462f16d366f2a55472b2a12e2b673a80c3e66640e7cddbdf71dd0b4ed` |
| Exponential Height Fog - Community Shaders | 180146 / 847417 | 2.0.0 | 18,522 bytes | `94e573628a215ca40f0b7083e8a965c2` | `80af550a4e98b51e094e70ba7c77d29485f24f40aa55fb8d09edfdef55686979` |
| Physical Sky - Community Shaders (BETA) | 199592 / 847418 | 0.2.0 | 10,638,853 bytes | `1d6669f737fbb81a2e5fc0c126cebb6a` | `d5d69868380c4e7df2be14ec62a9a87f9b5edb247dd600e0cfb5789ba9382eec` |
| Procedural Aurora - Community Shaders | 198979 / 847420 | 1.0.0 | 8,998 bytes | `aeb410e286b5f13ff5147f29039c5f70` | `6a00aa0ea7304691a16e2700be92eee40b2c0f758f389b67e7b7ec9f84852333` |
| Tree Wind - Community Shaders | 195280 / 847434 | 1.0.0 | 2,706 bytes | `85dad3d8b5d8abd167cba72c1fc510ad` | `86371ee2b27e1ed8db5dcf40f21c7b326f82a86e236461b7ab9f5b48ead9c6fe` |
| Terrain Helper | 143149 / 795969 | 1.1.0 | 9,132,248 bytes | `579c6df05a427e36d3314117c207d49d` | `113c646678df16c52a7559cd06653fe5849bd0a48dfb91b931a8783cbeeee035` |
| No Grass In Objects | 42161 / 848975 | 2.3.1 | 1,755,926 bytes | `53fddd576484d85dcd1a853e80ad632f` | `d5d320ddfe3a6ed89ca5e10cb3122b094b609d5fd80ccf252aec9cf46dd023e9` |
| Particle Patch | 65720 / 790711 | 1.4.6 | 182,391,569 bytes | `5215a748feaf68a739c7ff660816f14c` | `5235dc92e6ce24edfa25d7062c5c783f0705dd929e5cc5cdd00fc4795287ecdf` |
| Assorted mesh fixes | 32117 / 825109 | 0.148 | 38,954,491 bytes | `ea7eb1c70d989a0d9fd7512d3f35d866` | `c2217cb5a9106bd8acdeb1f0ebe5dd5d8cffed989bf28f842c9234f2f13f2a8f` |
| SSE Engine Fixes (skse64 plugin), main file | 17230 / 725753 | 7.0.20 | 7,973,497 bytes | `6560abfcfa947262b015a96ad19ffaf1` | `6540ec5c15c781f601c94fc9fbbf511cc8118bc767de3858da4d6e9644b026e1` |
| SSE Engine Fixes (skse64 plugin), preloader | 17230 / 725261 | 7 | 25,080 bytes | `e8cb73861ead2bc8966b295bfeb3363b` | `6baff7c42b68b11e5a7704283099564e1821e6269f3c8cd0313fbbfa56f3848f` |
| powerofthree's Tweaks | 51073 / 839485 | 1.18.0 | 8,547,003 bytes | `fe27201ead68029f3c0a7d5ed6ae2f89` | `4a179aff8238f7fd8d6b01f964ccd00da7aacc2ea535b6a361a682ff46714a32` |
| SSE Display Tweaks | 34705 / 797175 | 0.5.25 | 187,137 bytes | `70bfbd93142c4da802a2d64082c717a5` | `210eb57ed59e53a1b150527bb81a30c28490644151c2356cba93f25b63897c83` |

Total: 380,142,418 bytes (about 363 MB). Every MD5 is the one Nexus lists for its file.

- Upscaling's file has no exact size on Nexus, only kilobytes (40,048 KB), and Terrain Blending's has none. The MD5
  proves both. `curate get` was fixed for this on 2026-12-02.
- Terrain Blending is 604 bytes: an INI and two small shader files. Like every feature, its code is in
  `CommunityShaders.dll`; the file adds what the feature needs on top.

## Fit with this list

- **Game version:** every SKSE plugin has a 1.5.97 build [R].
  - Engine Fixes and powerofthree's Tweaks ship one DLL per game version. The FOMOD's "SSE v1.5.97" option was
    installed. These DLLs export only `SKSEPlugin_Query`, the 1.5.97 interface.
  - Community Shaders, NGIO, Terrain Helper and Display Tweaks ship one DLL for every version. They export both
    `SKSEPlugin_Query` and `SKSEPlugin_Version`.
- **Requirements:** Address Library and SKSE are in the list. powerofthree's Tweaks needs the Visual C++ 2022
  runtime: version 14.51 is on the owner's PC. Players will need a check (release blocker).
- **Plugin headers:**
  - `Particle Patch.esp`: light, header 1.70, form 44, masters Skyrim and Dawnguard. 10 records, all `EFSH`.
  - `TerrainHelper.esp`: light, header 1.71 (needs BEES, which the list has), form 44, no masters. One new `TXST`.
- **Record conflicts:** none. No other list plugin touches the 10 `EFSH` records or the `TXST`.
- **Asset conflicts** (loose files and BSA contents of the 30 enabled mods):
  - Assorted Mesh Fixes wins over USSEP's BSA on 114 meshes, on purpose: it includes USSEP's fixes (its credits).
  - Assorted Mesh Fixes wins over Particle Patch's BSA on 21 meshes, on purpose: Particle Patch's author says to
    let other mods overwrite it, and Assorted Mesh Fixes' FAQ says to pick the mesh you want.
  - Particle Patch's BSA wins over USSEP's BSA on 38 meshes (Chaurus eggs, Riften farmhouses, …), because its
    plugin loads after USSEP. Whether those meshes carry USSEP's fixes is not verified.
  - Particle Patch's loose custom textures win over 3 files of its own BSA, as its installer means.
  - No Community Shaders file conflicts with another mod.
- **Load order (LOOT, masterlist v0.29, 2026-12-02):** USSEP, SkyUI, Particle Patch, Terrain Helper, Alternate
  Start. A second sort changes nothing.
  - LOOT warns that the Engine Fixes preloader is missing. It isn't: the preloader sits in `Root/`, and Root
    Builder (copy mode) copies it next to `SkyrimSE.exe` when the game starts.
- **Plugin budget:** two light plugins, no full ones.
- **Save safety:** no new game needed to add them. Shaders and SKSE plugins don't write to the save.

## How each mod is installed

**Sections** (MO2 priority, highest first):

- Shaders (new, between Fixes and Interface): No Grass In Objects; the features (Tree Wind, Procedural Aurora,
  Physical Sky, Exponential Height Fog, Post Processing, Grass Optimizations, Terrain Variation, Terrain Blending,
  Wetness Effects, Skylighting, SSGI, Hair Specular, Advanced Skin, Upscaling); Community Shaders; Terrain Helper.
  The features go above the core, as their pages ask.
- Fixes: Assorted Mesh Fixes, USSEP, Particle Patch (lowest, as its author asks).
- Foundation: SSE Display Tweaks, powerofthree's Tweaks, the Engine Fixes preloader, Engine Fixes, then the
  existing BEES, Backported ESL, Address Library and SKSE.

**Plain archives** (`curate install`): Community Shaders, the 15 feature files, Terrain Helper, NGIO, Assorted
Mesh Fixes and Display Tweaks.

**FOMODs** (choices as step / group / option; reinstalled with `curate install --choices` on 2026-12-04, identical to
the hand installs):

- **Engine Fixes:** Main / DLL / `SSE v1.5.97 ("Special Edition")`. That copies `Required/` (`EngineFixes.toml`,
  `EngineFixes_preload.txt`, `EngineFixes_SNCT.ini`) and `SE/SKSE/Plugins` (DLL and PDB). The preloader file's
  `d3dx9_42.dll` goes to `Root/` in its own mod. The other file in that archive, a Vortex note, is left out.
- **powerofthree's Tweaks:** Main / DLL / `SSE v1.5.97 ("Special Edition")`. That copies `Required/` (the
  `po3_Tweaks` script and its source) and `SE/SKSE/Plugins`.
- **Particle Patch,** step Installation:
  - Installation Format / BSA (recommended);
  - Plugin Name / Particle Patch (recommended);
  - Light Shafts / Yes (recommended);
  - Fake Light Glow / Particle Light;
  - Remove Fake Glow / nothing;
  - Custom Textures / Yes.

  That copies `assets/bsa-beams`, `assets/tex` and `plugin`.

**Settings:**

- **NGIO:** `SKSE/Plugins/GrassControl.ini` in the NGIO mod, with the simplest setup from Grass Optimizations' page:
  `Extend-grass-distance = true`, `Overwrite-grass-distance = 100000`, `Overwrite-grass-fade-range = 0`,
  `DynDOLOD-Grass-Mode = 0`. The old list used 40000 [O]; the author now writes 100000 [R].
  - NGIO 2.3.1 fills in every missing setting and saves the file where it is, opened in place (`OPEN_EXISTING`).
    Under MO2 that is the mod's own file, so no second INI lands in Overwrite [R]. Not when NGIO starts before
    the list mod's copy exists: see "2026-12-05".
  - Shipped in list 0.3.1 as the option `grass-distance`. The file now lives in the mod "Sovngarde List Settings",
    above NGIO, and NGIO saves into that copy. Play sets the four values again each time.
- **Tree Wind:** the `Curation` profile's `SkyrimPrefs.ini` has `[Trees] uiMaxSkinnedTreesToRender=200` (was 40),
  the tip on Tree Wind's page. Shipped in list 0.3.1 as the option `swaying-trees`.
- **Engine Fixes:** the shipped `EngineFixes.toml`, unchanged. Its memory manager is on, so the preloader matters.
- **Display Tweaks:** the shipped INI, unchanged: VSync on, a 240 fps limit, and the display mode from
  `SkyrimPrefs.ini` (borderless, 3840×2160 on the owner's PC). Sovngarde now writes `SSEDisplayTweaks_Custom.ini`
  at every Play (see below).
- **Everything else** keeps its defaults until the owner tests in game. Corrected 2026-12-30: Tree Wind
  is on as soon as its file is installed, not off until turned on in the menu.

## Graphics settings (written by Sovngarde)

Sovngarde writes the player's upscaling and frame rate settings at every Play, into a generated mod both
profiles share (`crates/core/src/graphics.rs`; [PIPELINE.md](../../docs/PIPELINE.md), "Play"). The facts it
relies on:

- **Upscaling 1.4.0** keeps its settings under "Upscaling" in `SKSE/Plugins/CommunityShaders/SettingsUser.json`
  [R]:
  - `upscaleMethod`: 0 none, 1 TAA, 2 FSR, 3 DLSS (default). `upscaleMethodNoDLSS` is used without an NVIDIA card.
  - `qualityMode`: 0 Native AA, 1 Quality (default), 2 Balanced, 3 Performance, 4 Ultra Performance. There is no
    "Ultra Quality".
  - `presetDLSS`: 0 default, then the letters J, K, L and M.
  - `frameGenerationMode`: AMD FSR 3 frame generation (the archive ships `amd_fidelityfx_framegeneration_dx12.dll`).
    It needs windowed or borderless mode and a 120 Hz screen or faster; `frameGenerationForceEnable` skips the
    refresh check.
  - Reflex: `reflexLowLatencyMode`, `reflexLowLatencyBoost`, and an fps limit.
- **Settings layers:** code defaults, then Baseline packs (`Presets/<Pack>/Baseline/<Feature>.json`), then the
  user's own edits, saved as a delta in `SettingsUser.json`. Enabled Baseline packs are re-applied every launch.
  A list can ship its tuned look as a Baseline pack [R].
- **Display Tweaks:** `SSEDisplayTweaks_Custom.ini` next to the main INI overrides it, key by key [R].

## Not verified

- **The in-game test.** Only the start has run. On 2026-12-03 Claude started `Curation` with
  `sovngarde play --candidate` and read the logs, without touching the game:
  - The main menu came up 17 s after launch. All seven SKSE plugins loaded on 1.5.97. No crash, and closing the
    window quit cleanly.
  - The first launch compiled the shaders in 2 min 15 s ("Disk cache outdated"). Unified Water built its flow map
    and 45 worldspace caches in 5 s. It rebuilds them when the load order changes.
  - One error in `CommunityShaders.log`: "Legacy FullScreenBlur stage-count opcode contexts do not match the
    verified 1.5.97/1.6.1170 sequences; no blur adapters installed". It looks limited to the menus' background
    blur. Check it in game.
  - Overwrite was empty before. It now holds `ShaderCache/` (325 MB), `SKSE/Plugins/CommunityShaders/`
    (`UnifiedWaterCache/`, `UWLoadOrder.hash`), `CommunityShaders_ImGui.ini`, `po3_Tweaks.ini` and
    `Root/d3dx9_42.log`. These are generated files: decide where each one lives before the list ships.
  - Not run yet: a new game, an exterior and an interior, the graphics, save and reload.
- **Particle Patch against USSEP** on 38 meshes: are USSEP's fixes in Particle Patch's versions?
- **Extended grass without a cache.** NGIO's page recommends `Only-load-from-cache = true` with extended grass,
  for stability. Grass Optimizations' author calls the cache optional. We follow the old list's decision: no cache,
  until stability says otherwise. It did on 2026-12-05: see that section.
- **powerofthree's Tweaks' INI.** `po3_Tweaks.ini` is written on the first launch and lands in Overwrite. Move it
  into the mod after the test.
- **Crash Logger.** Not installed: see "Needs the owner's decision".
- **Hair flow maps (PGPatcher)** came with the PBR set (decision 0003): Vanilla Hair Flow Maps and PGPatcher's "Add Hair
  Flow Map". **DLSS 5** stays for a later phase, as the owner asked.

## 2026-12-04: list 0.3.0

- **Crash Logger:** the owner said yes to 1.27.0 (file 825684). Installed and tested; see
  [crash-logger.md](crash-logger.md).
- **Visual C++ runtime:** the DLLs that link to `msvcp140.dll` are Community Shaders (linker 14.52), Crash Logger,
  NGIO and Terrain Helper (14.51) and Display Tweaks (14.44). powerofthree's Tweaks, Engine Fixes and BEES link it
  statically. The owner's PC has 14.51 and all load. Sovngarde 0.1.2 checks for 14.40 or newer before the list
  step, and links to Microsoft's installer when it's missing or older.
- **In game:** the owner's run 9 (game in front) and the run with Crash Logger both passed the in-world test,
  16 of 16 stops, save and load. The FullScreenBlur error is still in the log: the menus' background blur is off.
- **Particle Patch choices:** custom textures and fake glow as particle light stay on for 0.3.0. The owner
  approves them with the manifest.
- **Shipped in 0.3.1:** the NGIO grass settings and Tree Wind's tree count, as list options (`grass-distance`,
  `swaying-trees`). Low keeps the game's values. The lab's `GrassControl.ini` had gone missing from the NGIO mod
  before 0.3.0's in-world tests, so those most likely ran with the game's grass distance.

## 2026-12-05: the freeze at Riverwood bridge is NGIO's grass on cliffs

Question: why does the in-world test freeze at Riverwood bridge (`Tamriel/5/-10`) since today? It froze in every
run, in `Curation` and in the release profile (list 0.3.1). The game window stops answering.

**Takeaway:** NGIO 2.3.1's grass on cliffs (`Grass-cliffs-enabled`, on by default) deadlocks the game there. With
it off, the full in-world test passes: 16 of 16 stops, save and load. The lighting mods have nothing to do with it.

- **The dumps** (two hangs, taken with `MiniDumpWriteDump`, no click):
  - The game's main thread waits forever on an event (`WaitForSingleObjectEx`, no timeout).
  - An NGIO grass worker waits on a lock in `GrassPatchCreation::AddCell` → `CliffSurfaces::Get` (NGIO's PDB).
    NGIO's source: `CliffSurfaces::CollectCell` takes the renderer's lock and reads the cliffs' 3D.
  - A game worker spins on a lock inside Engine Fixes' cell init fix (`ExtraDataList::GetLocation`).
- **Lab runs** with a two-stop build (Riverwood, then the bridge). The bridge froze in all 9 runs with NGIO's
  defaults. One change per run:
  - The whole lighting kit off, or only Light Placer and ISL Helper off: froze.
  - `Threaded-grass-placement = false`: froze. NGIO's log confirmed no placement workers.
  - The trees back at the game's 40 (`swaying-trees`): froze. `iMaxDesired` isn't it either: the release
    profile has 750 and froze.
  - NGIO off: passed.
  - `[RayCastConfig] Grass-cliffs-enabled = false`: passed. Then the full in-world test passed on the candidate,
    with the lighting kit.
- **Why NGIO ran its defaults here.** MO2's Overwrite had a full `GrassControl.ini` from 2026-12-04 17:47. NGIO
  wrote it on a start before "Sovngarde List Settings" existed (18:03). Overwrite wins over every mod, in both
  profiles. So on this PC the `grass-distance` option changed nothing. "No second INI lands in Overwrite" (Settings,
  above) holds only when the list mod's copy is there before NGIO's first start.
- **Extended grass** (the `far` choice: `Extend-grass-distance = true`, 100000, no cache) fails here too:
  - It crashed in NGIO's smooth placement (`GenerateSmoothCell`), in its threaded tasks (`CollisionGrid::Find`)
    and in Grass Optimizations (`GrassBucketStore.cpp`). Two crashes jump to the same bad address, 0x1C7C1C8.
  - With cliffs, smooth and threaded placement all off: no crash. But each stop sat 5 minutes with the game busy
    (about 1.5 cores) and no progress. That stall may have been NGIO's warning question (see "NGIO's question at
    every start" below). Not checked again: the crashes are enough.
  - NGIO's page recommends a grass cache with extended grass. This answers "Extended grass without a cache" in
    "Not verified": not stable in this list.
- **Not found:** why the 2026-12-04 runs passed with the same NGIO defaults. The 0.3.0 mods (NGIO included) were
  reinstalled on 2026-12-04 at 17:24, after those runs.
- **Upstream:** 2.3.1 (2026-12-02) is NGIO's newest file. Its repository has later commits, the newest from today:
  "Improve the safety of the world write lock hook". The author should get the dumps' stacks.
- **The lab now:** the first Play with the 0.1.4 code moved the Overwrite copy to
  `Backups/overwrite/2026-12-05_16-05-49.123`. A copy of it is back in Overwrite for the release profile: it has
  list 0.3.1 and Sovngarde 0.1.3, which would write far grass with cliffs on. Each start with the 0.1.4 code
  moves it again, so it goes back by hand after a lab run, until that profile gets 0.3.2.
  NGIO's first file is in `Backups/lab/ngio-overwrite-20261205-144445`.
- **NGIO's question at every start.** Once the list's copy of `GrassControl.ini` counted (no Overwrite copy), the
  in-world test froze at the first stop of every start, on a loading screen: no crash log, the main thread drawing
  frames, every worker idle. NGIO asks once whether to show ray cast warnings, in a message box that waits for a
  key, and saves the answer as `[Debug] Asked-Enable-Raycast-Warning`. Sovngarde rebuilds the list's copy at every
  Play from the other mods' copy (NGIO ships none) plus the list's keys, so the answer was gone at each start. The
  Overwrite copy had it, which is why the earlier runs passed. The owner saw the question; a key press let the test
  go on. Frame generation off, and the game in front without a key, didn't help. List 0.3.2 writes the answer
  (`Asked-Enable-Raycast-Warning = true`, `Ray-cast-error-message = true` as before). Then the in-world test passed
  with the game in the background and no key pressed: 16 of 16 stops, the save loaded, no crash log, 171 seconds.
  NGIO wrote no `GrassControl.ini` to Overwrite. The safe copy went back to Overwrite for the release profile.
- **The owner's decision (2026-12-05):** list 0.3.2 ships `Grass-cliffs-enabled = false` and only the game's
  grass distance. The `far` choice comes back once the list ships a grass cache. Sovngarde 0.1.4 moves an Overwrite
  copy of a list INI to `Backups/overwrite/` ([MODLIST.md](../../docs/MODLIST.md), "Options").

## 2026-12-30: high CPU in Whiterun and Riverwood is the driver compiling shaders

Question: why does the CPU stay high inside Whiterun and in Riverwood, as if shaders never stopped compiling (the owner's
report)?

**Takeaway:** they are shaders compiling, in the NVIDIA driver, when a place or a view is new. It calms down after about
45 seconds standing still in Riverwood and 95 in Whiterun. Nothing in the list was changed for it.

Measured on the owner's PC with the game running, per thread, every 2 seconds. 100% is one core.

- **The game alone** takes about 135%: one core for the main thread, always, and a third of another for the rest. The
  frame rate cap doesn't lower the main thread's core, probably because the cap waits in a loop.
- **The driver** (threads of `nvwgf2umx.dll`) adds 200 to 300% on arrival and with a turning camera. Standing still in
  Riverwood it fell from 154% to about 14 to 60%.
- **The driver keeps its work.** On a second start in the same place it averaged 53%, against 66% in the first. Its cache
  grew by only 10 MB, to 727 MB of a 1024 MB limit. The limit is the player's own NVIDIA setting. A driver update
  empties the cache: the owner's was on 2026-12-25.
- **Not Tree Wind.** With and without it, camera turning, 16-second averages: Riverwood 448, 410 and 416% against 446, 425
  and 434%; Whiterun 396, 351 and 165% against 319, 352 and 191%. The graphics card uses 10 to 18 W more with it.
- **Not the grass cache, nor the distant world:** the list without its grass cache, and the list from before 0.7.0, had
  about the same load (321 and 315%, against 301 to 307%).
- **The disk** reads distant blocks again and again only while the camera circles, as the in-world test's does. Standing
  still it reads under 1 MB/s.

Not verified: a newer Community Shaders, and a larger driver cache.
