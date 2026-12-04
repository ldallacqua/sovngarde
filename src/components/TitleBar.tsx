// Frameless window chrome: brand, primary navigation, the update pill, readiness, language and
// window controls. Empty areas carry `data-tauri-drag-region` to move the window. Below 1280 px the
// navigation shows only the active tab's name, so the window controls stay on screen at the minimum width.

import clsx from "clsx";
import type { LucideIcon } from "lucide-react";
import { BrainCircuit, Gamepad2, Minus, Puzzle, Route, Settings2, SlidersHorizontal, Square, X } from "lucide-react";
import { AnimatePresence, motion } from "motion/react";
import type { ReactNode } from "react";
import { useT } from "@/lib/i18n";
import { STAGES, isStageComplete } from "@/lib/journey";
import { spring } from "@/lib/motion";
import { useStore, type View } from "@/lib/store";
import type { Language } from "@/lib/types";
import { Emblem } from "./Emblem";
import { UpdatePill } from "./Update";

const NAV: { id: View; icon: LucideIcon }[] = [
  { id: "journey", icon: Route },
  { id: "game", icon: Gamepad2 },
  { id: "studio", icon: SlidersHorizontal },
  { id: "mods", icon: Puzzle },
  { id: "bridge", icon: BrainCircuit },
  { id: "settings", icon: Settings2 },
];

export function TitleBar() {
  const t = useT();
  const view = useStore((s) => s.view);
  const setView = useStore((s) => s.setView);
  const backend = useStore((s) => s.backend);

  return (
    <header
      data-tauri-drag-region
      className="relative z-30 flex h-[58px] shrink-0 items-center gap-2 border-b border-white/[0.06] bg-ink-950/40 pl-4 backdrop-blur-xl 2xl:gap-3"
    >
      <div data-tauri-drag-region className="flex items-center gap-3 pr-2">
        <motion.div
          initial={{ scale: 0.6, rotate: -12, opacity: 0 }}
          animate={{ scale: 1, rotate: 0, opacity: 1 }}
          transition={{ type: "spring", stiffness: 260, damping: 16, delay: 0.1 }}
          className="drop-shadow-[0_4px_14px_rgb(233_196_106/0.35)]"
        >
          <Emblem size={30} />
        </motion.div>
        <div data-tauri-drag-region className="leading-none">
          <div data-tauri-drag-region className="text-gilded font-display text-[15px] font-bold tracking-[0.32em]">
            SOVNGARDE
          </div>
          <div data-tauri-drag-region className="mt-1 hidden text-[10.5px] tracking-[0.08em] whitespace-nowrap text-snow-400 2xl:block">
            {t("app.tagline")}
          </div>
        </div>
      </div>

      <nav className="ml-1 flex items-center gap-0.5 rounded-2xl border border-white/[0.07] bg-black/25 p-1 2xl:ml-3">
        {NAV.map(({ id, icon: Icon }) => {
          const active = view === id;
          return (
            <button
              key={id}
              type="button"
              onClick={() => setView(id)}
              title={t(`nav.${id}`)}
              aria-label={t(`nav.${id}`)}
              className={clsx(
                "relative flex h-8 items-center gap-2 rounded-xl text-[12.5px] font-medium whitespace-nowrap transition-colors duration-200",
                // Inactive tabs stay a little tighter up to 2xl, so Portuguese fits at 1280 with every pill.
                active ? "px-3 text-snow-50" : "px-2.5 text-snow-400 hover:text-snow-100 2xl:px-3",
              )}
            >
              {active && (
                <motion.span
                  layoutId="nav-pill"
                  transition={spring}
                  className="absolute inset-0 rounded-xl border border-white/10 bg-[linear-gradient(180deg,rgb(255_255_255/0.12),rgb(255_255_255/0.04))] shadow-[inset_0_1px_0_rgb(255_255_255/0.1),0_6px_18px_-8px_rgb(0_0_0/0.8)]"
                />
              )}
              {active && (
                <motion.span
                  layoutId="nav-glow"
                  transition={spring}
                  className="absolute inset-x-3 -bottom-[5px] h-px bg-gradient-to-r from-transparent via-gold-300 to-transparent"
                />
              )}
              <Icon className={clsx("relative size-[15px] transition-colors", active && "text-gold-300")} strokeWidth={2.1} />
              <span className={clsx("relative", !active && "max-xl:hidden")}>{t(`nav.${id}`)}</span>
            </button>
          );
        })}
      </nav>

      <div data-tauri-drag-region className="h-full flex-1" />

      <UpdatePill />
      <ReadinessPill />
      <LanguageToggle />

      <div className="flex h-full items-stretch">
        <WindowButton label={t("window.minimize")} onClick={() => void backend?.window.minimize()}>
          <Minus className="size-4" />
        </WindowButton>
        <WindowButton label={t("window.maximize")} onClick={() => void backend?.window.toggleMaximize()}>
          <Square className="size-3.5" />
        </WindowButton>
        <WindowButton label={t("window.close")} danger onClick={() => void backend?.window.close()}>
          <X className="size-4" />
        </WindowButton>
      </div>
    </header>
  );
}

function ReadinessPill() {
  const t = useT();
  const status = useStore((s) => s.status);
  const ack = useStore((s) => s.ack);
  const live = useStore((s) => s.liveStatus);
  const running = useStore((s) => s.running);
  const goToStage = useStore((s) => s.goToStage);
  const followLive = useStore((s) => s.followLive);
  const gameRunning = useStore((s) => s.session?.gameRunning === true);
  const testing = useStore((s) => s.gameTest.running || s.worldTest.running);
  if (!status) return null;
  const done = STAGES.filter((s) => isStageComplete(s.id, status, ack, live)).length;
  // A re-run of a finished setup is still "in progress" until it ends.
  const ready = isStageComplete("ready", status, ack, live) && !running;
  const playing = ready && gameRunning && !testing;
  const label = testing ? "testing" : playing ? "playing" : ready ? "ready" : "notReady";
  return (
    <motion.button
      type="button"
      layout
      onClick={() => (running ? followLive() : goToStage(ready ? "ready" : "welcome"))}
      whileHover={{ y: -1 }}
      whileTap={{ scale: 0.97 }}
      className={clsx(
        "flex h-8 shrink-0 items-center gap-2 rounded-full border px-3 text-[12px] font-medium whitespace-nowrap transition-colors duration-500",
        testing
          ? "border-frost-300/30 bg-frost-300/10 text-frost-200"
          : playing
            ? "border-moss-400/30 bg-moss-400/10 text-moss-300"
            : ready
            ? "border-gold-400/35 bg-gold-400/10 text-gold-100"
            : "border-white/10 bg-white/[0.04] text-snow-200",
      )}
    >
      <span className="relative flex size-2">
        {(ready || running) && (
          <span
            className={clsx(
              "absolute inset-0 animate-ping-soft rounded-full",
              testing ? "bg-frost-300" : playing ? "bg-moss-400" : ready ? "bg-gold-300" : "bg-aurora-teal",
            )}
          />
        )}
        <span
          className={clsx(
            "relative size-2 rounded-full",
            testing ? "bg-frost-300" : playing ? "bg-moss-400" : ready ? "bg-gold-300" : running ? "bg-aurora-teal" : "bg-snow-400",
          )}
        />
      </span>
      <AnimatePresence mode="wait" initial={false}>
        <motion.span key={label} initial={{ opacity: 0, y: 6 }} animate={{ opacity: 1, y: 0 }} exit={{ opacity: 0, y: -6 }}>
          {t(`status.${label}`)}
        </motion.span>
      </AnimatePresence>
      {!ready && (
        <span className="font-mono text-[11px] text-snow-400 tabular-nums">
          {done}/{STAGES.length}
        </span>
      )}
    </motion.button>
  );
}

function LanguageToggle() {
  const language = useStore((s) => s.language);
  const setLanguage = useStore((s) => s.setLanguage);
  const options: { value: Language; label: string }[] = [
    { value: "en-US", label: "EN" },
    { value: "pt-BR", label: "PT" },
  ];
  return (
    <div className="ml-1 flex h-8 items-center rounded-full border border-white/[0.08] bg-black/25 p-[3px]">
      {options.map((o) => {
        const active = language === o.value;
        return (
          <button
            key={o.value}
            type="button"
            title={o.value}
            onClick={() => void setLanguage(o.value)}
            className={clsx(
              "relative h-full rounded-full px-2.5 text-[11px] font-semibold tracking-wider transition-colors",
              active ? "text-ink-950" : "text-snow-400 hover:text-snow-100",
            )}
          >
            {active && (
              <motion.span layoutId="lang-pill" transition={spring} className="absolute inset-0 rounded-full bg-snow-100" />
            )}
            <span className="relative">{o.label}</span>
          </button>
        );
      })}
    </div>
  );
}

function WindowButton({
  children,
  onClick,
  label,
  danger,
}: {
  children: ReactNode;
  onClick: () => void;
  label: string;
  danger?: boolean;
}) {
  return (
    <button
      type="button"
      aria-label={label}
      onClick={onClick}
      className={clsx(
        "grid w-[46px] place-items-center text-snow-400 transition-colors duration-150",
        danger ? "hover:bg-[#e81123] hover:text-white" : "hover:bg-white/[0.07] hover:text-snow-50",
      )}
    >
      {children}
    </button>
  );
}
