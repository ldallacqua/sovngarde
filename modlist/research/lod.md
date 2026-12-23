# LOD: the distant world

Checked 2026-12-22. Question: which LOD mods and tools the list should use, what other lists use, how they fit this
list and its grass, and whether Sovngarde can run the whole generation with no clicks. Nothing was downloaded
before the choice; the files were installed in the lab the same day.
The way to run it is decision [0004](../decisions/0004-generate-lod-on-the-players-pc.md).

Sources:

- [R] The 66 Wabbajack reports cached on 2026-12-22, mod by mod. 48 are lists with Community Shaders, and 16 of
  those also have Nature of the Wild Lands (NOTWL). The other Community Shaders lists' reports weren't read, so the
  counts below are a sample.
- [R] dyndolod.info (installation, generation, updating, TexGen, xLODGen, ultra tree LOD, Community Shaders,
  command line, changelog), and the Nexus pages and file lists.
- [R] FasterNGIO's README on GitHub, and A Dragonborn's Fate's LOD and extended grass guides.
- [R] `BronsonCarder/Skyrim-LOD-Manager` on GitHub (MIT): its findings and source about driving DynDOLOD's windows.
- [R] The files of the mods the `Default` profile has on.

Marks: [R] read in the source, [S] secondhand.

## Takeaway

- **Everyone uses the same chain** [R]: xLODGen for the ground, then TexGen and DynDOLOD for everything standing on
  it. Lists differ only in the LOD models they add.
- **Our list is ready for it.** The official plugins are already cleaned, which DynDOLOD's large reference
  workarounds need. NOTWL, Northern Roads, Icy Mesh Remaster and Faultier's already ship LOD models that nothing uses
  today.
- **Our grass doesn't need DynDOLOD's old grass LOD** [R]. Community Shaders' Grass Optimizations asks for real grass
  drawn far away, with a light model for the distance. That needs a grass cache, which the list lacks.
- **The grass cache no longer takes hours** [R]. FasterNGIO makes it from the command line in minutes, without
  starting the game. The far grass that crashed in our list on 2026-12-05 ran without a cache.
- **None of the three GUI tools has an autorun switch** [R]. Their author said in 2020 that automating them takes a
  tool that replays the mouse and keyboard. Their windows have ordinary Windows buttons, and Sovngarde already
  presses SSEEdit's, from the same family.

## What other lists use

Counts out of the 48 Community Shaders lists read, and the 16 that also have NOTWL:

| Mod or tool | All 48 | With NOTWL |
|---|---|---|
| DynDOLOD Resources SE | 46 | 16 |
| DynDOLOD DLL NG | 38 | 14 |
| No Grass In Objects | 31 | 14 |
| DynDOLOD itself | 30 | 11 |
| Landscape Fixes For Grass Mods | 28 | 10 |
| xLODGen's terrain resource | 24 | 11 |
| LOD Model Library | 20 | 11 |
| Far Object LOD Improvement | 20 | 12 |
| Grass Cache Helper NG | 19 | 7 |
| A terrain noise texture (HD Terrain Noise) | 18 | 8 |
| ERM DynDOLOD Add-On | 15 | 10 |
| LOD Refresh Bug Fix | 13 | 7 |
| NOTWL 3D hybrid LOD | 12 | 12 |
| ACMOS Road Generator | 11 | 3 |

Lists without DynDOLOD itself ship its finished output. We can't: the output holds other authors' meshes and textures
(CRITERIA.md, point 9), and it must match the player's load order.

## Files to download

| File | Nexus mod / file | Version | Size (bytes) | For |
|---|---|---|---|---|
| DynDOLOD 3 Alpha | 68518 / 845098 | 222.1 | 36,648,815 | Tool: TexGen and DynDOLOD |
| xLODGen | GitHub `sheson/xLODGen`, v132 | 132 | 16,749,015 | Tool: the ground |
| FasterNGIO | 194151 / 821533 | 1.6 | 19,416,366 | Tool: the grass cache (GPL-3.0) |
| DynDOLOD Resources SE 3 | 52897 / 840833 | Alpha 60 | 68,587,753 | Base LOD models and scripts; stays on |
| DynDOLOD DLL NG and Scripts | 97720 / 802882 | Alpha 43 | 5,630,798 | The plugin the game runs; stays on |
| SSE Terrain Tamriel Extend | 54680 / 401159 | 2.0 | 17,372,999 | The far ground's heights; on only for xLODGen |
| NOTWL 3D hybrid LOD | 133619 / 677319 | 1.2.2 | 16,463,477 | The trees NOTWL has no LOD for |
| ERM DynDOLOD Add-On | 88754 / 417049 | 1.0.1 | 1,201,918 | Mountains and rocks |
| LOD Model Library | 87521 / 763408 | 1.8.3 | about 6.9 million | SMIM, ice and other models |
| Far Object LOD Improvement | 79197 / 347734 | 1.1 | 768,741 | Large objects seen from very far |
| HD Terrain Noise Texture | 47057 / 721484 | 1.1.1 | 842,159 | The game's noise makes far ground too dark |
| Northern Roads bridge LOD fix | 160185 / 670122 | 1.0 | 499,042 | The bridge near Honningbrew |
| Grass Cache Helper NG | 101095 / 816579 | 1.0.3 | 3,542,012 | Only if the grass cache needs it |

About 195 MB. The output is much bigger. One heavily modded setup measured 19.7 GB (ground 6.8, TexGen 0.6, DynDOLOD
12.4), and its DynDOLOD run took 1 h 39 min [S]. Our own numbers come from the lab.

Left out:

- **LOD Refresh Bug Fix:** DynDOLOD DLL NG is said to fix the same bug [S]. Try it if LOD stays on screen up close.
- **ACMOS Road Generator:** draws roads on the map. A later extra.
- **Horizon Fix:** adds water past the edge of the world, at a cost in draw calls. Not needed for LOD.
- **Landscape Fixes For Grass Mods:** about grass near the player, not LOD. Worth its own look.

## Fit with this list

- **Trees.** NOTWL ships 122 LOD trees. The hybrid add-on covers trees NOTWL's page doesn't [R]. Any tree with neither
  gets a flat picture from TexGen. Compare the two mods' files in the lab.
- **Mountains.** The add-on is made for ERM and its PBR version. Its page asks for a mountain rule: LOD4 and LOD8 on
  Level0, LOD16 on Level1.
- **PBR.** The game's LOD shaders aren't PBR. TexGen and DynDOLOD convert the textures themselves. The ground may need
  xLODGen's gamma changed so far ground matches near ground: that takes pictures in the lab.
- **PGPatcher** runs after the ground and before TexGen. Its output must not count DynDOLOD's plugins as a change, or
  each tool would keep making the other out of date.
- **Northern Roads** moves the land, so the ground's meshes must come from our load order, not the game's.
- **Natural Waterfalls** may have an install choice for DynDOLOD. Read its FOMOD.
- **Community Shaders' height maps** (14 files) cover the vanilla land. xLODGen or DynDOLOD can write ones for ours.

## Grass

Merethic Grasslands PBR with DrJacopo's models, No Grass In Objects 2.3.1, and Grass Optimizations.

1. FasterNGIO makes the cache with the list's own `GrassControl.ini` (grass on cliffs stays off).
2. No Grass In Objects reads only the cache: `Use-grass-cache` and `Only-load-from-cache` on.
3. The "far" choice comes back: `Extend-grass-distance` on. The guide uses a distance of 40000, Grass Optimizations'
   page 100000. Test both. `DynDOLOD-Grass-Mode` stays 0.
4. TexGen makes HD grass pictures (Direct 0, Ambient 100, Smoothness 0), and DynDOLOD's "Create assets for CS Optimized
   Grass" makes the light grass models. PBR grass needs Alpha 216 or newer [R]; 222.1 has it.

Far grass stays off unless it passes the full in-world test, Riverwood bridge included.

## Can it run with no clicks?

- **FasterNGIO:** yes, it has a real command line.
- **xLODGen, TexGen, DynDOLOD:** paths and the game go on the command line, but someone must press Start and Save.
  - TexGen and DynDOLOD load their last settings from
    `Edit Scripts\DynDOLOD\Presets\DynDOLOD_SSE_TexGen_Default.ini` and `DynDOLOD_SSE_Default.ini` [R]. Sovngarde can
    write those first and then only press the button. The rules still have to be loaded for the current load order.
  - Skyrim LOD Manager saw ordinary controls in Alpha 211 [R]: `TfrmTexGen` with "Start", `TfrmDynDOLODAdvanced` with
    "OK", and an end box with "Save and Exit". It never pressed them.
  - Its findings warn about two things [R]: the window title keeps saying "generating" after an error, and "Save, Zip
    and Exit" wrote a corrupt 3.4 GB archive. Trust the log and the boxes, not the title, and never use the zip.
- **Success is in the logs** [R]: "TexGen completed successfully", "DynDOLOD plugins generated successfully", and
  "LODGen generated object LOD for … successfully" for each world.

## Open questions

- Whether a pinned alpha stops working after some months.
- The time on a weaker PC. The owner's takes about 30 minutes and 11.5 GB (decision 0004).
- Which list updates need new DynDOLOD plugins. New ones on an old save need DynDOLOD's clean save steps [R].
