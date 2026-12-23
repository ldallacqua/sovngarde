// The guided journey shown in the UI. Each stage maps to zero or more core
// pipeline steps (crates/core/src/pipeline.rs); UI-only stages (welcome, DLC)
// keep their acknowledgement in localStorage.

import type { StatusReport, StepId, StepStatus } from "./types";

export type StageId =
  | "welcome"
  | "skyrim"
  | "dlc"
  | "copy"
  | "depots"
  | "apply"
  | "mo2"
  | "options"
  | "nexus"
  | "modlist"
  | "ready";

export interface StageDef {
  id: StageId;
  /** Core steps this stage runs, in order. */
  steps: StepId[];
  optional?: boolean;
  /** Rough duration shown to the user. */
  estimate?: string;
}

export const STAGES: StageDef[] = [
  { id: "welcome", steps: [] },
  { id: "skyrim", steps: ["detect"] },
  { id: "dlc", steps: [] },
  { id: "copy", steps: ["stock-copy"], estimate: "3–10 min" },
  { id: "depots", steps: ["downgrade"], estimate: "5–15 min" },
  { id: "apply", steps: ["seal"], estimate: "1–2 min" },
  { id: "mo2", steps: ["mod-organizer"], estimate: "1 min" },
  // Before the mod list: which mods it installs depends on these choices (NSFW, later more).
  { id: "options", steps: ["ini"], estimate: "5 s" },
  { id: "nexus", steps: [] },
  // SKSE is an MO2 mod like the list's mods, so it installs in the same stage. List 0.5.0 downloads 23 GB, then
  // cleans Bethesda's plugins (about 8 min) and runs PGPatcher (about a minute).
  { id: "modlist", steps: ["skse", "modlist"], estimate: "20–60 min" },
  { id: "ready", steps: ["finalize"] },
];

export const STEP_TO_STAGE: Record<StepId, StageId> = {
  detect: "skyrim",
  "stock-copy": "copy",
  downgrade: "depots",
  seal: "apply",
  "mod-organizer": "mo2",
  skse: "modlist",
  modlist: "modlist",
  ini: "options",
  finalize: "ready",
  // Made after setup, from the Ready stage's own card: it isn't one of the stages' steps, so it never holds Play back.
  "distant-world": "ready",
};

export type StageState = "locked" | "available" | "running" | "done" | "failed";

export function stageForStep(step: StepId, status: StatusReport | null): StageId {
  return step === "downgrade" && status?.settings.steamLogin === "steam-console" ? "apply" : STEP_TO_STAGE[step];
}

export function consoleDowngradeState(status: StatusReport, live: Partial<Record<StepId, StepStatus>>) {
  if (status.settings.steamLogin !== "steam-console" || status.stockGame?.isTargetVersion) return null;
  const state = live.downgrade ?? status.steps.find((step) => step.id === "downgrade")?.status;
  return state === "running" || state === "failed" ? state : null;
}

/** The step a stage reports on: the one running, else one that failed, else its last step. */
export function focusStep(def: StageDef, status: StatusReport | null, live: Partial<Record<StepId, StepStatus>>): StepId | undefined {
  if (def.id === "apply" && status && consoleDowngradeState(status, live)) return "downgrade";
  const recorded = (s: StepId) => live[s] ?? status?.steps.find((v) => v.id === s)?.status;
  return def.steps.find((s) => live[s] === "running") ?? def.steps.find((s) => recorded(s) === "failed") ?? def.steps.at(-1);
}

const ACK_KEY = "sovngarde.acknowledged";

export function loadAcknowledged(): Set<StageId> {
  try {
    return new Set(JSON.parse(localStorage.getItem(ACK_KEY) ?? "[]") as StageId[]);
  } catch {
    return new Set();
  }
}

export function saveAcknowledged(ids: Set<StageId>) {
  try {
    localStorage.setItem(ACK_KEY, JSON.stringify([...ids]));
  } catch {
    /* storage unavailable: acknowledgements last for this session only */
  }
}

export function hasAnniversary(status: StatusReport): boolean {
  const files = status.anniversaryFiles;
  return status.sourceGame !== null && status.steamAppFullyInstalled
    && files !== null && files.total > 0 && files.present === files.total;
}

export function isSkyrimInstalling(status: StatusReport): boolean {
  return status.steamApp !== null && !status.steamAppFullyInstalled
    && !(status.settings.gamePathOverride && status.sourceGame);
}

/** Whether a stage's goal is met, judged from the real state on disk. */
export function isStageComplete(id: StageId, status: StatusReport, ack: Set<StageId>, live: Partial<Record<StepId, StepStatus>>): boolean {
  const step = (s: StepId) => live[s] ?? status.steps.find((v) => v.id === s)?.status ?? "pending";
  const finished = (s: StepId) => step(s) === "done" || step(s) === "skipped";
  switch (id) {
    // The acknowledgement lives in the WebView's storage, which a new install or another origin (`tauri dev`)
    // doesn't share, so a Sovngarde copy of the game also counts: that player is past the welcome.
    case "welcome":
      return ack.has("welcome") || status.stockGame !== null;
    case "skyrim":
      return status.stockGame !== null || (status.sourceGame !== null && !isSkyrimInstalling(status));
    // Detected, not clicked: every Anniversary file is there, or the sealed copy already has them.
    case "dlc":
      return hasAnniversary(status)
        || (status.stockGame?.isTargetVersion === true && status.stockManifestFiles !== null);
    case "copy":
      return status.stockGame !== null;
    case "depots":
      return status.stockGame?.isTargetVersion === true;
    case "apply":
      return status.stockManifestFiles !== null && finished("seal");
    case "mo2":
      return status.mo2Configured && status.rootBuilderInstalled && finished("mod-organizer");
    case "nexus":
      return status.settings.nexus !== null;
    // An older list that is whole counts: a newer one is an update the player starts when they choose. A PGPatcher
    // run that never finished doesn't (its patch is missing); one made out of date by changes in MO2 does.
    case "modlist":
      return status.skseInstalled && status.vcRuntime.ok && (status.modlistUpToDate || status.modlistInstalled)
        && status.pgpatcher !== "missing";
    case "options":
      return status.profileReady && finished("ini");
    case "ready":
      return status.ready && finished("finalize");
  }
}

export function stageState(
  def: StageDef,
  status: StatusReport,
  ack: Set<StageId>,
  live: Partial<Record<StepId, StepStatus>>,
): StageState {
  const console = consoleDowngradeState(status, live);
  if (console && def.id === "apply") return console;
  if (console && def.id === "depots") return "available";
  if (def.id === "ready" && (!status.ready || Object.entries(live).some(([step, state]) => step !== "finalize" && step !== "distant-world" && state === "running"))) return "locked";
  const liveStatuses = def.steps.map((s) => live[s]);
  if (liveStatuses.includes("running")) return "running";
  if (isStageComplete(def.id, status, ack, live)) return "done";
  const recorded = def.steps.map((s) => live[s] ?? status.steps.find((v) => v.id === s)?.status);
  if (recorded.includes("failed")) return "failed";
  return "available";
}

/** The first stage that still needs the user. */
export function currentStage(status: StatusReport, ack: Set<StageId>, live: Partial<Record<StepId, StepStatus>>): StageId {
  const next = STAGES.find((s) => !isStageComplete(s.id, status, ack, live))?.id ?? "ready";
  return next === "depots" && consoleDowngradeState(status, live) ? "apply" : next;
}

/** Core steps from `stage` to the end that are not finished yet. */
export function remainingSteps(from: StageId, status: StatusReport, ack: Set<StageId>, live: Partial<Record<StepId, StepStatus>>): StepId[] {
  const start = STAGES.findIndex((s) => s.id === from);
  return STAGES.slice(start)
    .filter((s) => !isStageComplete(s.id, status, ack, live) || s.id === "ready")
    .flatMap((s) => s.steps);
}
