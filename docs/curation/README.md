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
| 9. Release | Changelog with save safety, version bump, commit. | A list version | [MANIFEST.md](MANIFEST.md) |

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
   explicit installer choices, placed where it belongs. ([INSTALL.md](INSTALL.md))
5. **Review conflicts and load order.** Sort with `curate sort`. Fix what drops something wanted, with a patch or
   LOOT metadata. Never with a silent drag. ([CONFLICTS.md](CONFLICTS.md))
6. **Hand it to the owner to test** on a new character, with what to try. Afterwards read the logs; Overwrite stays
   empty. ([TESTING.md](TESTING.md))
7. **Promote it, after the owner's go-ahead.** Write the mod's TOML, place it, update the plugins, build, verify on
   `Default`, write the changelog, commit. ([MANIFEST.md](MANIFEST.md))
8. **Report to the owner.** What was installed, which conflicts were resolved and how, what was tested, and whether
   an existing save survives it.

[EXAMPLE.md](EXAMPLE.md) walks through this for Live Another Life. It shows the most common surprise: the current
file needs a newer game than 1.5.97.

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
| `modlist/loot/userlist.yaml` | The curators' LOOT rules, each with a reason. Created with the first rule. |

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
  (`crates/loot`) that is never shipped to players. Build it once with `cargo build -p sovngarde-loot`. SSEEdit is
  still an MO2 executable for record conflicts.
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
  above every separator shows under "Unsorted", flagged "needs a section".

## Tools

What exists today, what to use meanwhile, and what is planned. The commands live in `crates/core/src/curate.rs`
(Nexus) and `crates/core/src/lab.rs` (the lab), with thin CLI (`sovngarde curate …`) and MCP (`curate_*`)
wrappers, as [../../AGENTS.md](../../AGENTS.md) describes. Add the planned ones the same way.

### The `curate` commands

`search`, `info`, `files`, `describe` and `preview` read Nexus's public API: no API key, no download. `get`
downloads one file. `install`, `sort` and `select` work on the lab and need MO2 closed. From a checkout, run them
with `cargo run -q -p sovngarde-cli -- curate …`. Every command but `select` takes `--json`. A mod can be given as
its id or its Nexus link.

| Command | What it shows |
|---|---|
| `curate search <words>` | Mods whose name matches, most endorsed first (`--sort downloads`, `relevance` or `updated`; `--count`). Marks mods the list already has. |
| `curate info <mod>` | The mod's facts; its requirements, followed recursively, with DLC and Creation Club needs; its MAIN files and what they contain; the newest file from before Skyrim 1.6; and flags. |
| `curate files <mod>` | Every file, newest first: id, category, version, size, date and flags (`--all` adds removed files). |
| `curate describe <mod>` | The description as plain text (`--raw` gives the author's BBCode). |
| `curate preview <mod> <file>` | What one file contains, from Nexus's index of archive contents, with flags. |
| `curate get <mod> <file>` | Without `--yes`: the file, its size in bytes and where it would go. Nothing is downloaded. With `--yes`: downloads it into MO2's downloads folder, checks the size and the MD5 against Nexus, and prints the MD5 and BLAKE3. Needs the owner's yes and their Nexus Premium account. |
| `curate fomod <mod> <file>` | A downloaded file's FOMOD installer: every step, group and option, with each option's type for this game, and the groups that need a choice. With `--choices <file.toml>`, the problems or the files those choices install. Installs nothing; no network. |
| `curate install <mod> <file>` | Installs a downloaded file as an MO2 mod named after the Nexus mod (`--name` to change it), on top of `Curation`, with its plugins enabled. Prints each plugin's masters, ESL flag and form version, missing masters, BSAs and INIs. A FOMOD installer needs `--choices <file.toml>`: it runs with them, as the list's installer will. |
| `curate sort` | Sorts `Curation`'s plugins with LOOT (masterlist downloaded fresh) and writes its `plugins.txt` and `loadorder.txt`. Prints the order and LOOT's notes, the installed plugins left off, and how many of Bethesda's own plugins LOOT finds dirty. |
| `curate select <profile>` | Picks the profile MO2 opens when started by hand. The app's Play buttons pick their own. |

Over MCP the same tools are `curate_search`, `curate_info`, `curate_files`, `curate_describe`,
`curate_preview`, `curate_get` (its `confirmSize` takes the place of `--yes`: the size in bytes the owner said yes
to), `curate_fomod`, `curate_install` (both take `choices`) and `curate_sort`.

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

| Job | Today | Planned |
|---|---|---|
| Search Nexus. Read a mod's summary, requirements, files and description. | `curate search`, `curate info`, `curate files`, `curate describe` | Exists |
| Count the Wabbajack lists that use a mod, and the files they pin | Wabbajack's published list reports | `curate usage` |
| See what an archive holds without downloading it | `curate preview` | Exists |
| Which vanilla assets still look vanilla, and how many a candidate would replace | A look in game, and `curate preview` of the candidate | `curate coverage` |
| Download one pinned file | `curate get <mod> <file>` (Premium), or MO2's "Mod Manager Download" on the file's page | Exists |
| Install a plain archive in the lab | `curate install <mod> <file>` | Exists |
| Run a FOMOD installer with recorded choices | `curate fomod` to read it, `curate install … --choices` | Exists. The manifest's `kind = "fomod"` runs the same code |
| Place a mod in the lab profile | `curate install` puts it on top; MO2's left pane moves it lower | `curate place` |
| Asset conflicts | MO2: the conflict flags in the left pane, and the mod's Conflicts tab | `curate conflicts`, loose files and BSAs |
| Plugin headers: masters, ESL flag, form version | `curate install` | Exists. Record counts: SSEEdit |
| Record conflicts | SSEEdit | Stays in SSEEdit |
| Load order suggestion | `curate sort` (LOOT's library, through `sovngarde-loot`) | Exists. Players' machines never run LOOT ("Load order" in [../MODLIST.md](../MODLIST.md)) |
| Compare the lab with the one-click install | Compare the two profiles' `modlist.txt`, `plugins.txt` and file lists ([MANIFEST.md](MANIFEST.md)) | `curate diff` |
| The manifest matches its TOML files | `sovngarde modlist build --check`, and `cargo test --workspace` | Exists |
| List health | The checklists in [TESTING.md](TESTING.md) | `modlist lint` |

Until a planned command exists, do that job with the tool in the "Today" column. The GUI tools (MO2's installer,
SSEEdit) are the owner's to run, unless the owner lets the curator drive them through computer use. In that case,
write down exactly what to click and choose before starting.

## Ground rules

- **Never write into the Stock Game.** Files that go next to `SkyrimSE.exe` go in a mod's `Root/` folder, and Root
  Builder deploys them (invariant 2 in [../../AGENTS.md](../../AGENTS.md)).
- **Close MO2 before editing profile files.** MO2 rewrites `modlist.txt`, `plugins.txt` and `loadorder.txt` when
  it exits, and would undo the edit.
- **Downloads need the owner's yes.** Show each file's name, Nexus mod and file id, and size, and the total. One
  yes covers that batch. Anything beyond it gets asked again.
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
