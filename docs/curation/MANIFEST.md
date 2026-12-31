# Promoting to the manifest

How a reviewed and tested mod becomes part of the list, so the next install is one click. Part of the
[curation process](README.md). The manifest's format is in "Manifest format" in [../MODLIST.md](../MODLIST.md).

Only a mod that passed review and testing gets here. The manifest is the list's source of truth: what's in it is
what every player gets.

## 1. Write the mod's TOML

Create `modlist/mods/<id>.toml`.

- **The file name is the mod's id:** lowercase letters, digits and `-`, short and stable
  (`alternate-start-lal`). Changing it later reinstalls the mod.
- **`name`:** the Nexus mod name, which is also the MO2 folder name. Unique, and valid as a Windows folder name.
- **`why`:** one plain line on what it gives the player. The app may show it.
- **`[source]`:** the Nexus mod id and file id from the lab. A file hosted outside Nexus is `url = { link, version }`,
  and the list's own files are `bundled = "<folder>"` ("Our own files and links" below).
- **`[install]`:** how the archive becomes the mod folder, exactly as in the lab, with the `hide` patterns the lab
  used.
- **Comments** carry the review. They're free (TOML allows them) and the build ignores them.

```toml
name = "Example Mod"
why = "One line on what it gives the player."

[source]
# 1.2.3, the last file built for 1.5.97. Newer files need 1.6.1130+. Archived on Nexus: re-pin if it goes.
nexus = { mod = 12345, file = 67890 }

[install]
kind = "plain"
# data = "00 Core"     # only when the archive's Data folder isn't found by itself

# Requires: address-library (in the list).
# Conflicts (checked 2026-12-01, list 0.2.0): wins over X on 12 textures, on purpose. Loses nothing.
# Load order: after X (LOOT, no rule needed).
# Settings: none changed.
# Save safety: safe for an existing save.
```

A FOMOD mod has `kind = "fomod"` and the choices it was installed with in the lab (`curate install --choices`),
one table per group:

```toml
[install]
kind = "fomod"

# The 1.5.97 DLL: the Stock Game is 1.5.97.
[[install.choices]]
step = "Main"
group = "DLL"
select = ['SSE v1.5.97 ("Special Edition")']
```

### Our own files and links

- **The list's own files** (our patch plugin, MCM settings, a whole INI): put them in `modlist/files/<folder>/`, laid
  out like the mod folder, and write a mod file with `[source] bundled = "<folder>"` and no `[install]`. Build and test
  them in the lab with `curate install --bundled <folder>`. Note in the TOML what made them (an SSEEdit session, the
  MCM page) so the next curator can redo them. They're in git, so they need no backup.
- **A file outside Nexus:** `[source] url = { link = "https://...", version = "1.2" }`. Download it with `curate get
  --url <link>` after the owner's yes on its size, and install it with `curate install --url <link>`. `modlist build`
  hashes it from MO2's downloads: the manifest needs its BLAKE3.
- **Hidden files:** `hide = ["path/in/mod.dds", "folder/"]` under `[install]`, the same patterns as `curate install
  --hide`. Say in a comment why each one goes (the author's instructions, a conflict).
- **An optional mod:** list it like any other mod, and name it in the choice of an `[[option]]` that turns it on
  (`mods = ["<id>"]`, "Options" in [../MODLIST.md](../MODLIST.md)). Its other choices leave it off.

## 2. Place it in `modlist.toml`

- **`[[section]]`:** add the id to the `mods` of the section it had in the lab, at the position it had there. The
  sections in file order, then each section's mods, give the MO2 priority, lowest first.
- **A new section:** add a `[[section]]` block where it belongs in the order, with a `name` (MO2 shows it as a
  separator, so keep it short and folder-safe) and a one-line `blurb`. Add the blurb's Portuguese to
  `sectionBlurbsPt` in `src/lib/i18n.ts`.
- A list without sections may use a flat `mods = [...]` instead, but not both.
- **`plugins = [...]`:** once the mod's TOML and its place in a section exist, `sovngarde curate order --write`
  writes the lab's sorted order there (MCP `curate_order`). Read what it reports as new, moved or left out.
- **Requirements:** each one is in the list too, before it in the order when that matters.

- **Same file, other installer choices (or `data`, `hide`):** give the mod another `name` too, for example
  `CS Light (Lumina)`. The installer keeps a mod whose file and folder name haven't changed, so players who update
  would stay with the old choices. Use the same folder name in the lab.

## 3. Bump the version

- Until 1.0: raise the minor version (0.1.0 → 0.2.0) when mods are added, updated or removed. Raise the patch
  version (0.2.0 → 0.2.1) for fixes that change no mod (order, settings).
- The version number matters less than the changelog's save-safety line.
- **`saves_from`** in `modlist.toml`: the oldest list version whose saves still load on this one. Leave it as it
  is when the change is safe for existing saves; set it to the new version when a new game is needed. The app
  warns before an update that would break the player's saves. It must be a version no newer than `version`.
  `sovngarde test --world --load <save.ess>` loads a copy of an older save ([../WORLD_TEST.md](../WORLD_TEST.md)).

## 4. Build

```powershell
cargo run -p sovngarde-cli -- modlist build --hash
cargo run -p sovngarde-cli -- modlist build --check
cargo run -p sovngarde-cli -- modlist lint
cargo test --workspace
```

- `modlist build` asks Nexus about each pinned file and writes `manifest.json` with versions and sizes. Read its
  warnings: an ARCHIVED, OLD_VERSION or removed file is flagged.
- Nexus doesn't list a size for some files. The build then takes the size of the archive in MO2's downloads, or
  the size the previous manifest had for the same file. With neither, it stops and asks you to download the file
  first (`sovngarde curate get`).
- `--hash` pins each archive on this PC (the lab's, in MO2's downloads) with its BLAKE3, and runs each FOMOD mod's
  installer with its choices. It fails when they no longer fit.
- `--check` confirms `manifest.json` matches the TOML files (offline, for CI).
- `modlist lint` runs the list health checks ("List health review" in [TESTING.md](TESTING.md)). Fix its errors
  before the commit; read its warnings.
- A list with a link, our own files, hidden files or an optional mod is schema 2 and needs Sovngarde 0.1.4; a list
  with `[clean]` is schema 3 and needs 0.1.5; a list with `[pgpatcher]` is schema 4 and needs 0.1.6; an option
  that sets a JSON file or the shader preset needs 0.1.7; a list with `[lod]` is schema 5 and needs 0.1.8. Set
  `min_app_version` to at least that.
- The test suite checks the bundled manifest against its sources.
- The manifest is compiled into the app (`manifest::bundled()`), so the app must be rebuilt (or `pnpm tauri dev`
  restarted) before the change reaches the installer on this PC. Players get it once it's published: "Publish a
  list version" in [../RELEASING.md](../RELEASING.md), after the owner's yes.

## 5. Verify the one-click install

This is the step that proves the manifest reproduces the lab.

1. **Record the lab's files** before the installer touches them: `sovngarde curate diff --record` (MCP
   `curate_diff` with `record: true`). The installer replaces a mod folder of the same name, so this keeps the file
   list and sizes of every mod `Curation` enables, in `<workspace>\.sovngarde\lab-files.json`.
2. **Run the Mod list stage** in Sovngarde (the `modlist` step). It installs the new entries into `Default`.
   It downloads nothing the lab already has: an archive `curate get` put in MO2's downloads goes into the step's
   cache (`Downloads\Nexus\`, `Downloads\Url\`) as a hard link when its BLAKE3 is the manifest's (step 4's
   `--hash` recorded it). A mod without a `blake3`, or a lab copy that doesn't match it, is downloaded again.
3. **Compare: `sovngarde curate diff`.** It reads both profiles (MO2 may stay open) and reports:
   - mods only one profile enables, and mods in another place (MO2 priority, separators included);
   - plugins only one profile has active, and plugins in another place;
   - trial mods `Curation` still enables (the list doesn't install them);
   - each recorded mod's missing, extra and resized files (`meta.ini` aside: the installer writes its own; files
     `hide` leaves out don't count). A difference usually means an installer choice, a `data` path or a `hide`
     pattern doesn't match the lab.

   Sovngarde's own mods (the settings mods and the in-world test's) don't count. Fix every difference, then compare
   again until it says the lab and the installed list match.
4. **Make the distant world** of a list with `[lod]`: `sovngarde setup distant-world`, the step behind the Ready
   stage's button. The lab's own doesn't count: each profile has its own.
5. **Start the game once from Sovngarde's Play button** (on `Default`) and reach the main menu. The owner does
   this, unless they ask the curator to.

`curate diff` also helps before a release: with nothing new, the lab must match the installed list.

## 6. Write the changelog

Add the version at the top of `modlist/CHANGELOG.md`. Each version says whether it's safe for an existing save.
Mark each change **Added**, **Updated**, **Moved**, **Removed**, **Fixed** or **Changed** (settings), and give the
review's results under it:

```markdown
## 0.2.0 (2026-12-01): new game required

- **Added:** Example Mod 1.2.3 ([Nexus 12345](https://www.nexusmods.com/skyrimspecialedition/mods/12345), file
  67890), after X. Why: <one line>.
  - **Files:** the last file for 1.5.97; newer ones need 1.6.1130+.
  - **Installer:** plain archive.
  - **Conflicts:** wins over X on 12 textures, on purpose. No record conflicts.
  - **Load order:** LOOT put `Example.esp` after `X.esp` and moved nothing else.
  - **Tested:** new character, Riverwood and the Bannered Mare, save and reload; `skse64.log` clean.
  - **Not tested:** <what wasn't>.
- **Plugins:** <n> full and <n> light in all, base game and Creation Club included.
```

## 7. Commit

One commit per list version, for example: `Modlist 0.2.0: add Example Mod`. The commit holds the TOML files,
`manifest.json`, the changelog, and any decision record or research note the change produced. Follow the
repository's rules for pushing.

## 8. Tidy up

- Delete the lab folders of rejected mods, and unused downloads.
- Delete lab saves you no longer need.
- Refresh `Curation` from `Default` before the next task ([README.md](README.md), "The lab").

## 9. Release

A committed list version reaches players through a `list-v*` tag: the **List release** workflow signs
`manifest.json` and publishes it, and the app offers it as an update ([../RELEASING.md](../RELEASING.md), "Publish
a list version"). **Every tag needs the owner's yes,** asked for that version. Publish first any app release the list
needs (`min_app_version`).

Still planned: the list's own repository, and a `beta` and a `stable` channel, where a version goes to `stable`
after the owner has played it on `beta` (see "Assessment" in [../MODLIST.md](../MODLIST.md)).

## What the manifest can't say yet

Some review results need manifest features that aren't built. Meanwhile, write them down where the next curator
will find them.

INI values a mod needs are built: a list option (`[[option]]` in `modlist.toml`, "Options" in
[../MODLIST.md](../MODLIST.md)) sets keys in a profile INI or in a mod's INI under Data, with a choice per graphics
preset. A tweak in `crates/core/data/ini-tweaks.json` still suits a setting every player wants and can turn off.

Hiding files, our own files, links and optional mods are built too (section 1, "Our own files and links").

| Need | Planned feature | Meanwhile |
|---|---|---|
| SFW and NSFW variants | `when = { nsfw = … }` | No adult-only mods. Record both file ids. |
