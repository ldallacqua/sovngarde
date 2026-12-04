// The setup window's link to its Rust program (crates/setup): `window.__SETUP_INIT__` describes what to show,
// `window.ipc.postMessage` talks to Rust and `window.__setup.receive` hears back.
//
// Opened in a browser (`pnpm dev`, then /setup.html), a simulator plays the Rust side. Query parameters pick the
// state: ?mode=install|uninstall &state=new|update|same|newer &auto=1 &running=1 &fail=1 &lang=pt-BR
// &screen=progress|done|error|removed (frozen on that screen, for screenshots).

import type { Language } from "@/lib/types";

export type SetupMode = "install" | "uninstall";
export type SetupState = "new" | "update" | "same" | "newer";
export type StepId = "wait" | "files" | "shortcuts" | "register" | "close" | "settings";
export type StepState = "running" | "ok" | "warn";

export interface SetupInit {
  mode: SetupMode;
  state: SetupState;
  /** Started by the app to apply an update: no clicks, reopens the app. */
  auto: boolean;
  lang: Language;
  /** The version inside this setup, or the installed one when uninstalling. */
  version: string;
  installedVersion: string | null;
  dir: string;
  canChangeDir: boolean;
  /** Bytes on disk once installed. */
  size: number;
  appRunning: boolean;
  /** Uninstall: the game folder, which stays. */
  workspace: string | null;
  settingsDir: string | null;
  hasSettings: boolean;
}

export interface InstallResult {
  version: string;
  dir: string;
  desktopShortcut: boolean;
  updatedFrom: string | null;
}

export interface UninstallResult {
  left: string[];
}

export type FromNative =
  | { t: "dir"; dir: string; ok: boolean }
  | { t: "dirCancelled" }
  | { t: "step"; id: StepId; state: StepState; fraction?: number }
  | { t: "done"; ok: true; result: InstallResult & UninstallResult; reopened?: boolean }
  | { t: "done"; ok: false; error: string }
  | { t: "busy" }
  | { t: "appRunning"; running: boolean };

export type ToNative =
  | { t: "ready" }
  | { t: "drag" }
  | { t: "minimize" }
  | { t: "close" }
  | { t: "pickDir"; title: string; start: string }
  | { t: "install"; desktopShortcut: boolean }
  | { t: "uninstall"; deleteSettings: boolean }
  | { t: "open" }
  | { t: "openUrl"; url: string };

declare global {
  interface Window {
    __SETUP_INIT__?: SetupInit;
    __setup?: { receive: (message: FromNative) => void };
    ipc?: { postMessage: (message: string) => void };
  }
}

const query = new URLSearchParams(location.search);
export const isNative = typeof window.ipc?.postMessage === "function";
/** A frozen screen for screenshots (simulator only). */
export const frozenScreen = isNative ? null : query.get("screen");

function simulatedInit(): SetupInit {
  const mode = (query.get("mode") as SetupMode) ?? "install";
  const state = (query.get("state") as SetupState) ?? "new";
  const lang = query.get("lang") === "en-US" ? "en-US" : query.get("lang") === "pt-BR" ? "pt-BR" : navigator.language.startsWith("pt") ? "pt-BR" : "en-US";
  const installedVersion = mode === "uninstall" ? "0.2.0" : state === "new" ? null : state === "update" ? "0.1.0" : state === "same" ? "0.2.0" : "0.3.0";
  return {
    mode,
    state,
    auto: query.get("auto") === "1",
    lang,
    version: "0.2.0",
    installedVersion,
    dir: "C:\\Users\\voce\\AppData\\Local\\Programs\\Sovngarde",
    canChangeDir: mode === "install" && state === "new" && query.get("auto") !== "1",
    size: 31_457_280,
    appRunning: query.get("running") === "1",
    workspace: "C:\\Games\\Sovngarde",
    settingsDir: "C:\\Users\\voce\\AppData\\Roaming\\Sovngarde",
    hasSettings: true,
  };
}

export const init: SetupInit = window.__SETUP_INIT__ ?? simulatedInit();

const listeners = new Set<(message: FromNative) => void>();
window.__setup = { receive: (message) => listeners.forEach((l) => l(message)) };

export function onMessage(listener: (message: FromNative) => void): () => void {
  listeners.add(listener);
  return () => listeners.delete(listener);
}

export function send(message: ToNative) {
  if (isNative) window.ipc!.postMessage(JSON.stringify(message));
  else simulate(message);
}

/* ───────────── Simulator ───────────── */

const wait = (ms: number) => new Promise((r) => setTimeout(r, ms));
const emit = (message: FromNative) => setTimeout(() => window.__setup?.receive(message), 0);
let simulatedRunning = init.appRunning;
if (!isNative && simulatedRunning && !frozenScreen) {
  // The app "closes" after a few seconds.
  setTimeout(() => {
    simulatedRunning = false;
    emit({ t: "appRunning", running: false });
  }, 4000);
}

async function simulate(message: ToNative) {
  const fail = query.get("fail") === "1";
  switch (message.t) {
    case "pickDir":
      await wait(300);
      emit({ t: "dir", dir: "D:\\Games\\Sovngarde", ok: true });
      break;
    case "install": {
      if (init.auto || simulatedRunning) {
        emit({ t: "step", id: "wait", state: "running" });
        await wait(1600);
        emit({ t: "step", id: "wait", state: "ok" });
      }
      for (let f = 0; f <= 1; f += 0.04) {
        emit({ t: "step", id: "files", state: "running", fraction: f });
        await wait(70);
        if (fail && f > 0.5) {
          emit({ t: "done", ok: false, error: "C:\\Users\\voce\\AppData\\Local\\Programs\\Sovngarde\\Sovngarde.exe: Access is denied. (os error 5)" });
          return;
        }
      }
      emit({ t: "step", id: "files", state: "ok" });
      for (const id of ["shortcuts", "register"] as const) {
        emit({ t: "step", id, state: "running" });
        await wait(450);
        emit({ t: "step", id, state: "ok" });
      }
      emit({
        t: "done",
        ok: true,
        reopened: init.auto,
        result: { version: init.version, dir: init.dir, desktopShortcut: message.desktopShortcut, updatedFrom: init.installedVersion, left: [] },
      });
      break;
    }
    case "uninstall": {
      const ids: StepId[] = ["close", "files", ...(message.deleteSettings ? (["settings"] as const) : []), "register"];
      for (const id of ids) {
        emit({ t: "step", id, state: "running" });
        await wait(600);
        if (fail && id === "files") {
          emit({ t: "done", ok: false, error: "C:\\Users\\voce\\AppData\\Local\\Programs\\Sovngarde: The process cannot access the file because it is being used by another process. (os error 32)" });
          return;
        }
        emit({ t: "step", id, state: "ok" });
      }
      emit({ t: "done", ok: true, result: { version: init.version, dir: init.dir, desktopShortcut: false, updatedFrom: null, left: [] } });
      break;
    }
    case "close":
      console.info("[setup simulator] the window would close");
      break;
    default:
      break;
  }
}
