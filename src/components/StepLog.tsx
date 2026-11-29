// Diagnostic log for one pipeline step, shown on request inside its stage.

import clsx from "clsx";
import { memo, useLayoutEffect, useRef } from "react";
import { formatClock } from "@/lib/format";
import type { LogEntry } from "@/lib/store";
import type { LogLevel } from "@/lib/types";

const levelStyle: Record<LogLevel, { bar: string; text: string }> = {
  debug: { bar: "bg-snow-500/40", text: "text-snow-400" },
  info: { bar: "bg-frost-400/50", text: "text-snow-200" },
  success: { bar: "bg-moss-400", text: "text-moss-300" },
  warn: { bar: "bg-amber-400", text: "text-amber-200" },
  error: { bar: "bg-ember-400", text: "text-ember-300" },
};

/** Every line of the step, scrolled to the newest unless the user scrolled up. */
export function StepLog({ entries, emptyText }: { entries: LogEntry[]; emptyText: string }) {
  const scroller = useRef<HTMLDivElement>(null);
  const stick = useRef(true);
  useLayoutEffect(() => {
    const el = scroller.current;
    if (el && stick.current) el.scrollTop = el.scrollHeight;
  }, [entries.length]);

  return (
    <div
      ref={scroller}
      onScroll={(e) => {
        const el = e.currentTarget;
        stick.current = el.scrollHeight - el.scrollTop - el.clientHeight < 32;
      }}
      className="selectable max-h-[280px] overflow-y-auto rounded-xl border border-white/[0.06] bg-ink-950/50 px-2 py-2"
    >
      {entries.length === 0 ? (
        <p className="px-2 py-3 text-[12px] text-snow-500">{emptyText}</p>
      ) : (
        <ul className="flex flex-col gap-0.5">
          {entries.map((e) => (
            <LogRow key={e.id} entry={e} />
          ))}
        </ul>
      )}
    </div>
  );
}

const LogRow = memo(function LogRow({ entry }: { entry: LogEntry }) {
  const style = levelStyle[entry.level];
  return (
    <li className="relative flex gap-3 rounded-lg py-1 pr-2 pl-3 transition-colors hover:bg-white/[0.03]">
      <span className={clsx("absolute top-1.5 bottom-1.5 left-0 w-[2px] rounded-full", style.bar)} />
      <span className="shrink-0 pt-px font-mono text-[10.5px] text-snow-500 tabular-nums">{formatClock(entry.timestamp)}</span>
      <p className={clsx("min-w-0 font-mono text-[11.5px] leading-[1.55] break-words", style.text)}>{entry.message}</p>
    </li>
  );
});
