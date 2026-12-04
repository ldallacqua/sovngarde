# Crash Logger

Checked 2026-12-04. Question: which crash logger goes in the list, and which file, on 1.5.97. Community
Shaders' page strongly recommends Crash Logger ([community-shaders.md](community-shaders.md)). Relevant parts of
the list: SKSE, Address Library, Engine Fixes.

Sources:

- [R] The Nexus page and file list of Crash Logger SSE AE VR - PDB support (mod 59818), read with
  `sovngarde curate info|files|describe`.
- [R] The downloaded archive: its files, and the DLL's exports.
- [R] `skse64.log`, `CrashLogger.log` and the test reports from the candidate's runs on 2026-12-04.

Marks: [R] read in the source, [L] the old list's experience, [S] secondhand.

## Takeaway

- Crash Logger writes a log when the game crashes: the call stack, the modules and the objects involved, with
  names read from PDB symbol files. It's the log a player shares, and the one Sovngarde reads to fix a crash [R].
- 1.28.0 (file 845732) is quarantined on Nexus: "This file has been quarantined and is not available for
  download". We take 1.27.0 (file 825684), the main file before it, now under old versions [R].
- One DLL for every game version: it exports `SKSEPlugin_Query` and `SKSEPlugin_Version`. It needs Address
  Library, which the list has [R].
- It brings `msdia140.dll`, Microsoft's library to read PDB files. SKSE checks every DLL in its plugins folder and
  logs "does not appear to be an SKSE plugin" for this one. That's expected; Sovngarde's startup test now skips
  that line [R].
- It links to the Visual C++ 2022 runtime (`msvcp140.dll`), like Community Shaders, NGIO, Terrain Helper and
  Display Tweaks [R]. The newest linker among them is 14.52 (Community Shaders); the runtime installed on the
  owner's PC is 14.51 and every plugin loads. Sovngarde asks for 14.40 or newer.

**Recommendation:** add 1.27.0, plain archive, in Foundation. Move to the newest file once Nexus releases it
again, after a review.

**Downloaded (owner's yes on 2026-12-04):**

| Mod | Nexus mod / file | Version | Size | BLAKE3 |
|---|---|---|---|---|
| Crash Logger SSE AE VR - PDB support | 59818 / 825684 | 1.27.0 | 7,500,095 bytes | `ecb3fa2d7ff00b3c6f7ac965e83fb608eaf6a86e4d3fd8892db2855e7dc0d72c` |

## Fit with this list

- **Game version:** 1.5.97 is supported by the same DLL [R].
- **Other crash loggers:** none in the list. Engine Fixes doesn't log crashes [R].
- **Files:** `SKSE/Plugins/CrashLogger.dll`, its PDB and `msdia140.dll`. No INI in the archive. No file in
  common with any other mod [R].
- **Plugin:** none, so no load order change.
- **Settings:** the shipped defaults. Logs go to `Documents\My Games\Skyrim Special Edition\SKSE\crash-*.log`,
  20 kept. No upload, no minidump [R]. On the first start it writes `CrashLogger.ini` into Overwrite; expected.
- **Save safety:** writes nothing to the save. Safe to add or remove.

## Tested

- **Startup test** on the candidate (2026-12-04): main menu reached; 8 of 8 SKSE plugins loaded, Crash Logger
  included. The first run failed on the `msdia140.dll` line; the test was fixed and the rerun passed.
- **In-world test** on the candidate (2026-12-04): 16 of 16 stops, the save loaded, no crash.

## Not verified

- A real crash log on this list. No crash happened in the tests.
