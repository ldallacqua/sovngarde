// Typed client for the Tauri commands in src-tauri/src/lib.rs.
// Outside Tauri (plain `pnpm dev` in a browser) a mock backend is used so the UI
// can be designed and demoed without Skyrim installed.

import type { MockPreview } from "./mock";
import type {
  BridgeInfo,
  ConsoleStatus,
  ModlistStatus,
  Builds,
  FolderId,
  GameTestPhase,
  GameTestReport,
  GraphicsInfo,
  NexusAccount,
  PipelineEvent,
  PlaySession,
  RunFinished,
  Settings,
  StatusReport,
  SteamAction,
  StepId,
  TweakState,
  UpdateBlocker,
  UpdateStatus,
  VerifyReport,
  WorldProgress,
  WorldReport,
} from "./types";

export interface Backend {
  readonly isMock: boolean;
  readonly preview?: MockPreview;
  getStatus(): Promise<StatusReport>;
  saveSettings(settings: Settings): Promise<StatusReport>;
  isRunning(): Promise<boolean>;
  /** `changeSaves`: the player said yes to new distant world plugins on their saves. */
  startSetup(steps: StepId[], changeSaves?: boolean): Promise<void>;
  cancelSetup(): Promise<void>;
  listTweaks(): Promise<TweakState[]>;
  setTweaks(enable: string[], disable: string[]): Promise<TweakState[]>;
  /** The installed list's mods and plugins, and the release candidate's, merged. */
  listBuilds(): Promise<Builds>;
  readIni(file: string): Promise<string>;
  aiContext(): Promise<string>;
  verifyStock(): Promise<VerifyReport>;
  playGame(): Promise<void>;
  /** Play the release candidate: the Curation profile. */
  playCandidate(): Promise<void>;
  /** The startup test: start a build, wait for the main menu, close the game, report. Phases come on onGameTestPhase. */
  testGame(candidate: boolean): Promise<GameTestReport>;
  /** Stop the startup or in-world test: the game closes and the test fails with "Operation cancelled". */
  cancelGameTest(): Promise<void>;
  lastGameTest(candidate: boolean): Promise<GameTestReport | null>;
  /** The in-world test: a throwaway game visits places and shows NPCs, then its save loads. Progress comes on onWorldTestProgress. */
  testWorld(candidate: boolean): Promise<WorldReport>;
  lastWorldTest(candidate: boolean): Promise<WorldReport | null>;
  /** Open the latest in-world test's screenshots folder, or one screenshot in it. */
  openWorldShots(candidate: boolean, file?: string): Promise<void>;
  openMo2(): Promise<void>;
  playSession(): Promise<PlaySession>;
  /** Minimize the window now; exit and close MO2 once the game has quit. */
  quitAfterGame(): Promise<void>;
  cancelQuitAfterGame(): Promise<void>;
  openFolder(which: FolderId): Promise<void>;
  /** Open a log a startup test report names (relative to SKSE's log folder). */
  openGameLog(name: string): Promise<void>;
  openSteam(action: SteamAction): Promise<void>;
  steamConsoleStatus(): Promise<ConsoleStatus>;
  modlistStatus(): Promise<ModlistStatus>;
  openLink(url: string): Promise<void>;
  screenResolution(): Promise<[number, number] | null>;
  /** This PC, what the game will run with these settings, and which profiles have the graphics mods. */
  graphicsInfo(settings: Settings): Promise<GraphicsInfo>;
  /** Game options were opened: the list's new settings are no longer new. */
  markListOptionsSeen(): Promise<StatusReport>;
  /** Windows' advanced display settings, where the monitor's refresh rate is set. */
  openDisplaySettings(): Promise<void>;
  bridgeInfo(): Promise<BridgeInfo>;
  nexusConnect(apiKey: string, shareWithMo2: boolean): Promise<NexusAccount>;
  nexusDisconnect(): Promise<void>;
  pickFolder(title: string): Promise<string | null>;
  /** The self-update's status. Changes come on onUpdate. */
  updateStatus(): Promise<UpdateStatus>;
  /** Check GitHub now (installed app only). */
  updateCheck(): Promise<void>;
  /** Restart into the downloaded update. Returns what has to finish first, or null when the app is closing. */
  updateApply(language: string): Promise<UpdateBlocker | null>;
  onUpdate(handler: (status: UpdateStatus) => void): Promise<() => void>;
  /** A newer list was published and downloaded (checked at start and every 6 h). */
  onListUpdate(handler: () => void): Promise<() => void>;
  onEvent(handler: (event: PipelineEvent) => void): Promise<() => void>;
  onRunFinished(handler: (event: RunFinished) => void): Promise<() => void>;
  /** The window was closed while the game runs through MO2: ask before closing MO2. */
  onCloseRequested(handler: () => void): Promise<() => void>;
  onGameTestPhase(handler: (phase: GameTestPhase) => void): Promise<() => void>;
  onWorldTestProgress(handler: (progress: WorldProgress) => void): Promise<() => void>;
  window: {
    minimize(): Promise<void>;
    toggleMaximize(): Promise<void>;
    close(): Promise<void>;
  };
}

export const isTauri = (): boolean => typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;

async function createTauriBackend(): Promise<Backend> {
  const { invoke } = await import("@tauri-apps/api/core");
  const { listen } = await import("@tauri-apps/api/event");
  const { getCurrentWindow } = await import("@tauri-apps/api/window");
  const dialog = await import("@tauri-apps/plugin-dialog");
  const win = getCurrentWindow();

  return {
    isMock: false,
    getStatus: () => invoke("get_status"),
    saveSettings: (settings) => invoke("save_settings", { settings }),
    isRunning: () => invoke("is_running"),
    startSetup: (steps, changeSaves) => invoke("start_setup", { steps, changeSaves: changeSaves ?? null }),
    cancelSetup: () => invoke("cancel_setup"),
    listTweaks: () => invoke("list_tweaks"),
    setTweaks: (enable, disable) => invoke("set_tweaks", { enable, disable }),
    listBuilds: () => invoke("list_builds"),
    readIni: (file) => invoke("read_ini", { file }),
    aiContext: () => invoke("ai_context"),
    verifyStock: () => invoke("verify_stock"),
    playGame: () => invoke("play_game"),
    playCandidate: () => invoke("play_candidate"),
    testGame: (candidate) => invoke("test_game", { candidate }),
    cancelGameTest: () => invoke("cancel_game_test"),
    lastGameTest: (candidate) => invoke("last_game_test", { candidate }),
    testWorld: (candidate) => invoke("test_world", { candidate }),
    lastWorldTest: (candidate) => invoke("last_world_test", { candidate }),
    openWorldShots: (candidate, file) => invoke("open_world_shots", { candidate, file: file ?? null }),
    openMo2: () => invoke("open_mo2"),
    playSession: () => invoke("play_session"),
    quitAfterGame: () => invoke("quit_after_game"),
    cancelQuitAfterGame: () => invoke("cancel_quit_after_game"),
    openFolder: (which) => invoke("open_folder", { which }),
    openGameLog: (name) => invoke("open_game_log", { name }),
    openSteam: (action) => invoke("open_steam", { action }),
    steamConsoleStatus: () => invoke("steam_console_status"),
    modlistStatus: () => invoke("modlist_status"),
    openLink: (url) => invoke("open_link", { url }),
    screenResolution: () => invoke("screen_resolution"),
    graphicsInfo: (settings) => invoke("graphics_info", { settings }),
    markListOptionsSeen: () => invoke("mark_list_options_seen"),
    openDisplaySettings: () => invoke("open_display_settings"),
    bridgeInfo: () => invoke("bridge_info"),
    nexusConnect: (apiKey, shareWithMo2) => invoke("nexus_connect", { apiKey, shareWithMo2 }),
    nexusDisconnect: () => invoke("nexus_disconnect"),
    pickFolder: async (title) => {
      const picked = await dialog.open({ directory: true, multiple: false, title });
      return typeof picked === "string" ? picked : null;
    },
    updateStatus: () => invoke("update_status"),
    updateCheck: () => invoke("update_check"),
    updateApply: (language) => invoke("update_apply", { language }),
    onUpdate: (handler) => listen<UpdateStatus>("sovngarde://update", (e) => handler(e.payload)),
    onListUpdate: (handler) => listen("sovngarde://list-update", () => handler()),
    onEvent: (handler) => listen<PipelineEvent>("sovngarde://event", (e) => handler(e.payload)),
    onRunFinished: (handler) => listen<RunFinished>("sovngarde://run-finished", (e) => handler(e.payload)),
    onCloseRequested: (handler) => listen("sovngarde://close-requested", () => handler()),
    onGameTestPhase: (handler) => listen<GameTestPhase>("sovngarde://game-test", (e) => handler(e.payload)),
    onWorldTestProgress: (handler) => listen<WorldProgress>("sovngarde://world-test", (e) => handler(e.payload)),
    window: {
      minimize: () => win.minimize(),
      toggleMaximize: () => win.toggleMaximize(),
      close: () => win.close(),
    },
  };
}

let backendPromise: Promise<Backend> | null = null;

export function getBackend(): Promise<Backend> {
  backendPromise ??= isTauri()
    ? createTauriBackend()
    : import("./mock").then((m) => m.createMockBackend());
  return backendPromise;
}
