// Short views of the game options, with the way to the Game tab: a card for the journey's finished
// Game options step and one line for the Ready screen.

import { ArrowRight, Gamepad2 } from "lucide-react";
import { useEffect, useState } from "react";
import { Badge, Button, LinkButton, SectionLabel, StageBlock } from "@/components/ui";
import { listProfile, pendingPreset, resolutionLabel, summaryLine, upscalerLabel, useGraphicsInfo } from "@/lib/graphicsInfo";
import { useT } from "@/lib/i18n";
import { useStore } from "@/lib/store";
import type { Settings } from "@/lib/types";

export function GameSummaryCard({ settings }: { settings: Settings }) {
  const t = useT();
  const backend = useStore((s) => s.backend);
  const setView = useStore((s) => s.setView);
  const info = useGraphicsInfo(settings);
  const [tweaksOn, setTweaksOn] = useState<number | null>(null);

  useEffect(() => {
    backend
      ?.listTweaks()
      .then((list) => setTweaksOn(list.filter((x) => x.enabled).length))
      .catch(() => setTweaksOn(null));
  }, [backend]);

  const plan = info?.plan;
  const profile = listProfile(info);
  const pending = pendingPreset(info);
  const presetName = plan ? t(`options.presetNames.${plan.preset}`) : "…";
  const facts: { key: string; value: string; badge?: string }[] = [
    {
      key: "preset",
      value: settings.graphicsPreset === "Auto" ? t("game.values.auto", { preset: presetName }) : presetName,
      badge: pending ? t("game.pending") : undefined,
    },
    {
      key: "display",
      value: plan ? `${resolutionLabel(plan.width, plan.height)} · ${t(`options.modes.${plan.mode}`)}` : "…",
    },
    {
      key: "upscaling",
      value: !plan
        ? "…"
        : profile?.upscaling
          ? [upscalerLabel(plan, t), plan.frameGeneration ? t("game.values.frameGenOn") : null].filter(Boolean).join(" · ")
          : t("game.values.notYet"),
    },
    {
      key: "frameRate",
      value: !plan
        ? "…"
        : profile?.displayTweaks
          ? [
              t(plan.vsync ? "game.values.vsyncOn" : "game.values.vsyncOff"),
              plan.fpsLimit !== null ? t("game.values.fpsCap", { n: plan.fpsLimit }) : t("game.values.fpsDefault"),
            ].join(" · ")
          : t("game.values.notYet"),
    },
    { key: "tweaks", value: tweaksOn === null ? "…" : t("game.values.tweaksOn", { n: tweaksOn }) },
    { key: "adult", value: t(settings.allowAdultContent ? "game.values.adultOn" : "game.values.adultOff") },
  ];

  return (
    <StageBlock className="p-5" data-review="game-summary">
      <SectionLabel>{t("game.summaryTitle")}</SectionLabel>
      <dl className="mt-4 grid gap-x-6 gap-y-4 sm:grid-cols-3">
        {facts.map((f) => (
          <div key={f.key} className="min-w-0">
            <dt className="text-[11px] font-semibold tracking-[0.12em] text-snow-400 uppercase">{t(`game.facts.${f.key}`)}</dt>
            <dd className="mt-1 flex flex-wrap items-center gap-2 text-[14px] leading-snug font-medium text-snow-50">
              <span>{f.value}</span>
              {f.badge && <Badge tone="frost">{f.badge}</Badge>}
            </dd>
          </div>
        ))}
      </dl>
      <div className="mt-5 flex flex-wrap items-center gap-x-5 gap-y-3 border-t border-white/[0.06] pt-4">
        <p className="min-w-0 flex-1 basis-72 text-[12.5px] leading-relaxed text-snow-300">{t("game.summaryBody")}</p>
        <Button variant="secondary" icon={Gamepad2} trailingIcon={ArrowRight} onClick={() => setView("game")}>
          {t("game.open")}
        </Button>
      </div>
    </StageBlock>
  );
}

/** "Ultra · 4K · DLSS Performance · frame generation on · 144 FPS · Edit", under the Play button. */
export function GameSummaryLine({ settings }: { settings: Settings }) {
  const t = useT();
  const setView = useStore((s) => s.setView);
  const info = useGraphicsInfo(settings);
  const pending = pendingPreset(info);

  return (
    <div
      className="relative flex min-h-6 flex-wrap items-center justify-center gap-x-2.5 gap-y-1 text-center text-[12.5px] text-snow-300"
      data-review="game-summary-line"
    >
      {info && (
        <>
          <Gamepad2 className="size-3.5 shrink-0 text-snow-400" strokeWidth={2} />
          <span>{summaryLine(info, t)}</span>
          {pending && <Badge tone="frost">{t("game.pending")}</Badge>}
          <LinkButton label={t("game.editLabel")} onClick={() => setView("game")}>
            {t("game.edit")}
          </LinkButton>
        </>
      )}
    </div>
  );
}
