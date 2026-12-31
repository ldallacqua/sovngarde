<p align="center">
  <img src="public/sovngarde.svg" width="96" alt="Sovngarde emblem" />
</p>

<h1 align="center">Sovngarde</h1>

<p align="center"><b>Skyrim, forged your way.</b><br/>
A fast desktop companion that turns a Steam copy of Skyrim Anniversary Edition into a clean, moddable
<b>1.5.97</b> setup with a portable <b>Mod Organizer 2</b> — and opens a bridge so an AI can help you shape it.</p>

---

## What it does

Sovngarde walks you through a guided journey, and you can watch every action live:

| # | Stage | What happens |
|---|-------|--------------|
| 1 | **Welcome** | What Sovngarde is and what it will (and won't) touch. |
| 2 | **Skyrim SE** | Finds the game through Steam (or a folder you pick). Can open Steam to install it. |
| 3 | **DLCs & AE** | Checks Dawnguard/Hearthfire/Dragonborn and requires the Anniversary Upgrade: all Creation Club content stays in the game. |
| 4 | **Sovngarde copy** | Copies the game to `C:\Games\Sovngarde\Stock Game`. **Your Steam install is never modified.** |
| 5 | **1.5.97 depots** | Downloads the official 1.5.97 depots through the Steam app you already use — **no sign-in**: paste three commands into the Steam console and Sovngarde does the rest. Alternative: DepotDownloader with a QR sign-in, which downloads only what differs. |
| 6 | **Replace & verify** | Confirms `SkyrimSE.exe` is 1.5.97, moves leftover mod files to `Quarantine/` (never deleted; Anniversary content stays), seals a BLAKE3 manifest. |
| 7 | **Mod Organizer 2** | Downloads portable MO2, points it at the Stock Game, creates the `Default` profile with local INIs and saves, and adds the Root Builder plugin. |
| 8 | **Game options** | Graphics preset (Auto picks one for your card), resolution, window mode, upscaling, curated INI tweaks and the NSFW switch. Comes before the mod list because what it installs depends on these choices. All of it stays in the **Game** tab, to change at any time. |
| 9 | **Nexus Mods** | Paste your personal API key (Premium needed for automatic downloads); stored in Windows Credential Manager, optionally shared with MO2. |
| 10 | **Mod list** | Downloads SKSE 2.0.20 and the curated list from Nexus Mods. SKSE goes in as an MO2 mod (Root Builder puts its loader next to the game only while you play); then each mod is installed into MO2 and the list's pinned load order is written. Bethesda's dirty plugins are cleaned, and PGPatcher patches the PBR mods for your load order. Today: Sovngarde Starter 0.8.0, 116 mods (about 23 GB): the engine fixes, Community Shaders, Lumina lighting, PBR landscape, trees, plants and towns, new weathers and water, and what the distant world is made from. |
| 11 | **Ready** | Final checks, then **Play** (MO2 + SKSE). Here you can also make the distant world: grass, ground, trees and mountains that match your mods from far away. It takes about half an hour on a fast PC, more on a slower one. |

Every step is **idempotent** — run it again and it either does nothing or finishes what was left.

## The AI bridge

Sovngarde speaks the [Model Context Protocol](https://modelcontextprotocol.io). Connect Claude Code (or any
MCP client) and it can read your setup, toggle tweaks, edit INIs (always backed up) and run setup steps while
you watch in the app:

```powershell
claude mcp add sovngarde -- "C:\path\to\sovngarde-desktop.exe" mcp
```

See [docs/AI_BRIDGE.md](docs/AI_BRIDGE.md). The repository itself is AI-ready: start with [AGENTS.md](AGENTS.md).

## Install

Download **Sovngarde-Setup.exe** from the [latest release](https://github.com/ldallacqua/sovngarde/releases/latest)
and run it. It installs for your Windows user only, with no admin rights, and adds Sovngarde to the Start menu and
to Installed apps. Sovngarde then checks GitHub each time it starts and downloads updates by itself; **Restart and
update** installs one, or it installs when you close the app. Uninstalling leaves your game folder alone.

Windows may warn on first run because the setup isn't code-signed yet: **More info → Run anyway**.

Publishing a release: [docs/RELEASING.md](docs/RELEASING.md).

## Stack

- **Rust** core (`crates/core`) — all automation, UI-agnostic, unit-tested.
- **Tauri 2** desktop shell (`src-tauri`) — thin IPC layer over the core.
- **CLI + MCP server** (`crates/cli`, binary `sovngarde`).
- **Setup** (`crates/setup`) — a small Rust installer and uninstaller with a WebView window, plus the app's
  self-update (`crates/core/src/update.rs`).
- **React 19 + TypeScript + Tailwind v4 + Motion** UI (`src/`), bilingual **en-US / pt-BR**.

## Develop

Prerequisites: Windows 10/11, [Rust](https://rustup.rs) (stable), Node 22+, [pnpm](https://pnpm.io), and the
[Tauri prerequisites](https://v2.tauri.app/start/prerequisites/) (WebView2 + MSVC build tools).

```powershell
pnpm install
```

```powershell
pnpm app:dev
```

`pnpm app:dev` runs the desktop app with hot reload. `pnpm dev` alone serves the UI in a browser with a
**simulated backend** — handy for design work without Skyrim installed.

```powershell
cargo test --workspace
```

```powershell
pnpm build
```

> **Long paths on Windows:** if the MSVC linker fails because the checkout path is very deep, set
> `CARGO_TARGET_DIR` to a short folder (for example `C:\t\sovngarde`).

CLI examples:

```powershell
cargo run -p sovngarde-cli -- status
```

```powershell
cargo run -p sovngarde-cli -- setup --from mod-organizer
```

## What Sovngarde will never do

- Modify your Steam installation of Skyrim.
- Ask for or see your Steam password (the default route needs no sign-in; DepotDownloader handles its own, and QR login needs no password at all).
- Delete game files — anything removed from the Stock Game goes to `Quarantine/`.
- Write an INI without backing it up first.

## Roadmap

One-button restore to a known-good snapshot (Wabbajack-style), mod lists the AI can install for you, and more —
see [docs/ROADMAP.md](docs/ROADMAP.md).

## License

[MIT](LICENSE), except `crates/loot` (`sovngarde-loot`, a curator-only tool built on LOOT's library), which is
[GPL-3.0-or-later](crates/loot/LICENSE) and is not part of the app. Skyrim is a trademark of Bethesda Softworks; Sovngarde is an unofficial fan tool and ships no
game files. Mod Organizer 2, Root Builder and DepotDownloader are downloaded from their official GitHub releases at
runtime; SKSE64 and the mods in the list come from Nexus Mods with your own account.
