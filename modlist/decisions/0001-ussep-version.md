# 0001. Pin USSEP 4.2.5b, the last version for Skyrim SE 1.5.97

- **Status:** accepted
- **Date:** 2026-12-02
- **Summary:** The list uses the Unofficial Skyrim Special Edition Patch 4.2.5b (Nexus 266, file 209150) as its
  base bug-fix patch.

## Context

The owner asked for Alternate Start - Live Another Life (LAL). Its last file for 1.5.97, 4.1.4, has USSEP as a
master and its readme asks for "Unofficial Skyrim Special Edition Patch 4.2.4 or greater". So LAL needs USSEP, and
the list has to pick a USSEP version. Details: [../research/alternate-start.md](../research/alternate-start.md).

- The current USSEP, 4.3.9c, needs Skyrim 1.7.99 or greater. Its files from 4.3.0a to 4.3.7 say "for use only with
  SSE v1.6.1130+".
- Sovngarde's Stock Game holds the 1.5.97 master files: the depot downgrade rewrites `Skyrim.esm`, `Update.esm` and
  the DLC masters (checked on a real install on 2026-12-02).
- USSEP 4.2.5b (2021-06-15) is the last file before 4.2.6 (2021-11-12), which came with the Anniversary Edition.

## Options considered

- **USSEP 4.2.5b:** built for the 1.5.97 masters the Stock Game has. Archived on Nexus, so the author can remove it.
  It doesn't cover the Anniversary Edition's Creation Club content.
- **A newer USSEP:** built for the 1.6 masters. Its edits could point at records the 1.5.97 masters don't have.
- **No USSEP:** rules out LAL and the many mods that need USSEP.

## Decision

USSEP 4.2.5b. It is the only version made for the masters the list runs on, and it meets LAL 4.1.4's "4.2.4 or
greater". The owner said yes on 2026-12-02.

## Consequences

- **Saves:** USSEP belongs in a game from the start. Adding it to the list means a new game.
- **The manifest and the installer:** a new mod, `unofficial-patch`, early in the list, after BEES. Its plugin
  loads in LOOT's "Unofficial Patches" group, before the other mods' plugins.
- **Other mods:** patches and mods that need USSEP must accept 4.2.5b. A mod that needs USSEP 4.2.6 or later needs
  another 1.5.97 file, or stays out.
- **Creation Club content:** USSEP 4.2.5b doesn't fix the Anniversary Edition's Creation Club content. The
  Unofficial Skyrim Creation Club Content Patches (Nexus 18975) is the usual answer, but its current file needs USSEP
  4.3.9. Left out for now, and an open question in the research note.
- **Records the creations miss (found 2026-12-22):** six creations use 28 records of the 1.6 `Update.esm`. Without
  them The Cause has no Ayleid doors, buttons, chests or traps, and DynDOLOD doesn't start. Sovngarde copies them from
  the player's Steam copy into a mod of its own ([0004](0004-generate-lod-on-the-players-pc.md)).

## Confirmation

The USSEP entry in `modlist/mods/` pins Nexus 266, file 209150. `sovngarde curate install` reports
`Unofficial Skyrim Special Edition Patch.esp` with a 1.70 header and only the base game as masters.

- **Check:** `pin unofficial-patch 209150`

## Revisit when

- Sovngarde moves to a newer game version, or switches to the 1.6 masters.
- The author removes file 209150 from Nexus.
- A mod the owner wants needs a newer USSEP.

## Evidence

- [../research/alternate-start.md](../research/alternate-start.md)
- [USSEP on Nexus](https://www.nexusmods.com/skyrimspecialedition/mods/266) (files tab, archived files)
- [LAL on Nexus](https://www.nexusmods.com/skyrimspecialedition/mods/272)
