# Architecture

```text
            ┌──────────────────────────────┐      ┌───────────────────────────┐
            │  React UI (src/)             │      │  AI client (Claude Code,  │
            │  journey · studio · bridge   │      │  any MCP client)          │
            └──────────────┬───────────────┘      └─────────────┬─────────────┘
              invoke / events (IPC)                    stdio JSON-RPC (MCP)
            ┌──────────────▼───────────────┐      ┌─────────────▼─────────────┐
            │  src-tauri (thin shell)      │      │  crates/cli (`sovngarde`) │
            │  commands → core, events →   │      │  CLI commands + `mcp`     │
            │  `sovngarde://event`         │      │                           │
            └──────────────┬───────────────┘      └─────────────┬─────────────┘
                           └──────────────┬─────────────────────┘
                           ┌──────────────▼──────────────┐
                           │  crates/core                │
                           │  pipeline · steam · game    │
                           │  copy · downgrade · seal    │
                           │  mo2 · skse · tweaks · ini  │
                           │  nexus · curate · context   │
                           │  lab · builds · plugin · mcp│
                           └──────────────┬──────────────┘
                     reads ▲              │ writes
          Steam install ───┘              ▼
                                 C:\Games\Sovngarde\ (workspace)
```

## Crates

- **`sovngarde-core`** — everything that touches disk, network or processes. No UI code. Public entry
  points: `pipeline::run`, `status::collect`, `tweaks::*`, `mo2::*`, `nexus::*`, `curate::*`, `lab::*`,
  `conflicts::lab`, `sseedit::*`, `clean::*`, `promote::*`, `coverage::coverage`, `usage::usage`, `lint::lint`,
  `builds::overview`, `mcp::serve`.
- **`sovngarde-cli`** — `sovngarde` binary. Human commands (`status`, `setup`, `verify`, `tweaks`, `ini`,
  `modlist`, `curate`, `mods`, `plugins`, `context`, `config`, `play`) and `sovngarde mcp`.
- **`sovngarde-loot`** (`crates/loot`) — curator-only program for `curate sort`: LOOT's library (libloot) reads a
  JSON request on stdin (with the list's userlist) and prints the sorted order, a second sort's verdict, the list's
  rules and LOOT's notes. GPL-3.0-or-later like libloot, so it is a
  separate process that the MIT crates never link, and it is not bundled with the app.
- **`sovngarde-setup`** (`crates/setup`) — the installer, kept apart from the app so it stays small: tao + wry for a
  frameless WebView window that renders `src/setup/`, the payload format, shortcuts, the Installed apps entry and
  the uninstaller. `sovngarde-pack` appends the app to it. Details: [RELEASING.md](RELEASING.md).
- **`sovngarde-desktop`** (`src-tauri`) — Tauri 2 app. Each `#[tauri::command]` calls core on a blocking
  thread. The executable also serves MCP when started with the `mcp` argument, so end users only need one exe.

## Events

The pipeline reports through a `Reporter` trait (`events.rs`):

| Event | Meaning |
|-------|---------|
| `log { step, level, message, timestamp }` | One log line; each journey stage shows the lines of its own step. |
| `progress { step, fraction \| null, message }` | Progress of the running step (`null` = indeterminate). |
| `stepStatus { step, status, message }` | `pending → running → done \| skipped \| failed`. |
| `steamQr { step, rows }` | DepotDownloader's console QR code, row by row. Empty rows = signed in. |

The self-update (`update.rs`) has its own status, `UpdateStatus`, which the desktop shell sends on
`sovngarde://update` whenever it changes. The installed app holds the named mutex `Local\Sovngarde.App`, so the
setup can tell it is running.

The desktop shell emits them on `sovngarde://event` and a final `sovngarde://run-finished`
(`{ steps, ok, cancelled, error }`). The CLI prints them; the MCP server buffers them into the tool result.

Only one run at a time. Cancellation is an `AtomicBool` checked between files/chunks; child processes
(DepotDownloader) are killed on cancel.

## Workspace

```text
C:\Games\Sovngarde\
├── Stock Game\     vanilla 1.5.97 — MO2's game folder (Root Builder adds root files only while the game runs)
├── MO2\            portable Mod Organizer 2 (portable.txt), profile "Default" with local INIs/saves
├── Tools\          DepotDownloader
├── Downloads\      cached archives (mod list archives in Downloads\Nexus)
├── Quarantine\     files moved out of the Stock Game, with reasons
├── Backups\        INI backups
├── .sovngarde\     stock manifest (BLAKE3), mod list lockfile, helper scripts
├── sovngarde.json  step results and state — machine readable
└── AI_CONTEXT.md   briefing for AI agents
```

Settings live in `%APPDATA%\Sovngarde\settings.json` (`SOVNGARDE_CONFIG_DIR` overrides it).

## Frontend

- `src/lib/store.ts` — one Zustand store: status snapshot, live step statuses, progress, QR rows, log
  (capped), toasts, current view/stage, "follow live".
- `src/lib/journey.ts` — the 12 user-facing stages and how they map to the 9 pipeline steps.
- `src/lib/backend.ts` — typed IPC. Outside Tauri it loads `mock.ts`, a full simulation of the pipeline.
- `src/lib/i18n.ts` — en-US / pt-BR dictionaries; the language follows settings or the OS.
- Views: `JourneyView` (rail + stage pages; the rail folds into a strip once every stage is done),
  `IniStudioView`, `ModsView` (the installed list and, for curators, the release candidate side by side, from
  `builds::overview`; from 1440 px the mods and the plugins sit in two panes), `BridgeView`, `SettingsView`.
- Design system: [DESIGN.md](DESIGN.md).

## Why these choices

- **Tauri + Rust**: small binary, instant startup, native file/process work without a Node runtime.
- **Copy first, then replace the changed files in the copy**: the Steam install is never at risk.
- **Steam console by default, DepotDownloader as the fallback**: asking for a Steam sign-in puts people off, and
  the Steam client is already signed in. Its `download_depot` command needs no sign-in but downloads whole
  depots and cannot be started from outside (the user pastes the commands). DepotDownloader `-validate`
  downloads only changed chunks (a few hundred MB instead of several GB) but needs a QR or password sign-in.
- **Root Builder for root files**: SKSE's loader (and later ENB or preloaders) must sit next to `SkyrimSE.exe`,
  where MO2's virtual file system cannot reach. Root Builder copies mods' `Root/` folders there while the game
  runs and removes them afterwards, so the Stock Game stays vanilla, the seal stays valid and every root file
  belongs to a mod that can be turned off.
- **Hand-written MCP server**: newline-delimited JSON-RPC over stdio is small; no SDK dependency to track.
- **Tweak catalog as JSON**: adding a tweak is a data change that an AI can make safely.
