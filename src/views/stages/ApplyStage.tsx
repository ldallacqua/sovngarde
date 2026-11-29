import { Archive, BadgeCheck, CircleStop, Fingerprint, FolderOpen, RotateCcw, ScanSearch, ShieldAlert, ShieldCheck } from "lucide-react";
import { AnimatePresence, motion } from "motion/react";
import { useState } from "react";
import { AnimatedNumber, Button, Point, StageBlock } from "@/components/ui";
import { useT } from "@/lib/i18n";
import { consoleDowngradeState } from "@/lib/journey";
import { EASE_OUT_EXPO, listStagger } from "@/lib/motion";
import { useStore } from "@/lib/store";
import type { VerifyReport } from "@/lib/types";
import { StageShell, useStage } from "./StageShell";
import { SteamConsoleGuide, type ConsoleFailure } from "./SteamConsoleGuide";

export function ApplyStage() {
  const t = useT();
  const { status, state, live } = useStage("apply");
  const backend = useStore((s) => s.backend);
  const toast = useStore((s) => s.toast);
  const goToStage = useStore((s) => s.goToStage);
  const run = useStore((s) => s.run);
  const running = useStore((s) => s.running);
  const cancel = useStore((s) => s.cancel);
  const [verifying, setVerifying] = useState(false);
  const [report, setReport] = useState<VerifyReport | null>(null);
  const [consoleFailure, setConsoleFailure] = useState<ConsoleFailure | null>(null);
  const done = state === "done";

  const verify = async () => {
    if (!backend) return;
    setVerifying(true);
    setReport(null);
    try {
      setReport(await backend.verifyStock());
    } catch (e) {
      toast("error", e instanceof Error ? e.message : String(e));
    } finally {
      setVerifying(false);
    }
  };

  const consoleState = consoleDowngradeState(status, live);
  if (consoleState) {
    const failed = consoleState === "failed";
    return (
      <StageShell
        id="apply"
        hideControls
        hideLive
        lead={t("depots.consoleLead")}
        actions={failed ? (
          // After a failed version check, another method is the way forward, not the console again.
          consoleFailure === "verify" ? (
            <>
              <Button variant="primary" onClick={() => goToStage("depots")}>{t("depots.changeMethod")}</Button>
              <Button variant="secondary" icon={RotateCcw} disabled={running} onClick={() => void run(["downgrade"])}>{t("common.retry")}</Button>
            </>
          ) : (
            <>
              <Button variant="primary" icon={RotateCcw} disabled={running} onClick={() => void run(["downgrade"])}>{t("common.retry")}</Button>
              <Button variant="secondary" onClick={() => goToStage("depots")}>{t("depots.changeMethod")}</Button>
            </>
          )
        ) : (
          <Button variant="danger" icon={CircleStop} onClick={() => void cancel()}>{t("common.cancel")}</Button>
        )}
      >
        <SteamConsoleGuide failed={failed} onFailure={setConsoleFailure} />
      </StageShell>
    );
  }

  return (
    <StageShell
      id="apply"
      runLabel={t("apply.run")}
      canRun={status.stockGame?.isTargetVersion === true}
      extraActions={
        status.stockManifestFiles !== null && (
          <Button variant="ghost" size="lg" icon={ScanSearch} loading={verifying} onClick={() => void verify()}>
            {t("apply.verify")}
          </Button>
        )
      }
    >
      {status.stockGame?.isTargetVersion !== true && (
        <p className="text-[13.5px] text-frost-100">{t("apply.needsDepots")}</p>
      )}
      <StageBlock className="p-6">
        <motion.ul className="flex flex-col gap-3.5" variants={listStagger}>
          <Point icon={BadgeCheck} done={done}>
            {t("apply.point1")}
          </Point>
          <Point icon={Archive} done={done}>
            {t("apply.point2")}
          </Point>
          <Point icon={Fingerprint} done={done}>
            {t("apply.point3")}
          </Point>
        </motion.ul>
      </StageBlock>

      {status.stockManifestFiles !== null && (
        <StageBlock className="grid grid-cols-2 divide-x divide-white/[0.06] p-0">
          <div className="flex items-center gap-4 p-5">
            <div className="grid size-11 place-items-center rounded-xl border border-gold-400/30 bg-gold-400/10 text-gold-200">
              <Fingerprint className="size-5" />
            </div>
            <div>
              <div className="font-display text-[24px] font-semibold text-snow-50">
                <AnimatedNumber value={status.stockManifestFiles} />
              </div>
              <div className="text-[12px] text-snow-400">{t("apply.sealed", { n: "" }).trim()}</div>
            </div>
          </div>
          <div className="flex items-center gap-4 p-5">
            <div className="grid size-11 place-items-center rounded-xl border border-aurora-violet/30 bg-aurora-violet/10 text-violet-200">
              <Archive className="size-5" />
            </div>
            <div className="flex-1">
              <div className="font-display text-[24px] font-semibold text-snow-50">
                <AnimatedNumber value={status.quarantined.length} />
              </div>
              <div className="text-[12px] text-snow-400">{t("apply.quarantined", { n: "" }).trim()}</div>
            </div>
            {status.quarantined.length > 0 && (
              <Button size="sm" variant="ghost" icon={FolderOpen} onClick={() => void backend?.openFolder("quarantine")}>
                {t("common.open")}
              </Button>
            )}
          </div>
        </StageBlock>
      )}

      <AnimatePresence>
        {report && (
          <motion.div
            key="report"
            initial={{ opacity: 0, y: 10, scale: 0.98 }}
            animate={{ opacity: 1, y: 0, scale: 1 }}
            exit={{ opacity: 0 }}
            transition={{ duration: 0.45, ease: EASE_OUT_EXPO }}
            className={
              report.ok
                ? "flex items-center gap-3 rounded-2xl border border-moss-400/25 bg-moss-400/[0.07] px-5 py-4 text-moss-300"
                : "flex items-center gap-3 rounded-2xl border border-ember-400/25 bg-ember-500/[0.08] px-5 py-4 text-ember-300"
            }
          >
            {report.ok ? <ShieldCheck className="size-5" /> : <ShieldAlert className="size-5" />}
            <span className="text-[13.5px]">
              {report.ok
                ? t("apply.verifyOk", { n: report.checked })
                : t("apply.verifyBad", { missing: report.missing.length, modified: report.modified.length })}
            </span>
          </motion.div>
        )}
      </AnimatePresence>
    </StageShell>
  );
}
