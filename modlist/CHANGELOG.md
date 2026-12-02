# Changelog

Each version says whether it's safe for an existing save. Changes are marked **Added**, **Updated**, **Moved**,
**Removed**, **Fixed** or **Changed** (settings), with the review's results under each one. How to write an entry:
"Write the changelog" in [../docs/curation/MANIFEST.md](../docs/curation/MANIFEST.md).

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
