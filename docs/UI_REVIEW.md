# UI review

A screen is **not done** until every state it can be in has passed an expert UI/UX review, against the
checklist below, at the sizes and in the languages below. "It builds and the happy path renders" is not a
review. This rule exists because the first real run (2026-11-29) turned up eight problems that a pass over
the mock happy path had missed.

This file has three parts: the open findings, the review process (partly still to build) and the checklist.

## Open findings: first real run (2026-11-29)

The player ran a real install from a fresh PC (Skyrim still downloading in Steam) and screenshotted each
problem. None is fixed yet. Fix them before new UI work, then run the review below on every touched stage.

| # | Stage | What happened | What it should do |
| --- | --- | --- | --- |
| 1 | Skyrim | While Steam was installing Skyrim the stage showed only the title, the buttons and a large empty area. It looked broken. | Detect the in-progress install right away (appmanifest `StateFlags`, `BytesDownloaded` / `BytesToDownload`) and show it at once. Re-check by itself at least every 2 s; no "check again" clicks. |
| 2 | Skyrim | The "Steam is still installing Skyrim" card only appeared minutes later, and its bar did not look like real progress. | Show the card from the first poll, with real progress (bytes downloaded / total, percent, speed if Steam has it). If the number is unknown, use an obviously indeterminate bar, never a bar that looks real but is not. |
| 3 | Skyrim | When done, the stage showed a "Done" badge and buttons over a big empty area. | A done state summarises what was found: install path, version, edition (AE), size on disk, number of Creation Club files. Actions sit right under that summary. |
| 4 | DLC / Anniversary | While Steam was still downloading the Anniversary content, the stage found 7 CC plugins and let the player continue. | Gate on the real condition: Steam says the app is fully installed (`StateFlags` = 4, nothing left to download), **and** every file listed in `Skyrim.ccc` exists in `Data`. While it downloads, show "x of y files" with real progress. Never gate on "more than N plugins". |
| 5 | Depots | The action buttons sat far below the content. | Actions sit directly under the content, visible without scrolling at 1280×800. |
| 6 | Depots | With the "Steam app" method selected the buttons dropped even lower, off-screen. | Same as 5. Switching method must not push the primary action out of view; the layout reserves its space or the extra content scrolls inside its own area. |
| 7 | Apply (console method) | While the downgrade waited for the player, the Steam console commands appeared only in the log ticker. The player would have to open "View log" and copy them from there. A core message showed in English inside the Portuguese UI, and an odd gold bar sat at the right edge. | A step-by-step card: (1) a button that opens the Steam console, (2) each `download_depot` command on its own row with a Copy button and its own status (waiting / downloading / done) and real progress, (3) what happens next. Map known core phases to `i18n.ts` keys so no English reaches the PT UI. Remove the stray bar. Never make the player dig in the log for something they must act on. |
| 8 | Ready | Spotted in the same screenshots: "Ready" showed red "Needs attention" from the start, left over from an earlier failed `finalize`. | Red only for a failure that matters now. Show "pending" until the stage is reachable, and clear a stale failure when an earlier stage changes. |

## Review process

Steps 1 to 3 are tooling that does not exist yet; build it before fixing the findings above, so the fixes
are reviewed with it. Until it exists, do the same by hand: open each state in the preview (`pnpm dev`),
take screenshots at the three sizes in both languages, and review them against the checklist.

### 1. Every state reachable from a URL (to build)

Add scenarios to `src/lib/mock.ts`, picked with a URL parameter, for example `?scenario=steam-installing`.
Each one puts the store into one exact state, so a screenshot needs no clicking and no real game. At least:

- Skyrim: `skyrim-missing`, `steam-installing` (with progress), `skyrim-found`.
- DLC: `ae-downloading` (x of y), `ae-complete`, `ae-missing`.
- Depots: `depots-qr`, `depots-console`, `depots-steam-app`.
- Apply: `console-waiting` (commands to copy), `console-downloading`, `apply-done`, `apply-failed`.
- One running, done and failed scenario for every other stage, plus `fresh` and `all-done`.

A new stage or state is not done until it has a scenario.

### 2. Screenshots of every scenario (to build)

A script, for example `pnpm review:shots` (Playwright against `vite preview`), that captures every scenario
at **1280×800, 1600×900 and 1920×1080**, in **pt-BR and en-US**, with reduced motion on (so screenshots are
stable). It writes them to `review/<date>/<scenario>-<lang>-<size>.png` (git-ignored) and an `index.html`
contact sheet to look at them side by side.

### 3. Expert review (to build: an agent prompt)

An expert UI/UX reviewer looks at every screenshot, not the code: a subagent briefed as a senior product
designer, or the `design:design-critique` skill. It gets the checklist below and, for each scenario, what the
player is trying to do there. It reports findings as:

- **Blocker:** the player can get stuck, is misled, or the gate is wrong (findings 4 and 7).
- **Major:** clearly wrong but usable: off-screen actions, empty voids, English in the PT UI (findings 1, 3, 5, 6).
- **Minor:** polish: spacing, alignment, copy tone.

Keep the reviewer's prompt in the repo (for example `docs/review/ui-reviewer.md`) so every run uses the same
brief.

### 4. Definition of done

- Every blocker and major finding is fixed, and the affected scenarios are reviewed again.
- Minor findings are fixed or written down here under "Open findings" with the reason.
- The report to the user includes the contact sheet (or the screenshots of the changed stages) and what the
  review found and fixed. Do not call UI work done before this.

## Checklist

Layout

- The primary action is visible without scrolling at 1280×800, directly under the content it acts on.
- No large empty areas. A stage that is waiting says what it waits for and shows it.
- One primary button per state. Secondary actions look secondary.
- The same kind of information sits in the same place on every stage (status, progress, actions, log link).
- Nothing changes the page height in a way that pushes the action off-screen when the player picks an option.

Truthfulness

- Gates match the true condition (all files present, Steam done), never a guess such as a count threshold.
- Progress is real (bytes, files, steps) or clearly indeterminate. No fake bars.
- External state (Steam downloads, files appearing) shows up within about 2 s without a "check again" click.
- Red only for a real failure that matters now. Stale failures are cleared or shown as history.

Guidance

- Every state where the player must act says what to do, in order, and gives the tools in place: Copy
  buttons, buttons that open Steam or the console, links. Never "see the log".
- Done states summarise what was found or done (paths, versions, counts), not just a badge.
- Errors say what went wrong and what to try, in the player's language.

Language

- No English in the PT UI: every string, including messages that come from the core, goes through `i18n.ts`.
- Text fits in both languages at every size (Portuguese is often longer).

Motion and access

- Animations follow `src/lib/motion.ts` and respect reduced motion.
- Text contrast meets WCAG AA; every action works from the keyboard and has a visible focus ring.
