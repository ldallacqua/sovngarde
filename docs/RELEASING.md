# Releasing Sovngarde

Players get Sovngarde as one file, `Sovngarde-Setup.exe`, from GitHub Releases. Installed copies then update
themselves from the same place. This page is for whoever publishes a release.

## How the pieces fit

| Piece | Where | What it does |
|-------|-------|--------------|
| Setup | `crates/setup` (`sovngarde-setup`) | Installs per user in `%LOCALAPPDATA%\Programs\Sovngarde`, no admin rights. Adds Start menu and desktop shortcuts and an Installed apps entry. Copied as `uninstall.exe`, it uninstalls. Its window is the React page in `src/setup/`. |
| Packer | `crates/setup/src/bin/pack.rs` (`sovngarde-pack`) | Appends the app (`Sovngarde.exe`) and `LICENSE.txt` to the setup as a zstd zip. |
| Updater | `crates/core/src/update.rs` | The installed app reads `latest.json`, downloads a newer setup to `%TEMP%\Sovngarde-Update`, checks its signature and runs it with `--update`. |
| Workflow | `.github/workflows/release.yml` | A `v*` tag builds, packs, signs and publishes the release. |
| Script | `scripts/release.mjs` | Keeps the version in step, writes `latest.json` and the release notes. |

A release has two files:

- `Sovngarde-Setup.exe`.
- `latest.json`: `{ version, notes, notesPt, pubDate, url, size, signature }`. The app reads it from
  `https://github.com/ldallacqua/sovngarde/releases/latest/download/latest.json`, so only the newest full release
  counts. Pre-releases and drafts are never offered.

## The signing key

Updates are signed with a minisign key made by `tauri signer generate`. The public half is compiled into the app
(`crates/core/updater.pub`). The app installs nothing that this key didn't sign, and the signature also covers the
version (`tauri signer sign --app-version`), so an old setup can't be passed off as a new one.

- **Private key:** the owner's PC, `%USERPROFILE%\.sovngarde-release\sovngarde-updater.key` (key ID
  `050BD957D771985F`, made 2026-12-04, no password: the Windows account protects it). Keep a backup somewhere safe
  (a password manager or an encrypted drive). It never goes into the repository or a chat.
- **GitHub secrets:** `TAURI_SIGNING_PRIVATE_KEY` (the private key file's content). Only a key with a password
  also needs `TAURI_SIGNING_PRIVATE_KEY_PASSWORD`; without it, the signer assumes an empty password.
- **If the key is lost**, installed copies can't update any more: players must download the next setup by hand.
  A new key goes into `updater.pub`, and that release is the first one the new key signs.
- **If the key leaks**, make a new one at once and publish a release with it. Copies that already installed it stop
  trusting the old key.

Without a key line in `updater.pub` the app builds fine, says "This build has no update key" in Settings and never
checks.

This key is not Windows code signing. Until the setup is signed with a code signing certificate, Windows
SmartScreen warns on first run ("Windows protected your PC" → More info → Run anyway).

## Publish a release

1. Write the notes: `docs/releases/<version>.md` (English, required) and `docs/releases/<version>.pt.md`
   (Portuguese, optional but expected). Short lines, one change per `- ` line: the app shows them as a list.
2. Set the version everywhere:

   ```powershell
   node scripts/release.mjs bump 0.2.0
   ```

3. Run the checks (`cargo test --workspace`, clippy, `pnpm build`), commit, and push to `main`.
4. Tag and push the tag:

   ```powershell
   git tag -a v0.2.0 -m "Sovngarde 0.2.0"
   ```

   ```powershell
   git push origin v0.2.0
   ```

5. The **Release** workflow checks that the tag matches the version, builds the app and the setup, packs
   `Sovngarde-Setup.exe`, signs it, writes `latest.json` and publishes the release. A tag without the signing
   secrets fails instead of publishing an unsigned release.

Running the workflow by hand (**Actions → Release → Run workflow**) builds the same files and uploads them as a
workflow artifact, without a release. Without the secrets the files are not signed.

## Build a setup locally

```powershell
pnpm build
```

```powershell
pnpm tauri build --no-bundle
```

```powershell
cargo build --release -p sovngarde-setup
```

```powershell
target\release\sovngarde-pack.exe --setup target\release\sovngarde-setup.exe --app target\release\sovngarde-desktop.exe --license LICENSE --out release\Sovngarde-Setup.exe
```

`pnpm build` also builds the setup's page into `dist-setup/`, which the setup embeds. Without it the setup shows
a "UI missing" page and `sovngarde-pack` refuses to pack.

## Test an update without publishing

1. Make a throwaway key: `pnpm tauri signer generate --ci -p "" -w <scratch>\test.key`.
2. Build the app with it: set `SOVNGARDE_UPDATE_PUBKEY` to the content of `test.key.pub` before
   `pnpm tauri build --no-bundle`, then build and pack the setup. Install it.
3. Bump to a higher version, build and pack again, and sign that setup with
   `pnpm tauri signer sign -f <scratch>\test.key --app-version <version> <setup>`.
4. Write a `latest.json` next to it whose `url` is the setup's path.
5. Start the installed app with `SOVNGARDE_UPDATE_URL` set to that `latest.json`. It downloads, verifies, shows
   **Update ready**, and "Restart and update" runs the setup.

Set `SOVNGARDE_CONFIG_DIR` to an empty folder too, so the test doesn't touch your real settings.

## Setup command line

| Command | What it does |
|---------|--------------|
| `Sovngarde-Setup.exe` | The window: install, update, or reinstall. |
| `--silent [--dir <folder>]` | Installs without a window. Logs to `%TEMP%\Sovngarde-Setup.log`. |
| `--update --wait-pid <pid> [--relaunch] [--lang pt-BR]` | What the app runs: waits for it to exit, installs with the window showing progress, reopens it. |
| `--update --silent --wait-pid <pid>` | What the app runs when the player quits with an update ready. |
| `uninstall.exe [--silent]` | Uninstalls, with any update setups the app downloaded. Runs from a copy in `%TEMP%` so it can delete its own folder. |
| `uninstall.exe --delete-settings` | Also deletes the settings, the saved Nexus Mods key and the WebView data. |

The uninstaller never touches the game workspace (`C:\Games\Sovngarde` by default), and it refuses a folder
without `Sovngarde.exe` or `install.json`.
