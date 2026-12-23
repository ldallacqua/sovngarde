# In-world test (level 2)

Status: built on 2026-12-03 (`crates/core/src/gametest/world.rs`). The startup test (level 1, `gametest`) stops
at the main menu. This test goes into the world with a throwaway character, with no input, then saves and loads.

Live run 9 (2026-12-04, release candidate, started by the owner in the app with the screen on) passed with
things to look at: 16 of 16 stops in one start, a picture of each of the 4 NPCs, the save loaded, 3 min. The
points: one Community Shaders log error (its FullScreenBlur hook doesn't match this game version), and two bugs
in the test itself, fixed since (see "Run 9").

## Tools (test profile only, never in the list or the candidate)

Downloaded after the owner's yes, into MO2's downloads. The MD5 of each matches Nexus's. Sovngarde installs them
into the `Sovngarde Test Tools` mod and checks each archive's BLAKE3 first.

| Mod | Nexus mod / file | Version | Bytes | BLAKE3 | Take |
|---|---|---|---|---|---|
| Start On Save | 50054 / 795157 | 2.8.0 | 7,360,887 | `a1614f594024b5373d4ef474b7c97fd5bb695bb047fef8afb4c4f6021d7b2d51` | `Start On Save FOMOD Installer/SE/SKSE/Plugins/po3_StartOnSave.dll` only (the 1.5.97 build). Sovngarde writes its own INI. |
| PapyrusUtil SE | 13048 / 122686 | 3.9 | 563,031 | `96f1920a243ae03e214d86af3605c9155ea7c4f819a3f3a7262604b06d76a299` | everything |
| ConsoleUtilSSE | 24858 / 126531 | 1.2.0 | 263,863 | `9f9862305ea32fa3c730dd65e86ff235909544c04fce39c96e358fc8e6b74f69` | everything |
| AutoTest | 42520 / 344239 | 1.2.0 | 46,552 | `365e031ecf9d1ddfc9e8c666967353f29594775323853b4b3db4ea58b377f65a` | everything |
| COC On Load | 150616 / 630777 | 1.0.0 | 277,780 | `ad60218ae273738121c57d624c48ffd8943cc052fea16eb8cd1448a456950013` | `CocOnLoad/SKSE/Plugins/CocOnLoad.dll` only. The DLL is built for 1.5.97 and 1.6 (CommonLibSSE-NG); newer files mention 1.7.99+. Sovngarde writes its INI. |

SkyUILib is left out: AutoTest needs it only for its in-game menu (`AutoTest_InGameMenu`).

## The profile

- A hidden MO2 profile, `SovngardeTest`, is copied from the build's profile (`Curation` or `Default`) at each
  run. It has local saves and local INIs, and starts with no save.
- `Sovngarde Test Run` sits at the **highest** priority, so its files win over every mod's own. It holds Start On
  Save's INI, COC On Load's INI, AutoTest's JSON files under `SKSE/Plugins/StorageUtilData/`, and Community
  Shaders' settings and the test's plugin (below). All JSON files are made up front, so the game rewrites them in that mod and not in Overwrite. Anything
  left in Overwrite is moved back after each start. `Sovngarde Test Tools` sits at the lowest priority.
- **New-game starts are off.** Alternate Start (`Alternate Start - Live Another Life.esp`) opens the race menu
  at once, and a menu pauses Papyrus, so it and the plugins that need it are disabled in the test profile.
- **First-run prompts are answered.** Survival Mode (Creation Club, `ccqdrsse001-survivalmode.esl`) asks to turn
  itself on once the player is outdoors (its script `PromptToStartSurvivalMode` shows a message box). The box
  pauses Papyrus, so Riverwood and Whiterun outskirts waited 5 minutes on it and counted as frozen (runs 6 and
  7; a screen grab showed the box). The run mod has `Sovngarde Test Run.esp`, a light plugin with Survival Mode
  as its only master. It sets the global `Survival_PlayerHasBeenPrompted` to 1, so the question counts as
  answered. Survival Mode itself stays on. Sovngarde writes the plugin only when Survival Mode is in the test
  profile, and loads it last. More prompts go in `PROMPT_GLOBALS` (plugin, global).
- **INIs, in `Skyrim.ini`.** Under MO2 the game didn't apply them from `SkyrimCustom.ini`. `[General]
  bAlwaysActive=1`, `[Papyrus] bEnableLogging=1 bEnableTrace=1 bLoadDebugInformation=1`, `[Display]
  bAllowScreenShot=1` and `SScreenShotBaseName` pointing at the run's folder in `.sovngarde/game-tests/shots/`.
- **Community Shaders 2.0.2** opens a first-time setup window when `Menu.FirstTimeSetupCompleted` is false, and
  it swallows input, Print Screen included. The run mod has a copy of the build's
  `SKSE/Plugins/CommunityShaders/SettingsUser.json` (the player's upscaler and frame generation among them) with
  only that key set to true, and its own screenshot key moved off Print Screen (run 9). A file with just those
  keys would drop the player's settings: its top-level keys replace the defaults.

## Starting a game with no intro

- Start On Save's `bStartNewGame` starts the vanilla intro. It holds the player in a cart, and `SetInChargen`
  blocks saving. So Start On Save never starts a game here (`bStartNewGame = false`); it only loads the newest
  save at the main menu.
- `sStartingConsoleCommand` did nothing. `[General] sStartingCell` crashed the game.
- **COC On Load** works: `[Main] sCocLocation=RiverwoodSleepingGiantInn`, `bAutoExecute=1`,
  `bAutoSetCocLocation=0`. It runs `coc` from the main menu, and a new game starts in the inn. An empty
  `sCocLocation` turns it off: the start for Community Shaders' shaders and the load use that.
- A `coc` from the main menu doesn't send SKSE's NewGame message (7). A start where AutoTest's scripts ran
  counts as a new game anyway.

## How it runs

0. **Community Shaders' shaders, when its cache is out of date.** Before the tour, one start with COC On Load
   off (an empty `sCocLocation`), so the game stays at the main menu. Sovngarde waits there the way the startup
   test does: until Community Shaders' log goes from "Disk cache outdated" to "Saved disk cache info", then until
   no log in SKSE's folder has changed for 20 s (20 minutes at most). Then it closes the game. The cache lands in
   MO2's Overwrite, so the tour starts on a current cache. When the cache is current, there is no such start. See
   "Community Shaders' shaders" below.
1. **The tour.** AutoTest's config is `on_start=run`, `on_stop=exit` and `tests_execution=run`. With a session
   already running, AutoTest goes on with the tests at once and doesn't save first. It visits each stop, writes
   each status as it goes, ends the session (`tests_execution=end`) and quits with `qqq`. Meanwhile Sovngarde photographs the window
   ("Pictures" below).
2. **Crashes and freezes.** Sovngarde watches the status files and the process. If the game crashes, or no test
   moves for 5 minutes (15 before the first), the test marked `started` gets `failed_ctd` or `failed_frozen`,
   which AutoTest skips. The next start is a new game again, and AutoTest goes on with the tests that have no
   status. Two crashes in a row with no progress, a freeze before any test, or 6 starts stop the run.
3. **The save.** One more start, a new game with a fresh session (`tests_execution` empty): AutoTest saves
   `auto_test` first, has nothing left to run, ends the session and quits. No `.ess` after it means "not saved".
4. **The load.** One more start with COC On Load off, `on_start=nothing` and `on_stop=nothing`: Start On Save
   loads the newest save. The save holds AutoTest's session, which resumes on load and ends at once; with
   `on_stop=exit` it quit the game 19 s in (run 5), which looked like a crash. SKSE's PostLoadGame message (3) in
   `skse64.log` means it loaded. The game runs 30 more seconds, then Sovngarde closes it.
5. **Cleanup**, whatever happened: the game and MO2 closed, AutoTest's files out of Overwrite, MO2 back on the
   profile it had, and the test profile removed.

AutoTest's values ignore case: the game writes `Run` and `OK`.

## Community Shaders' shaders (2026-12-09)

Community Shaders compiles its shaders at the main menu on the first start after a change to it: a new version,
or a feature installed, removed or updated. That takes minutes. The owner watched a run where it was still
compiling while the stops ran. That time the startup test had just built the main-menu cache, so what showed were
in-world shaders (19 new cache files). But a test run on its own after a Community Shaders change started the tour
in the middle of the whole compile, with only the 15-minute wait for the first stop to cover it.

So the test checks the cache before the tour (`shaders_outdated`). Community Shaders 2.0.5 checks its cache at
start (`ShaderCache::ValidateDiskCache` and `Feature::ValidateCache`) against `ShaderCache\Info.ini`, which it
writes after a compile. Sovngarde reads that file the way the game sees it (Overwrite first) and does the same
check (`gametest::shader_cache_current`):

- `[Cache] PluginVersion` is Community Shaders' version (`2-0-5-0`), from `CommunityShaders.dll`'s version
  resource.
- Each feature section is as installed. A feature cached as `Enabled = true` has the same `Version` in its
  `Shaders\Features\<name>.ini` (the winning file in the test profile). A feature cached as `Enabled = false` is
  either not installed, or installed with the cached version: Community Shaders turns some installed features
  off at run time and still writes their version (Horizon Fix without its plugin). A blank cached version means
  the feature wasn't installed then.

Overwrite holds the cache for every profile, so a startup test or an earlier run usually built it already, and a
run on a current cache costs nothing extra. A list without Community Shaders never gets the extra start. When the
plugin's version can't be read, the cache counts as out of date: a needless start costs a minute or two at the
main menu, a missed one a tour during the compile. On the owner's PC on 2026-12-09 the check said "current" for
both `Default` and `Curation`, as Community Shaders' own log did ("Using disk cache").

Two limits. Community Shaders also compiles a few shaders the first time it meets them in the world; that can't
be waited out, and the tour's limits allow for it. And a change the check doesn't see (a feature turned off in
Community Shaders' settings, say) still compiles during the tour, as before: the first stop's 15 minutes cover
it, and the report gives the compile time anyway.

## No screen on (2026-12-03)

The owner was away and the PC had no screen on: Windows listed only its stand-in display, `WinDisc`. The game
runs like that, but anything that waits for a rendered frame stalls:

- **NPC screenshots.** In run 5, each NPC's Print Screen left the game "Not Responding", with no CPU use. Aela's
  came back after 4 minutes; Lydia's, Belethor's and Ulfric's hit the 5-minute freeze limit. None saved a picture.
- **Engine Fixes' save screenshot fix** (`bSaveScreenshots`, active when TAA is off). In run 4 it froze
  AutoTest's save: `auto_test.ess.tmp` stayed at 0 bytes and Papyrus logged "VM is frozen". In run 5, with the
  fix off, the same save took a second.

So Sovngarde checks for a screen before the run (`hardware::screen_attached`). Without one, it leaves out the NPC
stops and turns Engine Fixes' save screenshot fix off in the run mod (a copy of the build's `EngineFixes.toml`
with only that line changed). The places, the save and the load still run. The report says "No screen was on":
a warning, not a failure. With a screen, the whole test runs with the build's own settings.

The tour never saves (step 1), and the save has its own start after it (step 3): a save at the first moment of
a new game is the riskiest place for it. If the save doesn't finish, the report says "not saved": a warning,
since the tour itself ran.

## Pictures (2026-12-22)

While the tour runs, Sovngarde photographs the game's window every half second (`gametest::camera`), through
Windows' `PrintWindow`. That works with other windows on top of the game and with the focus elsewhere; only a
minimized window can't be photographed. The files are JPEGs, 1920 pixels wide, `window-<seconds>.jpg` in the run's
folder under `.sovngarde/game-tests/shots/`.

- AutoTest turns its camera at each place. Pictures from the loading screen, and from the fade-in after it, don't
  count. Each stop keeps up to 3, spread over its time (8 on a visit), and the rest are deleted. An NPC stop lasts
  about a second, so it has one.
- Each kept picture is checked for two things no place should show: **black** (nothing was drawn) and **purple**
  (more than 0.3% of it is the color the game draws where a texture is missing). A hit is a point to look at
  (`oddPictures`), never a failure. Nothing else about a picture is judged: read them.
- AutoTest also photographs an NPC with Print Screen, sent through SKSE's input hook. The game reads keys only while
  its window is in front, so in runs 6 and 7 the NPCs had no pictures. Until 2026-12-22 the test tried to keep the
  game in front and warned when it couldn't. The window's pictures don't need it, so that is gone. When the game is
  in front, AutoTest's picture is kept too.

## Visits: look at one place

`sovngarde test --world --candidate --visit Tamriel/25/-17 --visit Lydia --hour 13` goes only to those places and
photographs each one, in about 2 minutes. Use it after a change to a place, or to look into a report. MCP:
`test_game` with `world: true`, `visit`, `still`, `weather` and `hour`; `shotsDir` in the answer is where the pictures are.

- A visit is a stop of the tour by name ("Riverwood"), an outdoor cell (`Tamriel/4/-12`: a position divided by 4096,
  rounded down), an indoor cell's editor ID, or an NPC (`Skyrim.esm/0x13BA1`).
- `--hour` (0 to 24) is the time of day the new game starts at. It works for whole tests too.
- The camera turns for 15 s at each place, 5 s in a whole test.
- A visit makes and loads no save, and a pass says nothing about the list. It is saved as `<time>.visit.json`, and
  the app keeps showing the last whole test.

The first visits, on 2026-12-22, showed Riverwood's river without its seam from every side, the wheel included.

## An older save

`sovngarde test --world --load <save.ess>` loads a copy of that save with the list as it is now, waits 30 seconds and
takes three pictures: no tour, no new save. Use it before a list version that keeps `saves_from`. The save and its
`.skse` file are copied to the test profile, so the original isn't touched. The mods with a new-game start stay on, because the
save was made with them. The game's warning about missing plugins is off in the test: compare the list's plugins with
the older version's yourself. MCP: `test_game` with `world: true` and `load`.

## Still views: the same picture before and after a change

In a visit the camera turns, so two runs never show the same picture. With `--still` the player stands at one exact
spot in first person and looks one exact way per picture:

`sovngarde test --world --candidate --still --visit "Bleak Falls Barrow" --visit "Mzulft01@90"`

| Visit | Pictures |
| --- | --- |
| `Place` | From where the game puts the player on arrival (indoors always the same spot): north, east, south, west |
| `Place@90` | Only that way: compass degrees, 0 is north and 90 east |
| `Place@0x46E96` | Standing at that object, the four sides |
| `Place@0x46E96,90` | Standing at that object, that way |

- A last number tilts the view: `Place@90,-10` looks 10 degrees up. Places only, not NPCs.
- The object is any placed reference, by the ID the console shows. `XMarkerHeading` markers are good spots: the game
  stands NPCs on them. For Skyrim.esm the ID is the one in SSEEdit.
- It is always noon, or `--hour`, and the clock hardly moves. Outdoors the weather is clear (`SkyrimClear`), or
  `--weather`: `cloudy`, `fog`, `rain`, `storm`, `snow`, `snowstorm`, or a weather's form ID (`0x10A241`). NPCs
  stand still, the HUD is hidden and the mouse doesn't turn the player. NPCs, fire, dust and fog still differ a little between runs.
- Outdoors the arrival spot isn't always the same: three runs at `Tamriel/7/27` gave three. To compare there, stand at
  an object.
- The pictures are `still-<place>-<way>.jpg`, the same names in every run. A place takes about 20 seconds.
- **Compare two runs** with `scripts/compare-shots.ps1 -Before <run folder> -After <run folder> -Out <folder>`: each
  view's brightness before and after, how much the picture itself differs, and the pairs side by side. Only the 6
  newest run folders are kept. On 2026-12-22 the same view in two runs differed by 0 to 0.03, and its brightness by
  0.002 at most. Two views turned by a bump of the mouse gave 0.16 and 0.36; since then the mouse is off.

How it works (`gametest::still`): the run mod gets a copy of AutoTest's places script with four of its strings changed.
It doesn't start the turning camera, and it runs each test's name as a console command, where it put `coc` before it.
So a place is a few tests (`coc`, `player.moveto`, `player.setangle`), 3 seconds each. If the game breaks in one, the
rest of that place is skipped. The first try gave the console batch files instead; `bat` from a script crashes the game.

## Run 9 (the owner's, game in front)

The game was in front, and all 4 NPCs were photographed in 4K (Lydia, Belethor, Ulfric and Aela, each clothed
and whole on AutoTest's stand). AutoTest ran the NPCs first, about 2.2 seconds apart, then the places. Two bugs:

- **Each picture went to the next NPC.** Lydia had none, Belethor had Lydia's, and Ulfric had Belethor's. A
  stop's start was the moment Sovngarde saw it, up to a second late, and the match allowed 2 seconds on top. Now
  a start is when AutoTest wrote its status file (taken no earlier than the look before), and a picture's time is
  when the game began the file. Each picture goes to the NPC that started last before it, with no margin.
- **Aela had no seconds.** The last NPC's end and the first place's start came in the same look, and the place,
  read first, took over as the running test. A test's seconds now come from its own start.

Community Shaders also took a picture on each Print Screen, its own (`Menu.ScreenshotKey`, 44 by default), into
Overwrite's `Root/Screenshots`: 4 pictures, 44 MB, which made the "new files in Overwrite" point. The run mod's
copy of its settings now moves that key to F24. The pictures from run 9 are still there: Sovngarde doesn't touch
`Root`.

## A crash with no crash log (run 5)

In run 5 the game quit with no message at Whiterun outskirts (`cow Tamriel 4 -3`), right after the vanilla
"PATCH 1.4 QUEST HAS STARTED" line. The list has no crash logger, so nothing says why, and Windows logged no
error. Riverwood and the bridge, the exteriors before it, passed. In runs 6 and 7 the same stop froze on Survival
Mode's prompt instead, and in run 8, with the prompt answered, it passed.

## The report

Each place and NPC with ok, crash, froze or not run, and its seconds; each start (new game or loaded save, and
how it ended); the start for Community Shaders' shaders, when there was one (`warmUp`, apart from the tour's
starts); how long Community Shaders compiled at the main menu (`shadersSecs`, like the startup test's); the NPC
pictures of each stop (the 6 newest runs are kept) and the ones that look wrong; the save check; crash logs; plugins that didn't load; log errors and
warnings; new files in Overwrite; the mods turned off for the test.

- **Failed:** the run stopped, a stop didn't pass, the save didn't load (or crashed or froze while loading), the
  game crashed at the main menu in the start for the shaders, a crash log, or a plugin that didn't load.
- **Warnings:** no screen was on (the NPC stops were left out), a black or purple picture, the save wasn't made, Community Shaders was still compiling after 20 minutes (or no main menu
  came) in the start for the shaders, new non-cache files in Overwrite, or log errors.
- **Passed:** none of these.

Reports are kept in `.sovngarde/game-tests/`, apart from the startup tests.

CLI: `sovngarde test --world [--candidate] [--visit <place>] [--still] [--weather <w>] [--hour <h>] [--load <save>] [--json]`. MCP: `test_game` with `world: true`. The app: an
"In-world test" panel on the Ready screen, under the startup test (`test_world`, `last_world_test`,
`open_world_shots`, `cancel_game_test`; progress on `sovngarde://world-test`). One game test runs at a time.

## The tour (verified against Skyrim.esm on 2026-12-03)

- Exteriors (`cow`): `Tamriel/4/-12` (Riverwood), `Tamriel/4/-3` (WhiterunExterior01), `Tamriel/5/-10`
  (RiverwoodBridge).
- Interiors (`coc`): `WhiterunBanneredMare`, `WhiterunDragonsreach`, `RiverwoodSleepingGiantInn`,
  `SolitudeBluePalace`, `WindhelmPalaceoftheKings`, `RiftenBeeandBarb`, `MarkarthUnderstoneKeep`,
  `BleakFallsBarrow01`, `HighHrothgar`.
- NPCs (screenshots, `non_nude=true`): `skyrim.esm/0x000A2C8E` (Lydia, HousecarlWhiterun),
  `skyrim.esm/0x00013BA1` (Belethor), `skyrim.esm/0x0001414D` (Ulfric), `skyrim.esm/0x0001A696` (Aela).

A wrong cell name makes `coc` do nothing while AutoTest still says ok, so names are checked against the plugins.
