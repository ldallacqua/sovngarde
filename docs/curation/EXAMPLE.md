# Worked example: "Install Alternate Start - Live Another Life"

The whole process on one real request. Part of the [curation process](README.md).

The facts in stages 1 and 2 were read from Nexus Mods on 2026-11-29, through its public API: the mod pages, their
file lists and their descriptions. Nothing was downloaded or installed. Items marked "to check" were not verified.
Stages 3 to 9 show what each step would do; their outcomes depend on the open checks.

To repeat stages 1 and 2 today: `curate search live another life`, `curate info 272`, `curate files 272`,
`curate info 266` and `curate preview 272 175926` ([README.md](README.md), "Tools"). `curate info 272` flags the
description's "Skyrim Special Edition 1.7.99 or greater", lists USSEP and its Creation Club needs, and names file
175926 (4.1.4) as the newest file from before Skyrim 1.6.

## 1. Discover

The owner named the mod, so there's no candidate search. Still, confirm the page: **Alternate Start - Live Another
Life - SSE**, [Nexus 272](https://www.nexusmods.com/skyrimspecialedition/mods/272), by Arthmoor. About 11.9 million
downloads, and 303 other mods list it as a requirement [R]. It lets a new game start in one of many lives instead
of the Helgen cart ride.

## 2. Research

### What the sources say

From the description, requirements and files [R]:

- **Current file:** 4.2.6a, file 729409, MAIN, 2026-03-08, 5.17 MB.
- **Requirements:** Skyrim Special Edition **1.7.99 or greater**, and the Unofficial Skyrim Special Edition Patch
  (USSEP) **4.3.9 or greater**. Subtitles must be on to read the start quest's text.
- **USSEP** ([Nexus 266](https://www.nexusmods.com/skyrimspecialedition/mods/266)): the current file, 4.3.9c (file
  800977, 2026-09-05, 173.89 MB), also needs Skyrim **1.7.99 or greater**. Its files from 4.3.0a (2023-12-08) to
  4.3.7 say "for use only with SSE v1.6.1130+". Its page tells Anniversary Edition players to add Garthand's
  Unofficial Skyrim Creation Club Content Patch (USCCCP) as well.
- **Install:** the manual install puts one plugin, two BSAs and an INI into Data. The author says never to extract
  the BSAs.
- **Load order:** late in the list. The author recommends LOOT's order.
- **Incompatible:**
  - Opening Scene Overhaul;
  - any mod that removes the essential flag from NPCs in Helgen;
  - mods that edit the quests MQ101, MQ102 or WERoad01, or the scripts the page lists, unless patched;
  - mods that edit the Abandoned Prison cell (00021594) need a patch, because LAL edits its navmesh.
- **The FAQ's script check:** loose copies of `QF_MQ101_0003372B`, `QF_MQ102_0004E50D` and the other scripts it
  names break LAL's quest. The game's own copies are inside BSAs, which LAL's BSA overrides, so loose copies can
  only come from other mods.
- **Saves:** removing LAL from a running game is not supported. Updating a save made while still in the starting
  cell is not supported either.
- **Known issue:** with the two civil war starts, let the Jagged Crown scene play out, or the civil war quests can
  jam.

### Criteria check

| Criterion ([CRITERIA.md](CRITERIA.md)) | Result |
|---|---|
| 1. Works on 1.5.97 | **Fails** for the current file: it needs 1.7.99. |
| 2. Requirements on 1.5.97 | **Fails** for USSEP 4.3.9 or later: it needs 1.7.99. |
| 3. Anniversary content | USSEP asks for USCCCP. To check: which USCCCP file fits this setup. |
| 4. On Nexus, downloadable | Yes. The older files below are ARCHIVED. |
| 5. Sovngarde can install it | Probably a plain archive (the manual install lists files for Data). To check in the file preview. |
| 6. Foundations | USSEP is one: about 2,500 mods list it as a requirement, and patches are made against its versions. |
| 7. Plugin budget | Two or three more plugins (LAL, USSEP, maybe USCCCP). Fine. |
| 8. Adult content | None. |
| 9. Redistribution | Nothing to change in the authors' files. |

Two hard criteria fail. The curator stops here and doesn't install the newest files hoping they work.

### What could work

From the file lists [R]; the fit with 1.5.97 is to check:

- **LAL 4.1.4:** file 175926, ARCHIVED, 2020-12-23, 4.90 MB. The last LAL file before Anniversary Edition came out
  (November 2021). The next one, 4.2.0 (2023), was made for 1.6.659.
- **USSEP 4.2.5b:** file 209150, ARCHIVED, 2021-06-15, 149.94 MB. The last USSEP before 4.2.6 (2021-11-12), which
  came with Anniversary Edition.
- **Both are archived.** The authors can remove them at any time, and `modlist build` will warn about them.

To check before recommending them:

- Which USSEP version LAL 4.1.4 asks for (its readme, or its masters, which `curate install` prints).
- Which LAL and USSEP files Wabbajack lists on 1.5.97 pin. That is the strongest evidence.
- The open question in [../MODLIST.md](../MODLIST.md) ("Still to do"): which master files Sovngarde's Stock Game
  holds. USSEP is plugins and scripts, with no SKSE plugin, so its game-version need comes from the master files and
  the game's own scripts (an inference, not verified). The answer decides between an old USSEP and a newer one.
- Which USCCCP file goes with the chosen USSEP and the Anniversary content.
- Discovery would also look at other alternate start mods, in case one needs no USSEP. Not checked.

### The takeaway for the owner

> **LAL's current file needs Skyrim 1.7.99 and USSEP 4.3.9, and Sovngarde runs 1.5.97.** The likely path is the
> last files from before Anniversary Edition: LAL 4.1.4 and USSEP 4.2.5b, both archived on Nexus. That makes this
> more than one mod:
>
> - **USSEP is a foundation.** Thousands of mods expect it, and their patches target a version. Pinning it is a
>   decision for the whole list.
> - **The Anniversary content needs its own patch** (USCCCP) next to USSEP.
> - **First, a check on your game:** which master files the Stock Game has. That decides the USSEP version.
>
> **Needs your decision:** pin USSEP for the list (decision record 0001), after the masters check.
>
> **To download, after your yes:** LAL 4.1.4 (Nexus 272, file 175926, 4.90 MB), USSEP 4.2.5b (Nexus 266, file
> 209150, 149.94 MB), USCCCP (file to check). About 155 MB plus USCCCP.

This request would also get a research note, `modlist/research/alternate-start.md`: a foundation decision and open
checks won't fit in TOML comments.

## 3. Owner approves

The owner says yes, chooses another path, or says "not now". A yes on a foundation becomes a decision record,
`modlist/decisions/0001-ussep-version.md`, from the [template](../../modlist/decisions/0000-template.md):

- **Context:** LAL needs USSEP; the current USSEP needs 1.7.99; the list runs 1.5.97 with the Anniversary content.
- **Options considered:** USSEP 4.2.5b with 1.5.97 masters; a newer USSEP, if the masters check allows it; no USSEP,
  which also rules out LAL.
- **Decision**, **Consequences** (saves: USSEP must be there from a new game; patches must target this version),
  **Confirmation** (the version in `mods/unofficial-patch.toml`), **Revisit when** (Sovngarde moves to a newer game
  version), **Evidence** (the research note).

If the answer is no, LAL and USSEP get rows in `modlist/rejected.md` ("look again when a 1.5.97 path is
confirmed").

## 4. Install in the lab

Following [INSTALL.md](INSTALL.md):

1. Refresh `Curation` from `Default`.
2. Download the approved files and check their sizes and MD5s.
3. Look inside each archive: plugins, BSAs, the INI, any `fomod` folder.
4. Install as MO2 mods named after their Nexus names: "Unofficial Skyrim Special Edition Patch", the USCCCP mod, and
   "Alternate Start - Live Another Life - SSE". Don't extract the BSAs.
5. Place them: USSEP and USCCCP in the foundation block, after BEES; LAL after the mods it should override.
6. Enable their plugins (`curate install` does). Note each plugin's masters, ESL flag and form version from its output.
7. Settings: read LAL's INI and note anything worth changing. Subtitles: check whether Sovngarde's INI catalog has a
   subtitle tweak (`bDialogueSubtitles` and `bGeneralSubtitles` in `SkyrimPrefs.ini`, `[Interface]`). If not,
   propose one, since the start quest's text needs it.

## 5. Review conflicts

Following [CONFLICTS.md](CONFLICTS.md), with the author's page as the checklist:

- **Assets:** `curate conflicts --mod "Alternate Start - Live Another Life - SSE"`, then look for loose copies of
  the scripts LAL's FAQ names. Any loose copy wins over LAL's BSA and
  breaks the start.
- **Records:** `curate records` with the same `--mod`. LAL against USSEP on MQ101 and MQ102: LAL must win, so it
  loads after USSEP. The report also shows what USSEP loses there (on 2026-12-04: `Stages` and `VMAD` on MQ102, and
  dialogue responses on a dozen INFO records where LAL's version is the master's), for the owner to judge.
- **The Abandoned Prison cell (00021594):** does any list mod edit it?
- **Opening Scene Overhaul** and the other incompatible mods: none in the list.
- **Creation Club content:** some Creation Club quests begin early in a new game. A test item, since LAL changes how
  the game starts.
- **Load order:** sort with LOOT. No rule is needed unless LOOT gets something wrong.

## 6. Test

Following [TESTING.md](TESTING.md):

- A new character on `Curation`: LAL's cell, pick a start (the hunter camp, say), arrive.
- Ask an innkeeper for rumors: the main quest should point to Helgen.
- One more new character with the vanilla Helgen option, which the author says plays as usual.
- Save, quit, reload. Read the SKSE logs. Overwrite empty.
- **Save safety: new game required.** LAL changes how a game starts, and USSEP should be there from the start.

## 7. Promote

Following [MANIFEST.md](MANIFEST.md). For LAL, assuming the checks confirm 4.1.4 and USSEP 4.2.5b:

```toml
# mods/alternate-start-lal.toml
name = "Alternate Start - Live Another Life - SSE"
why = "Start a new game in one of many lives instead of the Helgen cart ride."

[source]
# 4.1.4 (2020-12-23): the last file before Anniversary Edition. Newer files need Skyrim 1.7.99+.
# Archived on Nexus: re-pin if the author removes it.
nexus = { mod = 272, file = 175926 }

[install]
kind = "plain"

# Requires: unofficial-patch (USSEP 4.2.5b, decision 0001).
# Conflicts: wins over USSEP on the MQ101 and MQ102 records, on purpose (the author: load late).
# Load order: after USSEP; LOOT does it, no rule.
# Settings: subtitles on (INI tweak).
# Save safety: new game required.
```

Then add `unofficial-patch` (and the USCCCP mod) to the foundation block of `mods = [...]`, `alternate-start-lal`
where it sat in the lab, and the plugins at their LOOT positions (`curate order --write`). Bump the list to 0.2.0,
build, verify the one-click install (`curate diff --record`, the Mod list stage, `curate diff`), write the changelog
("0.2.0: new game required"), commit, tidy up.

## What this example teaches

- **The newest file is not the default; the game version is.**
- **A "simple" mod can pull in a foundation decision.** Here, the USSEP version.
- **Requirements are recursive:** LAL needs USSEP, and USSEP with the Anniversary content needs USCCCP.
- **The author's page is the review checklist.** Its incompatible quests, scripts and cells became concrete checks.
- **Stopping is part of the job.** The right first answer to "install LAL" was a takeaway and a question, not an
  install.
