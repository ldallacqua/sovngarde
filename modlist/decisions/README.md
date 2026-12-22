# Decision records

Choices that shape the list, one file each. Part of the [curation process](../../docs/curation/README.md).

## When to write one

- A **foundation** is picked or changed: the base bug-fix patch and its version, the renderer, the body, the
  animation framework, a generator.
- A **rule** curators must follow from now on (texture sizes, how patches are placed).
- An **exception** to a rule or to a hard criterion.
- A choice the owner made between real options, that someone would otherwise question later.

A single mod that passes every criterion needs no record. Its TOML comments and changelog entry are enough.

## How

- Copy [0000-template.md](0000-template.md) to `NNNN-short-title.md`, with the next free number.
- **Status:** `proposed` while the owner decides, then `accepted` or `rejected`.
- **Never delete or rewrite an accepted record.** When a decision changes, write a new record, and mark the old one
  `superseded by NNNN`.
- Link the record from the research note, the TOML comments and the changelog entry it affects.
- Give its "Confirmation" a `**Check:**` line for each thing `sovngarde modlist lint` can check. A check that fails
  on an accepted record is an error; on a proposed record, a warning. Rejected and superseded records aren't
  checked. The forms:

  | Check | Holds when |
  |---|---|
  | `` `mod <id>` `` / `` `no-mod <id>` `` | The list has the mod / doesn't. |
  | `` `pin <id> <file id>` `` | The mod pins that Nexus file. |
  | `` `section <id> "<section>"` `` | The mod is in that section. |
  | `` `plugin "<name>"` `` | The load order has the plugin. |
  | `` `loads-before "<plugin>" "<plugin>"` `` | Both are in the load order, the first one earlier. |

  Quotes are needed only around a name with spaces. One check per line: `- **Check:** `pin unofficial-patch 209150``.

## Records

| # | Decision | Status |
|---|---|---|
| [0001](0001-ussep-version.md) | Pin USSEP 4.2.5b, the last version for Skyrim SE 1.5.97 | accepted |
| [0002](0002-clean-official-plugins.md) | Clean Bethesda's dirty plugins on the player's PC, with SSEEdit, into an MO2 mod | accepted |
| [0003](0003-pgpatcher-on-the-players-pc.md) | Run PGPatcher on the player's PC, through MO2, with one output mod per profile | accepted |
| [0004](0004-generate-lod-on-the-players-pc.md) | Generate LOD on the player's PC, with no clicks, each tool into its own output mod | proposed |

## Decided before this folder existed

These were decided on 2026-11-29 and are recorded in [../../docs/MODLIST.md](../../docs/MODLIST.md):

- Skyrim SE 1.5.97 with the Anniversary Edition and all its Creation Club content, loaded through BEES ("Decisions").
- Nexus Premium only, for v1 ("Decisions").
- Files that go next to `SkyrimSE.exe` go through Root Builder, never into the Stock Game ("Constraints").
- The list pins its load order; curators sort with LOOT, and Sovngarde never runs LOOT on players' machines
  ("Load order").
- TOML sources, one file per mod, published as one JSON manifest ("Manifest format").
- An adult-content switch picks adult variants ("Decisions").
