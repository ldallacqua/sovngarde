// The Community Shaders upscaler and the Display Tweaks frame rate settings.
// Sovngarde resolves them against this PC (`graphics::plan`) and writes them at every Play.

import clsx from "clsx";
import { Cpu, Info, Keyboard, MonitorCog, SquareDashed, TriangleAlert } from "lucide-react";
import { AnimatePresence, motion } from "motion/react";
import { useEffect, useRef, useState, type ReactNode } from "react";
import { Badge, Button, Kbd, SectionLabel, Segmented, StageBlock, Switch, inputClass } from "@/components/ui";
import { useT, type Translate } from "@/lib/i18n";
import { EASE_OUT_EXPO } from "@/lib/motion";
import { useStore } from "@/lib/store";
import type {
  DlssPreset,
  GraphicsInfo,
  GraphicsMethod,
  GraphicsNote,
  Hardware,
  ProfileSupport,
  Settings,
  UpscaleQuality,
  Upscaler,
} from "@/lib/types";

const QUALITIES: UpscaleQuality[] = ["native-aa", "quality", "balanced", "performance", "ultra-performance"];
const PRESETS: DlssPreset[] = ["default", "j", "k", "l", "m"];
const FRAME_GEN_NOTES = new Set<GraphicsNote["code"]>(["frame-gen-fullscreen", "frame-gen-refresh", "refresh-unknown"]);
const UPSCALER_NOTES = new Set<GraphicsNote["code"]>(["dlss-unavailable", "gpu-unknown"]);

const reveal = {
  initial: { opacity: 0, height: 0 },
  animate: { opacity: 1, height: "auto" },
  exit: { opacity: 0, height: 0 },
  transition: { duration: 0.35, ease: EASE_OUT_EXPO },
};

/** "NVIDIA GeForce RTX 4090" → "RTX 4090". */
function shortGpu(name: string): string {
  return name
    .replace(/\((TM|R)\)/gi, "")
    .replace(/^NVIDIA\s+(GeForce\s+)?/i, "")
    .replace(/^AMD\s+(Radeon\s+)?/i, "")
    .replace(/^Intel\s*\(?R?\)?\s*/i, "Intel ")
    .trim();
}

function hardwareLabel(hardware: Hardware, t: Translate): string {
  const parts: string[] = [];
  if (hardware.gpu) parts.push(shortGpu(hardware.gpu.name));
  if (hardware.monitor) parts.push(`${hardware.monitor.width}×${hardware.monitor.height}`, `${hardware.monitor.refreshRate}\u00a0Hz`);
  return parts.length > 0 ? parts.join(" · ") : t("graphics.hardwareUnknown");
}

function noteText(note: GraphicsNote, t: Translate): string {
  switch (note.code) {
    case "dlss-unavailable":
      return note.gpu ? t("graphics.notes.dlss-unavailable-gpu", { gpu: shortGpu(note.gpu) }) : t("graphics.notes.dlss-unavailable");
    case "frame-gen-refresh":
      return note.max >= 120
        ? t("graphics.notes.frame-gen-refresh-windows", { refresh: note.refresh, max: note.max })
        : t("graphics.notes.frame-gen-refresh", { refresh: note.refresh });
    case "cs-settings-unreadable":
      return t("graphics.notes.cs-settings-unreadable", { path: note.path });
    default:
      return t(`graphics.notes.${note.code}`);
  }
}

/** Which profiles only get the resolution and window mode, as one sentence; null when every profile gets everything. */
function scopeText(profiles: ProfileSupport[], t: Translate): string | null {
  const full = (p: ProfileSupport) => p.displayTweaks && p.upscaling;
  const missing = profiles.filter((p) => !full(p));
  if (profiles.length === 0 || missing.length === profiles.length) return t("graphics.scopeNone");
  if (missing.length === 0) return null;
  if (missing.every((p) => !p.candidate) && profiles.some((p) => p.candidate && full(p))) return t("graphics.scopeCandidate");
  const names = missing.map((p) => {
    const key = `graphics.profileNames.${p.profile}`;
    const name = t(key);
    return name === key ? p.profile : name;
  });
  return t("graphics.scopePartial", { profiles: names.join(", ") });
}

function Row({
  label,
  aside,
  hint,
  after,
  children,
}: {
  label: string;
  aside?: ReactNode;
  hint?: ReactNode;
  /** Shown under the hint: notes about this row. */
  after?: ReactNode;
  children: ReactNode;
}) {
  return (
    <div className="py-4">
      <div className="mb-2.5 flex min-h-6 items-center justify-between gap-3">
        <span className="text-[12px] font-semibold tracking-[0.08em] text-snow-300 uppercase">{label}</span>
        {aside}
      </div>
      {children}
      {hint && <p className="mt-2 text-[12px] leading-relaxed text-snow-400">{hint}</p>}
      {after}
    </div>
  );
}

function Note({ tone, children, action }: { tone: "amber" | "frost"; children: ReactNode; action?: ReactNode }) {
  const Icon = tone === "amber" ? TriangleAlert : Info;
  return (
    <div
      className={clsx(
        "mt-3 flex flex-wrap items-center gap-x-3 gap-y-2 rounded-xl border px-3.5 py-2.5 text-[12.5px] leading-relaxed",
        tone === "amber" ? "border-amber-400/25 bg-amber-400/[0.07] text-amber-100" : "border-frost-400/20 bg-frost-400/[0.06] text-frost-100",
      )}
    >
      <Icon className="size-4 shrink-0" strokeWidth={2} />
      <span className="min-w-0 flex-1 basis-64">{children}</span>
      {action}
    </div>
  );
}

export function GraphicsSettings({ settings }: { settings: Settings }) {
  const t = useT();
  const backend = useStore((s) => s.backend);
  const saveSettings = useStore((s) => s.saveSettings);
  const toast = useStore((s) => s.toast);
  const [info, setInfo] = useState<GraphicsInfo | null>(null);
  const request = useRef(0);
  const { display, upscaling } = settings;
  const [fps, setFps] = useState(String(display.fpsLimit ?? ""));

  // The plan depends on the settings: resolve the ones on screen (they may not be saved yet) after every change,
  // and again when the window gets focus (the player may have changed the monitor's refresh rate meanwhile).
  // Only the newest answer counts.
  const key = JSON.stringify([display, upscaling]);
  const [focusCount, setFocusCount] = useState(0);
  useEffect(() => {
    const onFocus = () => setFocusCount((n) => n + 1);
    window.addEventListener("focus", onFocus);
    return () => window.removeEventListener("focus", onFocus);
  }, []);
  useEffect(() => {
    if (!backend) return;
    const id = ++request.current;
    backend
      .graphicsInfo(settings)
      .then((next) => id === request.current && setInfo(next))
      .catch(() => id === request.current && setInfo(null));
    // `key` stands for the parts of `settings` the plan reads.
  }, [backend, key, focusCount]);

  useEffect(() => setFps(String(display.fpsLimit ?? "")), [display.fpsLimit]);

  const plan = info?.plan;
  const hardware = info?.hardware;
  const notes = plan?.notes ?? [];
  const upscaled = plan ? plan.method === "dlss" || plan.method === "fsr" : upscaling.upscaler !== "taa" && upscaling.upscaler !== "off";
  // Without a GPU or a monitor, "Auto" names nothing it can't know.
  const autoMethod: GraphicsMethod | null = hardware?.gpu ? (hardware.gpu.dlss ? "dlss" : "fsr") : null;
  const resolutionKnown = Boolean(hardware?.monitor) || (display.width !== null && display.height !== null);
  const autoQuality: UpscaleQuality | null = resolutionKnown && plan ? (plan.height >= 2160 ? "performance" : "quality") : null;
  // Where no profile has Community Shaders, nothing runs in game yet.
  const anyUpscaling = info?.profiles.some((p) => p.upscaling) ?? false;
  const refresh = hardware?.monitor?.refreshRate ?? null;
  const autoFps = refresh === null ? null : display.vsync ? refresh : Math.max(30, refresh - 3);

  const saveUpscaling = (patch: Partial<Settings["upscaling"]>) => void saveSettings({ upscaling: { ...upscaling, ...patch } });
  const saveDisplay = (patch: Partial<Settings["display"]>) => void saveSettings({ display: { ...display, ...patch } });

  const setFrameGeneration = (on: boolean) => {
    if (on && display.mode === "fullscreen") {
      void saveSettings({ upscaling: { ...upscaling, frameGeneration: true }, display: { ...display, mode: "borderless" } });
      toast("info", t("graphics.switchedBorderless"));
    } else saveUpscaling({ frameGeneration: on });
  };

  const commitFps = () => {
    const value = Number.parseInt(fps, 10);
    if (Number.isFinite(value)) saveDisplay({ fpsLimit: Math.min(500, Math.max(30, value)) });
    else setFps(String(display.fpsLimit ?? ""));
  };

  const frameGenRuns =
    anyUpscaling && upscaling.frameGeneration && plan?.frameGeneration === true && !notes.some((n) => n.code === "refresh-unknown");
  const frameGenBlocked = anyUpscaling && upscaling.frameGeneration && plan !== undefined && !plan.frameGeneration;
  const scope = info ? scopeText(info.profiles, t) : null;
  const otherNotes = notes.filter((n) => !FRAME_GEN_NOTES.has(n.code) && !UPSCALER_NOTES.has(n.code));
  const [footerBefore, footerAfter] = t("graphics.footer").split("END");

  const qualityHint = plan && plan.quality
    ? [
        !resolutionKnown
          ? t("graphics.renderUnknown")
          : plan.quality === "native-aa"
            ? t("graphics.nativeHint", { output: `${plan.width}×${plan.height}` })
            : t("graphics.renderHint", { render: `${plan.renderWidth}×${plan.renderHeight}`, output: `${plan.width}×${plan.height}` }),
        upscaling.quality === null ? t("graphics.autoQualityHint") : null,
      ].filter(Boolean).join(" ")
    : undefined;

  const useBorderless = () => {
    saveDisplay({ mode: "borderless" });
    toast("success", t("graphics.borderlessDone"));
  };

  const openDisplaySettings = () => {
    backend?.openDisplaySettings().catch((e: unknown) => toast("error", e instanceof Error ? e.message : String(e)));
  };

  return (
    <StageBlock className="p-5" data-review="graphics">
      <div className="flex flex-wrap items-center gap-x-4 gap-y-2">
        <SectionLabel className="min-w-48 flex-1">{t("graphics.title")}</SectionLabel>
        <span title={hardware?.gpu?.name}>
          <Badge tone={hardware?.gpu || hardware?.monitor ? "frost" : "muted"} icon={Cpu}>
            {hardware ? hardwareLabel(hardware, t) : "…"}
          </Badge>
        </span>
      </div>
      {/* Which builds get these settings: first, so it's read before the controls. */}
      {scope && <Note tone="frost">{scope}</Note>}

      <div className="mt-1 divide-y divide-white/[0.05]">
        <Row
          label={t("graphics.upscaler")}
          hint={t(`graphics.upscalerHint.${upscaling.upscaler}`)}
          after={notes
            .filter((n) => UPSCALER_NOTES.has(n.code))
            .map((n) => (
              <Note key={n.code} tone={n.code === "dlss-unavailable" ? "amber" : "frost"}>
                {noteText(n, t)}
              </Note>
            ))}
        >
          <Segmented<Upscaler>
            label={t("graphics.upscaler")}
            value={upscaling.upscaler}
            onChange={(upscaler) => saveUpscaling({ upscaler })}
            options={[
              { value: "auto", label: autoMethod ? t("graphics.autoWith", { value: t(`graphics.methods.${autoMethod}`) }) : t("graphics.auto") },
              {
                value: "dlss",
                label: t("graphics.methods.dlss"),
                disabled: hardware?.gpu?.dlss === false && upscaling.upscaler !== "dlss",
                title: hardware?.gpu?.dlss === false ? t("graphics.dlssNeedsRtx") : undefined,
              },
              { value: "fsr", label: t("graphics.methods.fsr") },
              { value: "taa", label: t("graphics.methods.taa") },
              { value: "off", label: t("graphics.methods.off") },
            ]}
          />
        </Row>

        <AnimatePresence initial={false}>
          {upscaled && (
            <motion.div key="quality" {...reveal} className="overflow-hidden">
              <Row label={t("graphics.quality")} hint={qualityHint}>
                <Segmented<UpscaleQuality | "auto">
                  size="sm"
                  label={t("graphics.quality")}
                  className="max-w-full flex-wrap"
                  value={upscaling.quality ?? "auto"}
                  onChange={(q) => saveUpscaling({ quality: q === "auto" ? null : q })}
                  options={[
                    { value: "auto", label: autoQuality ? t("graphics.autoWith", { value: t(`graphics.qualities.${autoQuality}`) }) : t("graphics.auto") },
                    ...QUALITIES.map((q) => ({ value: q, label: t(`graphics.qualities.${q}`) })),
                  ]}
                />
              </Row>
            </motion.div>
          )}
          {plan?.method === "dlss" && (
            <motion.div key="preset" {...reveal} className="overflow-hidden">
              <Row
                label={t("graphics.preset")}
                hint={
                  upscaling.dlssPreset === "default"
                    ? t("graphics.presetHint")
                    : t("graphics.presetLetterHint", { letter: t(`graphics.presets.${upscaling.dlssPreset}`) })
                }
              >
                <Segmented<DlssPreset>
                  size="sm"
                  label={t("graphics.preset")}
                  value={upscaling.dlssPreset}
                  onChange={(dlssPreset) => saveUpscaling({ dlssPreset })}
                  options={PRESETS.map((p) => ({ value: p, label: t(`graphics.presets.${p}`) }))}
                />
              </Row>
            </motion.div>
          )}
        </AnimatePresence>

        <Row
          label={t("graphics.frameGen")}
          aside={
            frameGenRuns ? (
              <Badge tone="teal">{t("graphics.frameGenOn")}</Badge>
            ) : frameGenBlocked ? (
              <Badge tone="amber">{t("graphics.frameGenBlocked")}</Badge>
            ) : null
          }
        >
          <div className="flex items-start gap-4">
            <p className="min-w-0 flex-1 text-[12.5px] leading-relaxed text-snow-300">{t("graphics.frameGenAbout")}</p>
            <Switch checked={upscaling.frameGeneration} onChange={setFrameGeneration} label={t("graphics.frameGen")} />
          </div>
          <AnimatePresence initial={false}>
            {upscaling.frameGeneration &&
              notes
                .filter((n) => FRAME_GEN_NOTES.has(n.code))
                .map((n) => (
                  <motion.div key={n.code} {...reveal} className="overflow-hidden">
                    <Note
                      tone={n.code === "refresh-unknown" ? "frost" : "amber"}
                      action={
                        n.code === "frame-gen-fullscreen" ? (
                          <Button size="sm" variant="secondary" icon={SquareDashed} onClick={useBorderless}>
                            {t("graphics.useBorderless")}
                          </Button>
                        ) : n.code === "frame-gen-refresh" && n.max >= 120 ? (
                          <Button size="sm" variant="secondary" icon={MonitorCog} onClick={openDisplaySettings}>
                            {t("graphics.openDisplaySettings")}
                          </Button>
                        ) : undefined
                      }
                    >
                      {noteText(n, t)}
                    </Note>
                  </motion.div>
                ))}
          </AnimatePresence>
        </Row>

        <div className="grid gap-x-8 sm:grid-cols-2">
          <Row label={t("graphics.vsync")}>
            <div className="flex items-start gap-4">
              <p className="min-w-0 flex-1 text-[12.5px] leading-relaxed text-snow-300">
                {t(display.vsync ? "graphics.vsyncOn" : "graphics.vsyncOff")}
              </p>
              <Switch checked={display.vsync} onChange={(vsync) => saveDisplay({ vsync })} label={t("graphics.vsync")} />
            </div>
          </Row>
          <Row
            label={t("graphics.fpsCap")}
            hint={
              display.fpsLimit !== null
                ? t("graphics.fpsRange")
                : refresh !== null
                  ? t("graphics.fpsAutoHint", { hz: refresh })
                  : hardware
                    ? t("graphics.fpsUnknownHint")
                    : undefined
            }
          >
            <div className="flex flex-wrap items-center gap-3">
              <Segmented<"auto" | "custom">
                size="sm"
                label={t("graphics.fpsCap")}
                value={display.fpsLimit === null ? "auto" : "custom"}
                onChange={(v) => saveDisplay({ fpsLimit: v === "auto" ? null : autoFps ?? 60 })}
                options={[
                  { value: "auto", label: autoFps !== null ? t("graphics.fpsAuto", { fps: autoFps }) : t("graphics.auto") },
                  { value: "custom", label: t("graphics.fpsCustom") },
                ]}
              />
              {display.fpsLimit !== null && (
                <label className="flex items-center gap-2 text-[12px] text-snow-400">
                  <input
                    className={`${inputClass} h-8 w-20 rounded-lg px-2 text-center font-mono text-[13px]`}
                    value={fps}
                    inputMode="numeric"
                    aria-label={t("graphics.fpsCap")}
                    onChange={(e) => setFps(e.target.value.replace(/\D/g, ""))}
                    onBlur={commitFps}
                    onKeyDown={(e) => e.key === "Enter" && e.currentTarget.blur()}
                  />
                  {t("graphics.fpsUnit")}
                </label>
              )}
            </div>
          </Row>
        </div>
      </div>

      {otherNotes.map((n) => (
        <Note key={n.code} tone="amber">
          {noteText(n, t)}
        </Note>
      ))}

      <p className="mt-4 flex items-start gap-2.5 border-t border-white/[0.06] pt-4 text-[12.5px] leading-relaxed text-snow-300">
        <Keyboard className="mt-0.5 size-4 shrink-0 text-snow-400" strokeWidth={2} />
        <span>
          {footerBefore}
          {footerAfter !== undefined && <Kbd>END</Kbd>}
          {footerAfter}
        </span>
      </p>
    </StageBlock>
  );
}
