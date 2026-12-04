// Window layout: living backdrop, title bar and the active view. Live feedback
// for a run lives inside each journey stage. A short splash covers the first
// status load.

import { FlaskConical, RefreshCw, TriangleAlert } from "lucide-react";
import { AnimatePresence, MotionConfig, motion } from "motion/react";
import { useEffect, useState, type ComponentType } from "react";
import { Background } from "@/components/Background";
import { ClosePrompt, QuitPendingBar } from "@/components/ClosePrompt";
import { Emblem } from "@/components/Emblem";
import { TitleBar } from "@/components/TitleBar";
import { Toasts } from "@/components/Toasts";
import { UpdateDialog } from "@/components/Update";
import { Button } from "@/components/ui";
import { useT } from "@/lib/i18n";
import { EASE_OUT_EXPO, viewPage } from "@/lib/motion";
import { useStore, type View } from "@/lib/store";
import { BridgeView } from "@/views/BridgeView";
import { GameView } from "@/views/GameView";
import { IniStudioView } from "@/views/IniStudioView";
import { JourneyView } from "@/views/JourneyView";
import { ModsView } from "@/views/ModsView";
import { SettingsView } from "@/views/SettingsView";

const VIEWS: Record<Exclude<View, "journey">, ComponentType> = {
  game: GameView,
  studio: IniStudioView,
  mods: ModsView,
  bridge: BridgeView,
  settings: SettingsView,
};

const SPLASH_MIN_MS = 1400;

let booted = false;

export function App() {
  const status = useStore((s) => s.status);
  const bootError = useStore((s) => s.bootError);
  const [minElapsed, setMinElapsed] = useState(false);

  useEffect(() => {
    if (!booted) {
      booted = true;
      void useStore.getState().init();
    }
    const timer = setTimeout(() => setMinElapsed(true), SPLASH_MIN_MS);
    return () => clearTimeout(timer);
  }, []);

  const showApp = status !== null && minElapsed;

  return (
    <MotionConfig reducedMotion="user">
      <Background />
      <div className="relative flex h-screen flex-col overflow-hidden text-snow-100">
        <AnimatePresence mode="wait">
          {bootError ? (
            <BootError key="error" message={bootError} />
          ) : showApp ? (
            <motion.div
              key="app"
              className="flex min-h-0 flex-1 flex-col"
              initial={{ opacity: 0 }}
              animate={{ opacity: 1 }}
              transition={{ duration: 0.6 }}
            >
              <TitleBar />
              <div className="flex min-h-0 flex-1">
                <main className="relative min-w-0 flex-1">
                  <Views />
                  <MockBadge />
                </main>
              </div>
            </motion.div>
          ) : (
            <Splash key="splash" />
          )}
        </AnimatePresence>
        {showApp && <QuitPendingBar />}
        <ClosePrompt />
        {showApp && <UpdateDialog />}
        <Toasts />
      </div>
    </MotionConfig>
  );
}

function Views() {
  const view = useStore((s) => s.view);
  const Current = view === "journey" ? null : VIEWS[view];
  return (
    <AnimatePresence mode="wait">
      {Current ? (
        <motion.div key={view} data-view={view} className="absolute inset-0">
          <Current />
        </motion.div>
      ) : (
        <motion.div key="journey" variants={viewPage} initial="enter" animate="center" exit="exit" className="absolute inset-0">
          <JourneyView />
        </motion.div>
      )}
    </AnimatePresence>
  );
}

/** Says "this is the browser preview" for a few seconds, then folds into an icon. */
function MockBadge() {
  const t = useT();
  const isMock = useStore((s) => s.backend?.isMock === true);
  const scenario = useStore((s) => s.backend?.preview !== undefined);
  const [expanded, setExpanded] = useState(true);
  const [hover, setHover] = useState(false);

  useEffect(() => {
    const timer = setTimeout(() => setExpanded(false), 6000);
    return () => clearTimeout(timer);
  }, []);

  if (!isMock) return null;
  const open = (!scenario && expanded) || hover;
  return (
    <motion.div
      layout
      title={t("app.mockBanner")}
      onHoverStart={() => setHover(true)}
      onHoverEnd={() => setHover(false)}
      initial={{ opacity: 0, y: 10 }}
      animate={{ opacity: 1, y: 0 }}
      transition={{ delay: 1, duration: 0.6, ease: EASE_OUT_EXPO, layout: { type: "spring", stiffness: 380, damping: 32 } }}
      style={{ borderRadius: 999 }}
      className="absolute right-4 bottom-4 z-20 flex h-8 items-center gap-2 overflow-hidden border border-aurora-violet/30 bg-ink-950/75 px-2.5 text-[11.5px] whitespace-nowrap text-violet-200 shadow-[0_8px_30px_-10px_rgb(155_135_245/0.5)] backdrop-blur-md"
    >
      <motion.span layout="position">
        <FlaskConical className="size-3.5" />
      </motion.span>
      <AnimatePresence initial={false}>
        {open && (
          <motion.span
            key="text"
            initial={{ opacity: 0, filter: "blur(4px)" }}
            animate={{ opacity: 1, filter: "blur(0px)" }}
            exit={{ opacity: 0, filter: "blur(4px)" }}
            transition={{ duration: 0.25 }}
            className="pr-1"
          >
            {t("app.mockBanner")}
          </motion.span>
        )}
      </AnimatePresence>
    </motion.div>
  );
}

const WORD = "SOVNGARDE".split("");

function Splash() {
  const t = useT();
  return (
    <motion.div
      data-tauri-drag-region
      className="flex flex-1 flex-col items-center justify-center gap-7"
      exit={{ opacity: 0, scale: 1.04, filter: "blur(8px)" }}
      transition={{ duration: 0.55, ease: EASE_OUT_EXPO }}
    >
      <motion.div
        className="relative"
        initial={{ scale: 0.6, opacity: 0, rotate: -20 }}
        animate={{ scale: 1, opacity: 1, rotate: 0 }}
        transition={{ type: "spring", stiffness: 160, damping: 16 }}
      >
        <span className="absolute -inset-10 animate-breathe rounded-full bg-gold-400/20 blur-3xl" />
        <span className="absolute -inset-5 animate-spin-slow rounded-full border border-dashed border-gold-300/25" />
        <Emblem size={104} />
      </motion.div>
      <div className="flex flex-col items-center gap-3">
        <div className="flex font-display text-[34px] font-semibold tracking-[0.32em]">
          {WORD.map((ch, i) => (
            <motion.span
              key={i}
              className="text-gilded"
              initial={{ opacity: 0, y: 14, filter: "blur(8px)" }}
              animate={{ opacity: 1, y: 0, filter: "blur(0px)" }}
              transition={{ delay: 0.25 + i * 0.06, duration: 0.8, ease: EASE_OUT_EXPO }}
            >
              {ch}
            </motion.span>
          ))}
        </div>
        <motion.p
          className="text-[13px] tracking-[0.18em] text-snow-400 uppercase"
          initial={{ opacity: 0 }}
          animate={{ opacity: 1 }}
          transition={{ delay: 0.95, duration: 0.8 }}
        >
          {t("app.tagline")}
        </motion.p>
      </div>
      <motion.div
        className="h-[2px] w-44 overflow-hidden rounded-full bg-white/[0.06]"
        initial={{ opacity: 0 }}
        animate={{ opacity: 1 }}
        transition={{ delay: 0.6 }}
      >
        <span className="shimmer-bar block h-full w-full" />
      </motion.div>
    </motion.div>
  );
}

function BootError({ message }: { message: string }) {
  const t = useT();
  return (
    <motion.div
      data-tauri-drag-region
      className="flex flex-1 items-center justify-center p-10"
      initial={{ opacity: 0, y: 16 }}
      animate={{ opacity: 1, y: 0 }}
      exit={{ opacity: 0 }}
      transition={{ duration: 0.6, ease: EASE_OUT_EXPO }}
    >
      <div className="glass-strong flex max-w-lg flex-col items-center gap-5 rounded-3xl p-10 text-center">
        <div className="relative">
          <Emblem size={64} animated={false} />
          <span className="absolute -right-2 -bottom-2 grid size-7 place-items-center rounded-full bg-ember-500 text-ink-950">
            <TriangleAlert className="size-4" />
          </span>
        </div>
        <p className="selectable font-mono text-[12.5px] leading-relaxed break-words text-ember-200">{message}</p>
        <Button variant="secondary" icon={RefreshCw} onClick={() => window.location.reload()}>
          {t("common.retry")}
        </Button>
      </div>
    </motion.div>
  );
}
