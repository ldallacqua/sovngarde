# 0002. Clean Bethesda's dirty plugins on the player's PC, with SSEEdit, into an MO2 mod

- **Status:** accepted (2026-12-05)
- **Date:** 2026-12-05
- **Summary:** The setup cleans the official plugins that LOOT flags as dirty with the pinned SSEEdit's Quick Auto
  Clean, on copies, checks each result against the hash the curator recorded, and puts the cleaned copies in an MO2
  mod. The Stock Game stays vanilla.

## Context

The owner asked on 2026-12-05 that the setup clean these plugins by itself, so the list installs on a clean game.

- **What LOOT flags.** `curate sort` counts 44 of Bethesda's own plugins as dirty: the four masters (`Update.esm`,
  `Dawnguard.esm`, `HearthFires.esm`, `Dragonborn.esm`) and 40 Creation Club plugins. LOOT's yellow flag is a
  CRC its masterlist knows as dirty, with the counts SSEEdit finds: identical-to-master records (ITMs), deleted
  references (UDRs) and deleted navmeshes. `Update.esm` 1.5.97 has 334, 92 and 3; `Dawnguard.esm` 766, 82 and 57.
  The Creation Club plugins have 1 to 275 ITMs and up to 14 UDRs; one (`cckrtsse001_altar.esl`) has 5 deleted
  navmeshes.
- **What cleaning does.** Quick Auto Clean removes the ITMs and turns each deleted reference into a disabled one
  under the ground. It can't fix deleted navmeshes, and it leaves some deleted references it judges unsafe to
  restore. It repeats until a pass finds nothing.
- **The rule so far.** Sovngarde doesn't ship changed copies of other people's files
  ([CONFLICTS.md](../../docs/curation/CONFLICTS.md), "Cleaning"). That rule names the way out: "teach the installer
  to clean it on the player's machine, which isn't built".
- **Where the files come from.** The four masters come from the pinned 1.5.97 depots, so every player has the same
  bytes. The Creation Club plugins come from the player's current Steam copy: the same for everyone today, but a
  Bethesda update can change them.
- **The release and the release candidate share the Stock Game.** Play starts `Default`, "Play release candidate"
  starts `Curation`, and both read the same game folder.

## Options considered

- **Leave them dirty (today).** Nothing to build. ITMs are often harmless, but LOOT keeps warning, and a mod that
  edits a reference a master deleted can crash.
- **Clean inside the Stock Game.** The seal step's hashes and "Verify integrity" would call the files changed. It
  changes the release and the release candidate at once, with no way to test first, and undoing it means restoring
  files there.
- **SSEEdit on the player's PC, into an MO2 mod.** Ships nothing of Bethesda's. SSEEdit is open source and
  already pinned (4.1.5f, from its GitHub release, size and BLAKE3 checked). It costs minutes of setup, and SSEEdit
  is a window program, so every dialog must be handled by code.
- **Binary patches in the list** (original to cleaned, as Wabbajack lists do). Seconds and no SSEEdit, but the list
  would carry bytes taken from Bethesda's files, against "reference, never redistribute".
- **A cleaner of our own.** Re-implementing SSEEdit's comparison is large and risky, and no one would trust its
  output the way they trust SSEEdit's.

## Decision

SSEEdit on the player's PC, into an MO2 mod. It is the only option that cleans without shipping Bethesda's bytes
and without touching the Stock Game. The lab run below shows that the same SSEEdit gives the same bytes every time,
so each result can be checked by hash. The owner said yes on 2026-12-05 ("pode fazer todo o resto"). Built in
`crates/core/src/clean.rs`; the format is "Cleaning" in [docs/MODLIST.md](../../docs/MODLIST.md).

## Consequences

- **Saves:** removing an ITM changes nothing in the game. A deleted reference comes back disabled and under the
  ground. The list version that turns cleaning on says in its changelog whether existing saves are safe; without an
  in-world test on an old save, it says "new game".
- **The manifest:** `modlist.toml` names the plugins to clean, the SSEEdit version, and for each plugin its hash
  before and after. `curate clean` (new) runs the cleaning in the lab and writes them. It leaves out a plugin
  SSEEdit doesn't change (today `cceejsse005-cave.esm`). The hashes hold for one SSEEdit build only: pinning
  another means cleaning again in the lab (`modlist lint` fails until then). The field needs manifest schema 3
  (Sovngarde 0.1.5).
- **The installer:** the `modlist` step, before the mods:
  1. Downloads the pinned SSEEdit into `Tools\SSEEdit`, if it isn't there.
  2. Copies the plugins and their masters into a work folder (the Stock Game is only read).
  3. Runs Quick Auto Clean on each plugin, in load order, minimized, with every dialog handled by code: the
     64-bit question, the "Tip" window (`[Options] ShowTip=0`) and the developer's message are answered in
     SSEEdit's settings first, and a fallback closes the message if it shows. About 6 to 8 minutes for the 44 plugins on the lab PC.
  4. Keeps a result only when its hash matches. A plugin whose original hash doesn't match (Bethesda updated it)
     stays as it is, and the step says so.
  5. Puts the cleaned copies in the MO2 mod "Sovngarde Clean Masters", at the lowest priority, so every list mod
     loads over it. Skipped when the mod already holds the expected hashes.

  The Mod list stage shows the step's progress, one message per plugin. SSEEdit stops being curator-only.
  Problems are warnings: a plugin that can't be cleaned stays as it is, and the install goes on.
- **The release and the release candidate:** the mod is on per profile. `curate clean` turns it on in `Curation`
  first; the owner tests with "Play release candidate" and the startup and in-world tests; the list version that
  names it reaches players with its `list-v*` tag. A later version that drops cleaning removes the mod like any mod
  that leaves the list, and nothing in the Stock Game needs undoing. The `beta` and `stable` channels, when they
  exist, change nothing here.
- **Credit:** the code skips the message in which xEdit's developer asks for support. The step names xEdit and its
  team, with their support links.
- **Other mods:** `Dawnguard.esm` also has wild edits, but LOOT asks for its manual cleaning only when USSEP isn't
  active, and the list has USSEP ([0001](0001-ussep-version.md)). Mods with dirty plugins could use the same step
  later; that is a separate decision per mod.

## Confirmation

- For each plugin, SSEEdit's last pass finds nothing, and the result's hash is the one `curate clean` recorded.
- In the lab, once `Curation` has the mod, `curate sort` flags only the official plugins SSEEdit leaves unchanged
  (today `cceejsse005-cave.esm`). LOOT knows a dirty file by its CRC, so a cleaned copy is no longer flagged.

## Revisit when

- Bethesda updates a Creation Club plugin, and players' hashes stop matching.
- Sovngarde pins another SSEEdit version (the lab records every hash again).
- LOOT's masterlist flags another official plugin, or stops flagging one.
- Sovngarde moves to another game version.

## Evidence

- Lab run, 2026-12-05: see "Lab run" below.
- LOOT's masterlist (downloaded by `curate sort` on 2026-12-05), entries `Update.esm`, `Dawnguard.esm` and the
  Creation Club plugins.
- [xEdit's cleaning guide](https://tes5edit.github.io/docs/7-mod-cleaning-and-error-checking.html)

## Lab run

On 2026-12-05, on the owner's PC, with SSEEdit 4.1.5f (the pinned GitHub release).

- **How.** Two work folders, A and B. Each held copies of the Stock Game's plugins (SSEEdit rewrites these), hard
  links to its BSAs (only read), `Skyrim.ccc` and a `plugins.txt`. Each plugin, in load order, got
  `xTESEdit64.exe -SSE -qac -autoexit -autoload` with `-D:` (the Data folder), `-P:` (plugins.txt) and
  `-C:`, `-B:`, `-T:`, `-S:`, `-R:` (cache, backups, temp, scripts and log in the work folder), started
  minimized, nothing clicked.
- **The developer's message.** It shows once every 14 days and blocks SSEEdit until closed. SSEEdit keeps the date
  in its settings file (named after `plugins.txt`, here `plugins.sseviewsettings`): `[DeveloperMessage]` with
  `LastShownOn` (a Delphi date: days since 1899-12-30) and `Version=4010506` (4.1.5f). With the date in place, the
  message never showed in the 87 runs that followed (44 in B, where it was written before the start; 43 in A,
  where SSEEdit had saved it). Before the settings were known, one click on Close sent as the message opened was
  lost and the run hung; the fallback now retries every half second (click Close, then close the window) and
  closed it after 11 tries, about 5 s.
- **Same bytes every time.** All 44 results have the same hash in A and B.
- **Counts.** For 39 of the 44, SSEEdit's totals match LOOT's. SSEEdit repeats until a pass finds nothing:
  `Dawnguard.esm` took three passes (759, then 7, then 0 ITMs: LOOT's 766). The other five differ, and LOOT's
  counts for them come from other SSEEdit builds (4.0.4, 4.1.5d, 4.1.5q):

  | Plugin | SSEEdit 4.1.5f | LOOT | What SSEEdit says |
  |---|---|---|---|
  | `ccbgssse001-fish.esm` | 3 ITMs, 0 UDRs | 3, 4 | 4 deleted references "can not be undeleted" |
  | `ccbgssse005-goldbrand.esl` | 4 UDRs | 6 | 2 can't be undeleted (a collision marker and a rock blocker) |
  | `ccbgssse067-daedinv.esm` | 117 ITMs | 275 | |
  | `cceejsse005-cave.esm` | nothing | 1 ITM | the file stays as it is, so LOOT still flags it |
  | `Dragonborn.esm` | 82 ITMs | 81 | |

- **Not LOOT's bytes.** LOOT's masterlist gives `Dawnguard.esm` 1.5.97 the CRC 0xADFC1487 after a Quick Auto
  Clean with SSEEdit 4.0.4. Ours is 0xD1B26F5E, with the same counts (766, 82, 57). Different SSEEdit builds write
  different bytes: the hashes belong to one build.
- **Time.** 480 s for the 44 in B, one after another; 350 s for the 43 in A. `Update.esm` takes 136 s (two
  filter passes of about 65 s); the other masters 11 to 28 s; each Creation Club plugin 6 to 11 s, most of it
  SSEEdit starting and loading `Skyrim.esm`.
- **The Stock Game.** `sovngarde verify` afterwards: 188 files, none missing, none changed.
