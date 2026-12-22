// The release candidate's in-world test on the Ready screen: run it, follow the tour, read its report.
// The work is in crates/core (gametest::world); this only shows it.

import clsx from "clsx";
import type { LucideIcon } from "lucide-react";
import { Camera, CircleCheck, CircleDashed, CircleX, Compass, FileText, FolderOpen, Hourglass, ImageOff, Images, Info, LoaderCircle, MapPin, MonitorOff, RotateCcw, UserRound, X } from "lucide-react";
import { AnimatePresence, motion } from "motion/react";
import { useEffect, useState } from "react";
import { Button, LinkButton, SectionLabel, StageBlock } from "@/components/ui";
import { useT } from "@/lib/i18n";
import { EASE_OUT_EXPO, bouncy } from "@/lib/motion";
import { useStore } from "@/lib/store";
import type { WorldPhase, WorldReport, WorldTest, WorldTestOutcome } from "@/lib/types";
import type { Finding, Open, T } from "./StartupTest";
import { FIRST_FINDINGS, FindingRow, VERDICT, Warnings, duration, logFindings, useNow, useOpen } from "./StartupTest";

/** The five steps shown while the test runs. */
const STEPS = ["preparing", "loading", "testing", "saveLoad", "closing"] as const;
type Step = (typeof STEPS)[number];

/** A start after a crash belongs to the tour: the steps don't go back. The start for the shaders gets the tour ready. */
function stepOf(phase: WorldPhase, launch: number): Step {
  if (phase === "shaders") return "preparing";
  if (phase === "launching" || phase === "loading") return launch > 1 ? "testing" : "loading";
  return phase;
}

export function WorldTestPanel() {
  const t = useT();
  const { running, report } = useStore((s) => s.worldTest);
  const start = useStore((s) => s.startWorldTest);
  const cancel = useStore((s) => s.cancelGameTest);
  // The player's own game, or the startup test, blocks a new test.
  const otherTest = useStore((s) => s.gameTest.running);
  const playing = useStore((s) => s.session?.gameRunning === true) && !running && !otherTest;
  const [cancelling, setCancelling] = useState(false);
  useEffect(() => {
    if (!running) setCancelling(false);
  }, [running]);
  const lead = running ? "world.runningLead" : report ? "world.leadShort" : "world.lead";

  return (
    <StageBlock className="scroll-mt-6 p-6" data-review="world-test" aria-busy={running}>
      <div className="flex flex-wrap items-start gap-x-4 gap-y-3">
        <span className="grid size-10 shrink-0 place-items-center rounded-xl bg-frost-300/10 text-frost-200 ring-1 ring-frost-300/20">
          <Compass className="size-5" strokeWidth={1.75} />
        </span>
        <div className="min-w-0 flex-1 basis-64">
          <SectionLabel>{t("world.title")}</SectionLabel>
          <p className="mt-1.5 max-w-2xl text-[13px] leading-relaxed text-snow-300">{t(lead)}</p>
          {!running && !report && (
            <p className="mt-2 flex items-center gap-2 text-[12.5px] font-medium text-snow-100">
              <Hourglass className="size-3.5 shrink-0 text-gold-300" strokeWidth={2.2} aria-hidden />
              <span>{t("world.leadNote")}</span>
            </p>
          )}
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
            <Button variant="secondary" icon={Compass} disabled={playing || otherTest} onClick={() => void start()}>
              {t(report ? "world.again" : "world.start")}
            </Button>
            {(playing || otherTest) && <span className="text-[11.5px] text-snow-400">{t(otherTest ? "world.busyTest" : "test.busy")}</span>}
          </div>
        )}
      </div>
      <AnimatePresence mode="wait" initial={false}>
        {running ? <Progress key="running" /> : report ? <Result key={report.startedAt} report={report} /> : null}
      </AnimatePresence>
      <p className="mt-4 flex items-start gap-2 text-[12px] leading-relaxed text-snow-400">
        <Info className="mt-[3px] size-3.5 shrink-0" strokeWidth={2} />
        <span>{t("world.untouched")}</span>
      </p>
    </StageBlock>
  );
}

function Progress() {
  const t = useT();
  const { progress, startedAt } = useStore((s) => s.worldTest);
  const now = useNow();
  const phase = progress?.phase ?? "preparing";
  const launch = progress?.launch ?? 0;
  const index = STEPS.indexOf(stepOf(phase, launch));
  const elapsed = startedAt ? Math.max(0, Math.round((now - startedAt) / 1000)) : 0;
  const touring = progress !== null && progress.total > 0 && (phase === "testing" || (launch > 1 && phase !== "saveLoad" && phase !== "closing"));
  const line =
    phase === "testing"
      ? progress?.current
        ? t("world.phase.testing", { label: progress.current })
        : t("world.phase.testingNext")
      : phase === "loading" && launch > 1
        ? t("world.phase.reloading")
        : t(`world.phase.${phase}`);

  return (
    <motion.div
      initial={{ opacity: 0, y: 8 }}
      animate={{ opacity: 1, y: 0 }}
      exit={{ opacity: 0, y: -6 }}
      transition={{ duration: 0.45, ease: EASE_OUT_EXPO }}
      className="mt-5"
    >
      <ol className="grid grid-cols-5 gap-2.5">
        {STEPS.map((step, i) => {
          const state = i < index ? "done" : i === index ? "active" : "todo";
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
                <span className="truncate">{t(`world.steps.${step}`)}</span>
              </span>
            </li>
          );
        })}
      </ol>
      <div className="mt-4 rounded-xl border border-white/[0.06] bg-black/20 px-4 py-3">
        <div className="flex flex-wrap items-center justify-between gap-x-4 gap-y-1">
          <AnimatePresence mode="wait" initial={false}>
            <motion.p
              key={line}
              aria-live="polite"
              initial={{ opacity: 0, y: 4 }}
              animate={{ opacity: 1, y: 0 }}
              exit={{ opacity: 0, y: -4 }}
              transition={{ duration: 0.25 }}
              className="min-w-0 flex-1 basis-64 text-[13px] leading-relaxed text-snow-100"
            >
              {line}
            </motion.p>
          </AnimatePresence>
          <span className="font-mono text-[12px] text-snow-400 tabular-nums">{duration(elapsed, t)}</span>
        </div>
        {touring && progress && (
          <div className="mt-3 flex flex-wrap items-center gap-x-3 gap-y-2">
            <span
              role="progressbar"
              aria-valuemin={0}
              aria-valuemax={progress.total}
              aria-valuenow={progress.done}
              aria-label={t("world.count", { done: progress.done, total: progress.total })}
              className="relative h-1.5 min-w-40 flex-1 overflow-hidden rounded-full bg-white/[0.07]"
            >
              <motion.span
                className="absolute inset-y-0 left-0 rounded-full bg-gradient-to-r from-frost-400/80 to-frost-200"
                initial={false}
                animate={{ width: `${(progress.done / progress.total) * 100}%` }}
                transition={{ duration: 0.6, ease: EASE_OUT_EXPO }}
              />
            </span>
            <span className="text-[12px] text-snow-300 tabular-nums">{t("world.count", { done: progress.done, total: progress.total })}</span>
            {launch > 1 && (
              <span
                title={t("world.restartHint")}
                className="inline-flex cursor-help items-center gap-1.5 rounded-full border border-gold-400/25 bg-gold-400/[0.08] px-2.5 py-0.5 text-[11.5px] font-medium text-gold-200"
              >
                <RotateCcw className="size-3" strokeWidth={2.2} />
                {t("world.restart", { n: launch })}
              </span>
            )}
          </div>
        )}
      </div>
    </motion.div>
  );
}

const STOP: Record<WorldTestOutcome, { icon: LucideIcon; tone: string }> = {
  passed: { icon: CircleCheck, tone: "text-moss-300" },
  crashed: { icon: CircleX, tone: "text-ember-300" },
  frozen: { icon: Hourglass, tone: "text-ember-300" },
  notRun: { icon: CircleDashed, tone: "text-snow-500" },
};

function worldFindings(report: WorldReport, t: T, open: Open, openShot: (file?: string) => void): Finding[] {
  const found: Finding[] = [];
  // Crash logs are named by time, and the stops crash in tour order: with one log per crash, they pair up.
  const crashed = report.tests.filter((s) => s.outcome === "crashed");
  const logs = [...report.crashLogs].sort();
  // The start for the shaders comes before the tour, so its crash log is the oldest.
  const warmUpCrashed = report.warmUp?.end === "crashed";
  const warmUpLog = warmUpCrashed && logs.length === crashed.length + 1 ? logs.shift() : undefined;
  if (warmUpCrashed || report.warmUp?.end === "frozen") {
    found.push({
      key: "warm-up",
      icon: warmUpCrashed ? CircleX : Hourglass,
      tone: warmUpCrashed ? "ember" : "gold",
      title: t("world.finding.warmUpTitle"),
      plainTitle: true,
      detail: t(warmUpCrashed ? "world.finding.warmUpCrashed" : "world.finding.warmUpFrozen"),
      action: warmUpLog ? { label: t("test.open.crash"), run: () => open.log(warmUpLog) } : undefined,
    });
  }
  const paired = logs.length === crashed.length;
  // The stops that broke first: they say where.
  for (const stop of report.tests.filter((s) => s.outcome === "crashed" || s.outcome === "frozen")) {
    const log = paired && stop.outcome === "crashed" ? logs[crashed.indexOf(stop)] : undefined;
    found.push({
      key: `stop-${stop.name}`,
      icon: stop.suite === "npcs" ? UserRound : MapPin,
      tone: "ember",
      title: stop.label,
      plainTitle: true,
      detail: t(`world.finding.${stop.outcome}`),
      action: log ? { label: t("test.open.crash"), run: () => open.log(log) } : undefined,
    });
  }
  // Not a failure: the PC had no screen on, so a part of the test was left out on purpose.
  if (report.noScreen) {
    found.push({ key: "screen", icon: MonitorOff, tone: "gold", title: t("world.finding.noScreenTitle"), plainTitle: true, detail: t("world.finding.noScreen") });
  }
  // A lead, not a verdict: the picture opens from here, so the player decides.
  for (const odd of report.oddPictures ?? []) {
    found.push({
      key: `odd-${odd.file}`,
      icon: ImageOff,
      tone: "gold",
      title: odd.label,
      plainTitle: true,
      detail: t(`world.finding.odd.${odd.oddity}`),
      action: { label: t("world.shot"), run: () => openShot(odd.file) },
    });
  }
  if (report.saveLoad === "notSaved") {
    found.push({ key: "save", icon: Hourglass, tone: "gold", title: t("world.facts.save"), plainTitle: true, detail: t("world.finding.notSaved") });
  }
  if (report.saveLoad === "notLoaded" || report.saveLoad === "crashed" || report.saveLoad === "frozen") {
    found.push({
      key: "save",
      icon: CircleX,
      tone: "ember",
      title: t("world.facts.save"),
      plainTitle: true,
      detail: `${t("world.finding.saveFailed")} ${t(`world.values.save.${report.saveLoad}`)}.`,
    });
  }
  return [...found, ...logFindings(report, report.failedPlugins, t, open)];
}

function Result({ report }: { report: WorldReport }) {
  const t = useT();
  const language = useStore((s) => s.language);
  const open = useOpen();
  const openShot = useOpenShot();
  const [all, setAll] = useState(false);
  const look = VERDICT[report.verdict];
  const VerdictIcon = look.icon;

  const count = (outcome: WorldTestOutcome) => report.tests.filter((s) => s.outcome === outcome).length;
  const passed = count("passed");
  const broken: [WorldTestOutcome, number][] = (["crashed", "frozen", "notRun"] as const).map((o) => [o, count(o)]);
  const restarts = report.launches.slice(1).filter((_, i) => {
    const before = report.launches[i];
    return before?.end === "crashed" || before?.end === "frozen";
  }).length;
  const errors = report.issues.filter((i) => i.level === "error").length;
  const warningIssues = report.issues.filter((i) => i.level === "warning");
  const warnings = warningIssues.reduce((n, i) => n + i.count, 0);
  const findings = worldFindings(report, t, open, openShot);
  const shown = all ? findings : findings.slice(0, FIRST_FINDINGS);
  // A summary that names one point only when it is the only one.
  const onlyPoint = report.verdict === "warnings" && report.saveLoad === "loaded" && errors === 0 && !report.overwrite.some((g) => g.new > 0 && !g.cache);
  const summary = report.halt
    ? t(`world.halt.${report.halt}`)
    : onlyPoint && report.noScreen
      ? t("world.summary.noScreen")
      : t(`world.summary.${report.verdict}`);
  const date = new Date(report.startedAt).toLocaleString(language, { day: "numeric", month: "short", hour: "2-digit", minute: "2-digit" });
  const saveBad = report.saveLoad === "notLoaded" || report.saveLoad === "crashed" || report.saveLoad === "frozen";
  // The start for the shaders counts among the starts, with the compile time when it saw the compile through (else
  // its finding says what happened). A compile its check didn't foresee gets the startup test's note. The time
  // doesn't break.
  const shaders = report.shadersSecs !== null ? duration(report.shadersSecs, t).replaceAll(" ", " ") : null;
  const shadersNote = report.warmUp
    ? report.warmUp.end === "finished" && shaders
      ? t("world.values.forShadersTime", { time: shaders })
      : t("world.values.forShaders")
    : shaders && t("test.values.shaders", { time: shaders });
  const restartNote = restarts > 0 ? t("world.values.afterCrash", { n: restarts }) : shadersNote ? null : t("world.values.noRestart");

  const facts: { key: string; value: string; sub?: string; bad?: boolean }[] = [
    {
      key: "stops",
      value: t("world.values.stopsOf", { n: passed, total: report.tests.length }),
      sub: broken
        .filter(([, n]) => n > 0)
        .map(([o, n]) => t(`world.values.${o}`, { n }))
        .join(" · ") || undefined,
      bad: passed < report.tests.length,
    },
    { key: "save", value: t(`world.values.save.${report.saveLoad}`), bad: saveBad },
    {
      key: "starts",
      value: String(report.launches.length + (report.warmUp ? 1 : 0)),
      sub: [shadersNote, restartNote].filter(Boolean).join(" · "),
    },
    {
      key: "errors",
      value: String(errors),
      sub: warnings === 1 ? t("test.values.warningOne") : warnings > 1 ? t("test.values.warnings", { n: warnings }) : undefined,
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
        {/* A halted tour has no stop to point at: SKSE's own log says how far the game got. */}
        {report.halt ? (
          <Button variant="ghost" size="sm" icon={FileText} onClick={() => open.log("skse64.log")} className="shrink-0 self-center">
            {t("test.open.skse")}
          </Button>
        ) : (
          report.verdict !== "passed" && (
            <Button variant="ghost" size="sm" icon={FolderOpen} onClick={() => open.folder("skseLogs")} className="shrink-0 self-center">
              {t("test.open.logs")}
            </Button>
          )
        )}
      </div>

      <dl className="mt-4 grid grid-cols-2 gap-x-6 gap-y-4 sm:grid-cols-4">
        {facts.map((fact) => (
          <div key={fact.key} className="min-w-0">
            <dt className="text-[11px] font-semibold tracking-[0.12em] text-snow-400 uppercase">{t(`world.facts.${fact.key}`)}</dt>
            <dd className={clsx("mt-1 text-[15px] font-semibold tabular-nums", fact.bad ? "text-ember-300" : "text-snow-50")}>{fact.value}</dd>
            {fact.sub && <dd className="mt-0.5 text-[12px] text-snow-400">{fact.sub}</dd>}
          </div>
        ))}
      </dl>

      {/* Sixteen "not run" rows say nothing the verdict does not. */}
      {report.tests.some((stop) => stop.outcome !== "notRun") && <Tour report={report} />}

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

      {report.disabledMods.length > 0 && (
        <p className="mt-4 flex items-start gap-2 text-[12px] leading-relaxed text-snow-400">
          <Info className="mt-[3px] size-3.5 shrink-0" strokeWidth={2} />
          <span>{t("world.turnedOff", { mods: report.disabledMods.join(", ") })}</span>
        </p>
      )}

      <p className="mt-4 text-[12px] text-snow-400">{t("test.when", { date, time: duration(report.totalSecs, t) })}</p>
    </motion.div>
  );
}

/** Opens one of the run's screenshots, or their folder. */
function useOpenShot() {
  const backend = useStore((s) => s.backend);
  const toast = useStore((s) => s.toast);
  return (file?: string) => void backend?.openWorldShots(true, file).catch((e: unknown) => toast("error", String(e)));
}

/** Every stop, places then NPCs, with how it went; its screenshot opens from its row. */
function Tour({ report }: { report: WorldReport }) {
  const t = useT();
  const openShot = useOpenShot();
  const places = report.tests.filter((s) => s.suite === "locations");
  const npcs = report.tests.filter((s) => s.suite === "npcs");
  const ran = !report.noScreen && report.tests.some((s) => s.outcome === "passed");

  return (
    <div className="mt-5 border-t border-white/[0.06] pt-4">
      <div className="flex flex-wrap items-center justify-between gap-x-4 gap-y-1">
        <SectionLabel>{t("world.tour")}</SectionLabel>
        {report.screenshots.length > 0 && (
          <LinkButton className="text-[12.5px]" trailingIcon={Images} onClick={() => openShot()}>
            {t("world.openShots")}
          </LinkButton>
        )}
      </div>
      {/* Without a screen the NPC stops are left out: the places take the whole row. */}
      <div className={clsx("mt-3 grid gap-x-6 gap-y-4", npcs.length > 0 && "lg:grid-cols-[2fr_1fr]")}>
        <StopGroup title={t("world.places")} icon={MapPin} stops={places} columns onShot={openShot} />
        {npcs.length > 0 && <StopGroup title={t("world.npcs")} icon={UserRound} stops={npcs} onShot={openShot} />}
      </div>
      {ran && report.screenshots.length === 0 && (
        <p className="mt-3 flex items-start gap-2 text-[12px] leading-relaxed text-gold-200/90">
          <Camera className="mt-[3px] size-3.5 shrink-0" strokeWidth={2} />
          <span>{t("world.noShots")}</span>
        </p>
      )}
    </div>
  );
}

function StopGroup({
  title,
  icon: Icon,
  stops,
  columns = false,
  onShot,
}: {
  title: string;
  icon: LucideIcon;
  stops: WorldTest[];
  columns?: boolean;
  onShot: (file: string) => void;
}) {
  const t = useT();
  return (
    <div className="min-w-0">
      <div className="flex items-center gap-1.5 text-[11px] font-semibold tracking-[0.12em] text-snow-400 uppercase">
        <Icon className="size-3.5" strokeWidth={2} />
        {title}
      </div>
      <ul className={clsx("mt-2 grid gap-1.5", columns && "sm:grid-cols-2")}>
        {stops.map((stop) => {
          const look = STOP[stop.outcome];
          const StopIcon = look.icon;
          return (
            <li
              key={stop.name}
              className={clsx(
                "flex min-w-0 items-center gap-2.5 rounded-lg border px-3 py-1.5",
                stop.outcome === "passed" || stop.outcome === "notRun"
                  ? "border-white/[0.05] bg-black/15"
                  : "border-ember-400/25 bg-ember-400/[0.06]",
              )}
            >
              <StopIcon className={clsx("size-3.5 shrink-0", look.tone)} strokeWidth={2.2} aria-hidden />
              <span className={clsx("min-w-0 flex-1 truncate text-[12.5px]", stop.outcome === "notRun" ? "text-snow-400" : "text-snow-100")} title={stop.label}>
                {stop.label}
              </span>
              <span className={clsx("shrink-0 text-[11.5px] tabular-nums", stop.outcome === "passed" ? "text-snow-400" : look.tone)}>
                {stop.outcome === "passed" && stop.secs !== null ? duration(stop.secs, t) : t(`world.outcome.${stop.outcome}`)}
              </span>
              {stop.screenshot && (
                <button
                  type="button"
                  onClick={() => onShot(stop.screenshot!)}
                  aria-label={t("world.openShot", { label: stop.label })}
                  title={t("world.shot")}
                  className="-mr-1 grid size-6 shrink-0 place-items-center rounded-md text-frost-200/80 outline-none transition-colors hover:bg-white/[0.06] hover:text-frost-200 focus-visible:ring-2 focus-visible:ring-frost-400/60"
                >
                  <Camera className="size-3.5" strokeWidth={2.2} />
                </button>
              )}
            </li>
          );
        })}
      </ul>
    </div>
  );
}
