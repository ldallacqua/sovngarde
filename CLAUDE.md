# CLAUDE.md

Read [AGENTS.md](AGENTS.md) — it is the single source of instructions for agents working on this repository.

Quick reminders:

- Logic belongs in `crates/core`; `src-tauri` and `crates/cli` stay thin.
- Never modify the user's Steam install, never delete from the Stock Game (quarantine instead), always back up INIs.
- UI strings go in `src/lib/i18n.ts` in both English and Portuguese.
- Run `cargo test --workspace` and `pnpm build` before calling a change done.
- UI work is not done until every state of every touched screen passes the expert review in
  [docs/UI_REVIEW.md](docs/UI_REVIEW.md). Resolve open blockers and major findings before starting new UI work.
- Adding, updating or removing a mod in `modlist/` follows [docs/curation/README.md](docs/curation/README.md):
  research, lab install, conflict review and test come before the manifest.
- Docs change in the same commit as the behavior they describe ("Docs stay current" in AGENTS.md). Grep the docs
  for every name you changed before calling it done.

To *use* Sovngarde as an MCP server (instead of developing it), see [docs/AI_BRIDGE.md](docs/AI_BRIDGE.md);
this repo's `.mcp.json` registers the CLI server for local development.
