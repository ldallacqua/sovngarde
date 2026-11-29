import { ArrowRight, Castle, CircleCheck, CloudDownload, Home, Lock, Play, Store, Swords } from "lucide-react";
import { ProgressBar } from "@/components/ProgressBar";
import { Button, SectionLabel, StageBlock } from "@/components/ui";
import { useT } from "@/lib/i18n";
import { hasAnniversary } from "@/lib/journey";
import { useStore } from "@/lib/store";
import { useInstallPolling } from "@/lib/useInstallPolling";
import { StageShell, useStage } from "./StageShell";

const BASE_DLC = [
  { name: "Dawnguard", icon: Castle, hue: "from-rose-400/25 to-violet-500/10 text-rose-200" },
  { name: "Hearthfire", icon: Home, hue: "from-amber-300/25 to-orange-500/10 text-amber-200" },
  { name: "Dragonborn", icon: Swords, hue: "from-teal-300/25 to-cyan-500/10 text-teal-200" },
];

export function DlcStage() {
  const t = useT();
  const { status } = useStage("dlc");
  const backend = useStore((s) => s.backend);
  const acknowledge = useStore((s) => s.acknowledge);
  const complete = hasAnniversary(status);
  const installing = status.steamApp !== null && !status.steamAppFullyInstalled;
  const files = status.anniversaryFiles;
  const fraction = files ? files.present / files.total : null;
  const count = files ? t("dlc.fileCount", files) : t("dlc.readingList");
  const Icon = complete ? CircleCheck : installing ? CloudDownload : Lock;

  useInstallPolling(!complete);

  return (
    <StageShell id="dlc" hideControls>
      <StageBlock className="px-5 py-4">
        <SectionLabel>{t("dlc.baseDlc")}</SectionLabel>
        <ul className="mt-3 grid grid-cols-3 gap-2.5">
          {BASE_DLC.map(({ name, icon: DlcIcon, hue }) => (
            <li key={name} className={`flex items-center gap-2 rounded-xl border border-white/8 bg-gradient-to-br px-3 py-2.5 ${hue}`}>
              <DlcIcon className="size-4.5 shrink-0" strokeWidth={1.8} />
              <span className="font-display text-sm font-semibold text-snow-50">{name}</span>
            </li>
          ))}
        </ul>
      </StageBlock>

      <StageBlock glow={complete ? "gold" : installing ? "teal" : null} className="p-5">
        <div className="flex items-start gap-3.5">
          <span className="grid size-10 shrink-0 place-items-center rounded-xl border border-frost-400/20 bg-frost-400/10 text-frost-200">
            <Icon className="size-5.5" />
          </span>
          <div>
            <h3 className="font-display text-lg font-semibold text-snow-50">
              {t(complete ? "dlc.verified" : installing ? "dlc.installing" : "dlc.required")}
            </h3>
            <p className="mt-1 text-[13.5px] leading-relaxed text-snow-300">
              {t(complete ? "dlc.aeBody" : installing ? "dlc.installingBody" : "dlc.requiredBody")}
            </p>
          </div>
        </div>
        {(files || installing) && (
          <div className="mt-4">
            <p className="mb-2 text-sm font-medium text-snow-100">{count}</p>
            <ProgressBar fraction={fraction} active={installing && fraction !== 1} tone={complete ? "gold" : "teal"} size="lg" label={count} />
          </div>
        )}
        {!complete && !installing && (
          <ol className="mt-4 list-decimal space-y-1.5 pl-5 text-[13.5px] text-snow-200">
            <li>{t("dlc.step1")}</li>
            <li>{t("dlc.step2")}</li>
            <li>{t("dlc.step3")}</li>
          </ol>
        )}
      </StageBlock>

      <div className="flex flex-wrap items-center gap-3">
        {!complete && !installing && (
          <>
            <Button variant="primary" size="lg" icon={Store} onClick={() => void backend?.openSteam("anniversary-store")}>{t("dlc.store")}</Button>
            <Button variant="secondary" size="lg" icon={Play} onClick={() => void backend?.openSteam("run")}>{t("dlc.launch")}</Button>
          </>
        )}
        <Button variant={complete ? "primary" : "ghost"} size="lg" trailingIcon={ArrowRight} disabled={!complete} onClick={() => acknowledge("dlc")}>
          {t("dlc.continue")}
        </Button>
      </div>
    </StageShell>
  );
}
