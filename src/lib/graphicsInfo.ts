// What the game will run with (`graphics::info`), for the Game tab, the journey and the Ready screen.

import { useEffect, useRef, useState } from "react";
import type { Translate } from "./i18n";
import { useStore } from "./store";
import type { GamePreset, GraphicsInfo, GraphicsPlan, ProfileSupport, Settings } from "./types";

/**
 * The plan for `settings` (the ones on screen, which may not be saved yet), resolved against this PC.
 * Read again after every change, when the window gets focus (the player may have changed the monitor
 * meanwhile), and when setup or a Play changes what the profiles have. Only the newest answer counts.
 */
export function useGraphicsInfo(settings: Settings): GraphicsInfo | null {
  const backend = useStore((s) => s.backend);
  const profileReady = useStore((s) => s.status?.profileReady ?? false);
  const listVersion = useStore((s) => s.status?.modlistInstalledVersion ?? null);
  const gameRunning = useStore((s) => s.session?.gameRunning ?? false);
  const [info, setInfo] = useState<GraphicsInfo | null>(null);
  const [focusCount, setFocusCount] = useState(0);
  const request = useRef(0);

  useEffect(() => {
    const onFocus = () => setFocusCount((n) => n + 1);
    window.addEventListener("focus", onFocus);
    return () => window.removeEventListener("focus", onFocus);
  }, []);

  // `key` stands for the parts of `settings` the plan reads.
  const key = JSON.stringify([settings.display, settings.upscaling, settings.graphicsPreset]);
  useEffect(() => {
    if (!backend) return;
    const id = ++request.current;
    backend
      .graphicsInfo(settings)
      .then((next) => id === request.current && setInfo(next))
      .catch(() => id === request.current && setInfo(null));
  }, [backend, key, focusCount, profileReady, listVersion, gameRunning]);

  return info;
}

/** The installed list's profile: the one Play starts. */
export function listProfile(info: GraphicsInfo | null): ProfileSupport | undefined {
  return info?.profiles.find((p) => !p.candidate);
}

/** The preset the list uses now, when Play will switch it to another one. */
export function pendingPreset(info: GraphicsInfo | null): { from: GamePreset; to: GamePreset } | null {
  const applied = listProfile(info)?.appliedPreset;
  if (!info || !applied || applied === info.plan.preset) return null;
  return { from: applied, to: info.plan.preset };
}

/** "4K", "1440p", "1080p" for the usual 16:9 sizes; "3440×1440" for the others. */
export function resolutionLabel(width: number, height: number): string {
  if (Math.abs(width / height - 16 / 9) < 0.01) {
    if (height === 2160) return "4K";
    if (height === 1440 || height === 1080 || height === 720) return `${height}p`;
  }
  return `${width}×${height}`;
}

/** The upscaler and its quality: "DLSS Performance", "FSR Quality", "TAA". */
export function upscalerLabel(plan: GraphicsPlan, t: Translate): string {
  const method = t(`graphics.methods.${plan.method}`);
  return plan.quality ? `${method} ${t(`graphics.qualities.${plan.quality}`)}` : method;
}

/**
 * One line for the Ready screen: "Ultra · 4K · DLSS Performance · frame generation on · 144 FPS".
 * The upscaler and the frame rate only when the list has the mods that run them.
 */
export function summaryLine(info: GraphicsInfo, t: Translate): string {
  const { plan } = info;
  const profile = listProfile(info);
  const parts = [t(`options.presetNames.${plan.preset}`), resolutionLabel(plan.width, plan.height)];
  if (profile?.upscaling) {
    parts.push(upscalerLabel(plan, t));
    if (plan.frameGeneration) parts.push(t("game.values.frameGenOn"));
  }
  if (profile?.displayTweaks && plan.fpsLimit !== null) parts.push(t("game.values.fps", { n: plan.fpsLimit }));
  return parts.join(" · ");
}
