// Asked when the window is closed while Skyrim runs through Mod Organizer 2: closing MO2
// under the game would take its mods away, so Sovngarde either stays or minimizes
// and closes MO2 once the game has quit (src-tauri `quit_after_game`). Back in the window,
// QuitPendingBar says so and can cancel it.

import { Gamepad2, LogOut, PanelTopOpen } from "lucide-react";
import { AnimatePresence, motion } from "motion/react";
import { useEffect, useId, useRef, useState, type KeyboardEvent } from "react";
import { Button } from "@/components/ui";
import { useT } from "@/lib/i18n";
import { EASE_OUT_EXPO, spring } from "@/lib/motion";
import { useStore } from "@/lib/store";

export function ClosePrompt() {
  const t = useT();
  const open = useStore((s) => s.closePrompt);
  const quitAfterGame = useStore((s) => s.quitAfterGame);
  const setClosePrompt = useStore((s) => s.setClosePrompt);
  const toast = useStore((s) => s.toast);
  const [leaving, setLeaving] = useState(false);
  const dialog = useRef<HTMLDivElement>(null);
  const titleId = useId();
  const bodyId = useId();

  const stay = () => {
    if (!leaving) setClosePrompt(false);
  };

  const closeLater = async () => {
    setLeaving(true);
    try {
      await quitAfterGame();
    } catch (e) {
      toast("error", e instanceof Error ? e.message : String(e));
    } finally {
      setLeaving(false);
    }
  };

  // Return focus to where it was once the prompt goes away.
  useEffect(() => {
    if (!open) return;
    const before = document.activeElement as HTMLElement | null;
    return () => before?.focus?.();
  }, [open]);

  // Escape keeps Sovngarde open; Tab stays inside the prompt.
  const onKeyDown = (event: KeyboardEvent<HTMLDivElement>) => {
    if (event.key === "Escape") {
      event.preventDefault();
      stay();
      return;
    }
    if (event.key !== "Tab" || !dialog.current) return;
    const focusable = Array.from(dialog.current.querySelectorAll<HTMLElement>("button:not(:disabled)"));
    if (focusable.length === 0) return;
    const first = focusable[0]!;
    const last = focusable[focusable.length - 1]!;
    if (event.shiftKey && document.activeElement === first) {
      event.preventDefault();
      last.focus();
    } else if (!event.shiftKey && document.activeElement === last) {
      event.preventDefault();
      first.focus();
    }
  };

  return (
    <AnimatePresence>
      {open && (
        <motion.div
          key="close-prompt"
          className="fixed inset-0 z-40 grid place-items-center p-6"
          initial={{ opacity: 0 }}
          animate={{ opacity: 1 }}
          exit={{ opacity: 0, transition: { duration: 0.2 } }}
          transition={{ duration: 0.3 }}
        >
          <div aria-hidden className="absolute inset-0 bg-ink-950/70 backdrop-blur-[6px]" onClick={stay} />
          <motion.div
            ref={dialog}
            role="alertdialog"
            aria-modal="true"
            aria-labelledby={titleId}
            aria-describedby={bodyId}
            onKeyDown={onKeyDown}
            initial={{ opacity: 0, y: 18, scale: 0.96, filter: "blur(6px)" }}
            animate={{ opacity: 1, y: 0, scale: 1, filter: "blur(0px)" }}
            exit={{ opacity: 0, y: 8, scale: 0.98, filter: "blur(4px)", transition: { duration: 0.18 } }}
            transition={{ duration: 0.5, ease: EASE_OUT_EXPO }}
            className="glass-strong relative flex w-full max-w-[540px] flex-col gap-5 overflow-hidden rounded-3xl p-7"
          >
            <span
              aria-hidden
              className="pointer-events-none absolute inset-x-0 top-0 h-32 bg-[radial-gradient(70%_100%_at_50%_0%,rgb(233_196_106/0.14),transparent)]"
            />
            <div className="relative flex items-start gap-4">
              <motion.span
                initial={{ scale: 0.6, rotate: -12 }}
                animate={{ scale: 1, rotate: 0 }}
                transition={{ ...spring, delay: 0.08 }}
                className="relative grid size-11 shrink-0 place-items-center rounded-2xl bg-gold-400/12 text-gold-200"
              >
                <Gamepad2 className="size-5.5" strokeWidth={1.9} />
                <span className="absolute -top-0.5 -right-0.5 flex size-3">
                  <span className="absolute inset-0 animate-ping-soft rounded-full bg-moss-400/70" />
                  <span className="relative size-3 rounded-full border-2 border-ink-900 bg-moss-400" />
                </span>
              </motion.span>
              <div className="flex min-w-0 flex-col gap-2 pt-0.5">
                <h2 id={titleId} className="font-display text-[19px] font-semibold tracking-[0.02em] text-snow-50">
                  {t("close.title")}
                </h2>
                <p id={bodyId} className="text-[13.5px] leading-relaxed text-snow-300">
                  {t("close.body")}
                </p>
              </div>
            </div>
            <div className="relative flex flex-wrap justify-end gap-2.5">
              <Button variant="secondary" onClick={stay} disabled={leaving}>
                {t("close.stay")}
              </Button>
              <Button variant="primary" icon={LogOut} loading={leaving} autoFocus onClick={() => void closeLater()}>
                {t("close.later")}
              </Button>
            </div>
          </motion.div>
        </motion.div>
      )}
    </AnimatePresence>
  );
}

/** Shown after "Close when I quit the game" if the player comes back to the window. */
export function QuitPendingBar() {
  const t = useT();
  const pending = useStore((s) => s.quitPending);
  // Centred on the stage pane, right of the journey rail (268 px) when it shows.
  const left = useStore((s) => (s.view === "journey" ? "calc(50% + 134px)" : "50%"));
  const cancelQuit = useStore((s) => s.cancelQuit);
  const toast = useStore((s) => s.toast);
  const [busy, setBusy] = useState(false);

  const keepOpen = async () => {
    setBusy(true);
    try {
      await cancelQuit();
    } catch (e) {
      toast("error", e instanceof Error ? e.message : String(e));
    } finally {
      setBusy(false);
    }
  };

  return (
    <AnimatePresence>
      {pending && (
        <motion.div
          key="quit-pending"
          role="status"
          style={{ left }}
          initial={{ opacity: 0, y: 14, scale: 0.97, filter: "blur(6px)" }}
          animate={{ opacity: 1, y: 0, scale: 1, filter: "blur(0px)" }}
          exit={{ opacity: 0, y: 10, scale: 0.98, filter: "blur(4px)", transition: { duration: 0.2 } }}
          transition={{ duration: 0.5, ease: EASE_OUT_EXPO }}
          className="fixed bottom-6 z-30 flex max-w-[calc(100vw-48px)] -translate-x-1/2 items-center gap-3 rounded-2xl border border-white/[0.1] bg-ink-900/[0.97] py-2 pr-2 pl-3.5 shadow-[inset_0_1px_0_rgb(255_255_255/0.07),0_18px_50px_-12px_rgb(0_0_0/0.85),0_0_0_6px_rgb(5_7_11/0.35)]"
        >
          <span className="grid size-8 shrink-0 place-items-center rounded-xl bg-gold-400/12 text-gold-200">
            <LogOut className="size-4" />
          </span>
          <p className="text-[13px] leading-snug whitespace-nowrap text-snow-100">{t("close.pending")}</p>
          <Button variant="secondary" size="sm" icon={PanelTopOpen} loading={busy} onClick={() => void keepOpen()}>
            {t("close.keepOpen")}
          </Button>
        </motion.div>
      )}
    </AnimatePresence>
  );
}
