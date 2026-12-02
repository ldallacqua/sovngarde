# Alternate Start - Live Another Life

Checked 2026-12-02. Question: the owner asked to install Alternate Start - Live Another Life (LAL) and its
requirements. Relevant parts of the list: the base bug-fix patch (new: [decision 0001](../decisions/0001-ussep-version.md)),
the Anniversary Edition's Creation Club content, SkyUI.

Sources: the Nexus pages, file lists and descriptions, read with `sovngarde curate info|files|preview` [R]; LAL
4.1.4's readme and plugin header, read from the downloaded archive [R]. Downloaded after the owner's yes: LAL 4.1.4
and USSEP 4.2.5b. The full worked example of this request is [EXAMPLE.md](../../docs/curation/EXAMPLE.md).

## Takeaway

- LAL's current file (4.2.6a) needs Skyrim 1.7.99 and USSEP 4.3.9. Sovngarde runs 1.5.97.
- LAL 4.1.4 (2020-12-23) is the last file before the Anniversary Edition. Its readme asks for "Skyrim Special
  Edition 1.5.97 or greater" and "Unofficial Skyrim Special Edition Patch 4.2.4 or greater", and its plugin has
  USSEP as a master.
- The Stock Game holds the 1.5.97 master files, so USSEP 4.2.5b, the last USSEP before the Anniversary Edition,
  fits ([decision 0001](../decisions/0001-ussep-version.md)).
- Both files are plain archives: a plugin, two BSAs and an INI each. No FOMOD.
- LOOT puts USSEP in "Unofficial Patches" and LAL in "Alternate Start", late in the list. No rule is needed.

**Recommendation:** USSEP 4.2.5b after BEES, and LAL 4.1.4 late in the list, both plain installs.

**Needs the owner's decision:** nothing now. The owner said yes to USSEP 4.2.5b and to leaving USCCCP out.

**Downloaded (owner's yes on 2026-12-02):**

| Mod | Nexus mod / file | Version | Size | MD5 (Nexus lists it for the file) | BLAKE3 |
|---|---|---|---|---|---|
| Alternate Start - Live Another Life - SSE | 272 / 175926 | 4.1.4 | 5,134,346 bytes | `6fa76ef057b06bab07f8038986199f4b` | `1f109f4cbbba6c156dc7276f68e9a43ce0c566c2c62462c5befa4e9fcfa84445` |
| Unofficial Skyrim Special Edition Patch - USSEP | 266 / 209150 | 4.2.5b | 157,221,268 bytes | `fde5477609c8c81b00f478bd77ab9a60` | `8545cd44c284e785b76a8c13008c49fefba3a0b8b36a61620e81dc062ab0e46e` |

Total: 162,355,614 bytes (about 155 MB). Both files are ARCHIVED on Nexus: re-pin if an author removes them.

## The mod

A new game starts in a cell where the player picks a life (a hunter's camp, an inn, a shipwreck, …) instead of the
Helgen cart ride. It edits the quests MQ101, MQ102 and WERoad01, the Abandoned Prison cell (00021594) and its
navmesh, and ships scripts in its BSA. Its INI turns off the leftover Helgen tutorials (`bShowTutorials=0`) and the
bound-hands pose in the race menu.

## Fit with this list

- **Game version:** 4.1.4 asks for 1.5.97 or greater. Its plugin has a 1.70 header and form version 44.
- **Requirements:** USSEP 4.2.4 or greater; 4.2.5b is installed. Subtitles must be on to read the start quest's
  text: the list's `subtitles` INI tweak is on.
- **Plugin headers** (from `curate install`):
  - `Unofficial Skyrim Special Edition Patch.esp`: ESM flag, header 1.70, form 44, masters: the base game only.
  - `Alternate Start - Live Another Life.esp`: header 1.70, form 44, masters: the base game and USSEP.
- **Conflicts:**
  - LAL wins over USSEP on MQ101 and MQ102 on purpose: USSEP is its master and LOOT loads LAL after it.
  - No loose copies of the scripts LAL's FAQ names (`QF_MQ101_0003372B`, `QF_MQ102_0004E50D`, …) in any mod or in
    Overwrite.
  - No other list mod edits the Abandoned Prison cell or the Helgen quests.
- **Load order (LOOT, masterlist v0.29, 2026-12-02):** USSEP, SkyUI, LAL, after the base game and Creation Club.
  LOOT reports nothing for USSEP or LAL.
- **Plugin budget:** two full plugins.
- **Save safety:** new game required. LAL changes how a game starts, and USSEP belongs in a game from the start.

## Recommendation

- `unofficial-patch`: Nexus 266, file 209150, plain install, after BEES in the foundation block.
- `alternate-start-lal`: Nexus 272, file 175926, plain install, late in the list.
- Plugins at their LOOT positions: `Unofficial Skyrim Special Edition Patch.esp` first among the list's plugins,
  `Alternate Start - Live Another Life.esp` after SkyUI.

## Not verified

- **The in-game test** (the owner's): a new character on `Curation`, a start such as the hunter's camp, then the
  vanilla Helgen start ([TESTING.md](../../docs/curation/TESTING.md)).
- **USCCCP** (Nexus 18975): its current file (8.5) needs USSEP 4.3.9. Its last file before 1.6 (5.22) only covers
  the Creation Club content of 2021, in numbered folders. Which of its patches would fit this list is open.
- **Anniversary Creation Club plugins left off:** 17 Creation Club plugins the 1.5.97 `Skyrim.ccc` doesn't list
  (Fishing, Goldbrand, Dwarven Sanctuary, `_ResourcePack.esl`, …) are installed but inactive in `Default`, and so in
  `Curation`. The list means to load all of the Anniversary content ("Decided before this folder existed" in
  [../decisions/README.md](../decisions/README.md)), so this is a bug in the `modlist` step's load order, not a
  choice. LAL doesn't depend on them.
- **Wabbajack lists on 1.5.97:** which LAL and USSEP files they pin was not checked.
