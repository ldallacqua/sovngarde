# In-world test (level 2) — plan

Status: planned. The tool files are downloaded; nothing is built yet. The startup test (level 1, `gametest`)
stops at the main menu. This test goes into the world with a throwaway character, with no input.

## Tools (test profile only, never in the list or the candidate)

Downloaded 2026-12-03 after the owner's yes, into MO2's downloads. The MD5 of each matches Nexus's.

| Mod | Nexus mod / file | Version | Bytes | BLAKE3 | Take |
|---|---|---|---|---|---|
| Start On Save | 50054 / 795157 | 2.8.0 | 7,360,887 | `a1614f594024b5373d4ef474b7c97fd5bb695bb047fef8afb4c4f6021d7b2d51` | `Start On Save FOMOD Installer/SE/SKSE/Plugins/po3_StartOnSave.dll` only (the 1.5.97 build). Sovngarde writes its own INI. |
| PapyrusUtil SE | 13048 / 122686 | 3.9 | 563,031 | `96f1920a243ae03e214d86af3605c9155ea7c4f819a3f3a7262604b06d76a299` | everything |
| ConsoleUtilSSE | 24858 / 126531 | 1.2.0 | 263,863 | `9f9862305ea32fa3c730dd65e86ff235909544c04fce39c96e358fc8e6b74f69` | everything |
| AutoTest | 42520 / 344239 | 1.2.0 | 46,552 | `365e031ecf9d1ddfc9e8c666967353f29594775323853b4b3db4ea58b377f65a` | everything |

SkyUILib is left out: AutoTest needs it only for its in-game menu (`AutoTest_InGameMenu`).

## How it runs

1. **Profile.** A hidden MO2 profile (`SovngardeTest`) is copied from the build's profile (`Curation` or
   `Default`) at each run. It has local saves, wiped at the start. Two extra mods sit on top: the tools, and a
   run mod with Start On Save's INI (`bStartNewGame=true`, `bDisableMissingContentWarning=true`) and AutoTest's
   JSON files under `SKSE/Plugins/StorageUtilData/`. All JSON files are created up front, so the game rewrites
   them in that mod and not in Overwrite. Anything left in Overwrite is moved back after the run.
2. **New-game starts are off.** Alternate Start (`Alternate Start - Live Another Life.esp`) opens the race menu
   at once, which pauses Papyrus, so it is disabled in the test profile. The game starts the vanilla intro.
3. **INIs of the test profile only:** `[General] bAlwaysActive=1`, `[Papyrus] bEnableLogging=1 bEnableTrace=1
   bLoadDebugInformation=1`, `[Display] bAllowScreenShot=1` and `SScreenShotBaseName` pointing at the run's
   folder in `.sovngarde/game-tests/`.
4. **AutoTest** (`on_start=run`, `on_stop=exit`) starts on the new game (its quest's `OnInit`), saves
   `auto_test`, runs the lists, writes each status in real time and quits with `qqq`.
5. **Sovngarde watches** the status files, the process and new crash logs:
   - a crash or no progress for several minutes means the test marked `started` becomes `failed_ctd`, and the
     game is relaunched (Start On Save loads the newest save, or starts a new game);
   - after the session, if `auto_test` exists, one more launch loads it (Start On Save `sSaveFile=auto_test`),
     and AutoTest quits again: that is the save and load check. The vanilla intro may block saving
     (`SetInChargen`); then the report says "not tested".
6. **Report:** each place and NPC with ok, crash, frozen or not run, and its seconds; the NPC screenshots;
   crash logs; log errors; Overwrite changes; the save and load result; the verdict. CLI
   `sovngarde test --world [--candidate]`, MCP `test_game` with `world: true`, and the app.

## The tour (verified against Skyrim.esm on 2026-12-03)

- Exteriors (`cow`): `Tamriel/4/-12` (Riverwood), `Tamriel/4/-3` (WhiterunExterior01), `Tamriel/5/-10`
  (RiverwoodBridge).
- Interiors (`coc`): `WhiterunBanneredMare`, `WhiterunDragonsreach`, `RiverwoodSleepingGiantInn`,
  `SolitudeBluePalace`, `WindhelmPalaceoftheKings`, `RiftenBeeandBarb`, `MarkarthUnderstoneKeep`,
  `BleakFallsBarrow01`, `HighHrothgar`.
- NPCs (screenshots, `non_nude=true`): `skyrim.esm/0x000A2C8E` (Lydia, HousecarlWhiterun),
  `skyrim.esm/0x00013BA1` (Belethor), `skyrim.esm/0x0001414D` (Ulfric), `skyrim.esm/0x0001A696` (Aela).

A wrong cell name makes `coc` do nothing while AutoTest still says ok, so names are checked against the plugins.
