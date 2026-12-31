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

**The tool:** `sovngarde curate conflicts`. With no option it checks the trial mods (the mods `Curation` has and
the list doesn't); `--mod <name>` checks named mods (repeat it for a batch); `--all` checks every mod. It reads
`Curation` the way the game would see it: the Stock Game's files, each enabled mod's loose files and BSAs, and
Overwrite. It takes seconds and needs nothing else running. MCP: `curate_conflicts`.

It prints **pairs**: a winner, a loser, how many files, which kinds, and a few example paths (`--paths` lists them
all, `--json` gives everything). A pair is always the final winner against one losing copy. Two losers aren't
compared with each other: when three mods ship a file, you see the winner over each of the other two.

**How the winner is chosen** (the tool applies these rules):

- Loose file against loose file: the mod with the higher priority (later in `mods = [...]`) wins.
- Loose file against a file in a BSA: the loose file wins, whatever the priority.
- BSA against BSA: the BSA whose plugin loads later wins. The game's own `Skyrim - *.bsa` load first.
- A BSA loads only if an active plugin has its name (`Mod.bsa` or `Mod - Textures.bsa` for `Mod.esp`). The tool
  flags a BSA that doesn't load.

MO2's left pane and the Conflicts tab show the same thing for loose files; use them to look closer.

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
- **Files a mod's author says to delete or hide.** Hide them: `hide` in the mod's `[install]`, tried in the lab with
  `curate install --hide` ("Hidden files" in [../MODLIST.md](../MODLIST.md)). Say in a comment why each goes.

## 2. Record conflicts

**First, the overlaps.** `curate conflicts` also lists, pair by pair, the records two plugins both change, and what
each checked plugin changes (new records, and overrides by master and record type). Two plugins changing a record
is normal. What matters is what the loser's version loses.

**Then what is lost: `sovngarde curate records`** (same `--mod` and `--all`; MCP `curate_records`). It runs
SSEEdit, the community's record tool, on `Curation`'s whole load order, without a click, in about 15 seconds:

1. `curate sseedit` once, to install SSEEdit (the owner's yes for it stands).
2. `curate records --mod <name>`. SSEEdit's window opens and closes by itself. Sovngarde builds the Data folder
   SSEEdit reads (hard links in `<workspace>\.sovngarde\sseedit\Data`), presses OK in its plugin dialog, runs a
   read-only script and closes it.
3. Read the report. For each record SSEEdit marks red (a change that loses) or pink (critical), it lists every
   version in load order with SSEEdit's verdict (`master`, `loses`, `wins`, `wins-as-master`, …), and for each
   losing plugin the fields where its change is gone. A summary per losing plugin comes first.

Its flags point at what usually matters: lost scripts (`VMAD`), keywords, leveled list entries, factions, perks,
spells, items, navmeshes and AI packages; critical conflicts; and `wins-as-master`, a winner identical to the
master that undoes every other plugin's change on that record.

**Undone fixes: `sovngarde curate reverts`** (MCP `curate_reverts`). `curate records` looks only at the records the
checked mods take part in. A mod already in the list can also undo a fix: a plugin made from the plain game carries
Skyrim.esm's old values back over the plugins before it. `curate reverts` reads every active plugin's own bytes, in
seconds and with no program. **Run it after every sort.** It reports:

- **Water seams:** neighboring outdoor cells whose water types no longer match, which show as a straight line across a
  river or lake. The plugin named has the wrong water. Fix each with a load order rule, and `modlist lint` warns
  while one is left. This is how Riverwood's seam of 2026-12-22 would have been caught, and it found two more.
- **Fixes undone,** per pair of plugins: fields that are Skyrim.esm's again after Bethesda's own updates or the
  unofficial patch changed them. A lead, not a verdict: Lumina moves lights on purpose. `--plugin <name>` lists that
  plugin's records, `--all` every record.

To see a place in the game, [visit it](../WORLD_TEST.md): `sovngarde test --world --candidate --visit
Tamriel/25/-17`. Add `--still` before and after a change to get the same picture twice.

**To look by hand,** `curate sseedit --open` starts SSEEdit with every plugin of `Curation` loaded. Look, never
save: the plugins in its Data folder are the mods' own files. Every 14 days SSEEdit first shows a message from its
developer; the person at the screen closes it. The curator may drive this window through computer use when a
question needs it ([README.md](README.md), "Tools").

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

1. **Sort with `curate sort`,** with MO2 closed, from the repository (`--list` names another list folder). It runs
   LOOT's library on the files MO2's virtual Data folder would show (the game's Data, then `Curation`'s enabled mods
   in priority order, then Overwrite), with a fresh masterlist and the list's own rules, and writes `Curation`'s load
   order. The Anniversary plugins the game doesn't load by itself go first, by name, as the `modlist` step writes them
   for players. It lists LOOT's notes, the list's rules that apply, the installed plugins left off, and how many of
   Bethesda's own plugins LOOT finds dirty (`curate clean` cleans them: "Cleaning" below).
2. **Read what moved.** If LOOT moved plugins you didn't touch, find out why (often a masterlist update) before
   accepting it.
3. **Record every exception as LOOT metadata,** never as a drag:
   - a `Load After` rule for one pair, with the reason in the rule's `detail`;
   - a group, for a set of plugins that must sit before or after many others.

   Keep the rules in `modlist/loot/userlist.yaml` (LOOT's userlist format), so every curator sorts the same way.
   Create the file with the first rule. `curate sort` reads it and prints each rule with its reason:

   ```yaml
   plugins:
     - name: 'Patch.esp'
       after:
         - name: 'Mod.esp'
           detail: 'Patch.esp carries Mod.esp''s cell edits; checked with curate records on 2026-12-05.'
   ```

   A rule that names a plugin no longer installed gets a warning: drop it when its mod leaves the list.
4. **Check before writing a rule an author asks for.** Look at the actual record overlaps (`curate records`)
   first. An installer's order instructions can fight the list.
5. **Recheck overlaps after the sort** (`curate conflicts`, `curate records`). LOOT may satisfy a rule by moving a
   different plugin than the one you meant.
6. **The second sort must change nothing.** `curate sort` sorts twice by itself and says when the second sort moves
   a plugin: two rules then pull it both ways.
7. **Read the end of the list by eye:** patches after their targets, generated outputs last.
8. **Write the result** into `plugins = [...]` in `modlist.toml` with `curate order --write`: the list's plugins
   only, in the lab's order, comments kept. Without `--write` it only compares. A plugin whose mod has no
   `mods/<id>.toml` yet is left out and named. The base game masters and Creation Club plugins are written by the
   `modlist` step itself.

**Unsure LOOT messages.** LOOT checks some files in the game folder (`../skse64_loader.exe`, `../d3dx9_42.dll`).
In the lab, Root Builder copies mods' `Root/` files there only while the game runs, so LOOT doesn't see them.
`curate sort` marks a message that depends on such a file "Unsure" and names the mod that has it.

## 4. Cleaning

- **What SSEEdit reports:** ITMs (records identical to the master), deleted references (UDRs), and deleted
  navmeshes. LOOT's report on a plugin is a lead; your own SSEEdit check against your own masters decides,
  especially for Creation Club plugins on 1.5.97.
- **Deleted navmeshes in a mod are real defects.** They can crash the game. Tell the author, or don't ship the mod.
  In the official masters they are known issues, left alone.
- **Bethesda's own plugins are cleaned on the player's PC** ([0002](../../modlist/decisions/0002-clean-official-plugins.md)).
  With MO2 closed, `curate clean` cleans the ones LOOT finds dirty with SSEEdit's Quick Auto Clean, from the Stock
  Game's files, into the mod "Sovngarde Clean Masters" at the bottom of `Curation`. SSEEdit runs minimized, one
  plugin at a time, nothing to click: about 6 minutes. It prints each plugin's counts, and then what LOOT still
  flags (a plugin SSEEdit leaves as it was, today `cceejsse005-cave.esm`). `--write` puts the hashes into
  `modlist.toml` as `[clean]`; the `modlist` step repeats the cleaning for players ("Cleaning" in
  [../MODLIST.md](../MODLIST.md)). `--plugin <name>` cleans only those. Then `modlist build --hash`, the owner's
  test with "Play release candidate", and a changelog line on saves.
- **A mod's plugin changes a third-party file, and Sovngarde doesn't ship changed copies** (reference, never
  redistribute). So, in order:
  1. a version the author already cleaned;
  2. leave it, when the report is only ITMs that don't hide anything the list needs (ITMs are often harmless);
  3. a decision record, when a plugin truly needs cleaning (options: ask the author, or extend the `modlist`
     step's cleaning to that plugin, as 0002 did for Bethesda's).
- In the lab, clean a mod's plugin only as a backup copy, one plugin at a time, with nothing else loaded (SSEEdit's
  Quick Auto Clean). That tells you whether cleaning matters. It doesn't go into the list.

## 5. Plugin budget

- **254 full plugins** (`.esm`, and `.esp` without the ESL flag) **and 4096 light ones.** The base game and the
  Creation Club plugins count. BEES doesn't raise either number.
- **Count after every change,** and write the totals in the changelog.
- **Don't ESL-flag or compact third-party plugins.** It changes their files, and it can break FaceGen links and
  scripts that look records up by FormID. Prefer a light alternative, or decide which mod is worth a full slot.

## 6. Generated outputs

Some mods need a tool to build files from the whole list: BodySlide (bodies), Pandora or Nemesis (animations),
Synthesis or a merged leveled list patch, xLODGen and DynDOLOD (distant objects), PGPatcher, TexGen. The list's
first is PGPatcher ([0003](../../modlist/decisions/0003-pgpatcher-on-the-players-pc.md)). The LOD tools
came second ([0004](../../modlist/decisions/0004-generate-lod-on-the-players-pc.md)).

- These files depend on the exact list, and they're built from other authors' assets, so the list can't simply
  ship them. **The first mod that needs a generator needs a decision record:** run the tool on the player's
  machine during install, ship outputs with permission, or do without.
- **PGPatcher in the lab:** after `curate sort`, `curate pgpatcher` runs it for `Curation`. It closes MO2, writes
  `Tools\PGPatcher\cfg\settings.json`, and starts PGPatcher through MO2 with nothing to click. While it runs, the
  mod "Sovngarde PGPatcher (RC)" is off; after, it is on at the top. `PGPatcher.esp` is flagged as a master, so it goes right after the
  other masters (MO2 moves it there by itself, and shifts other plugins on the way); `PG_1.esp`, … go last. It reports the files, the TruePBR entries PGPatcher found, and its warnings and errors.
  It takes minutes; the log is `Tools\PGPatcher\log\PGPatcher.log`. The first time, `--yes` downloads PGPatcher
  (99 MB; the owner said yes on 2026-12-07).
  - Run it again after any change to the lab's mods or load order: its output is made from them. `curate pgpatcher
    --check` says whether it's still up to date.
  - The output never goes in the list. `curate order` and `curate diff` leave both profiles' outputs out.
- **The distant world in the lab:** after `curate sort`, `curate lod` makes the grass cache, the ground, the far
  textures and the distant objects for `Curation`, and runs PGPatcher between the ground and the textures when its
  output is out of date. `--step` makes one part, `--check` only says which are up to date. Each goes into its own
  "(RC)" mod: the output rules above hold for them too.
- **Rules from the first list,** for when generators arrive:
  - one output mod per generator, set in the tool itself, placed in an outputs block at the end;
  - disable a generator's output before running it again;
  - run order: LOOT, BodySlide, Pandora, Synthesis, LOOT, xLODGen, AutoBlend, PGPatcher, TexGen, DynDOLOD;
  - check that a patcher read the files that really win, not its own earlier output;
  - sort, generate, enable the output, sort again, read the end of the list.

## 7. Overwrite

**Overwrite stays empty.** Anything that lands there came from a program writing files at runtime: logs, caches,
settings. Find which mod or tool wrote it. Then move it into the right mod or an outputs mod, or delete it if it's
disposable. `curate conflicts` warns when it isn't empty. Ask the owner before deleting anything there.

Known writers: Community Shaders builds its shader cache in `ShaderCache\` (thousands of files, rebuilt when
missing); SKSE plugins write settings and logs under `SKSE\`; Root Builder may leave files under `Root\`.

A copy of a list setting INI in Overwrite hides the list's settings: NGIO writes `SKSE\Plugins\GrassControl.ini`
there when it starts before "Sovngarde List Settings" has its copy. Sovngarde 0.1.4 moves such a copy to
`Backups/overwrite/` at every Play ([MODLIST.md](../MODLIST.md), "Options").

## 8. Writing it down

Every conflict kept on purpose, and every fix, goes into the mod's TOML comments and the changelog entry:

```toml
# Conflicts (checked 2026-12-01, list 0.2.0):
# - Wins over the Unofficial Patch on the MQ101 and MQ102 quest records, on purpose: its author says it must
#   load late, and LOOT does that.
# - Loses nothing.
```

Next: [TESTING.md](TESTING.md).
