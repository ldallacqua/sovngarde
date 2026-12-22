# AGENTS.md — working on Sovngarde

Instructions for AI coding agents (and humans) changing this repository. Read this first.

## What this is

A Windows desktop app that builds a clean Skyrim SE **1.5.97** + portable **Mod Organizer 2** setup from a
Steam install, and exposes it to AI agents over MCP. Product overview: [README.md](README.md).

## Map

| Path | What lives there |
|------|------------------|
| `crates/core/src/` | **All logic.** Pipeline steps, Steam discovery, copy, downgrade, MO2, SKSE, INIs, Nexus, MCP server. UI-agnostic. |
| `crates/core/src/constants.rs` | Pinned versions, depot manifests, URLs, folder names. Bump versions here only. |
| `crates/core/data/ini-tweaks.json` | Curated INI tweak catalog (data, not code). |
| `crates/core/data/templates/` | Base `Skyrim.ini` / `SkyrimPrefs.ini`, used when the game folder lacks its own defaults (`Skyrim_Default.ini`, `Low.ini` … `Ultra.ini`). |
| `crates/cli/` | `sovngarde` CLI and `sovngarde mcp` stdio server. |
| `crates/setup/` | `sovngarde-setup`: the installer, updater target and uninstaller (one exe), and `sovngarde-pack`, which appends the app to it. Its window renders `src/setup/`. See [docs/RELEASING.md](docs/RELEASING.md). |
| `crates/loot/` | `sovngarde-loot`: LOOT's library for `curate sort`. **GPL-3.0-or-later**, a separate program the MIT app never links and players never get. Keep it small. |
| `src-tauri/src/lib.rs` | Tauri commands — thin wrappers over core. Keep logic out of here. |
| `src/lib/` | Frontend state (`store.ts`), IPC client (`backend.ts`), browser mock (`mock.ts`), i18n, journey model. |
| `src/setup/` | The setup's page (`setup.html`, built into `dist-setup/` by `pnpm build`). In a browser, `/setup.html` runs it against a simulator. |
| `src/views/stages/` | One component per journey stage. |
| `src/components/` | Design-system pieces (`ui.tsx`), background, title bar, per-step log, QR. |
| `modlist/` | The curated mod list: `modlist.toml`, one `mods/<id>.toml` per mod, the built `manifest.json`, and its records (changelog, decisions, research, rejected mods). |
| `docs/` | Architecture, pipeline, AI bridge, design, UI review and roadmap notes. |
| `docs/curation/` | How a mod gets into the list: research, lab install, conflict review, testing, manifest. |

Deeper dives: [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md), [docs/PIPELINE.md](docs/PIPELINE.md),
[docs/AI_BRIDGE.md](docs/AI_BRIDGE.md), [docs/DESIGN.md](docs/DESIGN.md).
Next big feature (curated modlist): [docs/MODLIST.md](docs/MODLIST.md).
Changing the mod list: [docs/curation/README.md](docs/curation/README.md).
UI review process and findings: [docs/UI_REVIEW.md](docs/UI_REVIEW.md).
Installer, self-update and releases: [docs/RELEASING.md](docs/RELEASING.md).

## Commands

```powershell
pnpm install              # frontend deps
pnpm dev                  # UI in a browser with the simulated backend (no Skyrim needed)
pnpm app:dev              # full desktop app
pnpm typecheck            # tsc --noEmit
pnpm build                # typecheck + vite build
pnpm review:shots         # capture the browser scenario matrix
cargo test --workspace    # Rust tests
cargo clippy --workspace --all-targets -- -D warnings
cargo run -p sovngarde-cli -- status --json
cargo run -p sovngarde-cli -- curate info 272   # research a mod on Nexus (no key, no download)
cargo build -p sovngarde-loot                   # once, for `curate sort` (curator-only, GPL)
cargo run -p sovngarde-cli -- curate conflicts  # what the lab's trial mods share with other mods
cargo run -p sovngarde-cli -- curate records    # what their records lose, through SSEEdit (`curate sseedit` installs it)
cargo run -p sovngarde-cli -- curate reverts    # fixes and river water the load order undoes, in seconds (after every sort)
cargo run -p sovngarde-cli -- test --world --candidate --visit Tamriel/4/-12  # go to a place in the game and photograph it (`--still`: the same view every run)
cargo run -p sovngarde-cli -- curate clean      # clean Bethesda's dirty plugins with SSEEdit (`--write` records them)
cargo run -p sovngarde-cli -- curate pgpatcher  # run PGPatcher for the release candidate (`--yes` installs it first)
cargo run -p sovngarde-cli -- curate order      # the lab's load order against modlist.toml (`--write` copies it)
cargo run -p sovngarde-cli -- curate diff       # the lab against the one-click install (`--record` first)
cargo run -p sovngarde-cli -- curate usage 272  # the Wabbajack lists that use a mod, and the files they pin
cargo run -p sovngarde-cli -- curate coverage   # the game's textures and meshes the lab's mods replace
cargo run -p sovngarde-cli -- modlist lint      # the list health checks, before a list release
```

On deep Windows paths set `CARGO_TARGET_DIR` to a short folder if linking fails.

## Invariants — do not break

1. **The Steam install is read-only.** Only `steam.rs`/`game.rs` read it; everything else works on the workspace copy.
2. **The Stock Game stays vanilla 1.5.97.** Mods go through MO2; files that belong next to `SkyrimSE.exe` (the SKSE
   loader) go in a mod's `Root/` folder, which Root Builder deploys only while the game runs. Never write mods into it.
3. **Nothing is deleted from the Stock Game** — non-vanilla files are moved to `Quarantine/` with a reason.
4. **Every INI write is backed up first** (`tweaks.rs` handles this — use it, don't write INIs directly).
5. **No credentials in Sovngarde.** The default depot route uses the Steam client's console (no sign-in);
   the DepotDownloader routes sign in inside DepotDownloader (QR or its own console).
   The Nexus key is typed by the user and stored in Windows Credential Manager, never in files or logs.
6. **Steps are idempotent.** A re-run must detect finished work and report `Skipped`.
7. **Frontend ↔ backend types are mirrored by hand.** Changing a serialized Rust type means updating
   `src/lib/types.ts` (and `mock.ts`) in the same change. Rust serializes camelCase.

## Docs stay current

This applies to every agent and every human: coding agents changing the code, curators changing the list, and
agents using Sovngarde over MCP who find a doc wrong.

- **Change the docs in the same commit as the behavior.** A new or changed command, flag, MCP tool, step, file
  format, folder, rule or workflow updates every doc that describes it: this file, `CLAUDE.md`, `README.md`,
  `docs/` (including `docs/curation/`) and the module tables in `crates/core/src/lib.rs` and each module's header.
- **Search before you finish.** Grep the docs for the names you changed (a command, a flag, a file) and fix every
  stale mention. A doc that says "planned" for what now exists is stale.
- **A doc that's wrong is a bug.** If you follow a doc and it misleads you, fix the doc in the same task, or say so
  in your report when you can't.
- **Docs are English, in plain short sentences.** One idea per sentence. Say what to do, then why.

## Conventions

- Code, comments, commits and core log lines: **English**. UI strings: `src/lib/i18n.ts`, in **both**
  `en` and `pt` (TypeScript enforces the same shape).
- Rust: edition 2024, `thiserror` errors with actionable messages, progress through `StepContext`.
- Frontend: React 19 function components, Zustand store, Tailwind v4 tokens from `src/styles.css`,
  animation through `motion/react` with shared timings in `src/lib/motion.ts`. Respect reduced motion.
- New pipeline step: add a `StepId` variant (in order), a `step_*` fn in `pipeline.rs`, wire it in `run_step`,
  map it to a journey stage in `src/lib/journey.ts`, simulate it in `mock.ts`, document it in `docs/PIPELINE.md`.
- New INI tweak: add it to `crates/core/data/ini-tweaks.json`; optionally translate it under `tweaks` in `i18n.ts`.
- New MCP tool: `tool_definitions()` + `call_tool()` in `crates/core/src/mcp.rs`, and list it in `docs/AI_BRIDGE.md`.
- A child process that may outlive a command must not inherit Sovngarde's standard handles: an MCP server's
  pipes or a shell's would stay open. `sseedit.rs` shows how (`Stdio::null()` and `win::keep_std_handles`).
- Programs that outlive Sovngarde (MO2, Steam) start through `launch::spawn_detached`, not `Command::spawn`:
  under `pnpm tauri dev` the app runs in cargo's job object, and an MO2 started inside it cannot launch anything
  (error 5). See "Play" in `docs/PIPELINE.md`.

## Curating the mod list

A mod goes into `modlist/` only through the whole process in [docs/curation/README.md](docs/curation/README.md):
research, the owner's approval, an install in the `Curation` MO2 profile, a conflict review, an in-game test, then
the manifest entry, a check that the one-click install matches the lab, and a changelog entry with save safety.
"Install mod X" from the owner starts that process. It doesn't skip it.

- Research with the `curate` commands (`sovngarde curate search|info|files|describe|preview|usage|coverage`, or the
  `curate_*` MCP tools). Their flags are leads; read the source before you act on one.
- Download lab files with `curate get <mod> <file>`: show the owner what it prints first, and add `--yes` (MCP:
  `confirmSize`) only after their yes on that file and size.
- **The curator does the lab work; the owner tests.** Install the mod and its requirements with `curate install`,
  place each with `curate place`, sort with `curate sort` (it reads the list's LOOT rules), review conflicts with `curate conflicts` (files) and `curate records` (records, through
  SSEEdit without a click), check `curate reverts`, look at the changed places with `test --world --visit`, and leave `Curation` ready to play, with what to try. Read a FOMOD's
  options with `curate fomod`, choose each one on purpose, and install with `--choices`; ask the owner only when a
  choice matters. The owner launches the game, tests, and gives the go-ahead; only then change
  the manifest (`curate order --write` for the plugins, `curate diff` to check the one-click install, `modlist lint`
  before the commit). The owner tests with the app's "Play release candidate" button; the gold Play stays on the list.
- **The old list is a reference.** When the owner names mods "we chose before", read
  [skyrim-modlist-decisions](https://github.com/ldallacqua/skyrim-modlist-decisions) for the mods and their
  dependencies, then research each one as it is today and install current versions that work on 1.5.97
  ("Starting from the old list" in the curation guide).
- **Commands first, the screen last.** Use the `curate` commands for every job they do. The owner allows computer
  use for a GUI step no command covers; then build the command, so the next curator doesn't need the screen.
- Never curate in the `Default` profile: the `modlist` step rewrites it.
- Downloads need the owner's yes on the exact files and sizes. SSEEdit's pinned release (`curate sseedit --yes`)
  and PGPatcher's (`curate pgpatcher --yes`) are already approved.
- Use the owner's Nexus key only through `nexus::stored_key()`. Never print or log it, or a signed download link.

## UI changes — review before done

A screen is not done until every state it can be in (waiting, running, done, failed, and each option the
player can pick) has passed the expert UI/UX review in [docs/UI_REVIEW.md](docs/UI_REVIEW.md): screenshots
at 1280×800, 1600×900 and 1920×1080 in pt-BR and en-US, reviewed against its checklist, every blocker and
major finding fixed. The happy path rendering in the mock is not a review. Fix any open blocker or major
finding before starting new UI work.

## Testing without Skyrim

`pnpm dev` runs the whole journey against `src/lib/mock.ts`, including a fake Steam QR. Rust tests build fake
game folders in temp directories (`SOVNGARDE_CONFIG_DIR` isolates settings).

## Testing with Skyrim

Both open the real game on screen, so the PC must be free:

- `sovngarde test [--candidate]`: the startup test, up to the main menu (1 to 20 minutes).
- `sovngarde test --world [--candidate]`: the in-world test, a throwaway game that visits places, photographs
  NPCs, then saves and loads (10 to 40 minutes). See [docs/WORLD_TEST.md](docs/WORLD_TEST.md).

Through MCP it is `test_game` (with `world: true` for the second). Test tools stay in their own profile, never in
the list, the manifest or the build's profiles.
