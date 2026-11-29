// The live activity column: every log line, progress update and step change
// from the Rust core, as it happens.

import clsx from "clsx";
import { Activity, ChevronsRight, Eraser, Radio, Snowflake } from "lucide-react";
import { AnimatePresence, motion } from "motion/react";
import { memo, useLayoutEffect, useRef, useState } from "react";
import { formatClock, percent } from "@/lib/format";
import { useT, type Translate } from "@/lib/i18n";
import { STAGES, STEP_TO_STAGE } from "@/lib/journey";
import { EASE_OUT_EXPO, spring } from "@/lib/motion";
import { useStore, type LogEntry } from "@/lib/store";
import type { LogLevel } from "@/lib/types";
import { ProgressBar } from "./ProgressBar";
import { Segmented, Switch } from "./ui";

const VISIBLE = 350;

const levelStyle: Record<LogLevel, { bar: string; text: string }> = {
  debug: { bar: "bg-snow-500/40", text: "text-snow-400" },
  info: { bar: "bg-frost-400/50", text: "text-snow-200" },
  success: { bar: "bg-moss-400", text: "text-moss-300" },
  warn: { bar: "bg-amber-400", text: "text-amber-200" },
  error: { bar: "bg-ember-400", text: "text-ember-300" },
};

export function ActivityPanel() {
  const t = useT();
  const open = useStore((s) => s.activityOpen);
  const setOpen = useStore((s) => s.setActivityOpen);
  const log = useStore((s) => s.log);
  const running = useStore((s) => s.running);
  const runningStep = useStore((s) => s.runningStep);
  const progress = useStore((s) => (s.runningStep ? s.progress[s.runningStep] : undefined));
  const follow = useStore((s) => s.follow);
  const setFollow = useStore((s) => s.setFollow);
  const clearLog = useStore((s) => s.clearLog);
  const stage = useStore((s) => s.stage);
  const [filter, setFilter] = useState<"all" | "step">("all");

  const stageSteps = STAGES.find((s) => s.id === stage)?.steps ?? [];
  const filtered = filter === "all" ? log : log.filter((e) => e.step !== null && stageSteps.includes(e.step));
  const entries = filtered.slice(-VISIBLE);

  const scroller = useRef<HTMLDivElement>(null);
  const stick = useRef(true);
  useLayoutEffect(() => {
    const el = scroller.current;
    if (el && stick.current) el.scrollTop = el.scrollHeight;
  }, [entries.length, open, filter]);

  return (
    <motion.aside
      className="relative z-10 flex h-full shrink-0 flex-col overflow-hidden border-l border-white/[0.06] bg-ink-950/45 backdrop-blur-xl"
      initial={false}
      animate={{ width: open ? 372 : 56 }}
      transition={{ type: "spring", stiffness: 260, damping: 32 }}
    >
      <AnimatePresence initial={false} mode="popLayout">
        {open ? (
          <motion.div
            key="open"
            className="flex h-full w-[372px] flex-col"
            initial={{ opacity: 0, x: 24 }}
            animate={{ opacity: 1, x: 0, transition: { duration: 0.4, ease: EASE_OUT_EXPO, delay: 0.08 } }}
            exit={{ opacity: 0, x: 24, transition: { duration: 0.15 } }}
          >
            {/* Header */}
            <div className="flex flex-col gap-3 border-b border-white/[0.06] px-5 pt-4 pb-3.5">
              <div className="flex items-center gap-2.5">
                <LiveDot live={running} />
                <h2 className="text-[13px] font-semibold tracking-[0.14em] text-snow-100 uppercase">{t("activity.title")}</h2>
                <span className="ml-auto rounded-full bg-white/[0.05] px-2 py-0.5 font-mono text-[10.5px] text-snow-400">
                  {t("activity.events", { n: filtered.length })}
                </span>
                <button
                  type="button"
                  title={t("activity.hide")}
                  onClick={() => setOpen(false)}
                  className="grid size-7 place-items-center rounded-lg text-snow-400 transition-colors hover:bg-white/[0.06] hover:text-snow-50"
                >
                  <ChevronsRight className="size-4" />
                </button>
              </div>

              <AnimatePresence initial={false}>
                {running && runningStep && (
                  <motion.div
                    key="now"
                    initial={{ opacity: 0, height: 0 }}
                    animate={{ opacity: 1, height: "auto" }}
                    exit={{ opacity: 0, height: 0 }}
                    transition={{ duration: 0.35, ease: EASE_OUT_EXPO }}
                    className="overflow-hidden"
                  >
                    <div className="rounded-xl border border-gold-400/20 bg-gold-400/[0.06] p-3">
                      <div className="flex items-center justify-between gap-3 text-[12px]">
                        <span className="truncate font-medium text-gold-100">{t(`stages.${STEP_TO_STAGE[runningStep]}.title`)}</span>
                        <span className="font-mono text-gold-200 tabular-nums">{percent(progress?.fraction)}</span>
                      </div>
                      <ProgressBar className="mt-2" fraction={progress?.fraction ?? null} active size="sm" />
                      {progress?.message && <p className="mt-2 truncate font-mono text-[11px] text-snow-400">{progress.message}</p>}
                    </div>
                  </motion.div>
                )}
              </AnimatePresence>

              <div className="flex items-center gap-2">
                <Segmented
                  size="sm"
                  value={filter}
                  onChange={setFilter}
                  options={[
                    { value: "all", label: t("activity.filterAll") },
                    { value: "step", label: t("activity.filterStep") },
                  ]}
                />
                <label className="ml-auto flex items-center gap-2 text-[11.5px] whitespace-nowrap text-snow-300">
                  {t("activity.follow")}
                  <Switch checked={follow} onChange={setFollow} tone="frost" label={t("activity.follow")} />
                </label>
                <button
                  type="button"
                  title={t("activity.clear")}
                  onClick={clearLog}
                  className="grid size-7 place-items-center rounded-lg text-snow-400 transition-colors hover:bg-white/[0.06] hover:text-snow-50"
                >
                  <Eraser className="size-3.5" />
                </button>
              </div>
            </div>

            {/* Feed */}
            <div
              ref={scroller}
              onScroll={(e) => {
                const el = e.currentTarget;
                stick.current = el.scrollHeight - el.scrollTop - el.clientHeight < 48;
              }}
              className="selectable relative flex-1 overflow-y-auto px-3 py-3 [mask-image:linear-gradient(180deg,transparent,#000_16px,#000_calc(100%-16px),transparent)]"
            >
              {entries.length === 0 ? (
                <EmptyFeed text={t("activity.empty")} />
              ) : (
                <ul className="flex flex-col gap-0.5">
                  {entries.map((e) => (
                    <LogRow key={e.id} entry={e} t={t} />
                  ))}
                </ul>
              )}
            </div>
          </motion.div>
        ) : (
          <motion.button
            key="closed"
            type="button"
            onClick={() => setOpen(true)}
            title={t("activity.show")}
            className="flex h-full w-14 flex-col items-center gap-4 pt-4 text-snow-400 transition-colors hover:text-snow-50"
            initial={{ opacity: 0 }}
            animate={{ opacity: 1, transition: { delay: 0.12 } }}
            exit={{ opacity: 0, transition: { duration: 0.1 } }}
          >
            <span className="grid size-9 place-items-center rounded-xl border border-white/10 bg-white/[0.04]">
              <Activity className="size-4" />
            </span>
            <LiveDot live={running} />
            <span className="text-[11px] font-semibold tracking-[0.2em] uppercase [writing-mode:vertical-rl]">{t("activity.title")}</span>
            {log.length > 0 && (
              <motion.span
                key={log.length}
                initial={{ scale: 1.4 }}
                animate={{ scale: 1 }}
                transition={spring}
                className="rounded-full bg-frost-400/15 px-1.5 py-0.5 font-mono text-[10px] text-frost-200"
              >
                {log.length > 999 ? "999+" : log.length}
              </motion.span>
            )}
          </motion.button>
        )}
      </AnimatePresence>
    </motion.aside>
  );
}

function LiveDot({ live }: { live: boolean }) {
  return (
    <span className="relative flex size-2.5 items-center justify-center">
      {live && <span className="absolute inset-0 animate-ping-soft rounded-full bg-aurora-teal" />}
      <span className={clsx("relative size-2 rounded-full transition-colors duration-500", live ? "bg-aurora-teal shadow-[0_0_10px_#2dd4bf]" : "bg-snow-500")} />
    </span>
  );
}

const LogRow = memo(function LogRow({ entry, t }: { entry: LogEntry; t: Translate }) {
  const style = levelStyle[entry.level];
  return (
    <motion.li
      initial={{ opacity: 0, x: 14, filter: "blur(3px)" }}
      animate={{ opacity: 1, x: 0, filter: "blur(0px)" }}
      transition={{ duration: 0.45, ease: EASE_OUT_EXPO }}
      className="group relative flex gap-2.5 rounded-lg py-1.5 pr-2 pl-3 transition-colors hover:bg-white/[0.03]"
    >
      <span className={clsx("absolute top-2 bottom-2 left-0 w-[2px] rounded-full", style.bar)} />
      <div className="min-w-0 flex-1">
        <div className="flex items-center gap-2 text-[10.5px]">
          <span className="font-mono text-snow-500 tabular-nums">{formatClock(entry.timestamp)}</span>
          {entry.step && (
            <span className="truncate rounded px-1.5 py-px text-[10px] font-semibold tracking-wider text-frost-300/90 uppercase ring-1 ring-frost-400/15">
              {t(`stages.${STEP_TO_STAGE[entry.step]}.short`)}
            </span>
          )}
        </div>
        <p className={clsx("mt-0.5 font-mono text-[11.5px] leading-[1.55] break-words", style.text)}>{entry.message}</p>
      </div>
    </motion.li>
  );
});

function EmptyFeed({ text }: { text: string }) {
  return (
    <div className="flex h-full flex-col items-center justify-center gap-4 px-8 text-center">
      <motion.div
        className="grid size-14 place-items-center rounded-2xl border border-white/10 bg-white/[0.03] text-frost-300"
        animate={{ y: [0, -6, 0], rotate: [0, 8, 0] }}
        transition={{ duration: 6, repeat: Infinity, ease: "easeInOut" }}
      >
        <Snowflake className="size-6" />
      </motion.div>
      <p className="text-[12.5px] leading-relaxed text-snow-400">{text}</p>
      <Radio className="size-4 text-snow-500" />
    </div>
  );
}
