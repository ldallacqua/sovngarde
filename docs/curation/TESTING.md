# Testing and list health

How to test a change in game, judge save safety, and keep the whole list healthy over time. Part of the
[curation process](README.md).

The owner runs the test. The curator leaves `Curation` installed, sorted and selected, says exactly what to try,
and reads the logs afterwards. The owner's go-ahead after the test is what lets the curator change the manifest.
If the owner asks the curator to launch the game, follow the same steps.

Before the owner's test, the curator runs the **startup test** (`sovngarde test --candidate`, MCP `test_game`): it
covers steps 1, 2 and 6 below on its own, from Play to the main menu and back, and reads the logs. Its report lists
SKSE plugins that didn't load, log errors, crash logs and new files in Overwrite (step 7). Fix what it finds first.
It needs the PC free, since the game opens on screen. It can't play: steps 3 to 5 stay with the owner.

## Test protocol

On the `Curation` profile, after the conflict review:

1. **Start the game** with Sovngarde's Play button or MO2's SKSE entry. `curate install` already selected
   `Curation`; check MO2's profile box if in doubt.
2. **Main menu:** no error boxes, no missing-master warnings.
3. **New game.** Use the list's start. Exercise what the mod changes: the start it adds, the menu it replaces, the
   area it edits.
4. **Visit an exterior and an interior.** Use the console (`coc Riverwood`, then `coc WhiterunBanneredMare`) or walk.
   Pick places the mod touches, if it touches any.
5. **Save, quit to the desktop, start again, load that save.** Many script problems only show after a reload.
6. **Read the logs,** in `Documents\My Games\Skyrim Special Edition\SKSE\`:
   - `skse64.log`: every SKSE plugin loaded. A line saying a plugin is disabled or incompatible with the runtime
     means it wasn't built for 1.5.97.
   - each SKSE plugin's own log in the same folder;
   - `BackportedESLSupport.log` (BEES);
   - a crash log, if there was a crash and the list has a crash logger.
   - For script problems, turn on Papyrus logging in the lab profile's `Skyrim.ini` only, and read
     `Documents\My Games\Skyrim Special Edition\Logs\Script\Papyrus.0.log`.
7. **Check MO2:** Overwrite is empty, and there are no new warnings (the exclamation icon).
8. **Nothing to switch back.** The gold Play starts the list again; only "Play release candidate" starts `Curation`.
9. **Write the result** in the changelog entry: what was tested, how, and what wasn't.

### How much to test

| Change | Test |
|---|---|
| Assets only (textures, meshes, sounds) | Look at the changed things in game. |
| Plugins | Add the new game, and save, quit and reload. |
| Scripted mods | Add using the features, waiting for their scripts, and the Papyrus log if anything is off. |
| SKSE plugins | Add checking that `skse64.log` loaded them on 1.5.97. |
| Load order changes | Add the places and records the change was about. |

## Save safety

Every change is marked, and the list version takes the weakest mark of its changes:

- **Safe for an existing save:** assets only; plugins without scripts that only add things or change values the
  save doesn't keep; or the author says so for this exact change.
- **New game required:** removing any plugin with scripts; changing how a new game starts; changing quests that are
  already running; changes a running save won't pick up (some leveled lists, cell changes the save stored).
- **Not assessed:** say so. Never guess "safe".

A list update that needs a new game must say so where players see it (the changelog now, the app's Update screen
later).

## List health review

Before every release, and at least once a month:

- **Run `sovngarde modlist build`.** It asks Nexus about every pinned file. Read its warnings: a file that became
  ARCHIVED or was removed must be re-pinned (see "Constraints" in [../MODLIST.md](../MODLIST.md)).
- **Updates for pinned files.** Read each update's changelog. Taking an update is a new pass through this process
  (research the change, install in the lab, review, test). Never update everything at once.
- **Requirements.** A new version of a mod may add one.
- **The plugin budget.** Full and light counts.
- **Rejected mods.** Has any "look again when" come true?
- **Decision records.** Has any "revisit when" come true?
- **The lab.** No leftover folders of rejected mods, Overwrite empty, old lab saves deleted, `Default` selected in
  MO2.
- **The manifest and the lab agree:** `curate order` says `modlist.toml` has the lab's order, and `curate diff`
  says the lab and the installed list match ([MANIFEST.md](MANIFEST.md), "Verify the one-click install").
- **Back up what can't be downloaded again.** Keep the archives of ARCHIVED files the list pins (they're in the
  workspace's `Downloads/Nexus/`) somewhere safe, for the curators' own use. Files we author are in git.

Write the review's result in the changelog, even when it finds nothing.

**Start with `sovngarde modlist lint`** (MCP `modlist_lint`). It runs the mechanical part of this review: the
sources and `manifest.json` agree, every archive has its BLAKE3, each mod file has its `# Conflicts`, `# Load order`
and `# Save safety` comments, the changelog has the version's entry and says what happens to saves, the app's
Portuguese covers the list's mods, sections and options, the plugin budget, and the lab (Overwrite empty, `Default`
selected, trial mods named, `curate order` agreeing, PGPatcher's output and the distant world made from it as it is now). `--nexus` also asks Nexus about every pinned file. It reads
the decision records too: each `**Check:**` line is a check that names its record. A failed check on an accepted
decision is an error, which fails the run; on a proposed decision it only warns (the forms are in
[../../modlist/decisions/README.md](../../modlist/decisions/README.md)). The rest of the list above needs a person.

## Updating a mod already in the list

The same lifecycle, with a smaller research step: the changelog between the pinned version and the new one. Check
what the update says about existing saves ("clean save needed", "safe to update"). Then install in the lab, review,
test, promote, and mark save safety.

Next: [MANIFEST.md](MANIFEST.md).
