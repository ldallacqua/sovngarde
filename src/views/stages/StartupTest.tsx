// The release candidate's startup test on the Ready screen: run it, follow its phases, read its report.
// The work is in crates/core (gametest); this only shows it.

import clsx from "clsx";
import type { LucideIcon } from "lucide-react";
import {
  ArrowDown,
  ChevronDown,
  CircleCheck,
  CircleX,
  ExternalLink,
  FileText,
  FolderInput,
  FolderOpen,
  Hourglass,
  Info,
  LoaderCircle,
  Power,
  ScanSearch,
  TriangleAlert,
  X,
} from "lucide-react";
import { AnimatePresence, motion } from "motion/react";
import { useEffect, useState } from "react";
import { Button, LinkButton, SectionLabel, StageBlock } from "@/components/ui";
import { formatBytes } from "@/lib/format";
import { useT } from "@/lib/i18n";
import { EASE_OUT_EXPO, bouncy } from "@/lib/motion";
import { useStore } from "@/lib/store";
import type { FolderId, GameTestPhase, GameTestReport, GameTestVerdict, LogIssue, OverwriteGroup, PluginLoad } from "@/lib/types";

export type T = ReturnType<typeof useT>;

/** The four steps shown while a test runs; compiling shaders is part of the plugins' step. */
const STEPS = ["launching", "loading", "settling", "closing"] as const;
const stepOf = (phase: GameTestPhase) => (phase === "shaders" ? "settling" : phase);
/** Findings shown before "Show all". */
export const FIRST_FINDINGS = 4;
const PANEL = "[data-review=startup-test]";

export function duration(secs: number, t: T): string {
  return secs < 60 ? t("test.secs", { n: secs }) : t("test.minSecs", { m: Math.floor(secs / 60), s: secs % 60 });
}

/** The time, every second, while mounted. */
export function useNow(): number {
  const [now, setNow] = useState(() => Date.now());
  useEffect(() => {
    const timer = setInterval(() => setNow(Date.now()), 1000);
    return () => clearInterval(timer);
  }, []);
  return now;
}

/** Open a log the report names, or a folder; a file that's gone becomes an error toast. */
export function useOpen() {
  const backend = useStore((s) => s.backend);
  const toast = useStore((s) => s.toast);
  const run = (open: Promise<void> | undefined) => void open?.catch((e: unknown) => toast("error", String(e)));
  return {
    log: (name: string) => run(backend?.openGameLog(name)),
    folder: (which: FolderId) => run(backend?.openFolder(which)),
  };
}

const DOT: Record<GameTestVerdict | "none" | "running", string> = {
  none: "bg-snow-500",
  running: "bg-frost-300 animate-pulse",
  passed: "bg-moss-400 shadow-[0_0_8px_rgb(74_222_128/0.7)]",
  warnings: "bg-gold-400 shadow-[0_0_8px_rgb(233_196_106/0.7)]",
  failed: "bg-ember-400 shadow-[0_0_8px_rgb(248_113_113/0.7)]",
};

/** Under the release candidate's Play button: the last test's result, and a way down to the panel. */
export function StartupTestLink() {
  const t = useT();
  const { running, report } = useStore((s) => s.gameTest);
  const state = running ? "running" : (report?.verdict ?? "none");
  return (
    <button
      type="button"
      onClick={() => document.querySelector(PANEL)?.scrollIntoView({ behavior: "smooth", block: "start" })}
      className="relative inline-flex items-center gap-2 rounded-full border border-white/[0.08] bg-black/20 px-3 py-1 text-[12px] text-snow-300 transition-colors outline-none hover:border-frost-300/30 hover:text-snow-100 focus-visible:ring-2 focus-visible:ring-frost-400/60"
    >
      <span aria-hidden className={clsx("size-1.5 rounded-full", DOT[state])} />
      {t("test.linkState", { state: t(`test.state.${state}`) })}
      <ArrowDown className="size-3.5 text-snow-400" strokeWidth={2.2} />
    </button>
  );
}

export function StartupTestPanel() {
  const t = useT();
  const { running, report } = useStore((s) => s.gameTest);
  const start = useStore((s) => s.startGameTest);
  const cancel = useStore((s) => s.cancelGameTest);
  // The player's own game, or the in-world test, blocks a new test.
  const otherTest = useStore((s) => s.worldTest.running);
  const busy = useStore((s) => s.session?.gameRunning === true) && !running && !otherTest;
  const [cancelling, setCancelling] = useState(false);
  useEffect(() => {
    if (!running) setCancelling(false);
  }, [running]);
  const lead = running ? "test.runningLead" : report ? "test.leadShort" : "test.lead";

  return (
    <StageBlock className="scroll-mt-6 p-6" data-review="startup-test" aria-busy={running}>
      <div className="flex flex-wrap items-start gap-x-4 gap-y-3">
        <span className="grid size-10 shrink-0 place-items-center rounded-xl bg-frost-300/10 text-frost-200 ring-1 ring-frost-300/20">
          <ScanSearch className="size-5" strokeWidth={1.75} />
        </span>
        <div className="min-w-0 flex-1 basis-64">
          <SectionLabel>{t("test.title")}</SectionLabel>
          <p className="mt-1.5 max-w-2xl text-[13px] leading-relaxed text-snow-300">{t(lead)}</p>
        </div>
        {running ? (
          <div className="flex flex-col items-end gap-1">
            <Button
              variant="secondary"
              size="sm"
              icon={X}
              loading={cancelling}
              onClick={() => {
                setCancelling(true);
                void cancel();
              }}
            >
              {t("test.cancel")}
            </Button>
            <span className="text-[11.5px] text-snow-400">{t("test.cancelHint")}</span>
          </div>
        ) : (
          <div className="flex flex-col items-end gap-1">
            <Button variant="secondary" icon={ScanSearch} disabled={busy || otherTest} onClick={() => void start()}>
              {t(report ? "test.again" : "test.start")}
            </Button>
            {(busy || otherTest) && <span className="text-[11.5px] text-snow-400">{t(otherTest ? "world.busyTest" : "test.busy")}</span>}
          </div>
        )}
      </div>
      <AnimatePresence mode="wait" initial={false}>
        {running ? <Progress key="running" /> : report ? <Result key={report.startedAt} report={report} /> : null}
      </AnimatePresence>
      {(running || report?.verdict !== "failed") && (
        <p className="mt-4 flex items-start gap-2 text-[12px] leading-relaxed text-snow-400">
          <Info className="mt-[3px] size-3.5 shrink-0" strokeWidth={2} />
          <span>{t("test.notCovered")}</span>
        </p>
      )}
    </StageBlock>
  );
}

function Progress() {
  const t = useT();
  const { phase, startedAt } = useStore((s) => s.gameTest);
  const now = useNow();
  const current = phase ?? "launching";
  const index = STEPS.indexOf(stepOf(current));
  const elapsed = startedAt ? Math.max(0, Math.round((now - startedAt) / 1000)) : 0;

  return (
    <motion.div
      initial={{ opacity: 0, y: 8 }}
      animate={{ opacity: 1, y: 0 }}
      exit={{ opacity: 0, y: -6 }}
      transition={{ duration: 0.45, ease: EASE_OUT_EXPO }}
      className="mt-5"
    >
      <ol className="grid grid-cols-4 gap-2.5">
        {STEPS.map((step, i) => {
          const state = i < index ? "done" : i === index ? "active" : "todo";
          const label = step === "settling" && current === "shaders" ? t("test.steps.shaders") : t(`test.steps.${step}`);
          return (
            <li key={step} className="flex min-w-0 flex-col gap-2" aria-current={state === "active" ? "step" : undefined}>
              <span className="relative h-1 overflow-hidden rounded-full bg-white/[0.07]">
                <motion.span
                  className="absolute inset-y-0 left-0 rounded-full bg-frost-300/70"
                  initial={false}
                  animate={{ width: state === "done" ? "100%" : "0%" }}
                  transition={{ duration: 0.6, ease: EASE_OUT_EXPO }}
                />
                {state === "active" && (
                  <span className="absolute inset-y-0 left-0 w-1/2 animate-sheen bg-gradient-to-r from-transparent via-frost-200/90 to-transparent" />
                )}
              </span>
              <span
                className={clsx(
                  "flex min-w-0 items-center gap-1.5 text-[12.5px] font-medium",
                  state === "active" ? "text-snow-50" : state === "done" ? "text-frost-200" : "text-snow-400",
                )}
              >
                {state === "done" ? (
                  <CircleCheck className="size-3.5 shrink-0" strokeWidth={2.2} />
                ) : state === "active" ? (
                  <LoaderCircle className="size-3.5 shrink-0 animate-spin" strokeWidth={2.2} />
                ) : (
                  <span className="size-3 shrink-0 rounded-full border border-white/15" />
                )}
                <span className="truncate">{label}</span>
              </span>
            </li>
          );
        })}
      </ol>
      <div className="mt-4 flex flex-wrap items-center justify-between gap-x-4 gap-y-1 rounded-xl border border-white/[0.06] bg-black/20 px-4 py-3">
        <AnimatePresence mode="wait" initial={false}>
          <motion.p
            key={current}
            aria-live="polite"
            initial={{ opacity: 0, y: 4 }}
            animate={{ opacity: 1, y: 0 }}
            exit={{ opacity: 0, y: -4 }}
            transition={{ duration: 0.25 }}
            className="min-w-0 flex-1 basis-64 text-[13px] leading-relaxed text-snow-100"
          >
            {t(`test.phase.${current}`)}
          </motion.p>
        </AnimatePresence>
        <span className="font-mono text-[12px] text-snow-400 tabular-nums">{duration(elapsed, t)}</span>
      </div>
    </motion.div>
  );
}

export const VERDICT: Record<GameTestVerdict, { icon: LucideIcon; ring: string; text: string; glow: string }> = {
  passed: {
    icon: CircleCheck,
    ring: "border-moss-400/30 bg-moss-400/[0.07]",
    text: "text-moss-300",
    glow: "shadow-[0_0_40px_-18px_rgb(74_222_128/0.7)]",
  },
  warnings: {
    icon: TriangleAlert,
    ring: "border-gold-400/30 bg-gold-400/[0.06]",
    text: "text-gold-200",
    glow: "shadow-[0_0_40px_-18px_rgb(233_196_106/0.7)]",
  },
  failed: {
    icon: CircleX,
    ring: "border-ember-400/35 bg-ember-400/[0.07]",
    text: "text-ember-300",
    glow: "shadow-[0_0_40px_-18px_rgb(248_113_113/0.7)]",
  },
};

export interface Finding {
  key: string;
  icon: LucideIcon;
  tone: "ember" | "gold" | "frost";
  title: string;
  /** The title is a name in the UI, not a file: no monospace. */
  plainTitle?: boolean;
  detail: string;
  /** The detail is a line copied from a log, in the log's language. */
  fromLog?: boolean;
  action?: { label: string; run: () => void };
}

export type Open = ReturnType<typeof useOpen>;

/** What the logs and Overwrite say, for both tests: crash logs first (they name the cause), then plugins that
 * didn't load, log errors and new files in Overwrite. */
export function logFindings(
  report: { crashLogs: string[]; issues: LogIssue[]; overwrite: OverwriteGroup[] },
  failedPlugins: PluginLoad[],
  t: T,
  open: Open,
): Finding[] {
  const found: Finding[] = [];
  for (const name of report.crashLogs) {
    found.push({
      key: `crash-${name}`,
      icon: FileText,
      tone: "ember",
      title: name,
      detail: t("test.finding.crash"),
      action: { label: t("test.open.crash"), run: () => open.log(name) },
    });
  }
  for (const plugin of failedPlugins) {
    found.push({
      key: `plugin-${plugin.file}`,
      icon: CircleX,
      tone: "ember",
      title: plugin.file,
      detail: plugin.message ?? t("test.finding.noResult"),
      fromLog: plugin.message !== null,
      action: { label: t("test.open.skse"), run: () => open.log("skse64.log") },
    });
  }
  report.issues
    .filter((issue) => issue.level === "error")
    .forEach((issue, i) =>
      found.push({
        key: `issue-${i}`,
        icon: TriangleAlert,
        tone: "ember",
        title: issue.count > 1 ? `${issue.log} · ${t("test.finding.times", { n: issue.count })}` : issue.log,
        detail: issue.text,
        fromLog: true,
        action: { label: t("test.open.log"), run: () => open.log(issue.log) },
      }),
    );
  for (const group of report.overwrite.filter((g) => !g.cache && g.new > 0)) {
    const size = formatBytes(group.bytes);
    found.push({
      key: `overwrite-${group.path}`,
      icon: FolderInput,
      tone: "gold",
      title: group.path,
      detail: group.new === 1 ? t("test.finding.overwriteOne", { size }) : t("test.finding.overwrite", { n: group.new, size }),
      action: { label: t("test.open.overwrite"), run: () => open.folder("overwrite") },
    });
  }
  return found;
}

function findingsOf(report: GameTestReport, t: T, open: Open): Finding[] {
  const found = logFindings(report, report.plugins.filter((p) => !p.loaded), t, open);
  if (report.forcedClose) found.push({ key: "forced", icon: Power, tone: "gold", title: t("test.steps.closing"), detail: t("test.finding.forced") });
  if (!report.settled && report.outcome === "mainMenu") {
    found.push({ key: "settle", icon: Hourglass, tone: "gold", title: t("test.steps.settling"), detail: t("test.finding.settle") });
  }
  return found;
}

export const TONE: Record<Finding["tone"], string> = {
  ember: "text-ember-300 bg-ember-400/10 ring-ember-400/25",
  gold: "text-gold-200 bg-gold-400/10 ring-gold-400/25",
  frost: "text-frost-200 bg-frost-300/10 ring-frost-300/25",
};

function Result({ report }: { report: GameTestReport }) {
  const t = useT();
  const language = useStore((s) => s.language);
  const open = useOpen();
  const [all, setAll] = useState(false);
  const look = VERDICT[report.verdict];
  const VerdictIcon = look.icon;

  const loaded = report.plugins.filter((p) => p.loaded).length;
  const missing = report.plugins.length - loaded;
  const errors = report.issues.filter((i) => i.level === "error").length;
  const warningIssues = report.issues.filter((i) => i.level === "warning");
  const warnings = warningIssues.reduce((n, i) => n + i.count, 0);
  const newFiles = report.overwrite.filter((g) => !g.cache).reduce((n, g) => n + g.new, 0);
  const cacheBytes = report.overwrite.filter((g) => g.cache).reduce((n, g) => n + g.bytes, 0);
  const findings = findingsOf(report, t, open);
  const summary =
    report.outcome !== "mainMenu"
      ? `${t(`test.outcome.${report.outcome}`)} ${findings.length > 0 ? t("test.next.findings") : t("test.next.logs")}`
      : report.verdict === "failed"
        ? t("test.summary.failedAtMenu")
        : t(`test.summary.${report.verdict}`);
  const shown = all ? findings : findings.slice(0, FIRST_FINDINGS);
  const date = new Date(report.startedAt).toLocaleString(language, { day: "numeric", month: "short", hour: "2-digit", minute: "2-digit" });

  const facts: { key: string; value: string; sub?: string; bad?: boolean }[] = [
    {
      key: "menu",
      value: report.mainMenuSecs !== null ? duration(report.mainMenuSecs, t) : t("test.values.none"),
      sub: report.shadersSecs !== null ? t("test.values.shaders", { time: duration(report.shadersSecs, t) }) : undefined,
      bad: report.outcome !== "mainMenu",
    },
    {
      key: "plugins",
      value: t("test.values.pluginsOf", { n: loaded, total: report.plugins.length }),
      sub: missing > 0 ? t("test.values.notLoaded", { n: missing }) : undefined,
      bad: missing > 0,
    },
    {
      key: "errors",
      value: String(errors),
      sub: warnings === 1 ? t("test.values.warningOne") : warnings > 1 ? t("test.values.warnings", { n: warnings }) : undefined,
    },
    {
      key: "overwrite",
      value: newFiles === 0 ? t("test.values.nothingNew") : newFiles === 1 ? t("test.values.newFile") : t("test.values.newFiles", { n: newFiles }),
      sub: cacheBytes > 0 ? t("test.values.cache", { size: formatBytes(cacheBytes) }) : undefined,
    },
  ];

  return (
    <motion.div
      initial={{ opacity: 0, y: 8 }}
      animate={{ opacity: 1, y: 0 }}
      exit={{ opacity: 0, y: -6 }}
      transition={{ duration: 0.5, ease: EASE_OUT_EXPO }}
      className="mt-5"
    >
      <div role="status" className={clsx("flex items-start gap-3 rounded-2xl border px-4 py-3.5", look.ring, look.glow)}>
        <motion.span initial={{ scale: 0.4, opacity: 0 }} animate={{ scale: 1, opacity: 1 }} transition={{ ...bouncy, delay: 0.1 }} className={clsx("mt-0.5", look.text)}>
          <VerdictIcon className="size-5" strokeWidth={2} />
        </motion.span>
        <div className="min-w-0 flex-1">
          <div className={clsx("font-display text-[16px] font-semibold", look.text)}>{t(`test.verdict.${report.verdict}`)}</div>
          <p className="mt-0.5 text-[13px] leading-relaxed text-snow-200">{summary}</p>
        </div>
        {report.verdict !== "passed" && (
          <Button variant="ghost" size="sm" icon={FolderOpen} onClick={() => open.folder("skseLogs")} className="shrink-0 self-center">
            {t("test.open.logs")}
          </Button>
        )}
      </div>

      <dl className="mt-4 grid grid-cols-2 gap-x-6 gap-y-4 sm:grid-cols-4">
        {facts.map((fact) => (
          <div key={fact.key} className="min-w-0">
            <dt className="text-[11px] font-semibold tracking-[0.12em] text-snow-400 uppercase">{t(`test.facts.${fact.key}`)}</dt>
            <dd className={clsx("mt-1 text-[15px] font-semibold tabular-nums", fact.bad ? "text-ember-300" : "text-snow-50")}>{fact.value}</dd>
            {fact.sub && <dd className="mt-0.5 text-[12px] text-snow-400">{fact.sub}</dd>}
          </div>
        ))}
      </dl>

      {findings.length > 0 && (
        <div className="mt-5 border-t border-white/[0.06] pt-4">
          <SectionLabel>{t(report.verdict === "failed" ? "test.findingsFailed" : "test.findings")}</SectionLabel>
          <ul className="mt-3 flex flex-col gap-2">
            {shown.map((finding) => (
              <FindingRow key={finding.key} finding={finding} />
            ))}
          </ul>
          {findings.length > FIRST_FINDINGS && (
            <LinkButton className="mt-2 text-[12.5px]" onClick={() => setAll((v) => !v)}>
              {all ? t("test.less") : t("test.more", { n: findings.length })}
            </LinkButton>
          )}
        </div>
      )}

      {warningIssues.length > 0 && <Warnings issues={warningIssues} total={warnings} />}

      <p className="mt-4 text-[12px] text-snow-400">{t("test.when", { date, time: duration(report.totalSecs, t) })}</p>
    </motion.div>
  );
}

export function FindingRow({ finding }: { finding: Finding }) {
  const t = useT();
  const Icon = finding.icon;
  return (
    <li className="flex items-start gap-3 rounded-xl border border-white/[0.06] bg-black/20 px-3.5 py-2.5">
      <span className={clsx("mt-0.5 grid size-6 shrink-0 place-items-center rounded-lg ring-1", TONE[finding.tone])}>
        <Icon className="size-3.5" strokeWidth={2.2} />
      </span>
      <div className="min-w-0 flex-1">
        <div className={clsx("truncate text-snow-100", finding.plainTitle ? "text-[12.5px] font-medium" : "font-mono text-[12px]")} title={finding.title}>
          {finding.title}
        </div>
        <p className="mt-0.5 text-[12.5px] leading-relaxed break-words text-snow-300">
          {finding.fromLog && (
            <span className="mr-1.5 rounded border border-white/10 px-1 py-px align-[1px] text-[10.5px] font-semibold tracking-wide text-snow-400 uppercase">
              {t("test.fromLog")}
            </span>
          )}
          {finding.detail}
        </p>
      </div>
      {finding.action && (
        <LinkButton className="mt-0.5 shrink-0 text-[12px]" trailingIcon={ExternalLink} onClick={finding.action.run}>
          {finding.action.label}
        </LinkButton>
      )}
    </li>
  );
}

/** The log warnings: counted in the facts, listed here on demand. They don't change the verdict. */
export function Warnings({ issues, total }: { issues: LogIssue[]; total: number }) {
  const t = useT();
  const open = useOpen();
  const [shown, setShown] = useState(false);
  return (
    <div className="mt-4">
      <button
        type="button"
        aria-expanded={shown}
        onClick={() => setShown((v) => !v)}
        className="inline-flex items-center gap-1.5 rounded text-[12.5px] font-medium text-snow-300 outline-none transition-colors hover:text-snow-100 focus-visible:ring-2 focus-visible:ring-frost-400/60"
      >
        <ChevronDown className={clsx("size-3.5 transition-transform duration-300", shown && "rotate-180")} strokeWidth={2.2} />
        {total === 1 ? t("test.warningsOne") : t("test.warnings", { n: total })}
        <span className="text-snow-400">· {t("test.warningsNote")}</span>
      </button>
      <AnimatePresence initial={false}>
        {shown && (
          <motion.ul
            initial={{ height: 0, opacity: 0 }}
            animate={{ height: "auto", opacity: 1 }}
            exit={{ height: 0, opacity: 0 }}
            transition={{ duration: 0.35, ease: EASE_OUT_EXPO }}
            className="mt-2 flex flex-col gap-1.5 overflow-hidden"
          >
            {issues.map((issue, i) => (
              <li key={i} className="flex items-start gap-3 rounded-lg border border-white/[0.05] bg-black/15 px-3 py-2">
                <TriangleAlert className="mt-0.5 size-3.5 shrink-0 text-gold-300" strokeWidth={2.2} />
                <div className="min-w-0 flex-1">
                  <div className="truncate font-mono text-[11.5px] text-snow-200" title={issue.log}>
                    {issue.count > 1 ? `${issue.log} · ${t("test.finding.times", { n: issue.count })}` : issue.log}
                  </div>
                  <p className="mt-0.5 text-[12px] leading-relaxed break-words text-snow-400">{issue.text}</p>
                </div>
                <LinkButton className="shrink-0 text-[12px]" trailingIcon={ExternalLink} onClick={() => open.log(issue.log)}>
                  {t("test.open.log")}
                </LinkButton>
              </li>
            ))}
          </motion.ul>
        )}
      </AnimatePresence>
    </div>
  );
}
