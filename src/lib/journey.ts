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
  // SKSE is an MO2 mod like the list's mods, so it installs in the same stage.
  { id: "modlist", steps: ["skse", "modlist"], estimate: "1–3 min" },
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
};

export type StageState = "locked" | "available" | "running" | "done" | "failed";

/** The step a stage reports on: the one running, else one that failed, else its last step. */
export function focusStep(def: StageDef, status: StatusReport | null, live: Partial<Record<StepId, StepStatus>>): StepId | undefined {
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

/**
 * Sovngarde supports Anniversary Edition only, with all of its Creation Club
 * content (docs/MODLIST.md). The core calls it Anniversary when it finds more
 * than the 4 Creation Club plugins every Special Edition ships with.
 */
export function hasAnniversary(status: StatusReport): boolean {
  return [status.sourceGame, status.stockGame].some((g) => g?.edition === "anniversary-edition");
}

/** Whether a stage's goal is met, judged from the real state on disk. */
export function isStageComplete(id: StageId, status: StatusReport, ack: Set<StageId>, live: Partial<Record<StepId, StepStatus>>): boolean {
  const step = (s: StepId) => live[s] ?? status.steps.find((v) => v.id === s)?.status ?? "pending";
  const finished = (s: StepId) => step(s) === "done" || step(s) === "skipped";
  switch (id) {
    case "welcome":
      return ack.has("welcome");
    case "skyrim":
      return status.sourceGame !== null || status.stockGame !== null;
    case "dlc":
      return hasAnniversary(status) && ack.has("dlc");
    case "copy":
      return status.stockGame !== null;
    case "depots":
      return status.stockGame?.isTargetVersion === true;
    case "apply":
      return status.stockManifestFiles !== null && finished("seal");
    case "mo2":
      return status.mo2Installed && finished("mod-organizer");
    case "nexus":
      return status.settings.nexus !== null;
    case "modlist":
      return status.skseInstalled && status.modlistUpToDate;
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
  const liveStatuses = def.steps.map((s) => live[s]);
  if (liveStatuses.includes("running")) return "running";
  if (isStageComplete(def.id, status, ack, live)) return "done";
  const recorded = def.steps.map((s) => live[s] ?? status.steps.find((v) => v.id === s)?.status);
  if (recorded.includes("failed")) return "failed";
  return "available";
}

/** The first stage that still needs the user. */
export function currentStage(status: StatusReport, ack: Set<StageId>, live: Partial<Record<StepId, StepStatus>>): StageId {
  return STAGES.find((s) => !isStageComplete(s.id, status, ack, live))?.id ?? "ready";
}

/** Core steps from `stage` to the end that are not finished yet. */
export function remainingSteps(from: StageId, status: StatusReport, ack: Set<StageId>, live: Partial<Record<StepId, StepStatus>>): StepId[] {
  const start = STAGES.findIndex((s) => s.id === from);
  return STAGES.slice(start)
    .filter((s) => !isStageComplete(s.id, status, ack, live) || s.id === "ready")
    .flatMap((s) => s.steps);
}
