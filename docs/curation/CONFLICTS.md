# Conflict review

How to check what a new mod overrides and what overrides it, settle the load order, and fix what breaks. Part of
the [curation process](README.md).

**A conflict isn't a defect by itself.** Most conflicts are the point: a better texture wins over a worse one.
Act when the winner drops something wanted: a keyword, a script, a navmesh, a leveled list entry, an NPC whose face
files come from another mod. Then record every conflict you keep on purpose, so the next curator doesn't "fix" it.

There are two kinds of conflict, checked separately:

- **Asset conflicts:** two mods ship the same file (a mesh, texture, script, interface file). MO2 priority decides
  the winner, with one rule on top: loose files always beat files inside BSAs.
- **Record conflicts:** two plugins change the same record (an NPC, a quest, a cell). Load order decides the
  winner: the last plugin wins the whole record.

## 1. Asset conflicts

**Where to look:** MO2's left pane (the lightning icons on each mod), and the mod's Information window → Conflicts
tab. MO2 only shows conflicts inside BSAs when its archive parsing setting is on (an experimental setting under
Workarounds); turn it on in the lab.

**How the winner is chosen:**

- Loose file against loose file: the mod with the higher priority (later in `mods = [...]`) wins.
- Loose file against a file in a BSA: the loose file wins, whatever the priority.
- BSA against BSA: the BSA whose plugin loads later wins.

**What to check for each conflict:**

- **Intended or not?** The newer, better or more specific file should win. If the wrong one wins, move the mod.
- **Meshes and their textures.** A winning mesh may point at textures from another mod. Check that the pair still
  matches.
- **Scripts (`.pex`).** The riskiest conflicts. A script replaced by another mod's version loses the first mod's
  features, often silently. Each script conflict needs an author's patch or a deliberate order.
- **SKSE plugins (`.dll`).** Two mods shipping the same DLL (a shared library, say) must not leave an older or
  wrong-version copy winning. Keep the newest build that works on 1.5.97, and make sure it wins.
- **Interface files (`.swf`).** Menus from different mods replace each other whole. Check that the winner is the
  one the list wants, and that it's built for the list's SkyUI.
- **Files a mod's author says to delete or hide.** The manifest can't hide files yet (the planned `paths`
  install). Until then, solve it with priority, or don't ship the mod.

## 2. Record conflicts

**The tool:** SSEEdit, run through MO2 in the lab, with the whole lab list loaded. Use "Apply Filter to show
Conflicts", then look at every record where the new mod takes part.

**Act when the winner drops something wanted:**

- **Keywords, factions, perks or spells** that another mod added.
- **Scripts on a record** (the `VMAD` data): a mod's script that no longer runs.
- **Navmeshes,** and cell changes another mod needs (lighting, water, ownership, music).
- **Leveled lists:** only the last plugin's version of a list counts, so other mods' additions disappear.
- **NPCs and their face files:** the winning NPC record must come from the same mod as the winning FaceGen files
  (`meshes` and `textures` under `FaceGenData`). Otherwise the NPC gets the dark face bug.
- **Quests and dialogue** that a mod's author lists as incompatible.
- **AI packages** and schedules.

**Fixes, in this order of preference:**

1. **An existing patch,** from the author or a patch collection. It goes in as its own mod, right after its target
   (or in the late patches block when it covers several mods).
2. **A load order rule,** when the order alone fixes it: a LOOT `Load After` with the reason written in it (see
   "Load order" below).
3. **Our own patch:** a small plugin, ESL-flagged, that copies the winning record and merges in what was lost,
   loaded after all its sources. We author it, so it ships from the list's repository once the manifest can carry
   our files ([MANIFEST.md](MANIFEST.md)). Record exactly what it changes in the changelog.

Never fix a conflict with a manual drag in MO2 or in the plugin list. The next sort undoes it, and nobody knows why
it was there.

## 3. Load order

**LOOT is the baseline, not the final word.** Sovngarde never runs LOOT on players' machines. The curator sorts in
the lab, checks the result, and the order is pinned in the manifest (see "Load order" in
[../MODLIST.md](../MODLIST.md)).

1. **Sort with `curate sort`,** with MO2 closed. It runs LOOT's library on the files MO2's virtual Data folder
   would show (the game's Data, then `Curation`'s enabled mods in priority order, then Overwrite), with a fresh
   masterlist, and writes `Curation`'s load order. It lists LOOT's notes, the installed plugins left off, and how
   many of Bethesda's own plugins LOOT finds dirty (a decision for the whole list, not for one mod).
2. **Read what moved.** If LOOT moved plugins you didn't touch, find out why (often a masterlist update) before
   accepting it.
3. **Record every exception as LOOT metadata,** never as a drag:
   - a `Load After` rule for one pair, with the reason written in the rule's detail;
   - a group, for a set of plugins that must sit before or after many others.

   Keep the rules in `modlist/loot/userlist.yaml`, so every curator sorts the same way. Create the file with the
   first rule, and teach `curate sort` to load it then (it reads only LOOT's masterlist today).
4. **Check before writing a rule an author asks for.** Look at the actual record overlaps in SSEEdit first. An
   installer's order instructions can fight the list.
5. **Recheck overlaps after the sort.** LOOT may satisfy a rule by moving a different plugin than the one you
   meant.
6. **Sort twice.** The second sort must change nothing.
7. **Read the end of the list by eye:** patches after their targets, generated outputs last.
8. **Copy the result** into `plugins = [...]` in `modlist.toml`: the list's plugins only, in the sorted order. The
   base game masters and Creation Club plugins are written by the `modlist` step itself.

## 4. Cleaning

- **What SSEEdit reports:** ITMs (records identical to the master), deleted references (UDRs), and deleted
  navmeshes. LOOT's report on a plugin is a lead; your own SSEEdit check against your own masters decides,
  especially for Creation Club plugins on 1.5.97.
- **Deleted navmeshes in a mod are real defects.** They can crash the game. Tell the author, or don't ship the mod.
  In the official masters they are known issues, left alone.
- **Cleaning changes a third-party file, and Sovngarde doesn't ship changed copies** (reference, never
  redistribute). So, in order:
  1. a version the author already cleaned;
  2. leave it, when the report is only ITMs that don't hide anything the list needs (ITMs are often harmless);
  3. a decision record, when a plugin truly needs cleaning (options: ask the author, or teach the installer to clean
     it on the player's machine, which isn't built).
- In the lab, clean only a backup copy, one plugin at a time, with nothing else loaded (SSEEdit's Quick Auto
  Clean). That tells you whether cleaning matters. It doesn't go into the list.

## 5. Plugin budget

- **254 full plugins** (`.esm`, and `.esp` without the ESL flag) **and 4096 light ones.** The base game and the
  Creation Club plugins count. BEES doesn't raise either number.
- **Count after every change,** and write the totals in the changelog.
- **Don't ESL-flag or compact third-party plugins.** It changes their files, and it can break FaceGen links and
  scripts that look records up by FormID. Prefer a light alternative, or decide which mod is worth a full slot.

## 6. Generated outputs

Some mods need a tool to build files from the whole list: BodySlide (bodies), Pandora or Nemesis (animations),
Synthesis or a merged leveled list patch, xLODGen and DynDOLOD (distant objects), PGPatcher, TexGen. The starter
list has none yet.

- These files depend on the exact list, and they're built from other authors' assets, so the list can't simply
  ship them. **The first mod that needs a generator needs a decision record:** run the tool on the player's
  machine during install, ship outputs with permission, or do without.
- **Rules from the first list,** for when generators arrive:
  - one output mod per generator, set in the tool itself, placed in an outputs block at the end;
  - disable a generator's output before running it again;
  - run order: LOOT, BodySlide, Pandora, Synthesis, LOOT, xLODGen, AutoBlend, PGPatcher, TexGen, DynDOLOD;
  - check that a patcher read the files that really win, not its own earlier output;
  - sort, generate, enable the output, sort again, read the end of the list.

## 7. Overwrite

**Overwrite stays empty.** Anything that lands there came from a program writing files at runtime: logs, caches,
settings. Find which mod or tool wrote it. Then move it into the right mod or an outputs mod, or delete it if it's
disposable.

## 8. Writing it down

Every conflict kept on purpose, and every fix, goes into the mod's TOML comments and the changelog entry:

```toml
# Conflicts (checked 2026-12-01, list 0.2.0):
# - Wins over the Unofficial Patch on the MQ101 and MQ102 quest records, on purpose: its author says it must
#   load late, and LOOT does that.
# - Loses nothing.
```

Next: [TESTING.md](TESTING.md).
