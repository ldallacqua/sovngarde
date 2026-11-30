// Shared layout for every journey stage: medallion + title reveal, the stage's
// live card (progress, current action, log / error / result), stage content,
// and run controls. Every stage reports its own work here — there is no
// separate activity panel.

import clsx from "clsx";
import type { LucideIcon } from "lucide-react";
import {
  ArrowRight,
  Boxes,
  Castle,
  ChevronRight,
  CircleAlert,
  CircleCheck,
  CircleStop,
  Clock,
  CloudDownload,
  FastForward,
  Fingerprint,
  Hourglass,
  KeyRound,
  Layers,
  Library,
  MonitorCog,
  MountainSnow,
  Package,
  Play,
  RotateCcw,
  ScrollText,
  Sparkles,
} from "lucide-react";
import { AnimatePresence, motion, useReducedMotion, type Variants } from "motion/react";
import { useLayoutEffect, useMemo, useRef, useState, type ReactNode } from "react";
import { Badge, Button } from "@/components/ui";
import { ProgressBar } from "@/components/ProgressBar";
import { StepLog } from "@/components/StepLog";
import { percent } from "@/lib/format";
import { progressText, useT } from "@/lib/i18n";
import { STAGES, focusStep, remainingSteps, stageState, type StageId, type StageState } from "@/lib/journey";
import { EASE_OUT_EXPO, stageItem } from "@/lib/motion";
import { useStore, type LogEntry } from "@/lib/store";
import type { StatusReport, StepId } from "@/lib/types";

export const STAGE_ICONS: Record<StageId, LucideIcon> = {
  welcome: Sparkles,
  skyrim: MountainSnow,
  dlc: Package,
  copy: Layers,
  depots: CloudDownload,
  apply: Fingerprint,
  mo2: Boxes,
  nexus: KeyRound,
  modlist: Library,
  options: MonitorCog,
  ready: Castle,
};

export function useStage(id: StageId) {
  const status = useStore((s) => s.status) as StatusReport;
  const ack = useStore((s) => s.ack);
  const live = useStore((s) => s.liveStatus);
  const index = STAGES.findIndex((s) => s.id === id);
  const def = STAGES[index]!;
  const state = stageState(def, status, ack, live);
  return { def, index, state, status, ack, live };
}

const titleWords: Variants = {
  enter: {},
  center: { transition: { staggerChildren: 0.045 } },
};
const titleWord: Variants = {
  enter: { opacity: 0, y: "0.45em", filter: "blur(8px)" },
  center: { opacity: 1, y: "0em", filter: "blur(0px)", transition: { duration: 0.7, ease: EASE_OUT_EXPO } },
};

export function RevealTitle({ text, className }: { text: string; className?: string }) {
  const reducedMotion = useReducedMotion();
  if (reducedMotion) return <h1 className={clsx("font-display font-semibold tracking-[0.02em]", className)}>{text}</h1>;
  return (
    <motion.h1 variants={titleWords} className={clsx("font-display font-semibold tracking-[0.02em]", className)}>
      {text.split(" ").map((word, i) => (
        <motion.span key={`${word}-${i}`} variants={titleWord} className="mr-[0.28em] inline-block">
          {word}
        </motion.span>
      ))}
    </motion.h1>
  );
}

export function Medallion({ icon: Icon, state, size = 68 }: { icon: LucideIcon; state: StageState; size?: number }) {
  const running = state === "running";
  const done = state === "done";
  const failed = state === "failed";
  return (
    <motion.div variants={stageItem} className="relative grid shrink-0 place-items-center" style={{ width: size, height: size }}>
      <div
        className={clsx(
          "absolute inset-[-14px] rounded-full opacity-60 blur-2xl transition-colors duration-700",
          done ? "bg-gold-400/40" : failed ? "bg-ember-500/35" : running ? "bg-aurora-teal/35" : "bg-frost-500/20",
        )}
      />
      <div className="absolute inset-0 overflow-hidden rounded-[24px]">
        <div
          className={clsx(
            "absolute inset-[-40%] transition-opacity duration-500",
            running ? "animate-spin-med opacity-100" : "animate-spin-slow opacity-70",
            done
              ? "bg-[conic-gradient(from_0deg,var(--color-gold-200),var(--color-gold-600),var(--color-gold-300),var(--color-gold-600),var(--color-gold-200))]"
              : failed
                ? "bg-[conic-gradient(from_0deg,var(--color-ember-300),transparent_45%,var(--color-ember-400))]"
                : running
                  ? "bg-[conic-gradient(from_0deg,transparent,var(--color-aurora-teal),var(--color-frost-300),transparent_55%)]"
                  : "bg-[conic-gradient(from_0deg,rgb(255_255_255/0.25),transparent_30%,rgb(111_211_247/0.35),transparent_70%,rgb(255_255_255/0.25))]",
          )}
        />
      </div>
      <div
        className="relative grid place-items-center rounded-[22px] bg-[radial-gradient(circle_at_30%_20%,#1b2638,#0a0e15_70%)] shadow-[inset_0_1px_0_rgb(255_255_255/0.08)]"
        style={{ width: size - 4, height: size - 4 }}
      >
        <AnimatePresence mode="wait" initial={false}>
          <motion.span
            key={done ? "done" : "icon"}
            initial={{ scale: 0.3, rotate: -30, opacity: 0 }}
            animate={{ scale: 1, rotate: 0, opacity: 1 }}
            exit={{ scale: 0.3, opacity: 0 }}
            transition={{ type: "spring", stiffness: 420, damping: 18 }}
          >
            <Icon
              className={clsx("transition-colors duration-500", done ? "text-gold-200" : failed ? "text-ember-300" : "text-frost-200")}
              style={{ width: size * 0.4, height: size * 0.4 }}
              strokeWidth={1.7}
            />
          </motion.span>
        </AnimatePresence>
      </div>
    </motion.div>
  );
}

export function StageShell({
  id,
  children,
  runLabel,
  canRun = true,
  hideControls,
  hideLive,
  actions,
  extraActions,
  onRun,
  lead,
}: {
  id: StageId;
  children?: ReactNode;
  runLabel?: string;
  canRun?: boolean;
  hideControls?: boolean;
  hideLive?: boolean;
  actions?: ReactNode;
  extraActions?: ReactNode;
  onRun?: (steps: StepId[]) => void;
  lead?: ReactNode;
}) {
  const t = useT();
  const { def, index, state, status } = useStage(id);
  const Icon = STAGE_ICONS[id];
  const hasControls = !hideControls || actions != null;
  const [actionsRef, stuck] = useStuckToBottom(hasControls);

  // The whole stage page scrolls (JourneyView's [data-journey-stage]); nothing below the title
  // has a scroll area of its own. The actions stick to the bottom while content continues below.
  return (
    <div className={clsx("flex w-full flex-col", !hasControls && "pb-7")}>
      <div className="mx-auto flex w-full max-w-[880px] flex-col gap-5 px-10 pt-7">
        <header className="flex shrink-0 items-start gap-5">
          <Medallion icon={Icon} state={state} />
          <div className="min-w-0 flex-1 pt-0.5">
            <motion.div variants={stageItem} className="flex flex-wrap items-center gap-2.5">
              <span className="text-[11px] font-semibold tracking-[0.24em] text-gold-300/90 uppercase">
                {t("common.step", { n: index + 1, total: STAGES.length })}
              </span>
              {def.optional && <Badge tone="violet">{t("status.optional")}</Badge>}
              <StateBadge state={state} />
              {def.estimate && state !== "done" && (
                <span className="inline-flex items-center gap-1 text-[11.5px] text-snow-400">
                  <Clock className="size-3.5" />
                  {t("common.estimated", { time: def.estimate })}
                </span>
              )}
            </motion.div>
            <RevealTitle text={t(`stages.${id}.title`)} className="text-frosted mt-2.5 text-[34px] leading-[1.12]" />
            <motion.p variants={stageItem} className="mt-3 max-w-[640px] text-[14.5px] leading-[1.7] text-snow-300">
              {lead ?? t(`${id}.lead`)}
            </motion.p>
          </div>
        </header>

        <div className="flex min-w-0 flex-col gap-5">
          {!hideLive && def.steps.length > 0 && <StageLive id={id} state={state} status={status} />}
          {children}
        </div>
      </div>

      {hasControls && (
        // Spans the stage pane, so the fade behind it does too; the buttons line up with the column.
        <motion.div
          ref={actionsRef}
          variants={stageItem}
          className="sticky bottom-0 z-10"
          data-stage-actions
          data-stuck={stuck || undefined}
        >
          {/* While stuck, content scrolls under the actions: opaque behind them (so no text
              shows through a ghost button), fading out only above them. */}
          <div
            aria-hidden="true"
            className={clsx(
              "pointer-events-none absolute inset-x-0 -top-8 bottom-0 -z-10 transition-opacity duration-300",
              "bg-[linear-gradient(to_top,var(--color-ink-950)_calc(100%-38px),color-mix(in_oklab,var(--color-ink-950)_50%,transparent)_calc(100%-18px),transparent)]",
              stuck ? "opacity-100" : "opacity-0",
            )}
          />
          <div className="mx-auto flex w-full max-w-[880px] flex-wrap items-center gap-3 px-10 pt-5 pb-7">
            {actions ?? (
              <>
                <RunControls id={id} runLabel={runLabel} canRun={canRun} onRun={onRun} />
                {extraActions}
              </>
            )}
          </div>
        </motion.div>
      )}
    </div>
  );
}

/** Whether the sticky actions are stuck to the bottom of the stage page, i.e. the page scrolls
 *  and is not at its end (the actions are the last thing on it), so content is under them. */
function useStuckToBottom(enabled: boolean) {
  const ref = useRef<HTMLDivElement>(null);
  const [stuck, setStuck] = useState(false);
  useLayoutEffect(() => {
    const scroller = ref.current?.closest<HTMLElement>("[data-journey-stage]");
    const page = ref.current?.parentElement;
    if (!enabled || !scroller || !page) {
      setStuck(false);
      return;
    }
    const check = () => setStuck(scroller.scrollTop + scroller.clientHeight < scroller.scrollHeight - 1);
    scroller.addEventListener("scroll", check, { passive: true });
    const sizes = new ResizeObserver(check);
    sizes.observe(scroller);
    sizes.observe(page);
    check();
    return () => {
      scroller.removeEventListener("scroll", check);
      sizes.disconnect();
    };
  }, [enabled]);
  return [ref, stuck] as const;
}

function StateBadge({ state }: { state: StageState }) {
  const t = useT();
  return (
    <AnimatePresence mode="wait" initial={false}>
      <motion.span key={state} initial={{ opacity: 0, scale: 0.8 }} animate={{ opacity: 1, scale: 1 }} exit={{ opacity: 0, scale: 0.8 }}>
        {state === "running" ? (
          <Badge tone="teal" pulse>
            {t("status.running")}
          </Badge>
        ) : state === "done" ? (
          <Badge tone="gold" icon={CircleCheck}>
            {t("status.done")}
          </Badge>
        ) : state === "failed" ? (
          <Badge tone="ember" icon={CircleAlert}>
            {t("status.failed")}
          </Badge>
        ) : state === "locked" ? (
          <Badge tone="muted">{t("status.pending")}</Badge>
        ) : null}
      </motion.span>
    </AnimatePresence>
  );
}

type LiveMode = "running" | "queued" | "failed" | "done";

/** What the stage's steps are doing, in place: progress, current action and log
 *  while one runs; a queue note while earlier steps run; the error or the result
 *  afterwards — each with the stage's full log one click away. */
function StageLive({ id, state, status }: { id: StageId; state: StageState; status: StatusReport }) {
  const t = useT();
  const def = STAGES.find((s) => s.id === id)!;
  const step = useStore((s) => focusStep(def, status, s.liveStatus))!;
  const p = useStore((s) => s.progress[step]);
  const liveStep = useStore((s) => s.liveStatus[step]);
  const running = useStore((s) => s.running);
  const log = useStore((s) => s.log);
  const entries = useMemo(() => log.filter((e) => e.step !== null && def.steps.includes(e.step)), [log, def]);
  const [logOpen, setLogOpen] = useState<boolean | null>(null);

  const view = status.steps.find((s) => s.id === step);
  const language = useStore((s) => s.language);
  const failedMessage = language === "en-US" && view?.status === "failed" && view.message
    ? view.message
    : t(`activity.failed.${step}`);
  const doneMessage = liveStep === "skipped" || view?.status === "skipped" ? t("status.skipped")
    : view?.message && (language === "pt-BR" ? t(`activity.done.${step}`) : view.message);
  const mode: LiveMode | null =
    state === "running"
      ? "running"
      : running && liveStep === "pending"
        ? "queued"
        : state === "failed"
          ? "failed"
          : state === "done" && doneMessage
            ? "done"
            : null;
  const open = logOpen ?? false;
  const toggle = entries.length > 0 && mode !== "queued" && (
    <LogDisclosure count={entries.length} open={open} onToggle={() => setLogOpen(!open)} />
  );

  return (
    <AnimatePresence mode="wait" initial={false}>
      {mode === "running" && (
        <motion.div
          key="running"
          initial={{ opacity: 0, y: 10, height: 0 }}
          animate={{ opacity: 1, y: 0, height: "auto" }}
          exit={{ opacity: 0, y: -6, height: 0 }}
          transition={{ duration: 0.45, ease: EASE_OUT_EXPO }}
          className="overflow-hidden"
        >
          <div className="glass relative overflow-hidden rounded-2xl p-5">
            <div className="pointer-events-none absolute inset-x-8 top-0 h-px animate-breathe bg-gradient-to-r from-transparent via-aurora-teal/80 to-transparent" />
            <div className="flex items-center gap-3">
              <span className="relative flex size-2.5 shrink-0 items-center justify-center">
                <span className="absolute inset-0 animate-ping-soft rounded-full bg-aurora-teal" />
                <span className="relative size-2 rounded-full bg-aurora-teal shadow-[0_0_10px_#2dd4bf]" />
              </span>
              <span className="min-w-0 flex-1 text-[13.5px] font-medium text-snow-100">{progressText(step, p, t, language === "en-US")}</span>
              <span className="font-display text-[22px] leading-none font-semibold text-gold-200 tabular-nums">{percent(p?.fraction)}</span>
            </div>
            <ProgressBar className="mt-4" fraction={p?.fraction ?? null} active size="lg" tone="teal" label={progressText(step, p, t)} />
            {toggle && <div className="mt-3">{toggle}</div>}
            <LogBody open={open} entries={entries} />
          </div>
        </motion.div>
      )}
      {mode === "queued" && (
        <motion.div
          key="queued"
          initial={{ opacity: 0, y: 8 }}
          animate={{ opacity: 1, y: 0 }}
          exit={{ opacity: 0, y: -6 }}
          transition={{ duration: 0.4, ease: EASE_OUT_EXPO }}
          className="flex items-center gap-3 rounded-2xl border border-frost-400/15 bg-frost-400/[0.05] px-4 py-3"
        >
          <motion.span
            animate={{ rotate: [0, 0, 180, 180] }}
            transition={{ duration: 2.4, times: [0, 0.4, 0.6, 1], repeat: Infinity, ease: "easeInOut" }}
            className="grid place-items-center"
          >
            <Hourglass className="size-4 text-frost-300" />
          </motion.span>
          <p className="text-[13.5px] text-frost-100">{t("live.queued")}</p>
        </motion.div>
      )}
      {mode === "failed" && (
        <motion.div key="failed" initial={{ opacity: 0 }} animate={{ opacity: 1 }} exit={{ opacity: 0 }} className="flex flex-col gap-3">
          <motion.div
            initial={{ x: -8 }}
            animate={{ x: [0, -6, 6, -3, 3, 0] }}
            transition={{ duration: 0.5 }}
            className="flex items-start gap-3 rounded-2xl border border-ember-400/25 bg-ember-500/[0.08] p-4"
          >
            <CircleAlert className="mt-0.5 size-5 shrink-0 text-ember-300" />
            <p className="selectable text-[13.5px] leading-relaxed text-ember-200">{failedMessage}</p>
          </motion.div>
          {toggle}
          <LogBody open={open} entries={entries} />
        </motion.div>
      )}
      {mode === "done" && (
        <motion.div
          key="done"
          initial={{ opacity: 0, scale: 0.97 }}
          animate={{ opacity: 1, scale: 1 }}
          exit={{ opacity: 0 }}
          transition={{ duration: 0.4, ease: EASE_OUT_EXPO }}
          className="flex flex-col gap-3"
        >
          <div className="flex items-center gap-3 rounded-2xl border border-gold-400/20 bg-gold-400/[0.06] px-4 py-3">
            <motion.span initial={{ scale: 0, rotate: -90 }} animate={{ scale: 1, rotate: 0 }} transition={{ type: "spring", stiffness: 400, damping: 14, delay: 0.1 }}>
              <CircleCheck className="size-5 text-gold-300" />
            </motion.span>
            <p className="min-w-0 flex-1 text-[13.5px] text-gold-100">{doneMessage}</p>
          </div>
          {toggle}
          <LogBody open={open} entries={entries} />
        </motion.div>
      )}
    </AnimatePresence>
  );
}

function LogDisclosure({ count, open, onToggle }: { count: number; open: boolean; onToggle: () => void }) {
  const t = useT();
  return (
    <button
      type="button"
      onClick={onToggle}
      aria-expanded={open}
      className="group inline-flex items-center gap-1.5 self-start rounded-lg px-1.5 py-1 text-[12px] font-medium text-snow-400 transition-colors hover:text-snow-100"
    >
      <motion.span animate={{ rotate: open ? 90 : 0 }} transition={{ type: "spring", stiffness: 420, damping: 26 }} className="grid place-items-center">
        <ChevronRight className="size-3.5" />
      </motion.span>
      <ScrollText className="size-3.5 opacity-70" />
      {open ? t("live.hideLog") : t("live.showLog", { n: count })}
    </button>
  );
}

function LogBody({ open, entries }: { open: boolean; entries: LogEntry[] }) {
  const t = useT();
  return (
    <AnimatePresence initial={false}>
      {open && (
        <motion.div
          key="log"
          initial={{ opacity: 0, height: 0 }}
          animate={{ opacity: 1, height: "auto" }}
          exit={{ opacity: 0, height: 0 }}
          transition={{ duration: 0.4, ease: EASE_OUT_EXPO }}
          className="overflow-hidden"
        >
          <div className="pt-2">
            <StepLog entries={entries} emptyText={t("live.empty")} />
          </div>
        </motion.div>
      )}
    </AnimatePresence>
  );
}

export function RunControls({ id, runLabel, canRun = true, onRun }: {
  id: StageId; runLabel?: string; canRun?: boolean; onRun?: (steps: StepId[]) => void;
}) {
  const t = useT();
  const { def, index, state, status, ack, live } = useStage(id);
  const running = useStore((s) => s.running);
  const run = useStore((s) => s.run);
  const cancel = useStore((s) => s.cancel);
  const goToStage = useStore((s) => s.goToStage);
  const acknowledge = useStore((s) => s.acknowledge);
  const next = STAGES[index + 1];
  const remaining = remainingSteps(id, status, ack, live);
  const start = onRun ?? ((steps: StepId[]) => void run(steps));

  if (state === "running") {
    return (
      <Button variant="danger" size="lg" icon={CircleStop} onClick={() => void cancel()}>
        {t("common.cancel")}
      </Button>
    );
  }

  if (state === "done") {
    return (
      <>
        {next && (
          <Button variant="primary" size="lg" trailingIcon={ArrowRight} onClick={() => goToStage(next.id, false)}>
            {t("common.next")}
          </Button>
        )}
        {def.steps.length > 0 && (
          <Button variant="ghost" size="lg" icon={RotateCcw} disabled={running} onClick={() => start(def.steps)}>
            {t("common.rerun")}
          </Button>
        )}
      </>
    );
  }

  if (def.steps.length === 0) {
    return (
      <Button variant="primary" size="lg" trailingIcon={ArrowRight} onClick={() => acknowledge(id)}>
        {t("common.next")}
      </Button>
    );
  }

  return (
    <>
      <Button
        variant="primary"
        size="lg"
        icon={state === "failed" ? RotateCcw : Play}
        disabled={running || !canRun}
        onClick={() => start(def.steps)}
      >
        {state === "failed" ? t("common.retry") : (runLabel ?? t("common.run"))}
      </Button>
      {remaining.length > def.steps.length && (
        <Button variant="secondary" size="lg" icon={FastForward} disabled={running || !canRun} onClick={() => start(remaining)}>
          {t("common.runRemaining")}
        </Button>
      )}
    </>
  );
}
