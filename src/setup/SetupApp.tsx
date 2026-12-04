// The setup window (crates/setup): install, update, reinstall and uninstall, in the app's own look.
// One page; `init` (from Rust) says which mode and state it opens in. Every string is in src/lib/i18n.ts (`setup`).

import clsx from "clsx";
import type { LucideIcon } from "lucide-react";
import {
  AlertTriangle,
  ArrowRight,
  Copy,
  Check,
  ExternalLink,
  FolderOpen,
  Minus,
  Monitor,
  Mountain,
  Puzzle,
  RefreshCw,
  RotateCcw,
  ShieldCheck,
  Trash2,
  X,
} from "lucide-react";
import { AnimatePresence, motion, useReducedMotion, type Variants } from "motion/react";
import { useCallback, useEffect, useMemo, useRef, useState, type ReactNode } from "react";
import { Sky } from "@/components/Background";
import { Button, Switch } from "@/components/ui";
import { ProgressBar } from "@/components/ProgressBar";
import { useT } from "@/lib/i18n";
import { EASE_OUT_EXPO, spring } from "@/lib/motion";
import { useStore } from "@/lib/store";
import type { Language } from "@/lib/types";
import { frozenScreen, init, onMessage, send, type FromNative, type InstallResult, type StepId, type StepState } from "./bridge";
import { Crest, type CrestMood } from "./Crest";

type Screen = "start" | "progress" | "done" | "error" | "confirm" | "removed";

const ISSUES_URL = "https://github.com/ldallacqua/sovngarde/issues";
const UNINSTALL = init.mode === "uninstall";

/** Crest position and size per screen (window: 760 × 600). */
const CREST: Record<Screen, { y: number; size: number }> = {
  start: { y: 58, size: 104 },
  progress: { y: 52, size: 70 },
  done: { y: 66, size: 100 },
  error: { y: 56, size: 84 },
  confirm: { y: 52, size: 78 },
  removed: { y: 70, size: 96 },
};

const screenVariants: Variants = {
  enter: { opacity: 0 },
  center: { opacity: 1, transition: { staggerChildren: 0.065, delayChildren: 0.12 } },
  exit: { opacity: 0, y: -10, filter: "blur(6px)", transition: { duration: 0.22, ease: [0.4, 0, 1, 1] } },
};
const item: Variants = {
  enter: { opacity: 0, y: 14, filter: "blur(6px)" },
  center: { opacity: 1, y: 0, filter: "blur(0px)", transition: { duration: 0.62, ease: EASE_OUT_EXPO } },
};

/** A long path cut in the middle by whole folders: "C:\…\Local\Programs\Sovngarde". */
function shorten(path: string, max = 46) {
  if (path.length <= max) return path;
  const parts = path.split("\\");
  const head = parts[0] ?? "";
  let tail = parts[parts.length - 1] ?? "";
  for (let i = parts.length - 2; i > 0; i--) {
    const next = `${parts[i]}\\${tail}`;
    if (head.length + 3 + next.length > max) break;
    tail = next;
  }
  const out = `${head}\\…\\${tail}`;
  return out.length <= max ? out : `…${path.slice(-(max - 1))}`;
}

function initialScreen(): Screen {
  const frozen = frozenScreen as Screen | null;
  if (frozen && ["start", "progress", "done", "error", "confirm", "removed"].includes(frozen)) return frozen;
  if (UNINSTALL) return "confirm";
  return init.auto ? "progress" : "start";
}

type Steps = Partial<Record<StepId, { state: StepState; fraction?: number }>>;

function frozenSteps(screen: Screen): Steps {
  if (screen !== "progress") return {};
  return UNINSTALL
    ? { close: { state: "ok" }, files: { state: "running", fraction: 0.4 } }
    : { files: { state: "running", fraction: 0.62 } };
}

export function SetupApp() {
  const t = useT();
  const reduced = useReducedMotion();
  const language = useStore((s) => s.language);
  const [screen, setScreen] = useState<Screen>(initialScreen);
  const [steps, setSteps] = useState<Steps>(() => frozenSteps(initialScreen()));
  const [result, setResult] = useState<(InstallResult & { left: string[] }) | null>(
    frozenScreen === "done" || frozenScreen === "removed"
      ? { version: init.version, dir: init.dir, desktopShortcut: true, updatedFrom: init.installedVersion, left: [] }
      : null,
  );
  const [error, setError] = useState<string | null>(
    frozenScreen === "error" ? "C:\\Users\\voce\\AppData\\Local\\Programs\\Sovngarde\\Sovngarde.exe: Access is denied. (os error 5)" : null,
  );
  const [reopened, setReopened] = useState(init.auto && frozenScreen === "done");
  const [appRunning, setAppRunning] = useState(init.appRunning);
  const [dir, setDir] = useState(init.dir);
  const [dirError, setDirError] = useState(false);
  const [desktop, setDesktop] = useState(true);
  const [deleteSettings, setDeleteSettings] = useState(false);
  const [busyNote, setBusyNote] = useState(false);
  const [waitedForApp, setWaitedForApp] = useState(init.auto);
  const working = screen === "progress";

  const start = useCallback(() => {
    setSteps({});
    setError(null);
    setScreen("progress");
    if (UNINSTALL) send({ t: "uninstall", deleteSettings });
    else send({ t: "install", desktopShortcut: desktop });
  }, [deleteSettings, desktop]);

  // Messages from Rust.
  useEffect(
    () =>
      onMessage((m: FromNative) => {
        switch (m.t) {
          case "dir":
            setDirError(!m.ok);
            if (m.ok) setDir(m.dir);
            break;
          case "step":
            if (m.id === "wait") setWaitedForApp(true);
            setSteps((s) => ({ ...s, [m.id]: { state: m.state, fraction: m.fraction } }));
            break;
          case "done":
            if (m.ok) {
              setResult(m.result);
              setReopened(!!m.reopened);
              setScreen(UNINSTALL ? "removed" : "done");
            } else {
              setError(m.error);
              setScreen("error");
            }
            break;
          case "busy":
            setBusyNote(true);
            break;
          case "appRunning":
            setAppRunning(m.running);
            break;
          default:
            break;
        }
      }),
    [],
  );

  // Show the window once the first frame is painted; an update from the app starts by itself.
  useEffect(() => {
    requestAnimationFrame(() => requestAnimationFrame(() => send({ t: "ready" })));
    if (init.auto && !frozenScreen) {
      const timer = setTimeout(() => send({ t: "install", desktopShortcut: false }), reduced ? 0 : 650);
      return () => clearTimeout(timer);
    }
  }, [reduced]);

  // After an update the app reopens; this window steps aside.
  useEffect(() => {
    if (screen === "done" && reopened && !frozenScreen) {
      const timer = setTimeout(() => send({ t: "close" }), 2800);
      return () => clearTimeout(timer);
    }
  }, [screen, reopened]);

  useEffect(() => {
    if (!busyNote) return;
    const timer = setTimeout(() => setBusyNote(false), 3500);
    return () => clearTimeout(timer);
  }, [busyNote]);

  const mood: CrestMood =
    screen === "progress" ? "working" : screen === "done" ? "ok" : screen === "error" ? "error" : screen === "removed" ? "gone" : "idle";
  const crest = CREST[screen];

  // Enter runs the screen's main action; Escape closes (Rust refuses while working).
  const primary = useRef<HTMLButtonElement | null>(null);
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape") send({ t: "close" });
      else if (e.key === "Enter" && !(document.activeElement instanceof HTMLButtonElement)) primary.current?.click();
      if ((e.ctrlKey && ["r", "p", "f", "u", "s"].includes(e.key.toLowerCase())) || e.key === "F5") e.preventDefault();
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, []);

  return (
    <div
      className="fixed inset-0 overflow-hidden"
      onMouseDown={(e) => {
        if (e.button !== 0 || e.detail > 1) return;
        if ((e.target as HTMLElement).closest("button, a, input, label, .selectable")) return;
        send({ t: "drag" });
      }}
      onContextMenu={(e) => {
        if (!(e.target as HTMLElement).closest(".selectable")) e.preventDefault();
      }}
    >
      <Sky ready={screen === "done"} running={working} />
      <TopBar language={language} />
      <Crest mood={mood} size={crest.size} y={crest.y} />

      <AnimatePresence mode="wait" initial={!reduced}>
        <motion.main
          key={screen}
          variants={screenVariants}
          initial="enter"
          animate="center"
          exit="exit"
          className="absolute inset-0 flex flex-col items-center px-12 text-center"
          style={{ paddingTop: crest.y + crest.size + (screen === "start" ? 22 : 26) }}
        >
          {screen === "start" && (
            <StartScreen
              primary={primary}
              dir={dir}
              dirError={dirError}
              desktop={desktop}
              setDesktop={setDesktop}
              appRunning={appRunning}
              onInstall={start}
            />
          )}
          {screen === "progress" && <ProgressScreen steps={steps} deleteSettings={deleteSettings} waitedForApp={waitedForApp} busyNote={busyNote} />}
          {screen === "done" && <DoneScreen primary={primary} result={result} reopened={reopened} />}
          {screen === "error" && <ErrorScreen primary={primary} error={error ?? ""} onRetry={start} />}
          {screen === "confirm" && (
            <ConfirmScreen
              primary={primary}
              appRunning={appRunning}
              deleteSettings={deleteSettings}
              setDeleteSettings={setDeleteSettings}
              onUninstall={start}
            />
          )}
          {screen === "removed" && <RemovedScreen primary={primary} left={result?.left ?? []} deleteSettings={deleteSettings} />}
        </motion.main>
      </AnimatePresence>

      <span className="sr-only" aria-live="polite">
        {screen === "progress" ? t(UNINSTALL ? "setup.uninstalling" : init.state === "update" || init.auto ? "setup.updating" : "setup.installing") : ""}
      </span>
    </div>
  );
}

/* ───────────── Chrome ───────────── */

function TopBar({ language }: { language: Language }) {
  const t = useT();
  const options: { value: Language; label: string }[] = [
    { value: "en-US", label: "EN" },
    { value: "pt-BR", label: "PT" },
  ];
  return (
    <header className="absolute inset-x-0 top-0 z-20 flex h-11 items-center justify-between pl-3">
      <div className="flex h-7 items-center rounded-full border border-white/[0.08] bg-black/30 p-[3px] backdrop-blur-md">
        {options.map((o) => {
          const active = language === o.value;
          return (
            <button
              key={o.value}
              type="button"
              title={o.value}
              aria-pressed={active}
              onClick={() => useStore.setState({ language: o.value })}
              className={clsx(
                "relative h-full rounded-full px-2.5 text-[11px] font-semibold tracking-wider transition-colors",
                active ? "text-ink-950" : "text-snow-400 hover:text-snow-100",
              )}
            >
              {active && <motion.span layoutId="setup-lang" transition={spring} className="absolute inset-0 rounded-full bg-snow-100" />}
              <span className="relative">{o.label}</span>
            </button>
          );
        })}
      </div>
      <div className="flex h-full items-stretch">
        <button
          type="button"
          aria-label={t("window.minimize")}
          onClick={() => send({ t: "minimize" })}
          className="grid w-[46px] place-items-center text-snow-400 transition-colors duration-150 hover:bg-white/[0.07] hover:text-snow-50"
        >
          <Minus className="size-4" />
        </button>
        <button
          type="button"
          aria-label={t("window.close")}
          onClick={() => send({ t: "close" })}
          className="grid w-[46px] place-items-center text-snow-400 transition-colors duration-150 hover:bg-[#e81123] hover:text-white"
        >
          <X className="size-4" />
        </button>
      </div>
    </header>
  );
}

function Title({ children, gilded }: { children: ReactNode; gilded?: boolean }) {
  return (
    <motion.h1
      variants={item}
      className={clsx(
        "font-display font-semibold",
        gilded ? "text-gilded text-[40px] leading-none font-bold tracking-[0.3em] [margin-right:-0.3em]" : "text-[27px] leading-tight text-snow-50",
      )}
    >
      {children}
    </motion.h1>
  );
}

function Body({ children, className }: { children: ReactNode; className?: string }) {
  return (
    <motion.p variants={item} className={clsx("mt-2.5 max-w-[470px] text-[13.5px] leading-relaxed text-pretty text-snow-300", className)}>
      {children}
    </motion.p>
  );
}

function Pill({ tone, children }: { tone: "gold" | "moss" | "amber"; children: ReactNode }) {
  const dot = tone === "gold" ? "bg-gold-300" : tone === "moss" ? "bg-moss-400" : "bg-amber-glow";
  return (
    <motion.div
      variants={item}
      className="mt-3 inline-flex items-center gap-2 rounded-full border border-white/10 bg-white/[0.05] px-3 py-1 text-[12.5px] font-medium text-snow-200 tabular-nums backdrop-blur-md"
    >
      <span className={clsx("size-[7px] rounded-full shadow-[0_0_10px_currentColor]", dot)} />
      {children}
    </motion.div>
  );
}

/** A dark backing for the primary button, so its dimmed (disabled) look doesn't show the mountains through. */
function Solid({ children }: { children: ReactNode }) {
  return <span className="inline-flex rounded-2xl bg-ink-950">{children}</span>;
}

function Actions({ children }: { children: ReactNode }) {
  return (
    <motion.div variants={item} className="mt-6 flex flex-wrap items-center justify-center gap-2.5">
      {children}
    </motion.div>
  );
}

function Note({ icon: Icon, tone = "muted", children }: { icon: LucideIcon; tone?: "muted" | "warn"; children: ReactNode }) {
  return (
    <motion.p
      variants={item}
      className={clsx("mt-4 max-w-[480px] text-balance text-[12.5px] leading-relaxed", tone === "warn" ? "text-amber-glow" : "text-snow-400")}
    >
      {/* Inline, so the icon stays by the first word when the text wraps. */}
      <Icon className="mr-1.5 inline size-3.5 -translate-y-px align-middle" strokeWidth={2.1} />
      {children}
    </motion.p>
  );
}

/** "Sovngarde is open": the main action waits for the app to close. */
function AppOpenNotice() {
  const t = useT();
  return (
    <motion.div
      initial={{ opacity: 0, height: 0, marginTop: 0 }}
      animate={{ opacity: 1, height: "auto", marginTop: 16 }}
      exit={{ opacity: 0, height: 0, marginTop: 0 }}
      transition={{ duration: 0.4, ease: EASE_OUT_EXPO }}
      className="w-[440px] overflow-hidden"
    >
      <div className="flex items-start gap-3 rounded-2xl border border-frost-300/20 bg-frost-300/[0.07] px-4 py-3 text-left backdrop-blur-md">
        <span className="relative mt-1.5 flex size-2 shrink-0">
          <span className="absolute inset-0 animate-ping-soft rounded-full bg-frost-300" />
          <span className="relative size-2 rounded-full bg-frost-300" />
        </span>
        <div>
          <div className="text-[13px] font-semibold text-frost-100">{t("setup.appOpen")}</div>
          <div className="mt-0.5 text-[12.5px] text-snow-300">{t("setup.appOpenBody")}</div>
        </div>
      </div>
    </motion.div>
  );
}

/* ───────────── Install: start ───────────── */

function StartScreen({
  primary,
  dir,
  dirError,
  desktop,
  setDesktop,
  appRunning,
  onInstall,
}: {
  primary: React.RefObject<HTMLButtonElement | null>;
  dir: string;
  dirError: boolean;
  desktop: boolean;
  setDesktop: (v: boolean) => void;
  appRunning: boolean;
  onInstall: () => void;
}) {
  const t = useT();
  const v = { version: init.version };
  const vi = { version: init.installedVersion ?? "" };
  const mb = Math.max(1, Math.round(init.size / 1_048_576));
  const blocked = appRunning;

  let pill: ReactNode = null;
  let body: ReactNode;
  let actions: ReactNode;
  switch (init.state) {
    case "update":
      pill = (
        <Pill tone="gold">
          <span className="text-snow-400">{init.installedVersion}</span>
          <Flow />
          <span className="text-snow-50">{init.version}</span>
        </Pill>
      );
      body = t("setup.updateBody");
      actions = (
        <Solid>
          <Button ref={primary} variant="primary" size="xl" icon={RefreshCw} disabled={blocked} onClick={onInstall} className="min-w-[230px]">
            {t("setup.update")}
          </Button>
        </Solid>
      );
      break;
    case "same":
      pill = <Pill tone="moss">{t("setup.samePill", vi)}</Pill>;
      body = t("setup.sameBody");
      actions = (
        <>
          <Solid>
            <Button ref={primary} variant="primary" size="xl" trailingIcon={ArrowRight} disabled={blocked} onClick={() => send({ t: "open" })} className="min-w-[230px]">
              {t("setup.open")}
            </Button>
          </Solid>
          <Button variant="secondary" size="lg" icon={RotateCcw} disabled={blocked} onClick={onInstall}>
            {t("setup.reinstall")}
          </Button>
        </>
      );
      break;
    case "newer":
      pill = <Pill tone="amber">{t("setup.newerPill", vi)}</Pill>;
      body = t("setup.newerBody", v);
      actions = (
        <>
          <Solid>
            <Button ref={primary} variant="primary" size="xl" trailingIcon={ArrowRight} disabled={blocked} onClick={() => send({ t: "open" })} className="min-w-[230px]">
              {t("setup.open")}
            </Button>
          </Solid>
          <Button variant="secondary" size="lg" disabled={blocked} onClick={onInstall}>
            {t("setup.installAnyway", v)}
          </Button>
        </>
      );
      break;
    default:
      body = t("setup.pitch");
      actions = (
        <Solid>
          <Button ref={primary} variant="primary" size="xl" trailingIcon={ArrowRight} disabled={blocked} onClick={onInstall} className="min-w-[230px]">
            {t("setup.install")}
          </Button>
        </Solid>
      );
  }

  return (
    <>
      <Title gilded>SOVNGARDE</Title>
      <motion.p variants={item} className="mt-2.5 font-display text-[13px] tracking-[0.14em] text-gold-200/80">
        {t("app.tagline")}
      </motion.p>
      {pill}
      <Body className="mt-3">{body}</Body>
      {init.state === "new" && (
        <motion.div variants={item} className="mt-4 flex gap-2">
          <Chip icon={Mountain}>{t("setup.chips.game")}</Chip>
          <Chip icon={Puzzle}>{t("setup.chips.mods")}</Chip>
          <Chip icon={RefreshCw}>{t("setup.chips.updates")}</Chip>
        </motion.div>
      )}
      <AnimatePresence initial={false}>{blocked && <AppOpenNotice key="open" />}</AnimatePresence>
      <Actions>{actions}</Actions>

      <motion.div
        variants={item}
        className="mt-5 w-[460px] divide-y divide-white/[0.06] rounded-2xl border border-white/[0.08] bg-ink-950/55 text-left text-[12.5px] backdrop-blur-xl"
      >
        <div className="flex h-10 items-center gap-2.5 px-3.5">
          <FolderOpen className="size-4 shrink-0 text-snow-400" strokeWidth={2} />
          <span className="shrink-0 text-snow-400">{t(init.canChangeDir ? "setup.installsTo" : "setup.installedIn")}</span>
          <span className="selectable min-w-0 flex-1 truncate font-mono text-[11.5px] text-snow-200" title={dir}>
            {shorten(dir, 34)}
          </span>
          {init.canChangeDir && (
            <button
              type="button"
              onClick={() => send({ t: "pickDir", title: t("setup.pickTitle"), start: dir })}
              className="shrink-0 rounded-md px-1.5 py-0.5 font-semibold text-gold-200 transition-colors hover:bg-gold-300/10 hover:text-gold-100"
            >
              {t("setup.change")}
            </button>
          )}
        </div>
        {init.state === "new" && (
          <label className="flex h-10 cursor-pointer items-center gap-2.5 px-3.5">
            <Monitor className="size-4 shrink-0 text-snow-400" strokeWidth={2} />
            <span className="flex-1 text-snow-300">{t("setup.desktopShortcut")}</span>
            <Switch checked={desktop} onChange={setDesktop} label={t("setup.desktopShortcut")} />
          </label>
        )}
      </motion.div>
      <AnimatePresence>
        {dirError && (
          <motion.p
            initial={{ opacity: 0, y: -4 }}
            animate={{ opacity: 1, y: 0 }}
            exit={{ opacity: 0 }}
            className="mt-2 max-w-[440px] text-[12.5px] text-ember-300"
          >
            {t("setup.notWritable")}
          </motion.p>
        )}
      </AnimatePresence>

      <motion.footer variants={item} className="absolute inset-x-0 bottom-3.5 text-[11.5px] tracking-wide text-snow-400 [text-shadow:0_1px_3px_rgb(0_0_0/0.7)]">
        {t("setup.version", { version: init.version })}
        <span className="mx-2 opacity-50">·</span>
        {t("setup.footer", { mb })}
      </motion.footer>
    </>
  );
}

function Flow() {
  return (
    <span className="inline-flex gap-[3px]" aria-hidden>
      {[0, 0.18, 0.36].map((d) => (
        <motion.i
          key={d}
          className="block size-1 rounded-full bg-gold-300"
          animate={{ opacity: [0.2, 1, 0.2], x: [0, 2, 0] }}
          transition={{ duration: 1.4, delay: d, repeat: Infinity, ease: "easeInOut" }}
        />
      ))}
    </span>
  );
}

function Chip({ icon: Icon, children }: { icon: LucideIcon; children: ReactNode }) {
  return (
    <motion.div
      whileHover={{ y: -2 }}
      transition={spring}
      className="flex items-center gap-2 rounded-xl border border-white/[0.08] bg-white/[0.04] py-1.5 pr-3 pl-1.5 text-[12px] whitespace-nowrap text-snow-300 backdrop-blur-md"
    >
      <span className="grid size-6 place-items-center rounded-lg bg-gold-300/[0.13] text-gold-200">
        <Icon className="size-3.5" strokeWidth={2.1} />
      </span>
      {children}
    </motion.div>
  );
}

/* ───────────── Progress ───────────── */

const WEIGHTS: Record<StepId, number> = { wait: 0, files: 0.8, shortcuts: 0.1, register: 0.1, close: 0.15, settings: 0.1 };
const UNINSTALL_WEIGHTS: Partial<Record<StepId, number>> = { close: 0.15, files: 0.6, settings: 0.1, register: 0.15 };

function ProgressScreen({ steps, deleteSettings, waitedForApp, busyNote }: { steps: Steps; deleteSettings: boolean; waitedForApp: boolean; busyNote: boolean }) {
  const t = useT();
  const order: StepId[] = UNINSTALL
    ? ["close", "files", ...(deleteSettings ? (["settings"] as StepId[]) : []), "register"]
    : [...(waitedForApp ? (["wait"] as StepId[]) : []), "files", "shortcuts", "register"];
  const label = (id: StepId) =>
    UNINSTALL && id === "files" ? t("setup.steps.removeFiles") : UNINSTALL && id === "register" ? t("setup.steps.unregister") : t(`setup.steps.${id}`);
  const weight = (id: StepId) => (UNINSTALL ? UNINSTALL_WEIGHTS[id] ?? 0 : WEIGHTS[id]);
  const total = order.reduce((sum, id) => sum + weight(id), 0) || 1;
  const done = order.reduce((sum, id) => {
    const s = steps[id];
    if (!s) return sum;
    return sum + weight(id) * (s.state === "running" ? s.fraction ?? 0.35 : 1);
  }, 0);
  const fraction = done / total;
  const waiting = steps.wait?.state === "running";
  const title = UNINSTALL ? "setup.uninstalling" : init.state === "update" || init.auto ? "setup.updating" : "setup.installing";

  return (
    <>
      <Title>{t(title)}</Title>
      <motion.div variants={item} className="text-gilded mt-1.5 font-display text-[50px] leading-none font-bold tabular-nums">
        {waiting ? "…" : <Percent value={fraction} />}
      </motion.div>
      <motion.div variants={item} className="mt-4 w-[440px]">
        <ProgressBar fraction={waiting ? null : fraction} active tone="gold" size="md" label={t(title)} />
      </motion.div>
      <motion.ul
        variants={item}
        className="mt-6 w-[440px] rounded-2xl border border-white/[0.08] bg-ink-950/60 p-1.5 text-left backdrop-blur-xl"
      >
        {order.map((id) => (
          <StepRow key={id} label={label(id)} state={steps[id]?.state} />
        ))}
      </motion.ul>
      <motion.p variants={item} className={clsx("mt-4 min-h-[18px] text-[12.5px] transition-colors", busyNote ? "text-amber-glow" : "text-snow-400")}>
        {busyNote ? t(UNINSTALL ? "setup.busyUninstall" : "setup.busy") : waiting ? t("setup.hintWait") : t("setup.hint")}
      </motion.p>
    </>
  );
}

function Percent({ value }: { value: number }) {
  const [shown, setShown] = useState(0);
  useEffect(() => setShown(Math.round(Math.max(0, Math.min(1, value)) * 100)), [value]);
  return (
    <>
      {shown}
      <span className="ml-0.5 text-[26px] opacity-75">%</span>
    </>
  );
}

function StepRow({ label, state }: { label: string; state: StepState | undefined }) {
  return (
    <li
      className={clsx(
        "relative flex h-10 items-center gap-3 rounded-xl px-3 text-[13px] transition-colors duration-300",
        state === "running" ? "bg-gold-300/[0.07] text-snow-50" : state ? "text-snow-200" : "text-snow-400",
      )}
    >
      <span className="relative grid size-5 shrink-0 place-items-center">
        <AnimatePresence mode="popLayout" initial={false}>
          {!state && <motion.span key="wait" exit={{ scale: 0.5, opacity: 0 }} className="size-[18px] rounded-full border-[1.5px] border-dashed border-white/20" />}
          {state === "running" && (
            <motion.svg key="run" viewBox="0 0 24 24" className="size-5 animate-spin text-gold-300" initial={{ scale: 0.5, opacity: 0 }} animate={{ scale: 1, opacity: 1 }} exit={{ scale: 0.5, opacity: 0 }}>
              <circle cx="12" cy="12" r="9" fill="none" stroke="currentColor" strokeOpacity="0.18" strokeWidth="2.4" />
              <path d="M12 3a9 9 0 0 1 9 9" fill="none" stroke="currentColor" strokeWidth="2.4" strokeLinecap="round" />
            </motion.svg>
          )}
          {state === "ok" && (
            <motion.span
              key="ok"
              className="grid size-5 place-items-center rounded-full bg-[linear-gradient(140deg,var(--color-gold-100),var(--color-gold-400))] text-ink-950 shadow-[0_4px_12px_-4px_rgb(233_196_106/0.8)]"
              initial={{ scale: 0 }}
              animate={{ scale: 1 }}
              transition={{ type: "spring", stiffness: 520, damping: 16 }}
            >
              <Check className="size-3" strokeWidth={3.4} />
            </motion.span>
          )}
          {state === "warn" && (
            <motion.span key="warn" className="grid size-5 place-items-center rounded-full bg-amber-glow text-[12px] font-bold text-ink-950" initial={{ scale: 0 }} animate={{ scale: 1 }}>
              !
            </motion.span>
          )}
        </AnimatePresence>
      </span>
      <span className="flex-1">{label}</span>
    </li>
  );
}

/* ───────────── Install: done and error ───────────── */

function DoneScreen({ primary, result, reopened }: { primary: React.RefObject<HTMLButtonElement | null>; result: InstallResult | null; reopened: boolean }) {
  const t = useT();
  const updated = !!result?.updatedFrom && result.updatedFrom !== result.version;
  return (
    <>
      <Title>{updated ? t("setup.updated", { version: result!.version }) : t("setup.done")}</Title>
      <Body>{updated ? t("setup.updatedBody") : t("setup.doneBody")}</Body>
      {reopened ? (
        <motion.div variants={item} className="mt-7 flex items-center gap-2.5 text-[13.5px] text-gold-100">
          <svg viewBox="0 0 24 24" className="size-4 animate-spin text-gold-300" aria-hidden>
            <circle cx="12" cy="12" r="9" fill="none" stroke="currentColor" strokeOpacity="0.2" strokeWidth="2.6" />
            <path d="M12 3a9 9 0 0 1 9 9" fill="none" stroke="currentColor" strokeWidth="2.6" strokeLinecap="round" />
          </svg>
          {t("setup.reopening")}
        </motion.div>
      ) : (
        <>
          <Actions>
            <Button ref={primary} variant="primary" size="xl" trailingIcon={ArrowRight} onClick={() => send({ t: "open" })} className="min-w-[230px]">
              {t("setup.open")}
            </Button>
            <Button variant="ghost" size="lg" onClick={() => send({ t: "close" })}>
              {t("setup.close")}
            </Button>
          </Actions>
          <Note icon={Monitor}>{t(result?.desktopShortcut ? "setup.findItDesktop" : "setup.findIt")}</Note>
        </>
      )}
    </>
  );
}

/** Windows errors that mean another program holds or blocks a file: access denied (5), in use (32). */
const LOCKED = /os error (5|32)\b|access is denied|being used by another process/i;

function ErrorScreen({ primary, error, onRetry }: { primary: React.RefObject<HTMLButtonElement | null>; error: string; onRetry: () => void }) {
  const t = useT();
  const [copied, setCopied] = useState(false);
  const title = UNINSTALL ? "setup.failedUninstall" : init.state === "update" || init.auto ? "setup.failedUpdate" : "setup.failed";
  const keepsOld = !UNINSTALL && (init.state === "update" || init.auto);
  const details = useMemo(() => `Sovngarde ${init.version} (${init.mode}${init.auto ? ", from the app" : ""})\n${error}`, [error]);
  const copy = async () => {
    try {
      await navigator.clipboard.writeText(details);
    } catch {
      const area = document.createElement("textarea");
      area.value = details;
      document.body.appendChild(area);
      area.select();
      document.execCommand("copy");
      area.remove();
    }
    setCopied(true);
    setTimeout(() => setCopied(false), 1800);
  };
  return (
    <>
      <Title>{t(title)}</Title>
      <Body>{keepsOld ? `${t("setup.failedUpdateBody")} ${t("setup.failedBody")}` : t("setup.failedBody")}</Body>
      <motion.pre
        variants={item}
        className="selectable mt-4 max-h-[104px] w-[480px] overflow-auto rounded-xl border border-ember-400/20 bg-black/45 px-3.5 py-2.5 text-left font-mono text-[11.5px] leading-relaxed break-words whitespace-pre-wrap text-ember-200"
      >
        {error}
      </motion.pre>
      {LOCKED.test(error) && <Note icon={AlertTriangle} tone="warn">{t("setup.lockedHint")}</Note>}
      <Actions>
        <Button ref={primary} variant="primary" size="lg" icon={RotateCcw} onClick={onRetry} className="min-w-[180px]">
          {t("setup.tryAgain")}
        </Button>
        <Button variant="secondary" size="lg" icon={copied ? Check : Copy} onClick={copy}>
          {t(copied ? "setup.copied" : "setup.copyDetails")}
        </Button>
        <Button variant="ghost" size="lg" icon={ExternalLink} onClick={() => send({ t: "openUrl", url: ISSUES_URL })}>
          {t("setup.reportIssue")}
        </Button>
      </Actions>
    </>
  );
}

/* ───────────── Uninstall ───────────── */

function ConfirmScreen({
  primary,
  appRunning,
  deleteSettings,
  setDeleteSettings,
  onUninstall,
}: {
  primary: React.RefObject<HTMLButtonElement | null>;
  appRunning: boolean;
  deleteSettings: boolean;
  setDeleteSettings: (v: boolean) => void;
  onUninstall: () => void;
}) {
  const t = useT();
  return (
    <>
      <Title>{t("setup.uninstallTitle")}</Title>
      <Body>{t("setup.uninstallBody")}</Body>
      <motion.div variants={item} className="mt-4 flex w-[480px] items-start gap-3 rounded-2xl border border-aurora-teal/20 bg-aurora-teal/[0.07] px-4 py-3 text-left backdrop-blur-md">
        <ShieldCheck className="mt-0.5 size-[18px] shrink-0 text-aurora-green" strokeWidth={2} />
        <div>
          <div className="text-[13px] font-semibold text-snow-50">{t("setup.gameStays")}</div>
          <div className="mt-0.5 text-[12.5px] leading-relaxed text-snow-300">
            {t("setup.gameStaysBody", { path: init.workspace ?? "C:\\Games\\Sovngarde" })}
          </div>
        </div>
      </motion.div>
      {init.hasSettings && (
        <motion.label
          variants={item}
          className={clsx(
            "mt-2.5 flex w-[480px] cursor-pointer items-start gap-3 rounded-2xl border px-4 py-3 text-left backdrop-blur-md transition-colors duration-300",
            deleteSettings ? "border-ember-400/30 bg-ember-500/[0.08]" : "border-white/[0.08] bg-ink-950/55 hover:bg-white/[0.04]",
          )}
        >
          <div className="flex-1">
            <div className="text-[13px] font-semibold text-snow-50">{t("setup.deleteSettings")}</div>
            <div className="mt-0.5 text-[12.5px] leading-relaxed text-snow-400">{t("setup.deleteSettingsBody")}</div>
          </div>
          <Switch checked={deleteSettings} onChange={setDeleteSettings} tone="ember" label={t("setup.deleteSettings")} />
        </motion.label>
      )}
      <AnimatePresence initial={false}>{appRunning && <AppOpenNotice key="open" />}</AnimatePresence>
      <Actions>
        <Button ref={primary} variant="danger" size="lg" icon={Trash2} disabled={appRunning} onClick={onUninstall} className="min-w-[190px]">
          {t("setup.uninstall")}
        </Button>
        <Button variant="ghost" size="lg" onClick={() => send({ t: "close" })}>
          {t("setup.cancel")}
        </Button>
      </Actions>
      <motion.footer variants={item} className="absolute inset-x-0 bottom-3.5 text-[11.5px] tracking-wide text-snow-400 [text-shadow:0_1px_3px_rgb(0_0_0/0.7)]">
        {t("setup.version", { version: init.version })}
        <span className="mx-2 opacity-50">·</span>
        <span className="font-mono">{shorten(init.dir, 56)}</span>
      </motion.footer>
    </>
  );
}

function RemovedScreen({ primary, left, deleteSettings }: { primary: React.RefObject<HTMLButtonElement | null>; left: string[]; deleteSettings: boolean }) {
  const t = useT();
  return (
    <>
      <Title>{t("setup.removed")}</Title>
      <Body>{t("setup.removedBody", { path: init.workspace ?? "C:\\Games\\Sovngarde" })}</Body>
      {!deleteSettings && init.hasSettings && init.settingsDir && <Note icon={FolderOpen}>{t("setup.settingsKept", { path: init.settingsDir })}</Note>}
      {left.length > 0 && (
        <Note icon={AlertTriangle} tone="warn">
          {t("setup.leftBehind", { paths: left.join(", ") })}
        </Note>
      )}
      <Actions>
        <Button ref={primary} variant="secondary" size="lg" onClick={() => send({ t: "close" })} className="min-w-[160px]">
          {t("setup.close")}
        </Button>
      </Actions>
    </>
  );
}
