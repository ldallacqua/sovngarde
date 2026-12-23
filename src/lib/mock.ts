// Browser-only mock of the desktop backend. It simulates the whole pipeline
// (including the Steam QR sign-in) with realistic timings so the UI can be
// developed and demoed with `pnpm dev`. Never shipped logic: the real work is
// in crates/core.

import skyrimIni from "../../crates/core/data/templates/Skyrim.ini?raw";
import prefsIni from "../../crates/core/data/templates/SkyrimPrefs.ini?raw";
import tweakCatalog from "../../crates/core/data/ini-tweaks.json";
import modlistManifest from "../../modlist/manifest.json";
import { largeBuilds, mockBuilds, nexusOf } from "./mockBuilds";
import { MOCK_HARDWARE, MOCK_PROFILES, mockGraphicsInfo, resolvePreset } from "./mockGraphics";
import type { Backend } from "./backend";
import { STAGES, type StageId } from "./journey";
import reviewScenarios from "./review-scenarios.json";
import type {
  ConsoleDepot,
  DistantStep,
  DistantWorldView,
  GameTestPhase,
  GameTestReport,
  ProgressPhase,
  GameInstall,
  GamePreset,
  Language,
  ListOptionState,
  LogLevel,
  ListUpdate,
  Builds,
  ModView,
  CleanPluginView,
  ModlistStatus,
  PgPatcherPhase,
  PgPatcherRun,
  PgPatcherView,
  PipelineEvent,
  RunFinished,
  Settings,
  StatusReport,
  StepId,
  StepStatus,
  TweakState,
  UpdatePhase,
  UpdateStatus,
  WorldProgress,
  WorldReport,
  WorldTest,
} from "./types";
import { CANDIDATE_PROFILE, STEP_IDS } from "./types";
import { formatBytes } from "./format";

const STEP_TITLES: Record<StepId, string> = {
  detect: "Detect Skyrim",
  "stock-copy": "Create Stock Game copy",
  downgrade: "Download the 1.5.97 depots",
  seal: "Verify & seal the 1.5.97 game",
  "mod-organizer": "Install Mod Organizer 2",
  skse: "Install SKSE64",
  modlist: "Install the mod list",
  ini: "Configure INIs",
  finalize: "Final checks",
  "distant-world": "Make the distant world",
};

const GB = 1024 ** 3;
const SOURCE_PATH = "C:\\Program Files (x86)\\Steam\\steamapps\\common\\Skyrim Special Edition";
/** Same text as `ANNIVERSARY_REQUIRED` in crates/core/src/constants.rs. */
const ANNIVERSARY_REQUIRED =
  "Sovngarde needs Skyrim Anniversary Edition, and the Anniversary Upgrade content was not found in the game folder. Get the Anniversary Upgrade on Steam, start the game once so Steam downloads all of its content, then run this step again.";

const sleep = (ms: number) => new Promise((r) => setTimeout(r, ms));
const now = () => new Date().toLocaleTimeString("en-GB", { hour12: false });

type Tweak = Omit<TweakState, "enabled">;

/** Generates a plausible QR-looking console block ("██" = module), 29×29. */
function fakeQrRows(seed: number): string[] {
  const n = 29;
  let s = seed;
  const rand = () => ((s = (s * 1103515245 + 12345) & 0x7fffffff) / 0x7fffffff);
  const grid = Array.from({ length: n }, () => Array.from({ length: n }, () => rand() > 0.52));
  const finder = (ox: number, oy: number) => {
    for (let y = -1; y < 8; y++)
      for (let x = -1; x < 8; x++) {
        const gx = ox + x;
        const gy = oy + y;
        if (gx < 0 || gy < 0 || gx >= n || gy >= n) continue;
        const ring = Math.max(Math.abs(x - 3), Math.abs(y - 3));
        grid[gy]![gx] = x >= 0 && y >= 0 && x < 7 && y < 7 && ring !== 2;
      }
  };
  finder(0, 0);
  finder(n - 7, 0);
  finder(0, n - 7);
  for (let i = 8; i < n - 8; i++) {
    grid[6]![i] = i % 2 === 0;
    grid[i]![6] = i % 2 === 0;
  }
  return grid.map((row) => row.map((on) => (on ? "██" : "  ")).join(""));
}

export interface MockPreview {
  id: string;
  stage: StageId;
  ack: Set<StageId>;
  runningStep: StepId | null;
  progress: { fraction: number | null; message: string; progressPhase?: ProgressPhase } | null;
  qrRows: string[] | null;
  /** "Close when I quit the game" was chosen. */
  quitPending: boolean;
  /** The view the scenario opens on (the journey by default). */
  view?: "journey" | "game" | "studio" | "mods" | "bridge" | "settings";
  /** The journey rail starts hidden. */
  railHidden?: boolean;
  /** A startup test is running, in this phase, started this long ago. */
  gameTest?: { phase: GameTestPhase; elapsedSecs: number };
  /** An in-world test is running, this far along, started this long ago. */
  worldTest?: { progress: WorldProgress; elapsedSecs: number };
  /** The "update ready" dialog starts open. */
  updateDialog?: boolean;
}

const UPDATE_NOTES = [
  "- Sovngarde now installs, updates and uninstalls itself, with no admin rights.",
  "- Updates download in the background and install when you restart.",
  "- FOMOD installers with many pages keep your choices when you go back.",
  "- The mod list's load order is checked by LOOT before every release.",
].join("\n");
const UPDATE_NOTES_PT = [
  "- O Sovngarde agora se instala, se atualiza e se desinstala sozinho, sem precisar de administrador.",
  "- As atualizações baixam em segundo plano e instalam quando você reinicia.",
  "- Instaladores FOMOD com muitas páginas guardam suas escolhas quando você volta.",
  "- A ordem de carregamento da lista passa pelo LOOT antes de cada versão.",
].join("\n");

/** The self-update's status in a preview: `update-*` scenarios, or `?update=ready|downloading|failed|checking|dev|notConfigured`. */
function mockUpdate(phase: UpdatePhase | null): UpdateStatus {
  const base: UpdateStatus = {
    current: "0.1.0",
    phase: "upToDate",
    version: null,
    notes: null,
    notesPt: null,
    received: 0,
    total: 0,
    error: null,
    checkedAt: new Date(Date.now() - 12 * 60_000).toISOString(),
  };
  const size = 31_457_280;
  switch (phase) {
    case "ready":
      return { ...base, phase, version: "0.2.0", notes: UPDATE_NOTES, notesPt: UPDATE_NOTES_PT, received: size, total: size };
    case "downloading":
      return { ...base, phase, version: "0.2.0", notes: UPDATE_NOTES, notesPt: UPDATE_NOTES_PT, received: Math.round(size * 0.62), total: size };
    case "failed":
      return {
        ...base,
        phase,
        error: "Network error: https://github.com/ldallacqua/sovngarde/releases/latest/download/latest.json: Connection Failed: Connect error: connection timed out",
      };
    case "checking":
    case "idle":
      return { ...base, phase: "checking", checkedAt: null };
    case "dev":
    case "notConfigured":
      return { ...base, phase, checkedAt: null };
    default:
      return base;
  }
}

const VC_MINIMUM = "14.40";
const VC_URL = "https://aka.ms/vs/17/release/vc_redist.x64.exe";
/** The mods list 0.2.1 had: what an update scenario starts from. */
const OLD_LIST_MODS = ["address-library", "bees", "bees-scripts", "unofficial-patch", "skyui", "alternate-start-lal"];

/** SSEEdit 4.1.5f's counts in the lab (2026-12-05): records removed, references undeleted, navmeshes left. */
const CLEAN_COUNTS: Record<string, [number, number, number]> = {
  "Update.esm": [334, 92, 3], "Dawnguard.esm": [766, 82, 57], "HearthFires.esm": [221, 11, 5], "Dragonborn.esm": [82, 8, 1],
  "ccBGSSSE003-Zombies.esl": [1, 0, 0], "ccBGSSSE004-RuinsEdge.esl": [2, 0, 0], "ccQDRSSE001-SurvivalMode.esl": [1, 0, 0],
  "ccTWBSSE001-PuzzleDungeon.esm": [8, 1, 0], "ccEEJSSE001-Hstead.esm": [1, 0, 0], "ccBGSSSE018-Shadowrend.esl": [1, 0, 0],
  "ccEDHSSE001-NorJewel.esl": [8, 0, 0], "ccVSVSSE002-Pets.esl": [0, 8, 0], "ccBGSSSE034-MntUni.esl": [26, 0, 0],
  "ccBGSSSE045-Hasedoki.esl": [6, 0, 0], "ccBGSSSE008-Wraithguard.esl": [20, 0, 0], "ccFFBSSE001-ImperialDragon.esl": [6, 0, 0],
  "ccMTYSSE002-VE.esl": [11, 0, 0], "ccBGSSSE043-CrossElv.esl": [0, 4, 0], "ccBGSSSE016-Umbra.esm": [0, 10, 0],
  "ccBGSSSE031-AdvCyrus.esm": [11, 0, 0], "ccBGSSSE040-AdvObGobs.esl": [1, 4, 0], "ccBGSSSE050-BA_Daedric.esl": [2, 0, 0],
  "ccBGSSSE059-BA_Dragonplate.esl": [4, 0, 0], "ccBGSSSE061-BA_Dwarven.esl": [3, 0, 0], "ccPEWSSE002-ArmsOfChaos.esl": [9, 0, 0],
  "ccBGSSSE041-NetchLeather.esl": [3, 0, 0], "ccEDHSSE002-SplKntSet.esl": [11, 0, 0], "ccBGSSSE062-BA_DwarvenMail.esl": [1, 0, 0],
  "ccBGSSSE060-BA_Dragonscale.esl": [2, 0, 0], "ccBGSSSE051-BA_DaedricMail.esl": [3, 0, 0], "ccBGSSSE057-BA_Stalhrim.esl": [1, 0, 0],
  "ccVSVSSE003-NecroArts.esl": [0, 1, 0], "ccBGSSSE025-AdvDSGS.esm": [3, 0, 0], "ccRMSSSE001-NecroHouse.esl": [7, 4, 0],
  "ccEEJSSE004-Hall.esl": [5, 0, 0], "ccasvsse001-almsivi.esm": [1, 0, 0], "ccbgssse001-fish.esm": [3, 0, 0],
  "ccbgssse005-goldbrand.esl": [0, 4, 0], "ccbgssse038-bowofshadows.esl": [1, 0, 0], "ccbgssse067-daedinv.esm": [117, 0, 0],
  "ccedhsse003-redguard.esl": [3, 0, 0], "cckrtsse001_altar.esl": [10, 12, 5], "ccvsvsse004-beafarmer.esl": [2, 14, 0],
};
const CLEAN_PLUGINS = modlistManifest.clean?.plugins.map((p) => p.plugin) ?? [];

/** The list's `pgpatcher` (schema 4). The lists before it ran none; the mock runs it anyway, for the review. */
const PG_SPEC = (modlistManifest as { pgpatcher?: { version: string; patchers: string[] } }).pgpatcher ?? {
  version: "2.5.0",
  patchers: ["truepbr", "parallax", "complex-material", "parallax-to-cm", "fix-sss", "hair-flow-map"],
};
/** PGPATCHER_VERSION: the one this app runs. */
const PG_VERSION = "2.5.0";
/** PGPatcher's phases with its own counts from the lab run of decision 0003, and the mock's pace. */
const PG_PHASES: [PgPatcherPhase, string, number | null, number][] = [
  ["files", "Populating mods", null, 900],
  ["meshes", "Loading NIFs", 27840, 2400],
  ["patching", "Mesh Patcher", 26189, 2800],
  ["textures", "Texture Patcher", 45625, 1600],
  ["saving", "Saving Plugins", null, 900],
];

/** The lab run of decision 0003, as pgpatcher::Run reports it. */
function pgRun(finished: string): PgPatcherRun {
  return {
    finished,
    seconds: 44,
    files: 16134,
    plugins: ["PGPatcher.esp", "PG_1.esp"],
    truepbrEntries: 2478,
    warnings: ["File sound\\voice\\dragonborn.esm\\dlc2maleuniquestorn\\dlc2mq05__0003c745_1 .fuz in BSA Skyrim - Voices_en0.bsa contains non-ascii characters"],
    errors: [],
  };
}

/** A time `secs` seconds ago, for a run under way. */
const DOTNET_URL = "https://aka.ms/dotnet/10.0/windowsdesktop-runtime-win-x64.exe";

/** What each step of the distant world made on the lab's PC: program, version, seconds, bytes and files. */
const DISTANT_STEPS: [DistantStep, string, string, number, number, number][] = [
  ["grass", "FasterNGIO", "1.6", 12, 383_000_000, 6657],
  ["ground", "xLODGen", "132", 683, 2_580_000_000, 20835],
  ["textures", "TexGen", "3.00-222", 166, 1_930_000_000, 7316],
  ["objects", "DynDOLOD", "3.00-222", 858, 7_410_000_000, 1996],
];

const DISTANT_WORLDS = ["Tamriel", "MarkarthWorld", "Blackreach", "SkuldafnWorld", "DeepwoodRedoubtWorld", "Sovngarde", "DLC01FalmerValley", "DLC2SolstheimWorld"];

/** A review scenario's distant world, as lod::world::view reports it. Only those: the bundled list makes none yet. */
function distantWorld(id: string | undefined): DistantWorldView | null {
  if (!id?.startsWith("ready-distant-")) return null;
  const kind = id.slice("ready-distant-".length);
  // Steps finished, and how the others stand.
  const finished = kind === "running" || kind === "failed" ? 1 : kind === "patching-running" ? 2 : kind === "preparing-running" || kind === "missing" || kind === "runtime" ? 0 : 4;
  const old = kind.startsWith("stale");
  return {
    steps: DISTANT_STEPS.map(([step, program, version, seconds, bytes, files], i) => ({
      step, program, version,
      state: i >= finished ? "missing" : old && i > 0 ? "stale" : "current",
      last: i >= finished ? null : {
        finished: "2026-12-22T22:59:00Z", seconds, files, bytes,
        plugins: step === "objects" ? ["DynDOLOD.esm", "DynDOLOD.esp", "Occlusion.esp"] : [], worlds: DISTANT_WORLDS,
      },
    })),
    live: kind === "running" ? { step: "ground", started: secondsAgo(312), world: "DeepwoodRedoubtWorld", count: [5, 15] }
      : kind === "failed" ? {
        step: "ground", started: secondsAgo(700), world: "Blackreach", count: [3, 15],
        failed: "xLODGen closed before it finished. Its log: C:\\Games\\Sovngarde\\Tools\\xLODGen\\Logs\\SSELODGen_log.txt",
      } : null,
    current: finished === 4 && !old,
    missing: finished === 0,
    changesSaves: kind === "stale-saves",
    downloadSize: finished === 0 ? 72_814_196 : 0,
    dotnet: { version: kind === "runtime" ? "8.0.22" : "10.0.1", minimum: "10.0", ok: kind !== "runtime", downloadUrl: DOTNET_URL },
  };
}

const secondsAgo = (secs: number) => new Date(Date.now() - secs * 1000).toISOString();

/** A cleaned plugin as clean::PluginView reports it. */
function cleanedView(plugin: string): CleanPluginView {
  const [removed, undeleted, navmeshes] = CLEAN_COUNTS[plugin] ?? [1, 0, 0];
  return { plugin, state: "cleaned", counts: { removed, undeleted, navmeshes } };
}

/** The in-world test's stops, as in gametest::world::TOUR. */
const WORLD_TOUR: [WorldTest["suite"], string, string][] = [
  ["locations", "Tamriel/4/-12", "Riverwood"],
  ["locations", "Tamriel/5/-10", "Riverwood bridge"],
  ["locations", "Tamriel/4/-3", "Whiterun outskirts"],
  ["locations", "RiverwoodSleepingGiantInn", "Sleeping Giant Inn"],
  ["locations", "WhiterunBanneredMare", "The Bannered Mare"],
  ["locations", "WhiterunDragonsreach", "Dragonsreach"],
  ["locations", "BleakFallsBarrow01", "Bleak Falls Barrow"],
  ["locations", "HighHrothgar", "High Hrothgar"],
  ["locations", "SolitudeBluePalace", "Blue Palace"],
  ["locations", "WindhelmPalaceoftheKings", "Palace of the Kings"],
  ["locations", "RiftenBeeandBarb", "The Bee and Barb"],
  ["locations", "MarkarthUnderstoneKeep", "Understone Keep"],
  ["npcs", "Skyrim.esm/666766", "Lydia"],
  ["npcs", "Skyrim.esm/80801", "Belethor"],
  ["npcs", "Skyrim.esm/82253", "Ulfric Stormcloak"],
  ["npcs", "Skyrim.esm/108182", "Aela the Huntress"],
];

/** A sample in-world test of the release candidate: passed, a crash it got past, or one that stopped early. */
/** A crash log's name as Crash Logger writes it: its local time. */
function crashLogName(at: Date): string {
  const two = (n: number) => String(n).padStart(2, "0");
  const day = `${at.getFullYear()}-${two(at.getMonth() + 1)}-${two(at.getDate())}`;
  return `crash-${day}-${two(at.getHours())}-${two(at.getMinutes())}-${two(at.getSeconds())}.log`;
}

function sampleWorldTest(
  kind: "passed" | "shaders" | "shadersCrash" | "shadersFrozen" | "crash" | "halted" | "notSaved" | "noScreen" | "oddPictures",
  startedAt = new Date(Date.now() - 3 * 3600_000),
): WorldReport {
  const shotAt = (i: number) => `window-${String(24 + i * 9).padStart(5, "0")}.5.jpg`;
  const tests: WorldTest[] = WORLD_TOUR.map(([suite, name, label], i) => ({
    suite,
    name,
    label,
    outcome: "passed",
    secs: suite === "npcs" ? 9 : 14 + (i % 4) * 3,
    screenshot: shotAt(i),
    pictures: [shotAt(i)],
  }));
  const base: WorldReport = {
    build: "candidate",
    profile: CANDIDATE_PROFILE,
    startedAt: startedAt.toISOString(),
    verdict: "passed",
    totalSecs: 612,
    halt: null,
    warmUp: null,
    shadersSecs: null,
    launches: [
      { start: "newGame", end: "finished", secs: 418 },
      { start: "newGame", end: "finished", secs: 41 },
      { start: "loadedSave", end: "finished", secs: 74 },
    ],
    tests,
    saveLoad: "loaded",
    noScreen: false,
    shots: "20261203-221504",
    screenshots: tests.map((_, i) => shotAt(i)),
    failedPlugins: [],
    crashLogs: [],
    issues: [],
    overwrite: [{ path: "ShaderCache/", new: 212, changed: 0, bytes: 18_874_368, cache: true }],
    disabledMods: ["Alternate Start - Live Another Life - SSE"],
    disabledPlugins: ["Alternate Start - Live Another Life.esp"],
  };
  if (kind === "passed") return base;
  // Community Shaders' cache was out of date: a start at the main menu compiled the shaders before the tour.
  if (kind === "shaders") {
    return {
      ...base,
      totalSecs: 1049,
      warmUp: { start: "neither", end: "finished", secs: 437 },
      shadersSecs: 384,
      launches: [
        { start: "newGame", end: "finished", secs: 402 },
        { start: "newGame", end: "finished", secs: 41 },
        { start: "loadedSave", end: "finished", secs: 74 },
      ],
      overwrite: [{ path: "ShaderCache/", new: 4551, changed: 0, bytes: 340_787_200, cache: true }],
    };
  }
  // The start for the shaders crashed at the main menu, before the compile was done; the tour ran after it.
  if (kind === "shadersCrash") {
    return {
      ...base,
      verdict: "failed",
      totalSecs: 905,
      warmUp: { start: "neither", end: "crashed", secs: 293 },
      shadersSecs: null,
      crashLogs: [crashLogName(new Date(startedAt.getTime() + 271_000))],
      overwrite: [{ path: "ShaderCache/", new: 2874, changed: 0, bytes: 214_958_080, cache: true }],
    };
  }
  // Community Shaders was still compiling at the 20-minute limit: the test closed the game and toured anyway. The
  // tour's first start finished the compile, so that is the only compile time the logs give.
  if (kind === "shadersFrozen") {
    return {
      ...base,
      verdict: "warnings",
      totalSecs: 1892,
      warmUp: { start: "neither", end: "frozen", secs: 1281 },
      shadersSecs: 141,
      overwrite: [{ path: "ShaderCache/", new: 4551, changed: 0, bytes: 340_787_200, cache: true }],
    };
  }
  if (kind === "noScreen") {
    return {
      ...base,
      verdict: "warnings",
      totalSecs: 498,
      launches: [
        { start: "newGame", end: "finished", secs: 371 },
        { start: "newGame", end: "finished", secs: 22 },
        { start: "loadedSave", end: "finished", secs: 61 },
      ],
      tests: tests.filter((t) => t.suite === "locations").map((t) => ({ ...t, screenshot: null, pictures: [] })),
      noScreen: true,
      screenshots: [],
    };
  }
  if (kind === "oddPictures") {
    return {
      ...base,
      verdict: "warnings",
      oddPictures: [
        { label: tests[2]!.label, file: shotAt(2), oddity: "purple" },
        { label: tests[7]!.label, file: shotAt(7), oddity: "black" },
      ],
    };
  }
  if (kind === "notSaved") {
    return {
      ...base,
      verdict: "warnings",
      totalSecs: 742,
      launches: [
        { start: "newGame", end: "finished", secs: 418 },
        { start: "newGame", end: "frozen", secs: 312 },
      ],
      saveLoad: "notSaved",
    };
  }
  if (kind === "crash") {
    return {
      ...base,
      verdict: "failed",
      totalSecs: 801,
      launches: [
        { start: "newGame", end: "crashed", secs: 196 },
        { start: "newGame", end: "finished", secs: 352 },
        { start: "newGame", end: "finished", secs: 41 },
        { start: "loadedSave", end: "finished", secs: 69 },
      ],
      tests: tests.map((t) => (t.name === "HighHrothgar" ? { ...t, outcome: "crashed", secs: 6 } : t)),
      // Named like Crash Logger's: the local time of the crash, about 4 minutes in.
      crashLogs: [crashLogName(new Date(startedAt.getTime() + 236_000))],
      issues: [
        { log: "CommunityShaders.log", level: "error", text: "Failed to retrieve refresh rate from swap chain", count: 2 },
      ],
    };
  }
  return {
    ...base,
    verdict: "failed",
    totalSecs: 954,
    halt: "noTests",
    launches: [{ start: "neither", end: "frozen", secs: 900 }],
    tests: tests.map((t) => ({ ...t, outcome: "notRun", secs: null, screenshot: null, pictures: [] })),
    saveLoad: "notRun",
    screenshots: [],
    overwrite: [],
  };
}

/** A sample startup test of the release candidate: passed, with things to look at, or a crash. */
function sampleGameTest(kind: "passed" | "warnings" | "crash", startedAt = new Date(Date.now() - 42 * 60_000)): GameTestReport {
  const plugins = [
    ["BackportedESLSupport.dll", "BackportedESLSupport"],
    ["CommunityShaders.dll", "CommunityShaders"],
    ["EngineFixes.dll", "EngineFixes"],
    ["NGIO-NG.dll", "NGIO-NG"],
    ["po3_Tweaks.dll", "powerofthree's Tweaks"],
    ["SSEDisplayTweaks.dll", "SSEDisplayTweaks"],
    ["TerrainHelper.dll", "TerrainHelper"],
  ].map(([file, name]) => ({ file: file!, name: name!, loaded: true, message: null }));
  const base: GameTestReport = {
    build: "candidate",
    profile: CANDIDATE_PROFILE,
    startedAt: startedAt.toISOString(),
    outcome: "mainMenu",
    verdict: "passed",
    mainMenuSecs: 11,
    shadersSecs: null,
    settled: true,
    forcedClose: false,
    totalSecs: 33,
    plugins,
    issues: [
      { log: "CommunityShaders.log", level: "warning", text: "[I18n] No supplemental CJK font path candidates for locale display 'es': Español", count: 1 },
    ],
    crashLogs: [],
    overwrite: [{ path: "ShaderCache/", new: 1, changed: 231, bytes: 7_969_177, cache: true }],
  };
  if (kind === "passed") return base;
  if (kind === "warnings") {
    return {
      ...base,
      verdict: "warnings",
      mainMenuSecs: 17,
      shadersSecs: 134,
      totalSecs: 176,
      issues: [
        {
          log: "CommunityShaders.log",
          level: "error",
          text: "Legacy FullScreenBlur stage-count opcode contexts do not match the verified 1.5.97/1.6.1170 sequences; no blur adapters installed",
          count: 1,
        },
        ...base.issues,
        { log: "CommunityShaders.log", level: "warning", text: "Failed to dispatch message to devbench", count: 2 },
      ],
      overwrite: [
        { path: "ShaderCache/", new: 4551, changed: 0, bytes: 340_787_200, cache: true },
        { path: "SKSE/Plugins/CommunityShaders/", new: 47, changed: 0, bytes: 1_843_200, cache: true },
        { path: "SKSE/Plugins/po3_Tweaks.ini", new: 1, changed: 0, bytes: 1_434, cache: false },
        { path: "SKSE/Plugins/CommunityShaders_ImGui.ini", new: 1, changed: 0, bytes: 612, cache: false },
        { path: "Root/", new: 1, changed: 0, bytes: 1_024, cache: false },
      ],
    };
  }
  return {
    ...base,
    outcome: "quitBeforeMenu",
    verdict: "failed",
    mainMenuSecs: null,
    totalSecs: 26,
    plugins: [
      ...plugins.slice(0, 4),
      {
        file: "ConsoleUtilSSE.dll",
        name: null,
        loaded: false,
        message: "plugin ConsoleUtilSSE.dll (00000001 ConsoleUtilSSE 01040001) reported as incompatible during query",
      },
      ...plugins.slice(4),
    ],
    issues: [],
    crashLogs: ["crash-2026-12-03-17-52-04.log"],
    overwrite: [],
  };
}

export function createMockBackend(): Backend {
  const eventHandlers = new Set<(e: PipelineEvent) => void>();
  const finishHandlers = new Set<(e: RunFinished) => void>();
  const closeHandlers = new Set<() => void>();
  const params = new URLSearchParams(window.location.search);
  const scenario = reviewScenarios.find(({ id }) => id === params.get("scenario"));
  const scenarioId = scenario?.id;
  const requestedLanguage = params.get("lang");
  const language: Language | null = requestedLanguage === "pt-BR" || requestedLanguage === "en-US" ? requestedLanguage : null;
  let cancelled = false;
  let running = false;
  // The release candidate's startup test: never run, running, and three reports.
  const testScenario = scenarioId?.startsWith("ready-test-") === true || scenarioId?.startsWith("ready-world-") === true;
  const worldShadersLive = scenarioId === "ready-world-shaders-live";
  const worldLive = scenarioId === "ready-world-live" || worldShadersLive;
  const testLive = scenarioId === "ready-test-live";
  // Scenarios with the game already running through MO2 (and one with the close prompt open).
  const playingScenario =
    scenarioId === "update-dialog-playing" || scenarioId === "ready-playing" || scenarioId === "ready-close-playing" || scenarioId === "ready-quit-pending" || scenarioId === "ready-candidate-playing" || testLive || worldLive;
  // Curator scenarios: a Curation profile with trial mods (the release candidate), and one with it running.
  const candidate = scenarioId === "ready-candidate" || scenarioId === "ready-candidate-playing" || scenarioId === "mods-candidate" || testScenario
    ? { trial: ["Static Mesh Improvement Mod - SMIM", "Immersive Citizens - AI Overhaul SSE"] }
    : null;
  let mo2Profile = scenarioId === "ready-candidate-playing" || testLive ? CANDIDATE_PROFILE : worldLive ? "SovngardeTest" : "Default";
  let lastGameTest: GameTestReport | null =
    scenarioId === "ready-test-passed" ? sampleGameTest("passed")
      : scenarioId === "ready-test-warnings" ? sampleGameTest("warnings")
        : scenarioId === "ready-test-crash" ? sampleGameTest("crash")
          : null;
  const testPhaseHandlers = new Set<(phase: GameTestPhase) => void>();
  let lastWorldTest: WorldReport | null =
    scenarioId === "ready-world-passed" ? sampleWorldTest("passed")
      : scenarioId === "ready-world-shaders" ? sampleWorldTest("shaders")
      : scenarioId === "ready-world-shaders-crash" ? sampleWorldTest("shadersCrash")
      : scenarioId === "ready-world-shaders-frozen" ? sampleWorldTest("shadersFrozen")
      : scenarioId === "ready-world-crash" ? sampleWorldTest("crash")
        : scenarioId === "ready-world-halted" ? sampleWorldTest("halted")
          : scenarioId === "ready-world-notsaved" ? sampleWorldTest("notSaved")
            : scenarioId === "ready-world-noscreen" ? sampleWorldTest("noScreen")
              : scenarioId === "ready-world-oddpictures" ? sampleWorldTest("oddPictures")
                : null;
  const worldHandlers = new Set<(progress: WorldProgress) => void>();
  let testCancelled = false;
  // The mock game: MO2 opens on Play, the game shows up a few seconds later and quits after a while.
  let mo2Open = playingScenario;
  let gameFrom = playingScenario ? 0 : Infinity;
  let gameUntil = playingScenario ? Infinity : 0;
  const gameRunning = () => Date.now() >= gameFrom && Date.now() < gameUntil;
  // The self-update.
  const updateHandlers = new Set<(status: UpdateStatus) => void>();
  const updatePhase: UpdatePhase | null =
    scenarioId === "update-ready" || scenarioId?.startsWith("update-dialog") || scenarioId === "settings-update-ready" ? "ready"
      : scenarioId === "update-downloading" || scenarioId === "settings-update-downloading" ? "downloading"
        : scenarioId === "settings-update-failed" ? "failed"
          : scenarioId === "settings-update-dev" ? "dev"
            : scenario ? null
              : (params.get("update") as UpdatePhase | null);
  let update = mockUpdate(updatePhase);
  const setUpdate = (next: UpdateStatus) => {
    update = next;
    updateHandlers.forEach((h) => h(update));
  };

  const stored = (() => {
    try {
      return JSON.parse(localStorage.getItem("sovngarde.mock.settings") ?? "null") as Settings | null;
    } catch {
      return null;
    }
  })();

  const defaults: Settings = {
    workspaceRoot: "C:\\Games\\Sovngarde",
    gamePathOverride: null,
    steamLogin: "steam-console",
    steamUsername: null,
    graphicsPreset: "Auto",
    display: { width: null, height: null, mode: "borderless", vsync: true, fpsLimit: null },
    upscaling: { upscaler: "auto", quality: null, dlssPreset: "default", frameGeneration: true },
    allowAdultContent: false,
    language,
    nexus: null,
    listOptions: {},
  };
  // Settings stored by an older preview get the newer fields' defaults, as serde does.
  let settings: Settings = !scenario && stored
    ? {
        ...defaults,
        ...stored,
        display: { ...defaults.display, ...stored.display },
        upscaling: { ...defaults.upscaling, ...stored.upscaling },
      }
    : defaults;

  if (language) settings = { ...settings, language };
  if (scenarioId === "skyrim-failed") settings.gamePathOverride = "C:\\Games\\Wrong folder";

  // The PC and the profiles' graphics mods the graphics settings resolve against.
  const hardware = scenarioId?.endsWith("-amd")
    ? MOCK_HARDWARE.amd
    : scenarioId?.endsWith("-unknown")
      ? MOCK_HARDWARE.unknown
      : MOCK_HARDWARE.rtx;
  const graphicsProfiles = () =>
    (scenarioId === "options-graphics-candidate"
      ? MOCK_PROFILES.candidate
      : scenarioId?.startsWith("options-graphics") || state.mods.length > 0
        ? MOCK_PROFILES.list
        : MOCK_PROFILES.none
    ).map((p) => ({ ...p, appliedPreset: p.profile === "Default" ? state.appliedPreset : resolvePreset(settings.graphicsPreset, hardware.gpu) }));

  // Steam console route: depots the simulated Steam client "downloads".
  const consoleDepots: ConsoleDepot[] = [
    { depotId: 489831, manifestId: "7848722008564294070", description: "Skyrim Special Edition - disk content (BSAs)", size: 9.6 * GB },
    { depotId: 489832, manifestId: "8702665189575304780", description: "Skyrim Special Edition - core (masters, launcher, INIs)", size: 1.4 * GB },
    { depotId: 489833, manifestId: "2289561010626853674", description: "Skyrim Special Edition - executable (SkyrimSE.exe)", size: 23 * 1024 ** 2 },
  ].map(({ size, ...d }) => ({
    ...d,
    command: `download_depot 489830 ${d.depotId} ${d.manifestId}`,
    state: "waiting" as const,
    bytes: 0,
    totalBytes: size,
    files: null,
    message: null,
    confirmed: false,
  }));

  // `?edition=special` previews a Special Edition without the Anniversary Upgrade.
  const special = scenarioId === "ae-missing" || (!scenario && params.get("edition") === "special");
  const installing = scenarioId?.startsWith("steam-installing") === true;
  const sourceMissing = installing || scenarioId === "fresh" || scenarioId === "skyrim-failed" || scenarioId === "skyrim-missing" || scenarioId === "skyrim-no-steam";
  const steamMissing = scenarioId === "skyrim-no-steam";
  const aeDownloading = scenarioId === "ae-downloading";
  const aeFinalizing = scenarioId === "ae-finalizing";
  const unknownProgress = scenarioId === "steam-installing-indeterminate";
  const steamBusy = installing || aeDownloading || aeFinalizing;
  const source: GameInstall = {
    path: SOURCE_PATH,
    version: "1.6.1170.0",
    store: "steam",
    edition: special || aeDownloading ? "special-edition" : "anniversary-edition",
    creationClubPlugins: special ? 4 : aeDownloading ? 7 : 75,
    hasResourcePack: !special,
    isTargetVersion: false,
    sizeBytes: 14.2 * GB,
  };

  const state = {
    stock: null as GameInstall | null,
    steps: Object.fromEntries(STEP_IDS.map((id) => [id, { status: "pending" as StepStatus, message: null as string | null, finishedAt: null as string | null }])) as Record<
      StepId,
      { status: StepStatus; message: string | null; finishedAt: string | null }
    >,
    mo2: false,
    skse: false,
    profile: false,
    /** The preset the Default profile's SkyrimPrefs.ini was built from (`graphics::applied_preset`). */
    appliedPreset: null as GamePreset | null,
    sealed: false,
    /** Ids of installed mods from the curated list. */
    mods: [] as string[],
    /** The list version the lockfile records, once an install finished. */
    listVersion: null as string | null,
    /** The game's plugins the list cleans, as clean::view reports them, and whether the cleaning is the list's. */
    clean: CLEAN_PLUGINS.map((plugin): CleanPluginView => ({ plugin, state: "pending" })),
    cleanDone: CLEAN_PLUGINS.length === 0,
    distant: distantWorld(scenarioId),
    /** Default's PGPatcher output, as pgpatcher::view reports it. */
    pg: { current: false, live: null as PgPatcherView["live"], last: null as PgPatcherRun | null },
    /** The Visual C++ runtime's version, null when it isn't installed. */
    vcVersion: "14.51.36247" as string | null,
    /** Options the last list update added or changed that Game options haven't shown yet (the lockfile's). */
    optionsUnseen: [] as string[],
    quarantined: [] as string[],
    // Before the INIs exist: the recommended set plus the player's choices (like tweaks::list).
    tweaks: (tweakCatalog.tweaks as Tweak[]).map((t) => ({ ...t, enabled: t.defaultEnabled })) as TweakState[],
  };

  const emit = (e: PipelineEvent) => eventHandlers.forEach((h) => h(e));
  const log = (step: StepId, level: LogLevel, message: string) =>
    emit({ kind: "log", step, level, message, timestamp: now() });
  const progress = (step: StepId, fraction: number | null, message: string, progressPhase?: ProgressPhase) =>
    emit({ kind: "progress", step, fraction, message, progressPhase });

  const status = (): StatusReport => ({
    appVersion: "0.1.0",
    targetVersion: "1.5.97.0",
    skseVersion: "2.0.20",
    settings,
    settingsPath: "%APPDATA%\\Sovngarde\\settings.json",
    paths: {
      root: settings.workspaceRoot,
      stockGame: `${settings.workspaceRoot}\\Stock Game`,
      mo2: `${settings.workspaceRoot}\\MO2`,
      profile: `${settings.workspaceRoot}\\MO2\\profiles\\Default`,
      stateFile: `${settings.workspaceRoot}\\sovngarde.json`,
      aiContextFile: `${settings.workspaceRoot}\\AI_CONTEXT.md`,
      quarantine: `${settings.workspaceRoot}\\Quarantine`,
      backups: `${settings.workspaceRoot}\\Backups`,
    },
    sourceGame: sourceMissing ? null : source,
    sourceError: null,
    stockGame: state.stock,
    steps: STEP_IDS.map((id) => ({ id, title: STEP_TITLES[id], ...state.steps[id] })),
    mo2Installed: state.mo2,
    mo2Configured: state.mo2,
    mo2Version: state.mo2 ? "2.5.2" : null,
    skseInstalled: state.skse,
    rootBuilderInstalled: state.mo2,
    rootBuilderVersion: state.mo2 ? "5.1.1" : null,
    profileReady: state.profile,
    modlistVersion: modlistManifest.version,
    modlistInstalledVersion: state.listVersion,
    modlistUpToDate: modlistInstalled(),
    modlistInstalled: state.listVersion !== null,
    modlistUpdate: listUpdate(),
    modlistNeedsApp: scenarioId === "ready-list-needs-app" ? { version: "0.4.0", minAppVersion: "0.2.0" } : null,
    vcRuntime: { version: state.vcVersion, minimum: VC_MINIMUM, ok: vcOk(), downloadUrl: VC_URL },
    listOptions: listOptions(),
    pgpatcher: state.listVersion !== modlistManifest.version ? null : state.pg.current ? "current" : state.pg.last ? "stale" : "missing",
    distantWorld: state.distant && { ...state.distant },
    stockManifestFiles: state.sealed ? 182 : null,
    quarantined: state.quarantined,
    appliedTweaks: state.tweaks.filter((t) => t.enabled).map((t) => t.id),
    steamInstalled: !steamMissing,
    steamRunning: !steamMissing,
    steamApp: sourceMissing && !installing ? null : {
      appId: 489830,
      name: "The Elder Scrolls V: Skyrim Special Edition",
      library: "C:\\Program Files (x86)\\Steam",
      installPath: SOURCE_PATH,
      buildId: "16249637",
      installedDepots: [489831, 489832, 489833],
      stateFlags: steamBusy ? 1026 : 4,
      bytesDownloaded: unknownProgress ? null : Math.round((installing ? 5.1 : aeDownloading ? 8.7 : 11.9) * GB),
      bytesToDownload: unknownProgress ? null : Math.round(11.9 * GB),
      bytesStaged: aeFinalizing ? 13 * GB : null,
      bytesToStage: aeFinalizing ? 14 * GB : null,
    },
    steamAppFullyInstalled: !sourceMissing && !steamBusy,
    anniversaryFiles: sourceMissing || special ? null : { present: aeDownloading ? 7 : 75, total: 75 },
    candidate,
    nexusKeyStored: settings.nexus !== null,
    ready: Boolean(state.stock?.isTargetVersion && state.mo2 && state.skse && state.profile && vcOk() && state.listVersion !== null),
  });

  function modlistInstalled() {
    return state.listVersion === modlistManifest.version && modlistManifest.mods.every((m) => state.mods.includes(m.id)) && state.cleanDone && state.pg.current;
  }

  function vcOk() {
    return state.vcVersion !== null && state.vcVersion.localeCompare(VC_MINIMUM, undefined, { numeric: true }) >= 0;
  }

  /** Like ListOption::shown: an option with one choice is written, but the player has nothing to pick. */
  const shown = (o: { choices: unknown[] }) => o.choices.length > 1;

  /**
   * Like listoptions::states: the installed list's options, or before an install the offered list's. The 0.2.1
   * list of the update scenarios had none.
   */
  function listOptions(): ListOptionState[] {
    if (state.listVersion !== null && state.listVersion !== modlistManifest.version) return [];
    return modlistManifest.options.filter(shown).map((o) => ({
      id: o.id,
      name: o.name,
      why: o.why,
      default: o.default,
      presets: o.presets ?? {},
      choices: o.choices.map((c) => ({ id: c.id, name: c.name })),
      chosen: o.choices.some((c) => c.id === settings.listOptions[o.id]) ? settings.listOptions[o.id]! : null,
      unseen: state.optionsUnseen.includes(o.id),
    }));
  }

  /** Like listfeed::pending_update: an older list is installed whole. */
  function listUpdate(): ListUpdate | null {
    const from = state.listVersion;
    if (!from || from === modlistManifest.version) return null;
    const pending = modlistManifest.mods.filter((m) => !state.mods.includes(m.id));
    return {
      version: modlistManifest.version,
      from,
      savesSafe: !scenarioId?.endsWith("-new-game"),
      added: pending.length,
      changed: 0,
      removed: 0,
      downloadSize: pending.reduce((n, m) => n + m.size, 0),
      notesUrl: `https://github.com/ldallacqua/sovngarde/releases/tag/list-v${modlistManifest.version}`,
      // 0.2.1 had no options: every one is new.
      optionsAdded: modlistManifest.options.filter(shown).map((o) => ({ id: o.id, name: o.name })),
      optionsChanged: [],
      cleanPlugins: state.cleanDone ? 0 : CLEAN_PLUGINS.length,
    };
  }

  function modlistStatus(): ModlistStatus {
    // The review scenario for mods that aren't Nexus files: the last two stand for the list's own files and a link.
    const ownFiles = scenarioId === "modlist-own-files" ? modlistManifest.mods.slice(-2).map((m) => m.id) : [];
    const mods: ModView[] = modlistManifest.mods.map((m) => {
      const nexus = ownFiles.includes(m.id) ? undefined : nexusOf(m.source);
      return {
        id: m.id,
        name: m.name,
        why: m.why,
        version: m.version,
        size: m.size,
        modId: nexus?.modId ?? null,
        fileId: nexus?.fileId ?? null,
        pageUrl: nexus ? `https://www.nexusmods.com/skyrimspecialedition/mods/${nexus.modId}` : null,
        source: nexus ? ("nexus" as const) : ownFiles[0] === m.id || "bundled" in m.source ? ("bundled" as const) : ("url" as const),
        state: state.mods.includes(m.id) ? "installed" : "pending",
      };
    });
    return {
      name: modlistManifest.name,
      version: modlistManifest.version,
      channel: modlistManifest.channel,
      game: modlistManifest.game,
      mods,
      plugins: modlistManifest.plugins,
      totalSize: mods.reduce((n, m) => n + m.size, 0),
      downloadSize: mods.filter((m) => m.state !== "installed").reduce((n, m) => n + m.size, 0),
      installedVersion: state.listVersion,
      upToDate: modlistInstalled(),
      clean: modlistManifest.clean ? { sseedit: modlistManifest.clean.sseedit, done: state.cleanDone, plugins: state.clean.map((p) => ({ ...p })) } : null,
      pgpatcher: {
        version: PG_VERSION,
        patchers: PG_SPEC.patchers,
        current: state.pg.current,
        live: state.pg.live && { ...state.pg.live },
        last: state.pg.last,
      },
    };
  }

  const guard = () => {
    if (cancelled) throw new Error("Cancelled");
  };

  /** Like pipeline::run_pgpatcher: PGPatcher when Default's output isn't current, with the live phases of pgpatcher::run. */
  async function runPgpatcher(step: StepId): Promise<PgPatcherRun | null> {
    if (state.pg.current) return null;
    log(step, "info", `PGPatcher ${PG_VERSION} patches the list's meshes for its PBR textures. This takes minutes.`);
    progress(step, null, `Starting PGPatcher ${PG_VERSION} through Mod Organizer 2 (Default)`, "pgpatcher");
    state.pg.live = { started: new Date().toISOString(), phase: "starting" };
    try {
      await sleep(800);
      for (const [phase, line, total, ms] of PG_PHASES) {
        const frames = total === null ? 1 : Math.max(10, Math.round(ms / 110));
        for (let i = 0; i <= frames; i++) {
          guard();
          const done = total === null ? null : Math.round((total * i) / frames);
          state.pg.live = { ...state.pg.live!, phase, count: done === null ? undefined : [done, total!] };
          const text = done === null ? line : `${line} Progress: ${done}/${total} [${Math.round((100 * done) / total!)}%]`;
          progress(step, null, `PGPatcher: ${text}`, "pgpatcher");
          await sleep(ms / frames);
        }
      }
    } catch (e) {
      // pgpatcher::Tracker: a stopped run keeps its last phase and why; a cancelled one leaves nothing.
      state.pg.live = cancelled ? null : { ...state.pg.live!, failed: e instanceof Error ? e.message : String(e) };
      throw e;
    }
    const run = pgRun(new Date().toISOString());
    state.pg = { current: true, live: null, last: run };
    for (const warning of run.warnings) log(step, "warn", `PGPatcher: ${warning}`);
    log(step, "success", `PGPatcher made ${run.files} files in ${run.seconds} s into Sovngarde PGPatcher (${run.plugins.join(", ")})`);
    return run;
  }

  async function animate(step: StepId, ms: number, label: (f: number) => string, progressPhase?: ProgressPhase) {
    const frames = Math.max(8, Math.round(ms / 90));
    for (let i = 1; i <= frames; i++) {
      guard();
      await sleep(ms / frames);
      progress(step, i / frames, label(i / frames), progressPhase);
    }
  }

  const copyFiles = [
    "Data\\Skyrim - Textures0.bsa",
    "Data\\Skyrim - Textures3.bsa",
    "Data\\Skyrim - Meshes0.bsa",
    "Data\\Skyrim - Voices_en0.bsa",
    "Data\\Skyrim - Sounds.bsa",
    "Data\\Skyrim.esm",
    "Data\\Video\\BGS_Logo.bik",
    "SkyrimSE.exe",
  ];

  /** Like the core's nexus_download_key: SKSE and the list download through the API, which needs Premium. */
  function requireNexusPremium() {
    if (!settings.nexus) throw new Error("Connect your Nexus Mods account first (the Nexus stage). Automatic downloads need Premium.");
    if (!settings.nexus.isPremium) {
      throw new Error("Automatic downloads need a Nexus Mods Premium account. Upgrade on nexusmods.com, then connect your account again in the Nexus stage.");
    }
  }

  async function runStep(step: StepId): Promise<{ status: StepStatus; message: string }> {
    switch (step) {
      case "detect":
        await sleep(700);
        log(step, "info", `Found Skyrim SE 1.6.1170.0 at ${SOURCE_PATH}`);
        if (special) log(step, "warn", ANNIVERSARY_REQUIRED);
        else log(step, "info", `Anniversary Edition content detected (${source.creationClubPlugins} CC plugins)`);
        return { status: "done", message: "Skyrim SE 1.6.1170.0 (Steam) — 14.2 GB" };
      case "stock-copy":
        if (special || sourceMissing || steamBusy) throw new Error(ANNIVERSARY_REQUIRED);
        progress(step, null, "Scanning the game folder");
        await sleep(600);
        log(step, "info", `Copying 1,214 files (14.2 GB) from ${SOURCE_PATH} to ${settings.workspaceRoot}\\Stock Game`);
        await animate(step, 5200, (f) => {
          const file = copyFiles[Math.min(copyFiles.length - 1, Math.floor(f * copyFiles.length))];
          return `${file} — ${(f * 14.2).toFixed(1)} GB / 14.2 GB`;
        });
        state.stock = { ...source, path: `${settings.workspaceRoot}\\Stock Game`, store: "workspace" };
        log(step, "info", "3 non-vanilla entries will be moved to quarantine after the downgrade");
        return { status: "done", message: "Stock Game created — 1214 copied, 0 already present" };
      case "downgrade": {
        log(step, "info", "Stock Game is 1.6.1170.0; fetching the 1.5.97.0 depots from Steam");
        if (settings.steamLogin === "steam-console") {
          log(step, "info", "Downloading through the Steam app — no sign-in needed");
          log(step, "info", "Paste each command into the Steam console (Ctrl+V, then Enter), one at a time:");
          for (const d of consoleDepots) log(step, "info", d.command);
          const total = consoleDepots.reduce((n, d) => n + (d.totalBytes ?? 0), 0);
          let before = 0;
          for (const [i, d] of consoleDepots.entries()) {
            progress(step, i === 0 ? null : before / total, i === 0 ? "Waiting for the Steam console — paste the first command" : `${i} of 3 depots ready — paste the next command`, "console-waiting");
            for (let w = 0; w < 18; w++) {
              guard();
              await sleep(100);
            }
            const size = d.totalBytes ?? 0;
            d.state = "downloading";
            d.confirmed = true;
            log(step, "info", `Steam is downloading depot ${d.depotId} (${(size / GB).toFixed(1)} GB)`);
            await animate(step, i === 2 ? 900 : 3600, (f) => {
              d.bytes = Math.round(f * size);
              return `Steam is downloading depot ${d.depotId} — ${(d.bytes / GB).toFixed(1)} GB / ${(size / GB).toFixed(1)} GB`;
            }, "console-downloading");
            d.state = "ready";
            d.files = i === 2 ? 1 : 17 + i * 4;
            log(step, "success", `Depot ${d.depotId} downloaded (${d.files} files, ${(size / GB).toFixed(1)} GB)`);
            before += size;
          }
          progress(step, null, "Moving the 1.5.97 files into the Stock Game", "console-applying");
          await sleep(700);
          for (const d of consoleDepots) {
            log(step, "success", `Depot ${d.depotId}: ${d.files} files moved into the Stock Game`);
            Object.assign(d, { state: "waiting", bytes: 0, files: null, confirmed: false });
          }
          state.stock = { ...state.stock!, version: "1.5.97.0", isTargetVersion: true };
          return { status: "done", message: "Game files replaced with 1.5.97.0 (was 1.6.1170.0)" };
        }
        log(step, "info", "Depot 489831 · manifest 7848722008564294070 — Skyrim Special Edition - disk content (BSAs)");
        log(step, "info", "Depot 489832 · manifest 8702665189575304780 — Skyrim Special Edition - core (masters, launcher, INIs)");
        log(step, "info", "Depot 489833 · manifest 2289561010626853674 — Skyrim Special Edition - executable (SkyrimSE.exe)");
        await sleep(500);
        log(step, "success", "DepotDownloader 3.4.0 ready");
        if (settings.steamLogin === "qr") {
          log(step, "info", "Starting DepotDownloader — scan the QR code with the Steam mobile app to sign in");
          progress(step, null, "Waiting for Steam sign-in", "steam-qr-sign-in");
          await sleep(900);
          log(step, "info", "Scan the QR code with the Steam mobile app (Steam Guard → scan QR)");
          emit({ kind: "steamQr", step, rows: fakeQrRows(42) });
          for (let i = 0; i < 70; i++) {
            guard();
            await sleep(100);
          }
          emit({ kind: "steamQr", step, rows: [] });
          log(step, "success", "Signed in to Steam");
        } else {
          log(step, "info", "Opening DepotDownloader — sign in to Steam in the new console window");
          progress(step, null, "Waiting for DepotDownloader in its console window", "depot-downloader-console");
          await sleep(2500);
        }
        log(step, "info", "Downloading depot 489831 - Skyrim Special Edition");
        await animate(step, 6000, (f) => {
          const files = ["SkyrimSE.exe", "Data\\Skyrim.esm", "Data\\Update.esm", "Data\\Dawnguard.esm", "Data\\Dragonborn.esm", "Data\\Skyrim - Interface.bsa"];
          return `Downloading 1.5.97 files — ${files[Math.min(files.length - 1, Math.floor(f * files.length))]}`;
        });
        log(step, "info", "Depot 489831 - Downloaded 1.21 GB (3.98 GB uncompressed)");
        state.stock = { ...state.stock!, version: "1.5.97.0", isTargetVersion: true };
        return { status: "done", message: "Game files replaced with 1.5.97.0 (was 1.6.1170.0)" };
      }
      case "seal": {
        log(step, "success", "SkyrimSE.exe reports 1.5.97.0");
        const moved = ["d3d11.dll", "enblocal.ini", "Data\\SKSE"];
        for (const m of moved) {
          await sleep(180);
          log(step, "info", `Quarantined ${m} (not a vanilla file)`);
        }
        state.quarantined = moved;
        await animate(step, 2600, (f) => `Hashing stock files — ${(f * 13.1).toFixed(1)} GB / 13.1 GB`);
        log(step, "success", "Sealed stock manifest (182 files)");
        state.sealed = true;
        return { status: "done", message: "1.5.97.0 verified and sealed; 3 files quarantined" };
      }
      case "mod-organizer":
        log(step, "info", "Downloading https://github.com/ModOrganizer2/modorganizer/releases/download/v2.5.2/Mod.Organizer-2.5.2.7z");
        await animate(step, 3000, (f) => `Mod.Organizer-2.5.2.7z — ${(f * 142.7).toFixed(1)} MB / 142.7 MB`);
        progress(step, null, "Extracting Mod Organizer 2");
        await sleep(900);
        log(step, "success", "Mod Organizer 2 2.5.2 installed (1626 files)");
        log(step, "info", "Downloading https://github.com/Kezyma/ModOrganizer-Plugins/releases/download/rootbuilder/rootbuilder.5.1.1.zip");
        await animate(step, 700, (f) => `rootbuilder.5.1.1.zip — ${(f * 935).toFixed(0)} KB / 935 KB`);
        log(step, "success", "Root Builder 5.1.1 installed as an MO2 plugin (38 files)");
        log(step, "info", "Wrote ModOrganizer.ini (portable instance, Stock Game as game path)");
        log(step, "info", "Root Builder set to copy mode: root files reach the game folder only while a program runs through MO2");
        log(step, "info", "Profile 'Default' ready (local INIs + local saves)");
        state.mo2 = true;
        return { status: "done", message: "Mod Organizer 2 2.5.2 and Root Builder 5.1.1 installed and configured" };
      case "skse":
        if (state.skse) return { status: "skipped", message: "SKSE64 2.0.20 is already installed" };
        requireNexusPremium();
        progress(step, null, "Asking Nexus Mods for SKSE64");
        await sleep(400);
        await animate(step, 1200, (f) => `skse-233411.archive — ${(f * 795).toFixed(0)} KB / 795 KB`);
        progress(step, null, "Extracting SKSE64");
        await sleep(500);
        log(step, "info", "Installed SKSE as MO2 mod 'SKSE64': 3 files in Root/ (Root Builder deploys them while the game runs), 124 script files");
        state.skse = true;
        return { status: "done", message: "SKSE64 2.0.20 installed" };
      case "modlist": {
        const list = modlistManifest;
        if (!state.skse) throw new Error("Install SKSE64 first: the list's SKSE plugins need it.");
        if (!vcOk()) {
          throw new Error(`The list's SKSE plugins need the Microsoft Visual C++ 2015-2022 runtime (x64), ${VC_MINIMUM} or newer. Get it from ${VC_URL}, run it, then try again.`);
        }
        if (modlistInstalled()) return { status: "skipped", message: `${list.name} ${list.version} is already installed (${list.mods.length} mods)` };
        // Like step_modlist with mods_current: only PGPatcher's output is out of date.
        if (state.listVersion === list.version && list.mods.every((m) => state.mods.includes(m.id)) && state.cleanDone) {
          const run = await runPgpatcher(step);
          return { status: "done", message: `PGPatcher patched ${run?.files ?? 0} files for ${list.name} ${list.version}` };
        }
        requireNexusPremium();
        const pending = list.mods.filter((m) => !state.mods.includes(m.id));
        log(step, "info", `${list.name} ${list.version}: ${list.mods.length} mods, ${formatBytes(pending.reduce((n, m) => n + m.size, 0))} to download`);
        // Like clean::apply: Bethesda's plugins first, one SSEEdit run each.
        if (!state.cleanDone) {
          log(step, "info", `Cleaning ${CLEAN_PLUGINS.length} of Bethesda's plugins with SSEEdit ${list.clean?.sseedit}. SSEEdit is xEdit, by ElminsterAU and the xEdit team (https://tes5edit.github.io).`);
          for (const [i, plugin] of CLEAN_PLUGINS.entries()) {
            guard();
            state.clean[i] = { plugin, state: "working" };
            progress(step, i / CLEAN_PLUGINS.length, `Cleaning ${plugin} (${i + 1}/${CLEAN_PLUGINS.length})`, "clean-plugins");
            await sleep(i < 4 ? 900 : 260);
            state.clean[i] = cleanedView(plugin);
            const [removed, undeleted] = CLEAN_COUNTS[plugin] ?? [1, 0];
            log(step, "info", `${plugin}: ${removed} identical-to-master records removed, ${undeleted} deleted references undeleted`);
          }
          progress(step, 1, `Cleaned ${CLEAN_PLUGINS.length} plugins`, "clean-plugins");
          state.cleanDone = true;
          log(step, "success", `Cleaned ${CLEAN_PLUGINS.length} of Bethesda's plugins into Sovngarde Clean Masters`);
        }
        for (const [i, m] of list.mods.entries()) {
          const label = `[${i + 1}/${list.mods.length}] ${m.name} ${m.version}`;
          if (state.mods.includes(m.id)) {
            log(step, "info", `${label} — already installed`);
            continue;
          }
          log(step, "info", label);
          progress(step, null, `Asking Nexus Mods for ${m.name}`);
          await sleep(450);
          const file = `${m.id}-${nexusOf(m.source)?.fileId ?? "list"}.archive`;
          await animate(step, Math.min(2600, Math.max(700, m.size / 2500)), (f) => `${file} — ${formatBytes(f * m.size)} / ${formatBytes(m.size)}`);
          progress(step, null, `Extracting ${m.name}`);
          await sleep(500);
          state.mods.push(m.id);
          log(step, "success", `Installed ${m.name} ${m.version} (${3 + ((m.size >> 10) % 40)} files)`);
        }
        log(step, "info", `Load order: ${list.plugins.length} list plugins after the base game and Creation Club`);
        const picked = list.options.map((o) => `${o.id}: ${settings.listOptions[o.id] ?? o.default}`);
        if (picked.length > 0) log(step, "info", `List settings: ${picked.join(", ")}`);
        // Like modlist::changed_options: an update points at its new options; a first install at none.
        if (state.listVersion !== null && state.listVersion !== list.version) state.optionsUnseen = list.options.filter(shown).map((o) => o.id);
        // The lockfile is saved after the mods: PGPatcher runs on an installed list.
        state.listVersion = list.version;
        const run = await runPgpatcher(step);
        return {
          status: "done",
          message: pending.length === 0 && run
            ? `PGPatcher patched ${run.files} files for ${list.name} ${list.version}`
            : `${list.name} ${list.version} ready: ${pending.length} installed${run ? `, PGPatcher patched ${run.files} files` : ""}`,
        };
      }
      case "ini": {
        await sleep(400);
        for (const f of ["Skyrim.ini", "SkyrimPrefs.ini", "SkyrimCustom.ini"]) log(step, "info", `Created ${f} from the ${resolvePreset(settings.graphicsPreset, hardware.gpu)} preset`);
        const w = settings.display.width ?? window.screen.width * window.devicePixelRatio;
        const h = settings.display.height ?? window.screen.height * window.devicePixelRatio;
        log(step, "info", `Display: ${Math.round(w)}x${Math.round(h)}, ${settings.display.mode}`);
        state.profile = true;
        state.appliedPreset = resolvePreset(settings.graphicsPreset, hardware.gpu);
        const active = state.tweaks.filter((t) => t.enabled).length;
        log(step, "info", `Applied ${active} tweaks (the recommended set, with your choices)`);
        return { status: "done", message: `INIs configured — ${active} tweaks active` };
      }
      case "finalize": {
        const checks: [string, boolean][] = [
          ["Stock Game on 1.5.97", Boolean(state.stock?.isTargetVersion)],
          ["SKSE64 installed", state.skse],
          ["Mod Organizer 2 installed", state.mo2],
          ["Root Builder installed", state.mo2],
          ["Mod list installed", modlistInstalled()],
          ["Profile INIs present", state.profile],
        ];
        for (const [name, ok] of checks) {
          await sleep(220);
          log(step, ok ? "success" : "error", `${ok ? "✓" : "✗"} ${name}`);
        }
        log(step, "info", `Wrote ${settings.workspaceRoot}\\AI_CONTEXT.md`);
        const failing = checks.filter(([, ok]) => !ok).map(([n]) => n);
        if (failing.length) throw new Error(`Not ready yet: ${failing.join(", ")}`);
        return { status: "done", message: "Skyrim is ready to play" };
      }
      // Like lod::world::make: the steps that aren't current, each world in turn.
      case "distant-world": {
        const world = state.distant;
        if (!world) return { status: "skipped", message: "The list doesn't make a distant world" };
        for (const [i, [id, program, , seconds, bytes, files]] of DISTANT_STEPS.entries()) {
          if (world.steps[i]!.state === "current") continue;
          log(step, "info", `${program} makes the ${id}`);
          try {
            for (const [n, name] of DISTANT_WORLDS.entries()) {
              guard();
              world.live = { step: id, started: world.live?.step === id ? world.live.started : new Date().toISOString(), world: name, count: [n, DISTANT_WORLDS.length] };
              progress(step, n / DISTANT_WORLDS.length, `${program}: ${name}`, "lod");
              await sleep(600);
            }
          } finally {
            world.live = null;
          }
          world.missing = false;
          world.steps[i] = { ...world.steps[i]!, state: "current", last: { finished: new Date().toISOString(), seconds, files, bytes, plugins: [], worlds: DISTANT_WORLDS } };
          log(step, "success", `${program} made ${files} files`);
        }
        world.current = true;
        world.changesSaves = false;
        return { status: "done", message: "The distant world is ready" };
      }
    }
  }

  async function run(steps: StepId[]) {
    running = true;
    cancelled = false;
    let error: string | null = null;
    for (const step of steps) {
      emit({ kind: "stepStatus", step, status: "running", message: null });
      log(step, "info", `— ${STEP_TITLES[step]} —`);
      try {
        const outcome = await runStep(step);
        state.steps[step] = { ...outcome, finishedAt: new Date().toISOString() };
        log(step, outcome.status === "done" ? "success" : "info", outcome.message);
        emit({ kind: "stepStatus", step, status: outcome.status, message: outcome.message });
      } catch (e) {
        error = e instanceof Error ? e.message : String(e);
        state.steps[step] = { status: "failed", message: error, finishedAt: new Date().toISOString() };
        log(step, "error", error);
        emit({ kind: "stepStatus", step, status: "failed", message: error });
        break;
      }
    }
    running = false;
    finishHandlers.forEach((h) => h({ steps, ok: error === null, cancelled, error }));
  }

  function seedPreview(): MockPreview | undefined {
    if (!scenario) return;
    const stage = scenario.stage as StageId;
    const id = scenario.id;
    const stageIndex = STAGES.findIndex((entry) => entry.id === stage);
    const earlier = STAGES.slice(0, stageIndex);
    const ownSteps = STAGES[stageIndex]!.steps;
    // Scenarios of a view other than the journey: setup finished, unless the name says otherwise.
    const viewScenario = /^(game|settings|studio)(?=-|$)/.exec(id)?.[1] as "game" | "settings" | "studio" | undefined;
    const listUpdateScenario = id.startsWith("ready-list-update") || id.startsWith("modlist-update");
    const pgScenario = /^(modlist|ready)-pgpatcher-/.test(id);
    const distantScenario = id.startsWith("ready-distant-");
    const done = id.endsWith("-done") || distantScenario || listUpdateScenario || (pgScenario && !id.endsWith("-running") && !id.endsWith("-failed")) || id === "ready-list-needs-app" || id === "ready-list-options-new" || playingScenario || id === "ready-candidate" || testScenario || id.startsWith("mods-") || id === "rail-hidden" ||
      (viewScenario !== undefined && !id.endsWith("-before-setup")) || id === "ready-preset-pending" || id.startsWith("update-");
    const failed = id.endsWith("-failed") && !distantScenario && id !== "ready-stale-failure";
    const working = id.endsWith("-running") || id.startsWith("console-");
    const consoleFlow = id.startsWith("console-");
    const current = consoleFlow ? "downgrade" : distantScenario ? "distant-world" : ownSteps.at(-1) ?? null;
    const completed = new Set(earlier.flatMap((entry) => entry.steps));
    if (done) ownSteps.forEach((step) => completed.add(step));
    if (consoleFlow || id === "ready-stale-failure" || id === "ready-waiting") completed.delete("downgrade");
    if (id === "ready-stale-failure" || id === "ready-waiting") {
      for (const step of ["seal", "mod-organizer", "ini", "skse", "modlist"] as const) completed.delete(step);
    }
    for (const step of completed) state.steps[step].status = "done";

    if (completed.has("stock-copy")) {
      const target = completed.has("downgrade");
      state.stock = {
        ...source,
        path: `${settings.workspaceRoot}\\Stock Game`,
        store: "workspace",
        version: target ? "1.5.97.0" : source.version,
        isTargetVersion: target,
      };
    }
    state.sealed = completed.has("seal");
    state.mo2 = completed.has("mod-organizer");
    state.profile = completed.has("ini");
    state.skse = completed.has("skse") || id === "modlist-running" || id === "modlist-failed";
    if (completed.has("modlist")) {
      state.mods = modlistManifest.mods.map((mod) => mod.id);
      state.listVersion = modlistManifest.version;
      state.clean = CLEAN_PLUGINS.map(cleanedView);
      state.cleanDone = true;
      state.pg = { current: true, live: null, last: pgRun("2026-12-07T21:57:44Z") };
    }
    // PGPatcher runs last: the list is installed whole and cleaned, and its lockfile saved.
    if (pgScenario && (id.endsWith("-running") || id.endsWith("-failed"))) {
      state.skse = true;
      state.mods = modlistManifest.mods.map((mod) => mod.id);
      state.listVersion = modlistManifest.version;
      state.clean = CLEAN_PLUGINS.map(cleanedView);
      state.cleanDone = true;
      state.pg = {
        current: false,
        live: id.endsWith("-failed")
          ? { started: secondsAgo(31), phase: "meshes", count: [9120, 27840], failed: "PGPatcher closed before it finished. PGPatcher's log: C:\\Games\\Sovngarde\\Tools\\PGPatcher\\log\\PGPatcher.log" }
          : { started: secondsAgo(26), phase: "patching", count: [12408, 26189] },
        last: null,
      };
    }
    // The player changed mods in MO2 after the last run: the output no longer matches.
    if (id.endsWith("pgpatcher-stale")) state.pg.current = false;
    // An update to a list that runs PGPatcher stopped before it finished: no output yet.
    if (id.endsWith("pgpatcher-missing")) state.pg = { current: false, live: null, last: null };
    // The mods install after the cleaning: a run on its mods has cleaned already.
    if (id === "modlist-running") {
      state.clean = CLEAN_PLUGINS.map(cleanedView);
      state.cleanDone = true;
    }
    // SSEEdit on the 12th plugin, no mod installed yet.
    if (id.startsWith("modlist-clean-") && id.endsWith("-running")) {
      state.skse = true;
      state.clean = CLEAN_PLUGINS.map((plugin, i): CleanPluginView => (i < 11 ? cleanedView(plugin) : { plugin, state: i === 11 ? "working" : "pending" }));
    }
    // Done, with two plugins left as they are: one Bethesda updated, one SSEEdit failed on.
    if (id === "modlist-clean-left-done") {
      state.clean = state.clean.map((p) =>
        p.plugin === "ccBGSSSE016-Umbra.esm" ? { plugin: p.plugin, state: "skipped", reason: "updated" }
          : p.plugin === "ccbgssse067-daedinv.esm" ? { plugin: p.plugin, state: "skipped", reason: "failed", detail: "SSEEdit stopped after 900 s on ccbgssse067-daedinv.esm" }
            : p);
    }
    // Updates: the 0.2.1 list is installed, and the app offers the bundled one.
    if (listUpdateScenario) {
      state.mods = OLD_LIST_MODS.slice();
      state.listVersion = "0.2.1";
      // 0.2.1 cleaned nothing: the update cleans the game's plugins first.
      state.clean = CLEAN_PLUGINS.map((plugin): CleanPluginView => ({ plugin, state: "pending" }));
      state.cleanDone = CLEAN_PLUGINS.length === 0;
    }
    if (id.startsWith("modlist-vcruntime")) {
      state.skse = true;
      state.vcVersion = id.endsWith("-old") ? "14.38.33135" : null;
    }
    if (id === "modlist-running") state.mods = modlistManifest.mods.slice(0, 2).map((mod) => mod.id);
    // Right after an update that brought settings: Game options haven't been opened yet.
    if (id.endsWith("list-options-new")) state.optionsUnseen = modlistManifest.options.filter(shown).map((o) => o.id);
    if (id === "game-list-options-custom") settings.listOptions = { "swaying-trees": "game" };
    if (state.sealed) state.quarantined = ["d3d11.dll", "enblocal.ini", "Data\\SKSE"];
    if (state.profile || done || id === "nexus-free") {
      if (stageIndex > STAGES.findIndex((entry) => entry.id === "nexus") || id === "nexus-done" || id === "nexus-free") {
        settings.nexus = { userId: 1, name: "Dovahkiin", isPremium: id !== "nexus-free" && id !== "modlist-premium-required", isSupporter: false, profileUrl: null,
          validatedAt: "2026-11-29T12:00:00Z", sharedWithMo2: true };
      }
    }
    if (id === "modlist-nexus-required") settings.nexus = null;
    if (id === "options-nsfw" || id === "options-custom-resolution") settings.allowAdultContent = true;
    if (id === "options-custom-resolution") settings.display = { ...settings.display, width: 1920, height: 1080, mode: "windowed" };
    if (id === "options-graphics-fullscreen") settings.display = { ...settings.display, mode: "fullscreen" };
    if (id === "options-graphics-custom") {
      settings.display = { ...settings.display, vsync: false, fpsLimit: 120 };
      settings.upscaling = { upscaler: "dlss", quality: "balanced", dlssPreset: "k", frameGeneration: true };
    }
    // Low picked after setup on Ultra: Play will switch the preset.
    const presetPending = id.endsWith("preset-pending");
    if (presetPending) settings.graphicsPreset = "Low";
    if (state.profile) state.appliedPreset = presetPending ? "Ultra" : resolvePreset(settings.graphicsPreset, hardware.gpu);
    if (id.startsWith("depots-qr") || id === "depots-failed") settings.steamLogin = "qr";
    if (id === "depots-console" || id === "depots-user-running") {
      settings.steamLogin = "username";
      settings.steamUsername = "Dovahkiin";
    }
    if (id === "console-verify-failed") {
      // Steam finished all three and Sovngarde moved them; the version check failed afterwards.
      for (const depot of consoleDepots) Object.assign(depot, { state: "moved", bytes: 0, files: 17, confirmed: true });
    }
    if (id === "console-move-failed") {
      // Moving the second depot into the Stock Game failed halfway.
      for (const [index, depot] of consoleDepots.entries()) {
        Object.assign(depot, index === 0
          ? { state: "moved", bytes: 0, files: 17, confirmed: true }
          : { state: "ready", bytes: depot.totalBytes, files: 17, confirmed: true });
      }
    }
    if (id === "console-downloading" || id === "console-applying" || id === "console-failed") {
      for (const [index, depot] of consoleDepots.entries()) {
        if (id === "console-applying" || index === 0) {
          Object.assign(depot, { state: "ready", bytes: depot.totalBytes, files: 17, confirmed: true });
        } else if (index === 1) {
          Object.assign(depot, { state: failed ? "failed" : "downloading", bytes: Math.round(0.42 * (depot.totalBytes ?? 0)), confirmed: true });
        }
      }
    }
    if (current && failed) {
      const message = id === "modlist-pgpatcher-failed" ? state.pg.live?.failed ?? null
        : id === "console-verify-failed"
        ? `After the download the game reports version ${state.stock?.version ?? "unknown"}, expected 1.5.97.0.`
        : id === "console-move-failed"
          ? "C:\\Program Files (x86)\\Steam\\steamapps\\content\\app_489830\\depot_489832\\Data\\Skyrim - Textures0.bsa: Access is denied. (os error 5)"
          : null;
      state.steps[current] = { status: "failed", message, finishedAt: null };
    }
    if (id === "ready-stale-failure") state.steps.finalize = { status: "failed", message: "An earlier final check failed.", finishedAt: null };
    if (id === "ready-distant-failed") state.steps["distant-world"] = { status: "failed", message: state.distant?.live?.failed ?? null, finishedAt: null };
    const runningStep = working && !failed ? current : null;
    running = runningStep !== null;
    const ack = new Set<StageId>(earlier.filter((entry) => entry.id === "welcome" || entry.id === "dlc").map((entry) => entry.id));
    if (id === "welcome-done") ack.add("welcome");
    // A new install (or `tauri dev`) has its own WebView storage: no remembered clicks.
    if (id === "new-install-all-done") ack.clear();

    return {
      id, stage, ack, runningStep,
      progress: runningStep ? {
        fraction: consoleFlow || pgScenario || distantScenario || id === "depots-qr-running" || id === "depots-user-running" ? null : id.startsWith("modlist-clean-") ? 11 / CLEAN_PLUGINS.length : 0.46,
        message: "",
        progressPhase: id === "depots-qr-running" ? "steam-qr-sign-in"
          : id.startsWith("modlist-clean-") ? "clean-plugins"
          : pgScenario || id === "ready-distant-patching-running" ? "pgpatcher"
          : distantScenario ? "lod"
          : id === "depots-user-running" ? "depot-downloader-console"
          : id === "console-applying" ? "console-applying"
          : id === "console-downloading" ? "console-downloading"
          : consoleFlow ? "console-waiting" : undefined,
      } : null,
      qrRows: id === "depots-qr-running" ? fakeQrRows(42) : null,
      quitPending: id === "ready-quit-pending",
      view: id.startsWith("mods-") ? "mods" : viewScenario,
      railHidden: id === "rail-hidden",
      updateDialog: id.startsWith("update-dialog"),
      ...(testLive && { gameTest: { phase: "shaders" as const, elapsedSecs: 74 } }),
      ...(worldLive && {
        worldTest: worldShadersLive
          ? { progress: { phase: "shaders" as const, done: 0, total: 16, current: null, launch: 1 }, elapsedSecs: 214 }
          : { progress: { phase: "testing" as const, done: 8, total: 16, current: "Blue Palace", launch: 2 }, elapsedSecs: 291 },
      }),
    };
  }

  const preview = seedPreview();

  const persist = () => {
    if (preview) return;
    try {
      localStorage.setItem("sovngarde.mock.settings", JSON.stringify(settings));
    } catch {
      /* storage unavailable */
    }
  };

  return {
    isMock: true,
    preview,
    getStatus: async () => status(),
    saveSettings: async (next) => {
      settings = { ...next, nexus: settings.nexus };
      persist();
      return status();
    },
    isRunning: async () => running,
    startSetup: async (steps) => {
      if (running) throw new Error("A setup run is already in progress.");
      void run(steps);
    },
    cancelSetup: async () => {
      cancelled = true;
    },
    listTweaks: async () => state.tweaks.map((t) => ({ ...t })),
    setTweaks: async (enable, disable) => {
      state.tweaks.forEach((t) => {
        if (enable.includes(t.id)) t.enabled = true;
        if (disable.includes(t.id)) t.enabled = false;
      });
      return state.tweaks;
    },
    listBuilds: async (): Promise<Builds> =>
      scenarioId === "mods-large"
        ? largeBuilds()
        : mockBuilds({ installed: state.mods, skse: state.skse, mo2: state.mo2 }, candidate !== null),
    readIni: async (file) => {
      if (!state.profile) throw new Error("Install Mod Organizer 2 first (INIs live in its profile).");
      return file === "SkyrimPrefs.ini" ? prefsIni : file === "Skyrim.ini" ? skyrimIni : "; SkyrimCustom.ini — your overrides go here\r\n";
    },
    aiContext: async () =>
      `# Sovngarde — Skyrim setup context\n\n> Preview data from the browser mock.\n\n## Overview\n\n- Ready to play: **${status().ready ? "yes" : "no"}**\n- Target game version: 1.5.97.0\n- Stock Game: \`${settings.workspaceRoot}\\Stock Game\`\n- Mod Organizer 2: ${state.mo2 ? "2.5.2" : "not installed"}\n\n## Player preferences\n\n- Graphics preset: ${settings.graphicsPreset}\n- Adult (NSFW) mods: **${settings.allowAdultContent ? "allowed" : "not allowed"}**\n`,
    verifyStock: async () => {
      await sleep(1200);
      return { checked: 182, missing: [], modified: [], ok: true };
    },
    playGame: async () => {
      if (gameRunning()) throw new Error("Skyrim is already running.");
      await sleep(400);
      mo2Open = true;
      mo2Profile = "Default";
      if (state.profile) state.appliedPreset = resolvePreset(settings.graphicsPreset, hardware.gpu);
      gameFrom = Date.now() + 3500;
      gameUntil = gameFrom + 45_000;
    },
    playCandidate: async () => {
      if (!candidate) throw new Error("There's no release candidate to test: MO2 has no Curation profile.");
      if (gameRunning()) throw new Error("Skyrim is already running.");
      await sleep(400);
      mo2Open = true;
      mo2Profile = CANDIDATE_PROFILE;
      gameFrom = Date.now() + 3500;
      gameUntil = gameFrom + 45_000;
    },
    // The mock test walks through the phases in about 15 s and reports things to look at.
    testGame: async (forCandidate) => {
      if (forCandidate && !candidate) throw new Error("There's no release candidate to test: MO2 has no Curation profile.");
      if (gameRunning()) throw new Error("Skyrim is already running.");
      testCancelled = false;
      const startedAt = new Date();
      const phase = async (next: GameTestPhase, ms: number) => {
        if (testCancelled) throw new Error("Operation cancelled");
        testPhaseHandlers.forEach((h) => h(next));
        await sleep(ms);
      };
      try {
        await phase("launching", 1500);
        mo2Open = true;
        mo2Profile = forCandidate ? CANDIDATE_PROFILE : "Default";
        gameFrom = Date.now();
        gameUntil = Infinity;
        await phase("loading", 3500);
        await phase("shaders", 5000);
        await phase("settling", 3500);
        await phase("closing", 1500);
      } finally {
        gameUntil = Date.now();
        mo2Open = false;
      }
      lastGameTest = { ...sampleGameTest("warnings", startedAt), totalSecs: Math.round((Date.now() - startedAt.getTime()) / 1000) };
      return lastGameTest;
    },
    cancelGameTest: async () => {
      testCancelled = true;
    },
    lastGameTest: async () => lastGameTest,
    // The mock in-world test compiles the shaders first, walks the tour in about 30 s and passes.
    testWorld: async (forCandidate) => {
      if (forCandidate && !candidate) throw new Error("There's no release candidate to test: MO2 has no Curation profile.");
      if (gameRunning()) throw new Error("Skyrim is already running.");
      testCancelled = false;
      const startedAt = new Date();
      const total = WORLD_TOUR.length;
      const show = async (progress: WorldProgress, ms: number) => {
        if (testCancelled) throw new Error("Operation cancelled");
        worldHandlers.forEach((h) => h(progress));
        await sleep(ms);
      };
      try {
        await show({ phase: "preparing", done: 0, total, current: null, launch: 0 }, 1500);
        mo2Open = true;
        mo2Profile = "SovngardeTest";
        gameFrom = Date.now();
        gameUntil = Infinity;
        // Community Shaders' cache is out of date in the mock: a start at the main menu for the shaders first.
        await show({ phase: "shaders", done: 0, total, current: null, launch: 1 }, 3000);
        await show({ phase: "launching", done: 0, total, current: null, launch: 1 }, 1500);
        await show({ phase: "loading", done: 0, total, current: null, launch: 1 }, 3000);
        for (let i = 0; i < total; i++) {
          await show({ phase: "testing", done: i, total, current: WORLD_TOUR[i]![2], launch: 1 }, 1000);
        }
        await show({ phase: "saveLoad", done: total, total, current: null, launch: 2 }, 3000);
        await show({ phase: "closing", done: total, total, current: null, launch: 2 }, 1500);
      } finally {
        gameUntil = Date.now();
        mo2Open = false;
        mo2Profile = CANDIDATE_PROFILE;
      }
      lastWorldTest = { ...sampleWorldTest("shaders", startedAt), totalSecs: Math.round((Date.now() - startedAt.getTime()) / 1000) };
      return lastWorldTest;
    },
    lastWorldTest: async () => lastWorldTest,
    openWorldShots: async () => {},
    openMo2: async () => {
      mo2Open = true;
    },
    playSession: async () => ({ mo2Running: mo2Open, gameRunning: gameRunning(), profile: mo2Profile }),
    quitAfterGame: async () => {},
    cancelQuitAfterGame: async () => {},
    openFolder: async () => {},
    openGameLog: async () => {},
    openSteam: async () => {},
    modlistStatus: async () => modlistStatus(),
    steamConsoleStatus: async () => ({ steamFound: true, logFound: true, depots: consoleDepots.map((d) => ({ ...d })) }),
    openLink: async (url) => {
      window.open(url, "_blank", "noopener");
      // As if the player ran Microsoft's installer: the next check finds it.
      if (url === VC_URL) setTimeout(() => { state.vcVersion = "14.51.36247"; }, 1500);
    },
    onListUpdate: async () => () => undefined,
    screenResolution: async () => [Math.round(window.screen.width * window.devicePixelRatio), Math.round(window.screen.height * window.devicePixelRatio)],
    graphicsInfo: async (next) => mockGraphicsInfo(next, hardware, graphicsProfiles()),
    markListOptionsSeen: async () => {
      state.optionsUnseen = [];
      return status();
    },
    openDisplaySettings: async () => {},
    bridgeInfo: async () => ({
      executable: "C:\\Users\\you\\AppData\\Local\\Sovngarde\\sovngarde-desktop.exe",
      claudeCommand: 'claude mcp add sovngarde -- "C:\\Users\\you\\AppData\\Local\\Sovngarde\\sovngarde-desktop.exe" mcp',
      mcpJson: JSON.stringify(
        { mcpServers: { sovngarde: { command: "C:\\Users\\you\\AppData\\Local\\Sovngarde\\sovngarde-desktop.exe", args: ["mcp"] } } },
        null,
        2,
      ),
      contextFile: `${settings.workspaceRoot}\\AI_CONTEXT.md`,
    }),
    nexusConnect: async (apiKey) => {
      await sleep(1100);
      if (apiKey.trim().length < 16) throw new Error("That doesn't look like a Nexus Mods API key.");
      settings = {
        ...settings,
        nexus: {
          userId: 1,
          name: "Dovahkiin",
          // `?nexus=free` previews a free account.
          isPremium: new URLSearchParams(window.location.search).get("nexus") !== "free",
          isSupporter: true,
          profileUrl: null,
          validatedAt: new Date().toISOString(),
          sharedWithMo2: true,
        },
      };
      persist();
      return settings.nexus!;
    },
    nexusDisconnect: async () => {
      settings = { ...settings, nexus: null };
      persist();
    },
    pickFolder: async () => "D:\\Games\\Sovngarde",
    updateStatus: async () => update,
    updateCheck: async () => {
      if (update.phase === "dev" || update.phase === "notConfigured" || update.phase === "checking" || update.phase === "downloading") return;
      const before = update;
      // A check with an update waiting only looks for a newer one, quietly.
      if (before.phase !== "ready") setUpdate({ ...before, phase: "checking", error: null });
      await sleep(1400);
      setUpdate(before.phase === "ready" ? { ...before, checkedAt: new Date().toISOString() } : { ...mockUpdate(null), checkedAt: new Date().toISOString() });
    },
    updateApply: async () => {
      if (running) return "run";
      if (gameRunning()) return "game";
      await sleep(700);
      console.info("[mock] Sovngarde would close now, update and open again.");
      return null;
    },
    onUpdate: async (handler) => {
      updateHandlers.add(handler);
      return () => updateHandlers.delete(handler);
    },
    onEvent: async (handler) => {
      eventHandlers.add(handler);
      return () => eventHandlers.delete(handler);
    },
    onRunFinished: async (handler) => {
      finishHandlers.add(handler);
      return () => finishHandlers.delete(handler);
    },
    onGameTestPhase: async (handler) => {
      testPhaseHandlers.add(handler);
      return () => testPhaseHandlers.delete(handler);
    },
    onWorldTestProgress: async (handler) => {
      worldHandlers.add(handler);
      return () => worldHandlers.delete(handler);
    },
    onCloseRequested: async (handler) => {
      closeHandlers.add(handler);
      if (scenarioId === "ready-close-playing") setTimeout(handler, 300);
      return () => closeHandlers.delete(handler);
    },
    window: {
      minimize: async () => {},
      toggleMaximize: async () => {},
      // The browser tab cannot close itself; the prompt shows as it would in the app.
      close: async () => {
        if (gameRunning() && mo2Open) closeHandlers.forEach((h) => h());
      },
    },
  };
}
