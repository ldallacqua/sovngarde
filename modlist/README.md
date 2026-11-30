# The mod list

What Sovngarde installs. The app reads `manifest.json`; people edit the TOML files and the records beside them.

| Path | What |
|---|---|
| `modlist.toml` | The list's name, version, channel and game; the mod order (MO2 priority, lowest first); the plugin load order. |
| `mods/<id>.toml` | One file per mod: the Nexus file, how to install it, and why it's in the list. Comments carry the review notes. |
| `manifest.json` | Built by `sovngarde modlist build`. Never edit it by hand. |
| `CHANGELOG.md` | Every list version: what changed, what the review found, and whether an existing save survives it. |
| `decisions/` | Decision records: choices that shape the list. |
| `research/` | Research notes: the evidence behind choices. |
| `rejected.md` | Mods that were turned down, and when to look again. |

- **How a mod gets in:** [../docs/curation/README.md](../docs/curation/README.md). Research, a lab install, a
  conflict review and a test come before any change here.
- **The file format:** "Manifest format" in [../docs/MODLIST.md](../docs/MODLIST.md).
- **This folder will become its own repository** (see "Assessment" in [../docs/MODLIST.md](../docs/MODLIST.md)).
  Everything in it moves together.
