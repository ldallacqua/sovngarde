# Selection criteria

What a mod must meet to enter the list, and what to weigh between mods that do. Part of the
[curation process](README.md).

Hard criteria are pass or fail. A mod that fails one doesn't get installed, unless the owner makes a decision that
changes the criterion (and that decision gets a record). Judgment criteria are weighed and written down in the
takeaway or research note.

## Hard criteria

1. **It works on Skyrim SE 1.5.97.** Sovngarde runs 1.5.97 with the Anniversary Edition content and BEES. Check
   each kind of file:
   - **SKSE plugins (`.dll` under `SKSE/Plugins`):** there must be a build for 1.5.97. Builds for "AE" or
     "1.6.x only" fail to load or crash. Plugins built with CommonLibSSE-NG often cover every version; the file
     description or the author's GitHub says so. After the test, `skse64.log` confirms it.
   - **Address Library:** plugins that need it use the SE database, which the list's Address Library file
     ("All in One") includes.
   - **Plugins (`.esp`, `.esm`, `.esl`):** BEES lets 1.5.97 load plugins with the 1.71 header and the extended
     light range. A plugin that edits records only newer master files have is a different problem: it needs those
     masters. Which master files Sovngarde's Stock Game holds is still an open question ("Still to do" in
     [../MODLIST.md](../MODLIST.md)). Until it's answered, treat a file marked "for 1.6.1130+ only" as failing.
   - **"Requires the latest game version":** find out why. Masters, SKSE, scripts or an author's support policy
     each lead to a different answer. Then look for an older file built for 1.5.97 (see [INSTALL.md](INSTALL.md),
     "Pick the files").
2. **Every hard requirement can be met on 1.5.97.** Requirements are recursive: a requirement's requirements count
   too. Each one is already in the list, or comes in with this mod and passes these same criteria. "Recommended"
   and "optional" requirements are judged on their own.
3. **It works with the Anniversary content.** Every Creation Club file stays in the game. Look for patches the mod
   needs for Creation Club content, and for notes like "Anniversary users also need …".
4. **The file can be downloaded, best from Nexus Mods.** Files in MAIN, UPDATE, OPTIONAL or MISCELLANEOUS are fine.
   An ARCHIVED file still downloads, but its author can remove it at any time, and `modlist build` warns about it:
   say so in the takeaway. A file hosted elsewhere can be a `url` source when its link is stable and https: pinned by
   BLAKE3, so a changed file stops the install instead of slipping in.
5. **Sovngarde can install it.** The installer handles `.7z`, `.zip` and `.rar` archives: plain ones, with `data`
   or `gameRoot` paths when needed, and FOMOD installers run with recorded choices (see "Manifest format" in
   [../MODLIST.md](../MODLIST.md)). It can hide some of a mod's files (`hide`) and install files from a link.
6. **It doesn't fight the list's foundations.** Foundations are the choices that many mods depend on: the game
   version, the renderer, the body, the animation framework, the base bug-fix patch. The decision records name
   them. A mod that needs a different foundation is a decision for the owner, not an install.
7. **It fits the plugin budget.** 254 full plugins and 4096 light ones in all, base game and Creation Club
   included. BEES doesn't raise those numbers. See [CONFLICTS.md](CONFLICTS.md), "Plugin budget".
8. **Adult content stays behind the player's switch.** Adult mods may only install when `allowAdultContent` is on.
   The manifest can't express that yet (the planned `when` field), so no adult-only mod goes in for now. For a mod
   with SFW and NSFW variants, record both file ids in the research note.
9. **We don't redistribute it.** The manifest only references the author's file. If the list needs a changed copy
   (cleaned, converted, patched), check the mod's Permissions tab and ask the author first. The list's own files
   (`modlist/files/`) are our own work, such as a patch we made or our settings: never a copy of an author's file.

## Judgment criteria

Weigh these, and write the result down:

- **Need.** Does it fill a gap, or replace something weaker? One mod per job. Two mods doing the same job need a
  reason.
- **Adoption.** How many Wabbajack lists install it, and which files they pin. Lists on 1.5.97, and lists that
  share the list's renderer and foundations, count most. Count a family of lists once. Adoption measures
  popularity, not quality.
- **Maintenance.** The last update, open bugs, how the author answers reports. An abandoned mod with known bugs
  loses to a maintained alternative.
- **Stability record.** Crash reports in the posts and bugs tabs, and known issues on the page.
- **Compatibility surface.** What it edits: quests, cells, navmeshes, leveled lists, NPCs, scripts. The more it
  touches, the more patches it needs. Check whether patches exist for the list's other mods.
- **Performance.** Heavy scripts (polling, cloak effects), texture sizes, extra draw calls. Follow the list's
  decision on texture size; ask when there isn't one.
- **Save safety.** Can it be added to, or removed from, a running game? Scripts and quests usually can't be
  removed. See [TESTING.md](TESTING.md), "Save safety".
- **Size.** Download size and disk space.
- **Fit with the list's direction.** The owner sets it, and the decision records hold it. Don't infer a style the
  owner hasn't stated.
- **Configuration.** Sensible defaults. Settings the list changes ship as list options (INI values) or as the list's
  own files (MCM settings, whole INIs): see [MANIFEST.md](MANIFEST.md), "Our own files and links".

## Red flags

Any of these needs an explanation in the takeaway before the mod goes further:

- "AE only", "requires 1.6.x" or "requires the latest version", with no 1.5.97 file.
- An SKSE plugin whose 1.5.97 build is archived, removed, or only in a comment link.
- The author says not to use it with a mod the list has.
- Recent unanswered crash reports.
- Deleted navmeshes or wild edits (checked in SSEEdit). Many ITMs are a smaller concern: see
  [CONFLICTS.md](CONFLICTS.md), "Cleaning".
- Instructions to extract BSAs, or to replace many vanilla scripts.
- An archive that bundles other authors' files. Versions drift, and it may be redistribution.
- Install steps that write into the game folder outside `Root/`.

## When a mod is turned down

Add a row to `modlist/rejected.md`: the mod, the date, why not, and when to look again ("when a 1.5.97 build
exists", "if the list drops X"). A rejected mod's lab folder is deleted. The research note stays.
