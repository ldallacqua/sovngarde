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
  | "finalize"
  | "distant-world";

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
  "distant-world",
];

export type StepStatus = "pending" | "running" | "done" | "skipped" | "failed";
export type LogLevel = "debug" | "info" | "success" | "warn" | "error";

export type ProgressPhase =
  | "console-waiting"
  | "console-downloading"
  | "console-applying"
  | "console-complete"
  | "steam-qr-sign-in"
  | "depot-downloader-console"
  | "clean-plugins"
  | "pgpatcher"
  | "lod";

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
/** "Auto": picked from the graphics card's memory (`GraphicsPreset::for_gpu`). */
export type GraphicsPreset = "Auto" | "Low" | "Medium" | "High" | "Ultra";
/** One of the game's own presets: what Auto resolves to. */
export type GamePreset = Exclude<GraphicsPreset, "Auto">;
export type WindowMode = "fullscreen" | "borderless" | "windowed";
export type Language = "en-US" | "pt-BR";

export interface DisplaySettings {
  width: number | null;
  height: number | null;
  mode: WindowMode;
  vsync: boolean;
  /** Frame rate cap; null: automatic (from the refresh rate). */
  fpsLimit: number | null;
}

/** Community Shaders upscaling (crates/core/src/settings.rs). */
export type Upscaler = "auto" | "dlss" | "fsr" | "taa" | "off";
export type UpscaleQuality = "native-aa" | "quality" | "balanced" | "performance" | "ultra-performance";
export type DlssPreset = "default" | "j" | "k" | "l" | "m";

export interface UpscalingSettings {
  upscaler: Upscaler;
  /** null: automatic (from the output resolution). */
  quality: UpscaleQuality | null;
  dlssPreset: DlssPreset;
  frameGeneration: boolean;
}

/** What this PC has (crates/core/src/hardware.rs). */
export interface Monitor {
  width: number;
  height: number;
  refreshRate: number;
  maxRefreshRate: number;
}

export type GpuVendor = "nvidia" | "amd" | "intel" | "other";

export interface Gpu {
  name: string;
  vendor: GpuVendor;
  vramMb: number;
  dlss: boolean;
}

export interface Hardware {
  monitor: Monitor | null;
  gpu: Gpu | null;
}

/** The upscaler Community Shaders ends up using (crates/core/src/graphics.rs). */
export type GraphicsMethod = "dlss" | "fsr" | "taa" | "off";

/** Why the plan differs from what the player asked (`graphics::Note`). */
export type GraphicsNote =
  | { code: "dlss-unavailable"; gpu: string | null }
  | { code: "gpu-unknown" }
  | { code: "frame-gen-fullscreen" }
  | { code: "frame-gen-refresh"; refresh: number; max: number }
  | { code: "refresh-unknown" }
  | { code: "cs-settings-unreadable"; path: string };

/** What Sovngarde writes when it starts the game (`graphics::Plan`). */
export interface GraphicsPlan {
  width: number;
  height: number;
  refreshRate: number | null;
  mode: WindowMode;
  vsync: boolean;
  fpsLimit: number | null;
  method: GraphicsMethod;
  quality: UpscaleQuality | null;
  renderWidth: number;
  renderHeight: number;
  dlssPreset: DlssPreset | null;
  /** Frame generation can run with this plan. */
  frameGeneration: boolean;
  /** The game preset SkyrimPrefs.ini is built from (Auto resolved for the card). */
  preset: GamePreset;
  notes: GraphicsNote[];
}

/** Which graphics mods a profile loads (`graphics::ProfileSupport`). */
export interface ProfileSupport {
  profile: string;
  candidate: boolean;
  displayTweaks: boolean;
  communityShaders: boolean;
  upscaling: boolean;
  /** The preset its SkyrimPrefs.ini uses now; when it isn't the plan's, Play switches it. */
  appliedPreset: GamePreset | null;
}

export interface GraphicsInfo {
  hardware: Hardware;
  plan: GraphicsPlan;
  profiles: ProfileSupport[];
  /** The game preset Auto picks for this card, whichever preset is chosen. */
  autoPreset: GamePreset;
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
  upscaling: UpscalingSettings;
  allowAdultContent: boolean;
  language: Language | null;
  nexus: NexusAccount | null;
  /** The player's choice for each list option, by option id. Missing: Auto. */
  listOptions: Record<string, string>;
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
  /** Version of the curated list the app offers: compiled in, or newer from GitHub (listfeed). */
  modlistVersion: string | null;
  /** List version recorded as installed. */
  modlistInstalledVersion: string | null;
  modlistUpToDate: boolean;
  /** A list is installed and whole, maybe older than the one offered. */
  modlistInstalled: boolean;
  /** The offered list is newer than the installed one. */
  modlistUpdate: ListUpdate | null;
  /** A published list needs a newer Sovngarde. */
  modlistNeedsApp: { version: string; minAppVersion: string } | null;
  /** The installed list's PGPatcher output. null: no list installed, an older one (its update runs PGPatcher), or none to run. */
  pgpatcher: PgPatcherState | null;
  /** The distant world of the installed list. null: the list doesn't make one, or needs an update first. */
  distantWorld: DistantWorldView | null;
  /** The Visual C++ runtime the list's SKSE plugins need (vcruntime::VcRuntime). */
  vcRuntime: VcRuntime;
  /** The list's settings, as Game options show them. */
  listOptions: ListOptionState[];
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

/** listfeed::ListUpdate: what updating to the offered list does. */
export interface ListUpdate {
  version: string;
  from: string;
  /** Saves made on `from` keep working. */
  savesSafe: boolean;
  added: number;
  changed: number;
  removed: number;
  downloadSize: number;
  notesUrl: string;
  /** Settings the update adds to Game options, and settings whose effect it changes. */
  optionsAdded: OptionName[];
  optionsChanged: OptionName[];
  /** Bethesda's plugins the update cleans first (SSEEdit, minutes). 0 when they're already cleaned. */
  cleanPlugins: number;
}

/** listoptions::OptionName */
export interface OptionName {
  id: string;
  name: string;
}

/** A setting the list makes (listoptions::OptionState): Sovngarde picks a choice, the player may pick another. */
export interface ListOptionState {
  id: string;
  name: string;
  why: string;
  /** The automatic choice, unless `presets` names another one for the graphics preset in use. */
  default: string;
  presets: Partial<Record<GamePreset, string>>;
  choices: { id: string; name: string }[];
  /** The player's choice. null: Auto. */
  chosen: string | null;
  /** The last update added or changed it, and Game options haven't been opened since. */
  unseen: boolean;
}

export interface VcRuntime {
  version: string | null;
  minimum: string;
  ok: boolean;
  downloadUrl: string;
}

/** One mod of the curated list (crates/core/src/modlist.rs). */
export type ModState = "installed" | "changed" | "pending";

export interface ModView {
  id: string;
  name: string;
  why: string;
  version: string;
  size: number;
  /** The Nexus mod and file. null: the list's own files, or a file from a link. */
  modId: number | null;
  fileId: number | null;
  /** The mod's Nexus page. null when it isn't a Nexus file. */
  pageUrl: string | null;
  /** Where its files come from: Nexus, a link outside Nexus, or the list's own files. */
  source: "nexus" | "url" | "bundled";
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
  /** Bethesda's plugins the list cleans (clean::view). null: the list cleans none. */
  clean: CleanView | null;
  /** PGPatcher's run after the mods (pgpatcher::view). null: the list doesn't run it. */
  pgpatcher: PgPatcherView | null;
}

/** lod::Step: the distant world's steps, in order. */
export type DistantStep = "grass" | "ground" | "textures" | "objects";

/** lod::world::StepView */
export interface DistantStepView {
  step: DistantStep;
  /** The program that makes it. */
  program: string;
  version: string;
  /** "off": made from the mods as they are, but its mod was turned off. */
  state: "current" | "off" | "stale" | "missing";
  /** lod::Run: the last run that finished. */
  last: { finished: string; seconds: number; files: number; bytes: number; plugins: string[]; worlds: string[] } | null;
}

/** lod::world::View: the distant world (decision 0004). */
export interface DistantWorldView {
  steps: DistantStepView[];
  /** The step under way, or the last one that stopped (`failed` says why). */
  live: { step: DistantStep; started: string; world?: string; count?: [number, number]; failed?: string } | null;
  current: boolean;
  /** No step finished yet: the game shows its own distant world. */
  missing: boolean;
  /** Making it again replaces plugins the player's saves use. */
  changesSaves: boolean;
  downloadSize: number;
  dotnet: { version: string | null; minimum: string; ok: boolean; downloadUrl: string };
}

/** pgpatcher::Phase: where a run is, from PGPatcher's log. */
export type PgPatcherPhase = "starting" | "files" | "meshes" | "patching" | "textures" | "saving";

/** pgpatcher::View: the installed list's PGPatcher, live while the step runs. */
export interface PgPatcherView {
  version: string;
  patchers: string[];
  /** Default's output was made from its mods and load order as they are now. */
  current: boolean;
  /** The run under way, or the last one that stopped (`failed` says why). */
  live: {
    started: string;
    phase: PgPatcherPhase;
    /** PGPatcher's own count in this phase: done, total. */
    count?: [number, number];
    failed?: string;
  } | null;
  /** The last run that finished. */
  last: PgPatcherRun | null;
}

/** pgpatcher::Run: what a run made. */
export interface PgPatcherRun {
  finished: string;
  seconds: number;
  files: number;
  plugins: string[];
  truepbrEntries: number | null;
  warnings: string[];
  errors: string[];
}

/** pgpatcher::OutputState: the installed list's output, for the Ready screen. */
export type PgPatcherState = "current" | "stale" | "missing";

/** clean::CleanView: the list's cleaning of Bethesda's plugins, live while the step runs. */
export interface CleanView {
  sseedit: string;
  /** The cleaning is what the list asks for: the states are final. */
  done: boolean;
  plugins: CleanPluginView[];
}

export type CleanPluginState = "pending" | "working" | "cleaned" | "skipped";
export type CleanSkipReason = "updated" | "missing" | "different" | "sseedit" | "failed";

/** clean::PluginView */
export interface CleanPluginView {
  plugin: string;
  state: CleanPluginState;
  counts?: { removed: number; undeleted: number; navmeshes: number };
  reason?: CleanSkipReason;
  /** The error, for "failed". */
  detail?: string;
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
  /** Sovngarde makes it on this PC (list settings, cleaned masters, PGPatcher's output): it needs no section. */
  own: boolean;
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

/** Where a startup test is (`gametest::Phase`). */
export type GameTestPhase = "launching" | "loading" | "shaders" | "settling" | "closing";
/** How the game's run went (`gametest::Outcome`). */
export type GameTestOutcome = "mainMenu" | "notStarted" | "quitBeforeMenu" | "quitAtMenu" | "noMenu";
export type GameTestVerdict = "passed" | "warnings" | "failed";

/** One SKSE plugin from `skse64.log` (`gametest::PluginLoad`). */
export interface PluginLoad {
  file: string;
  name: string | null;
  loaded: boolean;
  message: string | null;
}

/** An error or warning line in a plugin's log, with how many times it appeared. */
export interface LogIssue {
  log: string;
  level: "error" | "warning";
  text: string;
  count: number;
}

/** Files a startup test's run wrote to MO2's Overwrite, by folder (`gametest::OverwriteGroup`). */
export interface OverwriteGroup {
  path: string;
  new: number;
  changed: number;
  bytes: number;
  /** A cache a mod rebuilds on its own: new files there are expected. */
  cache: boolean;
}

/** A startup test's report (`gametest::Report`). */
export interface GameTestReport {
  build: "list" | "candidate";
  profile: string;
  startedAt: string;
  outcome: GameTestOutcome;
  verdict: GameTestVerdict;
  mainMenuSecs: number | null;
  shadersSecs: number | null;
  settled: boolean;
  forcedClose: boolean;
  totalSecs: number;
  plugins: PluginLoad[];
  issues: LogIssue[];
  crashLogs: string[];
  overwrite: OverwriteGroup[];
}

/** An AutoTest suite (`gametest::world::Suite`). */
export type WorldSuite = "locations" | "npcs";
/** How one stop of the in-world test went (`gametest::world::TestOutcome`). */
export type WorldTestOutcome = "passed" | "crashed" | "frozen" | "notRun";

/** One stop of the in-world test: a place, or an NPC (`gametest::world::WorldTest`). */
export interface WorldTest {
  suite: WorldSuite;
  /** AutoTest's test name. */
  name: string;
  label: string;
  outcome: WorldTestOutcome;
  secs: number | null;
  /** The picture that shows the stop best, in the run's screenshots folder. */
  screenshot: string | null;
  /** The window's pictures during it, oldest first (`gametest::camera`). Reports from before 2026-12-22 have none. */
  pictures?: string[];
}

/** A picture that shows something no place should (`gametest::world::OddPicture`): nothing at all, or the purple of a missing texture. */
export interface OddPicture {
  label: string;
  file: string;
  oddity: "black" | "purple";
}

/** Whether AutoTest's save loads (`gametest::world::SaveLoad`). */
export type WorldSaveLoad = "loaded" | "notSaved" | "notLoaded" | "crashed" | "frozen" | "notRun";
/** One start of the game during the in-world test (`gametest::world::Launch`). */
export interface WorldLaunch {
  start: "newGame" | "loadedSave" | "neither";
  end: "finished" | "crashed" | "frozen" | "notStarted";
  secs: number;
}
/** Why the tour ended before every stop ran (`gametest::world::Halt`). */
export type WorldHalt = "notStarted" | "noTests" | "crashing" | "tooManyLaunches";

/** An in-world test's report (`gametest::world::WorldReport`). */
export interface WorldReport {
  build: "list" | "candidate";
  profile: string;
  startedAt: string;
  verdict: GameTestVerdict;
  totalSecs: number;
  halt: WorldHalt | null;
  /** The start before the tour that stayed at the main menu while Community Shaders compiled its shaders (its cache was out of date). Not one of `launches`. */
  warmUp: WorldLaunch | null;
  /** How long Community Shaders compiled its shaders at the main menu, when it did. */
  shadersSecs: number | null;
  launches: WorldLaunch[];
  tests: WorldTest[];
  saveLoad: WorldSaveLoad;
  /** No screen was on: the NPC stops were left out (without one a screenshot takes minutes and saves nothing). */
  noScreen: boolean;
  /** The run's screenshots folder (kept for the newest runs only). */
  shots: string;
  screenshots: string[];
  oddPictures?: OddPicture[];
  failedPlugins: PluginLoad[];
  crashLogs: string[];
  issues: LogIssue[];
  overwrite: OverwriteGroup[];
  /** Mods the test profile turned off: they open a menu at a new game. */
  disabledMods: string[];
  disabledPlugins: string[];
}

/** Where a running in-world test is (`gametest::world::WorldPhase`). */
export type WorldPhase = "preparing" | "shaders" | "launching" | "loading" | "testing" | "saveLoad" | "closing";
/** A running in-world test's progress (`gametest::world::WorldProgress`). */
export interface WorldProgress {
  phase: WorldPhase;
  done: number;
  total: number;
  /** The stop running now. */
  current: string | null;
  /** Which start of the game this is (1 for the first). */
  launch: number;
}

export interface BridgeInfo {
  executable: string;
  claudeCommand: string;
  mcpJson: string;
  contextFile: string;
}

export type FolderId =
  | "workspace"
  | "stock"
  | "mo2"
  | "profile"
  | "downloads"
  | "quarantine"
  | "backups"
  | "source"
  | "overwrite"
  | "skseLogs"
  | "saves"
  /** PGPatcher's log file, opened in the default app. */
  | "pgpatcherLog";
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

/** Where the app's self-update stands (crates/core/src/update.rs `Phase`). */
export type UpdatePhase = "dev" | "notConfigured" | "idle" | "checking" | "upToDate" | "downloading" | "ready" | "failed";

/** crates/core/src/update.rs `UpdateStatus`. */
export interface UpdateStatus {
  /** The running version. */
  current: string;
  phase: UpdatePhase;
  /** The newer version found, while downloading and once ready. */
  version: string | null;
  notes: string | null;
  /** The notes in Portuguese, when the release has them. */
  notesPt: string | null;
  received: number;
  total: number;
  error: string | null;
  /** The last check that reached GitHub (ISO time). */
  checkedAt: string | null;
}

/** Why "Restart and update" has to wait (src-tauri `UpdateBlocker`). */
export type UpdateBlocker = "run" | "game" | "test";
