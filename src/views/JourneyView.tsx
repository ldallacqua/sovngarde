// The guided journey: a vertical path of stages on the left (with a gold
// thread that fills as stages complete) and the selected stage on the right,
// sliding in the direction of travel.

import clsx from "clsx";
import { Check, CircleStop, FastForward, TriangleAlert } from "lucide-react";
import { AnimatePresence, motion } from "motion/react";
import type { ComponentType } from "react";
import { ProgressRing } from "@/components/ProgressBar";
import { Button } from "@/components/ui";
import { useT } from "@/lib/i18n";
import { STAGES, STEP_TO_STAGE, currentStage, remainingSteps, stageState, type StageId, type StageState } from "@/lib/journey";
import { EASE_OUT_EXPO, spring, stagePage } from "@/lib/motion";
import { useStore } from "@/lib/store";
import { ApplyStage } from "./stages/ApplyStage";
import { CopyStage } from "./stages/CopyStage";
import { DepotsStage } from "./stages/DepotsStage";
import { DlcStage } from "./stages/DlcStage";
import { NexusStage } from "./stages/NexusStage";
import { OptionsStage } from "./stages/OptionsStage";
import { ReadyStage } from "./stages/ReadyStage";
import { SkyrimStage } from "./stages/SkyrimStage";
import { STAGE_ICONS } from "./stages/StageShell";
import { Mo2Stage, SkseStage } from "./stages/ToolStages";
import { WelcomeStage } from "./stages/WelcomeStage";

const STAGE_VIEWS: Record<StageId, ComponentType> = {
  welcome: WelcomeStage,
  skyrim: SkyrimStage,
  dlc: DlcStage,
  copy: CopyStage,
  depots: DepotsStage,
  apply: ApplyStage,
  mo2: Mo2Stage,
  skse: SkseStage,
  nexus: NexusStage,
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
            custom={direction}
            variants={stagePage}
            initial="enter"
            animate="center"
            exit="exit"
            className="absolute inset-0 overflow-y-auto"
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
  if (!status) return null;
  const states = STAGES.map((def) => stageState(def, status, ack, live));
  const done = states.filter((s) => s === "done").length;
  const next = running && runningStep ? STEP_TO_STAGE[runningStep] : currentStage(status, ack, live);
  // The final check always re-runs with "the rest", but on its own it isn't
  // "remaining work" — the Ready stage offers it separately.
  const work = remainingSteps("welcome", status, ack, live).filter((s) => s !== "finalize");
  const remaining = work.length > 0 ? [...work, "finalize" as const] : [];

  return (
    <aside className="relative flex w-[268px] shrink-0 flex-col border-r border-white/[0.06] bg-ink-950/30 backdrop-blur-md">
      <div className="flex items-center gap-3.5 px-5 pt-5 pb-4">
        <div className="relative grid place-items-center">
          <ProgressRing value={done / STAGES.length} size={46} />
          <span className="absolute font-mono text-[11px] font-semibold text-gold-100 tabular-nums">
            {done}/{STAGES.length}
          </span>
        </div>
        <div>
          <div className="text-[11px] font-semibold tracking-[0.22em] text-snow-400 uppercase">{t("nav.journey")}</div>
          <div className="mt-0.5 text-[13px] font-medium text-snow-100">
            {status.ready && !running ? t("status.ready") : t(`stages.${next}.short`)}
          </div>
        </div>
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
    </aside>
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
  const Icon = STAGE_ICONS[id];
  const sub =
    state === "running"
      ? t("status.running")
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
        <span className="absolute left-[29px] top-[calc(50%+15px)] h-[calc(100%-30px)] w-[2px] overflow-hidden rounded-full bg-white/[0.07]">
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
        onClick={() => goToStage(id)}
        className="group relative flex w-full items-center gap-3 rounded-xl px-3 py-[9px] text-left"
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
        <span className="relative min-w-0 flex-1">
          <span
            className={clsx(
              "block truncate text-[13px] font-medium transition-colors",
              active ? "text-snow-50" : state === "done" ? "text-snow-200" : "text-snow-300",
            )}
          >
            {t(`stages.${id}.short`)}
          </span>
          <AnimatePresence mode="wait" initial={false}>
            <motion.span
              key={sub}
              initial={{ opacity: 0, y: 4 }}
              animate={{ opacity: 1, y: 0 }}
              exit={{ opacity: 0, y: -4 }}
              transition={{ duration: 0.25 }}
              className={clsx(
                "block truncate text-[11px]",
                state === "running" ? "text-aurora-green" : state === "failed" ? "text-ember-300" : state === "done" ? "text-gold-300/80" : "text-snow-500",
              )}
            >
              {sub}
            </motion.span>
          </AnimatePresence>
        </span>
      </button>
    </motion.li>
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
