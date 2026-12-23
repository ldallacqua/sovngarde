# UI review

A screen is **not done** until every state it can be in has passed an expert UI/UX review, against the
checklist below, at the sizes and in the languages below. "It builds and the happy path renders" is not a
review. This rule exists because the first real run (2026-11-29) turned up eight problems that a pass over
the mock happy path had missed.

This file records the first real run's findings, the review process and the checklist.

## Resolved findings from the first real run (2026-11-29)

The player captured these findings during a real install with Skyrim still downloading in Steam. The fixes
were subsequently reviewed in the browser mock. See the [review report](review/2026-11-29.md).

| # | Stage | What happened | Expected behavior verified in the mock |
| --- | --- | --- | --- |
| 1 | Skyrim | While Steam was installing Skyrim the stage showed only the title, the buttons and a large empty area. It looked broken. | Detect the in-progress install right away (appmanifest `StateFlags`, `BytesDownloaded` / `BytesToDownload`) and show it at once. Re-check by itself at least every 2 s; no "check again" clicks. |
| 2 | Skyrim | The "Steam is still installing Skyrim" card only appeared minutes later, and its bar did not look like real progress. | Show the card from the first poll, with real progress (bytes downloaded / total, percent, speed if Steam has it). If the number is unknown, use an obviously indeterminate bar, never a bar that looks real but is not. |
| 3 | Skyrim | When done, the stage showed a "Done" badge and buttons over a big empty area. | A done state summarises what was found: install path, version, edition (AE), size on disk, number of Creation Club files. Actions sit right under that summary. |
| 4 | DLC / Anniversary | While Steam was still downloading the Anniversary content, the stage found 7 CC plugins and let the player continue. | Gate on the real condition: Steam says the app is fully installed (`StateFlags` = 4, nothing left to download), **and** every file listed in `Skyrim.ccc` exists in `Data`. While it downloads, show "x of y files" with real progress. Never gate on "more than N plugins". |
| 5 | Depots | The action buttons sat far below the content. | Actions sit directly under the content, visible without scrolling at 1280×800. |
| 6 | Depots | With the "Steam app" method selected the buttons dropped even lower, off-screen. | Same as 5. Switching method must not push the primary action out of view; the layout reserves its space or the extra content scrolls inside its own area. |
| 7 | Apply (console method) | While the downgrade waited for the player, the Steam console commands appeared only in the log ticker. The player would have to open "View log" and copy them from there. A core message showed in English inside the Portuguese UI, and an odd gold bar sat at the right edge. | A step-by-step card: (1) a button that opens the Steam console, (2) each `download_depot` command on its own row with a Copy button and its own status (waiting / downloading / done) and real progress, (3) what happens next. Map known core phases to `i18n.ts` keys so no English reaches the PT UI. Remove the stray bar. Never make the player dig in the log for something they must act on. |
| 8 | Ready | Spotted in the same screenshots: "Ready" showed red "Needs attention" from the start, left over from an earlier failed `finalize`. | Red only for a failure that matters now. Show "pending" until the stage is reachable, and clear a stale failure when an earlier stage changes. |

## Resolved findings from the second real run (2026-11-29)

| # | Stage | What happened | What it does now |
| --- | --- | --- | --- |
| 9 | Apply (console method) | Steam downloaded all three depots and Sovngarde moved them into the Stock Game, then the version check failed (a bug in reading the exe version, fixed in core: 1.5.97's exe has 1.0.0.0 as its binary version). The card still said "paste the failed command again", showed every depot as "Waiting" with "0 of 3", and hid the real error. | Core reports a depot whose files were already moved as `moved`. After a failure the card says what failed: a depot Steam refused, moving the files (with the technical details), or the version check (with the version found, and "Choose another method" as the primary action). Moved depots show "In Stock Game" and count as downloaded. Scenarios `console-verify-failed` and `console-move-failed`, reviewed in both languages at all three sizes. |
| 13 | Apply (and every stage with actions) | In the real app the "Replace and verify" card fit, yet a scrollbar sat beside it and the card's top was clipped by about 14 px. The stage content was always a scroll container, so paint-only overflow (the 14 px entrance slide, any transform) made it scrollable. | Superseded by 15: the content has no scroll area of its own any more. |
| 15 | Game options (and every long stage) | The player disliked a scroll area inside the content below the title and wanted the whole page to scroll. | The whole stage page scrolls, title included; nothing below the title has its own scroll area except the step log (280 px). The actions stick to the bottom of the pane while content continues below them, over a fade that dims that content; at the end of the page they sit right after the last card and the fade goes away. Checked on every scenario at 1280×800 and 1920×1080: no inner scroll areas, no horizontal overflow, actions stuck only while the page has more below. |
| 16 | Game options | The recommended tweaks showed only after "Apply options" ran, so the player could not choose them with the rest of the options. | The tweaks show right away with the recommended defaults; choices are kept and applied when the step creates the INIs, and a note says so until then. |
| 11 | Apply (console method, 1280×800) | Found in the same review: in `console-failed` and `console-move-failed` the "3. Automatic replacement" text sits behind the sticky action bar until the card scrolls. | Resolved by 15: the whole page scrolls, so step 3 is reachable, and while the actions are stuck its heading shows through the fade above them as a cue that more follows. |
| 18 | Ready | With Skyrim open, the Play button could be clicked again. | Core reports whether this workspace's MO2 and game run (`launch::session`, polled every 2 s once the setup is ready). While the game runs the button is a dark "Skyrim is running" plate, disabled, with a live dot; the top-bar pill says "Playing", and `play` refuses a second copy. "Open MO2" brings an open MO2 to the front. Scenario `ready-playing`. |
| 20 | Ready | The owner had to switch MO2 to the `Curation` profile to test trial mods, and back afterwards: Play started whichever profile MO2 had selected. | Play always starts the list (`Default`). With a `Curation` profile, a second, frost "Play release candidate" button sits under it, with the profile, the trial mod count and the trial mods as chips; the gold button gets an "Installed list · version" caption. Each dims while the other launches; while the candidate runs, its button shows the live dot and the hint says the candidate runs, not the list. Scenarios `ready-candidate` and `ready-candidate-playing`; [review](review/2026-12-02.md). |
| 19 | Window | Closing Sovngarde left Mod Organizer 2 open. | Closing the window closes this workspace's MO2. While the game runs through MO2 a dialog asks first: keep Sovngarde open, or close when the game quits (the window minimizes; back in it, a bar can cancel). Scenarios `ready-close-playing` and `ready-quit-pending`. |
| 21 | Journey, Mods | Once set up, the journey rail kept a third of the window for stages that were all done. The Mods view showed only the installed list, so the owner opened MO2 to see what the release candidate tests. | With every stage done, the rail header has a "Hide the journey" button: the rail folds into a 64 px strip with a completed ring and a "Show the journey" button. The choice is remembered, and the rail comes back by itself while a stage needs work. Focus moves to the other toggle; reduced motion makes it instant. The Mods view reads both profiles (`builds::overview`): with a candidate, a card for each build, then the mods and plugins with List and RC marks; trial rows are frost with an "On trial" badge, and mods the candidate turns off say "Not in the RC". Scenarios `rail-hidden`, `mods-list` and `mods-candidate`; [review](review/2026-12-02.md#journey-rail-and-mods-builds). |
| 22 | Mods | The Mods view was one long list: with a few hundred mods it would be hard to read, and the owner opened GitHub by hand to see the manifest. | Mods are grouped by the list's sections, which the `modlist` step writes as MO2 separators. Each section folds, with a one-line blurb (translated), a mod count, its priority range and pills for a new section, trial mods and differences. From 25 mods and plugins a sticky toolbar adds a search ("/" focuses it; it matches mods, plugins and the mod a plugin comes from), All / On trial / Differences filters and Expand / Collapse all; a big list opens only the sections with trial mods or differences, and remembers what the owner folds. A ghost button in the header opens `manifest.json` on GitHub. Scenarios `mods-list`, `mods-candidate` and `mods-large`; [review](review/2026-12-02.md#mods-sections-search-and-the-manifest-link). |
| 23 | Game options | The owner wanted Sovngarde to set the Community Shaders upscaler (quality mode, DLSS preset, frame generation) and Display Tweaks, and keep them for the release. | A "Upscaling and frame rate" block reads the GPU and monitor and resolves Auto (DLSS on RTX, else FSR; Performance at 4K, else Quality; the frame cap from the refresh rate). Frame generation shows whether it runs and why not, with "Use borderless" and "Open display settings" fixes; turning it on in fullscreen switches to borderless. A note at the top says which builds get the settings. Play writes them every time. Scenarios `options-graphics*`; [review](review/2026-12-02.md#graphics-settings). |
| 24 | Game options, Ready, Settings, top bar | Changing a game option after setup meant going back to a journey step and "Run again"; a new graphics preset did nothing, since the INIs were only created once. The adult switch and the tweaks were in two places each. | A **Game** tab holds every game option in one panel, with one "applies when" line per block. The preset has an Auto card (from the card's memory), and Play switches `SkyrimPrefs.ini` to a new preset (tweaks, resolution and window mode kept, backup first); a note says so until then. The journey step keeps the panel for the first run, then shows a summary with "Open in Game". The Ready screen has one summary line with "Edit". Settings and INI Studio link to the Game tab instead of repeating it. The top bar fits six tabs in Portuguese at 1280×800. Scenarios `game*`, `options-done`, `ready-preset-pending`, `settings-app`, `studio-tweaks`; [review](review/2026-12-03.md). |
| 25 | Ready, top bar | The owner can't run Skyrim on this PC and asked for an end-to-end test an AI agent can run. Nothing showed whether a release candidate even reaches the main menu. | A **Startup test** panel on the Ready screen (and `sovngarde test`, MCP `test_game`) starts the candidate, waits for the main menu and the plugins, closes the game and reports. It shows a verdict with a next step, four facts and findings, each with an action (open the log, skse64.log, the crash log or Overwrite). Warnings fold away. While it runs, it shows four steps with Cancel, Play waits, and the pill says "Testing". A chip under the RC button shows the last result. Scenarios `ready-test-*`; [review](review/2026-12-03.md#startup-test). |
| 26 | Ready | The startup test stops at the main menu: a new game, places and saves were still a person's test. | An **In-world test** panel under the startup test (and `sovngarde test --world`, MCP `test_game` with `world: true`) plays a throwaway game in a hidden copy of the profile: 12 places, 4 NPCs with screenshots, a restart after a crash, then a save and a load. Idle, a strong line gives the time and says not to touch anything. While it runs: five steps, the stop it is on, "8 of 16 stops", and a chip after a restart. The result has a verdict, four facts, the tour with a camera button per NPC, and findings with actions (the crash log of a crashed stop, `skse64.log` when the run halted). With no screen on, it leaves out the NPC stops, still runs the places and the save, and says so. Scenarios `ready-world-*`; [review](review/2026-12-03.md#in-world-test). |
| 17 | Nexus Mods (and the mod list's "connect" card) | After connecting the key, the profile card did not appear until the player left the stage and came back; after disconnecting, the key form stayed hidden the same way. A card that mounts after the stage's entrance only inherited the entrance's variants, which had already finished, so it stayed at opacity 0. | Cards that swap in later drive their own variants (`initial="enter" animate="center"`), and the blocks inside follow them. Checked by connecting and disconnecting in the mock app, with and without reduced motion. |
| 27 | Setup window, top bar, Settings | Players had to build Sovngarde from source, and a new version meant doing it again. The owner asked for an installer as polished as the app. | `Sovngarde-Setup.exe` installs per user with no admin rights, in Sovngarde's style, and the app updates itself from signed GitHub releases: a teal pill when an update is ready, a dialog with the notes in the UI's language, "Restart and update", and an Updates card in Settings. Tested end to end on the PC (install, update, silent update, uninstall). The top bar fits Portuguese at 1280 with every pill. Scenarios `update-*`, `settings-update-*` and the setup states; [review](review/2026-12-04.md). |
| 28 | Journey: Welcome and DLC | The owner opened the installed app over a finished setup: Welcome and "DLCs and AE" said "Waiting" (10/11) and needed a click each. Their "seen" clicks lived in the WebView's storage, which a new install or `tauri dev` (another origin) doesn't share. | Both come from detection: Welcome is done once clicked or once Sovngarde's copy of the game exists; DLC is done when every Anniversary file is found (or the sealed copy has them), with no click. A new player still starts at Welcome. Scenario `new-install-all-done`; [review](review/2026-12-04.md#welcome-and-dlc-from-detection). |
| 29 | Mod list, Ready | The list could only change with an app release, and nothing checked the Visual C++ runtime that Community Shaders, Crash Logger and other SKSE plugins need: without it they don't load. | The app reads newer published lists (signed) and shows the update on the Ready screen and in the Mod list stage: what it adds, updates and removes, the download size, "What's new", and whether saves keep working. An update that needs a new game is amber and waits for a confirmation switch, with "Open the saves folder". Without the runtime 14.40+, the Mod list stage shows a gold card with "Download from Microsoft" and "Check again", and won't install. Scenarios `modlist-vcruntime*`, `modlist-update*`, `ready-list-*`; [review](review/2026-12-04.md#list-updates-and-the-visual-c-runtime). |
| 30 | Game tab, Game options, Mod list, Ready | The list couldn't carry the settings its mods need (NGIO's grass distance, the trees Tree Wind moves), and a list update gave no hint that a setting had arrived. | A "From the mod list" block in the Game tab and the Game options stage: each list setting with Auto (what Sovngarde picks for this PC) and its choices. The update card names the settings it adds or changes and says where to change them. After the update, the Ready screen points to the Game tab, which scrolls to the block, with a gold "New" mark on each new setting the first time. Scenarios `game-list-options-*`, `ready-list-options-new`, `options-list-settings`; [review](review/2026-12-04.md#list-settings). |
| 31 | Mod list, Ready | Cleaning the game's plugins (decision 0002) added a 5 to 10 minute SSEEdit run to the install, and nothing on screen showed it. The owner asked for a screen. | A "Clean the game's plugins" row after SKSE, shaped like a mod's row: while it runs, "Cleaning", the plugin it is on and "11 of 43 done"; when done, "43 cleaned" or an amber count of the plugins left as they are, with their names. Opened, it lists the 43 plugins with what was removed or restored and the navmeshes left as they are, and credits xEdit with "Support xEdit". The rail says "Cleaning the game's plugins", the stage estimate is 10–30 min, and the update cards say when an update brings a cleaning. Scenarios `modlist-clean-*`; [review](review/2026-12-07.md). |
| 32 | Mods view | The owner asked whether "needs a section" on Sovngarde Clean Masters was theirs to fix: the mods Sovngarde makes sat under the amber "Unsorted". On a maximized window the plugins sat below a long mod list, with empty sides. | Sovngarde's own mods (list settings, cleaned masters, PGPatcher's output) get their own "Made by Sovngarde" group, last, without the flag. From 1440 px, mods and plugins sit side by side in two panes of one height; in a big list each pane scrolls by itself. See [review/2026-12-07.md](review/2026-12-07.md). |
| 33 | Mod list, Ready | PGPatcher on the player's PC (decision 0003) adds a run after the mods, and the owner asked to see it: its current step, the time so far, then the files it patched and any warnings. | A "Patch meshes for the PBR textures" row after the mods, shaped like the cleaning row. While it runs: the phase ("Patching meshes"), PGPatcher's own count ("12,408 of 26,189 meshes") and "26 s so far"; the rail says "Patching meshes with PGPatcher", with no fake fraction. Done: "16,134 files patched" and an amber warning count; opened, the time, the TruePBR entries, the patchers, the plugins, PGPatcher's warnings in its words with "nothing to do", the credit and its GitHub. Stopped: ember, the phase it stopped at, "Try again runs only PGPatcher" and "Open PGPatcher's log", and the stage asks for attention. Out of date after a change in MO2: amber, "Run PGPatcher again"; the Ready screen shows an amber card for both. With list 0.5.0 (23 GB, the cleaning and PGPatcher) the stage estimate is 20–60 min. Scenarios `modlist-pgpatcher-*`, `ready-pgpatcher-*`; [review](review/2026-12-07.md#pgpatcher-row--2026-12-07). |
| 34 | Ready (in-world test) | The owner watched an in-world run where Community Shaders was still compiling while the stops ran; a run after a Community Shaders change could start the tour in the middle of the whole compile. | When its cache is out of date, a start before the tour waits at the main menu until it has compiled. While it runs, "Prepare" stays active and the line says why the tour waits. The result counts that start under "Game starts" with the compile time; a crash in it is a failure with its crash log, and a compile still running after 20 minutes is a point to look at. Scenarios `ready-world-shaders-live`, `ready-world-shaders`, `ready-world-shaders-crash`, `ready-world-shaders-frozen`; [review](review/2026-12-09.md). |
| 35 | Ready (in-world test) | Only the 4 NPCs had pictures, and only when the game stayed in front: a widget with the focus left them without any. The owner had to leave the PC alone during the test. | Every stop has a picture, taken from the game's window whatever is on top of it. The note before the run says other windows are fine, but not to minimize the game. A black picture, or one with the purple of a missing texture, is a point to look at with the picture one click away. Scenario `ready-world-oddpictures`; [review](review/2026-12-22.md). |
| 36 | Ready | The distant world (decision 0004) is made on the player's PC, by four programs, for a long time, and its new plugins can hurt old saves. Nothing on screen said any of it. | A "distant world" card between Play and the checklist: make it, a row for each part with its program, progress, size and time, Cancel, what stopped it, and when it no longer matches the mods. Play and Open Mod Organizer 2 wait while it runs, and say why. When saves would change, the button waits for a switch, with a link to DynDOLOD's own steps. Without .NET Desktop Runtime 10 the card asks for it. Scenarios `ready-distant-*`; [review](review/2026-12-22-distant-world.md). |

## Open findings

| # | Stage | What happened | What it should do |
| --- | --- | --- | --- |
| 10 | Journey rail (pt-BR, 1280×800) | Found in the review for 9: the rail truncates the live phase ("Aguardando comandos no cons…"). English fits. The top bar part is fixed (review for 24): the status pill says "Configurando", the logo subtitle shows from 1536 px, and the six tabs fit on one line. | Fit the Portuguese live phase in the rail at 1280×800 (a shorter phase text, or two lines). |
| 12 | Apply (console method) | After a failed move, a depot that was already moved cannot be resumed: Retry waits for its command again (up to 7 GB downloaded again). The card says so. | Record in the workspace which depots this run moved, so Retry moves only what is left. Steam's log alone cannot tell a depot moved by this run from one moved by an older run. |
| 14 | Journey rail (1280×800) | Found while checking 13: the stage list in the rail is 11 px taller than its space (24 px while a step runs), so it shows a scrollbar for a few pixels. | Fit the 11 stages at 1280×800 (slightly tighter rows), or hide the scrollbar until the list is really cut. |

## Review process

Capture and review the affected states before marking a UI change complete.

### 1. Every state reachable from a URL

Open `pnpm dev` with `?scenario=steam-installing&lang=pt-BR`. The mock in `src/lib/mock.ts` seeds the state
before the first render. Add scenarios to [the catalog](../src/lib/review-scenarios.json) as screens change. A
scenario opens on its journey `stage`, or on another view when it sets `view` (for example `"mods"`). A scenario
about a block lower on the page sets `scroll`, a CSS selector: the screenshot scrolls that block to the top. To
show what a folded row holds, `open` names a `<details>` element to unfold first.

- Skyrim: `skyrim-missing`, `steam-installing` (with progress), `skyrim-found`.
- DLC: `ae-downloading` (x of y), `ae-complete`, `ae-missing`.
- Depots: `depots-qr`, `depots-console`, `depots-steam-app`.
- Apply: `console-waiting` (commands to copy), `console-downloading`, `apply-done`, `apply-failed`.
- One running, done and failed scenario for every other stage, plus `fresh`, `all-done`, `rail-hidden` and
  `new-install-all-done` (a finished setup with no remembered clicks).
- Mods view: `mods-list` (installed list only), `mods-candidate` (list and release candidate), `mods-large`
  (13 sections, about 140 mods, a candidate with four trial mods, one that needs a section, and Sovngarde's own
  mods: search, filters, folded sections and, from 1440 px, the two panes).
- Game options, graphics block: `options-graphics` (RTX, 4K 144 Hz), `options-graphics-amd` (AMD, a 165 Hz monitor
  Windows runs at 60 Hz), `options-graphics-fullscreen`, `options-graphics-custom`, `options-graphics-unknown`
  (no GPU or monitor read) and `options-graphics-candidate` (only the release candidate has Community Shaders).
  The done step (`options-done`) shows the summary card instead.
- Game tab: `game` (RTX, after setup), `game-preset-pending` (Low picked after setup on Ultra), `game-lower`
  (scrolled to the tweaks and adult content), `game-amd`, `game-unknown` and `game-before-setup`. A scenario whose
  id starts with `game`, `settings` or `studio` opens that view with setup finished, unless it ends in
  `-before-setup`; one ending in `-amd` or `-unknown` gets that PC.
- Other views: `settings-app` (Settings) and `studio-tweaks` (INI Studio).
- Mod list: `modlist-vcruntime` (no Visual C++ runtime), `modlist-vcruntime-old` (14.38), `modlist-own-files`
  (the last two mods are the list's own files and a link: a source badge, no Nexus link), `modlist-update` and
  `modlist-update-new-game` (0.2.1 installed, the app offers the bundled list), `modlist-clean-running` (11 of 43
  plugins cleaned, the 12th running), `modlist-clean-details-running` (the same, opened on the plugin list) and
  `modlist-clean-left-done` (two plugins left as they are), `modlist-pgpatcher-running` (PGPatcher patching meshes),
  `modlist-pgpatcher-details-running` (the same, opened), `modlist-pgpatcher-done` (opened, one warning),
  `modlist-pgpatcher-failed` (stopped while loading meshes) and `modlist-pgpatcher-stale` (mods changed in MO2).
  Ready: `ready-list-update`, `ready-list-update-new-game`, `ready-list-needs-app` (a published list for a newer
  app), `ready-pgpatcher-stale` and `ready-pgpatcher-missing` (PGPatcher's last run stopped).
- Updates: `update-ready` (the title bar pill), `update-downloading` (its ring), `update-dialog`,
  `update-dialog-playing` (the game runs, so the update waits), and the Settings card in
  `settings-update-ready`, `settings-update-downloading`, `settings-update-failed` and `settings-update-dev`. Any
  other scenario takes `&update=<phase>` in the URL.
- The setup window (`setup.html`, `pnpm dev` then `/setup.html?...`): see `SETUP_STATES` in
  `scripts/review-shots.mjs` for the query of each state, from `setup-new` to `setup-removed`.

A new stage or state is not done until it has a scenario.

### 2. Screenshots of every scenario

Install Chromium once, then build and capture with Playwright against Vite Preview.

```powershell
pnpm install
pnpm exec playwright install chromium --only-shell
pnpm review:shots
```

The script captures each scenario at **1280×800, 1600×900 and 1920×1080** in **pt-BR and en-US** with reduced
motion. It writes screenshots and an `index.html` contact sheet to the ignored `review/<date>/` directory.
For a targeted pass, use `pnpm review:shots --only console-waiting --out review/console-check`. The setup
window has one size (760×600): after `pnpm build`, run `node scripts/review-shots.mjs --setup --out review/setup`.

### 3. Expert review

An expert UI/UX reviewer looks at every screenshot, not the code: a subagent briefed as a senior product
designer, or the `design:design-critique` skill. It gets the checklist below and, for each scenario, what the
player is trying to do there. It reports findings as:

- **Blocker:** the player can get stuck, is misled, or the gate is wrong (findings 4 and 7).
- **Major:** clearly wrong but usable: off-screen actions, empty voids, English in the PT UI (findings 1, 3, 5, 6).
- **Minor:** polish: spacing, alignment, copy tone.

Use the same [reviewer brief](review/ui-reviewer.md) on every run.

### 4. Definition of done

- Every blocker and major finding is fixed, and the affected scenarios are reviewed again.
- Minor findings are fixed or recorded in the dated review report with the reason.
- The report to the user includes the contact sheet (or the screenshots of the changed stages) and what the
  review found and fixed. Do not call UI work done before this.

## Checklist

Layout

- The primary action is visible without scrolling at 1280×800: directly under the content it acts on, or stuck
  to the bottom of the pane while the page scrolls. Only the whole page scrolls; no scroll areas inside the
  content (the step log, and the Mods view's two panes from 1440 px, are the exceptions).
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
- A block that can appear after the stage has entered (after a click, a connect, a status change) sits under a
  wrapper with its own `initial` / `animate` variant labels. A `StageBlock` that only inherits the stage's
  variants waits for an entrance that already finished and stays invisible. Check such states by triggering
  them in the running page, not only by loading a scenario.
- Text contrast meets WCAG AA; every action works from the keyboard and has a visible focus ring.
