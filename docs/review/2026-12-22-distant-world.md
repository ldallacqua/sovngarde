# UI review — 2026-12-22, the distant world

Finding 36 in [UI_REVIEW.md](../UI_REVIEW.md): a card on the Ready screen makes the distant world
([decision 0004](../../modlist/decisions/0004-generate-lod-on-the-players-pc.md)). It shows only for a list with
`[lod]`, once the list and PGPatcher are up to date.

## What changed

- **The card,** between Play and the checklist (`DistantWorld.tsx`): not made yet, running, stopped, out of date, up to
  date, and "install .NET first".
- **Its parts:** grass, ground, textures, then trees, mountains and buildings, each with its program's name, its state,
  and its size and time once made. The part under way shows its world and count.
- **Play and Open Mod Organizer 2** are off while it runs. The line under Play says why, and that Cancel brings it back.
- **Saves:** when the new plugins would change saves, "Make it again" is off until the player turns on the switch that
  says so. A link opens DynDOLOD's steps to clean a save.

The decision asked for a row in the Mod list stage. It is a card here because the game can be played before it runs:
a row there would keep that stage from being done.

## Round 1

The nine `ready-distant-*` scenarios, at 1280×800, 1600×900 and 1920×1080, in both languages. Reviewed against the
[brief](ui-reviewer.md) and the checklist. **Result: zero blockers, zero major findings.**

| # | Severity | Finding | What was done |
| --- | --- | --- | --- |
| 1 | Minor | While it runs, the rail says "Ready", 11/11, and the title bar says "Setup in progress". | Kept: both are true, and the card says what is under way. |
| 2 | Minor | The .NET text takes five short lines beside its two buttons. | Kept: it shows once, and each sentence says something the player needs. |
| 3 | Minor | Two Cancel buttons at 1280×800: the card's and the rail's. | Kept: every running step has the rail's, and the card's is where the eye is. |

Not covered by screenshots: keyboard and reduced motion. The buttons, the switch and the rows are the shared ones.

## Round 2

The two texts that say how long it takes now have the time measured in the lab: about half an hour on a fast PC, over
an hour on others. The mock has the measured sizes and times too. All nine scenarios were captured again. Looked at:
the two with new texts in every size and language, and the other seven at 1280×800 in one language.
**Result: zero blockers, zero major findings.** One capture of "out of date" had half a checklist. Two new captures of
the same state were whole, so it was the capture and not the screen.

## Round 3: list 0.7.0

The list now has the distant world, so its screens show 117 mods. Captured the Mod list stage (waiting, done, update),
the Ready stage (list update, app update first, distant world missing and done, candidate), the Game tab's list
settings and the Mods tab, in every size and language. No layout changed. Looked at: the list update in both stages,
the finished list, the missing distant world and the list settings. **Result: zero blockers, zero major findings.**

## Round 4: what counts as out of date

The two "out of date" cards now say that something that shows from far away changed, because a new sword or menu no
longer counts. Captured both in every size and language. Looked at: both at 1280×800, in Portuguese and one in English,
and one at 1920×1080. The text takes two lines in English and three in Portuguese, as before, and the button stays
beside it. **Result: zero blockers, zero major findings.**
