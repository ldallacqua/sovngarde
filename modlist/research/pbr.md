# PBR textures, landscape, trees, grass and plants

Checked 2026-12-07. Question: which PBR mods make Community Shaders shine, starting from the old list's picks
(Models, Landscape, Trees & Grass, Plants and Architecture in skyrim-modlist-decisions), researched again for this
list. Relevant parts of the list: Community Shaders 2.0.2 and its features (Terrain Blending, Terrain Variation,
Grass Optimizations, NGIO), Terrain Helper, the Lux family, USSEP 4.2.5b ([0001](../decisions/0001-ussep-version.md)),
Assorted Mesh Fixes.

Sources: the old list's notes `research/pbr_trees_and_grass.md`, `research/plants.md`, `research/roads.md` and
decision 0015 [O]; `curate info`, `curate files`, `curate describe` and `curate usage` for every candidate [R];
PGPatcher's and Landscape Fixer's source on GitHub [R]; the lab's Community Shaders folder [L]. Nothing was
downloaded.

## Takeaway

- **The old set still holds,** with current versions: Faultier's PBR Skyrim for architecture and clutter,
  Tomato's mods and Vanaheimr's mines for the places Faultier skips, TomatoRim PBR Landscapes for the ground,
  Northern Roads, Nature of the Wild Lands with Nordic Cut and its PBR add-on, Merethic Grasslands PBR, and the
  plant kit (DrJacopo's 3D plants, Cathedral PBR Plants, PBR Flora Overhaul, Diverse PBR shrubs, ivy).
- **Almost all of it needs PGPatcher.** Faultier's page: without a PGPatcher run "most of it won't show up in the
  game" [R]. It builds patched meshes from the player's own load order, so the list can't ship its output. It is
  the list's first generator: CONFLICTS.md, "Generated outputs", asks for a decision record. PGPatcher 2.5.0 has
  `--autostart`, which runs with no input; it ends on one completion dialog, which Sovngarde can close by code
  [R, source]. So it can run on the player's PC during install, as the cleaning does.
- **Changed since the old list:**
  - AutoBlend was deleted from Nexus. Its successor, Landscape Fixer (by a PGPatcher developer), is a window with
    a Generate button and no command line [R, source]. Left out for now: Community Shaders' Terrain Blending,
    already in the list, blends objects into the ground.
  - The old road was the old list's own conversion of Omen Apollo's dirt, which this list can't ship. TomatoRim's
    own Northern Roads textures replace it, from the same author as the ground. The old list's depth mismatch
    (decision 0015 [O]) came from that conversion.
  - Base Object Swapper 4.0.0 (2026-12-06) changed its config folders and now needs powerofthree's Config
    Updater. 3.5.0, which supports 1.5.97 and ran with these mods in the old list [O], is the safer pin.
- **Size:** about 22 GB of downloads at 2k, 16 GB with Faultier's 1k AIO. The list is 3.2 GB today.
- **1.5.97:** textures and meshes don't depend on the game version. The plugins load with BEES. NOTWL's page names
  1.6.1130, but its 3.14 runs on 1.5.97 with USSEP 4.2.5b in Eldergleam NG [O, S]. The lab found no unresolved
  reference into USSEP 4.2.5b ("Lab install" below).

**Recommendation:** install the three batches below in the lab, run PGPatcher there, and give the owner one test.
Ship them as one list version once Sovngarde can run PGPatcher on the player's PC (an app release).

**Needs the owner's decision:**

1. PGPatcher runs on the player's PC during install ([0003](../decisions/0003-pgpatcher-on-the-players-pc.md), accepted 2026-12-07). Without it, PBR mostly doesn't show.
2. Texture size: 2k (22 GB) or Faultier's 1k AIO (16 GB, architecture at about vanilla resolution).
3. One test for all three batches, or the base first and trees, grass and plants after.

**To download (2k):**

Batch A, the base (16.5 GB):

| Mod | Nexus mod / file | Version | Size |
|---|---|---|---|
| PGPatcher | 120946 / 848406 | 2.5.0 | 99 MB |
| Base Object Swapper | 60805 / 794962 | 3.5.0 | 9 MB |
| SMIM | 659 / 59069 | 2.08 | 1.06 GB |
| Faultier's PBR Skyrim AIO 2k | 125308 / 736780 | 3.0 | 9.2 GB |
| Tomato's Whiterun Remake PBR 2k | 173747 / 781995 | 2.3.1 | 833 MB |
| Tomato's Riften PBR 2k | 157340 / 767020 | 1.2 | 324 MB |
| TomatoRim PBR Farmhouses 4K-2K | 135774 / 800717 | 9000 | 201 MB |
| Imperial Forts Remake PBR | 172845 / 776148 | 2.0 | 350 MB |
| Vanaheimr Mines and Caves PBR 2k | 137033 / 724119 | 5.0 | 547 MB |
| Vanaheimr Mines and Caves Blending Meshes | 137033 / 724089 | 5.0 | 3 MB |
| TomatoRim PBR Landscapes 2K | 177621 / 752604 | 1.6 | 2.08 GB |
| TomatoRim PBR Landscapes update | 177621 / 806998 | 1.7 | 151 MB |
| TomatoRim PBR Northern Roads | 177621 / 744322 | 1.0 | 129 MB |
| Better Dynamic Snow 3.6 | 9121 / 413653 | 3.6.0 | 14 MB |
| Icy Mesh Remaster: meshes, IcyFixes | 73381 / 801268, 801266 | 3.40 | 20 MB |
| ERM PBR: meshes, textures | 121336 / 810908, 822744 | 1.2.1 | 437 MB |
| Northern Roads | 77530 / 391852 | 1.3.1 | 181 MB |
| Northern Roads Patches Compendium, Fixes and Optimization | 77893 / 794461, 794460 | 8.0.0 | 26 MB |
| Northern Roads Patch Collection | 77386 / 812353 | 1.41.1 | 52 MB |
| Northern Roads collision, floating objects (BOS), Whiterun box fixes | 112554 / 699898, 112127 / 699513, 137238 / 575863 | | < 1 MB |

Batch B, trees and grass (3.8 GB):

| Mod | Nexus mod / file | Version | Size |
|---|---|---|---|
| Nature of the Wild Lands | 63604 / 661793 | 3.14 | 1.71 GB |
| NOTWL Nordic Cut, and its Patch Collection | 161936 / 789072, 789073 | 1.2.2 | 65 MB |
| Nature of the Wild Lands - PBR | 150319 / 819374 | 1.1.0 | 1.85 GB |
| DrJacopo's 3D Grass Library, meshes | 80687 / 689307 | 16.53 | 12 MB |
| Merethic Grasslands, Vanilla | 164058 / 794998 | 2.3 | 82 MB |
| Merethic Grasslands PBR, Vanilla | 193219 / 847297 | 1.2.0 | 114 MB |

Batch C, plants (1.8 GB):

| Mod | Nexus mod / file | Version | Size |
|---|---|---|---|
| 14 DrJacopo 3D plants: Deathbell, Dragons Tongue, Mountain Flowers, Nightshade, Pine Shrubs, Snow Berries, Stonecrop, Sword Ferns, Thicket and Dead Shrub, Thistle, Tundra Cotton, Tundra Shrubs, Lavender, Clover (Full 3D PBR) | 76460, 85694, 41312, 81284, 94791, 69415, 110726, 82978, 86392, 67619, 68068, 108747, 68310, 68793 | | 136 MB |
| Cathedral Mushrooms | 26103 / 93887 | 1.0 | 12 MB |
| Every Mountain Flowers - Base Object Swapper | 60756 / 852161 | 0.4 | < 1 MB |
| A Nirnroot, A PBR Nirnroot 2k | 80281 / 338755, 129928 / 627769 | 1.0 | 54 MB |
| Cathedral PBR Plants | 135836 / 838061 | 2.11 | 425 MB |
| PBR Flora Overhaul | 148782 / 778084 | 2.8.3 | 900 MB |
| Diverse high-quality PBR shrubs | 154489 / 837915 | 2.3.2 | 204 MB |
| Animated Ivy, Tomato's PBR Vanilla Ivy | 82048 / 346988, 176636 / 739113 | 1.1, 1.0 | 30 MB |

Total: about 22.0 GB. With Faultier's 1k AIO (736824, 3.1 GB) instead of the 2k: about 15.9 GB.

## The mods

What each one does and why it was picked is in the old list's notes [O]; this section only adds what changed.

- **Faultier's PBR Skyrim 3.0** (2026-06-19, 1.9M downloads): requires Community Shaders, PGPatcher and SMIM; the
  landscapes file is separate and not used here. Install order from its page: mesh fixes, then Lux, then the PBR
  architecture mods for the places it skips, then the AIO over them, then PGPatcher's output last. Incompatible
  with Terrain Parallax Blending Fix, Majestic Landscapes, Icy or Snowy Windhelm, RUGNAROK and Detailed Rugs,
  none of which the list has. Its plugins make no critical changes, so it can be added and removed at any time [R].
  28 of 242 Wabbajack lists name it; ElderTeej, FILFY, Garuda and CSVP pin the 2k AIO (736780) [R, usage].
- **2k against 1k** (Faultier's page [R]): the 2k AIO halves textures above 2k; clutter stays mostly unchanged.
  The 1k halves everything again: "Architecture will mostly be at vanilla res." PBR costs some speed and more
  VRAM than vanilla.
- **TomatoRim PBR Landscapes 1.7** (2026-09-30): the 2K file is still 1.6, with a 1.7 update file on top. It
  lists Landscape Fixer, BDS 3.6, PGPatcher and Community Shaders 1.5.2+ as needed, Icy Mesh Remaster as
  recommended, and Blended Roads' ESP only for lists without Northern Roads [R].
- **Tomato's Whiterun Remake 2.3.1:** its five other Whiterun mods are "Recommended and Supported", not required
  [R]. Riften's Medieval Towers roof swap only matters with Medieval Towers. Vanaheimr Mines and Caves recommends
  Vanaheimr Landscapes "for consistency"; the old list ran it on TomatoRim [O].
- **NOTWL PBR** lists Snowier Spruce Trees only "for the patch". Seasons of Skyrim is optional everywhere it shows
  up (NOTWL, PBR Flora Overhaul, Diverse shrubs): pick the non-seasonal options [R].
- **DrJacopo's grass library** needs Community Shaders' Grass Lighting: Community Shaders 2.0.2 ships it, with
  TruePBR and Subsurface Scattering, as core features (`Shaders/Features/*.ini` in the lab's copy) [L].
- **Newer than the old list:** Merethic Grasslands PBR 1.2.0 (was 1.1.0), Cathedral PBR Plants 2.11, Diverse
  shrubs 2.3.2, ERM 1.2.1, Northern Roads Patches Compendium 8.0.0, Patch Collection 1.41.1, PGPatcher 2.5.0 [R].

## PGPatcher on the player's PC

- `PGPatcher.exe --autostart` skips the launcher and regenerates the output from scratch; `--autostart-update`
  updates it in place. It reads its settings from its config folder, so Sovngarde writes them first: game folder,
  MO2 instance and profile, output folder, the patchers (TruePBR) [R, `PGPatcher/src/main.cpp`].
- It must run inside MO2's virtual file system, as MO2 starts the game, and it checks for that [R].
- With `--autostart` it shows a progress window, then a completion dialog that waits for OK or Retry. Its log
  says "PGPatcher took N seconds to complete" first, so Sovngarde can wait for that line and close the dialog.
  Errors also go to message boxes through its logger: the run must watch for those too [R].
- Its output goes into one mod at the end of the order ("one output mod per generator", CONFLICTS.md). It has to
  run again whenever the list's textures or meshes change, like the cleaning (`clean::is_current`).
- PGTools, its command-line sibling, only patches a folder of meshes, without plugins: not enough here [R].
- Not measured: how long it takes and how big the output is on this set. The lab run will say.

## Fit with this list

- **Lux:** Faultier's page puts Lux below its AIO. Northern Roads and Lux Via both rebuild roads and bridges; the
  Patches Compendium has Lux Via patches and asks for Northern Roads and its patches at the very bottom of the load
  order [R]. Lux Via's own patch hub options get checked again in the lab.
- **Community Shaders:** TruePBR, Grass Lighting and Subsurface Scattering are built in [L]. Terrain Blending,
  Terrain Variation and Terrain Helper are in the list; how they look on TomatoRim's ground wasn't checked in the
  old list either [O].
- **Creation Club:** the Nordic Cut Patch Collection carries the Tundra Homestead patch the old list needed [O].
- **INI:** TomatoRim needs `bEnableProjecteUVDiffuseNormals=1` in SkyrimPrefs.ini [O]: a list option.
- **Plugins:** Faultier's AIO has seven ESPs, Northern Roads' patches are ESP-FE flagged, and PGPatcher adds its
  own. Counted after the lab install (CONFLICTS.md, "Plugin budget").
- **LOD:** distant terrain and trees keep vanilla LOD until xLODGen and DynDOLOD run, which is another generator
  and another decision. Expect seams at the LOD edge [O].
- **Save safety:** Northern Roads and Nordic Cut change the world: a new game. List 0.5.0 asks for one.

## Lab install

The 54 files above went into `Curation` on 2026-12-07, with `curate install` and the choices below [L].

- **Installer choices:** the old list's where its notes record them [O], the author's recommended ones elsewhere.
  - SMIM: Everything. Base Object Swapper: the 1.5.97 DLL.
  - Better Dynamic Snow: brighter snow, default walkway UVs, no projected texture (TomatoRim ships its own), and
    No Glacier Snow, which TomatoRim asks for.
  - Tomato's Whiterun, Riften and TomatoRim Landscapes: every recommended option. Whiterun's field grass comes
    from TomatoRim. Vanaheimr's blending meshes: the Lux version.
  - ERM: meshes only, with "Blended ERM". TomatoRim's page: ERM "Just meshes. 'blended' version is also
    optional" ("blended was in screenshots") [R]. ERM's PBR textures lost 10 of their 14 files to TomatoRim's,
    so they are off in the lab and leave the set.
  - Patches Compendium: Regular Northern Roads (not Lux Via Clutter), the Rocks Patch, Additional Roads, USSEP
    Additions and the Floating Plants Fix. No Ultimate Grass Fix, which its author advises against.
  - Patch Collection: Lux, Lux Orbis, Lux Via, the six Creation Club patches, Live Another Life, and the Blended
    Roads Solitude Bridge Fix (TomatoRim's Solitude bridge is Blended Roads-based). Not the experimental "Lux
    Via - NR bridges", and not the Better Dynamic Snow patch, which is for 2.11 and older.
  - NOTWL: Autumn Rift, no Seasons files. Nordic Cut: no swaps or scaling. Its Patch Collection: Live Another
    Life, CC Tundra Homestead, Lux Via, Northern Roads and Lux.
  - Plants, all non-seasonal. Cathedral PBR Plants: default colours, dark orange dragon's tongue, no glow, dry
    mushrooms. PBR Flora Overhaul: its defaults without clover, cabbage, Reach trees and driftwood, as in the old
    list [O]. Diverse shrubs: the Reach, yellow and fall forest shrubs and the vine maple only. Animated Ivy:
    farmhouse ivy through Base Object Swapper and the vanilla stonewall.
- **One file added:** the Floating Objects Fix's Lux Via file (112127 / 699514, 1.1 KB), which the old list had
  [O]. It wasn't in the approved set; the owner said yes to it on 2026-12-07. It is one Base Object Swapper INI
  that moves 18 of Lux Via's objects, all of which exist in the installed `Lux Via.esp`. It sits just above the
  main fix and shares no file or record.
- **Sections:** Base Object Swapper in Foundation, SMIM just before Assorted Mesh Fixes, and four new sections:
  Landscape after Shaders, then Trees & Grass and Plants, and Architecture after Lighting, with Faultier's AIO
  last, as its page orders it.
- **Plugins:** 187 active, 25 of them full. 10 of the full ones are outside the base game and Creation Club.
- **Load order:** one LOOT rule, from the old list: `Northern Roads.esp` after Nordic Cut and Lux Via's plugin, as
  both patch packs ask. LOOT puts `PGPatcher.esp` with the masters, since it is ESM-flagged; `PG_1.esp` loads last.
- **Asset conflicts kept on purpose:**
  - Faultier's AIO wins over the mods that fill its gaps (Tomato's mods, Vanaheimr, Tomato's ivy, PBR Flora's
    tendril vines), over SMIM and Assorted Mesh Fixes, and over Lux's window masks, which match its windows.
  - Faultier's Soul Cairn ground and mine floor win over TomatoRim's. Vanaheimr's caves win over TomatoRim.
  - The Northern Roads fixes win over Northern Roads. Merethic's grass meshes win over DrJacopo's library.
- **Changed after the conflict review:**
  - Five of Faultier's files are hidden. Whiterun's Lux window mask: Tomato's windows bring their own, and the old
    list hid it too, with the owner's OK [O]. And four fire meshes where Embers XD's embers should show:
    `_byoh/furniture/ovenmarker.nif`, `clutter/giant/giantsmokestack01.nif`, `clutter/helgen/burntrubblecart01.nif`
    and `clutter/woodfires/cookingstand01.nif`. PGPatcher still makes Embers XD's copies PBR.
  - Cathedral PBR Plants loads after PBR Flora Overhaul. Its 8 mountain flower textures match Cathedral's 3D
    meshes, which are the ones in use.
- **Records:** SSEEdit compared 10,171 records. None is critical. The navmesh losses are Northern Roads rebuilding
  its cells, and its Lux Via patch doing the same over Lux Via. Two Northern Roads records end up won by a plugin
  that doesn't know it. One is a Solstheim worldspace record that Northern Roads doesn't change. The other is
  Windhelm's docks cell: `Lux Orbis CS.esp` puts the vanilla water type back over Update.esm, USSEP, the Fishing
  Creation Club, Northern Roads and Lux Orbis. That one predates this set.
- **NOTWL against USSEP 4.2.5b:** NOTWL and Nordic Cut point at 5 and 32 USSEP forms. All of them exist in 4.2.5b,
  so there are no unresolved references.
- **PGPatcher:** 38 seconds, 12,287 files, 1.5 GB, 2,478 TruePBR entries, no error. The one warning is a game
  voice file with a non-ASCII name.
- **PGPatcher with all six patchers** (2026-12-07, the owner turned on Upgrade Parallax to Complex Material, Fix
  Vanilla Subsurface Scattering and Add Hair Flow Map): 44 seconds, 16,134 files, 2,478 TruePBR entries, the same
  one warning. 365 meshes point at a `_flow.dds` and 15 textures are subsurface scattering maps.
- **Vanilla Hair Flow Maps** (149011 / 653312, 14.0 MB, the owner said yes on 2026-12-07): the flow maps for the
  base game's hair that Add Hair Flow Map needs. 40 files, in Shaders after Hair Specular, no conflict. Its page
  asks for PGPatcher's output to win over it, which it does: the output is on top.
- **Startup test of the candidate** after that run: main menu 23 s after Play, 11 of 11 SKSE plugins, the one known
  Community Shaders error (no FullScreenBlur adapters), and nothing new in Overwrite.
- **The owner's test** (2026-12-07): a few minutes in the candidate. It looks good; there are some bugs in the
  architecture, not important to solve now. Which ones isn't recorded yet.
- **In list 0.5.0** (2026-12-07): all 55 files, in the lab's order, with the projected UV setting (`projected-snow`)
  and `[pgpatcher]`. ERM's PBR textures stay out.
- **The one-click install** (2026-12-07): into `Default` it matches the lab (`curate diff`), and PGPatcher there
  wrote the same 16,134 files and 2,478 TruePBR entries in 39 s. Its fingerprint differs from the lab's, as it
  should: the settings name each profile's output, and the installer records its own archive names. The installed
  list starts in 20 s and passed the in-world test (16 of 16, save and load). The modlist step downloaded the 55
  files again (20 GB): its cache didn't read the lab's archives in MO2's downloads. Since 2026-12-09 it does: a lab
  archive whose BLAKE3 is the list's is hard-linked into the cache, so the next check downloads none of them.

## Not verified

- Which architecture bugs the owner saw, and which mod makes them.
- How long PGPatcher takes on a slower PC than the lab's.
- Whether Landscape Fixer's blending is missed next to Community Shaders' Terrain Blending. Look again when it gets
  a command line.
- VRAM use at 2k on a mid-range card.
