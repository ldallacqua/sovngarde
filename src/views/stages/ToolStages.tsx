// Mod Organizer 2 and SKSE64: two install steps with the same anatomy.

import { Boxes, FileCog, FolderTree, HardDrive, Package, Rocket, ScrollText } from "lucide-react";
import { motion } from "motion/react";
import { Badge, Button, Point, StageBlock } from "@/components/ui";
import { useT } from "@/lib/i18n";
import { listStagger } from "@/lib/motion";
import { useStore } from "@/lib/store";
import { StageShell, useStage } from "./StageShell";

export function Mo2Stage() {
  const t = useT();
  const { status, state } = useStage("mo2");
  const backend = useStore((s) => s.backend);
  const done = state === "done";
  return (
    <StageShell
      id="mo2"
      runLabel={t("mo2.run")}
      canRun={status.stockGame !== null}
      extraActions={
        status.mo2Installed && (
          <Button variant="secondary" size="lg" icon={Rocket} onClick={() => void backend?.openMo2()}>
            {t("mo2.open")}
          </Button>
        )
      }
    >
      <StageBlock className="p-6">
        <div className="mb-5 flex items-center gap-3">
          <span className="font-display text-[15px] font-semibold text-snow-50">Mod Organizer 2</span>
          {status.mo2Version && <Badge tone="gold">v{status.mo2Version}</Badge>}
          <Badge tone="frost">portable</Badge>
        </div>
        <motion.ul className="flex flex-col gap-3.5" variants={listStagger}>
          <Point icon={HardDrive} done={done}>
            {t("mo2.point1")}
          </Point>
          <Point icon={FileCog} done={done}>
            {t("mo2.point2")}
          </Point>
          <Point icon={Boxes} done={done}>
            {t("mo2.point3")}
          </Point>
        </motion.ul>
      </StageBlock>
    </StageShell>
  );
}

export function SkseStage() {
  const t = useT();
  const { status, state } = useStage("skse");
  const done = state === "done";
  return (
    <StageShell
      id="skse"
      runLabel={t("skse.run")}
      canRun={status.mo2Installed}
      lead={t("skse.lead", { version: status.skseVersion })}
    >
      <StageBlock className="p-6">
        <div className="mb-5 flex items-center gap-3">
          <span className="font-display text-[15px] font-semibold text-snow-50">SKSE64</span>
          <Badge tone="gold">{status.skseVersion}</Badge>
          <Badge tone="muted">Skyrim SE {status.targetVersion}</Badge>
        </div>
        <motion.ul className="flex flex-col gap-3.5" variants={listStagger}>
          <Point icon={FolderTree} done={done}>
            {t("skse.point1")}
          </Point>
          <Point icon={Package} done={done}>
            {t("skse.point2")}
          </Point>
          <Point icon={ScrollText} done={done}>
            skse64_loader.exe · skse64_1_5_97.dll · skse64_steam_loader.dll
          </Point>
        </motion.ul>
      </StageBlock>
    </StageShell>
  );
}
