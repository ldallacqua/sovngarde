# Curated modlist — vision and plan

> Status: **in progress.** Captured on 2026-11-29. The list (`modlist/`, 0.3.0 on 2026-12-04: 30 mods with
> Community Shaders) and the `modlist` step install on the owner's game.
> This changes the product direction: Sovngarde becomes a curated modlist installer, not only a setup tool.
> How a mod gets into the list (research, lab install, conflict review, test, manifest):
> [curation/README.md](curation/README.md).

## Vision

- **Sovngarde is a curated modlist**, like Nolvus: our own app installs a predetermined list of mods.
- **Nothing happens outside Sovngarde.** The Play button lives in Sovngarde; the user never opens MO2 to press
  Play. MO2 can still be opened on request.
- **The list updates dynamically.** When we change the mod list or FOMOD choices, the app detects it and shows
  an **Update** button.
- **Self-updating installer.** The app ships as an installer published on GitHub Releases and checks for new
  versions every time it starts.
- **The manifest lives on GitHub.** Mods, FOMOD choices, download sources and our own config files are described
  in a manifest the app reads to know what to do.
- **Goal:** people should not have to install a million things to make Skyrim great. Sovngarde does it for them.

## Decisions (2026-11-29)

- **Nexus Premium only for v1.** Downloads are fully automatic. The click-through flow for free accounts comes
  later.
- **The MO2 window may show while the game runs.** Hidden is nicer, but visible is acceptable; MO2 has to run
  underneath anyway.
- **Anniversary Edition only, with all of its content.** The Anniversary Upgrade is required. Every Creation Club
  file stays in the game copy, and Sovngarde installs **Backported Extended ESL Support (BEES)** so that content
  loads on 1.5.97. Special Edition without the upgrade is not supported for now.
- **The app repository is public.** Releases and the updater's `latest.json` come from its GitHub Releases.
- **No Steam sign-in by default.** The 1.5.97 depots download through the Steam client's console, which is
  already signed in (see `downgrade` in [PIPELINE.md](PIPELINE.md)); DepotDownloader with a QR sign-in stays as
  the fallback.
- **Manifest format:** TOML files in the modlist repo, published as one signed JSON file (see "Manifest
  format" below).
- **Game options before the mod list; an NSFW switch picks adult variants.** The Game options stage comes
  before the mod list, because what the list installs depends on the player's choices. Its adult-content
  switch (`allowAdultContent`) decides whether the list installs adult mods, basically CBBE versus CBBE
  NeverNude. Not wired yet: the manifest needs mods that apply only for a choice (planned below), and the
  starter list has no adult variants.

## Assessment: is a GitHub-hosted manifest a good idea?

Yes — it is how Wabbajack-style tools work, it is free and versioned, and pull requests give us review of list
changes. It needs five guard rails:

1. **A separate, public modlist repository** (for example `sovngarde-modlist`). The app repo is public too,
   but a separate repo lets the list change, be reviewed and be released without an app release.
2. **Clients read tagged releases, never `main`.** A bad push must not break every install. Two channels:
   `stable` and `beta`.
3. **The manifest is signed** (ed25519 / minisign) and the app refuses unsigned or tampered manifests. The
   manifest decides what gets downloaded and where files are written, so treat it like code.
4. **Reference, never redistribute.** The manifest stores Nexus mod id + file id + size + hash; each user
   downloads mod files from Nexus with their own account. Only files we author (INIs, configs, our own patches)
   live in the modlist repo. Generated or modified third-party files need the author's permission.
5. **A `schema` version field**, so an old app can say "update Sovngarde first" instead of misreading a newer
   manifest.

## Anniversary-only: what changes in the app

**Done (2026-11-29):**

- The `keep_creation_club` setting is gone, with its toggles (DLC stage and Settings), its `keep-creation-club`
  key (CLI `config set`, MCP `update_setting`) and its line in `AI_CONTEXT.md`. Old `settings.json` files that
  still carry `keepCreationClub` load fine; the field is ignored.
- `copy::audit` no longer quarantines `cc*` files or `_ResourcePack.*`. (Later: `QuarantineReason::NewerGame`
  marks Skyrim 1.6 files such as `MarketplaceTextures.bsa`.)
  The seal step moves Anniversary files that older versions quarantined back into the Stock Game.
- `detect` warns and `stock-copy` fails without Anniversary content (`Edition::AnniversaryEdition`: more than
  the 4 CC plugins every Special Edition has); the message is `ANNIVERSARY_REQUIRED` in `constants.rs`.
- The DLC stage (step 3) is required: without Anniversary content it blocks, with the Anniversary Upgrade store
  page (app 1746860), "launch once from Steam" and "check again" (it also re-checks every 4 s).
  `?edition=special` in the browser preview simulates a Special Edition without the upgrade.

**Still to do:**

- Install BEES from Nexus (Premium download) — the first real use of the downloader below. Check its
  requirements (for example Address Library for SKSE Plugins).
- **Master files:** checked on a real install on 2026-12-02. The depot downgrade writes the 1.5.97 masters
  (`Skyrim.esm`, `Update.esm`, the DLC masters), not the 1.6 ones some community guides ("Best of Both Worlds")
  keep. The list's mods target those masters ([decision 0001](../modlist/decisions/0001-ussep-version.md)).
  Six creations use 28 records that only the 1.6 `Update.esm` has. A list with `[lod]` gets them from the player's
  Steam copy ("The distant world", below).

## Constraints to design around

- **Nexus downloads are only fully automatic for Premium accounts** (v1 decision). Free users would have to click
  "Mod Manager Download" on the website for every file (the `nxm://` link carries the `key` / `expires` the API
  needs); Nolvus and Wabbajack use an embedded browser for that.
- **Nexus app registration.** A publicly distributed app should sign users in through Nexus SSO / OAuth with a
  registered application instead of asking for a personal API key (today's flow, see `crates/core/src/nexus.rs`).
  Check Nexus's current API policy before the first public release.
- **Files disappear from Nexus** when authors replace or hide them. The installer must report "file unavailable"
  clearly, and list updates must re-pin those mods.
- **MO2 must run underneath.** Its virtual file system only exists while MO2 runs, and Root Builder only
  deploys root files (SKSE's loader) when a program starts through MO2. `launch::play` already starts the game
  through MO2 (`moshortcut://:SKSE`); check on a real install whether the MO2 window shows, and keep
  "Open MO2" as an advanced action.
- **Root files go through Root Builder (decided 2026-11-29).** Files that must sit next to `SkyrimSE.exe`
  (SKSE's loader, ENB, engine-fix preloaders) live in an MO2 mod's `Root/` folder. Root Builder 5.1.1, installed
  by the `mod-organizer` step, copies them into the Stock Game when the game starts through MO2 and removes them
  when it closes, so the Stock Game is vanilla between play sessions and nothing is ever written into it by
  hand. Copy mode, not link mode: it works for every file type. To verify on a real install: the build and the
  clear around a play session, and a crash or a killed MO2 (Root Builder clears on the next start).
- **Archive formats:** mods ship as `.zip`, `.7z` and `.rar`. `archive.rs` extracts `.7z` and `.zip` itself, and
  RAR with Windows' own `tar.exe` (libarchive, in Windows since 10 1803; decided 2026-12-04). No RAR crate has a
  license that fits this MIT project: `unrar`'s forbids making RAR tools, and bundling `7z.exe` adds a binary.
- **Windows code signing:** the Tauri updater's signing key is free, but an unsigned installer triggers
  SmartScreen warnings. An Authenticode certificate is a separate, paid decision.
- **Engine choice:** our own installer (full control, Nolvus-like UX, all in Rust) versus driving
  `wabbajack-cli` (proven downloads, hashing and binary patches, but a separate .NET tool and a less
  integrated experience). The vision above points to our own installer.

## Manifest format (decided 2026-11-29)

**Written as TOML, one file per mod; published as one signed JSON file.** Same idea as packwiz (Minecraft
modpacks), which works well at this scale.

**In the modlist repo (what people edit and review):**

```
modlist.toml          list name, version, channel, game, minAppVersion, sections and mod order (= MO2 priority), load order
mods/<slug>.toml      one file per mod: source, install method, FOMOD choices, why it is in the list
files/<folder>/       the list's own files (patches, MCM settings, whole INIs): one folder per bundled mod
```

```toml
# mods/example-mod.toml (example values)
name = "Example Mod"
why = "One line on why it is in the list."

[source]
nexus = { mod = 12345, file = 67890 }

[install]
kind = "fomod"   # "plain" | "fomod"

[[install.choices]]
step = "Main"
group = "Resolution"
select = ["2K"]
```

A mod's MO2 priority is its position in `modlist.toml` (first = lowest, a later mod wins conflicts), so
reordering is a one-line diff and no two mods can share a priority. Versions, sizes and hashes never go in the
TOML: the build command writes them into the JSON.

The mods are grouped in sections, which become MO2 separators:

```toml
[[section]]
name = "Foundation"   # the separator's name in MO2
blurb = "The address library and the Anniversary backports that other mods build on."
mods = ["address-library", "bees", "bees-scripts"]

[[section]]
name = "Fixes"
mods = ["unofficial-patch"]
```

- The sections in file order, then each section's mods, give the priority. `manifest.json` keeps the flat `mods`
  list in that order, plus `sections`.
- The `modlist` step writes a separator (`mods/<name>_separator`, marked as ours in its `meta.ini`) under each
  section's mods. SKSE64 goes in the first section. It removes the separators it made that the list no longer has,
  and leaves the player's own alone.
- The Mods view, `sovngarde mods` and the AI context group mods by these separators.

**What the app downloads (one file per release):** `manifest.json`, written by a `sovngarde modlist build`
command from the TOML files. The command checks every mod against Nexus, fills in versions and sizes, sorts keys
into one canonical form and signs the result (`manifest.json.minisig`). The list's own files ship inside it
(`files[]`, see "Other sources" below), so the signature covers them and the list compiled into the app carries
them. A `files.zip` release asset was the first plan; it would have needed a second download and its own check.

**Built so far:** `modlist build` (and `--check`, which fails when `manifest.json` is stale), `--hash` (below)
and the schema version check. The app compiles in the list it was built with (`manifest::bundled()`), and since
2026-12-04 it also reads newer published lists, signed with the release key (see "List updates"). `blake3` is
optional: when it is missing, the installer checks the size and records the hash it computed in the lockfile. A
published list has one for every mod.

**Why this split:**

- **TOML for writing:** it takes comments (why a mod is there, why this FOMOD choice) and has no indentation
  traps, unlike YAML. One file per mod means small, readable diffs in pull requests. Rust reads it with the
  `toml` crate, and editors validate it with the same JSON Schema (Taplo / Even Better TOML).
- **JSON for shipping:** one file to download, check and sign, in one canonical form; `serde_json` parses it
  fast; any tool or AI can read it.
- **One schema, no drift:** the Rust types in `crates/core/src/manifest.rs` are the source of truth;
  `schemars` generates `manifest.schema.json` from them for the build command, editors and CI.
- **Size is not a problem:** the manifest only *references* mods (Nexus ids + size + hash), never contains
  them; roughly 1 KB per mod, so a 1,000-mod list is about 1 MB (much less gzipped). The mod files come from
  Nexus with each user's account.

Fields of the published JSON:

- `schema`, `version`, `channel`, `game` (`skyrimse`, `1.5.97`, `edition: anniversary`), `minAppVersion`
- `savesFrom` (optional): the oldest list version whose saves still load on this one. The app warns before an
  update that would break the player's saves.
- `mods[]`, in priority order: `id`, `name`, `why`, `source` (`nexus { modId, fileId }`, `url { link, version }`
  or `bundled "<folder>"`), `install` (`plain { data?, gameRoot?, hide? }` or `fomod { choices, hide? }`),
  `version`, `size`, `blake3?`
- `plugins[]`: load order of the list's own plugins, all enabled
- `options[]`: the list's settings ("Options" below)
- `files[]`: the list's own files, sorted by `path` (`<folder>/<path in the mod>`), each with `size`, `blake3` and
  `data` (base64)
- `clean` (optional): Bethesda's plugins to clean, `{ sseedit, plugins: [{ plugin, before, after }] }`
  ("Cleaning" below)
- Planned: mods that apply only for a player choice (for example `when = { nsfw = true }` for CBBE, `false` for
  NeverNude), and `ini` (tweak ids)

**Schema 2.** A list with a link, the list's own files, hidden files or optional mods is `schema` 2 and needs
Sovngarde 0.1.4 (`minAppVersion`). `modlist build` writes schema 1 for a list that uses none of them, so older
apps keep reading it.

**Schema 3.** A list with `clean` is `schema` 3 and needs Sovngarde 0.1.5.

**Schema 4.** A list with `pgpatcher` is `schema` 4 and needs Sovngarde 0.1.6.

**Schema 5.** A list with `lod` is `schema` 5 and needs Sovngarde 0.1.8.

A `plain` install copies the archive's data folder into `MO2/mods/<name>/`. Two optional fields:

- `data`: the folder inside the archive that maps onto `Data`, when the automatic detection is not enough. The
  detection looks for plugins and archives (`.esp`, `.esm`, `.esl`, `.bsa`), the game's folders (`meshes`,
  `textures`, `SKSE` and the like), and the INIs that SKSE frameworks read from the top of `Data`
  (`*_SWAP.ini` for Base Object Swapper, `*_DISTR.ini`, `*_KID.ini`). A wrapper folder around them is skipped.
- `game_root` (`gameRoot` in the JSON): a folder whose content goes next to `SkyrimSE.exe`. It is copied into
  the mod's `Root/` folder for Root Builder; `"."` means the archive's top level. Without `data`, the mod has
  only root files.

A plain install leaves out the files that only serve other mod managers' installers: a top-level `fomod/` folder
and Vortex's `vortex_override_instructions.json`.

An archive already arranged for Root Builder (a `Root/` folder beside the data files) needs neither. A mod whose
`Root/` holds `Data` (or another of Root Builder's exclusions) fails to install, because Root Builder would
ignore it silently.

A `fomod` install runs the archive's FOMOD installer (`fomod/ModuleConfig.xml`, schema 5.0) with recorded
choices, instead of its dialog (`crates/core/src/fomod.rs`, built 2026-12-04):

- Each `[[install.choices]]` names a `step`, a `group` and the options to `select`, exactly as the installer shows
  them. `select = []` picks nothing, in a group that allows it.
- Every shown group that offers a real choice needs one. Nothing comes from the installer's defaults, not even a
  "Recommended" option, so a group added in a new file stops the install instead of choosing for us. A group with
  no real choice needs none: "select all", only required options, or one usable option where one is needed.
  Required options are always selected.
- Selected options set flags. As in MO2, a step sees the flags of the steps before it: they decide whether it
  shows and its options' types. A choice for a step that doesn't show is an error. The conditional files see every
  flag.
- Files go in by priority, lowest first, so a higher priority wins; within a priority, in the installer's order
  (required files, the steps' options, then the conditional files).
- Conditions on plugins (`fileDependency`) are checked against the list's load order: the base game, every
  Creation Club plugin, and the list's own plugins, all active. Other files are looked up in the Stock Game's Data
  and the mods below this one. So every player gets the same files. The game version is the list's (1.5.97) and
  SKSE's is 2.0.20.
- Paths with `..` or a drive letter are refused, and the installer's own `fomod` folder never goes into the mod.
- Steps, groups and options are sorted by name unless the installer says `order="Explicit"`, as the schema says.

FOMOD names are part of the pin. A new file version is a new pin: `modlist build --hash` runs each FOMOD mod's
installer with its choices and fails when they no longer fit, and the installer stops with every problem listed.

`modlist build --hash` also pins archive checksums: for each mod whose archive is on this PC (the installer's
cache, or MO2's downloads through `curate get`) with the size the list has, it records the BLAKE3. An archive that
doesn't match a BLAKE3 the list already has fails the build.

The `modlist` step reuses those lab archives (built 2026-12-09). Before it downloads a mod, it looks in MO2's
downloads for the lab's copy, the way `modlist build --hash` finds it: a Nexus file by its `.meta`, a link's file by
its name. A copy with the list's size and BLAKE3 goes into the installer's cache as a hard link, or as a copy when
the two folders are on different drives. So a curator's one-click check downloads only what the lab doesn't have.
The lab's file is never moved or deleted. A copy that doesn't match, or a mod with no BLAKE3 in the list, is
downloaded as before. Players have no lab, so their install doesn't change.

The download size the app shows (the Mod list stage, a list update, the step's first line) leaves out what the
step won't download: archives already in its cache, and lab copies with the list's size when the list has their
BLAKE3. It compares sizes only, because the app reads it on every refresh; the step checks the BLAKE3.

Install state is recorded locally in `<workspace>/.sovngarde/modlist.lock.json`, so an update is a diff between
the lockfile and the new manifest: added, removed and changed mods. The `modlist` step already works this way:
it removes mods that left the list, keeps unchanged ones and reinstalls changed ones.

### Other sources (built 2026-12-05)

A mod comes from Nexus, from a link, or from the list itself:

```toml
[source]
nexus = { mod = 12345, file = 67890 }
# or: a file hosted outside Nexus. The version is the curator's: links have none.
url = { link = "https://example.com/files/Tool-1.2.zip", version = "1.2" }
# or: the list's own files, from files/<folder>/ next to modlist.toml
bundled = "sovngarde-lighting-patch"
```

- **`url`:** https only, no spaces, and its last path segment is a safe file name. Its `blake3` is required: a
  link can change under the list. `curate get --url <link>` downloads it for the lab, and `modlist build` hashes
  it from MO2's downloads. The installer downloads it once into `Downloads/Url/` and checks size and BLAKE3.
- **`bundled`:** the files of `files/<folder>/` as they are, laid out like a mod folder (`Root/` for files next to
  `SkyrimSE.exe`). Its `[install]` stays the default. The build puts the files in the manifest, at most 8 MiB in
  all, and sets the mod's `size` and `blake3` from them. Its `version` is the list version that last changed them.
  A file in `files/` that no bundled mod installs fails the build. Players download nothing for it.

### Hidden files (built 2026-12-05)

`hide` leaves some of a mod's files out, when the author says to delete one or a file breaks something on 1.5.97:

```toml
[install]
kind = "plain"
hide = ["textures/effects/fxfluidstreams.dds", "docs/", "meshes/**/*.bak"]
```

- Paths in the mod folder, with `/`, matched without case. `*` stands for any part of one name, `**` for any part
  of a path, folders included, and a trailing `/` hides a whole folder.
- Every pattern must hide a file. One that hides nothing means the archive changed: the install fails and says so.
- Players' installs leave the files out. The lab renames them to `<name>.mohidden`, as MO2 hides a file, so
  `curate conflicts` and `curate diff` skip them too.

### Cleaning (built 2026-12-05)

`[clean]` in `modlist.toml` names Bethesda's dirty plugins, cleaned on the player's PC
([decision 0002](../modlist/decisions/0002-clean-official-plugins.md)):

```toml
[clean]
sseedit = "4.1.5f"
plugins = [
  { plugin = "Update.esm", before = "<BLAKE3 of the Stock Game's file>", after = "<BLAKE3 of the cleaned copy>" },
]
```

- Only Bethesda's plugins: the base game's and the Creation Club's. A mod's plugin is a separate decision.
- **The curator** runs `curate clean --write` (curation/CONFLICTS.md, "Cleaning"). It cleans in the lab and writes
  the table. A plugin SSEEdit leaves as it was is left out.
- **The `modlist` step,** before the mods: it downloads the pinned SSEEdit into `Tools\SSEEdit` (xEdit's GitHub
  release, 31 MB, size and BLAKE3 checked) if it isn't there. It copies the Stock Game's plugins into
  `.sovngarde\clean\Data`, hard-links its BSAs, and runs SSEEdit's Quick Auto Clean on each plugin, in load order,
  minimized, nothing to click. A copy counts only when its BLAKE3 is `after`. The copies go into the mod
  "Sovngarde Clean Masters", at the lowest priority, so every list mod loads over it. The Stock Game is only read.
  6 to 8 minutes for the four masters and the Creation Club plugins.
- It is skipped when the mod already holds the copies (`.sovngarde\clean.json`). A list without `[clean]` takes
  the mod away. The list counts as installed only when the cleaning is the list's, so a deleted copy comes back at
  the next setup.
- A plugin whose Stock Game file isn't `before` (Bethesda updated it), or whose result isn't `after`, stays as it
  is, with a warning. Cleaning never stops the install: the game runs with dirty plugins, as it did before. A
  plugin left that way isn't tried again until the list changes.
- The hashes hold for one SSEEdit build. An app that pins another SSEEdit leaves the plugins as they are, and
  `modlist lint` fails until the curator cleans again with that build.
- **What the player sees:** a "Clean the game's plugins" row in the Mod list stage, after SKSE. While it runs, the
  plugin it is on and how many are done; then how many were cleaned and which were left as they are, and why.
  Opened, it lists every plugin with what SSEEdit removed or restored, and the deleted navmeshes it leaves. It reads
  `.sovngarde\clean-report.json`, which the step writes after each plugin; `clean::view` gives `ModlistStatus.clean`.
  The list update cards say when an update brings a cleaning not yet run (`ListUpdate.cleanPlugins`).

### PGPatcher (built 2026-12-07)

`[pgpatcher]` in `modlist.toml` runs PGPatcher on the player's PC after the mods
([decision 0003](../modlist/decisions/0003-pgpatcher-on-the-players-pc.md)):

```toml
[pgpatcher]
version = "2.5.0"
patchers = ["truepbr", "parallax", "complex-material", "parallax-to-cm", "fix-sss", "hair-flow-map"]
```

- `version` is the PGPatcher the lab ran. `modlist lint` fails when it isn't the one this app pins
  (`PGPATCHER_VERSION`), and warns when the lab's output (`curate pgpatcher`) isn't current with these patchers.
- **The `modlist` step,** last, after the mods, the load order and the list settings: when `Default`'s output
  isn't current (`pgpatcher::is_current`), it downloads the pinned PGPatcher into `Tools\PGPatcher` (GitHub release,
  size and BLAKE3 checked) if needed and runs it through MO2 into the mod "Sovngarde PGPatcher", nothing to click.
  The output goes on top, `PGPatcher.esp` after the other masters and its other plugins last. When the mods are all in and only the output is out of date, the step
  runs PGPatcher alone. When it is current, the step only puts it back on top. A list without `[pgpatcher]` turns the
  output off (`pgpatcher::retire`).
- The list counts as up to date only when the output is current (`ModlistStatus.upToDate`). The Mod list stage
  counts as done once a run finished (`StatusReport.pgpatcher` isn't `missing`).
- **What the player sees:** a "Patch meshes for the PBR textures" row in the Mod list stage, after the mods. While
  it runs, the phase, PGPatcher's own count and the time so far, from `.sovngarde\pgpatcher\Default.live.json`
  (`pgpatcher::view` gives `ModlistStatus.pgpatcher`); then the files it patched and its warnings. Amber "Out of
  date" with "Run PGPatcher again" after a change in MO2; ember "Stopped" with the phase and "Open PGPatcher's log"
  when a run stopped. The Ready screen shows an amber card for both.

### The distant world (built 2026-12-22; first in list 0.7.0)

`[lod]` in `modlist.toml` makes the grass cache and the distant world on the player's PC
([decision 0004](../modlist/decisions/0004-generate-lod-on-the-players-pc.md)). The list pins the programs, not the
app: DynDOLOD is an alpha that changes often, and a new version needs only a list update.

```toml
[lod]
ground_only = "terrain-tamriel-extend"   # a mod of the list, on only while the ground is made

[[lod.tool]]                             # one each: faster-ngio, xlodgen, dyndolod
program = "dyndolod"
version = "222.1"
source = { nexus = { mod = 68518, file = 845098 } }
size = 36648815
blake3 = "…"
```

- **The `distant-world` step** runs last, after the Ready checks ([PIPELINE.md](PIPELINE.md)). The detail follows the
  graphics preset: Low, Medium, and High for the rest.
- **Records of a newer `Update.esm`** (`update_records.rs`): six Creation Club plugins use 28 records that version
  1.5.97 lacks, and DynDOLOD refuses to start without them. The step copies them, with the models and textures of The
  Cause's Ayleid ruins, from the player's Steam copy (only read) into the mod "Sovngarde Update Records", just above
  the cleaned plugins. A Steam copy older than 1.6 is only a warning. The mod also has copies of three creations'
  plugins (Farming, Fishing and Goldbrand) without a door's link and six deletions that name objects only the newer
  masters have. DynDOLOD stops at those too, and in the game they never did anything.
- **What the player sees:** a "distant world" card on the Ready screen, once the list and PGPatcher are up to date:
  make it, its parts with their progress, what stopped it, or that it no longer matches the mods. When saves would
  change, the button waits for the player's yes. `lod::world::view` gives `StatusReport.distantWorld`.
- **What makes it out of date** (`lod/reads.rs`): a change in what the programs read, or in the graphics preset's detail.
  - A mod counts when it has a model, texture or setting that can show far away, loose or in a BSA. Armor, weapons,
    people, sky, menus, sounds, scripts and SKSE plugins don't.
  - A plugin counts when it has any record type that can stand in the landscape. Weather, quests, items and interiors
    don't. In doubt, it counts.
  - It is also out of date when a master of DynDOLOD's plugins is no longer active.
  - A mod left out can be added, updated or removed freely. PGPatcher may run again for it: DynDOLOD's plugins don't
    use PGPatcher's, so the distant world stays good.
  - Files changed by hand inside a mod aren't seen. To make everything again, delete the "Sovngarde …" output mods in MO2.

### List updates (built 2026-12-04)

The list ships without an app release, as Nolvus does (`crates/core/src/listfeed.rs`):

- A `list-v*` tag signs `modlist/manifest.json` with the release key and publishes it on the `modlist` release
  ("Publish a list version" in [RELEASING.md](RELEASING.md)).
- The app downloads it at start and every 6 hours, checks the signature and the version it names, and keeps it in
  `%APPDATA%\Sovngarde\list\`. The CLI does the same with `sovngarde modlist fetch`.
- **The list the app offers** (`listfeed::current`) is the newest of the compiled-in list and a verified download
  for the same game. A download whose `minAppVersion` or `schema` is newer than the app is only read for its
  version: the Ready screen says a Sovngarde update comes first.
- **An installed list that is older is not broken.** The lockfile says which version is installed and whether an
  install was interrupted (`updatingTo`). A whole, older list still plays. The Ready screen shows the update: what
  it adds, updates and removes, the download size, a link to the version's notes, and whether saves keep working
  (`savesFrom`). The Mod list stage runs it ("Update to vX"). An interrupted update blocks Play until it finishes.
- The `modlist` step never installs a list older than the installed one.

### Options (built 2026-12-04)

An option is a setting the list makes, such as the number of trees that move in the wind
(`crates/core/src/listoptions.rs`). It sits in `modlist.toml` as `[[option]]` and goes into the manifest as
`options`. Lists with options need Sovngarde 0.1.3.

```toml
[[option]]
id = "swaying-trees"             # kebab-case, unique; the player's choice is saved under it
name = "Trees in the wind"       # shown in the Game tab (the app has a Portuguese name for the list's own ids)
why = "How many nearby trees move in the wind. More trees cost some frame rate."
default = "many"                 # Auto's choice
presets = { Low = "game" }       # Auto's choice for a graphics preset, when it differs (Low, Medium, High, Ultra)

[[option.choice]]
id = "many"
name = "Many (200)"
ini = [{ file = "SkyrimPrefs.ini", section = "Trees", key = "uiMaxSkinnedTreesToRender", value = "200" }]
```

- **Who picks.** Auto takes the choice `presets` names for the graphics preset in use, else `default`. The player
  can pick another in the Game tab. It is saved in Sovngarde's settings (`listOptions`), and "Auto" removes it.
  The CLI does the same: `sovngarde modlist options --set swaying-trees=game` (`auto` to go back).
- **Files.** `file` is a profile INI (`Skyrim.ini`, `SkyrimPrefs.ini`, `SkyrimCustom.ini`), or an `.ini` or `.json`
  under Data (forward slashes, no `..`, not under `root/`). Every choice of an option sets the same keys, so switching
  never leaves a value behind.
- **Profile INIs** get the keys set in place, with a backup first. A missing INI is left for the `ini` step.
- **Data INIs** go into the MO2 mod "Sovngarde List Settings". Its copy starts from the file the winning mod ships
  (or the Stock Game's), then the choices are set. The mod sits at the top of the list, so it wins; the other
  mods' files stay untouched. A mod that saves its INI in place (NGIO does) only changes our copy, and the next
  Play sets the choices again. When no option writes a Data file any more, the mod goes.
  - The next Play starts again from the winning mod's file, so what a mod saved there itself is gone. When a mod
    saves the answer to a one-time question there, the choices set that answer too: NGIO asks about ray cast
    warnings in a message box that waits for a key, and asked at every start until the list wrote
    `Asked-Enable-Raycast-Warning` (2026-12-05).
  - MO2's Overwrite wins over every mod, ours too. A copy of the same file there (a start before the list mod
    existed left it) would make the choices do nothing, so Sovngarde moves it to `Backups/overwrite/<time>/` first
    and says so in the `modlist` step's log (Sovngarde 0.1.4). Found on 2026-12-05 with NGIO's `GrassControl.ini`
    ([research](../modlist/research/community-shaders.md)).
- **JSON files** (Sovngarde 0.1.7) work like Data INIs, for mods that keep their settings in one: `section` is the path
  to the object, with `/` (`"Histogram Auto Exposure/settings/AdaptationRange"`), and a value that reads as JSON is
  written as one. Without a mod that has the file, nothing is written.
- **The shader preset** (0.1.7). `[Presets] activePackId` in `SKSE/Plugins/CommunityShaders/SettingsUser.json` picks a
  preset pack, by its folder's name (`sky-preset`). That file is the player's, so it is the only value a list may set
  there, and Play sets it once per pack (`.sovngarde/shader-packs.json`): only over nothing or over the packs
  Community Shaders' features bring, so a pack the player picks in the game stays. The features the pack needs are
  turned on with it.
- **When.** At the end of the `modlist` step, and at every Play after the graphics settings. Play on `Curation`
  uses the list the app offers, so the release candidate tests the new options.
- **Updates.** The lockfile keeps the installed options. An update names the options it adds and the ones whose
  effect changes (new wording alone doesn't count). After the update, the Ready screen points to the Game tab, and
  the new ones carry a "New" mark there the first time it opens. A first install marks nothing new.
- **One choice.** An option with a single choice is a setting the list always makes, such as NGIO's grass settings
  (`grass-distance`, 0.3.2). It is written like any other, but the Game tab doesn't show it and an update doesn't
  name it (Sovngarde 0.1.4; 0.1.3 shows it with its one choice).
- **Optional mods.** A choice can turn mods on: `mods = ["lumina"]` on the choice. A mod an option names is optional:
  the list installs it like any other, and at each Play the choice in use enables its mods and disables the
  option's other mods in MO2, with their plugins. A plugin stays active while another enabled mod (or the game)
  has it. A mod belongs to one option at most. A choice may have no `ini` when its option turns mods.

## Load order (decided 2026-11-29)

**The list pins its load order; Sovngarde writes it exactly and never runs LOOT on the user's PC.**

- The curators sort the list's plugins with LOOT when the list changes (with the list's own rules in
  `modlist/loot/userlist.yaml`), test that order in game, and commit it as `plugins = [...]` in `modlist.toml`
  (`curate order --write`). How they sort and record exceptions: "Load order" in
  [curation/CONFLICTS.md](curation/CONFLICTS.md).
- The `modlist` step writes the profile's `plugins.txt` and `loadorder.txt`: the base masters, then every
  Creation Club plugin in `Skyrim.ccc` that exists in the game, then the list's plugins in order. Plugins the
  user added themselves are kept after them (`modlist::write_load_order`).

Why not download LOOT and run it automatically:

- **Reproducibility.** LOOT's result depends on its masterlist, which changes every week. Two players
  installing the same list version on different days could get different orders, and a bug report could not
  be reproduced. The point of a curated list is that everyone runs the order we tested.
- **MO2's virtual file system.** The plugins only exist inside MO2's virtual Data folder. LOOT has to be started
  through MO2 to see them, which means driving another program and waiting on it on every install.
- **LOOT is a tool for curators.** It suggests an order from rules; curators still fix conflicts by hand
  (patches, overrides). That judgment belongs in the list, not on each user's machine.
- **Another dependency to ship and update**, with its own failure modes, for no gain over a pinned order.

For curators, [libloot](https://github.com/loot/libloot) (the library behind LOOT, a Rust crate) runs behind
`sovngarde curate sort` since 2026-12-02. It is GPL, so it lives in its own program, `sovngarde-loot`
(`crates/loot`), which the MIT app never links and players never get. Later, if users may add their own mods on top
of the list, it could place only those plugins.

## The list (0.3.0)

`modlist/` holds a small list that exercises the whole installer: a Nexus Premium download, extraction,
MO2 mod folders and the load order. 0.2.0 added the first mods that went through the curation
process; 0.3.0 added Community Shaders with its features, the engine fixes and Crash Logger (24 files, see
`modlist/CHANGELOG.md`). SKSE itself comes from the `skse` step, which the app runs first in the same "Mod list"
stage. The table lists the 0.2.0 mods.

| Mod | Why |
|-----|-----|
| Address Library for SKSE Plugins | SKSE plugins find game code through it; BEES and SkyUI need it. |
| Backported Extended ESL Support (BEES) | Lets 1.5.97 load the Anniversary Creation Club plugins. |
| BEES Papyrus Scripts | Scripts the Anniversary content calls that 1.5.97 lacks. |
| Unofficial Skyrim Special Edition Patch (USSEP) 4.2.5b | Base game and DLC bug fixes; the last version for 1.5.97. |
| SkyUI | PC menus and the Mod Configuration Menu. |
| Alternate Start - Live Another Life 4.1.4 | A new game starts as one of many lives instead of the Helgen cart ride. |

The six archives install on a real workspace (the installer finds the Data root by itself; a mod file can set
`install.data` when that fails). A FOMOD archive needs `kind = "fomod"` and its choices; as a plain install it
stops with a message that says so. The list's history is in `modlist/CHANGELOG.md`.

## Suggested order for 2026-11-30

0. ~~**UI first:** replace the activity panel with per-stage live feedback~~ — done 2026-11-29 (see "Live
   feedback" in [DESIGN.md](DESIGN.md)).
1. ~~**Open decisions:** public repo; manifest format~~ — decided 2026-11-29 (see "Decisions" and "Manifest
   format").
2. ~~**Anniversary-only** changes above (without BEES until the downloader exists)~~ — done 2026-11-29; the
   "Still to do" items above remain.
3. **Manifest in core:** ~~types, TOML loading, `sovngarde modlist build`, schema version check, tests~~ — done
   2026-11-29. ~~Signature verification~~ — done 2026-12-04 (`listfeed`). Still to do: `schemars` schema.
4. **Modlist skeleton:** ~~BEES plus small mods that exercise the flow~~ — done 2026-11-29 (see "Starter list",
   in this repo's `modlist/` for now). Still to do: at least one FOMOD mod.
5. **Downloader:** ~~Nexus Premium download links, download cache, size check~~ — done 2026-11-29. Still to do:
   resumable downloads. (`modlist build --hash` pins BLAKE3 hashes since 2026-12-04.)
6. **Installer:** ~~extract `.7z` / `.zip`, find the Data root, MO2 mod folder with `meta.ini`, `modlist.txt` /
   `plugins.txt` / `loadorder.txt`~~ — done 2026-11-29. ~~FOMOD with the recorded choices, RAR~~ — done
   2026-12-04 (Engine Fixes, powerofthree's Tweaks and Particle Patch install byte for byte as the lab's hand
   installs). Still to do: a real end-to-end test on a game.
7. **Updates:** ~~lockfile versus manifest → diff~~ — done in the `modlist` step. ~~Fetch the manifest from GitHub
   and show an **Update** button in the journey~~ — done 2026-12-04 (see "List updates"). The first published
   list is `list-v0.3.0` (2026-12-04).
8. **Packaging:** ~~our own setup (`crates/setup`, in the app's style, no admin rights), self-update against
   GitHub Releases (`latest.json`, minisign signature bound to the version) and a release workflow~~ — done
   2026-12-04, see [RELEASING.md](RELEASING.md). ~~The release signing key and the first published release~~ —
   done 2026-12-04 (v0.1.0). Still to do: Windows code signing.
9. **Curation:** ~~the process: research, lab install, conflict review, testing, manifest~~ — documented
   2026-11-29 in [curation/README.md](curation/README.md). Still to do: the curator commands listed under "Tools"
   there (~~Nexus lookups, single-file download, lab install with FOMOD choices, conflict and record reports~~ —
   done; lab-versus-install diff, `modlist lint`).

This supersedes the "Snapshots & one-button restore" and "Signed releases" items in [ROADMAP.md](ROADMAP.md):
restoring is re-installing the pinned manifest.
