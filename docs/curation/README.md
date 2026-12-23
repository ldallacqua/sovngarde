# Curating the mod list

How a mod gets into Sovngarde's list, and how the list stays healthy. Read this before you change anything in
`modlist/`.

A one-click install is the end of the work, not the start. Every mod is researched, installed by hand in a test
profile, checked for conflicts and tested in game first. Only then does it go into the manifest. That way every
player gets exactly what was tested.

The process comes from the owner's first list,
[skyrim-modlist-decisions](https://github.com/ldallacqua/skyrim-modlist-decisions). That list was built by hand
in MO2 with an AI agent. Its rules carry over here. Its tools are being rebuilt inside Sovngarde (see "Tools").

## The lifecycle

```
1 Discover → 2 Research → 3 Owner approves → 4 Install in the lab → 5 Review conflicts
           → 6 Test in game → 7 Promote to the manifest → 8 Verify the one-click install → 9 Release
```

| Stage | What happens | What it leaves behind | Guide |
|---|---|---|---|
| 1. Discover | Find candidates for a need, or start from the mod the owner named. | A shortlist | [RESEARCH.md](RESEARCH.md) |
| 2. Research | Read the page, requirements, files and bug reports. Check the fit with 1.5.97 and with the list. | A takeaway, and a research note when needed | [RESEARCH.md](RESEARCH.md), [CRITERIA.md](CRITERIA.md) |
| 3. Approve | The owner reads the takeaway and says yes, no or "not now". | A yes, or an entry in `rejected.md` | |
| 4. Install | Download the pinned files. Install them in the `Curation` profile with recorded choices. | MO2 mod folders | [INSTALL.md](INSTALL.md) |
| 5. Review | Asset and record conflicts, load order, patches, cleaning, plugin budget. | Conflict notes | [CONFLICTS.md](CONFLICTS.md) |
| 6. Test | The owner plays a new character on the lab profile. Logs, Overwrite, save and reload. | A test result, and the owner's go-ahead | [TESTING.md](TESTING.md) |
| 7. Promote | Write the mod's TOML, place it, update the load order, build. | A manifest change | [MANIFEST.md](MANIFEST.md) |
| 8. Verify | Run the `modlist` step on `Default` and compare it with the lab. | A match | [MANIFEST.md](MANIFEST.md) |
| 9. Release | Changelog with save safety, version bump, commit; then a `list-v*` tag, with the owner's yes. | A published list version | [MANIFEST.md](MANIFEST.md) |

No stage is skipped because a mod "looks simple". A small mod built for the wrong game version crashes the game
as surely as a big one.

## "Install mod X": the short path

When the owner says "install Alternate Start - Live Another Life", this is the whole job:

1. **Find it and read it.** Start with `curate search`, `curate info` and `curate files` (see "Tools"). Then the
   description, changelog, and the bugs and posts tabs. ([RESEARCH.md](RESEARCH.md))
2. **Check the hard criteria.** A file that works on 1.5.97. Every requirement available for 1.5.97. No SKSE
   plugin without a 1.5.97 build. No clash with the list's foundations. ([CRITERIA.md](CRITERIA.md))
3. **Tell the owner what you found.** Takeaway first. If a criterion fails or a choice is needed (an older file,
   an extra requirement, a list decision), stop there and ask. Otherwise list the files to download, with sizes,
   and get a yes.
4. **Install it in the lab,** with its requirements: `curate get`, then `curate install`. Explicit file ids,
   explicit installer choices, placed where it belongs with `curate place`. ([INSTALL.md](INSTALL.md))
5. **Review conflicts and load order.** Sort with `curate sort`. Then `curate conflicts` for the files it shares and
   `curate records` for the records it changes, and `curate reverts` for what the new order undoes. Fix what drops something wanted, with a patch or a LOOT rule in
   `modlist/loot/userlist.yaml`. Never with a silent drag. ([CONFLICTS.md](CONFLICTS.md))
6. **Hand it to the owner to test** on a new character, with what to try. Afterwards read the logs; Overwrite stays
   empty. ([TESTING.md](TESTING.md))
7. **Promote it, after the owner's go-ahead.** Write the mod's TOML, place it, write the plugins (`curate order
   --write`), build, verify on `Default` (`curate diff`), write the changelog, commit. ([MANIFEST.md](MANIFEST.md))
8. **Report to the owner.** What was installed, which conflicts were resolved and how, what was tested, and whether
   an existing save survives it.

[EXAMPLE.md](EXAMPLE.md) walks through this for Live Another Life. It shows the most common surprise: the current
file needs a newer game than 1.5.97.

## Starting from the old list

The owner may say "install the lighting mods we chose before", meaning the old list,
[skyrim-modlist-decisions](https://github.com/ldallacqua/skyrim-modlist-decisions) (a clone may sit in
`C:\dev\skyrim-modlist-decisions`). The old list is a reference, not a plan to copy:

1. **Read what it chose and why.** Its decision records name the mods (Community Shaders and its features, say),
   their requirements and patches, and what the owner found in game. Write that down as a shortlist, marked
   **[O]** ([RESEARCH.md](RESEARCH.md)).
2. **Research each one again, today.** Read the mod's page as it is now: the current version, its requirements,
   its 1.5.97 file, its bug reports, its patches. A mod may have changed, been replaced or be abandoned. A newer
   mod may do the job better. A version pinned there is not a reason to pin it here.
3. **Pick the current version that works on 1.5.97,** by [CRITERIA.md](CRITERIA.md). When the newest file needs a
   newer game, take the newest 1.5.97 file, and say so.
4. **Choose patch hub options for Sovngarde's list,** not the old one: tick a patch only for mods this list has.
5. **Write a takeaway for the batch** (below) and wait for the owner's yes. Then follow the short path above.

[../../modlist/research/community-shaders.md](../../modlist/research/community-shaders.md) is a worked example: it
starts from the old list's decisions and checks every claim again.

## A batch of mods

A request often means several mods that belong together: a framework, its features, their requirements and
patches. Treat them as one batch:

- **One takeaway, one download yes.** List every file of the batch with its size and the total. Say which mod each
  one serves, and which are optional.
- **Install in dependency order:** frameworks and their requirements first, then the mods that use them, then
  patches and patch hubs last, after everything they patch is in.
- **Sort and review once the batch is in,** then again after each fix. `curate conflicts` and `curate records`
  take several `--mod` names at once.
- **One test, one list version.** The owner tests the batch together. It ships as one list version, with one
  changelog entry that names every mod.
- **Split it when it's too big to test in one sitting,** or when part of it needs a decision the rest doesn't.

## Who decides what

- **The owner decides what the list is:** which mods, which look, which trade-offs. A research note ends with a
  recommendation, not with a done deal.
- **The curator does the work:** research, the lab install with its requirements, LOOT, the conflict review, and
  the manifest. The curator is usually the AI agent. Within an approved mod, the curator picks installer options and
  installs requirements without asking about each one, and writes down why. Ask about an installer option only when
  it matters to the list.
- **The owner tests.** The curator leaves `Curation` ready to play and says what to try. The owner plays it and
  gives the go-ahead. Only then does the curator change the manifest.
- **Ask the owner first when:**
  - a hard criterion fails;
  - the choice changes the list's direction (a new renderer, body, animation framework or foundation mod);
  - the downloads go beyond what the owner asked for, or past about 1 GB in all;
  - an existing save would break;
  - a decision record would change.

## Where things live

| Path | What |
|---|---|
| `docs/curation/` | This process: how a mod gets in. |
| `modlist/modlist.toml`, `modlist/mods/*.toml` | The list itself. Comments carry the review notes. |
| `modlist/manifest.json` | Built from the TOML files. Never edited by hand. |
| `modlist/CHANGELOG.md` | Every list version: what changed, what the review found, save safety. |
| `modlist/decisions/` | Decision records: choices that shape the list. |
| `modlist/research/` | Research notes: the evidence behind the choices. |
| `modlist/rejected.md` | Mods that were turned down, and when to look again. |
| `modlist/loot/userlist.yaml` | The curators' LOOT rules, each with its reason in `detail`. Created with the first rule; `curate sort` reads it. |

These records move with the list when it gets its own repository (see "Assessment" in
[../MODLIST.md](../MODLIST.md)).

## The lab

Curation happens in a test profile. Never in the player's profile.

- **Where:** in the curator's own Sovngarde workspace (for example `C:\Games\Sovngarde`), in a second MO2 profile
  named `Curation`.
- **Why a second profile:**
  - The `modlist` step writes only the `Default` profile. It puts the list's mods on top, in manifest order. A
    mod installed there by hand would drop below the whole list on the next run, and the review would be wrong.
  - Each profile has its own INIs and saves (Sovngarde turns on local INIs and local saves). A test character
    never touches the player's saves.
- **Set it up,** with MO2 closed:
  1. Run the `modlist` step, so `Default` is exactly the current manifest.
  2. `curate install` creates `Curation` from `Default` (its files, not its saves) when it doesn't exist. By hand:
     copy `MO2/profiles/Default` to `MO2/profiles/Curation`, without `saves`.
  3. Start each new curation task from a fresh copy, so the lab starts from the released list. Delete lab saves you
     no longer need.
- **Curator tools:** `curate sort` runs LOOT's library through `sovngarde-loot`, a separate GPL program
  (`crates/loot`) that is never shipped to players. Build it once with `cargo build -p sovngarde-loot`.
  `curate sseedit` downloads SSEEdit's official release into `<workspace>\Tools\SSEEdit` (the owner approved that
  download); `curate records` runs it without a click. Neither goes into a profile or the list. `curate pgpatcher`
  downloads PGPatcher's official release into `<workspace>\Tools\PGPatcher` the first time, and runs it for
  `Curation` into the mod "Sovngarde PGPatcher (RC)" (decision
  [0003](../../modlist/decisions/0003-pgpatcher-on-the-players-pc.md)).
- **Mod folders are shared** between profiles. A trial mod's folder in `MO2/mods/` shows up in `Default` too,
  disabled. Leave it disabled there. Delete a rejected mod's folder at the end of the task.
- **Two Play buttons.** The Ready stage's gold **Play** always starts the installed list (`Default`). While a
  `Curation` profile exists, a second button, **Play release candidate**, starts it, with the trial mods listed
  under it. Each selects its profile first, and closes an MO2 that has the other one open (the game isn't
  running, so nothing loses its mods). The owner tests with the second button; no profile switching by hand.
  CLI: `sovngarde play --candidate`; MCP: `launch_game` with `candidate: true`.
- **The startup test first.** Before asking the owner to play, run the startup test on the candidate (CLI
  `sovngarde test --candidate`, MCP `test_game`, or the Ready screen's "Startup test" panel). It starts the game,
  waits for the main menu, closes it and reports plugins that didn't load, log errors, crash logs and new files in
  Overwrite. Fix what it finds before the owner's test. It needs the PC free, and it stops at the main menu.
- **The Mods view compares the builds.** While a `Curation` profile exists, the app's Mods view lists the mods and
  plugins of both profiles, with a List and an RC mark on each row and the trial mods highlighted. The owner checks
  what a test adds there, without opening MO2. Its header links to `manifest.json` on GitHub.
- **Put a trial mod in its section.** The lab profile has the list's separators. Drop the trial mod under the
  separator of the section it will join (a new separator for a new section), so the Mods view groups it there. A mod
  above every separator shows under "Unsorted", flagged "needs a section". The mods Sovngarde makes (the list
  settings, the cleaned masters, PGPatcher's output) show under "Made by Sovngarde" instead: they need none.

## Tools

What exists today, and what to use for each job. The commands live in `crates/core/src/curate.rs` (Nexus),
`crates/core/src/usage.rs` (Wabbajack lists), `crates/core/src/lab.rs` (the lab), `crates/core/src/conflicts.rs`
(files and record overlaps), `crates/core/src/coverage.rs` (vanilla assets), `crates/core/src/sseedit.rs` (SSEEdit)
and `crates/core/src/lint.rs` (list health), with thin CLI (`sovngarde curate …`, `sovngarde modlist lint`) and MCP
wrappers, as [../../AGENTS.md](../../AGENTS.md) describes. Add new ones the same way.

### The `curate` commands

`search`, `info`, `files`, `describe` and `preview` read Nexus's public API: no API key, no download. `usage`
reads Wabbajack's published list reports. `get` downloads one file. `install`, `place`, `sort` and `select` work on
the lab and need MO2 closed. `conflicts`, `records`, `diff` and `coverage` only read the lab. From a checkout, run them with `cargo run -q -p sovngarde-cli -- curate …`. Every command but
`select` takes `--json`. A mod can be given as its id or its Nexus link; `--mod` takes the MO2 mod's name.

| Command | What it shows |
|---|---|
| `curate search <words>` | Mods whose name matches, most endorsed first (`--sort downloads`, `relevance` or `updated`; `--count`). Marks mods the list already has. |
| `curate info <mod>` | The mod's facts; its requirements, followed recursively, with DLC and Creation Club needs; its MAIN files and what they contain; the newest file from before Skyrim 1.6; and flags. |
| `curate files <mod>` | Every file, newest first: id, category, version, size, date and flags (`--all` adds removed files). |
| `curate describe <mod>` | The description as plain text (`--raw` gives the author's BBCode). |
| `curate preview <mod> <file>` | What one file contains, from Nexus's index of archive contents, with flags. |
| `curate usage <mod>` | The Wabbajack lists that use the mod and the file each pins, from Wabbajack's published reports (cached a day; `--refresh`). Lists are found by the mod's Nexus name. A list with BEES most likely runs 1.5.97, so its files are leads for a 1.5.97 file. Reads 10 list reports (`--limit`, at most 40). |
| `curate get <mod> <file>` | Without `--yes`: the file, its size in bytes and where it would go. Nothing is downloaded. With `--yes`: downloads it into MO2's downloads folder, checks the size and the MD5 against Nexus, and prints the MD5 and BLAKE3. Needs the owner's yes and their Nexus Premium account. `curate get --url <link>` does the same for a file outside Nexus (a manifest `url` source), with its BLAKE3 for the manifest. |
| `curate fomod <mod> <file>` | A downloaded file's FOMOD installer: every step, group and option, with each option's type for this game, and the groups that need a choice. With `--choices <file.toml>`, the problems or the files those choices install. Installs nothing; no network. |
| `curate install <mod> <file>` | Installs a downloaded file as an MO2 mod named after the Nexus mod (`--name` to change it), on top of `Curation`, with its plugins enabled. Prints each plugin's masters, ESL flag and form version, missing masters, BSAs and INIs. A FOMOD installer needs `--choices <file.toml>`: it runs with them, as the list's installer will. `--hide <pattern>` (repeatable) renames the files a manifest `hide` pattern names to `.mohidden`. `--url <link>` installs a file `curate get --url` downloaded; `--bundled <folder>` installs the list's own files from `modlist/files/<folder>/`. |
| `curate place <mod>` | Moves a mod in `Curation`'s priority order: `--after <mod>` (a higher priority: it wins that mod's file conflicts), `--before <mod>`, or `--section <name>` (the section's highest priority, the end of its `mods`). A section the lab lacks is made: where `modlist.toml` puts it, or at `--after-section` / `--before-section <name>`. MO2 must be closed. |
| `curate sort` | Sorts `Curation`'s plugins with LOOT (masterlist downloaded fresh) and the list's rules (`modlist/loot/userlist.yaml`; `--list` names another list folder), and writes its `plugins.txt` and `loadorder.txt`. Sorts twice and says when the second sort moves a plugin. Prints the order, LOOT's notes ("Unsure" when a note depends on a mod's `Root/` file), the list's rules, the installed plugins left off, and how many of Bethesda's own plugins LOOT finds dirty. |
| `curate select <profile>` | Picks the profile MO2 opens when started by hand. The app's Play buttons pick their own. |
| `curate conflicts` | The files and records the trial mods share with other mods in `Curation`, pair by pair: who wins, how many, what kind, examples, and flags (scripts, SKSE plugins, menus, BSAs that don't load, a full Overwrite). `--mod <name>` (repeat it) checks those mods; `--all` checks every mod; `--paths` lists every path. Seconds, no SSEEdit. |
| `curate sseedit` | Without `--yes`: SSEEdit's pinned release, its size and its folder. With `--yes`: downloads it from xEdit's GitHub release, checks size and BLAKE3, and unpacks it into `Tools\SSEEdit`. `--open` starts it with its window on `Curation`, every plugin loaded, for a look by hand. |
| `curate records` | Runs SSEEdit without a click on `Curation` and lists each record where a plugin's change loses to a later plugin, with the fields it loses, per record and per plugin. Flags lost scripts, keywords, leveled list entries, navmeshes and other changes that matter, critical conflicts, and winners that undo every change. Same `--mod` and `--all`. About 15 seconds. |
| `curate reverts` | What the load order undoes, read from every active plugin: neighboring outdoor cells whose water no longer matches (a straight line on a river), and fields that are Skyrim.esm's again after an earlier plugin fixed them, per pair of plugins. `--plugin <name>` or `--all` lists the records. Seconds, no program ([CONFLICTS.md](CONFLICTS.md), "Undone fixes"). |
| `curate clean` | Cleans Bethesda's dirty plugins with SSEEdit's Quick Auto Clean, from the Stock Game's files, into the mod "Sovngarde Clean Masters" at the bottom of `Curation`, and reports each plugin's counts and hashes, then what LOOT still flags. Default: the plugins LOOT finds dirty; `--plugin <name>` (repeat it) names them. `--write` puts the hashes into `modlist.toml` as `[clean]`. SSEEdit runs minimized, nothing to click, about 6 minutes. MO2 must be closed. |
| `curate pgpatcher` | Runs PGPatcher for `Curation` through MO2, nothing to click, after `curate sort`: the mod "Sovngarde PGPatcher (RC)" off while it runs, then on at the top, `PGPatcher.esp` after the other masters and its other plugins last. Reports the files, the TruePBR entries, the warnings and errors, and the log. Minutes. Closes MO2 first. Without PGPatcher installed, shows its download; `--yes` installs it first. `--check` runs nothing and says whether the output is up to date with the lab's mods and load order ([CONFLICTS.md](CONFLICTS.md), "Generated outputs"). |
| `curate lod` | Makes `Curation`'s grass cache and distant world through MO2, nothing to click, after `curate sort`: FasterNGIO, xLODGen, TexGen and DynDOLOD, each into its own "(RC)" mod, with PGPatcher before TexGen when its output is out of date. `--step grass` (or `ground`, `textures`, `objects`; repeat it) makes only that one. One that is up to date isn't made again. Closes MO2 first, and opens windows: leave them alone. `--check` runs nothing and says which are up to date ([decision 0004](../../modlist/decisions/0004-generate-lod-on-the-players-pc.md)). |
| `curate order` | Compares `Curation`'s load order with `plugins = [...]` in `modlist.toml`: new, gone and moved plugins, and active plugins left out because their mod has no `mods/<id>.toml` yet. `--write` puts the lab's order there, comments kept. |
| `curate diff` | Compares `Curation` with the one-click install (`Default`): enabled mods in MO2 order, active plugins in load order, trial mods left, and each mod's files against the record `--record` takes before the Mod list stage. Reads files only. |
| `curate coverage` | How many of the game's textures and meshes `Curation`'s mods replace (`Default` without a lab), by folder (`--depth`, `--under textures/architecture`). `--mod <name>` (repeat it; enabled or not) or `--file <mod> <file>` (from Nexus's index, nothing downloaded): how many those replace, and how many no other enabled mod does. Counts files, not looks. |

Over MCP the same tools are `curate_search`, `curate_info`, `curate_files`, `curate_describe`,
`curate_preview`, `curate_usage`, `curate_get` (its `confirmSize` takes the place of `--yes`: the size in bytes the
owner said yes to; `url` for a link), `curate_fomod`, `curate_install` (both take `choices`; `install` also `url`,
`bundled` and `hide`), `curate_place` (`afterSection`, `beforeSection`), `curate_sort` (takes `list`),
`curate_conflicts`, `curate_sseedit` (`confirmSize` installs, `open` opens), `curate_records`, `curate_reverts` (`plugin`), `curate_clean` (takes
`plugins`, `write` and `list`), `curate_pgpatcher` (`confirmSize` installs PGPatcher first, `check` only checks), `curate_lod` (`steps` names the steps, `check` only checks), `curate_order` (takes `list` and `write`), `curate_diff` (takes `record`), `curate_coverage` and `modlist_lint`.

**Flags are leads, not verdicts.** A `warn` flag is something to check before the mod can go in. An `info` flag is a
fact worth knowing. The flags look for:

- words about the game version in descriptions: 1.5.97, a newer game ("1.6.1170", "1.7.99", "AE", "the latest
  version of the game"), with the words they found;
- files uploaded before Skyrim 1.6 came out (2021-11-11), which were built for SE 1.5;
- SKSE plugins (`.dll` in `SKSE/Plugins`), a FOMOD installer, files for the game folder, plugins, BSAs and numbered
  BAIN folders, in a file's contents;
- mods Nexus files under VR; archived, removed and RAR files; requirements outside Nexus, for another game, hidden
  or missing; adult content.

What the commands print from Nexus (versions, requirements, file lists, descriptions) counts as **[R]** in a note
([RESEARCH.md](RESEARCH.md), "Evidence rules"). A flag is a lead until you've read its source.

### Every job

| Job | How | Status |
|---|---|---|
| Search Nexus. Read a mod's summary, requirements, files and description. | `curate search`, `curate info`, `curate files`, `curate describe` | Exists |
| Count the Wabbajack lists that use a mod, and the files they pin | `curate usage` | Exists |
| See what an archive holds without downloading it | `curate preview` | Exists |
| Which vanilla assets still look vanilla, and how many a candidate would replace | `curate coverage`, then a look in game | Exists |
| Download one pinned file | `curate get <mod> <file>` (Premium), or MO2's "Mod Manager Download" on the file's page | Exists |
| Install a plain archive in the lab | `curate install <mod> <file>` | Exists |
| Run a FOMOD installer with recorded choices | `curate fomod` to read it, `curate install … --choices` | Exists. The manifest's `kind = "fomod"` runs the same code |
| Place a mod in the lab profile | `curate install` puts it on top; `curate place` moves it and makes a new section | Exists |
| Asset conflicts | `curate conflicts`: loose files and BSAs, by the game's rules | Exists |
| Plugin headers: masters, ESL flag, form version | `curate install` | Exists. Record counts: `curate conflicts` |
| Which records two plugins both change | `curate conflicts` | Exists |
| Record conflicts: what a plugin's change loses | `curate records` (SSEEdit, no click); `curate sseedit --open` to look by hand | Exists |
| Fixes and water a load order undoes | `curate reverts`; `modlist lint` warns of water seams | Exists |
| See a place in the game after a change | `test --world --candidate --visit <place>` ([WORLD_TEST.md](../WORLD_TEST.md)) | Exists |
| Compare a place before and after a change | `--still` on the visit, then `scripts/compare-shots.ps1` ([WORLD_TEST.md](../WORLD_TEST.md)) | Exists |
| Clean Bethesda's dirty plugins | `curate clean --write`; the `modlist` step repeats it for players | Exists ([0002](../../modlist/decisions/0002-clean-official-plugins.md)) |
| Generated outputs: PGPatcher | `curate pgpatcher` in the lab | Exists in the lab ([0003](../../modlist/decisions/0003-pgpatcher-on-the-players-pc.md)). The `modlist` step for players: not yet |
| Load order suggestion | `curate sort` (LOOT's library, through `sovngarde-loot`, with the list's rules) | Exists. Players' machines never run LOOT ("Load order" in [../MODLIST.md](../MODLIST.md)) |
| The lab's load order into the manifest | `curate order --write` | Exists |
| Compare the lab with the one-click install | `curate diff --record`, the Mod list stage, then `curate diff` ([MANIFEST.md](MANIFEST.md)) | Exists |
| The manifest matches its TOML files | `sovngarde modlist build --check`, and `cargo test --workspace` | Exists |
| List health | `modlist lint`, then the rest of the checklist in [TESTING.md](TESTING.md) | Exists |

**Commands first:** use a command whenever one does the job, so the work runs without a screen. When a job truly
needs a GUI (MO2, SSEEdit's window) and no command does it, the owner allows the curator to drive it through computer use. Write down what you
will click and choose before starting, never save in SSEEdit's window, and report what you did. A job you had to do
by hand twice is a command to build.

## Ground rules

- **Never write into the Stock Game.** Files that go next to `SkyrimSE.exe` go in a mod's `Root/` folder, and Root
  Builder deploys them (invariant 2 in [../../AGENTS.md](../../AGENTS.md)).
- **Close MO2 before editing profile files.** MO2 rewrites `modlist.txt`, `plugins.txt` and `loadorder.txt` when
  it exits, and would undo the edit.
- **Downloads need the owner's yes.** Show each file's name, Nexus mod and file id, and size, and the total. One
  yes covers that batch. Anything beyond it gets asked again. Standing yeses: SSEEdit's pinned release through
  `curate sseedit --yes`, and PGPatcher's through `curate pgpatcher --yes`.
- **Keep the docs true.** When a command, a step or a rule changes, the docs that describe it change in the same
  commit ("Docs stay current" in [../../AGENTS.md](../../AGENTS.md)).
- **The owner's Nexus key stays secret.** Use it only through Sovngarde's code (`nexus::stored_key()`). Never print,
  log or paste the key or a signed download link.
- **Launching the game is the owner's action,** unless the owner asks the curator to do it.
- **Reference, never redistribute.** The manifest names Nexus files. Only files we author go in the list's
  repository. A cleaned, converted or patched copy of someone else's file needs their permission.
- **Records are never deleted, only superseded.** A wrong decision gets a new record that says so.
- **Records are public.** No keys, signed links, account names, saves or personal paths in them. Adult mods appear
  by name only, with no images.
- **Write it down as you go.** A conflict resolved without a note gets "fixed" again by the next curator.

More traps, collected the hard way: [PITFALLS.md](PITFALLS.md).
