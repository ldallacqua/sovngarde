import clsx from "clsx";
import { AppWindow, Maximize, Monitor, MonitorSmartphone, SquareDashed } from "lucide-react";
import { motion } from "motion/react";
import { useEffect, useState } from "react";
import { Field, SectionLabel, Segmented, StageBlock, Switch, inputClass } from "@/components/ui";
import { useT, tweakText } from "@/lib/i18n";
import { spring } from "@/lib/motion";
import { useStore } from "@/lib/store";
import type { GraphicsPreset, TweakState, WindowMode } from "@/lib/types";
import { GraphicsSettings } from "./GraphicsSettings";
import { StageShell, useStage } from "./StageShell";

const PRESETS: { id: GraphicsPreset; bars: number; hue: string }[] = [
  { id: "Low", bars: 1, hue: "from-snow-400 to-snow-300" },
  { id: "Medium", bars: 2, hue: "from-frost-500 to-frost-300" },
  { id: "High", bars: 3, hue: "from-gold-500 to-gold-200" },
  { id: "Ultra", bars: 4, hue: "from-aurora-violet to-aurora-rose" },
];

export function OptionsStage() {
  const t = useT();
  const { status } = useStage("options");
  const saveSettings = useStore((s) => s.saveSettings);
  const screen = useStore((s) => s.screen);
  const language = useStore((s) => s.language);
  const backend = useStore((s) => s.backend);
  const toast = useStore((s) => s.toast);
  const display = status.settings.display;
  const custom = display.width !== null && display.height !== null;
  const [w, setW] = useState(String(display.width ?? screen?.[0] ?? 1920));
  const [h, setH] = useState(String(display.height ?? screen?.[1] ?? 1080));
  const [tweaks, setTweaks] = useState<TweakState[] | null>(null);

  // Before the INIs exist this is the recommended set plus the player's choices, which the
  // step applies when it creates them; read again once it has.
  useEffect(() => {
    if (!backend) return;
    backend.listTweaks().then(setTweaks).catch(() => setTweaks(null));
  }, [backend, status.profileReady]);

  const commitCustom = () => {
    const width = Number.parseInt(w, 10);
    const height = Number.parseInt(h, 10);
    if (width >= 320 && height >= 320) void saveSettings({ display: { ...display, width, height } });
  };

  const toggleTweak = async (id: string, enable: boolean) => {
    if (!backend) return;
    setTweaks((list) => list?.map((x) => (x.id === id ? { ...x, enabled: enable } : x)) ?? null);
    try {
      setTweaks(await backend.setTweaks(enable ? [id] : [], enable ? [] : [id]));
    } catch (e) {
      toast("error", e instanceof Error ? e.message : String(e));
    }
  };

  const featured = tweaks?.filter((x) => ["visuals", "interface", "controls"].includes(x.category)).slice(0, 6) ?? [];

  return (
    <StageShell id="options" runLabel={t("options.run")} canRun={status.mo2Installed}>
      <StageBlock className="p-5">
        <SectionLabel>{t("options.preset")}</SectionLabel>
        <div className="mt-4 grid grid-cols-4 gap-3">
          {PRESETS.map((p) => {
            const active = status.settings.graphicsPreset === p.id;
            return (
              <motion.button
                key={p.id}
                type="button"
                onClick={() => void saveSettings({ graphicsPreset: p.id })}
                whileHover={{ y: -3 }}
                whileTap={{ scale: 0.97 }}
                className={clsx(
                  "relative flex flex-col items-start gap-2 rounded-2xl border p-3 text-left transition-colors",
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
                <div className="relative flex h-7 items-end gap-1">
                  {[1, 2, 3, 4].map((b) => (
                    <motion.span
                      key={b}
                      className={clsx("w-2 rounded-sm bg-gradient-to-t", b <= p.bars ? p.hue : "from-white/10 to-white/10")}
                      initial={false}
                      animate={{ height: 6 + b * 5, opacity: b <= p.bars ? 1 : 0.5 }}
                      transition={{ ...spring, delay: active ? b * 0.05 : 0 }}
                    />
                  ))}
                </div>
                <div className="relative">
                  <div className="font-display text-[16px] font-semibold text-snow-50">{t(`options.presetNames.${p.id}`)}</div>
                  <div className="mt-0.5 text-[12px] text-snow-400">{t(`options.presets.${p.id}`)}</div>
                </div>
              </motion.button>
            );
          })}
        </div>
      </StageBlock>

      <StageBlock className="flex items-start gap-4 p-4">
        <div className="flex-1">
          <div className="text-[14.5px] font-semibold text-snow-50">{t("options.adult")}</div>
          <p className="mt-1 max-w-xl text-[12.5px] leading-relaxed text-snow-400">{t("options.adultBody")}</p>
        </div>
        <Switch
          tone="ember"
          checked={status.settings.allowAdultContent}
          onChange={(v) => void saveSettings({ allowAdultContent: v })}
          label={t("options.adult")}
        />
      </StageBlock>

      <StageBlock className="grid items-start gap-4 p-5 lg:grid-cols-[minmax(0,1fr)_auto]">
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
      </StageBlock>

      <GraphicsSettings settings={status.settings} />

      <StageBlock className="p-6">
        <SectionLabel>{t("options.tweaks")}</SectionLabel>
        {featured.length > 0 ? (
          <div className="mt-4 grid grid-cols-2 gap-2.5">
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
          <p className="mt-4 text-[12.5px] text-snow-300">{t(status.profileReady ? "options.tweaksLive" : "options.tweaksPending")}</p>
        )}
      </StageBlock>
    </StageShell>
  );
}
