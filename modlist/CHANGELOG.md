# Changelog

Each version says whether it's safe for an existing save. Changes are marked **Added**, **Updated**, **Moved**,
**Removed**, **Fixed** or **Changed** (settings), with the review's results under each one. How to write an entry:
"Write the changelog" in [../docs/curation/MANIFEST.md](../docs/curation/MANIFEST.md).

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
