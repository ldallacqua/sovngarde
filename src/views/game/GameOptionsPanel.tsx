// The game options: graphics preset, display, upscaling and frame rate, the mod list's own settings,
// recommended tweaks and adult content. Shown in the Game tab, and in the journey's Game options step until it is done.

import clsx from "clsx";
import { AppWindow, ArrowRight, Clock, Maximize, Monitor, MonitorSmartphone, Sparkles, SquareDashed } from "lucide-react";
import { motion } from "motion/react";
import { useEffect, useState, type ReactNode } from "react";
import { Field, LinkButton, SectionLabel, Segmented, StageBlock, Switch, inputClass } from "@/components/ui";
import { pendingPreset, useGraphicsInfo } from "@/lib/graphicsInfo";
import { useT, tweakText } from "@/lib/i18n";
import { spring } from "@/lib/motion";
import { useStore } from "@/lib/store";
import type { GamePreset, GraphicsInfo, GraphicsPreset, Settings, TweakState, WindowMode } from "@/lib/types";
import { GraphicsSettings, Note } from "./GraphicsSettings";
import { ListOptionsBlock } from "./ListOptions";

const BARS: Record<GamePreset, { bars: number; hue: string }> = {
  Low: { bars: 1, hue: "from-snow-400 to-snow-300" },
  Medium: { bars: 2, hue: "from-frost-500 to-frost-300" },
  High: { bars: 3, hue: "from-gold-500 to-gold-200" },
  Ultra: { bars: 4, hue: "from-aurora-violet to-aurora-rose" },
};
const PRESETS: GraphicsPreset[] = ["Auto", "Low", "Medium", "High", "Ultra"];
/** The tweaks shown here; INI Studio has them all. */
const FEATURED_CATEGORIES = ["visuals", "interface", "controls"];

/** When a section's choices take effect: one quiet line under it. */
function When({ children }: { children: ReactNode }) {
  return (
    <p className="mt-3 flex items-start gap-2 text-[12px] leading-relaxed text-snow-400">
      <Clock className="mt-[3px] size-3.5 shrink-0" strokeWidth={2} />
      <span>{children}</span>
    </p>
  );
}

export function GameOptionsPanel({ settings }: { settings: Settings }) {
  const t = useT();
  const info = useGraphicsInfo(settings);
  const listOptions = useStore((s) => s.status?.listOptions ?? []);
  const listInstalled = useStore((s) => s.status?.modlistInstalled ?? false);
  return (
    <div className="flex min-w-0 flex-col gap-5" data-review="game-options">
      <PresetBlock settings={settings} info={info} />
      <DisplayBlock settings={settings} />
      <GraphicsSettings settings={settings} info={info} />
      {listOptions.length > 0 && (
        <ListOptionsBlock
          options={listOptions}
          settings={settings}
          info={info}
          footer={<When>{t(listInstalled ? "options.listWhenLive" : "options.listWhenSetup")}</When>}
        />
      )}
      <TweaksBlock />
      <AdultBlock settings={settings} />
    </div>
  );
}

function PresetBlock({ settings, info }: { settings: Settings; info: GraphicsInfo | null }) {
  const t = useT();
  const saveSettings = useStore((s) => s.saveSettings);
  const profileReady = useStore((s) => s.status?.profileReady ?? false);
  const pending = pendingPreset(info);
  const name = (p: GraphicsPreset) => t(`options.presetNames.${p}`);

  return (
    <StageBlock className="p-5" data-review="preset">
      <SectionLabel>{t("options.preset")}</SectionLabel>
      <div className="mt-4 grid grid-cols-5 gap-2.5">
        {PRESETS.map((id) => {
          const active = settings.graphicsPreset === id;
          // Auto shows the bars of what it picks for this card; while the plan loads, it names nothing.
          const shown: GamePreset = id === "Auto" ? (info?.autoPreset ?? "High") : id;
          const { bars, hue } = BARS[shown];
          const sub =
            id !== "Auto"
              ? t(`options.presets.${id}`)
              : !info
                ? "…"
                : t(info.hardware.gpu ? "options.presets.Auto" : "options.presets.AutoUnknown", { preset: name(info.autoPreset) });
          return (
            <motion.button
              key={id}
              type="button"
              aria-pressed={active}
              onClick={() => void saveSettings({ graphicsPreset: id })}
              whileHover={{ y: -3 }}
              whileTap={{ scale: 0.97 }}
              className={clsx(
                "relative flex min-w-0 flex-col items-start gap-2 rounded-2xl border p-3 text-left transition-colors outline-none focus-visible:ring-2 focus-visible:ring-gold-300/60",
                active ? "border-transparent" : "border-white/8 bg-black/20 hover:border-white/15",
              )}
            >
              {active && (
                <motion.span
                  layoutId="preset-ring"
                  transition={spring}
                  className="absolute inset-0 rounded-2xl border border-gold-400/50 bg-gold-400/[0.07] shadow-[0_0_36px_-12px_rgb(233_196_106/0.7)]"
                />
              )}
              <div className="relative flex h-7 w-full items-end gap-1">
                {[1, 2, 3, 4].map((b) => (
                  <motion.span
                    key={b}
                    className={clsx("w-2 rounded-sm bg-gradient-to-t", b <= bars ? hue : "from-white/10 to-white/10")}
                    initial={false}
                    animate={{ height: 6 + b * 5, opacity: b <= bars ? 1 : 0.5 }}
                    transition={{ ...spring, delay: active ? b * 0.05 : 0 }}
                  />
                ))}
                {id === "Auto" && <Sparkles className="ml-auto size-4 self-start text-gold-300" strokeWidth={1.9} />}
              </div>
              <div className="relative min-w-0">
                <div className="font-display text-[16px] font-semibold text-snow-50">{name(id)}</div>
                <div className="mt-0.5 text-[12px] leading-snug text-snow-400">{sub}</div>
              </div>
            </motion.button>
          );
        })}
      </div>
      {pending ? (
        <Note tone="frost">{t("options.presetPending", { from: name(pending.from), to: name(pending.to) })}</Note>
      ) : (
        <When>{t(profileReady ? "options.presetWhenLive" : "options.presetWhenSetup")}</When>
      )}
    </StageBlock>
  );
}

function DisplayBlock({ settings }: { settings: Settings }) {
  const t = useT();
  const saveSettings = useStore((s) => s.saveSettings);
  const screen = useStore((s) => s.screen);
  const display = settings.display;
  const custom = display.width !== null && display.height !== null;
  const [w, setW] = useState(String(display.width ?? screen?.[0] ?? 1920));
  const [h, setH] = useState(String(display.height ?? screen?.[1] ?? 1080));

  const commitCustom = () => {
    const width = Number.parseInt(w, 10);
    const height = Number.parseInt(h, 10);
    if (width >= 320 && height >= 320) void saveSettings({ display: { ...display, width, height } });
  };

  return (
    <StageBlock className="p-5" data-review="display">
      <div className="grid items-start gap-4 lg:grid-cols-[minmax(0,1fr)_auto]">
        <Field label={t("options.resolution")} hint={screen ? `${screen[0]} × ${screen[1]}` : undefined}>
          <div className="flex flex-wrap items-center gap-4">
            <Segmented
              value={custom ? "custom" : "auto"}
              onChange={(v) =>
                v === "auto" ? void saveSettings({ display: { ...display, width: null, height: null } }) : commitCustom()
              }
              options={[
                { value: "auto", label: t("options.matchMonitor"), icon: Monitor },
                { value: "custom", label: t("options.custom"), icon: MonitorSmartphone },
              ]}
            />
            {custom && (
              <div className="flex items-center gap-2">
                <input className={`${inputClass} h-10 max-w-28 text-center font-mono`} value={w} inputMode="numeric" aria-label={t("options.width")} onChange={(e) => setW(e.target.value)} onBlur={commitCustom} />
                <span className="text-snow-400">×</span>
                <input className={`${inputClass} h-10 max-w-28 text-center font-mono`} value={h} inputMode="numeric" aria-label={t("options.height")} onChange={(e) => setH(e.target.value)} onBlur={commitCustom} />
              </div>
            )}
          </div>
        </Field>
        <Field label={t("options.windowMode")}>
          <Segmented<WindowMode>
            value={display.mode}
            onChange={(mode) => void saveSettings({ display: { ...display, mode } })}
            options={[
              { value: "fullscreen", label: t("options.modes.fullscreen"), icon: Maximize },
              { value: "borderless", label: t("options.modes.borderless"), icon: SquareDashed },
              { value: "windowed", label: t("options.modes.windowed"), icon: AppWindow },
            ]}
          />
        </Field>
      </div>
      <When>{t("options.displayWhen")}</When>
    </StageBlock>
  );
}

function TweaksBlock() {
  const t = useT();
  const backend = useStore((s) => s.backend);
  const language = useStore((s) => s.language);
  const toast = useStore((s) => s.toast);
  const setView = useStore((s) => s.setView);
  const profileReady = useStore((s) => s.status?.profileReady ?? false);
  const [tweaks, setTweaks] = useState<TweakState[] | null>(null);

  // Before the INIs exist this is the recommended set plus the player's choices, which the
  // INI step applies when it creates them; read again once it has.
  useEffect(() => {
    if (!backend) return;
    backend.listTweaks().then(setTweaks).catch(() => setTweaks(null));
  }, [backend, profileReady]);

  const toggleTweak = async (id: string, enable: boolean) => {
    if (!backend) return;
    setTweaks((list) => list?.map((x) => (x.id === id ? { ...x, enabled: enable } : x)) ?? null);
    try {
      setTweaks(await backend.setTweaks(enable ? [id] : [], enable ? [] : [id]));
    } catch (e) {
      toast("error", e instanceof Error ? e.message : String(e));
    }
  };

  const featured = tweaks?.filter((x) => FEATURED_CATEGORIES.includes(x.category)).slice(0, 6) ?? [];

  return (
    <StageBlock className="p-5" data-review="tweaks">
      <SectionLabel>{t("options.tweaks")}</SectionLabel>
      {featured.length > 0 ? (
        <div className="mt-4 grid gap-2.5 sm:grid-cols-2">
          {featured.map((tw) => {
            const text = tweakText(language, tw.id, tw);
            return (
              <div key={tw.id} className="flex items-center gap-3 rounded-xl border border-white/[0.06] bg-black/20 px-4 py-3">
                <div className="min-w-0 flex-1">
                  <div className="truncate text-[13.5px] font-medium text-snow-100">{text.title}</div>
                  <div className="line-clamp-2 text-[11.5px] text-snow-400">{text.description}</div>
                </div>
                <Switch checked={tw.enabled} onChange={(v) => void toggleTweak(tw.id, v)} label={text.title} />
              </div>
            );
          })}
        </div>
      ) : (
        <p className="mt-3 text-[13px] text-snow-400">{t("options.tweaksLater")}</p>
      )}
      {featured.length > 0 && (
        <div className="mt-3 flex flex-wrap items-center justify-between gap-x-4 gap-y-1">
          <When>{t(profileReady ? "options.tweaksLive" : "options.tweaksPending")}</When>
          {profileReady && (
            <LinkButton trailingIcon={ArrowRight} className="mt-3 text-[12.5px]" onClick={() => setView("studio")}>
              {t("options.tweaksStudio")}
            </LinkButton>
          )}
        </div>
      )}
    </StageBlock>
  );
}

function AdultBlock({ settings }: { settings: Settings }) {
  const t = useT();
  const saveSettings = useStore((s) => s.saveSettings);
  return (
    <StageBlock className="p-5" data-review="adult">
      <SectionLabel>{t("options.content")}</SectionLabel>
      <div className="mt-4 flex items-start gap-4">
        <div className="min-w-0 flex-1">
          <div className="text-[14.5px] font-semibold text-snow-50">{t("options.adult")}</div>
          <p className="mt-1 max-w-xl text-[12.5px] leading-relaxed text-snow-400">{t("options.adultBody")}</p>
          <When>{t("options.adultWhen")}</When>
        </div>
        <Switch
          tone="ember"
          checked={settings.allowAdultContent}
          onChange={(v) => void saveSettings({ allowAdultContent: v })}
          label={t("options.adult")}
        />
      </div>
    </StageBlock>
  );
}
