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
  1.6.1130, but its 3.14 runs on 1.5.97 with USSEP 4.2.5b in Eldergleam NG [O, S]: to check in the lab with
  SSEEdit.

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
- **Save safety:** Northern Roads and Nordic Cut change the world: a new game. List 0.4.0 already asks for one.

## Not verified

- No mod was seen in this list's game. The look depends on the owner's test.
- NOTWL 3.14 against USSEP 4.2.5b: check for unresolved references in SSEEdit after the lab install.
- PGPatcher's run time, output size and every dialog it can open, until the lab run.
- Installer options were not opened yet (`curate fomod` in the lab).
- Whether Landscape Fixer's blending is missed next to Community Shaders' Terrain Blending. Look again when it gets
  a command line.
- VRAM use at 2k on a mid-range card.
