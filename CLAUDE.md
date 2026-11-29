# CLAUDE.md

Read [AGENTS.md](AGENTS.md) — it is the single source of instructions for agents working on this repository.

Quick reminders:

- Logic belongs in `crates/core`; `src-tauri` and `crates/cli` stay thin.
- Never modify the user's Steam install, never delete from the Stock Game (quarantine instead), always back up INIs.
- UI strings go in `src/lib/i18n.ts` in both English and Portuguese.
- Run `cargo test --workspace` and `pnpm build` before calling a change done.

To *use* Sovngarde as an MCP server (instead of developing it), see [docs/AI_BRIDGE.md](docs/AI_BRIDGE.md);
this repo's `.mcp.json` registers the CLI server for local development.
