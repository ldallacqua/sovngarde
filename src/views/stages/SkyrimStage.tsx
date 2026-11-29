import { ArrowRight, CircleCheck, CloudDownload, Download, ExternalLink, FolderOpen, Info, Store } from "lucide-react";
import { useEffect, useRef, useState } from "react";
import { Badge, Button, Stat, StageBlock } from "@/components/ui";
import { ProgressBar } from "@/components/ProgressBar";
import { formatBytes, percent } from "@/lib/format";
import { useT } from "@/lib/i18n";
import { isSkyrimInstalling } from "@/lib/journey";
import { useStore } from "@/lib/store";
import { useInstallPolling } from "@/lib/useInstallPolling";
import { StageShell, useStage } from "./StageShell";
import type { SteamApp } from "@/lib/types";

function useDownloadRate(app: SteamApp | null) {
  const [rate, setRate] = useState<number | null>(null);
  const last = useRef<{ bytes: number; total: number; time: number } | null>(null);
  useEffect(() => {
    if (app?.bytesDownloaded == null || app.bytesToDownload == null) {
      last.current = null;
      setRate(null);
      return;
    }
    const next = { bytes: app.bytesDownloaded, total: app.bytesToDownload, time: performance.now() };
    const previous = last.current;
    last.current = next;
    const elapsed = previous ? (next.time - previous.time) / 1_000 : 0;
    setRate(previous && next.total === previous.total && next.bytes > previous.bytes && elapsed >= 0.5 && elapsed <= 5
      ? (next.bytes - previous.bytes) / elapsed
      : null);
  }, [app]);
  return app ? rate : null;
}

export function SkyrimStage() {
  const t = useT();
  const { status } = useStage("skyrim");
  const backend = useStore((s) => s.backend);
  const saveSettings = useStore((s) => s.saveSettings);
  const goToStage = useStore((s) => s.goToStage);
  const game = status.sourceGame ?? status.stockGame;
  const manualError = status.settings.gamePathOverride !== null && !status.sourceGame;
  const installing = isSkyrimInstalling(status) && !status.stockGame && !manualError;
  const found = game && !installing;
  const app = status.steamApp;
  const bytes = app?.bytesDownloaded ?? null;
  const total = app?.bytesToDownload ?? null;
  const staging = app?.bytesStaged ?? null;
  const stageTotal = app?.bytesToStage ?? null;
  const downloadFraction = bytes !== null && total !== null && total > 0 && bytes < total ? bytes / total : null;
  const stagingFraction = staging !== null && stageTotal !== null && stageTotal > 0 && staging < stageTotal ? staging / stageTotal : null;
  const fraction = downloadFraction ?? stagingFraction;
  const label = downloadFraction !== null
    ? t("skyrim.downloadProgress", { current: formatBytes(bytes), total: formatBytes(total) })
    : stagingFraction !== null
      ? t("skyrim.stageProgress", { current: formatBytes(staging), total: formatBytes(stageTotal) })
      : t("skyrim.progressUnknown");
  const rate = useDownloadRate(downloadFraction === null ? null : app);

  useInstallPolling(!found);

  const pickFolder = async () => {
    const picked = await backend?.pickFolder(t("skyrim.manualTitle"));
    if (picked) await saveSettings({ gamePathOverride: picked });
  };

  return (
    <StageShell id="skyrim" hideControls hideLive>
      {found ? (
        <StageBlock glow="gold" className="p-6">
          <div className="flex flex-wrap items-center gap-3">
            <CircleCheck className="size-6 text-gold-300" />
            <h3 className="font-display text-[20px] font-semibold text-snow-50">{t("skyrim.found")}</h3>
            <Badge tone={game.edition === "anniversary-edition" ? "violet" : "frost"} className="ml-auto">
              {t(`skyrim.editions.${game.edition}`)}
            </Badge>
          </div>
          <div className="mt-5 grid grid-cols-3 gap-4">
            <Stat label={t("skyrim.version")} value={game.version ?? "—"} mono />
            <Stat label={t("skyrim.size")} value={formatBytes(game.sizeBytes)} />
            <Stat label={t("dlc.factPlugins")} value={game.creationClubPlugins} />
            <div className="col-span-3">
              <Stat label={t("skyrim.location")} value={<span className="selectable break-all whitespace-normal" title={game.path}>{game.path}</span>} mono />
            </div>
          </div>
          {game.isTargetVersion && (
            <div className="mt-4 flex items-center gap-2 text-[13px] text-frost-100">
              <Info className="size-4 shrink-0 text-frost-300" />
              {t("skyrim.alreadyTarget")}
            </div>
          )}
        </StageBlock>
      ) : (
        <StageBlock glow={installing ? "teal" : null} className="p-6">
          <div className="flex items-start gap-4">
            <div className="grid size-11 shrink-0 place-items-center rounded-xl border border-white/10 bg-white/[0.04] text-frost-200">
              {installing ? <CloudDownload className="size-6" /> : <Download className="size-6" />}
            </div>
            <div className="min-w-0 flex-1">
              <h3 className="font-display text-[19px] font-semibold text-snow-50">
                {t(manualError ? "skyrim.invalidFolderTitle" : installing ? "skyrim.downloading" : status.steamInstalled ? "skyrim.missing" : "skyrim.noSteam")}
              </h3>
              <p className="mt-1.5 text-[13.5px] leading-relaxed text-snow-300">
                {t(manualError ? "skyrim.invalidFolder" : installing ? "skyrim.downloadingBody" : status.steamInstalled ? "skyrim.missingBody" : "skyrim.noSteamBody")}
              </p>
              {installing && (
                <div className="mt-4">
                  <div className="mb-2 flex flex-wrap items-center justify-between gap-2 text-sm text-snow-100">
                    <span>{label}</span>
                    <span className="flex gap-3 font-mono text-aurora-green tabular-nums">
                      {rate !== null && <span>{t("skyrim.downloadRate", { speed: formatBytes(rate) })}</span>}
                      {fraction !== null && <span>{percent(fraction)}</span>}
                    </span>
                  </div>
                  <ProgressBar fraction={fraction} active size="lg" tone="teal" label={label} />
                </div>
              )}
            </div>
          </div>
        </StageBlock>
      )}
      <div className="flex flex-wrap items-center gap-3">
        {found ? (
          <Button variant="primary" size="lg" trailingIcon={ArrowRight} onClick={() => goToStage("dlc", false)}>
            {t("common.next")}
          </Button>
        ) : !installing && !manualError && (status.steamInstalled ? (
          <>
            <Button variant="primary" size="lg" icon={Download} onClick={() => void backend?.openSteam("install")}>{t("skyrim.install")}</Button>
            <Button variant="secondary" size="lg" icon={Store} onClick={() => void backend?.openSteam("store")}>{t("skyrim.store")}</Button>
          </>
        ) : (
          <Button variant="primary" size="lg" icon={ExternalLink} onClick={() => void backend?.openSteam("download-steam")}>{t("skyrim.getSteam")}</Button>
        ))}
        <Button variant={manualError ? "primary" : "ghost"} size="lg" icon={FolderOpen} onClick={() => void pickFolder()}>{t("skyrim.manual")}</Button>
        {manualError && status.steamApp && (
          <Button variant="secondary" size="lg" onClick={() => void saveSettings({ gamePathOverride: null })}>{t("skyrim.useSteamFolder")}</Button>
        )}
      </div>
    </StageShell>
  );
}
