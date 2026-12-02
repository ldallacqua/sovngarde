// The guided journey: a vertical path of stages on the left (with a gold
// thread that fills as stages complete) and the selected stage on the right,
// sliding in the direction of travel. Each rail item narrates its own step
// while it runs (current action + its own progress bar).

import clsx from "clsx";
import { Check, CircleStop, FastForward, PanelLeftClose, PanelLeftOpen, Radio, TriangleAlert } from "lucide-react";
import { AnimatePresence, motion, useReducedMotion, useSpring, useTransform } from "motion/react";
import { useEffect, useRef, type ComponentType } from "react";
import { ProgressRing } from "@/components/ProgressBar";
import { Button } from "@/components/ui";
import { percent } from "@/lib/format";
import { progressText, useT } from "@/lib/i18n";
import { STAGES, currentStage, focusStep, isStageComplete, remainingSteps, stageForStep, stageState, type StageId, type StageState } from "@/lib/journey";
import { EASE_OUT_EXPO, spring, stagePage } from "@/lib/motion";
import { useStore } from "@/lib/store";
import { ApplyStage } from "./stages/ApplyStage";
import { CopyStage } from "./stages/CopyStage";
import { DepotsStage } from "./stages/DepotsStage";
import { DlcStage } from "./stages/DlcStage";
import { ModlistStage } from "./stages/ModlistStage";
import { NexusStage } from "./stages/NexusStage";
import { OptionsStage } from "./stages/OptionsStage";
import { ReadyStage } from "./stages/ReadyStage";
import { SkyrimStage } from "./stages/SkyrimStage";
import { STAGE_ICONS } from "./stages/StageShell";
import { Mo2Stage } from "./stages/ToolStages";
import { WelcomeStage } from "./stages/WelcomeStage";

/** The journey rail's width, open and folded away (once every stage is done). */
const RAIL_WIDTH = 268;
const RAIL_HIDDEN_WIDTH = 64;

const STAGE_VIEWS: Record<StageId, ComponentType> = {
  welcome: WelcomeStage,
  skyrim: SkyrimStage,
  dlc: DlcStage,
  copy: CopyStage,
  depots: DepotsStage,
  apply: ApplyStage,
  mo2: Mo2Stage,
  nexus: NexusStage,
  modlist: ModlistStage,
  options: OptionsStage,
  ready: ReadyStage,
};

export function JourneyView() {
  const stage = useStore((s) => s.stage);
  const direction = useStore((s) => s.direction);
  const ready = useStore((s) => s.status !== null);
  const Stage = STAGE_VIEWS[stage];
  if (!ready) return null;

  return (
    <div className="flex h-full min-h-0">
      <JourneyRail />
      <div className="relative min-w-0 flex-1 overflow-hidden">
        <AnimatePresence mode="wait" custom={direction}>
          <motion.div
            key={stage}
            data-journey-stage={stage}
            custom={direction}
            variants={stagePage}
            initial="enter"
            animate="center"
            exit="exit"
            className="absolute inset-0 overflow-y-auto [mask-image:linear-gradient(to_bottom,transparent,#000_20px)]"
          >
            <Stage />
          </motion.div>
        </AnimatePresence>
      </div>
    </div>
  );
}

function JourneyRail() {
  const t = useT();
  const status = useStore((s) => s.status);
  const ack = useStore((s) => s.ack);
  const live = useStore((s) => s.liveStatus);
  const stage = useStore((s) => s.stage);
  const running = useStore((s) => s.running);
  const runningStep = useStore((s) => s.runningStep);
  const run = useStore((s) => s.run);
  const cancel = useStore((s) => s.cancel);
  const follow = useStore((s) => s.follow);
  const followLive = useStore((s) => s.followLive);
  const railHidden = useStore((s) => s.railHidden);
  const setRailHidden = useStore((s) => s.setRailHidden);
  const reducedMotion = useReducedMotion();
  // The toggle that was clicked unmounts, so focus moves to the one that replaces it.
  const focusToggle = useRef(false);
  const toggleRef = (el: HTMLButtonElement | null) => {
    if (el && focusToggle.current) {
      focusToggle.current = false;
      el.focus({ preventScroll: true });
    }
  };
  const toggleRail = (hide: boolean) => {
    focusToggle.current = true;
    setRailHidden(hide);
  };
  if (!status) return null;
  const states = STAGES.map((def) => stageState(def, status, ack, live));
  const done = states.filter((s) => s === "done").length;
  const next = running && runningStep ? stageForStep(runningStep, status) : currentStage(status, ack, live);
  // The final check always re-runs with "the rest", but on its own it isn't
  // "remaining work" — the Ready stage offers it separately.
  const work = remainingSteps("welcome", status, ack, live).filter((s) => s !== "finalize");
  const remaining = work.length > 0 ? [...work, "finalize" as const] : [];
  // Once every stage is done the rail can fold away. It comes back by itself when a stage needs work again,
  // and folds again once that work is done: the choice is remembered.
  const complete = done === STAGES.length && !running;
  const hidden = railHidden && complete;

  return (
    <motion.aside
      initial={false}
      animate={{ width: hidden ? RAIL_HIDDEN_WIDTH : RAIL_WIDTH }}
      transition={{ duration: reducedMotion ? 0 : 0.55, ease: EASE_OUT_EXPO }}
      className="relative shrink-0 overflow-hidden border-r border-white/[0.06] bg-ink-950/30 backdrop-blur-md"
    >
      <AnimatePresence initial={false}>
        {hidden ? (
          <motion.div
            key="folded"
            initial={{ opacity: 0 }}
            animate={{ opacity: 1, transition: reducedMotion ? { duration: 0 } : { delay: 0.2, duration: 0.3 } }}
            exit={{ opacity: 0, transition: { duration: reducedMotion ? 0 : 0.15 } }}
            className="absolute inset-y-0 left-0 flex flex-col items-center gap-4 pt-5"
            style={{ width: RAIL_HIDDEN_WIDTH }}
          >
            <div className="relative grid place-items-center" role="img" aria-label={`${t("nav.journey")}: ${t("status.ready")}`}>
              <ProgressRing value={1} size={40} />
              <Check className="absolute size-4 text-gold-200" strokeWidth={3} />
            </div>
            <button
              type="button"
              aria-label={t("nav.showRail")}
              title={t("nav.showRail")}
              aria-expanded={false}
              ref={toggleRef}
              onClick={() => toggleRail(false)}
              className="grid size-9 place-items-center rounded-xl border border-white/10 bg-white/[0.04] text-snow-300 transition-colors hover:border-white/20 hover:bg-white/[0.08] hover:text-snow-50"
            >
              <PanelLeftOpen className="size-4" strokeWidth={1.8} />
            </button>
          </motion.div>
        ) : (
          <motion.div
            key="open"
            initial={{ opacity: 0 }}
            animate={{ opacity: 1, transition: reducedMotion ? { duration: 0 } : { delay: 0.15, duration: 0.3 } }}
            exit={{ opacity: 0, transition: { duration: reducedMotion ? 0 : 0.12 } }}
            className="absolute inset-y-0 left-0 flex flex-col"
            style={{ width: RAIL_WIDTH }}
          >
            <div className="flex items-center gap-3.5 px-5 pt-5 pb-4">
              <div className="relative grid place-items-center">
                <ProgressRing value={done / STAGES.length} size={46} />
                <span className="absolute font-mono text-[11px] font-semibold text-gold-100 tabular-nums">
                  {done}/{STAGES.length}
                </span>
              </div>
              <div className="min-w-0 flex-1">
                <div className="text-[11px] font-semibold tracking-[0.22em] text-snow-400 uppercase">{t("nav.journey")}</div>
                <div className="mt-0.5 text-[13px] font-medium text-snow-100">
                  {isStageComplete("ready", status, ack, live) && !running ? t("status.ready") : t(`stages.${next}.short`)}
                </div>
              </div>
              {complete && (
                <button
                  type="button"
                  aria-label={t("nav.hideRail")}
                  title={t("nav.hideRail")}
                  aria-expanded
                  ref={toggleRef}
                  onClick={() => toggleRail(true)}
                  className="grid size-8 shrink-0 place-items-center rounded-lg border border-white/10 bg-white/[0.04] text-snow-300 transition-colors hover:border-white/20 hover:bg-white/[0.08] hover:text-snow-50"
                >
                  <PanelLeftClose className="size-4" strokeWidth={1.8} />
                </button>
              )}
            </div>

            <ol className="relative flex-1 overflow-y-auto px-2.5 pb-2">
              {STAGES.map((def, i) => (
                <RailItem
                  key={def.id}
                  id={def.id}
                  index={i}
                  state={states[i]!}
                  active={stage === def.id}
                  upNext={next === def.id && states[i] !== "running"}
                  optional={def.optional === true}
                  last={i === STAGES.length - 1}
                  filled={states[i] === "done"}
                />
              ))}
            </ol>

            <div className="border-t border-white/[0.06] p-3.5">
              <AnimatePresence mode="wait" initial={false}>
                {running ? (
                  <motion.div key="cancel" initial={{ opacity: 0, y: 6 }} animate={{ opacity: 1, y: 0 }} exit={{ opacity: 0, y: -6 }}>
                    {/* Picking another stage mid-run pauses following; this brings it back. */}
                    <AnimatePresence initial={false}>
                      {!follow && (
                        <motion.div
                          key="follow"
                          initial={{ opacity: 0, height: 0 }}
                          animate={{ opacity: 1, height: "auto" }}
                          exit={{ opacity: 0, height: 0 }}
                          transition={{ duration: 0.35, ease: EASE_OUT_EXPO }}
                          className="overflow-hidden"
                        >
                          <Button variant="secondary" className="mb-2 w-full" icon={Radio} onClick={followLive}>
                            {t("live.follow")}
                          </Button>
                        </motion.div>
                      )}
                    </AnimatePresence>
                    <Button variant="danger" className="w-full" icon={CircleStop} onClick={() => void cancel()}>
                      {t("common.cancel")}
                    </Button>
                  </motion.div>
                ) : (
                  <motion.div key="run" initial={{ opacity: 0, y: 6 }} animate={{ opacity: 1, y: 0 }} exit={{ opacity: 0, y: -6 }}>
                    <Button
                      variant={remaining.length > 0 ? "secondary" : "ghost"}
                      className="w-full"
                      icon={FastForward}
                      disabled={remaining.length === 0}
                      onClick={() => void run(remaining)}
                    >
                      {t("common.runRest")}
                    </Button>
                  </motion.div>
                )}
              </AnimatePresence>
            </div>
          </motion.div>
        )}
      </AnimatePresence>
    </motion.aside>
  );
}

function RailItem({
  id,
  index,
  state,
  active,
  upNext,
  optional,
  last,
  filled,
}: {
  id: StageId;
  index: number;
  state: StageState;
  active: boolean;
  upNext: boolean;
  optional: boolean;
  last: boolean;
  filled: boolean;
}) {
  const t = useT();
  const goToStage = useStore((s) => s.goToStage);
  const step = useStore((s) => focusStep(STAGES[index]!, s.status, s.liveStatus));
  const progress = useStore((s) => (step ? s.progress[step] : undefined));
  const queued = useStore((s) => s.running && step !== undefined && s.liveStatus[step] === "pending");
  const Icon = STAGE_ICONS[id];
  const running = state === "running";
  // While its step runs, the item narrates the step's current action.
  const mode = running ? "running" : queued ? "queued" : state;
  const sub = running
    ? progressText(step, progress, t)
    : queued
      ? t("status.queued")
      : state === "done"
        ? t("status.done")
        : state === "failed"
          ? t("status.failed")
          : optional
            ? t("status.optional")
            : t("status.pending");

  return (
    <motion.li
      className="relative"
      initial={{ opacity: 0, x: -14 }}
      animate={{ opacity: 1, x: 0 }}
      transition={{ delay: 0.15 + index * 0.045, duration: 0.55, ease: EASE_OUT_EXPO }}
    >
      {!last && (
        // From the bottom of this node to the top of the next one, whatever the item heights.
        // Centred on the node: button padding 12px + half the 30px node - half the 2px line.
        <span className="absolute top-[39px] left-[26px] h-[calc(100%-30px)] w-[2px] overflow-hidden rounded-full bg-white/[0.07]">
          <motion.span
            className="absolute inset-0 origin-top bg-gradient-to-b from-gold-300 to-gold-500"
            initial={false}
            animate={{ scaleY: filled ? 1 : 0 }}
            transition={{ duration: 0.7, ease: EASE_OUT_EXPO, delay: filled ? 0.15 : 0 }}
          />
        </span>
      )}
      <button
        type="button"
        aria-current={active ? "step" : undefined}
        onClick={() => goToStage(id)}
        className="group relative flex w-full items-start gap-3 rounded-xl px-3 py-[9px] text-left"
      >
        {active && (
          <motion.span
            layoutId="rail-active"
            transition={spring}
            className="absolute inset-0 rounded-xl border border-white/10 bg-[linear-gradient(90deg,rgb(255_255_255/0.09),rgb(255_255_255/0.02))] shadow-[inset_0_1px_0_rgb(255_255_255/0.06)]"
          />
        )}
        <span className="absolute inset-0 rounded-xl bg-white/[0.03] opacity-0 transition-opacity group-hover:opacity-100" />
        <Node state={state} upNext={upNext} index={index} icon={Icon} />
        <span className="relative min-h-[30px] min-w-0 flex-1">
          <span className="flex items-baseline gap-2">
            <span
              className={clsx(
                "min-w-0 flex-1 truncate text-[13px] font-medium transition-colors",
                active || running ? "text-snow-50" : state === "done" ? "text-snow-200" : "text-snow-300",
              )}
            >
              {t(`stages.${id}.short`)}
            </span>
            {running && progress?.fraction != null && (
              <span className="shrink-0 font-mono text-[10.5px] text-gold-200 tabular-nums">{percent(progress.fraction)}</span>
            )}
          </span>
          <AnimatePresence mode="wait" initial={false}>
            <motion.span
              key={mode}
              initial={{ opacity: 0, y: 4 }}
              animate={{ opacity: 1, y: 0 }}
              exit={{ opacity: 0, y: -4 }}
              transition={{ duration: 0.25 }}
              title={running ? sub : undefined}
              className={clsx(
                "block truncate text-[11px]",
                running
                  ? "text-aurora-green"
                  : queued
                    ? "text-frost-300"
                    : state === "failed"
                      ? "text-ember-300"
                      : state === "done"
                        ? "text-gold-300/80"
                        : "text-snow-300",
              )}
            >
              {sub}
            </motion.span>
          </AnimatePresence>
          <AnimatePresence initial={false}>
            {running && (
              <motion.span
                key="bar"
                initial={{ opacity: 0, height: 0 }}
                animate={{ opacity: 1, height: "auto" }}
                exit={{ opacity: 0, height: 0 }}
                transition={{ duration: 0.35, ease: EASE_OUT_EXPO }}
                className="block overflow-hidden"
              >
                <RailBar fraction={progress?.fraction ?? null} />
              </motion.span>
            )}
          </AnimatePresence>
        </span>
      </button>
    </motion.li>
  );
}

/** A slim per-stage progress bar (spans only, so it can live inside the button). */
function RailBar({ fraction }: { fraction: number | null }) {
  const value = useSpring(fraction ?? 0, { stiffness: 80, damping: 20 });
  const width = useTransform(value, (v) => `${Math.max(0, Math.min(1, v)) * 100}%`);
  useEffect(() => {
    value.set(fraction ?? 0);
  }, [fraction, value]);
  return (
    <span className="relative mt-2 mb-0.5 block h-[3px] overflow-hidden rounded-full bg-white/[0.07]">
      {fraction == null ? (
        <motion.span
          className="absolute inset-y-0 block w-2/5 rounded-full bg-gradient-to-r from-teal-700 via-aurora-teal to-aurora-green"
          initial={{ x: "-110%" }}
          animate={{ x: ["-110%", "260%"] }}
          transition={{ duration: 1.5, repeat: Infinity, ease: [0.65, 0, 0.35, 1] }}
        />
      ) : (
        <motion.span
          className="relative block h-full rounded-full bg-gradient-to-r from-teal-700 via-aurora-teal to-aurora-green"
          style={{ width }}
        >
          <span className="shimmer-bar absolute inset-0 block rounded-full opacity-70" />
        </motion.span>
      )}
    </span>
  );
}

function Node({ state, upNext, index, icon: Icon }: { state: StageState; upNext: boolean; index: number; icon: typeof Check }) {
  return (
    <span className="relative grid size-[30px] shrink-0 place-items-center">
      {state === "running" && (
        <>
          <span className="absolute inset-[-3px] animate-ping-soft rounded-full bg-aurora-teal/30" />
          <span className="absolute inset-[-2px] overflow-hidden rounded-full">
            <span className="absolute inset-[-50%] animate-spin-med bg-[conic-gradient(from_0deg,transparent,var(--color-aurora-teal),var(--color-frost-300),transparent_60%)]" />
          </span>
        </>
      )}
      {upNext && state !== "done" && state !== "running" && (
        <span className="absolute inset-[-3px] animate-breathe rounded-full border border-frost-400/50 shadow-[0_0_14px_rgb(111_211_247/0.4)]" />
      )}
      <AnimatePresence mode="wait" initial={false}>
        {state === "done" ? (
          <motion.span
            key="done"
            initial={{ scale: 0, rotate: -120 }}
            animate={{ scale: 1, rotate: 0 }}
            exit={{ scale: 0 }}
            transition={{ type: "spring", stiffness: 500, damping: 17 }}
            className="relative grid size-[30px] place-items-center rounded-full bg-[linear-gradient(180deg,var(--color-gold-200),var(--color-gold-500))] text-ink-950 shadow-[0_0_14px_-2px_rgb(233_196_106/0.7)]"
          >
            <Check className="size-4" strokeWidth={3} />
          </motion.span>
        ) : state === "failed" ? (
          <motion.span
            key="failed"
            initial={{ scale: 0 }}
            animate={{ scale: 1 }}
            exit={{ scale: 0 }}
            className="relative grid size-[30px] place-items-center rounded-full border border-ember-400/50 bg-ember-500/15 text-ember-300"
          >
            <TriangleAlert className="size-3.5" />
          </motion.span>
        ) : (
          <motion.span
            key="idle"
            initial={{ scale: 0.5, opacity: 0 }}
            animate={{ scale: 1, opacity: 1 }}
            exit={{ scale: 0.5, opacity: 0 }}
            className={clsx(
              "relative grid size-[30px] place-items-center rounded-full border",
              state === "running" ? "border-transparent bg-ink-900 text-aurora-green" : "border-white/12 bg-ink-900/80 text-snow-400",
            )}
          >
            {state === "running" ? <Icon className="size-3.5" /> : <span className="font-mono text-[11px]">{index + 1}</span>}
          </motion.span>
        )}
      </AnimatePresence>
    </span>
  );
}
