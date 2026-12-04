#!/usr/bin/env node
// List release helper, used by .github/workflows/modlist.yml. See "Publish a list version" in docs/RELEASING.md.
//
//   node scripts/list-release.mjs check list-v0.3.0     Print the list version; fail unless modlist.toml,
//                                                       modlist/manifest.json and the tag agree.
//   node scripts/list-release.mjs notes 0.3.0 out.md    Write the changelog's section for that version.

import { readFileSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const ROOT = join(dirname(fileURLToPath(import.meta.url)), "..");
const LIST = join(ROOT, "modlist");
const VERSION_RE = /^\d+\.\d+\.\d+$/;

function fail(message) {
  console.error(`list-release: ${message}`);
  process.exit(1);
}

function versions() {
  const toml = readFileSync(join(LIST, "modlist.toml"), "utf8").match(/^version\s*=\s*"([^"]+)"/m)?.[1];
  const manifest = JSON.parse(readFileSync(join(LIST, "manifest.json"), "utf8"));
  if (!toml) fail("modlist.toml has no version");
  if (toml !== manifest.version) fail(`modlist.toml says ${toml}, manifest.json says ${manifest.version}: run modlist build`);
  if (!VERSION_RE.test(toml)) fail(`odd list version: ${toml}`);
  return { version: toml, manifest };
}

function check(tag) {
  const { version, manifest } = versions();
  if (tag !== `list-v${version}`) fail(`the tag ${tag} doesn't match the list version ${version} (expected list-v${version})`);
  if (!manifest.mods.every((mod) => mod.blake3)) fail("every mod needs a BLAKE3 before the list ships: run modlist build --hash");
  console.log(version);
}

function notes(version, out) {
  const changelog = readFileSync(join(LIST, "CHANGELOG.md"), "utf8").replace(/\r\n/g, "\n");
  const start = changelog.search(new RegExp(`^## ${version.replace(/\./g, "\\.")} `, "m"));
  if (start < 0) fail(`CHANGELOG.md has no section for ${version}`);
  const rest = changelog.slice(start);
  const end = rest.slice(3).search(/^## /m);
  const section = (end < 0 ? rest : rest.slice(0, end + 3)).trim();
  const body = section.replace(/^## [^\n]*\n+/, "");
  const title = section.split("\n")[0].replace(/^## /, "");
  // Relative links point into the repository.
  const linked = body.replace(/\]\((?!https?:)([^)]+)\)/g, (_, path) => `](https://github.com/ldallacqua/sovngarde/blob/list-v${version}/modlist/${path})`);
  writeFileSync(out, `**${title}**\n\n${linked}\n`);
}

const [command, ...args] = process.argv.slice(2);
if (command === "check") check(args[0] ?? "");
else if (command === "notes") notes(args[0] ?? fail("which version?"), args[1] ?? fail("where to?"));
else fail("usage: check <tag> | notes <version> <out>");
