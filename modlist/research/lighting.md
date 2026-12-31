# Lighting for Community Shaders

This note has two rounds. The newest is first: Lumina for interiors (2026-12-30), which replaced Lux, Lux Orbis, Lux CS
and ISL Helper in list 0.8.0. The first round, which put Lux in the list, is below.

## 2026-12-30: Lumina instead of Lux

Question: the owner asked to replace the lighting setup with
[Lumina - Advanced Lighting](https://www.nexusmods.com/skyrimspecialedition/mods/197082) (197082), and for its Effects 11
preset.

### Takeaway

- **Lumina 1.0.5 is in the list**, with the "Default" templates and local shadows on. In the pictures its rooms are darker
  than Lux's, the sun draws the windows on the floor, and firelight stays near the fire, the look the owner chose on
  2026-12-22. The "Darker" templates were too dark [R: pictures].
- **Lux, Lux CS and ISL Helper leave.** Lumina's page says Lumina doesn't work with Lux, and calls ISL Helper
  "semi compatible" and not recommended [R].
- **Lux Via stays.** It lights the roads and touches no interior, and Lumina's page doesn't name it. Without it, the
  Riverwood road was dark at night, and three straight seams came back in the river: Northern Roads' Rocks Patch puts an
  old water type back, and Northern Roads' Lux Via patch corrects it (`curate reverts`, 0 seams with it) [R].
- **Lux Orbis leaves.** Lumina places its own lights on the lamps and fires of the towns. At 23:00 Whiterun, Riverwood
  and Solitude were lit without Orbis, Solitude better than before [R: pictures]. With both, the same lamps would get two
  lights. That is a guess from the files: the two weren't tested together. One loss: windows seen from outside at night
  are whiter, without Orbis's gold.
- **The Effects 11 preset is out.** It would replace Golden Hour's post-processing, its author calls it unsupported, and it
  needs seven more files (191 MB). Its dependencies weren't downloaded.

### What Lumina needs

| Mod | Nexus mod / file | Version | BLAKE3 |
|---|---|---|---|
| Lumina | 197082 / 862840 | 1.0.5 | `e4f20806097a5e7ab19476018c0fb8aff617b09aa3989374a42265a69ef8db77` |
| Luma Utility | 177961 / 832718 | 2.1.0.0 | `f1b0276800952d7ecdfe55dec1fb3c5f39f7d55b7db81e2cb3691514bbfef178` |
| XEMI Utility | 159084 / 810289 | 1.7.0.0 | `95f45f6f204505cdbe8bbc747b9b89b602064cf8c80c619b0f9417f5d6cbc83d` |
| Interior DALC Fix | 187914 / 793569 | 1.0.1 | `d73a4fe9ab27c1a9745737446ebe8f401ab4447ee1f47783895efd7b9216d6ec` |
| Window Shadows Ultimate | 150494 / 852247 | 1.4.7 | `64c5f05f8a45a3adadb9197da8d1cbc5a4950b88697c4ae4e0959a44f3844a24` |

- Interior DALC Fix and Window Shadows Ultimate are optional; Lumina's page recommends the first and has a patch for the
  second [R].
- **Local shadows.** Lumina ships the setting in its own Community Shaders pack, and Community Shaders 2.0 reads only the
  packs in use, which here is Golden Hour. So the list has its own file, `lumina-local-shadows`, with Lumina's values in
  Golden Hour's folder [R].
- **Other mods with a choice for it:** CS Light has a Lumina set. Embers XD uses its standard plugins, not the Lux Orbis
  ones. Vanaheimr's blending meshes use the vanilla version. The Northern Roads and Nordic Cut patch collections keep only
  their Lux Via patches.
- **Lumina Patches** (202844 / 862834) was read and left out: its patches are for town, dungeon and house mods the list
  does not have.
- **Load order:** one rule, `Lumina.esp` after `Embers XD.esp`, which Lumina's page asks for. Without it LOOT loads Embers
  XD later and it undoes three of Lumina's records.
- **LOOT says Window Shadows Ultimate needs Ambient Templates for Lighting Mods** (153425). Left out: Lumina brings its own
  templates, and the tests passed without it.
- **Fixes undone** (`curate reverts`): Lumina over the unofficial patch on 41 records and over Update.esm on 12, Window
  Shadows Ultimate over the unofficial patch on 119. By type they are positions, states and weather links of references
  these mods relight.

### Not verified

- Those undone records one by one, in SSEEdit.
- The frame rate against Lux.
- Every Creation Club house: Lumina has no patch for them, so they keep the game's own light.

## 2026-12-05: Lux with Lux CS

Checked 2026-12-05. Question: the owner asked to install in the release candidate the lighting mods that
Wabbajack lists and collections with Community Shaders use most, confirming the old list's pick (Lux with Lux CS).
Relevant parts of the list: Community Shaders 2.0.2 and its features, Particle Patch, USSEP, Assorted Mesh Fixes,
Live Another Life, the Anniversary content.

Sources:

- [R] Wabbajack's search index (`ModsPerList`, 241 lists, 63 with Community Shaders), read on 2026-12-05.
  `curate usage` missed Lux CS, which the index still names "Lux CS Patch". Nexus collections weren't counted:
  there is no tool for them.
- [R] The Nexus pages, file lists and descriptions, read with `curate files|describe`.
- [R] The 16 downloaded archives: FOMOD configs, INIs, plugin headers and DLL exports.
- [R] The lab: `curate conflicts`, `curate records` (SSEEdit) and `curate sort` on `Curation`, 2026-12-05.
- [O] The old list's research (`skyrim-modlist-decisions`, `research/lighting.md`, 2026-11-03).

Marks: [R] read in the source, [O] the old list's research, [S] secondhand.

### Takeaway

- Lux with Lux CS is still the pick [R]. In Wabbajack lists with Community Shaders: Embers XD 39, Light Placer 38,
  CS Light 37, Lux Via 28, Lux 26, First person magic hand light fix 26, Lux Orbis 22, ISL Helper SKSE 22, Lux CS
  15. The other set, ATLM, is in 17. Lux CS is the only way to convert Lux, Orbis and Via to Community Shaders.
- The kit is 16 files: Lux, Lux Orbis and Lux Via with their updates and patch hubs, Lux CS, ISL Helper SKSE,
  Light Placer, CS Light, First person magic hand light fix and Embers XD [R].
- Community Shaders 2.0 came out on 2026-11-29. Lux CS 2.6.0 (2026-08-04) and ISL Helper SKSE 1.0.6 (2026-09-13)
  are older. Whether they work with 2.0 is the main thing the owner's test must show.
- Lux CS's tone mapping uses Community Shaders' HDR, which the list leaves out (the owner found it buggy). Its
  "No Effect 11" option was taken, the one for lists without Effects 11. How it looks with Post Processing is
  untested.
- Embers XD needs `iMaxDesired=10000` under `[Particles]` in SkyrimPrefs.ini. Its archive ships an `Embers XD.ini`
  with that value. The lab profile now has it too (it had 750).
- One LOOT rule: Lux Orbis after Lux Via's light plugin, as Lux Via's author asks.

**Recommendation:** all 16 files, in a new Lighting section between Shaders and Interface. Light Placer goes at
the end of Foundation, ISL Helper SKSE at the end of Shaders. Write the manifest after the owner's test.

**Done (2026-12-05):** list 0.4.0 has the 16 files as above. The owner left the look and the taste choices to the
curator ("I trust you installed the lighting right"), so the choices below stay as set for the test. The in-world
test passed with the kit, with no one at the keys: 16 of 16 stops, the save loaded, no crash log. A new game is
required ("Save safety" below). CS Light 2.0.2 came out the same day, after the lab work; the list keeps 2.0.1.

**Needs the owner's decision:**

- How Lux CS looks without Community Shaders' HDR, at night in towns and interiors.
- The subjective options, set for the test: CS Light's dim potions and regular soul gems; Lux CS's "Default"
  templates (the other is "Bright"); Embers XD's Community Shaders flames with subtle smoke.

**Downloaded (owner's yes on 2026-12-05, 16 files, 2.65 GB; each MD5 matched Nexus):**

| Mod | Nexus mod / file | Version | Size | BLAKE3 |
|---|---|---|---|---|
| Light Placer | 127557 / 845452 | 5.2.0 | 11,260,012 bytes | `557b965f4d7a217355831f6a7f1458c918d808a23309c237ee0c7c414050de01` |
| ISL Helper SKSE | 179132 / 804622 | 1.0.6 | 6,286,663 bytes | `fe71c87e7ab7fc0bec8ead2dab8e204c1936dfd63ff96e8588b8e25803462281` |
| Lux CS | 153919 / 785223 | 2.6.0 | 28,616,806 bytes | `9e26f60611d85c76dc90278af842b650638668f711fe87a2f185666ede77489a` |
| CS Light | 138443 / 756910 | 2.0.1 | 13,220,169 bytes | `fd6caf15e8fb9bd53c76c2a80fc80834262043dd0af1dfdbf1833c526cd50c98` |
| First person magic hand light fix | 142757 / 598605 | 1.0.0 | 260,010 bytes | `5dbe5c7c8c8338d10aadf0de5d887ff2171f5edd2d45838f16888c1c229b0549` |
| Lux (main plugin update) | 43158 / 695761 | 7.1 | 1,341,859 bytes | `5c7f11419f3fb4b853111252a9d3408d0e87012d83a7333c31007f4f718ee372` |
| Lux Via main plugin update | 63588 / 589787 | 2.2 | 1,063,359 bytes | `f6905323511a2b61e0f21979156cc5b068ec4678e7ec4915a8a4bbba2589a930` |
| Updated Lux - Resources plugin | 63588 / 584835 | 2.2 | 28,183 bytes | `d296143a2e5d6180a8ca5ed7d6195625798fb75980a8363864f518a180c37aac` |
| Lux Via meshes update | 63588 / 504018 | 2.2 | 16,340,299 bytes | `4d24d71c2af30e0d5e742a8b29b7f568c1ece26798a7eedfee34417fc5ff96a9` |
| Lux Via (patch hub) | 116722 / 490655 | 2.2 | 22,926,734 bytes | `c3d951e14427bbfb8c0a5b41141f67db3c371b9ddcc1164f8c37d773dd7b6324` |
| Lux Orbis (main) | 56095 / 567228 | 4.5 | 50,018,382 bytes | `d630064b32100ddaf77d5a28e32d09f2c74b7ee3aedf928bc15ffb46ae2a4d6b` |
| Lux Orbis - Patch Hub | 114169 / 695720 | 4.7 | 88,715,270 bytes | `d89110e53ab8d38807fa0f3a4ee7a1cdefb6b4cd2304816df4363ee438a0d539` |
| Lux (main) | 43158 / 649989 | 7.0 | 300,794,224 bytes | `ec7f217373f9a54cb13178b9f6c916cb29b61627f8abb0139eab588d209b3baf` |
| Lux (patch hub) | 113002 / 810478 | 7.2 | 301,291,956 bytes | `f0c3fc17086a63173310a9a33b654c98b908be0db91b442d7ce54505fcf95018` |
| Embers XD 2K | 37085 / 821729 | 3.3.0 | 406,699,431 bytes | `418b072e06509ea9636d852998970fb02108aaf5d1d1015edbb2a397dd037fa7` |
| Lux Via (main) | 63588 / 490662 | 2.2 | 1,401,865,276 bytes | `7b9790328377db7a069fe50e667f37c73bf023bf8bb0438c4d9c16457b75c69c` |

### The mods

- **Lux** (GGUNIT) relights interiors. **Lux Orbis** relights towns, forts and camps outside. **Lux Via** lights
  the roads between towns and reworks bridges and crossroads; it edits navmesh and landscape. Each has a patch hub
  whose installer picks patches for what's installed [R].
- **Lux CS** (Bottle) edits Lux's image spaces for Community Shaders (bloom, eye adaptation, tone mapping), brightens
  Lux's lighting templates, and tweaks Orbis for inverse square lighting. It works with nothing but Lux, and with CS
  Light if the matching options are chosen [R].
- **ISL Helper SKSE** (Bottle) converts each light to inverse square falloff as the game loads it [R].
- **Light Placer** (powerofthree) attaches lights to models from JSON files. Lux CS and CS Light use it [R].
- **CS Light** puts real lights on glowing things (gems, mushrooms, Dwemer lights, magic) and gives magic hand lights
  inverse square falloff [R].
- **First person magic hand light fix** removes the `AttachLight` node from 16 hand effect meshes, so their light
  works in first person [R].
- **Embers XD** (busybobo) overhauls fires and campfires. Its "Lux Orbis" plugin leaves exterior cells to Orbis [R].

### Fit with this list

- **Game version:** two SKSE plugins, both with the 1.5.97 interface [R].
  - Light Placer: its FOMOD's "SSE v1.5.97" DLL, which exports `SKSEPlugin_Query`.
  - ISL Helper SKSE: one DLL for every version; it exports `SKSEPlugin_Query` and `SKSEPlugin_Version`.
  - Nothing else has a DLL.
- **Requirements:** Community Shaders (inverse square lighting is in its core since 2.0), SKSE, Address Library,
  BEES (seven plugins have a 1.71 header). All in the list [R].
- **Plugin budget:** three full plugins (Lux.esp, Lux Via.esp, Embers XD.esp) and 50 light ones. The lab now has 15
  full plugins of 254 [R].
- **Load order (LOOT, masterlist v0.29, 2026-12-05):** stable after one rule [R].
  - The rule, in `modlist/loot/userlist.yaml`: Lux Orbis.esp after Lux Via - plugin.esp. Lux Via's author loads its
    light plugin near the bottom, but says Orbis should win most conflicts. Without it, Via's light plugin took 25
    Orbis records (23 base objects, the Solitude lanterns) and 6 of Lux Orbis CS. With it, Orbis wins those, and
    Via keeps all its navmesh and landscape.
  - Lux CS asks for Lux Orbis CS.esp after Orbis and all its patches. LOOT puts some patches after it, but Orbis CS
    loses no field to them (`curate records`), so no rule.
  - Lux CS's templates, bulbs and HDR plugins load after Lux.esp and every Lux patch, as their author asks.
  - LOOT's warning that the Engine Fixes preloader is missing is the known false one (it is in `Root/`).
- **Record conflicts** (`curate records`, 2026-12-05):
  - Lux Via's light plugin wins over 7 USSEP navmeshes and 1 of HearthFires. They are around the bridges Via
    rebuilt, and its author says their navigation had to be redone. On purpose.
  - Lux Orbis CS wins over Lux Orbis on 479 references, mostly position. On 38 records its version equals the
    vanilla one, so it undoes Orbis there, and on 2 cells it puts back the water type Update.esm and USSEP fixed.
    It is the author's patch; see "Not verified".
  - Lux.esp keeps its own giant campfire in Giant's Grove over Orbis's Embers XD patch (one reference).
  - CS Light wins the magic hand light (`MagicLightLightSpellHand01`) fade value over Lux, Orbis and Via, as meant.
  - Lux wins 1,989 records over USSEP and Orbis 566 (`curate conflicts`). Orbis loses USSEP's change on 14 of
    them, all positions but one. Each has a USSEP patch (Lux's "USSEP pre update version", Orbis's `USSEP`). Lux's
    records weren't compared field by field.
- **Asset conflicts:**
  - Lux Orbis's 109 vanilla-path meshes are hidden. They only split terrain meshes for the old light limit, which
    Community Shaders lifts; Lux CS's page says to keep only the "Lux"-prefixed ones.
  - Lux's fixed ice cave meshes win over 23 of USSEP's (the "Fixed Vanilla meshes" option).
  - Embers XD wins over Particle Patch on 14 fire meshes, and the hand light fix on 16 hand meshes. Particle Patch's
    author says to let other mods overwrite it.
  - Assorted Mesh Fixes shares no file with the lighting mods.
- **Settings:** `iMaxDesired=10000` under `[Particles]` (Embers XD). Lux CS ships `Lux - HDR.ini`, a plugin INI that
  sets `bUseFilmicCurve=1` and `fFilmicWhiteScale=10` under `[Display]`; it travels with the mod.
- **Save safety:** new game required. Lux, Orbis and Via add references and change cells, which a running save may
  have stored ([TESTING.md](../../docs/curation/TESTING.md), "Save safety"), and no author says the kit is safe to
  add mid-game. Embers XD's author says it is (no scripts). No old save was tested.
- **The patch hubs** (`curate records --mod` on the three, 2026-12-05): 31 records lose a change. The creations'
  cells take Lux's lighting (16 cells); the author's patches replace 7 of Lux.esp's references, one of its cells,
  and one reference Orbis and USSEP moved. Two aren't on purpose: Lux's Farmer patch wins over Embers XD's Goldenhills Plantation patch on 4
  fires, and Lux Orbis's Alternate Start patch overrides the Tamriel worldspace record, so Dawnguard and
  HearthFires lose their large references there. Both small; no rule.

### How each mod is installed

**Sections** (MO2 priority, highest first): Lighting (new, between Shaders and Interface): Embers XD, First person
magic hand light fix, CS Light, Lux CS, Lux Orbis - Patch Hub, Lux Orbis, Lux - Patch Hub, Lux - Main Plugin
Update, Lux, Lux via - Patch Hub, Lux - Resources Plugin Update, Lux Via - Main Plugin Update, Lux Via - Meshes
Update, Lux Via. ISL Helper SKSE is the last of Shaders, Light Placer the last of Foundation. Each update sits right
above its main file.

**Plain archives:** ISL Helper SKSE, First person magic hand light fix, and the four update files.

**FOMODs** (step / group: options; every other shown group empty):

- **Light Placer:** Main / DLL: `SSE v1.5.97 ("Special Edition")`.
- **Lux Via:** Main plugin and resources / Lux Resource Pack: `Lux Resource Pack (No ENB light)`.
- **Lux via - Patch Hub:** Compatibility Patches / Player Houses Patches: `CC Farming` (the only one detected).
- **Lux:** Main files / Lux fixed Ice Cave meshes: `Fixed Vanilla meshes`; Lux Embers XD compatibility: `BYOH
  fireplace`, `EmbersXD new fire effect asset`; Lux optimized meshes: `None` (Community Shaders doesn't need them);
  Window models / Main window assets: `Default vanilla models`; USSEP: `USSEP pre update version`.
- **Lux - Patch Hub:** what it detects: Arthmoor / `Alternate Start - Live Another Life`, and 22 Anniversary patches
  (Creation Club Content: Be a Farmer, Bittercup, Bloodchill Manor, Dawnfang, Dead Mans Dread, Elite Crossbows,
  Fishing, Forgotten Seasons, Ghosts of the Tribunal, Goblins, Goldbrand, Hendraheim, Nchuanthumz Dwarven Home,
  Necrohouse, Pets of Skyrim, Saints and Seducers, Shadowfoot Sanctum, Staff of Hasedoki, The Cause, Tundra
  Homestead, Umbra, Vigil Enforcer). 23 light plugins.
- **Lux Orbis:** Requirements / optimized meshes: `Optimized meshes`; Solitude meshes: `Solitude vanilla meshes`;
  Whiterun well mesh: `Vanilla well mesh`; Giant Campfires: `EmbersXD Giant Campfires` (installs nothing); Embers XD
  compatibility patch: `Embers XD patch`; Fixes / Unofficial Fixes: `USSEP`. Hidden: `meshes/architecture/**`,
  `meshes/dlc01/**`, `meshes/dlc02/**` (109 files), which leaves the 5 "Lux" meshes.
- **Lux Orbis - Patch Hub:** what it detects: Arthmoor / `Alternate Start`, Elianora / `Tundra Homestead`, and
  Creation Club Content: Arms of Chaos, Be a farmer, Bow of Shadow, Fishing, Goblins, Lord's Mail, Saints and
  Seducers, Saturalia, Spell Knight Armor. 11 light plugins.
- **Lux CS:** Lux.CS / Main: `No Effect 11`; Lux CS Patch / Options: `Lux Orbis Tweaks`; Lighting Templates /
  Templates: `Default`.
- **CS Light:** every option the installer recommends (College, Solstheim, Afflicted, Ayleid, Dawnguard, Dragonborn,
  Misc Effects and Lights, Meridia, the 12 Misc options, both Anniversary Creations, and the `CS Light` hand light
  plugin), plus Soulgems: `Regular soulgems` and Potions: `Dim`. Left out: `Furniture` (Lux CS has its own furniture
  lights), Interior Window Lights (Lux has its own), the Light Placer magic add-ons, and patches for mods not in the
  list.
- **Embers XD:** Flames Style: `Embers XD Flames (Community Shaders)`; Particle Lights: `None (CS/OS)` (the author's
  choice when CS Light and Light Placer place the lights; Lux CS ships an Embers Light Placer file); Particle Light
  Intensity: `100%`; Plugin Selection: `Lux Orbis`; Further Customization: `Subtle Smoke`; Compatibility Patches:
  `Giant Campfires Cast Shadows` (for Lux's shadow lights in giant campfires), `Survival Mode`, `Goldenhills
  Plantation`. Left out: Solitude Braziers (needs Base Object Swapper, not in the list), the Forges and Lava
  Craters add-ons.

### Not verified

- Lux CS 2.6.0 and ISL Helper SKSE 1.0.6 with Community Shaders 2.0. The owner's test: towns and interiors at night,
  torches, campfires, magic in first person, and the Community Shaders log.
- Lux CS's look without Community Shaders' HDR, and its filmic curve INI with Post Processing.
- Whether `Embers XD.ini` alone raises `iMaxDesired` over SkyrimPrefs.ini. The list sets it in SkyrimPrefs.ini
  anyway: the `particles` setting, from 0.4.0.
- Lux Orbis CS's 38 vanilla-equal records: on purpose (inverse square tweaks) or stale data. Compare the values in
  SSEEdit.
- Whether Lux's fixed ice cave meshes carry USSEP's fixes to those 23 meshes.
- What Lux.esp's records take from USSEP: `curate records` with the Lux mods.
- An existing save with the kit added.
- Weather (Obsidian with Obsidian CS) is the next round.

The in-world test froze at Riverwood bridge on 2026-12-05. Not the lighting: it froze with the whole kit off, and in
the release profile. The cause is NGIO's grass on cliffs; see "2026-12-05" in
[community-shaders.md](community-shaders.md). With it off, the test passed with the kit: 16 of 16 stops, save and
load.
