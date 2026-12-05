# Pitfalls

Traps that cost time before. Most come from the owner's first list; the rest are specific to Sovngarde. Part of
the [curation process](README.md).

## Sovngarde

- **The `modlist` step owns the `Default` profile.** It puts the list's mods on top in manifest order and rewrites
  the load order. Changes made by hand in `Default` don't survive the next run. Curate in `Curation`.
- **Play always starts `Default`;** "Play release candidate" starts `Curation`. MO2 started by hand opens the
  profile it used last.
- **The installer replaces a mod folder of the same name.** Take a file list of a lab folder before the one-click
  verification ([MANIFEST.md](MANIFEST.md), "Verify the one-click install").
- **The installer only removes mods it installed** (the ones in `.sovngarde/modlist.lock.json`). A rejected trial
  mod's folder stays in `MO2/mods/` until you delete it.
- **The manifest is compiled into the app.** After `modlist build`, rebuild or restart the app before testing the
  install.
- **FOMOD option names are part of the pin.** If an author renames a step, group or option in a new file, the
  choices no longer fit: `modlist build --hash` and the installer both stop, with every problem listed. Re-read the
  installer with `curate fomod` and record the choices again.
- **FOMOD conditions see the list, not the lab.** A `fileDependency` on a plugin counts the list's load order (the
  base game, every Creation Club plugin, the list's plugins). In the lab it counts `Curation`'s. A patch option that
  shows in the lab only because a trial mod is enabled won't show for players until that mod is in the list.
- **ARCHIVED files can disappear.** The build warns. Re-pin before the author removes the file.
- **Root files go in `Root/`, and never `Root/Data`.** Root Builder skips `Data` inside `Root/` without a word.
- **The Stock Game is not the Steam game.** It lives at `<workspace>\Stock Game`, and it's 1.5.97, with the 1.5.97
  master files.
- **1.5.97's `Skyrim.ccc` lists 58 Creation Club files,** not the 17 added later (Fishing, Goldbrand,
  `_ResourcePack.esl`, …), so the game doesn't load those by itself. The `modlist` step and `curate sort` enable
  them in every profile, by name, right after the ones the game loads (`modlist::creation_club_extras`). The lab
  doesn't take LOOT's order for them, so it loads what players get. Never disable them: the list keeps all
  Anniversary content.
- **`curate install`, `curate place` and `curate sort` refuse while MO2 runs.** MO2 would overwrite their profile
  changes when it exits.
- **LOOT can't see Root Builder's files in the lab.** A LOOT message about SKSE or a preloader missing may be
  wrong: `curate sort` marks it "Unsure" and names the mod whose `Root/` folder has the file.
- **Record the lab's files before the Mod list stage** (`curate diff --record`). The installer replaces the mod
  folders of the same name, and the lab's files are gone after that.
- **SSEEdit's Data folder is made of hard links** to the mods' own files (`<workspace>\.sovngarde\sseedit\Data`).
  Saving a plugin in `curate sseedit --open` changes the mod's file. Look, don't save.
- **`curate records` and `--open` refuse while SSEEdit runs:** it holds the view's files open. Close it first.
- **An empty `curate records` report is a result, not a failure.** It means no record the plugin takes part in
  loses a change. If SSEEdit didn't load a checked plugin, the command fails and says so.
- **Community Shaders fills Overwrite** with its shader cache (`ShaderCache\`, thousands of files) after the
  first game start. It's a rebuildable cache, not a mod's file. Ask the owner before deleting it.

## MO2

- **MO2 rewrites the profile when it exits.** `modlist.txt`, `plugins.txt` and `loadorder.txt` get overwritten.
  Close MO2 before editing them.
- **`modlist.txt` is upside down:** the first line is the highest priority, the one that wins.
- **Tools write into Overwrite.** SSEEdit, LOOT and many SKSE plugins write settings, caches and logs there.
  Move or delete them; Overwrite stays empty.
- **Reinstalling a mod with "Replace" deletes files the mod created** inside its folder, such as INIs a plugin
  generated on first run. Back them up first, or use "Merge".
- **Some archives unpack read-only folders,** which then refuse to be deleted. Clear the read-only attribute.

## Tools

- **Tools find the Steam game through the registry,** not the Stock Game. Point each one at the Stock Game: start
  them through MO2. `curate records` and `curate sseedit --open` give SSEEdit its own Data folder, plugin list and
  INI, so they never read the Steam game.
- **SSEEdit's command line is its own.** `-I:` takes the INI file, not its folder; a fatal error (a wrong path)
  leaves its window open and waiting. A script (`.pas`) puts it in script mode, which ignores `-autoload` and
  `-autoexit`: `curate records` presses OK in the plugin dialog and closes the window itself. In a script, xEdit's
  built-in functions win over yours of the same name (`Check` is one): prefix your own names.
- **LOOT's masterlist update can time out** and leave an old or empty masterlist. Check the masterlist date
  before trusting a sort.
- **LOOT can satisfy a rule by moving the wrong plugin.** Recheck the overlaps after every sort.
- **LOOT's warnings about Creation Club plugins** may describe a different version of the file. Check them in
  SSEEdit against your own masters.
- **Creation Club plugins show up in many record pairs.** They touch the same worldspace, cell and navmesh records
  as most mods. One to six records per pair is usually that, not a real clash; `curate records` says whether
  anything is lost.
- **`curate` flags are word matches.** A mod's own version can look like a game version, and an author can write
  "1.6" meaning something else. Read the words a flag quotes before you act on it. No flag doesn't mean safe.
- **Nexus's content index isn't the archive.** `curate preview` can be missing for a file, or list paths in
  lowercase. Check the downloaded archive in the lab.
- **Nexus's requirement list can be incomplete.** Authors also write requirements in the description only.
- **MO2 keeps its own `.meta` next to each download.** `curate get` writes one only when there is none, so MO2's
  "installed" marks survive a second run.
- **The `md5=` in a Nexus download link is not the file's MD5.** Compare against the MD5 Nexus publishes for the
  file.

## Files we make ourselves

These matter once the list ships its own files:

- **Game INIs use Windows line endings (CRLF).** Write them that way.
- **Texconv and alpha:** a texture whose alpha is 0 everywhere can get black mipmaps, which show as black at a
  distance. Check every mip of a generated texture.
- **Converted or patched third-party files** need the author's permission before they ship.
