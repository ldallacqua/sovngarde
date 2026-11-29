import { ArrowRight, CircleCheck, CloudDownload, Download, ExternalLink, FolderOpen, Info, RefreshCw, Store } from "lucide-react";
import { AnimatePresence, motion } from "motion/react";
import { useEffect, useState } from "react";
import { Badge, Button, Stat, StageBlock } from "@/components/ui";
import { ProgressBar } from "@/components/ProgressBar";
import { formatBytes } from "@/lib/format";
import { useT } from "@/lib/i18n";
import { EASE_OUT_EXPO } from "@/lib/motion";
import { useStore } from "@/lib/store";
import { StageShell, useStage } from "./StageShell";

export function SkyrimStage() {
  const t = useT();
  const { status } = useStage("skyrim");
  const backend = useStore((s) => s.backend);
  const refresh = useStore((s) => s.refresh);
  const saveSettings = useStore((s) => s.saveSettings);
  const goToStage = useStore((s) => s.goToStage);
  const [checking, setChecking] = useState(false);

  const game = status.sourceGame;
  const installing = !game && status.steamApp !== null && !status.steamAppFullyInstalled;
  const state = game ? "found" : installing ? "installing" : !status.steamInstalled ? "no-steam" : "missing";

  // Notice the game as soon as Steam finishes installing it.
  useEffect(() => {
    if (state === "found") return;
    const timer = setInterval(() => void refresh(), 4000);
    return () => clearInterval(timer);
  }, [state, refresh]);

  const check = async () => {
    setChecking(true);
    await refresh();
    setTimeout(() => setChecking(false), 500);
  };

  const pickFolder = async () => {
    const picked = await backend?.pickFolder(t("skyrim.manualTitle"));
    if (picked) await saveSettings({ gamePathOverride: picked });
  };

  return (
    <StageShell id="skyrim" hideControls>
      <AnimatePresence mode="wait">
        <motion.div
          key={state}
          initial={{ opacity: 0, y: 12, filter: "blur(6px)" }}
          animate={{ opacity: 1, y: 0, filter: "blur(0px)" }}
          exit={{ opacity: 0, y: -8, filter: "blur(4px)" }}
          transition={{ duration: 0.5, ease: EASE_OUT_EXPO }}
          className="flex flex-col gap-5"
        >
          {game ? (
            <StageBlock glow="gold" className="overflow-hidden p-6">
              <div className="pointer-events-none absolute -top-24 -right-16 size-64 rounded-full bg-gold-400/10 blur-3xl" />
              <div className="flex items-center gap-3">
                <motion.span initial={{ scale: 0 }} animate={{ scale: 1 }} transition={{ type: "spring", stiffness: 400, damping: 14 }}>
                  <CircleCheck className="size-6 text-gold-300" />
                </motion.span>
                <h3 className="font-display text-[20px] font-semibold text-snow-50">{t("skyrim.found")}</h3>
                <Badge tone={game.edition === "anniversary-edition" ? "violet" : "frost"} className="ml-auto">
                  {t(`skyrim.editions.${game.edition}`)}
                </Badge>
              </div>
              <div className="mt-6 grid grid-cols-[auto_auto_auto_1fr] gap-x-10 gap-y-4">
                <Stat label={t("skyrim.version")} value={<span className="font-mono">{game.version ?? "—"}</span>} />
                <Stat label={t("skyrim.edition")} value={t(`skyrim.editions.${game.edition}`)} />
                <Stat label={t("skyrim.size")} value={formatBytes(game.sizeBytes)} />
                <Stat label={t("skyrim.location")} value={game.path} mono />
              </div>
              {game.isTargetVersion && (
                <div className="mt-5 flex items-center gap-2 rounded-xl border border-frost-400/20 bg-frost-400/[0.06] px-3.5 py-2.5 text-[13px] text-frost-100">
                  <Info className="size-4 shrink-0 text-frost-300" />
                  {t("skyrim.alreadyTarget")}
                </div>
              )}
            </StageBlock>
          ) : (
            <StageBlock glow={state === "installing" ? "teal" : null} className="p-6">
              <div className="flex items-start gap-4">
                <motion.div
                  className="grid size-12 shrink-0 place-items-center rounded-2xl border border-white/10 bg-white/[0.04] text-frost-200"
                  animate={state === "installing" ? { y: [0, 4, 0] } : { rotate: [0, -4, 4, 0] }}
                  transition={{ duration: state === "installing" ? 1.6 : 4, repeat: Infinity, ease: "easeInOut" }}
                >
                  {state === "installing" ? <CloudDownload className="size-6" /> : <Download className="size-6" />}
                </motion.div>
                <div className="flex-1">
                  <h3 className="font-display text-[19px] font-semibold text-snow-50">
                    {state === "installing" ? t("skyrim.downloading") : state === "no-steam" ? t("skyrim.noSteam") : t("skyrim.missing")}
                  </h3>
                  <p className="mt-1.5 text-[13.5px] leading-relaxed text-snow-300">
                    {state === "installing"
                      ? t("skyrim.downloadingBody")
                      : state === "no-steam"
                        ? t("skyrim.noSteamBody")
                        : t("skyrim.missingBody")}
                  </p>
                  {state === "installing" && <ProgressBar className="mt-4" fraction={null} active tone="teal" />}
                  {status.sourceError && state !== "installing" && (
                    <p className="mt-3 font-mono text-[11.5px] text-snow-400">{status.sourceError}</p>
                  )}
                </div>
              </div>
              <div className="mt-6 flex flex-wrap gap-2.5">
                {state === "no-steam" ? (
                  <Button variant="frost" icon={ExternalLink} onClick={() => void backend?.openSteam("download-steam")}>
                    {t("skyrim.getSteam")}
                  </Button>
                ) : state === "missing" ? (
                  <>
                    <Button variant="frost" icon={Download} onClick={() => void backend?.openSteam("install")}>
                      {t("skyrim.install")}
                    </Button>
                    <Button variant="secondary" icon={Store} onClick={() => void backend?.openSteam("store")}>
                      {t("skyrim.store")}
                    </Button>
                  </>
                ) : null}
              </div>
            </StageBlock>
          )}
        </motion.div>
      </AnimatePresence>

      <motion.div className="flex flex-wrap items-center gap-3" variants={{ enter: { opacity: 0 }, center: { opacity: 1 } }}>
        {game && (
          <Button variant="primary" size="lg" trailingIcon={ArrowRight} onClick={() => goToStage("dlc", false)}>
            {t("common.next")}
          </Button>
        )}
        <Button variant="secondary" size="lg" icon={RefreshCw} loading={checking} onClick={() => void check()}>
          {t("skyrim.check")}
        </Button>
        <Button variant="ghost" size="lg" icon={FolderOpen} onClick={() => void pickFolder()}>
          {t("skyrim.manual")}
        </Button>
      </motion.div>
    </StageShell>
  );
}
