#!/usr/bin/env node
// Release helper. See docs/RELEASING.md.
//
//   node scripts/release.mjs version            Print the version; fail if Cargo.toml, tauri.conf.json and
//                                               package.json disagree.
//   node scripts/release.mjs check v0.2.0       Same, and fail unless the tag matches it.
//   node scripts/release.mjs bump 0.2.0         Set the version in all three files (and Cargo.lock).
//   node scripts/release.mjs manifest --setup release/Sovngarde-Setup.exe --out release
//                                               Write latest.json and the release notes from the signed setup.

import { execFileSync } from "node:child_process";
import { existsSync, readFileSync, statSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const ROOT = join(dirname(fileURLToPath(import.meta.url)), "..");
const REPO = "ldallacqua/sovngarde";
const FILES = {
  cargo: join(ROOT, "Cargo.toml"),
  tauri: join(ROOT, "src-tauri", "tauri.conf.json"),
  npm: join(ROOT, "package.json"),
};
const VERSION_RE = /^\d+\.\d+\.\d+(-[0-9A-Za-z.]+)?$/;

function fail(message) {
  console.error(`release: ${message}`);
  process.exit(1);
}

function cargoVersion(text) {
  const section = text.split(/^\[workspace\.package\]\s*$/m)[1]?.split(/^\[/m)[0] ?? "";
  return /^version\s*=\s*"([^"]+)"/m.exec(section)?.[1] ?? null;
}

function versions() {
  return {
    "Cargo.toml": cargoVersion(readFileSync(FILES.cargo, "utf8")),
    "tauri.conf.json": JSON.parse(readFileSync(FILES.tauri, "utf8")).version ?? null,
    "package.json": JSON.parse(readFileSync(FILES.npm, "utf8")).version ?? null,
  };
}

function version() {
  const found = versions();
  const unique = [...new Set(Object.values(found))];
  if (unique.length !== 1 || !unique[0]) {
    fail(`the versions disagree: ${Object.entries(found).map(([f, v]) => `${f} ${v}`).join(", ")}. Run "node scripts/release.mjs bump <version>".`);
  }
  return unique[0];
}

function bump(next) {
  if (!VERSION_RE.test(next ?? "")) fail(`"${next}" is not a version like 0.2.0`);
  const cargo = readFileSync(FILES.cargo, "utf8");
  // The first version line after [workspace.package], before the next section.
  const updated = cargo.replace(/(^\[workspace\.package\][^\n]*\n(?:(?!\[)[^\n]*\n)*?version\s*=\s*)"[^"]+"/m, `$1"${next}"`);
  if (updated === cargo && cargoVersion(cargo) !== next) fail("Cargo.toml has no version in [workspace.package]");
  writeFileSync(FILES.cargo, updated);
  // Change only the version line, so the files keep their formatting.
  for (const file of [FILES.tauri, FILES.npm]) {
    const text = readFileSync(file, "utf8");
    writeFileSync(file, text.replace(/("version"\s*:\s*)"[^"]+"/, `$1"${next}"`));
  }
  try {
    execFileSync("cargo", ["update", "--workspace", "--offline"], { cwd: ROOT, stdio: "ignore" });
  } catch {
    console.warn("release: Cargo.lock updates on the next cargo build");
  }
  console.log(`Sovngarde ${version()}`);
}

function arg(name) {
  const i = process.argv.indexOf(name);
  return i > 0 ? process.argv[i + 1] : undefined;
}

function readNotes(name) {
  const path = join(ROOT, "docs", "releases", name);
  return existsSync(path) ? readFileSync(path, "utf8").trim() : "";
}

function manifest() {
  const v = version();
  const setup = arg("--setup") ?? fail("missing --setup");
  const out = arg("--out") ?? fail("missing --out");
  const sigPath = `${setup}.sig`;
  if (!existsSync(sigPath)) fail(`${sigPath} is missing: sign the setup first (tauri signer sign --app-version ${v})`);
  const notes = readNotes(`${v}.md`);
  if (!notes) fail(`docs/releases/${v}.md is missing: write the release notes first`);
  const notesPt = readNotes(`${v}.pt.md`);
  const latest = {
    version: v,
    notes,
    notesPt,
    pubDate: new Date().toISOString(),
    url: `https://github.com/${REPO}/releases/download/v${v}/Sovngarde-Setup.exe`,
    size: statSync(setup).size,
    signature: readFileSync(sigPath, "utf8").trim(),
  };
  writeFileSync(join(out, "latest.json"), `${JSON.stringify(latest, null, 2)}\n`);
  const body = [notes, notesPt && `### Português\n\n${notesPt}`, "Download **Sovngarde-Setup.exe** and run it. No admin rights needed; installed copies update themselves."]
    .filter(Boolean)
    .join("\n\n");
  writeFileSync(join(out, "release-notes.md"), `${body}\n`);
  console.log(`latest.json: Sovngarde ${v}, ${latest.size} bytes`);
}

const [command, value] = process.argv.slice(2);
switch (command) {
  case "version":
    console.log(version());
    break;
  case "check": {
    const v = version();
    if (value && value !== `v${v}`) fail(`the tag ${value} doesn't match the version ${v} (expected v${v})`);
    console.log(v);
    break;
  }
  case "bump":
    bump(value);
    break;
  case "manifest":
    manifest();
    break;
  default:
    fail("usage: release.mjs version | check <tag> | bump <version> | manifest --setup <exe> --out <dir>");
}
