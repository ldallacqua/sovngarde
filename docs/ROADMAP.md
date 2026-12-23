# Roadmap

## Now (0.1)

- Guided, live journey from Steam install to a playable 1.5.97 + MO2 + SKSE setup.
- Depot download without sign-in through the Steam console (default); QR sign-in with DepotDownloader as the
  delta fallback.
- Sealed BLAKE3 manifest, quarantine instead of delete.
- INI Studio with curated tweaks; Nexus API key in Credential Manager.
- MCP server + `AI_CONTEXT.md`; bilingual UI.
- Live feedback inside each journey stage (no side panel); see "Live feedback" in [DESIGN.md](DESIGN.md).
- Anniversary Edition only: Creation Club content stays in the Stock Game (BEES install comes with the modlist).

## Next

- **Curated modlist (top priority, starts 2026-11-30).** Nolvus-like: Sovngarde installs and updates a signed,
  GitHub-hosted mod manifest, and Play stays inside Sovngarde. Plan: [MODLIST.md](MODLIST.md).
- **Snapshots & one-button restore.** Wabbajack-style: record the modlist (MO2 `modlist.txt`, archives by
  Nexus file id + hash, INI diffs) as a manifest; restore = verify Stock Game against the sealed manifest,
  re-fetch missing archives, rebuild `mods/` and the profile. Evaluate driving the Wabbajack engine
  (`wabbajack-cli`) instead of reimplementing installers.
- **Restore to stock**: put quarantined files back or re-validate against the depots.
- **Depot cache**: keep downloaded 1.5.97 chunks so a second machine/workspace downgrades offline.
- **Curator tools**: CLI and MCP commands for an AI curator. Done: search Nexus, mod facts with recursive
  requirements, file lists, descriptions and file previews, with 1.5.97 flags; downloading one pinned file into
  MO2 with size and MD5 checks; installing in the `Curation` profile with plugin header checks, FOMOD installers
  run with recorded choices (`curate fomod`, `curate install --choices`); sorting it with LOOT's library
  (`sovngarde curate …`; `sovngarde-loot`, curator-only, GPL), with the list's own rules
  (`modlist/loot/userlist.yaml`) and a second sort that must change nothing; placing a mod in the lab (`curate
  place`); file and record overlap reports (`curate conflicts`); SSEEdit's record comparison without a click
  (`curate sseedit`, `curate records`); fixes and water the load order undoes (`curate reverts`); Bethesda's dirty plugins cleaned with SSEEdit, in the lab and on players'
  PCs (`curate clean`, [0002](../modlist/decisions/0002-clean-official-plugins.md)); the lab's order into `modlist.toml` (`curate order`); and the lab against
  the one-click install (`curate diff`); the Wabbajack lists that use a mod (`curate usage`); vanilla asset coverage
  (`curate coverage`); and the list health checks (`modlist lint`). The process they serve: [curation/README.md](curation/README.md)
  ("Tools"). Players' machines never run LOOT. What's still missing: "Curator gaps" below.
- **Signed releases** with auto-update: done in the app (own setup, signed `latest.json`, see
  [RELEASING.md](RELEASING.md)). Next: the first published release, then Windows code signing.

## Curator gaps (mapped 2026-12-05)

What an agent still can't do alone when the owner says "install the lighting mods". Closed on 2026-12-05: the
list's LOOT rules, the second sort, placing a mod, writing the order into `modlist.toml`, comparing the lab with the
one-click install, the Anniversary plugins' order in the lab, LOOT messages Root Builder makes wrong, and a test
that keeps LOOT's masterlist branch on libloot's version. Then: the list's own files in the manifest (`files[]`,
`bundled` mods), files from links (`url`), hidden files (`hide`), optional mods (an option's choice turns them on),
new sections made by `curate place`, `modlist lint`, `curate usage` and `curate coverage`. Sovngarde 0.1.4,
which reads lists that use them (schema 2), is out. Then: Bethesda's dirty plugins, cleaned on the player's PC
(`curate clean`, `[clean]`, schema 3, Sovngarde 0.1.5), and PGPatcher run on the player's PC after the mods
(`curate pgpatcher`, `[pgpatcher]`, schema 4, Sovngarde 0.1.6), and the distant world, made there too
(`curate lod`, `[lod]`, schema 5, decision 0004, Sovngarde 0.1.8).

| Gap | Why it matters | Next step |
|---|---|---|
| SFW/NSFW variants | No adult-only mods can go in. | `when = { nsfw = … }` (MANIFEST.md, "What the manifest can't say yet"). |
| The list's own repository, `beta` and `stable` channels | One channel today. | MANIFEST.md, "Release". |

## Later

- Skyrim VR and Anniversary Edition (1.6.x) targets.
- Shareable "profiles" (modlist + INIs) that a friend can restore with one click.
