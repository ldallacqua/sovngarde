# Curated modlist — vision and plan

> Status: **planned, not started.** Captured on 2026-11-29; work starts on 2026-11-30.
> This changes the product direction: Sovngarde becomes a curated modlist installer, not only a setup tool.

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

## Assessment: is a GitHub-hosted manifest a good idea?

Yes — it is how Wabbajack-style tools work, it is free and versioned, and pull requests give us review of list
changes. It needs five guard rails:

1. **A separate, public modlist repository** (for example `sovngarde-modlist`). The app repo is private, so
   clients cannot read it; and a separate repo lets the list change without an app release.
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
- `copy::audit` no longer quarantines `cc*` files or `_ResourcePack.*`; `QuarantineReason` is `NonVanilla` only.
  The seal step moves Anniversary files that older versions quarantined back into the Stock Game.
- `detect` warns and `stock-copy` fails without Anniversary content (`Edition::AnniversaryEdition`: more than
  the 4 CC plugins every Special Edition has); the message is `ANNIVERSARY_REQUIRED` in `constants.rs`.
- The DLC stage (step 3) is required: without Anniversary content it blocks, with the Anniversary Upgrade store
  page (app 1746860), "launch once from Steam" and "check again" (it also re-checks every 4 s).
  `?edition=special` in the browser preview simulates a Special Edition without the upgrade.

**Still to do:**

- Install BEES from Nexus (Premium download) — the first real use of the downloader below. Check its
  requirements (for example Address Library for SKSE Plugins).
- **Verify on a real install** that MO2 loads every CC plugin listed in `Skyrim.ccc` (it treats them as primary
  plugins); if it does not, write them into the profile's `plugins.txt` in `Skyrim.ccc` order.
- **Verify on a real install** which master files the current Anniversary content expects: the 1.5.97 masters
  the depot downgrade writes today, or the 1.6.x masters (some community downgrade guides, such as "Best of Both
  Worlds", keep those and swap only the executable).

## Constraints to design around

- **Nexus downloads are only fully automatic for Premium accounts** (v1 decision). Free users would have to click
  "Mod Manager Download" on the website for every file (the `nxm://` link carries the `key` / `expires` the API
  needs); Nolvus and Wabbajack use an embedded browser for that.
- **Nexus app registration.** A publicly distributed app should sign users in through Nexus SSO / OAuth with a
  registered application instead of asking for a personal API key (today's flow, see `crates/core/src/nexus.rs`).
  Check Nexus's current API policy before the first public release.
- **Files disappear from Nexus** when authors replace or hide them. The installer must report "file unavailable"
  clearly, and list updates must re-pin those mods.
- **MO2 must run underneath.** Its virtual file system only exists while MO2 runs. `launch::play` already starts
  the game through MO2 (`moshortcut://:SKSE`); check on a real install whether the MO2 window shows, and keep
  "Open MO2" as an advanced action.
- **Archive formats:** mods ship as `.zip`, `.7z` and `.rar`. Pick a Rust crate or bundle `7z.exe`
  (check licences, especially for RAR).
- **Windows code signing:** the Tauri updater's signing key is free, but an unsigned installer triggers
  SmartScreen warnings. An Authenticode certificate is a separate, paid decision.
- **Engine choice:** our own installer (full control, Nolvus-like UX, all in Rust) versus driving
  `wabbajack-cli` (proven downloads, hashing and binary patches, but a separate .NET tool and a less
  integrated experience). The vision above points to our own installer.

## Manifest draft (to refine)

One JSON file per release, validated by a JSON Schema kept in the modlist repo:

- `schema`, `version`, `channel`, `game` (`skyrimse`, `1.5.97`, `edition: anniversary`), `minAppVersion`
- `mods[]`: `id`, `name`, `source` (`nexus { modId, fileId }` or `url` or `bundled`), `size`, `hash`,
  `install` (`plain` | `fomod { choices }` | `paths`), `priority`, `optional`
- `plugins[]`: load order, enabled flag
- `ini`: tweak ids from `data/ini-tweaks.json` plus raw overrides
- `files[]`: our own config files, with target path and hash

Install state is recorded locally in a lockfile (for example `Sovngarde/modlist.lock.json`), so an update is a
diff between the lockfile and the new manifest: added, removed and changed mods.

## Suggested order for 2026-11-30

0. ~~**UI first:** replace the activity panel with per-stage live feedback~~ — done 2026-11-29 (see "Live
   feedback" in [DESIGN.md](DESIGN.md)).
1. **Open decisions:** make the app repo public or publish releases from a public repo; JSON manifest + JSON
   Schema.
2. ~~**Anniversary-only** changes above (without BEES until the downloader exists)~~ — done 2026-11-29; the
   "Still to do" items above remain.
3. **Manifest in core:** `crates/core/src/manifest.rs` with parsing, schema version check, signature
   verification and tests.
4. **Modlist repo skeleton** with BEES plus 2–4 small mods that exercise the flow (at least one FOMOD).
5. **Downloader:** Nexus Premium download links, resumable downloads into `downloads/`, hash check.
6. **Installer:** extract archives, run FOMOD (`ModuleConfig.xml`) with the recorded choices into an MO2 mod
   folder, then write `modlist.txt` / `plugins.txt` from the manifest.
7. **Updates:** lockfile versus new manifest → diff → **Update** button in the journey.
8. **Packaging:** Tauri bundle (NSIS) + `tauri-plugin-updater` against GitHub Releases (`latest.json`) and a
   release workflow.

This supersedes the "Snapshots & one-button restore" and "Signed releases" items in [ROADMAP.md](ROADMAP.md):
restoring is re-installing the pinned manifest.
