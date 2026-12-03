// The journey's Game options step: the options while setting up, then a summary that leads to the
// Game tab, where they can be changed at any time.

import { ArrowRight } from "lucide-react";
import { Button } from "@/components/ui";
import { useT } from "@/lib/i18n";
import { STAGES } from "@/lib/journey";
import { useStore } from "@/lib/store";
import { GameOptionsPanel } from "../game/GameOptionsPanel";
import { GameSummaryCard } from "../game/GameSummary";
import { StageShell, useStage } from "./StageShell";

export function OptionsStage() {
  const t = useT();
  const { status, state, index } = useStage("options");
  const goToStage = useStore((s) => s.goToStage);
  const done = state === "done";
  const next = STAGES[index + 1];

  return (
    <StageShell
      id="options"
      runLabel={t("options.run")}
      canRun={status.mo2Installed}
      // Done: the options live in the Game tab from now on, so there is nothing to run again here.
      actions={
        done && next ? (
          <Button variant="primary" size="lg" trailingIcon={ArrowRight} onClick={() => goToStage(next.id, false)}>
            {t("common.next")}
          </Button>
        ) : undefined
      }
    >
      {done ? <GameSummaryCard settings={status.settings} /> : <GameOptionsPanel settings={status.settings} />}
    </StageShell>
  );
}
