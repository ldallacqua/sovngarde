# Changelog

Each version says whether it's safe for an existing save. Changes are marked **Added**, **Updated**, **Moved**,
**Removed**, **Fixed** or **Changed** (settings), with the review's results under each one. How to write an entry:
"Write the changelog" in [../docs/curation/MANIFEST.md](../docs/curation/MANIFEST.md).

## 0.8.0 (2026-12-30): new game required

Lumina replaces Lux: new light in every interior, with real shadows, darker corners, and sun that draws the windows on the
floor. The list is now 116 mods and 23.1 GB. The manifest says `savesFrom = "0.8.0"`: older saves use plugins that
left. Research: [lighting.md](research/lighting.md).

- **Added, Lighting section:**
  - Lumina 1.0.5 ([Nexus 197082](https://www.nexusmods.com/skyrimspecialedition/mods/197082), file 862840), with the Default templates, its own candle horns and its patch for Window
    Shadows Ultimate
  - Luma Utility 2.1.0.0 ([Nexus 177961](https://www.nexusmods.com/skyrimspecialedition/mods/177961), file 832718) and XEMI Utility 1.7.0.0 ([Nexus 159084](https://www.nexusmods.com/skyrimspecialedition/mods/159084), file 810289), which Lumina
    needs
  - Interior DALC Fix 1.0.1 ([Nexus 187914](https://www.nexusmods.com/skyrimspecialedition/mods/187914), file 793569), which Lumina's page recommends
  - Window Shadows Ultimate 1.4.7 ([Nexus 150494](https://www.nexusmods.com/skyrimspecialedition/mods/150494), file 852247), with the window masks of Faultier's and Tomato's textures
  - Sovngarde Local Shadows, one file of the list's own: Lumina's local shadow setting, under the Golden Hour preset
- **Removed:** Lux with its update and Patch Hub, Lux Orbis with its Patch Hub, Lux CS, and ISL Helper. Why: the owner
  chose Lumina, which doesn't work with Lux, lights the towns' lamps itself, and doesn't recommend ISL Helper. Lux Via
  stays for the roads.
- **Changed, installers:** CS Light with its Lumina choices, Embers XD with its standard plugins, Vanaheimr's mine blending
  with the vanilla version, and the Northern Roads and Nordic Cut patches without their Lux and Lux Orbis plugins. Their
  names now end in "(Lumina)", so an update from 0.7.0 installs them again instead of keeping the old choices.
- **Fixed, the text of Tree Wind:** it said the wind was off until turned on in the menu. It is on once installed.
- **Conflicts:** Lumina wins over NAT III and Particle Patch on light beam meshes, and over NAT III on the weathers of
  Blackreach and Apocrypha, on purpose. The outdoor skies stay NAT III's. PGPatcher still patches 96
  of Lumina's meshes. Lumina changes back 41 records of the unofficial patch and 12 of Update.esm, and Window Shadows
  Ultimate 119: positions, states and weather links of references they relight. `curate reverts` finds no seam in the
  water.
- **Load order:** `Lumina.esp` loads after `Embers XD.esp`, by a rule in `loot/userlist.yaml`, as Lumina's page asks. A
  second sort changes nothing.
- **Look:** windows seen from outside at night are whiter, without the gold Lux Orbis gave them.
- **Checked, the CPU in Whiterun and Riverwood** (the owner's report): it is the NVIDIA driver compiling shaders at a new
  place or view, and it did the same before 0.7.0
  ([community-shaders.md](research/community-shaders.md)). Nothing in the list was changed for it.
- **Tested:** the release candidate in its final order, with its own PGPatcher output and distant world: 16 of 16 stops,
  save and load. Interiors, towns at night and roads were compared with 0.7.0 in pictures of the same views.
- **Tested, the one-click install:** over an installed 0.7.0, with the lab's files as the result, and PGPatcher with the
  same 16,307 files and 0 errors. The in-world test of that install passed too, 16 of 16 stops with save and load, while
  its distant world was still the one 0.7.0 made.
- **After the update, make the distant world again** (Ready stage). Until then the game skips the old one's plugins,
  which need Lux, so far objects can be wrong.
- **Not tested:** the owner playing it.
- **Not measured:** the frame rate against 0.7.0.

## 0.7.0 (2026-12-22): safe for saves from 0.5.0 on

The distant world: what you see from far away now matches the list's trees, mountains, roads and ground. It is made on
the player's PC, after the mods, with one button on the Ready stage
([decision 0004](decisions/0004-generate-lod-on-the-players-pc.md)). Nine new files, 0.1 GB, and three programs, 69 MB;
the list is now 117 mods and 23.6 GB. Needs Sovngarde 0.1.8. Research: [lod.md](research/lod.md).

- **Added, new LOD section** (after Weather & Water, lowest first):
  - DynDOLOD Resources SE 3 Alpha 60 ([Nexus 52897](https://www.nexusmods.com/skyrimspecialedition/mods/52897), file 840833)
  - DynDOLOD DLL NG Alpha 43 ([Nexus 97720](https://www.nexusmods.com/skyrimspecialedition/mods/97720), file 802882)
  - LOD Model Library for DynDOLOD 1.8.3 ([Nexus 87521](https://www.nexusmods.com/skyrimspecialedition/mods/87521), file 763408)
  - Far Object LOD Improvement Project SSE 1.1 ([Nexus 79197](https://www.nexusmods.com/skyrimspecialedition/mods/79197), file 347734)
  - ERM - Enhanced Rocks and Mountains - DynDOLOD Add-On 1.0.1 ([Nexus 88754](https://www.nexusmods.com/skyrimspecialedition/mods/88754), file 417049)
  - Nature of the Wild Lands 3.14 - 3D hybrid LODs and regions addon 1.2.2 ([Nexus 133619](https://www.nexusmods.com/skyrimspecialedition/mods/133619), file 677319)
  - Northern Roads Bug Fixes - Adjusted the position of a bridge's dyndolod model 1.0 ([Nexus 160185](https://www.nexusmods.com/skyrimspecialedition/mods/160185), file 670122)
  - HD Terrain Noise Texture 1.1.1 ([Nexus 47057](https://www.nexusmods.com/skyrimspecialedition/mods/47057), file 721484)
  - xLODGen Resource - SSE Terrain Tamriel 2.0, the Extend file ([Nexus 54680](https://www.nexusmods.com/skyrimspecialedition/mods/54680), file 401159). It is on only while the
    ground is made: the game never loads its plugin.
- **Added, the distant world's programs** (`[lod]`): FasterNGIO 1.6 ([Nexus 194151](https://www.nexusmods.com/skyrimspecialedition/mods/194151), file 821533),
  xLODGen 132 ([GitHub](https://github.com/sheson/xLODGen/releases/tag/v132)) and DynDOLOD 222.1 ([Nexus 68518](https://www.nexusmods.com/skyrimspecialedition/mods/68518), file 845098).
- **Conflicts:** only far models, their textures and DynDOLOD's own scripts, each won on purpose by the mod higher in the
  section. No record is changed by another plugin too.
- **Load order:** one new plugin, `FOLIP.esp`. `DynDOLOD.esm`, `DynDOLOD.esp` and `Occlusion.esp` are made on each PC and
  aren't in the list's order.
- **Saves:** no plugin was removed. Copies of two real saves, one from 0.5.0 in Riverwood and one from 0.4.0 in the
  starting cell, loaded on 0.7.0 with the distant world on and ran for 30 seconds each. Making the distant world again
  later, after the mods change, replaces plugins the saves use: the app asks first.
- **Not measured:** the frame rate with the distant world on.

## 0.6.0 (2026-12-22): safe for saves from 0.5.0 on

New weathers and water: NAT III under the Golden Hour preset, Natural Waterfalls and
Simplicity of Sea. Community Shaders 2.0.8 and its updated features, darker interiors and nights, and Riverwood's river
without its seam. Seven new files, 0.4 GB; the list is now 108 mods and 23.4 GB. Research:
[weather-water.md](research/weather-water.md). The list accepts saves from 0.5.0 on, but no
0.5.0 save has been tested on it: keep a copy of yours.

- **Added, new Weather & Water section** (after Architecture): NAT.ENB III 3.1.1C-F
  ([Nexus 27141](https://www.nexusmods.com/skyrimspecialedition/mods/27141), file 394915); Golden Hour - NATIII 1.0.4
  ([Nexus 202189](https://www.nexusmods.com/skyrimspecialedition/mods/202189), file 852758); Remove NAT III Mist Particles 1.0
  ([Nexus 140084](https://www.nexusmods.com/skyrimspecialedition/mods/140084), file 587611); No Floating Mountain Fogs 1
  ([Nexus 180903](https://www.nexusmods.com/skyrimspecialedition/mods/180903), file 756050); Simplicity of Sea 0.11
  ([Nexus 56520](https://www.nexusmods.com/skyrimspecialedition/mods/56520), file 860684); Water Effects Brightness and Reflection
  Fix 0.6 ([Nexus 63862](https://www.nexusmods.com/skyrimspecialedition/mods/63862), file 649686); Natural Waterfalls 3.9
  ([Nexus 87261](https://www.nexusmods.com/skyrimspecialedition/mods/87261), file 840555). Why: the list ran the game's own weathers
  and water. The owner approved the look from pictures (2026-12-22).
  - **Files:** NAT III is hidden on Nexus and its file is archived. It still downloads by id. Keep a backup.
  - **Installer:** Simplicity of Sea with the 4K texture, its water tweaks and flow maps; the Nchardak waterfall fix;
    Natural Waterfalls with Brighter Foam, 2K textures, Blackreach, Sound FX and the ERM patch, without its water
    overhaul.
  - **Hidden in NAT III:** its INI, which would override the graphics settings, and eight meshes and textures (fires, a
    candle flame, a torch sconce, a reflection) that belong to Embers XD, Faultier's PBR Skyrim and Lux.
  - **Conflicts:** Natural Waterfalls wins over Water Effects Brightness and Reflection Fix on 43 meshes, on purpose.
    NAT wins over USSEP on 9 records and 5 meshes. Simplicity of Sea drops a USSEP flag on four water activators.
  - **Load order:** NAT loads before Northern Roads, by a rule in `loot/userlist.yaml`. `Natural Waterfalls.esp` takes a
    full slot; the other eight plugins are light.
- **Updated:** Community Shaders 2.0.2 → 2.0.8 ([Nexus 86492](https://www.nexusmods.com/skyrimspecialedition/mods/86492),
  file 861087), with Screen Space GI 4.3.6 (861088), Skylighting 1.6.4 (860723), Physical Sky 0.2.2 (860726), Post
  Processing 1.0.1 (860725), Exponential Height Fog 2.0.1 (860728), Advanced Skin 0.3.1 (860727), Hair Specular 1.1.4
  (860763), Wetness Effects 4.0.1 (850344), Grass Optimizations 1.3.1 (850345) and Procedural Aurora 1.0.1 (850346).
  CS Light 2.0.1 → 2.0.2 ([Nexus 138443](https://www.nexusmods.com/skyrimspecialedition/mods/138443), file 851229):
  its installer asks one more question, and the same 34 files go in.
- **Fixed, bright interiors:** Physical Sky's interior exposure file stays out (`hide`). It lifted Lux's dark rooms.
- **Fixed, Riverwood's river:** `Northern Roads - Floating Plants Fix.esp` put an old water type back on two cells,
  with a straight seam by the water wheel. `Nature of the Wild Lands - Northern Roads Patch.esp`, which has the right
  water, now loads after it (`loot/userlist.yaml`).
- **Fixed, two more stretches of river:** `Northern Roads - Rocks Patch.esp` did the same at 25,-17, and put marsh water
  in the river by Fort Snowhawk (-14,15). It now loads before `Northern Roads - Lux Via patch.esp` and `Northern Roads -
  Collision and Placement Fix.esp`, as the second one's page asks. `curate reverts` finds no seam left.
- **Changed, for Golden Hour:** three options with one choice each. `sky-preset` picks it in Community Shaders, once. `interior-exposure` keeps dark rooms dark
  (`AdaptationRange` -2.43 to 0 instead of -5.5 to 2.5), and `night-exposure` keeps nights dark (from -2.5 instead of
  -5). The list now needs Sovngarde 0.1.7.
- **Load order:** LOOT also moves Lux Orbis before Northern Roads, and SMIM after Particle Patch. A second sort
  changes nothing.
- **Tested:** startup and in-world tests on the release candidate in its final order (16 of 16 stops, save and load),
  which also has the weather and water mods. Riverwood's river and six places the new order changed were checked in
  pictures the test took: no seam and no floating rock in them.
- **Tested, as a new player:** the release candidate without this PC's Community Shaders settings. Golden Hour is active
  on the first start, and 12 views in a cave, a mine and a ruin are as dark as the ones the owner chose.
- **Tested, the one-click install** (2026-12-22): the Mod list stage put the seven mods in, and `curate diff` finds no
  difference from the lab (121 mods, 131 plugins). In-world test on the installed list: 16 of 16 stops, save and load.
  Embers XD's giant and ground campfires show in the pictures.
- **Not tested:** the owner playing it, and a save from 0.5.0.

## 0.5.0 (2026-12-07): new game required

A PBR world: TomatoRim's landscapes with Northern Roads, Nature of the Wild Lands with Nordic Cut, Merethic
Grasslands, 3D plants, and Faultier's PBR Skyrim with Tomato's towns, which PGPatcher patches on the player's PC. 55
new files, 20.0 GB; the list is now 23.0 GB. The manifest says `savesFrom = "0.5.0"`. Research:
[pbr.md](research/pbr.md).

- **Added, new Landscape section** (after Shaders): Better Dynamic Snow SE 3.6.0
  ([Nexus 9121](https://www.nexusmods.com/skyrimspecialedition/mods/9121), file 413653); Enhanced Rocks and
  Mountains - Meshes 1.2.1 ([Nexus 121336](https://www.nexusmods.com/skyrimspecialedition/mods/121336), file 810908);
  Icy Mesh Remaster 3.40 ([Nexus 73381](https://www.nexusmods.com/skyrimspecialedition/mods/73381), file 801268); Icy
  Mesh Remaster - IcyFixes 3.40 ([Nexus 73381](https://www.nexusmods.com/skyrimspecialedition/mods/73381), file
  801266); Northern Roads 1.3.1 ([Nexus 77530](https://www.nexusmods.com/skyrimspecialedition/mods/77530), file
  391852); Northern Roads - Patches Compendium 8.0.0
  ([Nexus 77893](https://www.nexusmods.com/skyrimspecialedition/mods/77893), file 794461); Northern Roads - Fixes and
  Optimization 8.0.0 ([Nexus 77893](https://www.nexusmods.com/skyrimspecialedition/mods/77893), file 794460); Northern
  Roads - Collision and Placement Fix 2.1.1
  ([Nexus 112554](https://www.nexusmods.com/skyrimspecialedition/mods/112554), file 699898); Northern Roads - Floating
  Objects Fix 1.4 ([Nexus 112127](https://www.nexusmods.com/skyrimspecialedition/mods/112127), file 699513); Northern
  Roads - Floating Objects Fix - Lux Via 1.2
  ([Nexus 112127](https://www.nexusmods.com/skyrimspecialedition/mods/112127), file 699514); Northern Roads -
  Collision Box Fix in Whiterun 1.0.0 ([Nexus 137238](https://www.nexusmods.com/skyrimspecialedition/mods/137238),
  file 575863); Northern Roads Patch Collection 1.41.1
  ([Nexus 77386](https://www.nexusmods.com/skyrimspecialedition/mods/77386), file 812353); TomatoRim PBR Landscapes
  1.6 ([Nexus 177621](https://www.nexusmods.com/skyrimspecialedition/mods/177621), file 752604); TomatoRim PBR
  Landscapes - Update 1.7 ([Nexus 177621](https://www.nexusmods.com/skyrimspecialedition/mods/177621), file 806998);
  TomatoRim PBR - Northern Roads 1.0 ([Nexus 177621](https://www.nexusmods.com/skyrimspecialedition/mods/177621), file
  744322). Why: PBR ground, rocks and mountains (TomatoRim), with the rock, ice and snow mods its page names, and
  Northern Roads, which the old list ran with it.
  - **Installer:** Better Dynamic Snow 3.6 with No Glacier Snow and no projected texture, as TomatoRim asks; ERM's
    meshes only, Blended; the Patches Compendium's Regular Northern Roads, Rocks Patch, Additional Roads, USSEP
    Additions and Floating Plants Fix; the Patch Collection's Lux, Lux Orbis, Lux Via, Live Another Life, Creation
    Club and Solitude bridge patches; TomatoRim's recommended options. TomatoRim's Landscape Fixer stays out:
    Community Shaders' Terrain Blending does that job.
  - **Conflicts:** TomatoRim wins over ERM and Icy Mesh Remaster on 3 meshes each and over Assorted Mesh Fixes on 3,
    on purpose. Northern Roads' fixes win over Northern Roads on 78 meshes. Records: Northern Roads rebuilds its
    cells' navmeshes, also over Lux Via's, which its Lux Via patch carries.
- **Added, new Trees & Grass section:** Nature of the Wild Lands 3.14
  ([Nexus 63604](https://www.nexusmods.com/skyrimspecialedition/mods/63604), file 661793); NotWL - Nordic Cut 1.2.2
  ([Nexus 161936](https://www.nexusmods.com/skyrimspecialedition/mods/161936), file 789072); NotWL - Nordic Cut -
  Patch Collection 1.2.2 ([Nexus 161936](https://www.nexusmods.com/skyrimspecialedition/mods/161936), file 789073);
  Nature of the Wild Lands - PBR 1.1.0 ([Nexus 150319](https://www.nexusmods.com/skyrimspecialedition/mods/150319),
  file 819374); DrJacopo's - 3D Landscapes and Grass Library 16.53
  ([Nexus 80687](https://www.nexusmods.com/skyrimspecialedition/mods/80687), file 689307); Merethic Grasslands -
  Vanilla - Faultier's - Vanaheimr 2.3 ([Nexus 164058](https://www.nexusmods.com/skyrimspecialedition/mods/164058),
  file 794998); Merethic Grasslands PBR 1.2.0
  ([Nexus 193219](https://www.nexusmods.com/skyrimspecialedition/mods/193219), file 847297). Why: new trees, shrubs
  and grass that keep the game's tree placement (Nordic Cut), with their PBR textures.
  - **Checked:** NOTWL's page names game version 1.6.1130; the lab found every one of the 37 USSEP forms NOTWL and
    Nordic Cut point at in USSEP 4.2.5b, so nothing is unresolved on 1.5.97.
- **Added, new Plants section:** Cathedral - 3D Mountain Flowers 2.0
  ([Nexus 41312](https://www.nexusmods.com/skyrimspecialedition/mods/41312), file 284821); Mountain Flowers - Base
  Object Swapper 0.4 ([Nexus 60756](https://www.nexusmods.com/skyrimspecialedition/mods/60756), file 852161);
  DrJacopo's - 3D Clover Plant (Nexus Version) 4
  ([Nexus 68793](https://www.nexusmods.com/skyrimspecialedition/mods/68793), file 570812); DrJacopo's - 3D Deathbell
  (Low Poly Nexus Version) 1.1 ([Nexus 76460](https://www.nexusmods.com/skyrimspecialedition/mods/76460), file
  321269); DrJacopo's - 3D Dragons Tongue 1.2
  ([Nexus 85694](https://www.nexusmods.com/skyrimspecialedition/mods/85694), file 363180); DrJacopo's - 3D Lavender
  (Low Poly Nexus Version) 1.3 ([Nexus 68310](https://www.nexusmods.com/skyrimspecialedition/mods/68310), file
  285641); DrJacopo's - 3D Nightshade 2.4 ([Nexus 81284](https://www.nexusmods.com/skyrimspecialedition/mods/81284),
  file 347159); DrJacopo's - 3D Pine Shrubs 1.2
  ([Nexus 94791](https://www.nexusmods.com/skyrimspecialedition/mods/94791), file 405900); DrJacopo's - 3D Snow
  Berries 1.0 ([Nexus 69415](https://www.nexusmods.com/skyrimspecialedition/mods/69415), file 292317); DrJacopo - 3D
  Stonecrop 1.2 ([Nexus 110726](https://www.nexusmods.com/skyrimspecialedition/mods/110726), file 469404);
  DrJacopo's - 3D Sword Ferns (Low Poly Nexus Version) 4
  ([Nexus 82978](https://www.nexusmods.com/skyrimspecialedition/mods/82978), file 399785); DrJacopo's - 3D Thicket and
  Dead Shrub (Low Poly Nexus Version) 1 ([Nexus 86392](https://www.nexusmods.com/skyrimspecialedition/mods/86392),
  file 365808); DrJacopo's - 3D Thistle 2.1 ([Nexus 67619](https://www.nexusmods.com/skyrimspecialedition/mods/67619),
  file 351138); DrJacopo's - 3D Tundra Cotton 2.0
  ([Nexus 68068](https://www.nexusmods.com/skyrimspecialedition/mods/68068), file 287564); DrJacopo - 3D Tundra Shrubs
  1.1 ([Nexus 108747](https://www.nexusmods.com/skyrimspecialedition/mods/108747), file 459428); Cathedral - Mushrooms
  1.0 ([Nexus 26103](https://www.nexusmods.com/skyrimspecialedition/mods/26103), file 93887); A Nirnroot 1.0
  ([Nexus 80281](https://www.nexusmods.com/skyrimspecialedition/mods/80281), file 338755); PBR Waterplants 1.0
  ([Nexus 129928](https://www.nexusmods.com/skyrimspecialedition/mods/129928), file 627769); PBR Flora Overhaul 2.8.3
  ([Nexus 148782](https://www.nexusmods.com/skyrimspecialedition/mods/148782), file 778084); Cathedral PBR Plants 2.11
  ([Nexus 135836](https://www.nexusmods.com/skyrimspecialedition/mods/135836), file 838061); Diverse high-quality PBR
  shrubs 2.3.2 ([Nexus 154489](https://www.nexusmods.com/skyrimspecialedition/mods/154489), file 837915); Animated Ivy
  1.1 ([Nexus 82048](https://www.nexusmods.com/skyrimspecialedition/mods/82048), file 346988); Tomato's PBR Vanilla
  Ivy 1.0 ([Nexus 176636](https://www.nexusmods.com/skyrimspecialedition/mods/176636), file 739113). Why: the game's
  flat plant cards become 3D plants, with PBR textures for them.
  - **Conflicts:** Cathedral PBR Plants wins over PBR Flora Overhaul on 8 mountain flower textures, which match
    Cathedral's 3D meshes, and over DrJacopo's pine shrubs on 4 meshes, on purpose. The Base Object Swapper version of
    Cathedral's mountain flowers replaces its plugin, as its page asks.
- **Added, new Architecture section** (after Lighting): Tomato's Imperial Forts Remake - PBR or Complex Material 2.0
  ([Nexus 172845](https://www.nexusmods.com/skyrimspecialedition/mods/172845), file 776148); TomatoRim - Farmhouses
  PBR and CM 9000 ([Nexus 135774](https://www.nexusmods.com/skyrimspecialedition/mods/135774), file 800717); Tomato's
  Whiterun Remake - PBR or Complex Material 2.3.1
  ([Nexus 173747](https://www.nexusmods.com/skyrimspecialedition/mods/173747), file 781995); Tomato's Riften and
  Ratway - PBR or Complex Material 1.2 ([Nexus 157340](https://www.nexusmods.com/skyrimspecialedition/mods/157340),
  file 767020); Vanaheimr - Mines and Caves - Complex Material - PBR 5.0
  ([Nexus 137033](https://www.nexusmods.com/skyrimspecialedition/mods/137033), file 724119); Vanaheimr - Mines and
  Caves - Blending Meshes 5.0 ([Nexus 137033](https://www.nexusmods.com/skyrimspecialedition/mods/137033), file
  724089); Faultier's PBR Skyrim 3.0 ([Nexus 125308](https://www.nexusmods.com/skyrimspecialedition/mods/125308), file
  736780). Why: Faultier's PBR Skyrim covers towns, ruins, clutter and dungeons; Tomato's and Vanaheimr's mods cover
  the places it skips.
  - **Installer:** Faultier's 2k AIO, over the others, as its page orders. It hides 5 files: Whiterun's Lux window
    mask (Tomato's windows bring their own; the old list hid it too, with the owner's OK) and 4 fire meshes where
    Embers XD's embers should show.
  - **Conflicts:** Faultier's wins on purpose over the game on 655 meshes, USSEP on 112, SMIM on 101, Vanaheimr on 60
    textures, TomatoRim on 45 files, Assorted Mesh Fixes on 29 and Particle Patch on 20 meshes. Details in each mod
    file.
- **Added to Foundation:** Base Object Swapper 3.5.0
  ([Nexus 60805](https://www.nexusmods.com/skyrimspecialedition/mods/60805), file 794962), the 1.5.97 DLL; 4.0.0 moved
  its config folders. **Added to Fixes:** Static Mesh Improvement Mod - SMIM 2.08
  ([Nexus 659](https://www.nexusmods.com/skyrimspecialedition/mods/659), file 59069), Everything, which Faultier's
  needs. **Added to Shaders:** Vanilla Hair Flow Maps 1.0
  ([Nexus 149011](https://www.nexusmods.com/skyrimspecialedition/mods/149011), file 653312), the hair flow maps Hair
  Specular uses. Why: the plant, ivy and road fixes swap objects with Base Object Swapper.
- **Added, PGPatcher on the player's PC** ([decision 0003](decisions/0003-pgpatcher-on-the-players-pc.md)): the
  `modlist` step downloads PGPatcher 2.5.0 (99 MB, GitHub) and runs it after the mods, nothing to click, into the mod
  "Sovngarde PGPatcher" on top, its plugins last. Patchers: PBR, parallax, complex material, parallax upgraded to
  complex material, the game's subsurface scattering fixed, and hair flow maps. Without it most of the PBR set doesn't
  show.
  - **Checked:** in the lab, 44 seconds by PGPatcher's count, 16,134 files, 2,478 PBR entries, no error. The one
    warning is a game voice file with a non-ASCII name. The step runs it again whenever its output is out of date.
- **Changed, snow on objects** (`projected-snow`, a setting the list always makes):
  `bEnableProjecteUVDiffuseNormals = 1` under `[Display]` in SkyrimPrefs.ini, which TomatoRim needs. The Low preset
  has 0.
- **Load order:** LOOT, with the list's second rule: `Northern Roads.esp` after `NotWL - Nordic Cut.esp` and
  `Lux Via - plugin.esp`, as both Northern Roads patch packs ask (`modlist/loot/userlist.yaml`).
- **Plugins:** 105 of the list's own: 10 full and 95 light, then PGPatcher's `PGPatcher.esp` and `PG_1.esp`.
- **Needs:** Sovngarde 0.1.6 or newer (`minAppVersion`), which runs PGPatcher (manifest schema 4).
- **Saves:** a new game. Northern Roads, NOTWL and Nordic Cut, IcyFixes and Better Dynamic Snow's DisableRefs change
  cells and placed objects a running save stores.
- **Tested:** the one-click install into `Default` matches the lab (`curate diff`: 113 mods, 122 plugins, every
  recorded file), and PGPatcher there wrote the lab's 16,134 files and 2,478 PBR entries, in 39 s. The installed
  list starts (main menu in 20 s, 11 of 11 SKSE plugins, nothing new in Overwrite) and passed the in-world test:
  16 of 16 stops, save and load, no crash log. The owner played the release candidate for a few minutes: it looks
  good, with some bugs in the architecture left for later.
- **Not tested:** distant terrain and trees, which keep the game's LOD until xLODGen and DynDOLOD run (expect seams at
  the LOD edge); how long PGPatcher takes on a slower PC; VRAM at 2k on a mid-range card; an existing save.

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
