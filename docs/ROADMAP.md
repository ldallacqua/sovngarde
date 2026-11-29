# Roadmap

## Now (0.1)

- Guided, live journey from Steam install to a playable 1.5.97 + MO2 + SKSE setup.
- QR Steam sign-in inside the app; delta depot download into the copy.
- Sealed BLAKE3 manifest, quarantine instead of delete.
- INI Studio with curated tweaks; Nexus API key in Credential Manager.
- MCP server + `AI_CONTEXT.md`; bilingual UI.

## Next

- **Curated modlist (top priority, starts 2026-11-30).** Nolvus-like: Sovngarde installs and updates a signed,
  GitHub-hosted mod manifest, and Play stays inside Sovngarde. Plan: [MODLIST.md](MODLIST.md).
- **Per-stage live feedback instead of the activity panel** (decided 2026-11-29). Remove the "Live activity"
  side panel: it takes space away from the journey. Every journey stage reports what it is doing in place, and
  any progress bar belongs to its own stage. Each stage maps to at most one core step, so nothing needs to be
  aggregated.
  - **Rail item:** while its step runs, show the current action (latest `progress` message) under the stage
    name and a thin progress bar of its own. Stages queued in the current run show "Queued"; done and failed
    stay as today.
  - **Stage page:** grow `StatusStrip` (`src/views/stages/StageShell.tsx`) into the stage's live card: current
    action, percent and progress bar, the last few log lines of that step, and a "Details" toggle with the
    step's full log (open by default when the step failed).
  - **Remove** `src/components/ActivityPanel.tsx`, its slot in `App.tsx`, `activityOpen`, `setActivityOpen` and
    `clearLog` in `src/lib/store.ts`, and the `activity.*` strings in both languages. Keep `log` (filtered by
    step) and clear a step's lines when it re-runs.
  - **Following the run** moves to the rail: clicking the running stage, or a "Follow live" button shown
    while following is paused, resumes it.
  - Update the mentions of the panel in `AGENTS.md`, `docs/ARCHITECTURE.md` and `docs/DESIGN.md`.
- **Snapshots & one-button restore.** Wabbajack-style: record the modlist (MO2 `modlist.txt`, archives by
  Nexus file id + hash, INI diffs) as a manifest; restore = verify Stock Game against the sealed manifest,
  re-fetch missing archives, rebuild `mods/` and the profile. Evaluate driving the Wabbajack engine
  (`wabbajack-cli`) instead of reimplementing installers.
- **Restore to stock**: put quarantined files back or re-validate against the depots.
- **Depot cache**: keep downloaded 1.5.97 chunks so a second machine/workspace downgrades offline.
- **AI installs mods**: MCP tools to search Nexus, download (premium API or manual "Slow download"
  hand-off), install into MO2 and place plugins, always reversible via snapshots.
- **LOOT** integration for plugin sorting.
- **Signed releases** with auto-update (Tauri updater).

## Later

- Skyrim VR and Anniversary Edition (1.6.x) targets.
- Shareable "profiles" (modlist + INIs) that a friend can restore with one click.
