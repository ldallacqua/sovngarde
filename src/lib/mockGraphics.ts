// The browser mock of `graphics::info`: the same rules as crates/core/src/graphics.rs, on fake hardware.

import type { GamePreset, Gpu, GraphicsInfo, GraphicsMethod, GraphicsNote, GraphicsPreset, Hardware, ProfileSupport, Settings, UpscaleQuality } from "./types";

/** Frame generation needs at least this refresh rate (`graphics::FRAME_GEN_MIN_HZ`). */
const FRAME_GEN_MIN_HZ = 120;

const RENDER_SCALE: Record<UpscaleQuality, number> = {
  "native-aa": 1,
  quality: 1 / 1.5,
  balanced: 1 / 1.7,
  performance: 0.5,
  "ultra-performance": 1 / 3,
};

export const MOCK_HARDWARE: Record<"rtx" | "amd" | "unknown", Hardware> = {
  rtx: {
    monitor: { width: 3840, height: 2160, refreshRate: 144, maxRefreshRate: 144 },
    gpu: { name: "NVIDIA GeForce RTX 4090", vendor: "nvidia", vramMb: 24138, dlss: true },
  },
  // A 165 Hz monitor that Windows still runs at 60 Hz.
  amd: {
    monitor: { width: 2560, height: 1440, refreshRate: 60, maxRefreshRate: 165 },
    gpu: { name: "AMD Radeon RX 7800 XT", vendor: "amd", vramMb: 16368, dlss: false },
  },
  unknown: { monitor: null, gpu: null },
};

/** `GraphicsPreset::resolve`: Auto picks from the card's memory; no card read gets High. */
export function resolvePreset(preset: GraphicsPreset, gpu: Gpu | null): GamePreset {
  if (preset !== "Auto") return preset;
  if (!gpu) return "High";
  return gpu.vramMb >= 7000 ? "Ultra" : gpu.vramMb >= 3500 ? "High" : gpu.vramMb >= 1800 ? "Medium" : "Low";
}

const fullSupport = (profile: string, candidate: boolean): ProfileSupport => ({
  profile,
  candidate,
  displayTweaks: true,
  communityShaders: true,
  upscaling: true,
  appliedPreset: null,
});

const noSupport = (profile: string, candidate: boolean): ProfileSupport => ({
  profile,
  candidate,
  displayTweaks: false,
  communityShaders: false,
  upscaling: false,
  appliedPreset: null,
});

export const MOCK_PROFILES = {
  /** Before the list has the graphics mods. */
  none: [noSupport("Default", false)],
  /** The installed list has them. */
  list: [fullSupport("Default", false)],
  /** Only the release candidate has them. */
  candidate: [noSupport("Default", false), fullSupport("Curation", true)],
} satisfies Record<string, ProfileSupport[]>;

export function mockGraphicsInfo(settings: Settings, hardware: Hardware, profiles: ProfileSupport[]): GraphicsInfo {
  const { display, upscaling } = settings;
  const monitor = hardware.monitor;
  const width = display.width ?? monitor?.width ?? 1920;
  const height = display.height ?? monitor?.height ?? 1080;
  const refreshRate = monitor?.refreshRate ?? null;
  const notes: GraphicsNote[] = [];

  const dlss = hardware.gpu?.dlss;
  let method: GraphicsMethod;
  switch (upscaling.upscaler) {
    case "auto":
      if (dlss === undefined) notes.push({ code: "gpu-unknown" });
      method = dlss ? "dlss" : "fsr";
      break;
    case "dlss":
      if (dlss === false) notes.push({ code: "dlss-unavailable", gpu: hardware.gpu?.name ?? null });
      method = dlss === false ? "fsr" : "dlss";
      break;
    default:
      method = upscaling.upscaler;
  }
  const quality = method === "dlss" || method === "fsr" ? upscaling.quality ?? (height >= 2160 ? "performance" : "quality") : null;
  const scale = quality ? RENDER_SCALE[quality] : 1;
  const render = (n: number) => Math.max(1, Math.round(n * scale));

  let frameGeneration = false;
  if (upscaling.frameGeneration) {
    if (display.mode === "fullscreen") notes.push({ code: "frame-gen-fullscreen" });
    else if (!monitor) {
      notes.push({ code: "refresh-unknown" });
      frameGeneration = true;
    } else if (monitor.refreshRate < FRAME_GEN_MIN_HZ) {
      notes.push({ code: "frame-gen-refresh", refresh: monitor.refreshRate, max: monitor.maxRefreshRate });
    } else frameGeneration = true;
  }
  const fpsLimit = display.fpsLimit ?? (refreshRate === null ? null : display.vsync ? refreshRate : Math.max(30, refreshRate - 3));

  return {
    hardware,
    plan: {
      width,
      height,
      refreshRate,
      mode: display.mode,
      vsync: display.vsync,
      fpsLimit,
      method,
      quality,
      renderWidth: render(width),
      renderHeight: render(height),
      dlssPreset: method === "dlss" ? upscaling.dlssPreset : null,
      frameGeneration,
      preset: resolvePreset(settings.graphicsPreset, hardware.gpu),
      notes,
    },
    profiles,
    autoPreset: resolvePreset("Auto", hardware.gpu),
  };
}
