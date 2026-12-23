// Global UI state (zustand). The backend is the source of truth; this store
// caches its last status report and folds the live event stream into it.

import { create } from "zustand";
import type { Backend } from "./backend";
import { getBackend } from "./backend";
import { detectLanguage, translator } from "./i18n";
import type { StageId } from "./journey";
import { STAGES, currentStage, hasAnniversary, isStageComplete, loadAcknowledged, saveAcknowledged, stageForStep } from "./journey";
import type {
  GameTestPhase,
  GameTestReport,
  PlaySession,
  ProgressPhase,
  Language,
  LogLevel,
  PipelineEvent,
  Settings,
  StatusReport,
  UpdateBlocker,
  UpdateStatus,
  WorldProgress,
  WorldReport,
  StepId,
  StepStatus,
} from "./types";

export type View = "journey" | "game" | "studio" | "mods" | "bridge" | "settings";

/** The release candidate's startup test: the one running, and the latest report. */
export interface GameTestState {
  running: boolean;
  phase: GameTestPhase | null;
  /** When the running test started (ms since the epoch). */
  startedAt: number | null;
  report: GameTestReport | null;
}

/** The release candidate's in-world test: the one running, and the latest report. */
export interface WorldTestState {
  running: boolean;
  progress: WorldProgress | null;
  /** When the running test started (ms since the epoch). */
  startedAt: number | null;
  report: WorldReport | null;
}

export interface LogEntry {
  id: number;
  step: StepId | null;
  level: LogLevel;
  message: string;
  timestamp: string;
}

export interface Toast {
  id: number;
  kind: "success" | "error" | "info";
  text: string;
}

interface Progress {
  fraction: number | null;
  message: string;
  progressPhase?: ProgressPhase;
}

interface StoreState {
  backend: Backend | null;
  status: StatusReport | null;
  bootError: string | null;
  language: Language;
  view: View;
  stage: StageId;
  /** +1 when moving forward through the journey, -1 backwards (drives transitions). */
  direction: 1 | -1;
  ack: Set<StageId>;
  running: boolean;
  runningStep: StepId | null;
  liveStatus: Partial<Record<StepId, StepStatus>>;
  progress: Partial<Record<StepId, Progress>>;
  qr: { step: StepId; rows: string[] } | null;
  qrSignedIn: boolean;
  log: LogEntry[];
  follow: boolean;
  toasts: Toast[];
  screen: [number, number] | null;
  /** The window was closed while the game runs: ask whether to close Sovngarde after it. */
  closePrompt: boolean;
  /** Sovngarde closes (with MO2) once the game quits. */
  quitPending: boolean;
  /** This workspace's MO2 and game, looked up every few seconds once the setup is ready. */
  session: PlaySession | null;
  /** The player hid the journey rail. It only stays hidden while every stage is done. */
  railHidden: boolean;
  gameTest: GameTestState;
  worldTest: WorldTestState;
  /** The app's self-update (null until the backend answers). */
  update: UpdateStatus | null;
  /** The "update ready" dialog is open. */
  updateDialog: boolean;
  /** "Restart and update" was accepted: the app is closing. */
  updateApplying: boolean;

  init(): Promise<void>;
  refresh(quiet?: boolean): Promise<void>;
  setView(view: View): void;
  goToStage(stage: StageId, fromUser?: boolean): void;
  acknowledge(stage: StageId, advance?: boolean): void;
  run(steps: StepId[], options?: { changeSaves?: boolean }): Promise<void>;
  cancel(): Promise<void>;
  saveSettings(patch: Partial<Settings>): Promise<void>;
  setLanguage(language: Language | null): Promise<void>;
  setFollow(follow: boolean): void;
  /** Resume following the run and jump to the stage that is running. */
  followLive(): void;
  toast(kind: Toast["kind"], text: string): void;
  dismissToast(id: number): void;
  setClosePrompt(open: boolean): void;
  quitAfterGame(): Promise<void>;
  cancelQuit(): Promise<void>;
  pollSession(): Promise<void>;
  setRailHidden(hidden: boolean): void;
  /** Read the release candidate's latest startup test. */
  loadGameTest(): Promise<void>;
  /** Run the release candidate's startup test. */
  startGameTest(): Promise<void>;
  /** Stop the startup or in-world test, whichever runs. */
  cancelGameTest(): Promise<void>;
  /** Read the release candidate's latest in-world test. */
  loadWorldTest(): Promise<void>;
  /** Run the release candidate's in-world test. */
  startWorldTest(): Promise<void>;
  setUpdateDialog(open: boolean): void;
  /** Check GitHub for a newer Sovngarde now. */
  checkForUpdate(): Promise<void>;
  /** Restart into the downloaded update; returns what has to finish first, if anything. */
  applyUpdate(): Promise<UpdateBlocker | null>;
}

let logId = 0;
let toastId = 0;
let refreshTimer: ReturnType<typeof setTimeout> | null = null;
let polling: Promise<void> | null = null;
let settingsRevision = 0;
let statusRequest = 0;
let settingsWrites = Promise.resolve();
let savingSettings = false;
const MAX_LOG = 3000;
/** How often the running MO2 and game are looked up once the setup is ready. */
const SESSION_POLL_MS = 2000;

const stageIndex = (id: StageId) => STAGES.findIndex((s) => s.id === id);

const RAIL_KEY = "sovngarde.railHidden";

function loadRailHidden(): boolean {
  try {
    return localStorage.getItem(RAIL_KEY) === "1";
  } catch {
    return false;
  }
}

export const useStore = create<StoreState>((set, get) => ({
  backend: null,
  status: null,
  bootError: null,
  language: detectLanguage(null),
  view: "journey",
  stage: "welcome",
  direction: 1,
  ack: loadAcknowledged(),
  running: false,
  runningStep: null,
  liveStatus: {},
  progress: {},
  qr: null,
  qrSignedIn: false,
  log: [],
  follow: true,
  toasts: [],
  screen: null,
  closePrompt: false,
  quitPending: false,
  session: null,
  railHidden: loadRailHidden(),
  gameTest: { running: false, phase: null, startedAt: null, report: null },
  worldTest: { running: false, progress: null, startedAt: null, report: null },
  update: null,
  updateDialog: false,
  updateApplying: false,

  async init() {
    try {
      const backend = await getBackend();
      set({ backend });
      await backend.onEvent((event) => handleEvent(event));
      await backend.onCloseRequested(() => set({ closePrompt: true }));
      await backend.onUpdate((update) => set({ update }));
      await backend.onListUpdate(() => void get().refresh(true));
      await backend.onGameTestPhase((phase) => set((s) => ({ gameTest: { ...s.gameTest, phase } })));
      await backend.onWorldTestProgress((progress) => set((s) => ({ worldTest: { ...s.worldTest, progress } })));
      await backend.onRunFinished((finished) => {
        const { toast, runningStep, language } = get();
        set({ running: false, runningStep: null });
        const t = translator(language);
        if (finished.cancelled) toast("info", t("toast.runCancelled"));
        else if (finished.ok) toast("success", t("toast.runDone"));
        else if (language === "pt-BR") toast("error", runningStep ? t(`activity.failed.${runningStep}`) : t("toast.runFailed"));
        else toast("error", finished.error ?? t("toast.runFailed"));
        void get().refresh();
      });
      const [status, running, screen] = await Promise.all([
        backend.getStatus(),
        backend.isRunning(),
        backend.screenResolution().catch(() => null),
      ]);
      const preview = backend.preview;
      const ack = preview?.ack ?? get().ack;
      const runningStep = preview?.runningStep ?? null;
      set({
        status,
        running,
        screen,
        language: detectLanguage(status.settings.language),
        stage: preview?.stage ?? currentStage(status, ack, {}),
        ack,
        runningStep,
        ...(runningStep && { liveStatus: { [runningStep]: "running" } }),
        ...(runningStep && preview?.progress && { progress: { [runningStep]: preview.progress } }),
        ...(preview?.qrRows && { qr: { step: "downgrade", rows: preview.qrRows } }),
        quitPending: preview?.quitPending ?? false,
        ...(preview?.view && { view: preview.view }),
        ...(preview?.updateDialog && { updateDialog: true }),
        ...(preview && { railHidden: preview.railHidden === true }),
        ...(preview?.gameTest && {
          gameTest: { running: true, phase: preview.gameTest.phase, startedAt: Date.now() - preview.gameTest.elapsedSecs * 1000, report: null },
        }),
        ...(preview?.worldTest && {
          worldTest: {
            running: true,
            progress: preview.worldTest.progress,
            startedAt: Date.now() - preview.worldTest.elapsedSecs * 1000,
            report: null,
          },
        }),
      });
      if (status.candidate) {
        void get().loadGameTest();
        void get().loadWorldTest();
      }
      void get().pollSession();
      setInterval(() => void get().pollSession(), SESSION_POLL_MS);
      backend.updateStatus().then((update) => set({ update }), () => undefined);
    } catch (e) {
      set({ bootError: e instanceof Error ? e.message : String(e) });
    }
  },

  async refresh(quiet = false) {
    const backend = get().backend;
    if (!backend || savingSettings) return;
    if (quiet && polling) return polling;
    const revision = settingsRevision;
    const requestId = ++statusRequest;
    const request = (async () => {
      try {
        const status = await backend.getStatus();
        if (requestId === statusRequest && revision === settingsRevision && !savingSettings) set({ status });
      } catch (e) {
        if (!quiet) get().toast("error", e instanceof Error ? e.message : String(e));
      }
    })();
    polling = request;
    await request;
    if (polling === request) polling = null;
  },

  setView(view) {
    set({ view });
  },

  goToStage(stage, fromUser = true) {
    const { stage: current, running, runningStep } = get();
    // Picking another stage by hand during a run pauses "follow live" so the
    // view doesn't jump away from what the user chose to look at; picking the
    // stage that is running resumes it.
    let follow = get().follow;
    if (fromUser && running) {
      if (runningStep && stage === stageForStep(runningStep, get().status)) follow = true;
      else if (stage !== current) follow = false;
    }
    if (stage === current) {
      set({ view: "journey", follow });
      return;
    }
    set({ stage, view: "journey", follow, direction: stageIndex(stage) >= stageIndex(current) ? 1 : -1 });
  },

  acknowledge(stage, advance = true) {
    const { backend, status } = get();
    if (stage === "dlc" && (!status || !hasAnniversary(status))) return;
    const ack = new Set(get().ack);
    ack.add(stage);
    if (!backend?.preview) saveAcknowledged(ack);
    set({ ack });
    if (advance) {
      const next = STAGES[stageIndex(stage) + 1];
      if (next) get().goToStage(next.id, false);
    }
  },

  async run(steps, options) {
    if (savingSettings) await settingsWrites;
    const { backend, running, status } = get();
    if (!backend || !status || running || steps.length === 0) return;
    if (steps.includes("stock-copy") && !status.stockGame?.isTargetVersion && !hasAnniversary(status)) {
      const { ack, liveStatus } = get();
      get().goToStage(isStageComplete("skyrim", status, ack, liveStatus) ? "dlc" : "skyrim", false);
      return;
    }
    const liveStatus = { ...get().liveStatus };
    const progress = { ...get().progress };
    for (const s of steps) {
      liveStatus[s] = "pending";
      delete progress[s];
    }
    if (steps.some((step) => step !== "finalize" && step !== "distant-world") && (liveStatus.finalize ?? status.steps.find((step) => step.id === "finalize")?.status) === "failed") {
      liveStatus.finalize = "pending";
      delete progress.finalize;
    }
    // Each stage shows the log of its step's latest run only.
    const log = get().log.filter((e) => e.step === null || !steps.includes(e.step));
    set({ running: true, liveStatus, progress, log, follow: true, qr: null, qrSignedIn: false });
    try {
      await backend.startSetup(steps, options?.changeSaves);
    } catch (e) {
      set({ running: false });
      get().toast("error", e instanceof Error ? e.message : String(e));
    }
  },

  async cancel() {
    await get().backend?.cancelSetup();
  },

  async saveSettings(patch) {
    const { backend, status } = get();
    if (!backend || !status) return;
    const next: Settings = { ...status.settings, ...patch, display: { ...status.settings.display, ...(patch.display ?? {}) } };
    const revision = ++settingsRevision;
    savingSettings = true;
    const changedWorkspace = next.workspaceRoot !== status.settings.workspaceRoot;
    set({
      status: { ...status, settings: next },
      ...(changedWorkspace && { liveStatus: {}, progress: {}, log: [] }),
    });
    const request = settingsWrites.then(() => backend.saveSettings(next));
    settingsWrites = request.then(() => undefined, () => undefined);
    try {
      const updated = await request;
      if (revision === settingsRevision) set({ status: updated });
    } catch (e) {
      get().toast("error", e instanceof Error ? e.message : String(e));
      if (revision === settingsRevision) {
        savingSettings = false;
        void get().refresh();
      }
    } finally {
      if (revision === settingsRevision) savingSettings = false;
    }
  },

  async setLanguage(language) {
    set({ language: detectLanguage(language) });
    await get().saveSettings({ language });
  },

  setFollow(follow) {
    set({ follow });
  },

  followLive() {
    const { running, runningStep } = get();
    set({ follow: true });
    if (running && runningStep) get().goToStage(stageForStep(runningStep, get().status), false);
  },

  toast(kind, text) {
    const id = ++toastId;
    set({ toasts: [...get().toasts, { id, kind, text }].slice(-4) });
    setTimeout(() => get().dismissToast(id), kind === "error" ? 7000 : 3800);
  },

  dismissToast(id) {
    set({ toasts: get().toasts.filter((t) => t.id !== id) });
  },

  setUpdateDialog(open) {
    if (!open && get().updateApplying) return;
    set({ updateDialog: open });
  },

  async checkForUpdate() {
    try {
      await get().backend?.updateCheck();
    } catch (e) {
      get().toast("error", e instanceof Error ? e.message : String(e));
    }
  },

  async applyUpdate() {
    const { backend, language } = get();
    if (!backend || get().updateApplying) return null;
    set({ updateApplying: true });
    try {
      const blocker = await backend.updateApply(language);
      if (blocker) set({ updateApplying: false });
      return blocker;
    } catch (e) {
      set({ updateApplying: false });
      get().toast("error", e instanceof Error ? e.message : String(e));
      return null;
    }
  },

  setClosePrompt(open) {
    set({ closePrompt: open });
  },

  async quitAfterGame() {
    const backend = get().backend;
    if (!backend) return;
    await backend.quitAfterGame();
    set({ closePrompt: false, quitPending: true });
  },

  async cancelQuit() {
    await get().backend?.cancelQuitAfterGame();
    set({ quitPending: false });
  },

  async pollSession() {
    const { backend, status } = get();
    if (!backend || !status?.ready) return;
    try {
      const session = await backend.playSession();
      const previous = get().session;
      if (
        previous?.gameRunning !== session.gameRunning ||
        previous?.mo2Running !== session.mo2Running ||
        previous?.profile !== session.profile
      ) {
        set({ session });
      }
    } catch {
      /* keep the last answer */
    }
  },

  async loadGameTest() {
    const backend = get().backend;
    if (!backend) return;
    try {
      const report = await backend.lastGameTest(true);
      set((s) => ({ gameTest: { ...s.gameTest, report: s.gameTest.report ?? report } }));
    } catch {
      /* no report to show */
    }
  },

  async startGameTest() {
    const { backend, gameTest, worldTest } = get();
    if (!backend || gameTest.running || worldTest.running) return;
    set({ gameTest: { ...gameTest, running: true, phase: "launching", startedAt: Date.now() } });
    try {
      const report = await backend.testGame(true);
      set({ gameTest: { running: false, phase: null, startedAt: null, report } });
    } catch (e) {
      const message = e instanceof Error ? e.message : String(e);
      set((s) => ({ gameTest: { ...s.gameTest, running: false, phase: null, startedAt: null } }));
      const { toast, language } = get();
      if (message === "Operation cancelled") toast("info", translator(language)("test.cancelled"));
      else toast("error", message);
    }
    void get().pollSession();
  },

  async cancelGameTest() {
    await get().backend?.cancelGameTest();
  },

  async loadWorldTest() {
    const backend = get().backend;
    if (!backend) return;
    try {
      const report = await backend.lastWorldTest(true);
      set((s) => ({ worldTest: { ...s.worldTest, report: s.worldTest.report ?? report } }));
    } catch {
      /* no report to show */
    }
  },

  async startWorldTest() {
    const { backend, gameTest, worldTest } = get();
    if (!backend || gameTest.running || worldTest.running) return;
    set({ worldTest: { ...worldTest, running: true, progress: null, startedAt: Date.now() } });
    try {
      const report = await backend.testWorld(true);
      set({ worldTest: { running: false, progress: null, startedAt: null, report } });
    } catch (e) {
      const message = e instanceof Error ? e.message : String(e);
      set((s) => ({ worldTest: { ...s.worldTest, running: false, progress: null, startedAt: null } }));
      const { toast, language } = get();
      if (message === "Operation cancelled") toast("info", translator(language)("world.cancelled"));
      else toast("error", message);
    }
    void get().pollSession();
  },

  setRailHidden(hidden) {
    if (!get().backend?.preview) {
      try {
        localStorage.setItem(RAIL_KEY, hidden ? "1" : "0");
      } catch {
        /* storage unavailable: the choice lasts for this session */
      }
    }
    set({ railHidden: hidden });
  },
}));

function scheduleRefresh() {
  if (refreshTimer) clearTimeout(refreshTimer);
  refreshTimer = setTimeout(() => void useStore.getState().refresh(), 250);
}

function handleEvent(event: PipelineEvent) {
  const state = useStore.getState();
  switch (event.kind) {
    case "log": {
      const entry: LogEntry = { id: ++logId, step: event.step, level: event.level, message: event.message, timestamp: event.timestamp };
      const log = state.log.length >= MAX_LOG ? [...state.log.slice(-MAX_LOG + 1), entry] : [...state.log, entry];
      useStore.setState({ log });
      break;
    }
    case "progress":
      useStore.setState({ progress: { ...state.progress, [event.step]: { fraction: event.fraction, message: event.message, progressPhase: event.progressPhase } } });
      break;
    case "stepStatus": {
      const liveStatus = { ...state.liveStatus, [event.step]: event.status };
      const patch: Partial<StoreState> = { liveStatus };
      if (event.status === "running") {
        patch.runningStep = event.step;
        // Follow the run forward through the journey (never backwards: a run
        // started on a later stage may re-check an earlier step first).
        const target = stageForStep(event.step, state.status);
        if (state.follow && stageIndex(target) > stageIndex(state.stage)) {
          patch.direction = 1;
          patch.stage = target;
        }
      } else {
        scheduleRefresh();
      }
      if (event.status === "done" || event.status === "skipped") {
        patch.progress = { ...state.progress, [event.step]: { fraction: 1, message: event.message ?? "" } };
      }
      useStore.setState(patch);
      break;
    }
    case "steamQr":
      if (event.rows.length > 0) {
        useStore.setState({ qr: { step: event.step, rows: event.rows }, qrSignedIn: false });
      } else if (state.qr) {
        useStore.setState({ qr: null, qrSignedIn: true });
      }
      break;
  }
}
