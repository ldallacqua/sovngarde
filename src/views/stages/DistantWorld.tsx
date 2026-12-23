import clsx from "clsx";
import { Circle, CircleCheck, CircleStop, ExternalLink, LoaderCircle, Mountain, MountainSnow, RefreshCw, ScrollText, TriangleAlert } from "lucide-react";
import { useEffect, useMemo, useState } from "react";
import { StepLog } from "@/components/StepLog";
import { Badge, Button, StageBlock, Switch } from "@/components/ui";
import { formatBytes } from "@/lib/format";
import { useT } from "@/lib/i18n";
import { useStore } from "@/lib/store";
import type { DistantStep, DistantStepView, DistantWorldView } from "@/lib/types";
import { useElapsed } from "./ModlistStage";
import { duration } from "./StartupTest";

const CLEAN_SAVE_URL = "https://dyndolod.info/Help/Clean-Save";
const CONFIRM_ID = "distant-world-confirm";
const POLL_MS = 2_000;

type Mode = "running" | "failed" | "runtime" | "missing" | "stale" | "current";
/** What a row shows: PGPatcher, which runs between the ground and TexGen, isn't a step of its own. */
type RowState = "done" | "working" | "stopped" | "old" | "waiting";

/**
 * The distant world (`lod::world`, decision 0004): made after setup, on the player's PC, in four steps. It never holds
 * Play back, so the card invites (frost) or warns (amber); ember is only for a run that stopped.
 */
export function DistantWorldCard({ view, disabled }: { view: DistantWorldView; disabled: boolean }) {
  const t = useT();
  const language = useStore((s) => s.language);
  const backend = useStore((s) => s.backend);
  const run = useStore((s) => s.run);
  const cancel = useStore((s) => s.cancel);
  const refresh = useStore((s) => s.refresh);
  const running = useStore((s) => s.running && s.runningStep === "distant-world");
  const failedNow = useStore((s) => s.liveStatus["distant-world"] ?? s.status?.steps.find((v) => v.id === "distant-world")?.status) === "failed";
  const failedMessage = useStore((s) => s.status?.steps.find((v) => v.id === "distant-world")?.message);
  const progress = useStore((s) => s.progress["distant-world"]);
  const log = useStore((s) => s.log);
  const entries = useMemo(() => log.filter((e) => e.step === "distant-world"), [log]);
  const [logOpen, setLogOpen] = useState(false);
  const [accepted, setAccepted] = useState(false);
  const [rechecking, setRechecking] = useState(false);
  const [stopping, setStopping] = useState(false);

  // The step under way and its count come with the status.
  useEffect(() => {
    if (!running) {
      setStopping(false);
      return;
    }
    const timer = window.setInterval(() => void refresh(true), POLL_MS);
    return () => window.clearInterval(timer);
  }, [running, refresh]);

  const live = view.live && !view.live.failed ? view.live : null;
  const stopped = !running && view.live?.failed ? view.live : null;
  const mode: Mode = running ? "running"
    : view.current ? "current"
      : !view.dotnet.ok ? "runtime"
        : stopped || failedNow ? "failed"
          : view.missing ? "missing" : "stale";
  const elapsed = useElapsed(running ? live?.started : undefined);
  const patching = running && progress?.progressPhase === "pgpatcher";
  const number = (n: number) => n.toLocaleString(language);
  const needsYes = view.changesSaves && (mode === "stale" || mode === "failed");

  const rowState = (s: DistantStepView): RowState => {
    if (running && !patching && live?.step === s.step) return "working";
    if (stopped?.step === s.step) return "stopped";
    if (s.state === "current") return "done";
    return s.state === "stale" ? "old" : "waiting";
  };
  const totals = view.steps.reduce((sum, s) => ({ seconds: sum.seconds + (s.last?.seconds ?? 0), bytes: sum.bytes + (s.last?.bytes ?? 0) }), { seconds: 0, bytes: 0 });
  const recheck = async () => {
    setRechecking(true);
    try {
      await refresh();
    } finally {
      setRechecking(false);
    }
  };

  const tone = mode === "failed" ? "ember" : mode === "stale" || mode === "runtime" ? "gold" : mode === "running" ? "teal" : mode === "missing" ? "frost" : null;
  const reason = stopped?.failed ?? (mode === "failed" ? failedMessage : null);

  return (
    <StageBlock glow={tone} className="px-5 py-4" data-review="ready-distant-world">
      <div className="flex flex-wrap items-center gap-4">
        <div
          className={clsx(
            "grid size-11 shrink-0 place-items-center rounded-xl",
            mode === "current" ? "bg-moss-400/10 text-moss-300"
              : mode === "running" ? "bg-aurora-teal/10 text-aurora-teal"
                : mode === "failed" ? "bg-ember-500/12 text-ember-300"
                  : mode === "missing" ? "bg-frost-400/10 text-frost-200"
                    : "bg-amber-400/10 text-amber-200",
          )}
        >
          {mode === "failed" || mode === "stale" || mode === "runtime" ? <TriangleAlert className="size-5" />
            : mode === "running" ? <MountainSnow className="size-5" />
              : <Mountain className="size-5" />}
        </div>
        <div className="min-w-[240px] flex-1">
          <div className="text-[14px] font-medium text-snow-50">{t(`ready.distant.${mode}Title`)}</div>
          <p className="mt-0.5 text-[12.5px] leading-relaxed text-snow-400">
            {t(`ready.distant.${mode}Body`, {
              min: view.dotnet.minimum,
              time: duration(totals.seconds, t),
              size: formatBytes(totals.bytes),
            })}
          </p>
          {(mode === "missing" || mode === "stale") && view.downloadSize > 0 && (
            <p className="mt-1 text-[12.5px] text-frost-200">{t("ready.distant.download", { size: formatBytes(view.downloadSize) })}</p>
          )}
        </div>
        {mode === "running" ? (
          <Button
            variant="danger"
            icon={CircleStop}
            loading={stopping}
            onClick={() => {
              setStopping(true);
              void cancel();
            }}
            className="shrink-0"
          >
            {t(stopping ? "ready.distant.stopping" : "common.cancel")}
          </Button>
        ) : mode === "runtime" ? (
          <div className="flex shrink-0 flex-wrap gap-2">
            <Button variant="secondary" trailingIcon={ExternalLink} onClick={() => void backend?.openLink(view.dotnet.downloadUrl)}>
              {t("modlist.vcDownload")}
            </Button>
            <Button variant="ghost" icon={RefreshCw} loading={rechecking} onClick={() => void recheck()}>
              {t(rechecking ? "modlist.vcRechecking" : "modlist.vcRecheck")}
            </Button>
          </div>
        ) : mode !== "current" ? (
          <Button
            variant="secondary"
            icon={mode === "missing" ? Mountain : RefreshCw}
            disabled={disabled || (needsYes && !accepted)}
            aria-describedby={needsYes && !accepted ? CONFIRM_ID : undefined}
            onClick={() => void run(["distant-world"], { changeSaves: needsYes && accepted })}
            className="shrink-0"
          >
            {t(mode === "missing" ? "ready.distant.make" : mode === "failed" ? "ready.distant.resume" : "ready.distant.again")}
          </Button>
        ) : null}
      </div>

      {needsYes && (
        <div className="mt-4 flex flex-wrap items-center gap-x-4 gap-y-2 border-t border-white/[0.06] pt-4">
          <label className="flex min-w-[240px] flex-1 cursor-pointer items-center gap-3">
            <Switch checked={accepted} onChange={setAccepted} label={t("ready.distant.confirm")} />
            <span id={CONFIRM_ID} className="text-[13px] leading-relaxed text-snow-100">{t("ready.distant.confirm")}</span>
          </label>
          <Button variant="ghost" size="sm" trailingIcon={ExternalLink} onClick={() => void backend?.openLink(CLEAN_SAVE_URL)}>
            {t("ready.distant.cleanSave")}
          </Button>
        </div>
      )}

      {mode !== "runtime" && mode !== "missing" && (
        <ul className="mt-4 flex flex-col gap-1 border-t border-white/[0.06] pt-3">
          {view.steps.map((s) => (
            <StepRow
              key={s.step}
              step={s}
              state={rowState(s)}
              detail={running && !patching && live?.step === s.step ? live : null}
              number={number}
            />
          ))}
        </ul>
      )}

      {mode === "running" && (
        <div className="mt-3 flex flex-wrap items-center gap-x-4 gap-y-1 text-[12.5px]">
          {(patching || !live) && (
            <span className="font-mono text-aurora-teal" aria-live="polite">
              {t(patching ? "ready.distant.patching" : "ready.distant.preparing")}
            </span>
          )}
          <span className="text-snow-300">{t("ready.distant.handsOff")}</span>
          {elapsed !== null && <span className="ml-auto font-mono text-snow-300 tabular-nums">{t("ready.distant.stepSoFar", { time: duration(elapsed, t) })}</span>}
        </div>
      )}
      {reason && (
        <p className="selectable mt-3 rounded-xl border border-ember-400/20 bg-ember-500/[0.06] px-3 py-2 font-mono text-[11.5px] leading-relaxed break-words text-ember-300">
          {reason}
        </p>
      )}
      {(mode === "running" || mode === "failed") && entries.length > 0 && (
        <div className="mt-2">
          <Button variant="ghost" size="sm" icon={ScrollText} aria-expanded={logOpen} onClick={() => setLogOpen(!logOpen)}>
            {t(logOpen ? "ready.distant.hideLog" : "ready.distant.showLog")}
          </Button>
          {logOpen && (
            <div className="mt-2">
              <StepLog entries={entries} emptyText="" />
            </div>
          )}
        </div>
      )}
    </StageBlock>
  );
}

function StepRow({ step, state, detail, number }: {
  step: DistantStepView;
  state: RowState;
  detail: DistantWorldView["live"];
  number: (n: number) => string;
}) {
  const t = useT();
  const name = (id: DistantStep) => t(`ready.distant.steps.${id}`);
  return (
    <li className="flex flex-wrap items-center gap-x-3 gap-y-1 rounded-lg px-1 py-1 text-[13px]">
      <span
        aria-hidden="true"
        className={clsx(
          state === "done" ? "text-moss-300" : state === "working" ? "text-aurora-teal" : state === "stopped" ? "text-ember-300" : state === "old" ? "text-amber-200" : "text-snow-400",
        )}
      >
        {state === "done" ? <CircleCheck className="size-4" />
          : state === "working" ? <LoaderCircle className="size-4 animate-spin" />
            : state === "stopped" ? <TriangleAlert className="size-4" />
              : state === "old" ? <RefreshCw className="size-4" />
                : <Circle className="size-4" />}
      </span>
      <span className={state === "waiting" ? "text-snow-300" : "text-snow-50"}>{name(step.step)}</span>
      <span className="font-mono text-[11px] text-snow-400">{step.program}</span>
      {detail?.count ? (
        <span className="ml-auto flex items-center gap-3 font-mono text-[11.5px] text-snow-300 tabular-nums" aria-live="polite">
          {detail.world && <span className="max-w-[220px] truncate text-aurora-teal">{detail.world}</span>}
          {t("ready.distant.worlds", { done: number(detail.count[0]), total: number(detail.count[1]) })}
        </span>
      ) : state === "done" && step.last ? (
        <span className="ml-auto font-mono text-[11.5px] text-snow-400">{formatBytes(step.last.bytes)} · {duration(step.last.seconds, t)}</span>
      ) : (
        <Badge className="ml-auto" tone={state === "working" ? "teal" : state === "stopped" ? "ember" : state === "old" ? "amber" : "muted"} pulse={state === "working"}>
          {t(`ready.distant.state.${state}`)}
        </Badge>
      )}
    </li>
  );
}
