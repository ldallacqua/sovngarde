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

## Records

| # | Decision | Status |
|---|---|---|
| [0001](0001-ussep-version.md) | Pin USSEP 4.2.5b, the last version for Skyrim SE 1.5.97 | accepted |

## Decided before this folder existed

These were decided on 2026-11-29 and are recorded in [../../docs/MODLIST.md](../../docs/MODLIST.md):

- Skyrim SE 1.5.97 with the Anniversary Edition and all its Creation Club content, loaded through BEES ("Decisions").
- Nexus Premium only, for v1 ("Decisions").
- Files that go next to `SkyrimSE.exe` go through Root Builder, never into the Stock Game ("Constraints").
- The list pins its load order; curators sort with LOOT, and Sovngarde never runs LOOT on players' machines
  ("Load order").
- TOML sources, one file per mod, published as one JSON manifest ("Manifest format").
- An adult-content switch picks adult variants ("Decisions").
