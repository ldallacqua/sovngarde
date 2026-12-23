# Weather, water and the landscape's gaps, after Community Shaders 2.0

Checked 2026-12-09. Question: the owner asked which weather and water mods to install, looking at the old list's
decisions, the big lists and the mods most used with Community Shaders, and whether the setup misses anything
important for the landscape. Relevant parts of the list: Community Shaders 2.0.2 with Physical Sky, Post Processing,
Exponential Height Fog, Skylighting, Wetness Effects and Procedural Aurora; Lux with Lux CS; the PBR landscape
(TomatoRim, ERM, Icy Mesh Remaster, Northern Roads, Nature of the Wild Lands, Merethic); Better Dynamic Snow.

Sources:

- [O] The old list's weather research (`skyrim-modlist-decisions`, `research/weather.md`, 2026-11-03): Obsidian with
  Obsidian CS, chosen by the owner then, never shipped in this list.
- [R] Wabbajack's reports (`reports/searchIndex.json`, `modListSummary.json`), read on 2026-12-09: 242 lists, 64
  with Community Shaders. `curate usage` for the Community Shaders version each list pins.
- [R] Community Shaders' 2.0.0 release notes (Nexus article 12654) and the wiki's Vanilla Setup Guide and Water
  Effects page (modding.wiki, read in a browser: the pages need JavaScript).
- [R] The Nexus pages, file lists and posts, read with `curate info|files|describe|preview` and the browser.

The research downloaded nothing. The owner then approved the six files below, and the lab tried them ("The lab,
2026-12-09").

Marks: [R] read in the source, [O] the old list's research, [S] secondhand.

## Takeaway

- **Community Shaders 2.0 changed the question** [R]. Physical Sky, which the list has since 0.3.0, is "our path away
  from the vanilla weather system": it computes the sky, sun, moons and their light from atmosphere settings instead
  of a weather's colors. Old feature overrides are no longer read. The weather add-ons written for 1.x
  (`SKSE/Plugins/CommunityShaders/Overrides`) are silently ignored until they ship a 2.0 preset pack.
- **NAT III is hidden on Nexus, but its files still download** [R]: NAT.ENB III (27141) has status "removed", and
  its 52 files are archived. Archived files stay downloadable by id. Wabbajack's status reports (read 2026-12-05 to
  12-09) mark the weather plugin, `NAT.ENB - ESP WEATHER PLUGIN v3.1.1C - Fixed` (394915, 163,747,859 bytes), as
  Valid in 16 lists, the Hircine family on Community Shaders 2.0.4 among them. The first version of this note said
  it couldn't be installed; the owner corrected it.
- **Obsidian CS wasn't updated for 2.0** [R]. Its last file is from 2025-10-28. Its author, Bottle, now makes presets
  for Bottled Shaders, a fork. Its files (a plugin, a 109-byte INI, rain, snow, sun and mist textures) still load,
  but the tone mapping they tune is now Post Processing's job.
- **Azurite III CS was updated for 2.0** [R]: 1.2.2 and 1.2.3 came out on 2026-12-01 and 12-03, and users' posts quote
  1.2.3's "Baseline file", the 2.0 preset format [S]. Azurite is the weather of 18 of the 64 Community Shaders lists,
  tied with NAT, and Gate to SovnGoon already runs it on Community Shaders 2.0. A Physical Sky contributor made a
  Physical Sky preset for it (Azure Soul).
- **Water:** the list has no water mod, so Community Shaders' water parallax has nothing to show [R]: it needs a water
  mod with displacement maps. Simplicity of Sea is the one that fits a one-click list: it edits only water records,
  no cells and no worldspaces, so it needs no patches.
- **The landscape's biggest gap is LOD** [R]: 61 of the 64 Community Shaders lists run DynDOLOD. Ours shows vanilla
  trees, rocks and ground in the distance. That needs a generator decision, like PGPatcher's.

**Decided (the owner, 2026-12-22): NAT III**, from its archived file, with Golden Hour. Azurite is off in the lab. See
"The lab, 2026-12-22". The recommendation, question 1 and the downloads below are the first round's.

**Recommendation (2026-12-09):** replace the old pick (Obsidian) with Azurite Weathers III and Azurite III CS. Add Simplicity of
Sea, Water Effects Brightness and Reflection Fix and Natural Waterfalls for water. Install them in the lab, review
the conflicts, and test days, nights, storms, snow and water before writing the manifest.

**Needs the owner's decision:**

1. The weather: Azurite III with Azurite III CS (recommended), Obsidian with Obsidian CS (the old pick, not updated
   for 2.0), or the vanilla weathers the list runs today (what Community Shaders' default presets are tuned for).
2. LOD: whether to start the DynDOLOD round (a decision record: run it on the player's PC, or do without). Started on
   2026-12-22: [lod.md](lod.md).

**To download (round 1):**

| Mod | Nexus mod / file | Version | Size |
|---|---|---|---|
| Azurite Weathers III | 42731 / 734909 | 3.35 | 99.0 MB |
| Azurite III CS | 162153 / 850010 | 1.2.3 | 9.1 MB |
| Simplicity of Sea - Water Mod | 56520 / 817459 | 0.10 | 44.8 MB |
| Water Effects Brightness and Reflection Fix | 63862 / 649686 | 0.6 | 1.2 MB |
| Natural Waterfalls | 87261 / 840555 | 3.9 | 180.5 MB |
| No Floating Mountain Fogs | 180903 / 756050 | 1 | 588 bytes |

Total: 334.6 MB.

## What Community Shaders lists install

From Wabbajack's index, 2026-12-09. Counting lists measures adoption, not quality, and several lists share a
template (Hymns of Hircine, Journals of Jyggalag, Diaries of Dibella, Mantras of Mara, Tomes of Talos and Visions of
Vaermina are one family). None of the 64 lists has Physical Sky yet. Of the 40 whose Community Shaders file was read,
six are on 2.0: Diaries of Dibella, Hymns of Hircine, Journals of Jyggalag and Mantras of Mara (2.0.4) and CSVP
(2.0.1) run NAT with an Effects 11 ENB preset; Gate to SovnGoon (2.0.0) runs Azurite with Azurite III CS.

| Weather | Community Shaders lists | Lists |
|---|---|---|
| NAT III (with NAT.CS III in 16) | 18 | the Hircine family, In the Woods, Aurbaesence, OCM, Halls of Sovngarde, ViirSuum, ReaperGleam, CSVO, CSVP, Wanderer's Way, NG-EVO, Clearhaven, Randino |
| Azurite III (with Azurite III CS in 9) | 18 | Gate to Sovngarde (both), Gate to SovnGoon, ElderTeej, Tempus Maledictum, Ainulindale, True North, Borealis, Abyssal Skies, FUS, Thundercrown and others |
| Obsidian (with Obsidian CS in 6) | 12 | Wanderlust, Nordic Souls and Nordic Souls PBR, Lalaland, Everwild, Librum, Tuxborn, Morkeskygge, ZISS, Do Not Go Gentle |
| Astralite | 2 | Lost Legacy, Tempus Maledictum VR |
| Cathedral | 1 | Masterstroke |
| None found | 12 | A Dragonborn's Fate, Keizaal, Frostbound, ElmoRim, Legends of the Frost and others |

Water, in the same 64 lists: Natural Waterfalls 33, Skyrim Landscape and Water Fixes 31, FYX Water Mesh
Optimization 27, Simplicity of Sea 25, Water Effects Brightness and Reflection Fix 21, Green Water Cubemap Fix 21,
Water for ENB 20, Loki's Wade in Water 19, Realistic Water Two 13.

Sky and storms: Moons and Stars 42, Aurora Fix 33, Splashes of Storms 30, Lightning VFX Edit 28, Unique Map
Weather 25, No More Blinding Fog 19, Distant Rolling Thunder 19, Rainbows Remade 17, Volumetric Mists 13.

LOD: DynDOLOD in 61 of 64, xLODGen's terrain resource in 30.

## Community Shaders 2.0 and weather

- **Physical Sky** [R]: an author sets atmosphere parameters, and the sky, sun, both moons, cloud lighting and the
  light on the landscape follow. It relights the vanilla clouds, and has optional volumetric clouds with their own
  lightning and distant thunder. It needs Post Processing. Its Scene Settings can tune it per weather and time of
  day.
- **What a weather mod still does under it:** which weathers happen where (climates and regions), cloud textures,
  rain and snow, fog distances, and the six time-of-day periods Community Shaders reads from the weather records.
  Its sky colors and image spaces are mostly replaced. Not verified in game.
- **Presets:** Post Processing's default preset "is based on the default vanilla weathers" [R]. A weather mod looks
  as meant with a 2.0 preset made for it:
  - Azurite III: Azurite III CS 1.2.3's Baseline pack; Azure Soul (201133, 35 KB, by a Physical Sky contributor,
    built for True Light, HDR and PBR; the list has Lux and leaves HDR out).
  - NAT III: Golden Hour (202189), a Physical Sky and Post Processing preset, 1.0.4 (2026-12-08). It needs NAT III's
    weather plugin, Remove NAT III Mist Particles (140084), No Floating Mountain Fogs and Helios; "NAT CS is not a
    requirement".
  - Real Weathers Remastered: Tabula Weather Look (201162) restores its settings, which 2.0 "no longer reads".
  - Astralite: Solace (202271), two days old.
  - Obsidian: none found.
- **The CS wiki's list of weather mods** [R]: NAT.CS III, Obsidian CS, Astralite Weathers, Azurite III CS, Vanilla
  Weathers for CS, Real Weathers Remastered, Nirn Whispers. "Never mix and match weather mods."

## Candidates: weather

| Candidate | Works on 1.5.97 | Requirements | CS lists | Maintained | Notes |
|---|---|---|---|---|---|
| [Azurite Weathers III](https://www.nexusmods.com/skyrimspecialedition/mods/42731) with [Azurite III CS](https://www.nexusmods.com/skyrimspecialedition/mods/162153) | Plugins and assets only | Cloud Shadows, Sky Sync (core), Skylighting (in the list) | 18 | Azurite 2026-03-25; the CS add-on 2026-12-03, for 2.0 | Its screenshots use Nordic Cut and Tomato's Riften, both in the list. Merethic's author ranks it first for grass colors [O]. Helios ships an Azurite III patch. Incompatible with Azurite's Darker Nights, HDR, Enhanced and Sunsets add-ons |
| [Obsidian Weathers](https://www.nexusmods.com/skyrimspecialedition/mods/12125) with [Obsidian CS](https://www.nexusmods.com/skyrimspecialedition/mods/162627) | Plugins and assets only | — | 12 | Obsidian 2021; the CS add-on 2025-10-28, before 2.0 | The old pick: tuned by Lux CS's author, darker and foggier [O]. No 2.0 preset |
| NAT III's weather plugin (27141 / 394915) with [Golden Hour](https://www.nexusmods.com/skyrimspecialedition/mods/202189) | Plugin and assets | Remove NAT III Mist Particles, No Floating Mountain Fogs, Helios | 18 | NAT 2023-06-04 (hidden, files archived); Golden Hour 2026-12-08, for Physical Sky | The owner's pick after Azurite III CS washed the exteriors out. NAT.CS III (139567, 2025-10-28, for 1.x) is not needed under Golden Hour |
| [Astralite Weathers](https://www.nexusmods.com/skyrimspecialedition/mods/156979) | Plugin and assets | — | 2 | 2026-05-10 | High fantasy. On the wiki's list. A 2.0 preset from 2026-12-09 only |
| [Real Weathers Remastered](https://www.nexusmods.com/skyrimspecialedition/mods/168776) | — | Tabula for 2.0 | 0 | 2026-07-18 | Near photorealistic; its CS settings are ignored by 2.0 without Tabula |
| [Vanilla Weathers for CS](https://www.nexusmods.com/skyrimspecialedition/mods/165393) | — | — | 0 | 2025-12-15 | Bottle's vanilla retune, before 2.0 |

## Candidates: water

| Candidate | What it edits | CS lists | Maintained | Notes |
|---|---|---|---|---|
| [Simplicity of Sea](https://www.nexusmods.com/skyrimspecialedition/mods/56520) | Water records only; ESL; "0 cell edits, 0 worldspace edits" | 25 | 2026-10-10 | Displacement maps for Community Shaders' water parallax. Fixes the green cubemap bug. FOMOD: plugin with or without flow maps, with or without color changes |
| [Water Effects Brightness and Reflection Fix](https://www.nexusmods.com/skyrimspecialedition/mods/63862) | Meshes; an optional ESL | 21 | 2025-07-23 | Waterfalls stop glowing at night. Carries USSEP's and SMIM's mesh changes. Same author as Simplicity of Sea; Natural Waterfalls credits it |
| [Natural Waterfalls](https://www.nexusmods.com/skyrimspecialedition/mods/87261) | Every exterior waterfall: meshes, textures, sounds, many worldspace edits | 33 | 2026-11-17 | FOMOD patch for ERM (in the list). DynDOLOD "semi required" for waterfall LOD. Its own water overhaul stays off |
| [Water for ENB](https://www.nexusmods.com/skyrimspecialedition/mods/37061) | Water types on many cells and worldspaces | 20 | 2026-11-25 | Supports Community Shaders. Needs its worldspace records forwarded, through a Synthesis patcher: not for a list without patchers |
| [Skyrim Landscape and Water Fixes](https://www.nexusmods.com/skyrimspecialedition/mods/26138) | Landscape, cells | 31 | 2026-08-16 | Fixes seams. The current file is built on USSEP 4.4; the list has 4.2.5b for 1.5.97. Check its masters first |
| [CS Water Mod](https://www.nexusmods.com/skyrimspecialedition/mods/172959) | Water types on cells, flow maps, two SKSE plugins | 0 | 2026 | Tested on Community Shaders 1.9.1; a separate option for 2.0. "Must win all water conflicts" |
| Realistic Water Two | Cells | 13 | 2026-07-22 | Older approach; Water for ENB and Simplicity of Sea replaced it in most lists |

## The landscape: what the list misses

1. **LOD (DynDOLOD 3, TexGen, xLODGen)** [R]. In 61 of 64 lists. Without it, distant mountains, trees and ground are
   vanilla, and the TomatoRim, ERM, Icy Mesh Remaster and Nature of the Wild Lands looks stop at the loaded cells.
   NOTWL ships 3D hybrid LOD and ERM a DynDOLOD add-on that wait for it; Natural Waterfalls wants it for waterfalls.
   It's a generator: it needs a decision record (CONFLICTS.md, "Generated outputs"), a way to run it with no clicks
   on the player's PC, and time in the Mod list stage. The biggest visual gain left, and the biggest job.
2. **[Horizon Fix](https://www.nexusmods.com/skyrimspecialedition/mods/184607)** [R], by PGPatcher's author: an SKSE
   plugin that draws water past the map's edge, so the sea reaches the horizon. Supports 1.5.97, Community Shaders
   and ENB. 0.9.1, 14.9 MB, 2026-11-30. It recommends
   [Smoother Skies](https://www.nexusmods.com/skyrimspecialedition/mods/58250) (48 KB). The In the Woods list has it.
   Community Shaders supports it: its core has a HorizonFix feature (1.1.0, from pull request 2567, 2026-07-19) that
   detects the plugin and keeps Unified Water's far clip from cutting off its water. The plugin itself is still
   needed. Its horizon blending with Physical Sky is untested.
3. **Water** (above): today the list's water is vanilla, and Community Shaders' water parallax shows nothing.
4. **Sky add-ons are mostly covered by 2.0** [R]: Physical Sky draws the sun and moons, Procedural Aurora the
   aurora, and the volumetric clouds their lightning and distant thunder. So Moons and Stars, Aurora Fix and
   Distant Rolling Thunder, common in 1.x lists, are probably redundant now. Not verified in game.
5. **Interiors:** [Helios](https://www.nexusmods.com/skyrimspecialedition/mods/181533) (on the CS wiki; 151 MB, needs
   MMSF and Luma Utility, ships an Azurite III patch) ties interior ambient light to the weather outside. A later
   round, after the weather, with Lux in the test.
6. **Grass LOD** needs a grass cache, which the list leaves out since the Riverwood bridge freeze
   ([community-shaders.md](community-shaders.md)). Out for now.

## Fit with this list

- **Game version:** Azurite, Azurite III CS, Simplicity of Sea, Water Effects Brightness and Reflection Fix,
  Natural Waterfalls and No Floating Mountain Fogs ship no SKSE plugin. Natural Waterfalls' plugins have the 1.71
  header, which BEES (in the list) reads.
- **Community Shaders:** Azurite III CS 1.2.3's Baseline pack makes Community Shaders show "Ignored unrecognized keys
  ... EnableSkylighting" pop-ups, users report [R]. How its pack sits with the "Default Physical Sky" pack is the
  main thing the lab must show.
- **Lux and Lux CS:** Lux keeps its own Blackreach weather and edits interior cells [O]. Check Lux against Azurite in
  `curate records`. Lux CS's tone mapping INI was written for 1.x; Post Processing now owns tone mapping.
- **Conflicts to expect:** Natural Waterfalls against Lux Via, Lux Orbis and Northern Roads in exterior cells;
  Water Effects Brightness and Reflection Fix against Natural Waterfalls' meshes (Natural Waterfalls' page says its
  assets win), and against Particle Patch's `gradwhitewater.dds`, which it says darkens waterfalls (an optional fix
  in its installer). The lab's review is below.
- **Snow:** Better Dynamic Snow's brightness under Azurite needs a look in game.
- **Grass:** Merethic's grass brightness depends on the weather [O]. Set it in Grass Lighting after the weather is in.
- **Plugins:** see the lab below: nine plugins, one of them in a full slot.
- **PGPatcher:** the water and waterfall meshes change, so run `curate pgpatcher` again.
- **Save safety:** a weather mod changes regions and climates; Natural Waterfalls moves objects. List 0.5.0 already
  asks for a new game; ship this in the same release line or ask again.

## The lab, 2026-12-09

The six files of round 1 were downloaded, their MD5s checked against Nexus, and installed in the Curation profile.
In the same round, the list's Community Shaders mods were updated through the manifest (list 0.6.0, in progress):
Community Shaders 2.0.5, SSGI 4.3.4, Skylighting 1.6.2, Wetness Effects 4.0.1, Grass Optimizations 1.3.1, Physical
Sky 0.2.1, Procedural Aurora 1.0.1, and CS Light 2.0.2 (2.0.1 is archived on Nexus). CS Light 2.0.2's installer
starts with a new step, the lighting overhaul in use: with "None", the same choices give 34 files, as before.

The rest were checked the same day and are current. Upscaling 1.4.0, Advanced Skin 0.3.0, Hair Specular 1.1.3,
Terrain Blending 1.2.0, Terrain Variation 1.3.0, Post Processing 1.0.0, Exponential Height Fog 2.0.0, Tree Wind
1.0.0, Terrain Helper 1.1.0, NGIO 2.3.1, ISL Helper 1.0.6 and Lux CS 2.6.0 are each their mod's newest file on Nexus.
GitHub's 2.0.5 release says the same: its feature version audit bumps no feature, and its feature archives carry
the versions the list pins. The 2.0.5 fixes that name Skin and Upscaling bumped neither version. Upscaling's
GitHub archive is larger than Nexus's (58 MB against 41 MB) for the same version, 1-4-0; not checked why. The list
keeps Nexus's.

**What the archives hold** [R]:

- **Azurite Weathers III 3.35:** a light plugin; sky, moon, cloud, rain and snow textures; sky meshes; thunder and
  rain sounds; and `Azurite Weathers III.ini`. Its INI sets `uLargeRefLODGridSize=37`, filmic tone mapping and a
  brightness boost, and turns the lens flare off. The engine loads a plugin's INI after SkyrimPrefs.ini, so it would
  override the list's graphics presets (they set 9). Large references past the loaded grid also need a bug fix the
  list doesn't have. The lab hides the INI in both Azurite mods (`hide`). Lux CS already turns filmic tone mapping on.
  The lens flare setting is the only loss.
- **Azurite III CS 1.2.3:** one installer option, plus two add-ons (Darker Nights, Reduced Bloom), left out. It holds
  a light plugin that edits Azurite's weathers, a sun glare texture, the same INI, and a Community Shaders 2.0 pack,
  `Presets/Azurite III CS` (type Baseline, for 2.0.0, needs Skylighting). Its Baseline files set Cloud Shadows'
  opacity, Image Based Lighting (off, static), Sky Sync's sun path and Skylighting's minimum visibility. Community
  Shaders keeps "Default Physical Sky" active: a third-party Baseline pack applies only after the player picks it in
  the menu (Presets).
- **No Floating Mountain Fogs:** one 136-byte transparent `skyrimcloudsheet01.dds`, the texture the mountain fog
  meshes use. Azurite ships its own copy, but its plugin doesn't name it. No Floating Mountain Fogs must win, and
  does.

**Installer choices:**

- Simplicity of Sea: the 4K `defaultwater.dds` (one tiled texture), and "Include Water Tweaks". The variant with
  flow maps, because Community Shaders 2.0's Unified Water builds the flow map; the author's colors.
- Water Effects Brightness and Reflection Fix: the Nchardak waterfall fix. No DynDOLOD meshes (no DynDOLOD), and no
  Particle Patch fix (Natural Waterfalls' own `gradwhitewater.dds` wins anyway).
- Natural Waterfalls: Brighter Foam (the author's pick), 2K textures, Blackreach and Sound FX. Its water overhaul
  stays off (Simplicity of Sea does the water). The plain ERM rapids rocks patch: its mesh uses the same
  MountainSlab02 textures as the list's Blended ERM mesh.

**Order:** a new section, Weather & Water, after Architecture: Azurite Weathers III, Azurite III CS, No Floating
Mountain Fogs, Simplicity of Sea, Water Effects Brightness and Reflection Fix, Natural Waterfalls. Natural Waterfalls
is last because its page asks for its assets to "overwrite everything". LOOT sorts the nine plugins without a rule.
`Natural Waterfalls.esp` has the master flag, so it loads with the masters. It is the only one in a full slot; the
other eight are light.

**Files** (`curate conflicts`): Natural Waterfalls wins 43 meshes over Water Effects Brightness and Reflection Fix.
It also wins 39 files in Particle Patch's BSA: the waterfall and rapids meshes, `gradwhitewater.dds`,
`gradwhitewatersoft.dds` and `gradsplash.dds`. The research's "no mod ships `gradwhitewater.dds`" missed that BSA.
Azurite's `fxcameraattachblowingfog.nif` wins over Particle Patch's. PGPatcher's output wins over both water mods'
meshes, as it should.

**Records** (`curate records`, SSEEdit): 429 records compared, 110 lose a change, none critical:

- Azurite III CS over Azurite: 64 weathers, by design (it's Azurite's Community Shaders patch).
- Azurite and Azurite III CS over Update.esm: weather colors, fog and image spaces, by design.
- Lux keeps its Blackreach weather over Azurite. Right for the list: Lux lights Blackreach.
- Azurite drops USSEP's change to Winterhold's weather region (`WeatherWinterhold`, the region's weather list).
  Simplicity of Sea drops USSEP's flag change on four water activators (`MarkarthWaterSystemStream` and three
  Whiterun river activators). Small; no patch.
- Natural Waterfalls moves nine references that Update.esm placed, and one of USSEP's (position only). Northern
  Roads keeps its own position for two references Natural Waterfalls moves, and its Lux Via patch for one more.

**PGPatcher:** 16,134 files in 36 s for Curation, the same count as the list. The water mods' meshes replace
meshes it already patched.

**Startup test** (`sovngarde test --candidate`): passed. Main menu 28 s after Play; the shaders compiled in 2 min
53 s, because Community Shaders' version changed; 11 of 11 SKSE plugins. The one log error is the known FullScreenBlur
one ([community-shaders.md](community-shaders.md)). Unified Water rebuilt its flow map and the caches of 45
worldspaces in 12 s for the new load order, once.

**In-world test** (`sovngarde test --candidate --world`): failed, 15 of 16 stops. The save loaded. Whiterun
outskirts (Tamriel 4, -3) crashed 80 s into the first start (`crash-2026-12-09-13-46-07.log`). The crash was an
access violation in the engine's keyboard polling (`SkyrimSE.exe+0C1A222`, a `BSWin32KeyboardDevice`), with no mod
on the stack. The test also reports that the game wasn't the window in front during the NPC stops, so it took no
pictures. Natural Waterfalls changes the rapids there, so the stop needs a second run with the game in front before
the crash counts as the window's and not the mods'. During the tour Community Shaders compiled 19 more shaders
(8.7 MB), the ones it meets for the first time in the world. Its main-menu cache was already built by the startup
test.

**The owner's look** (2026-12-09, release candidate, two screenshots): far too bright, inside and out.

- **Interiors: Physical Sky 0.2.1** [R]. Its pack has a new file,
  `InteriorOnly/Default Physical Sky_PostProcessing.json`, that sets interior auto exposure to `AdaptationRange`
  -4 to 0 (the Baseline is -2 to 2.5). Community Shaders divides the exposure target by the scene's brightness,
  clamped to 2^(min-3) to 2^(max-3) (`HistogramAutoExposure.cpp`). So interiors get up to 2 stops more when dark
  and 2.5 when bright. Lux's dark rooms come out flat and lit. It also hits the list's own Default profile, which
  has 0.2.1 since this round. The owner confirmed it. The fix: hide that file (`hide` in `cs-physical-sky.toml`).
- **Exteriors: Azurite III CS** [R]. It sets the weathers' daytime directional ambient colors to near white: 40 of its
  64 weathers average 220 to 239 (0 to 255), and 10 clear ones are 255 on every side. Azurite alone is mostly 110 to
  130, and vanilla 130 to 150. Double the ambient flattens shadows and washes the ground white, as in the Riverwood
  screenshot. Azurite III CS was made for its own Community Shaders pack, which the list leaves off. The Physical Sky
  preset made for Azurite, Azure Soul (201133, 34.4 KB, "Community Shaders and all features"), needs Azurite III, No
  Floating Mountain Fogs, Particle Patch and Embers XD, but not Azurite III CS. Bottle's "Azure for Azurite III"
  (199432) is for Bottled Shaders, a fork: out. Azurite's fog is not the cause: it pushes fog out to 300,000 units,
  where vanilla has 40,000 to 100,000.
- Not seen in game yet: Azurite without Azurite III CS.

## The lab, 2026-12-22

**NAT III replaces Azurite.** Since 2026-12-09 (15:08) the lab has NAT.ENB III 3.1.1C-F (27141 / 394915, archived on
Nexus; its INI hidden), Remove NAT III Mist Particles 1.0 (140084 / 587611) and Golden Hour - NATIII 1.0.4 (202189 /
852758), a Physical Sky and Post Processing pack for NAT. Azurite and Azurite III CS are off. That day's startup test
and in-world test (16 of 16) passed, Whiterun outskirts included.

**Updates, checked on Nexus on 2026-12-22.** The weather mods are current. These changed:

| Mod | Nexus mod / file | Version |
|---|---|---|
| Simplicity of Sea (lab) | 56520 / 860684 | 0.10 → 0.11 |
| Community Shaders | 86492 / 861087 | 2.0.5 → 2.0.8 |
| Screen Space GI | 130375 / 861088 | 4.3.4 → 4.3.6 |
| Skylighting | 139352 / 860723 | 1.6.2 → 1.6.4 |
| Physical Sky | 199592 / 860726 | 0.2.1 → 0.2.2 |
| Post Processing | 180147 / 860725 | 1.0.0 → 1.0.1 |
| Exponential Height Fog | 180146 / 860728 | 2.0.0 → 2.0.1 |
| Advanced Skin | 187347 / 860727 | 0.3.0 → 0.3.1 |
| Hair Specular | 149011 / 860763 | 1.1.3 → 1.1.4 |

- **Simplicity of Sea 0.11** has the same installer; the choices are the same. It adds four `fxwatertile` textures.
- **Physical Sky 0.2.2 still has the interior exposure file**, unchanged [R]. The list now hides it
  (`cs-physical-sky.toml`). It counts only while "Default Physical Sky" is the active pack: Golden Hour sets its own
  interior range (-5.5 to 2.5, with -0.85 of exposure compensation).
- **Left for another round:** NGIO, SkyUI, Crash Logger, Assorted Mesh Fixes, Merethic Grasslands PBR, Nature of the
  Wild Lands PBR, Cathedral PBR plants and TomatoRim Farmhouses have newer files too.

**Order:** LOOT now puts `NAT-ENB.esp` after `Northern Roads.esp`, where NAT's vanilla copies undo six mountain clouds
Northern Roads moves or hides. A rule in `loot/userlist.yaml` keeps Northern Roads after NAT.

**Records** (`curate records`): 427 compared, none critical. NAT wins over Update.esm on 65 (weathers, by design) and
over USSEP on 9 (six weather colors, two region entries, a night eye effect). Lux wins over NAT on 4 (two torches,
Blackreach's weather among them). Simplicity of Sea still drops USSEP's flag on four water activators.

**Tests, with the final order:** PGPatcher 16,134 files; startup test passed, 11 of 11 SKSE plugins; in-world test 16 of
16, and the save loaded. The one log error is the known FullScreenBlur one.

**The owner's look** (2026-12-22): a straight seam across Riverwood's river, by the water wheel.

- **Cause:** `Northern Roads - Floating Plants Fix.esp` puts the 2011 water type (RiverWaterFlowNE, Skyrim.esm 0E717C)
  back on cells 4,-12 and 3,-12, over Update.esm's RiverWaterFlow (001232). The next cell, with the wheel, keeps the
  new one. The two types differ in flow, waves and color, also in Simplicity of Sea, so the cells' border shows. The
  list has had it since 0.5.0; `curate records` missed it, since no trial plugin touches those cells.
- **Fix:** two rules in `loot/userlist.yaml`. `Nature of the Wild Lands - Northern Roads Patch.esp` has both cells with
  the right water and now loads after it. Sorted in the lab: both cells have RiverWaterFlow, and the startup test
  passes. Seen in the game with pictures from a visit (2026-12-22): the river is one surface from every side, the wheel
  included.
- **The rest of Tamriel:** only two more cells differ from Update.esm and USSEP, both from the Rocks Patch: 25,-17 and
  -14,15 (marsh water). `curate reverts` found the seams on both. The Rocks Patch now loads before the Lux Via patch and
  the Collision and Placement Fix, which have the right water; its author asks for that order too. No seam is left.

**Golden Hour, picked by the list** (2026-12-22): its page asks the player to pick it in Community Shaders' menu
(Presets). The `sky-preset` option does it instead, once ("Options" in [MODLIST.md](../../docs/MODLIST.md)). Its page also asks for Helios (181533), left out: it edits interior light, as Lux does.

**Pictures at 22:00** (2026-12-22, four visits, Golden Hour active):

- **Dark interiors: a saved setting, not the preset** [R]. `SceneSettings/SceneManager.json` in Overwrite, saved in the
  game on 2026-12-09, set interior auto exposure to `AdaptationRange` -2.43 to 0. A saved setting wins over the
  preset's (`SceneSettingsManager::OverlayAllEntries`, 2.0.8), and Golden Hour asks for -5.5 to 2.5. So the darkest
  rooms get up to 3 stops less. It dates from the round with the bright interiors above, whose cause is now hidden.
  The list doesn't ship it. It was removed for a comparison the same day. At 11:00 the
  same corner of Understone Keep went from 0.02 to 0.14 of full brightness, and Dragonsreach from about 0.16 to 0.30.
  Caves and ruins, from the same spot with and without the setting (still views at noon, 36 views in 9 places): 0.01 to
  0.07 with it, 0.03 to 0.25 without, 3 to 6 times brighter. Lamps and light shafts keep their contrast, and the
  darkest corner of Embershard Mine is still nearly black (0.03).
  **Decided (the owner, 2026-12-22): the darker interiors, with the setting.** Without it more is visible, but light
  seems to come from where there is no light: auto exposure lifts the whole picture. The setting is back in Overwrite
  on this PC. The list brings the same range with the `interior-exposure` option, in Golden Hour's interior file.
- **As a new player gets it** (2026-12-22, both files of this PC's Community Shaders settings set aside for the test):
  the log says Golden Hour is the active preset on the first start. 12 still views in Bleak Falls Barrow, Embershard
  Mine and Mzulft match the ones with the setting: brightness within 0.004. Three views differ more in detail, by the
  parts that move (a piston, steam, fire, dust). Only noon was checked.
- **Nights differ a lot.** The same place at the same hour averages 0.08 to 0.19 of full brightness, and Riverwood
  0.10 in one visit and 0.31 in another, almost an overcast day with stars. Interior settings don't leak outdoors: they
  are worked out again on every change of place (`ResolveAndApply`). The weather is the likely cause, not proven:
  Golden Hour has its own settings per weather. Still views can now choose it (`--weather`).
- **Nights are too bright** (2026-12-22, still views at 23:00). Clear and cloudy nights look like an overcast day with
  stars, about 0.33 of full brightness at four places. The cause is the interiors' one: Golden Hour lets the exposure
  adapt down to -5 at night too (`Baseline/PostProcessing.json`; its night file doesn't change it). With
  `AdaptationRange` x in the night file at -2.5, three of the four places are at 0.10 to 0.11: a night one can still
  walk in, with lit windows and stars. At 0 they are at 0.03, nearly black. **Decided (the
  owner, 2026-12-22, from the pictures): -2.5.** The list brings it with the `night-exposure` option. In the game with
  only the list's setting, three night views match the trial (brightness within 0.001), and noon is as before.
- **Violet mountains, seen once** (2026-12-22): in one in-world tour with the distant world, two of three pictures of
  Whiterun Stables, looking away from a low sun, have mountains in a strong blue violet that grows with distance. That
  is how fog looks, and NAT III gives its sunny days a dark blue fog. The tour takes the weather the game picks, so
  which weather it was is not known. Pairs with and without the distant world, same place, 8:00, in cloudy (blue
  mountains in both) and in `10a234`, have the same colors: the distant world does not change them.
- **A green cascade, seen once** (2026-12-22): at `Tamriel/8/-5@0`, one still view of seven has a flat green cascade
  under the bridge, unlike the river's color. Six others from the same spot don't, one of them also at noon. Perhaps
  the vanilla distant waterfall, still there right after arriving; not proven.
- **Distant ground** shows blurred orange and white patches on the mountains south of Whiterun (`Tamriel/4/-3@180`).
  It looks like the LOD gap above.
- **Storm and snowstorm** (still views, NAT III's `SkyrimStormRain` and `SkyrimStormSnow`): rain, fog and snow all
  show, and nothing is missing.

## In the list, 2026-12-22

The owner approved the look from pictures, and the seven mods are in the list (0.6.0, Weather & Water, after
Architecture). Azurite and Azurite III CS stay out.

- **NAT's fires over Embers XD's.** The lab hid five of NAT's meshes and textures and missed three: the two giant
  campfires and the small ground campfire. NAT's plain ones won there, though the list has Embers XD, and Lux Orbis is
  installed for its giant campfires. They are hidden now, in the lab and in the list.
- **The one-click install matches the lab** (`curate diff`: 121 mods, 131 plugins, every file). In-world test on it: 16
  of 16, and the save loaded. The one log error is the known FullScreenBlur one.

## Not verified

- The owner playing it: movement, frame rate, and a waterfall at night. The pictures are still views.
- A save from list 0.5.0 on this one.
- How much of a weather mod Physical Sky keeps (sky colors, fog, image spaces), and whether Azurite needs Azure Soul
  or another Physical Sky preset to look right.
- Whether Obsidian CS's tuning still does anything under Post Processing.
- Skyrim Landscape and Water Fixes' masters against USSEP 4.2.5b.
- Whether Moons and Stars, Aurora Fix and Distant Rolling Thunder are redundant with Physical Sky.
