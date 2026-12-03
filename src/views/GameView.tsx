// The Game tab: every game option, reachable at any time, during setup and after it.

import { Gamepad2 } from "lucide-react";
import { motion } from "motion/react";
import { useT } from "@/lib/i18n";
import { stageItem } from "@/lib/motion";
import { useStore } from "@/lib/store";
import { GameOptionsPanel } from "./game/GameOptionsPanel";
import { Note } from "./game/GraphicsSettings";
import { ViewHeader, ViewShell } from "./ViewShell";

export function GameView() {
  const t = useT();
  const status = useStore((s) => s.status);
  if (!status) return null;

  return (
    <ViewShell>
      <ViewHeader icon={Gamepad2} title={t("game.title")} lead={t("game.lead")} />
      {!status.ready && (
        <motion.div variants={stageItem} className="-mt-3">
          <Note tone="frost">{t("game.beforeSetup")}</Note>
        </motion.div>
      )}
      <GameOptionsPanel settings={status.settings} />
    </ViewShell>
  );
}
