// TypeScript mirrors of the Rust types the desktop shell sends over IPC.
// Source of truth: crates/core/src/{events,settings,status,game,steam,tweaks,mo2,snapshot,nexus}.rs
// Keep field names in sync (Rust serializes them in camelCase).

export type StepId =
  | "detect"
  | "stock-copy"
  | "downgrade"
  | "seal"
  | "mod-organizer"
  | "ini"
  | "skse"
  | "modlist"
  | "finalize";

export const STEP_IDS: StepId[] = [
  "detect",
  "stock-copy",
  "downgrade",
  "seal",
  "mod-organizer",
  "ini",
  "skse",
  "modlist",
  "finalize",
];

export type StepStatus = "pending" | "running" | "done" | "skipped" | "failed";
export type LogLevel = "debug" | "info" | "success" | "warn" | "error";

export type ProgressPhase =
  | "console-waiting"
  | "console-downloading"
  | "console-applying"
  | "console-complete"
  | "steam-qr-sign-in"
  | "depot-downloader-console";

export type PipelineEvent =
  | { kind: "log"; step: StepId | null; level: LogLevel; message: string; timestamp: string }
  | { kind: "progress"; step: StepId; fraction: number | null; message: string; progressPhase?: ProgressPhase }
  | { kind: "stepStatus"; step: StepId; status: StepStatus; message: string | null }
  | { kind: "steamQr"; step: StepId; rows: string[] };

export interface RunFinished {
  steps: StepId[];
  ok: boolean;
  cancelled: boolean;
  error: string | null;
}

export type SteamLogin = "steam-console" | "qr" | "username";
export type GraphicsPreset = "Low" | "Medium" | "High" | "Ultra";
export type WindowMode = "fullscreen" | "borderless" | "windowed";
export type Language = "en-US" | "pt-BR";

export interface DisplaySettings {
  width: number | null;
  height: number | null;
  mode: WindowMode;
}

export interface NexusAccount {
  userId: number;
  name: string;
  isPremium: boolean;
  isSupporter: boolean;
  profileUrl: string | null;
  validatedAt: string;
  sharedWithMo2: boolean;
}

export interface Settings {
  workspaceRoot: string;
  gamePathOverride: string | null;
  steamLogin: SteamLogin;
  steamUsername: string | null;
  graphicsPreset: GraphicsPreset;
  display: DisplaySettings;
  allowAdultContent: boolean;
  language: Language | null;
  nexus: NexusAccount | null;
}

export interface GameInstall {
  path: string;
  version: string | null;
  store: "steam" | "manual" | "workspace";
  edition: "special-edition" | "anniversary-edition" | "unknown";
  creationClubPlugins: number;
  hasResourcePack: boolean;
  isTargetVersion: boolean;
  sizeBytes: number;
}

export interface SteamApp {
  appId: number;
  name: string;
  library: string;
  installPath: string;
  buildId: string | null;
  installedDepots: number[];
  stateFlags: number | null;
  bytesDownloaded: number | null;
  bytesToDownload: number | null;
  bytesStaged: number | null;
  bytesToStage: number | null;
}

export interface LayoutPaths {
  root: string;
  stockGame: string;
  mo2: string;
  profile: string;
  stateFile: string;
  aiContextFile: string;
  quarantine: string;
  backups: string;
}

export interface StepView {
  id: StepId;
  title: string;
  status: StepStatus;
  finishedAt: string | null;
  message: string | null;
}

export interface StatusReport {
  appVersion: string;
  targetVersion: string;
  skseVersion: string;
  settings: Settings;
  settingsPath: string;
  paths: LayoutPaths;
  sourceGame: GameInstall | null;
  sourceError: string | null;
  stockGame: GameInstall | null;
  steps: StepView[];
  mo2Installed: boolean;
  mo2Configured: boolean;
  mo2Version: string | null;
  skseInstalled: boolean;
  /** Root Builder, the MO2 plugin that deploys mods' Root/ folders (SKSE's loader) while the game runs. */
  rootBuilderInstalled: boolean;
  rootBuilderVersion: string | null;
  profileReady: boolean;
  /** Version of the curated list compiled into the app. */
  modlistVersion: string | null;
  /** List version recorded as installed. */
  modlistInstalledVersion: string | null;
  modlistUpToDate: boolean;
  stockManifestFiles: number | null;
  quarantined: string[];
  appliedTweaks: string[];
  steamInstalled: boolean;
  steamRunning: boolean;
  steamApp: SteamApp | null;
  steamAppFullyInstalled: boolean;
  anniversaryFiles: { present: number; total: number } | null;
  /** The curation lab's release candidate (`lab::Candidate`): the Curation profile, curators only. */
  candidate: Candidate | null;
  nexusKeyStored: boolean;
  ready: boolean;
}

/** One mod of the curated list (crates/core/src/modlist.rs). */
export type ModState = "installed" | "changed" | "pending";

export interface ModView {
  id: string;
  name: string;
  why: string;
  version: string;
  size: number;
  modId: number;
  fileId: number;
  pageUrl: string;
  state: ModState;
}

export interface ModlistStatus {
  name: string;
  version: string;
  channel: string;
  game: { id: string; version: string; edition: string };
  mods: ModView[];
  plugins: string[];
  totalSize: number;
  downloadSize: number;
  installedVersion: string | null;
  upToDate: boolean;
}

export interface TweakSetting {
  file: string;
  section: string;
  key: string;
  on: string;
  off: string | null;
}

export interface TweakState {
  id: string;
  title: string;
  description: string;
  category: string;
  defaultEnabled: boolean;
  settings: TweakSetting[];
  enabled: boolean;
}

/** What each build loads: the installed list (Default) and the release candidate (Curation), merged (`builds::Builds`). */
export interface Builds {
  /** There is a release candidate. */
  candidate: boolean;
  /** The sections (MO2 separators), highest priority first. Empty when no profile has one. */
  sections: BuildSection[];
  /** MO2 mods, highest priority first (the release candidate's order when there is one). */
  mods: BuildMod[];
  /** DLCs and Creation Club content MO2 lists without managing it. */
  gameContent: number;
  /** Plugins in load order, after the ones the game loads by itself and the Anniversary plugins. */
  plugins: BuildPlugin[];
  /** Anniversary Creation Club plugins every profile enables. */
  anniversaryPlugins: number;
}

export interface BuildSection {
  /** The name MO2 shows for the separator. */
  name: string;
  /** One line on what it holds, from the list's manifest. */
  blurb: string | null;
  inList: boolean;
  inCandidate: boolean;
}

export interface BuildMod {
  name: string;
  version: string | null;
  modId: number | null;
  /** The section it sits in; null: above every separator. */
  section: string | null;
  inList: boolean;
  inCandidate: boolean;
  /** A trial mod of the curation lab. */
  trial: boolean;
}

export interface BuildPlugin {
  name: string;
  /** The mod folder it comes from; null: the game's own. */
  provider: string | null;
  inList: boolean;
  inCandidate: boolean;
  trial: boolean;
}

export interface VerifyReport {
  checked: number;
  missing: string[];
  modified: string[];
  ok: boolean;
}

/** What runs from this workspace (`launch::PlaySession`). */
export interface PlaySession {
  mo2Running: boolean;
  /** The Stock Game's SkyrimSE.exe, or SKSE's loader starting it. */
  gameRunning: boolean;
  /** The MO2 profile the game runs with, or starts with next. */
  profile: string | null;
}

/** The MO2 profile of the release candidate. */
export const CANDIDATE_PROFILE = "Curation";

/** The release candidate (`lab::Candidate`). */
export interface Candidate {
  /** The enabled trial mods, highest MO2 priority first. */
  trial: string[];
}

export interface BridgeInfo {
  executable: string;
  claudeCommand: string;
  mcpJson: string;
  contextFile: string;
}

export type FolderId = "workspace" | "stock" | "mo2" | "profile" | "downloads" | "quarantine" | "backups" | "source";
export type SteamAction =
  | "install"
  | "run"
  | "validate"
  | "console"
  | "store"
  | "anniversary-store"
  | "download-steam";

/** One 1.5.97 depot downloaded through the Steam console (crates/core/src/steam_console.rs). */
/** `moved`: Steam finished it earlier and its files are already in the Stock Game. */
export type ConsoleDepotState = "waiting" | "downloading" | "ready" | "moved" | "failed";

export interface ConsoleDepot {
  depotId: number;
  manifestId: string;
  description: string;
  command: string;
  state: ConsoleDepotState;
  bytes: number;
  totalBytes: number | null;
  files: number | null;
  message: string | null;
  confirmed: boolean;
}

export interface ConsoleStatus {
  steamFound: boolean;
  logFound: boolean;
  depots: ConsoleDepot[];
}
export const PROFILE_INIS = ["Skyrim.ini", "SkyrimPrefs.ini", "SkyrimCustom.ini"] as const;
export type ProfileIni = (typeof PROFILE_INIS)[number];
