import clsx from "clsx";
import {
  AppWindow,
  ArrowRight,
  BrainCircuit,
  Check,
  FastForward,
  FlaskConical,
  Info,
  Play,
  RefreshCw,
  Rocket,
  ShieldCheck,
  SlidersHorizontal,
  Sparkles,
  TriangleAlert,
  X,
} from "lucide-react";
import { AnimatePresence, motion, type Variants } from "motion/react";
import { useEffect, useState } from "react";
import { Button, SectionLabel, StageBlock } from "@/components/ui";
import { formatBytes } from "@/lib/format";
import { UpdateCleanLine, UpdateOptionsLine, updateSummary } from "./ModlistStage";
import { listOptionNames, useT } from "@/lib/i18n";
import { currentStage } from "@/lib/journey";
import { EASE_OUT_EXPO, bouncy } from "@/lib/motion";
import { useStore } from "@/lib/store";
import { CANDIDATE_PROFILE, type Candidate, type ListUpdate } from "@/lib/types";
import { GameSummaryLine } from "../game/GameSummary";
import { DistantWorldCard } from "./DistantWorld";
import { StageShell, useStage } from "./StageShell";
import { StartupTestLink, StartupTestPanel } from "./StartupTest";
import { WorldTestPanel } from "./WorldTest";

// A card that can appear after the stage has entered (a status refresh after a change in MO2, a run that stops), so
// it drives its own variants; the StageBlock inside follows them instead of waiting for the finished entrance.
const lateCard: Variants = {
  enter: { opacity: 0, height: 0 },
  center: { opacity: 1, height: "auto" },
  exit: { opacity: 0, height: 0 },
};

/** Give up waiting for the game to appear after this long (MO2's first launch builds Root Builder's backup). */
const LAUNCH_TIMEOUT_MS = 90_000;

type PlayState = "idle" | "launching" | "playing";
/** What a Play button starts: the installed list, or the curation lab's release candidate. */
type Build = "release" | "candidate";

export function ReadyStage() {
  const t = useT();
  const { status, ack, live, state } = useStage("ready");
  const backend = useStore((s) => s.backend);
  const setView = useStore((s) => s.setView);
  const goToStage = useStore((s) => s.goToStage);
  const run = useStore((s) => s.run);
  const running = useStore((s) => s.running);
  const toast = useStore((s) => s.toast);
  const [launching, setLaunching] = useState<Build | null>(null);
  const session = useStore((s) => s.session);
  const pollSession = useStore((s) => s.pollSession);
  const language = useStore((s) => s.language);
  const ready = state === "done";
  // While a test runs, the game is the test's: the Play buttons wait, and nothing reads as "playing".
  const testing = useStore((s) => s.gameTest.running || s.worldTest.running);
  // The distant world's programs need the game and MO2 closed.
  const making = useStore((s) => s.running && s.runningStep === "distant-world");
  const playing = session?.gameRunning === true && !testing;
  const candidate = status.candidate;
  const candidateRunning = playing && session?.profile === CANDIDATE_PROFILE;
  const playState: PlayState = playing ? "playing" : launching === "release" ? "launching" : "idle";
  const candidateState: PlayState = candidateRunning ? "playing" : launching === "candidate" ? "launching" : "idle";

  // Launching ends once the game shows up, or after a generous timeout.
  useEffect(() => {
    if (playing) setLaunching(null);
  }, [playing]);
  useEffect(() => {
    if (!launching) return;
    const timer = setTimeout(() => setLaunching(null), LAUNCH_TIMEOUT_MS);
    return () => clearTimeout(timer);
  }, [launching]);

  const items = [
    { key: "stock", ok: status.stockGame?.isTargetVersion === true },
    { key: "mo2", ok: status.mo2Configured && status.rootBuilderInstalled },
    { key: "skse", ok: status.skseInstalled },
    { key: "ini", ok: status.profileReady },
    { key: "nexus", ok: status.settings.nexus !== null },
    // An older list that is whole still plays; the update card below offers the newer one.
    { key: "modlist", ok: status.vcRuntime.ok && (status.modlistUpToDate || status.modlistInstalled) },
  ];

  const play = async (build: Build) => {
    if (!backend || playing || launching || testing || making) return;
    setLaunching(build);
    try {
      await (build === "candidate" ? backend.playCandidate() : backend.playGame());
      void pollSession();
    } catch (e) {
      setLaunching(null);
      toast("error", e instanceof Error ? e.message : String(e));
    }
  };

  const next = currentStage(status, ack, live);
  // Settings the last list update brought, until Game options are opened.
  const newOptions = status.listOptions.filter((o) => o.unseen);

  return (
    <StageShell id="ready" hideControls lead={t(ready ? "ready.lead" : status.ready ? "ready.finalCheckLead" : "ready.notYet")}>
      <AnimatePresence mode="wait">
        {ready ? (
          <motion.div
            key="play"
            initial={{ opacity: 0, scale: 0.94 }}
            animate={{ opacity: 1, scale: 1 }}
            exit={{ opacity: 0, scale: 0.96 }}
            transition={{ duration: 0.7, ease: EASE_OUT_EXPO }}
            className="relative flex flex-col items-center gap-5 overflow-hidden rounded-3xl border border-gold-400/20 bg-[radial-gradient(120%_90%_at_50%_0%,rgb(233_196_106/0.16),transparent_60%)] px-8 py-10"
          >
            <Embers />
            <PlayButton
              state={playState}
              blocked={launching === "candidate" || testing || making}
              onClick={() => void play("release")}
              label={t(playState === "playing" ? "ready.playing" : playState === "launching" ? "ready.launching" : "ready.play")}
            />
            {candidate && !candidateRunning && status.modlistInstalledVersion && (
              <p className="relative -mt-1 font-display text-[12px] font-semibold tracking-[0.12em] text-gold-200/80 uppercase">
                {t("ready.candidate.release", { version: status.modlistInstalledVersion })}
              </p>
            )}
            <AnimatePresence mode="wait" initial={false}>
              <motion.p
                key={testing ? "testing" : making ? "making" : candidateRunning ? "candidate" : playing ? "playing" : "steam"}
                aria-live="polite"
                initial={{ opacity: 0, y: 4 }}
                animate={{ opacity: 1, y: 0 }}
                exit={{ opacity: 0, y: -4 }}
                transition={{ duration: 0.25 }}
                className="relative max-w-[440px] text-center text-[12.5px] text-snow-300"
              >
                {t(testing ? "ready.testingHint" : making ? "ready.distant.playHint" : candidateRunning ? "ready.candidate.runningHint" : playing ? "ready.playingHint" : "ready.steam")}
              </motion.p>
            </AnimatePresence>
            <GameSummaryLine settings={status.settings} />
            {candidate && (
              <CandidatePlay
                candidate={candidate}
                state={candidateState}
                blocked={(playing && !candidateRunning) || launching === "release" || testing || making}
                onClick={() => void play("candidate")}
              />
            )}
            <div className={clsx("relative flex gap-3", candidate && "mt-2")}>
              <Button variant="secondary" icon={session?.mo2Running ? AppWindow : Rocket} disabled={making} onClick={() => void backend?.openMo2()}>
                {t(session?.mo2Running ? "ready.showMo2" : "ready.openMo2")}
              </Button>
              <Button variant="secondary" icon={BrainCircuit} onClick={() => setView("bridge")}>
                {t("ready.bridge")}
              </Button>
            </div>
          </motion.div>
        ) : null}
      </AnimatePresence>

      {ready && status.modlistUpdate && (
        <ListUpdateCard update={status.modlistUpdate} disabled={running} onOpen={() => goToStage("modlist", false)} />
      )}
      {ready && !status.modlistUpdate && newOptions.length > 0 && (
        <NewOptionsCard names={listOptionNames(language, newOptions)} onOpen={() => setView("game")} />
      )}
      {ready && !status.modlistUpdate && status.modlistNeedsApp && (
        <StageBlock className="flex items-center gap-3 px-5 py-4">
          <Info className="size-4 shrink-0 text-frost-300" />
          <p className="text-[12.5px] leading-relaxed text-snow-300">
            {t("ready.listUpdate.needsApp", { version: status.modlistNeedsApp.version, app: status.modlistNeedsApp.minAppVersion })}
          </p>
        </StageBlock>
      )}

      <AnimatePresence initial={false}>
        {ready && !status.modlistUpdate && (status.pgpatcher === "stale" || status.pgpatcher === "missing") && (
          <motion.div key="pgpatcher" variants={lateCard} initial="enter" animate="center" exit="exit" className="overflow-hidden">
            <PgPatcherCard
              state={status.pgpatcher}
              disabled={running}
              onRun={() => {
                // On the Mod list stage, its row shows PGPatcher at work.
                goToStage("modlist", false);
                void run(["modlist"]);
              }}
            />
          </motion.div>
        )}
      </AnimatePresence>

      <AnimatePresence initial={false}>
        {/* An update or PGPatcher comes first: both change what the distant world is made from. */}
        {ready && !status.modlistUpdate && status.distantWorld && (making || status.pgpatcher === null || status.pgpatcher === "current") && (
          <motion.div key="distant-world" variants={lateCard} initial="enter" animate="center" exit="exit" className="overflow-hidden">
            <DistantWorldCard view={status.distantWorld} disabled={running || playing || testing || launching !== null} />
          </motion.div>
        )}
      </AnimatePresence>

      {ready && candidate && <StartupTestPanel />}
      {ready && candidate && <WorldTestPanel />}

      <StageBlock className="p-6">
        <SectionLabel>{t("ready.checklist")}</SectionLabel>
        <ul className="mt-4 grid grid-cols-2 gap-2">
          {items.map((item, i) => (
            <motion.li
              key={item.key}
              initial={{ opacity: 0, x: -12 }}
              animate={{ opacity: 1, x: 0 }}
              transition={{ delay: 0.2 + i * 0.07, duration: 0.5, ease: EASE_OUT_EXPO }}
              className="flex items-center gap-3 rounded-xl px-2 py-2"
            >
              <motion.span
                initial={{ scale: 0 }}
                animate={{ scale: 1 }}
                transition={{ ...bouncy, delay: 0.35 + i * 0.07 }}
                className={clsx(
                  "grid size-7 place-items-center rounded-full",
                  item.ok
                    ? "bg-[linear-gradient(180deg,var(--color-gold-200),var(--color-gold-500))] text-ink-950 shadow-[0_0_16px_-2px_rgb(233_196_106/0.6)]"
                    : "border border-white/12 bg-white/[0.03] text-snow-500",
                )}
              >
                {item.ok ? <Check className="size-4" strokeWidth={3} /> : <X className="size-3.5" />}
              </motion.span>
              <span className={clsx("text-[14px]", item.ok ? "text-snow-50" : "text-snow-400")}>{t(`ready.items.${item.key}`)}</span>
            </motion.li>
          ))}
        </ul>
        {ready && (
          <div className="mt-4 border-t border-white/[0.06] pt-4">
            <Button variant="ghost" size="sm" icon={ShieldCheck} disabled={running} onClick={() => void run(["finalize"])}>
              {t("ready.check")}
            </Button>
          </div>
        )}
      </StageBlock>
      {!ready && (
        <div className="flex flex-wrap gap-3" data-stage-actions>
          {status.ready ? (
            <Button variant="primary" size="lg" icon={ShieldCheck} loading={state === "running"} disabled={running} onClick={() => void run(["finalize"])}>
              {t(state === "failed" ? "ready.retryCheck" : "ready.check")}
            </Button>
          ) : (
            <Button variant="primary" size="lg" icon={FastForward} disabled={running} onClick={() => goToStage(next, false)}>
              {t("ready.resumeSetup")}
            </Button>
          )}
        </div>
      )}
    </StageShell>
  );
}

/** A newer list is out: what it changes, whether saves keep working, and the way to the Mod list stage. */
/** After a list update that brought settings: which ones, and the way to Game options. */
function NewOptionsCard({ names, onOpen }: { names: string; onOpen: () => void }) {
  const t = useT();
  return (
    <StageBlock glow="frost" className="flex flex-wrap items-center gap-4 px-5 py-4">
      <div className="grid size-11 shrink-0 place-items-center rounded-xl bg-frost-400/10 text-frost-200">
        <SlidersHorizontal className="size-5" />
      </div>
      <div className="min-w-[240px] flex-1">
        <div className="text-[14px] font-medium text-snow-50">{t("ready.newOptions.title")}</div>
        <p className="mt-0.5 text-[12.5px] leading-relaxed text-snow-400">{t("ready.newOptions.body", { names })}</p>
      </div>
      <Button variant="secondary" trailingIcon={ArrowRight} onClick={onOpen} className="shrink-0">
        {t("ready.newOptions.open")}
      </Button>
    </StageBlock>
  );
}

/**
 * PGPatcher's patch no longer matches the mods (the player changed them in MO2), or its last run stopped. Amber, not
 * red: the game starts, but some meshes miss their PBR textures. The `modlist` step runs only PGPatcher then.
 */
function PgPatcherCard({ state, disabled, onRun }: { state: "stale" | "missing"; disabled: boolean; onRun: () => void }) {
  const t = useT();
  return (
    <StageBlock glow="gold" className="flex flex-wrap items-center gap-4 px-5 py-4" data-review="ready-pgpatcher">
      <div className="grid size-11 shrink-0 place-items-center rounded-xl bg-amber-400/10 text-amber-200">
        <TriangleAlert className="size-5" />
      </div>
      <div className="min-w-[240px] flex-1">
        <div className="text-[14px] font-medium text-snow-50">{t(`ready.pgpatcher.${state}Title`)}</div>
        <p className="mt-0.5 text-[12.5px] leading-relaxed text-snow-400">{t(`ready.pgpatcher.${state}Body`)}</p>
      </div>
      <Button variant="secondary" icon={RefreshCw} disabled={disabled} onClick={onRun} className="shrink-0">
        {t("ready.pgpatcher.run")}
      </Button>
    </StageBlock>
  );
}

function ListUpdateCard({ update, disabled, onOpen }: { update: ListUpdate; disabled: boolean; onOpen: () => void }) {
  const t = useT();
  const summary = updateSummary(t, update);
  return (
    <StageBlock glow={update.savesSafe ? "frost" : "gold"} className="flex flex-wrap items-center gap-4 px-5 py-4">
      <div className={clsx("grid size-11 shrink-0 place-items-center rounded-xl", update.savesSafe ? "bg-frost-400/10 text-frost-200" : "bg-amber-400/10 text-amber-200")}>
        {update.savesSafe ? <Sparkles className="size-5" /> : <TriangleAlert className="size-5" />}
      </div>
      <div className="min-w-[240px] flex-1">
        <div className="text-[14px] font-medium text-snow-50">{t("ready.listUpdate.title", { version: update.version })}</div>
        <p className="mt-0.5 text-[12.5px] leading-relaxed text-snow-400">
          {t("ready.listUpdate.body", { from: update.from, summary, size: formatBytes(update.downloadSize) })}
        </p>
        <p className={clsx("mt-1 text-[12.5px] leading-relaxed", update.savesSafe ? "text-moss-300" : "text-amber-200")}>
          {update.savesSafe ? t("modlist.updateSavesSafe") : t("modlist.updateNewGame")}
        </p>
        <UpdateOptionsLine update={update} />
        <UpdateCleanLine update={update} />
      </div>
      <Button variant="secondary" trailingIcon={ArrowRight} disabled={disabled} onClick={onOpen} className="shrink-0">
        {t("ready.listUpdate.update")}
      </Button>
    </StageBlock>
  );
}

/**
 * The big gold button: the installed list. While the game runs it turns into a calm, dark "running" plate;
 * while the release candidate launches it waits, dimmed (`blocked`).
 */
function PlayButton({ onClick, label, state, blocked }: { onClick: () => void; label: string; state: PlayState; blocked: boolean }) {
  const idle = state === "idle" && !blocked;
  const playing = state === "playing";
  return (
    <motion.button
      type="button"
      onClick={onClick}
      disabled={!idle}
      aria-busy={state === "launching"}
      initial={{ scale: 0.8, opacity: 0 }}
      animate={{ scale: 1, opacity: blocked ? 0.5 : 1 }}
      whileHover={idle ? { scale: 1.04 } : undefined}
      whileTap={idle ? { scale: 0.96 } : undefined}
      transition={bouncy}
      className={clsx(
        "group relative isolate rounded-[26px] p-[2px]",
        (playing || blocked) && "cursor-not-allowed",
        state === "launching" && "cursor-progress",
      )}
    >
      <span className="absolute inset-0 -z-10 overflow-hidden rounded-[26px] bg-white/[0.14]">
        <span
          className={clsx(
            "absolute inset-[-60%] animate-spin-med bg-[conic-gradient(from_0deg,var(--color-gold-100),var(--color-gold-600),var(--color-frost-300),var(--color-gold-500),var(--color-gold-100))] transition-opacity duration-700",
            playing && "opacity-0",
          )}
        />
      </span>
      <span
        className={clsx(
          "absolute -inset-6 -z-20 animate-breathe rounded-[40px] blur-3xl transition-colors duration-700",
          playing ? "bg-gold-400/12" : "bg-gold-400/35",
        )}
      />
      <span className="relative flex h-[76px] items-center gap-4 overflow-hidden rounded-[24px] px-12">
        <span
          aria-hidden
          className={clsx(
            "absolute inset-0 bg-[linear-gradient(180deg,var(--color-gold-200),var(--color-gold-400)_50%,var(--color-gold-600))] shadow-[inset_0_2px_0_rgb(255_255_255/0.6),inset_0_-3px_0_rgb(0_0_0/0.2)] transition-opacity duration-700",
            playing && "opacity-0",
          )}
        />
        <span
          aria-hidden
          className={clsx(
            "absolute inset-0 bg-[linear-gradient(180deg,var(--color-ink-700),var(--color-ink-850))] shadow-[inset_0_1px_0_rgb(255_255_255/0.08)] transition-opacity duration-700",
            playing ? "opacity-100" : "opacity-0",
          )}
        />
        {idle && (
          <span className="pointer-events-none absolute inset-y-0 left-0 w-1/3 animate-sheen bg-gradient-to-r from-transparent via-white/70 to-transparent" />
        )}
        <AnimatePresence mode="popLayout" initial={false}>
          {playing ? (
            <motion.span
              key="live"
              initial={{ opacity: 0, scale: 0.4 }}
              animate={{ opacity: 1, scale: 1 }}
              exit={{ opacity: 0, scale: 0.4 }}
              transition={bouncy}
              className="relative grid size-8 place-items-center"
            >
              <span className="absolute size-5 animate-ping-soft rounded-full bg-moss-400/60" />
              <span className="relative size-3.5 rounded-full bg-moss-400 shadow-[0_0_12px_rgb(74_222_128/0.8)]" />
            </motion.span>
          ) : (
            <motion.span
              key="play"
              initial={{ opacity: 0, scale: 0.4 }}
              animate={state === "launching" ? { opacity: 1, scale: 1, x: [0, 6, 0] } : { opacity: 1, scale: 1, x: 0 }}
              exit={{ opacity: 0, scale: 0.4 }}
              transition={state === "launching" ? { x: { repeat: Infinity, duration: 0.6 } } : bouncy}
              className="relative"
            >
              <Play className="size-8 fill-ink-950 text-ink-950" strokeWidth={1.5} />
            </motion.span>
          )}
        </AnimatePresence>
        <span
          className={clsx(
            "relative font-display text-[26px] font-bold tracking-[0.08em] transition-colors duration-700",
            playing ? "text-gold-200" : "text-ink-950",
          )}
        >
          {label}
        </span>
      </span>
    </motion.button>
  );
}

/**
 * The release candidate's button: frost instead of gold and quieter than Play, so the installed list stays the
 * main action. Under it, the trial mods the candidate adds. Only curators have a candidate (the Curation profile).
 */
function CandidatePlay({ candidate, state, blocked, onClick }: { candidate: Candidate; state: PlayState; blocked: boolean; onClick: () => void }) {
  const t = useT();
  const idle = state === "idle" && !blocked;
  const running = state === "playing";
  const launching = state === "launching";
  const count = candidate.trial.length;
  const summary =
    count === 0 ? t("ready.candidate.trialNone") : count === 1 ? t("ready.candidate.trialOne") : t("ready.candidate.trialMany", { n: count });
  const label = t(running ? "ready.candidate.running" : launching ? "ready.candidate.launching" : "ready.candidate.play");
  const shown = candidate.trial.slice(0, 3);
  const more = count - shown.length;

  return (
    <motion.div
      initial={{ opacity: 0, y: 10 }}
      animate={{ opacity: 1, y: 0 }}
      transition={{ delay: 0.25, duration: 0.6, ease: EASE_OUT_EXPO }}
      className="relative flex w-full max-w-[440px] flex-col items-center gap-2.5"
    >
      <span aria-hidden className="h-px w-48 bg-gradient-to-r from-transparent via-frost-300/30 to-transparent" />
      <motion.button
        type="button"
        onClick={onClick}
        disabled={!idle}
        aria-busy={launching}
        animate={{ opacity: blocked ? 0.45 : 1 }}
        whileHover={idle ? { y: -2 } : undefined}
        whileTap={idle ? { scale: 0.98 } : undefined}
        transition={bouncy}
        className={clsx(
          "group relative isolate flex w-full items-center gap-4 overflow-hidden rounded-2xl border px-4 py-3 text-left transition-[border-color,background-color,box-shadow] duration-500",
          running
            ? "border-moss-400/30 bg-[linear-gradient(180deg,var(--color-ink-700),var(--color-ink-850))]"
            : "border-frost-300/25 bg-[linear-gradient(180deg,rgb(143_223_251/0.11),rgb(143_223_251/0.03))] shadow-[inset_0_1px_0_rgb(255_255_255/0.07)]",
          idle && "hover:border-frost-300/55 hover:shadow-[0_0_36px_-10px_rgb(111_211_247/0.7),inset_0_1px_0_rgb(255_255_255/0.1)]",
          (running || blocked) && "cursor-not-allowed",
          launching && "cursor-progress",
        )}
      >
        {launching && (
          <span aria-hidden className="pointer-events-none absolute inset-y-0 left-0 w-1/3 animate-sheen bg-gradient-to-r from-transparent via-frost-200/25 to-transparent" />
        )}
        <span
          className={clsx(
            "relative grid size-10 shrink-0 place-items-center rounded-xl ring-1 transition-colors duration-500",
            running ? "bg-moss-400/10 ring-moss-400/25" : "bg-frost-300/12 text-frost-200 ring-frost-300/25 group-hover:text-frost-100",
          )}
        >
          <AnimatePresence mode="popLayout" initial={false}>
            {running ? (
              <motion.span key="live" initial={{ opacity: 0, scale: 0.4 }} animate={{ opacity: 1, scale: 1 }} exit={{ opacity: 0, scale: 0.4 }} transition={bouncy} className="relative grid place-items-center">
                <span className="absolute size-4 animate-ping-soft rounded-full bg-moss-400/60" />
                <span className="relative size-2.5 rounded-full bg-moss-400 shadow-[0_0_10px_rgb(74_222_128/0.8)]" />
              </motion.span>
            ) : (
              <motion.span
                key="flask"
                initial={{ opacity: 0, scale: 0.4 }}
                animate={launching ? { opacity: 1, scale: 1, rotate: [0, -12, 10, 0] } : { opacity: 1, scale: 1, rotate: 0 }}
                exit={{ opacity: 0, scale: 0.4 }}
                transition={launching ? { rotate: { repeat: Infinity, duration: 0.9 } } : bouncy}
              >
                <FlaskConical className="size-5" strokeWidth={1.75} />
              </motion.span>
            )}
          </AnimatePresence>
        </span>
        <span className="relative flex min-w-0 flex-1 flex-col">
          <span className={clsx("truncate text-[15px] font-semibold", running ? "text-moss-300" : "text-snow-50")}>{label}</span>
          <span className="truncate text-[12px] text-frost-200/80">
            {t("ready.candidate.profile")} · {summary}
          </span>
        </span>
        <span className="relative rounded-md border border-frost-300/30 bg-frost-300/[0.06] px-1.5 py-0.5 font-display text-[11px] font-bold tracking-[0.16em] text-frost-200">
          RC
        </span>
      </motion.button>
      {count > 0 && (
        <div className="flex max-w-full flex-col items-center gap-1.5">
          <span aria-hidden className="text-[10.5px] font-semibold tracking-[0.14em] text-snow-400 uppercase">{t("ready.candidate.trialLabel")}</span>
          <ul aria-label={t("ready.candidate.trialLabel")} className="flex max-w-full flex-wrap justify-center gap-1.5">
            {shown.map((name) => (
              <li key={name} title={name} className="max-w-full truncate rounded-full border border-white/[0.08] bg-white/[0.03] px-2.5 py-1 text-[11.5px] text-snow-300">
                {name}
              </li>
            ))}
            {more > 0 && (
              <li title={candidate.trial.slice(shown.length).join("\n")} className="rounded-full border border-white/[0.08] bg-white/[0.03] px-2.5 py-1 text-[11.5px] text-snow-400">
                +{more}
              </li>
            )}
          </ul>
        </div>
      )}
      {!running && <StartupTestLink />}
    </motion.div>
  );
}

/** Golden sparks rising from the hall of Sovngarde. */
function Embers() {
  const sparks = Array.from({ length: 18 }, (_, i) => i);
  return (
    <div aria-hidden className="pointer-events-none absolute inset-0 overflow-hidden">
      {sparks.map((i) => {
        const left = (i * 53) % 100;
        const size = 2 + ((i * 7) % 3);
        return (
          <motion.span
            key={i}
            className="absolute bottom-0 rounded-full bg-gold-200 shadow-[0_0_8px_#e9c46a]"
            style={{ left: `${left}%`, width: size, height: size }}
            initial={{ y: 20, opacity: 0 }}
            animate={{ y: [-10, -260], x: [0, (i % 2 ? 1 : -1) * 24], opacity: [0, 0.9, 0] }}
            transition={{ duration: 4 + (i % 5), repeat: Infinity, delay: (i * 0.37) % 4, ease: "easeOut" }}
          />
        );
      })}
    </div>
  );
}
