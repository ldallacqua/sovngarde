# Installing in the lab

How to install an approved mod by hand in the `Curation` profile, so it can be reviewed and tested before it goes
into the manifest. Part of the [curation process](README.md).

The lab install is a rehearsal of what the one-click installer will do later. Every choice made here (which file,
which installer options, which folder, which position) becomes a line in the mod's TOML. So write each one down as
you make it.

## Before you start

- The owner approved the mod and the download batch ([RESEARCH.md](RESEARCH.md), "The takeaway").
- The lab is fresh: `Curation` was copied from `Default` after the last `modlist` run ([README.md](README.md),
  "The lab").
- MO2 is closed whenever you edit profile files.

## 1. Pick the files

- **The main file that works on 1.5.97.** The newest file is not the default; the game version is. When the
  current file needs a newer game, look for the last file built for 1.5.97 or for "SE", usually from before
  November 2021 (when Anniversary Edition and 1.6 came out). `curate info` names the newest file from before then,
  and `curate files` lists them all. Confirm it in the file's description, the changelog, or a 1.5.97 list that
  pins it.
- **Update files the author says to install on top.** Each Nexus file is its own mod in the manifest. Put an
  update right after its main file, so it wins.
- **Optional files** only when the research says the list needs them.
- **Sizes and variants.** When a file comes in texture sizes, follow the list's decision on texture size, or ask
  if there isn't one. For SFW and NSFW variants, see [CRITERIA.md](CRITERIA.md), point 8.
- **Pin by id.** Record the Nexus mod id and file id. Never "the latest".

## 2. Download

- Show the owner the batch and get a yes (if the takeaway didn't already list it). `curate get <mod> <file>`
  without `--yes` prints each file's name, version and size in bytes, and where it will go. It downloads nothing.
- **With Sovngarde:** after the yes, `curate get <mod> <file> --yes` (MCP: `curate_get` with `confirmSize`)
  downloads the file through the owner's Nexus Premium account into MO2's downloads folder, with MO2's `.meta`
  file. It checks the size, then asks Nexus which file has the archive's MD5. Over MCP, it refuses when Nexus now
  lists a size other than the one the owner said yes to. Write down the size, MD5 and BLAKE3 it prints: they are
  the manifest's `size` and `blake3`.
  - Nexus lists some files' size in KB only, and none for a few. Then the MD5 is the only proof: `curate get`
    deletes the archive when Nexus doesn't list its MD5 for that file. The exact size is the `bytes` it prints.
  - Files uploaded since mid-2026 have no archive name on Nexus, only a storage id. `curate get` names them
    `<file name>-<mod>-<version>-<file id>` with the type it reads in the archive (`.7z`, `.zip`, `.rar`), so
    MO2's Downloads tab lists them.
- **Without Premium:** the owner downloads each file in MO2 (the "Mod Manager Download" button on the file's page
  sends it to MO2's downloads). That needs MO2 to handle Nexus's `nxm://` links: MO2 → Settings → Nexus →
  associate with "Download with manager" links.
- **Check each archive:** its size matches the Files tab, and Nexus lists its MD5 for that file. `curate get` does
  both and flags a mismatch. The `md5=` value inside a download link is not the file's hash.
- **The archive stays in MO2's downloads:** it's the lab's record of what was tested.

## 3. Look inside the archive

Before installing, list what's in it. `curate preview <mod> <file>` shows this before the download, from Nexus's
index (which may be missing or lowercase for some files). After the download, check the archive itself:

- A `fomod/ModuleConfig.xml`: the mod has an installer with options.
- Plugins (`.esp`, `.esm`, `.esl`) and BSAs. Never extract BSAs.
- SKSE plugins (`SKSE/Plugins/*.dll`) and their INIs.
- Files that go next to `SkyrimSE.exe` (preloaders, ENB, other `.dll` files at the top level). These must end up
  in the mod's `Root/` folder.
- INIs the mod reads at runtime, and its documentation.
- BAIN-style numbered folders (`00 Core`, `01 Optional`): the manifest will need a `data` path for the right one.

## 4. Install

- **Plain archives, with Sovngarde:** `curate install <mod> <file>` (MCP: `curate_install`), with MO2 closed. It
  creates `Curation` from `Default` if needed, copies the archive's data folder into `MO2/mods/<Nexus mod name>`
  (`--name` to change it) with MO2's `meta.ini`, enables it on top of `Curation` with its plugins, and selects
  `Curation`. It finds the data folder like the one-click installer does, so a plain archive that installs here
  installs the same way from the manifest. Install requirements first, so a mod lands above them.
- **FOMOD installers, with Sovngarde:** `curate install` stops on them without choices.
  1. `curate fomod <mod> <file>` (MCP: `curate_fomod`) lists every step, group and option, with each option's
     type for this game ("recommended", "not usable"), and marks the groups that need a choice. Nothing is
     installed.
  2. Read every step and the mod page's advice, then choose each option on purpose. Never accept a default because
     it's there: Sovngarde doesn't either. Ask the owner only about options that matter to the list.
  3. Write the choices in a TOML file, exactly as the installer names them:

     ```toml
     [[choices]]
     step = "Main"
     group = "DLL"
     select = ['SSE v1.5.97 ("Special Edition")']
     ```

     `select = []` picks nothing, in a group that allows it.
  4. `curate fomod <mod> <file> --choices <file.toml>` shows the problems, or the files the choices install.
  5. `curate install <mod> <file> --choices <file.toml>` installs it the way the list's installer will.

  The same tables go in the mod's TOML as `[[install.choices]]` (see [MANIFEST.md](MANIFEST.md)). Explain any
  choice that isn't obvious in a comment.
- **Plain archives by hand:** the folder that maps onto `Data` becomes the mod folder. Note when you had to pick a
  subfolder (that becomes `data = "…"` in the TOML).
- **Root files:** put them in the mod's `Root/` folder. Never put a `Data` folder inside `Root/`: Root Builder
  ignores it without a word, and Sovngarde's installer refuses it.
- **Name the folder after the Nexus mod name.** It becomes the manifest's `name`. It must be unique in the list and
  valid as a Windows folder name.
- **MO2 notes:** write "Curation trial for list <version>", the file id, and the installer choices.
- **Requirements first:** install each requirement the research named, the same way.

## 5. Place it

A mod's MO2 priority is its position in `modlist.toml`'s `mods = [...]`. The first mod is lowest; a later mod wins
file conflicts. Place the trial mod in the lab where it will sit in that list, with MO2 closed:

```powershell
sovngarde curate place "Lux" --section Lighting        # the end of the section: its highest priority
sovngarde curate place "Lux Patch" --after "Lux"       # wins Lux's file conflicts
sovngarde curate place "Old Fix" --before "USSEP"      # loses to it
```

It prints the section and the mods next to it. MCP: `curate_place`. `curate install` puts every trial on top, so
place each one before the owner's test; `curate diff` later shows a mod the lab and the list place differently.

- **Fixed ends.** Foundations go first: SKSE plugins everything depends on (Address Library, BEES), engine fixes,
  the base bug-fix patch. Patches for several mods, and generated outputs, go last.
- **Conflict priority decides the middle.** A mod that must win goes after the mod it overrides.
- **A patch for one mod sits right after that mod.** A patch for several mods goes in the late patches block,
  after all its targets.
- **Check an author's order instructions against the files.** "Install after X and let it overwrite" is followed
  after you've checked which files actually overlap ([CONFLICTS.md](CONFLICTS.md)).
- **Sections.** Put a trial mod in the section it will have in the manifest's `[[section]]` blocks
  ([MANIFEST.md](MANIFEST.md)), in the lab too. A new section is a separator in the lab: a `<Name>_separator`
  folder in `MO2/mods` with a `meta.ini` (notes `Curation section`), written below its mods in `Curation`'s
  `modlist.txt` while MO2 is closed. Name sections by what they do (Foundation, Shaders, Landscape, Patches),
  without numbers, so a new one never forces a renumbering.

## 6. Plugins

- Enable the mod's plugins in the lab (`curate install` does). A plugin the installer didn't install stays out.
- Check each plugin's header. `curate install` prints it, and flags missing masters:
  - every master is in the list, or in the game;
  - the ESL flag (a light plugin doesn't use a full slot);
  - the form version: 44 is current. 43 is a reason to look closer, not an error;
  - a 1.71 header needs BEES, which the list has.
- Count plugins against the budget ([CONFLICTS.md](CONFLICTS.md), "Plugin budget").
- Sort in the review stage, with `curate sort` (it reads the list's LOOT rules too).

## 7. Settings

- **The mod's own INIs** (in its folder): read them. Note each setting the list should change, and why.
- **Game INI settings and mod INI values the list needs:** a list option (`[[option]]` in `modlist.toml`, "Options"
  in [../MODLIST.md](../MODLIST.md)) sets keys in a profile INI or in a mod's INI under Data, with a choice per
  graphics preset. A setting every player wants and can turn off can also be a tweak in Sovngarde's catalog
  (`crates/core/data/ini-tweaks.json`). Try the values in the lab's INIs first.
- **MCM settings:** note the defaults the list should change.
- The manifest can't ship whole config files of our own yet. Record those changes in the TOML comments and the
  changelog, so they're ready when it can ([MANIFEST.md](MANIFEST.md), "What the manifest can't say yet").

## 8. Leave it tidy

- No leftover staging folders, duplicate downloads, or archives that weren't used.
- Overwrite is empty.
- MO2 notes are filled in.
- Every choice is written down: file ids, installer options, folder names, position, settings.

Next: [CONFLICTS.md](CONFLICTS.md).
