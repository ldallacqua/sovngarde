// The list's own settings (listoptions): grass distance and the like. Sovngarde picks each one for this PC
// (Auto); the player may pick another. Shown in Game options; the ones a list update brought are marked new.

import { Sparkles } from "lucide-react";
import { useReducedMotion } from "motion/react";
import { useEffect, useRef, useState, type ReactNode } from "react";
import { Badge, SectionLabel, Segmented, StageBlock } from "@/components/ui";
import { listChoiceName, listOptionText, useT } from "@/lib/i18n";
import { useStore } from "@/lib/store";
import type { GamePreset, GraphicsInfo, ListOptionState, Settings } from "@/lib/types";
import { Row } from "./GraphicsSettings";

const AUTO = "auto";

/** The choice Auto makes: the one `presets` names for the graphics preset in use, else the default. */
export function autoChoice(option: ListOptionState, preset: GamePreset | null) {
  const id = (preset && option.presets[preset]) || option.default;
  return option.choices.find((c) => c.id === id) ?? option.choices[0]!;
}

export function ListOptionsBlock({
  options,
  settings,
  info,
  footer,
}: {
  options: ListOptionState[];
  settings: Settings;
  info: GraphicsInfo | null;
  /** When the choices take effect. */
  footer: ReactNode;
}) {
  const t = useT();
  const language = useStore((s) => s.language);
  const backend = useStore((s) => s.backend);
  const refresh = useStore((s) => s.refresh);
  const saveSettings = useStore((s) => s.saveSettings);
  // The options that were new when the block opened keep their mark while it is open; the record clears at once.
  const [fresh] = useState(() => new Set(options.filter((o) => o.unseen).map((o) => o.id)));
  const block = useRef<HTMLDivElement>(null);
  const reducedMotion = useReducedMotion();
  const preset: GamePreset | null = settings.graphicsPreset === "Auto" ? (info?.autoPreset ?? null) : settings.graphicsPreset;

  useEffect(() => {
    if (!backend || fresh.size === 0) return;
    backend
      .markListOptionsSeen()
      .then(() => refresh(true))
      .catch(() => undefined);
  }, [backend, fresh, refresh]);

  // Something new sits below the graphics settings: bring it into sight once the view has slid in.
  useEffect(() => {
    if (fresh.size === 0) return;
    const timer = window.setTimeout(
      () => block.current?.scrollIntoView({ behavior: reducedMotion ? "auto" : "smooth", block: "start" }),
      450,
    );
    return () => window.clearTimeout(timer);
  }, [fresh, reducedMotion]);

  const choose = (id: string, choice: string) => {
    const next = { ...settings.listOptions };
    if (choice === AUTO) delete next[id];
    else next[id] = choice;
    void saveSettings({ listOptions: next });
  };

  return (
    <StageBlock ref={block} className="scroll-mt-16 p-5" data-review="list-options">
      <SectionLabel>{t("options.list")}</SectionLabel>
      <p className="mt-3 max-w-2xl text-[12.5px] leading-relaxed text-snow-400">{t("options.listLead")}</p>
      <div className="mt-1 divide-y divide-white/[0.05]">
        {options.map((option) => {
          const text = listOptionText(language, option);
          const auto = autoChoice(option, preset);
          return (
            <Row
              key={option.id}
              label={text.name}
              aside={
                fresh.has(option.id) ? (
                  <span title={t("options.listNewHint")}>
                    <Badge tone="gold" icon={Sparkles}>
                      {t("options.listNew")}
                    </Badge>
                  </span>
                ) : undefined
              }
              hint={text.why}
            >
              <Segmented<string>
                label={text.name}
                value={option.chosen ?? AUTO}
                onChange={(choice) => choose(option.id, choice)}
                className="max-w-full flex-wrap"
                options={[
                  // Before the graphics plan loads, Auto names nothing it can't know yet.
                  { value: AUTO, label: info ? t("options.listAuto", { choice: listChoiceName(language, option.id, auto) }) : t("graphics.auto") },
                  ...option.choices.map((c) => ({ value: c.id, label: listChoiceName(language, option.id, c) })),
                ]}
              />
            </Row>
          );
        })}
      </div>
      {footer}
    </StageBlock>
  );
}
