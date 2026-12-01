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
| 6. Test | A new character on the lab profile. Logs, Overwrite, save and reload. | A test result | [TESTING.md](TESTING.md) |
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
4. **Install it in the lab,** with its requirements. Explicit file ids, explicit installer choices, placed where it
   belongs. ([INSTALL.md](INSTALL.md))
5. **Review conflicts and load order.** Fix what drops something wanted, with a patch or LOOT metadata. Never with
   a silent drag. ([CONFLICTS.md](CONFLICTS.md))
6. **Test it** on a new character. Read the logs. Overwrite stays empty. ([TESTING.md](TESTING.md))
7. **Promote it.** Write the mod's TOML, place it, update the plugins, build, verify on `Default`, write the
   changelog, commit. ([MANIFEST.md](MANIFEST.md))
8. **Report to the owner.** What was installed, which conflicts were resolved and how, what was tested, and whether
   an existing save survives it.

[EXAMPLE.md](EXAMPLE.md) walks through this for Live Another Life. It shows the most common surprise: the current
file needs a newer game than 1.5.97.

## Who decides what

- **The owner decides what the list is:** which mods, which look, which trade-offs. A research note ends with a
  recommendation, not with a done deal.
- **The curator does the work:** research, install, review, test, manifest. The curator is usually the AI agent.
  Within an approved mod, the curator picks installer options and installs requirements without asking about each
  one, and writes down why.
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
  2. Copy `MO2/profiles/Default` to `MO2/profiles/Curation` (or use MO2 → Profiles → Copy).
  3. Do this again before each new curation task, so the lab starts from the released list. Delete lab saves you no
     longer need.
- **Curator tools:** SSEEdit and LOOT, added as MO2 executables. They are for curators only and never part of the
  list.
- **Mod folders are shared** between profiles. A trial mod's folder in `MO2/mods/` shows up in `Default` too,
  disabled. Leave it disabled there. Delete a rejected mod's folder at the end of the task.
- **Play starts the profile selected in MO2.** Sovngarde's Play button runs `moshortcut://:SKSE`, which uses MO2's
  selected profile. Select `Default` again when you finish testing, or the player will play the lab.

## Tools

What exists today, what to use meanwhile, and what is planned. The commands live in `crates/core/src/curate.rs`,
with thin CLI (`sovngarde curate …`) and MCP (`curate_*`) wrappers, as [../../AGENTS.md](../../AGENTS.md)
describes. Add the planned ones the same way.

### The `curate` commands

All but `get` read Nexus's public API: no API key, no download. From a checkout, run them with
`cargo run -q -p sovngarde-cli -- curate …`. Every command takes `--json`. A mod can be given as its id or its
Nexus link.

| Command | What it shows |
|---|---|
| `curate search <words>` | Mods whose name matches, most endorsed first (`--sort downloads`, `relevance` or `updated`; `--count`). Marks mods the list already has. |
| `curate info <mod>` | The mod's facts; its requirements, followed recursively, with DLC and Creation Club needs; its MAIN files and what they contain; the newest file from before Skyrim 1.6; and flags. |
| `curate files <mod>` | Every file, newest first: id, category, version, size, date and flags (`--all` adds removed files). |
| `curate describe <mod>` | The description as plain text (`--raw` gives the author's BBCode). |
| `curate preview <mod> <file>` | What one file contains, from Nexus's index of archive contents, with flags. |
| `curate get <mod> <file>` | Without `--yes`: the file, its size in bytes and where it would go. Nothing is downloaded. With `--yes`: downloads it into MO2's downloads folder, checks the size and the MD5 against Nexus, and prints the MD5 and BLAKE3. Needs the owner's yes and their Nexus Premium account. |

Over MCP the same tools are `curate_search`, `curate_info`, `curate_files`, `curate_describe`,
`curate_preview` and `curate_get` (its `confirmSize` takes the place of `--yes`: the size in bytes the owner said yes
to).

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
| Run a FOMOD installer with recorded choices | MO2's installer dialog, with the choices written down | `curate install … --choices`, which needs FOMOD support in core (the manifest needs it too) |
| Place a mod in the lab profile | MO2's left pane | `curate place` |
| Asset conflicts | MO2: the conflict flags in the left pane, and the mod's Conflicts tab | `curate conflicts`, loose files and BSAs |
| Plugin headers: masters, ESL flag, form version, record count | SSEEdit | `curate plugins` |
| Record conflicts | SSEEdit | Stays in SSEEdit |
| Load order suggestion | LOOT, started through MO2 in the lab | `modlist sort` with libloot (see "Load order" in [../MODLIST.md](../MODLIST.md)) |
| Compare the lab with the one-click install | Compare the two profiles' `modlist.txt`, `plugins.txt` and file lists ([MANIFEST.md](MANIFEST.md)) | `curate diff` |
| The manifest matches its TOML files | `sovngarde modlist build --check`, and `cargo test --workspace` | Exists |
| List health | The checklists in [TESTING.md](TESTING.md) | `modlist lint` |

Until a planned command exists, do that job with the tool in the "Today" column. The GUI tools (MO2's installer,
SSEEdit, LOOT) are the owner's to run, unless the owner lets the curator drive them through computer use. In that
case, write down exactly what to click and choose before starting.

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
