# Setup pipeline

Eight ordered, idempotent steps (`crates/core/src/pipeline.rs`). The UI groups them into 11 journey stages
(`src/lib/journey.ts`); stages without a step (Welcome, DLCs, Nexus) are informational or interactive.

| Step | Journey stage | Needs | Result |
|------|---------------|-------|--------|
| `detect` | Skyrim SE | — | Finds the source game (Steam libraries or `gamePathOverride`). |
| `stock-copy` | Sovngarde copy | source game | `Stock Game/` copy. |
| `downgrade` | 1.5.97 depots | Stock Game | Stock Game on 1.5.97. |
| `seal` | Replace & verify | Stock Game on 1.5.97 | Quarantine + BLAKE3 manifest. |
| `mod-organizer` | Mod Organizer 2 | Stock Game | Portable MO2 instance + `Default` profile. |
| `skse` | SKSE64 | Stock Game on 1.5.97 | SKSE 2.0.20 installed. |
| `ini` | Game options | MO2 | Profile INIs for the chosen preset/display + tweaks. |
| `finalize` | Ready | — | Readiness checks + `AI_CONTEXT.md`. |

A step returns `done`, `skipped` (work already present) or fails with a message the user can act on.
Results are recorded in `sovngarde.json`.

## detect

Reads Steam's `libraryfolders.vdf` and `appmanifest_489830.acf`, inspects the folder (`game.rs`): exe
version, edition (Anniversary content), Creation Club plugin count, size. Never writes anything.
Warns when the Anniversary Upgrade content is missing: Sovngarde supports Anniversary Edition only
(see [MODLIST.md](MODLIST.md)). The edition is Anniversary when there are more Creation Club plugins than the
4 every Special Edition ships with.

## stock-copy

Fails without Anniversary content (same rule as above), before copying anything. The DLC stage of the UI
blocks on the same check and offers the Anniversary Upgrade store page and "launch once from Steam".
Copies the source into `Stock Game/`, skipping files already present with the same size, so it resumes.
Checks free space first (game size + ~2 GB headroom). Warns when the workspace is inside `Program Files`
(UAC virtualization); the desktop UI does not let you start the copy there.
Logs how many non-vanilla files the seal step will quarantine.

## downgrade

1. Downloads DepotDownloader (GitHub release) into `Tools/`.
2. For each pinned depot manifest (`constants.rs`):

   | Depot | Content | Manifest |
   |-------|---------|----------|
   | 489831 | Game executable & data | 7848722008564294070 |
   | 489832 | Launcher / shared | 8702665189575304780 |
   | 489833 | English audio & strings | 2289561010626853674 |

   runs `DepotDownloader -app 489830 -depot <id> -manifest <id> -dir "Stock Game" -validate -os windows`
   (plus `-qr` for QR sign-in, or `-username <name>`).
   `-validate` hashes the existing files and downloads only differing chunks.
3. **Sign-in.** QR (default): output is captured, the console QR is parsed and streamed as `steamQr`
   events; the user scans it with the Steam mobile app. Username: a console window opens and the user types
   the password and Steam Guard code into DepotDownloader directly. Sovngarde never sees credentials.
4. Re-inspects the copy and reports the resulting version.

Skipped when the Stock Game is already 1.5.97.

## seal

Requires `SkyrimSE.exe` to report 1.5.97 (and warns if its size is not the expected 34,769,792 bytes).
Moves non-vanilla files to `Quarantine/` with a reason (leftovers like ENB/ReShade/SKSE, loose-file folders
and mod plugins from the source). Anniversary content — `cc*` plugins and archives, `_ResourcePack.*` — is part
of the target game and stays; Anniversary files that older versions of Sovngarde quarantined are moved back
first. Then hashes every file with BLAKE3 into `.sovngarde/stock-manifest.json`. `sovngarde verify` / the UI's "Verify integrity" compare
against it. The manifest is the foundation for future restore-to-stock.

## mod-organizer

Downloads the latest MO2 release (fallback pinned in `constants.rs`), extracts it to `MO2/`, writes
`portable.txt` and `ModOrganizer.ini` (game path = Stock Game, SKSE executable registered), creates
profile `Default` with local INIs and local saves.

## skse

Downloads SKSE64 2.0.20. Loader + DLLs go to the Stock Game root (MO2 can't virtualize the root);
Papyrus scripts become the MO2 mod `SKSE64 Scripts` so the Stock Game data folder stays vanilla.

## ini

Writes `Skyrim.ini` / `SkyrimPrefs.ini` from the preset templates (`data/templates/`), applies display
settings (resolution from settings or the primary monitor, window mode) and the default-on tweaks from
`data/ini-tweaks.json`. Existing files get a timestamped backup in `Backups/ini/` before any write.

## finalize

Checks: Stock Game on 1.5.97, MO2 installed, SKSE installed, profile ready. Writes `AI_CONTEXT.md`.
