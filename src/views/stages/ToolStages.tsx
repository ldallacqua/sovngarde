// Mod Organizer 2 (with Root Builder). SKSE64 installs in the mod list stage, as an MO2 mod.

import { Boxes, FileCog, HardDrive, Layers, Rocket } from "lucide-react";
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
          {status.rootBuilderVersion && <Badge tone="muted">Root Builder {status.rootBuilderVersion}</Badge>}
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
          <Point icon={Layers} done={done}>
            {t("mo2.point4")}
          </Point>
        </motion.ul>
      </StageBlock>
    </StageShell>
  );
}
