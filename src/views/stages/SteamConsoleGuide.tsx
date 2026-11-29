import clsx from "clsx";
import { CircleAlert, CircleCheck, CircleDashed, LoaderCircle, SquareTerminal } from "lucide-react";
import { useEffect, useState } from "react";
import { ProgressBar } from "@/components/ProgressBar";
import { Badge, Button, CopyButton, StageBlock } from "@/components/ui";
import { formatBytes } from "@/lib/format";
import { useT } from "@/lib/i18n";
import { useStore } from "@/lib/store";
import type { ConsoleDepot, ConsoleDepotState, ConsoleStatus } from "@/lib/types";

const DEPOT_LABELS: Record<number, string> = {
  489831: "depots.depotData",
  489832: "depots.depotCore",
  489833: "depots.depotExe",
};
const STATES = {
  waiting: { icon: CircleDashed, tone: "muted", color: "text-snow-400", label: "depots.stateWaiting" },
  downloading: { icon: LoaderCircle, tone: "teal", color: "text-aurora-green", label: "depots.stateDownloading" },
  ready: { icon: CircleCheck, tone: "moss", color: "text-moss-300", label: "depots.stateReady" },
  moved: { icon: CircleCheck, tone: "moss", color: "text-moss-300", label: "depots.stateMoved" },
  failed: { icon: CircleAlert, tone: "ember", color: "text-ember-300", label: "depots.stateFailed" },
} as const;

/** Why the step failed, as far as the depots tell: a depot Steam refused, moving the
 *  downloaded files into the Stock Game, the version check after all three were moved,
 *  or something else. */
export type ConsoleFailure = "depot" | "move" | "verify" | "other";

export function SteamConsoleGuide({ failed, onFailure }: { failed: boolean; onFailure?: (failure: ConsoleFailure | null) => void }) {
  const t = useT();
  const backend = useStore((s) => s.backend);
  const phase = useStore((s) => s.progress.downgrade?.progressPhase);
  const stockVersion = useStore((s) => s.status?.stockGame?.version ?? null);
  const stepMessage = useStore((s) => s.status?.steps.find((step) => step.id === "downgrade")?.message ?? null);
  const toast = useStore((s) => s.toast);
  const [status, setStatus] = useState<ConsoleStatus | null>(null);
  const applying = !failed && (phase === "console-applying" || phase === "console-complete");

  useEffect(() => {
    if (!backend) return;
    let alive = true;
    let polling = false;
    const tick = async () => {
      if (polling) return;
      polling = true;
      try {
        const next = await backend.steamConsoleStatus();
        if (alive) setStatus(next);
      } catch {
        // Keep the last Steam status during transient read errors.
      } finally {
        polling = false;
      }
    };
    void tick();
    const timer = window.setInterval(() => void tick(), 1_200);
    return () => {
      alive = false;
      window.clearInterval(timer);
    };
  }, [backend]);

  async function openConsole() {
    try {
      await backend?.openSteam("console");
    } catch {
      toast("error", t("depots.consoleOpenFailed"));
    }
  }

  const depots = status?.depots ?? [];
  const steamFound = status?.steamFound !== false;
  // While a run waits, a depot moved by an earlier run needs its command again.
  const shown = (depot: ConsoleDepot): ConsoleDepotState =>
    applying ? "ready" : depot.state === "moved" && !failed ? "waiting" : depot.state;
  const ready = depots.filter((depot) => ["ready", "moved"].includes(shown(depot))).length;
  const failure: ConsoleFailure | null = !failed || !steamFound || depots.length === 0 ? null
    : depots.some((depot) => depot.state === "failed") ? "depot"
    : depots.every((depot) => depot.state === "moved") ? "verify"
    : depots.every((depot) => depot.state === "moved" || depot.state === "ready") ? "move"
    : "other";
  const someMoved = depots.some((depot) => depot.state === "moved");
  // After a failed version check the downloads are over: only the result matters.
  const instructions = failure !== "verify";
  useEffect(() => onFailure?.(failure), [failure, onFailure]);

  return (
    <StageBlock className="space-y-3 p-4" glow={failed ? null : "teal"}>
      {failure && (
        <div role="alert" className="flex gap-3 rounded-xl border border-ember-400/25 bg-ember-500/[0.08] px-3.5 py-3">
          <CircleAlert className="mt-0.5 size-4.5 shrink-0 text-ember-300" aria-hidden />
          <div className="min-w-0 space-y-1">
            <p className="text-[14px] font-semibold text-ember-200">{t(`depots.failure.${failure}Title`)}</p>
            <p className="text-[13px] text-snow-200">
              {t(`depots.failure.${failure}Body`, { found: stockVersion ?? "?" })}
              {failure === "move" && someMoved && ` ${t("depots.failure.moveRepaste")}`}
            </p>
            {(failure === "move" || failure === "other") && stepMessage && (
              <p className="font-mono text-[11.5px] break-words text-snow-400 [overflow-wrap:anywhere]">
                {t("depots.failure.details", { message: stepMessage })}
              </p>
            )}
          </div>
        </div>
      )}
      {instructions && <div className="flex flex-wrap items-center justify-between gap-2.5">
        <h2 className="text-[16px] font-semibold text-snow-50">{t("depots.consoleStep1")}</h2>
        <Button size="sm" variant="frost" icon={SquareTerminal} disabled={!steamFound || applying} onClick={() => void openConsole()}>
          {t("depots.consoleOpen")}
        </Button>
      </div>}
      <div className="flex flex-wrap items-baseline justify-between gap-1">
        <h2 className="text-[15px] font-semibold text-snow-50">{t(instructions ? "depots.consoleStep2" : "depots.consoleDownloads")}</h2>
        {depots.length > 0 && <span role="status" className="text-[12px] text-snow-300">{t("depots.consoleCount", { ready, total: depots.length })}</span>}
      </div>
      {instructions && <p className="text-[13px] text-snow-300">{t("depots.consolePaste")}</p>}
      {depots.length > 0 ? (
        <ul className="grid gap-2">
          {depots.map((depot) => (
            <DepotRow key={depot.depotId} depot={depot} state={shown(depot)} showBytes={!applying} />
          ))}
        </ul>
      ) : <p role="status" className="text-[13px] text-frost-100">{t("depots.consoleReading")}</p>}
      {!steamFound && <p role="alert" className="text-[13px] text-ember-200">{t("depots.consoleNoSteam")}</p>}
      {instructions && <div className="border-t border-white/10 pt-2.5">
        <h2 className="text-[15px] font-semibold text-snow-50">{t("depots.consoleStep3")}</h2>
        <p role="status" className="mt-1 text-[13px] text-snow-300">
          {t(applying ? `depots.phase.${phase}` : "depots.consoleNext")}
        </p>
      </div>}
    </StageBlock>
  );
}

function DepotRow({ depot, state, showBytes }: { depot: ConsoleDepot; state: ConsoleDepotState; showBytes: boolean }) {
  const t = useT();
  const { icon: Icon, tone, color, label } = STATES[state];
  const downloading = state === "downloading";
  const fraction = downloading && depot.totalBytes ? depot.bytes / depot.totalBytes : null;
  const title = t(DEPOT_LABELS[depot.depotId] ?? "depots.depotNumber", { id: depot.depotId });
  return (
    <li className="rounded-xl border border-white/10 bg-black/25 px-3 py-2">
      <div className="flex items-center gap-3">
        <Icon className={clsx("size-4.5 shrink-0", color, downloading && "animate-spin")} />
        <div className="min-w-0 flex-1">
          <div className="flex flex-wrap items-center gap-x-2.5 gap-y-1">
            <span className="text-[13.5px] font-medium text-snow-100">{title}</span>
            <Badge tone={tone}>{t(label)}</Badge>
            {showBytes && (downloading || state === "ready") && depot.bytes > 0 && (
              <span className="font-mono text-[11px] text-snow-300">
                {formatBytes(depot.bytes)}
                {depot.totalBytes && downloading ? ` / ${formatBytes(depot.totalBytes)}` : ""}
              </span>
            )}
          </div>
          <code className="mt-1 block font-mono text-[11.5px] break-all text-frost-200 select-all">{depot.command}</code>
        </div>
        <CopyButton text={depot.command} accessibleLabel={t("depots.copyCommand", { id: depot.depotId })} />
      </div>
      {downloading && <ProgressBar fraction={fraction} label={title} active tone="teal" size="sm" className="mt-2" />}
    </li>
  );
}
