import clsx from "clsx";
import { BrainCircuit, Check, FastForward, Play, Rocket, ShieldCheck, X } from "lucide-react";
import { AnimatePresence, motion } from "motion/react";
import { useState } from "react";
import { Button, SectionLabel, StageBlock } from "@/components/ui";
import { useT } from "@/lib/i18n";
import { remainingSteps } from "@/lib/journey";
import { EASE_OUT_EXPO, bouncy } from "@/lib/motion";
import { useStore } from "@/lib/store";
import { StageShell, useStage } from "./StageShell";

export function ReadyStage() {
  const t = useT();
  const { status, ack, live, state } = useStage("ready");
  const backend = useStore((s) => s.backend);
  const setView = useStore((s) => s.setView);
  const run = useStore((s) => s.run);
  const running = useStore((s) => s.running);
  const toast = useStore((s) => s.toast);
  const [launching, setLaunching] = useState(false);
  const ready = status.ready;

  const items = [
    { key: "stock", ok: status.stockGame?.isTargetVersion === true },
    { key: "mo2", ok: status.mo2Installed },
    { key: "skse", ok: status.skseInstalled },
    { key: "ini", ok: status.profileReady },
    { key: "nexus", ok: status.settings.nexus !== null, optional: true },
  ];

  const play = async () => {
    if (!backend) return;
    setLaunching(true);
    try {
      await backend.playGame();
    } catch (e) {
      toast("error", e instanceof Error ? e.message : String(e));
    } finally {
      setTimeout(() => setLaunching(false), 2500);
    }
  };

  const remaining = remainingSteps("welcome", status, ack, live).filter((s) => s !== "finalize");

  return (
    <StageShell id="ready" hideControls lead={ready ? t("ready.lead") : t("ready.notYet")}>
      <AnimatePresence mode="wait">
        {ready ? (
          <motion.div
            key="play"
            initial={{ opacity: 0, scale: 0.94 }}
            animate={{ opacity: 1, scale: 1 }}
            exit={{ opacity: 0, scale: 0.96 }}
            transition={{ duration: 0.7, ease: EASE_OUT_EXPO }}
            className="relative flex flex-col items-center gap-5 overflow-hidden rounded-3xl border border-gold-400/20 bg-[radial-gradient(120%_90%_at_50%_0%,rgb(233_196_106/0.16),transparent_60%)] px-8 py-10"
          >
            <Embers />
            <PlayButton launching={launching} onClick={() => void play()} label={launching ? t("ready.launching") : t("ready.play")} />
            <p className="relative text-[12.5px] text-snow-400">{t("ready.steam")}</p>
            <div className="relative flex gap-3">
              <Button variant="secondary" icon={Rocket} onClick={() => void backend?.openMo2()}>
                {t("ready.openMo2")}
              </Button>
              <Button variant="secondary" icon={BrainCircuit} onClick={() => setView("bridge")}>
                {t("ready.bridge")}
              </Button>
            </div>
          </motion.div>
        ) : (
          <motion.div key="notyet" initial={{ opacity: 0 }} animate={{ opacity: 1 }} exit={{ opacity: 0 }} className="flex gap-3">
            {remaining.length > 0 && (
              <Button variant="primary" size="lg" icon={FastForward} disabled={running} onClick={() => void run([...remaining, "finalize"])}>
                {t("common.runRemaining")}
              </Button>
            )}
            <Button variant="secondary" size="lg" icon={ShieldCheck} disabled={running} onClick={() => void run(["finalize"])}>
              {t("ready.check")}
            </Button>
          </motion.div>
        )}
      </AnimatePresence>

      <StageBlock className="p-6">
        <SectionLabel>{t("ready.checklist")}</SectionLabel>
        <ul className="mt-4 grid grid-cols-1 gap-2">
          {items.map((item, i) => (
            <motion.li
              key={item.key}
              initial={{ opacity: 0, x: -12 }}
              animate={{ opacity: 1, x: 0 }}
              transition={{ delay: 0.2 + i * 0.07, duration: 0.5, ease: EASE_OUT_EXPO }}
              className="flex items-center gap-3 rounded-xl px-2 py-2"
            >
              <motion.span
                initial={{ scale: 0 }}
                animate={{ scale: 1 }}
                transition={{ ...bouncy, delay: 0.35 + i * 0.07 }}
                className={clsx(
                  "grid size-7 place-items-center rounded-full",
                  item.ok
                    ? "bg-[linear-gradient(180deg,var(--color-gold-200),var(--color-gold-500))] text-ink-950 shadow-[0_0_16px_-2px_rgb(233_196_106/0.6)]"
                    : "border border-white/12 bg-white/[0.03] text-snow-500",
                )}
              >
                {item.ok ? <Check className="size-4" strokeWidth={3} /> : <X className="size-3.5" />}
              </motion.span>
              <span className={clsx("text-[14px]", item.ok ? "text-snow-50" : "text-snow-400")}>{t(`ready.items.${item.key}`)}</span>
              {item.optional && <span className="text-[11.5px] text-snow-500">· {t("status.optional")}</span>}
            </motion.li>
          ))}
        </ul>
        {state === "done" && (
          <div className="mt-4 border-t border-white/[0.06] pt-4">
            <Button variant="ghost" size="sm" icon={ShieldCheck} disabled={running} onClick={() => void run(["finalize"])}>
              {t("ready.check")}
            </Button>
          </div>
        )}
      </StageBlock>
    </StageShell>
  );
}

function PlayButton({ onClick, label, launching }: { onClick: () => void; label: string; launching: boolean }) {
  return (
    <motion.button
      type="button"
      onClick={onClick}
      disabled={launching}
      initial={{ scale: 0.8, opacity: 0 }}
      animate={{ scale: 1, opacity: 1 }}
      whileHover={{ scale: 1.04 }}
      whileTap={{ scale: 0.96 }}
      transition={bouncy}
      className="group relative isolate rounded-[26px] p-[2px]"
    >
      <span className="absolute inset-0 -z-10 overflow-hidden rounded-[26px]">
        <span className="absolute inset-[-60%] animate-spin-med bg-[conic-gradient(from_0deg,var(--color-gold-100),var(--color-gold-600),var(--color-frost-300),var(--color-gold-500),var(--color-gold-100))]" />
      </span>
      <span className="absolute -inset-6 -z-20 animate-breathe rounded-[40px] bg-gold-400/35 blur-3xl" />
      <span className="relative flex h-[76px] items-center gap-4 overflow-hidden rounded-[24px] bg-[linear-gradient(180deg,var(--color-gold-200),var(--color-gold-400)_50%,var(--color-gold-600))] px-12 text-ink-950 shadow-[inset_0_2px_0_rgb(255_255_255/0.6),inset_0_-3px_0_rgb(0_0_0/0.2)]">
        <span className="pointer-events-none absolute inset-y-0 left-0 w-1/3 animate-sheen bg-gradient-to-r from-transparent via-white/70 to-transparent" />
        <motion.span animate={launching ? { x: [0, 6, 0] } : {}} transition={{ repeat: Infinity, duration: 0.6 }}>
          <Play className="size-8 fill-ink-950" strokeWidth={1.5} />
        </motion.span>
        <span className="font-display text-[26px] font-bold tracking-[0.08em]">{label}</span>
      </span>
    </motion.button>
  );
}

/** Golden sparks rising from the hall of Sovngarde. */
function Embers() {
  const sparks = Array.from({ length: 18 }, (_, i) => i);
  return (
    <div aria-hidden className="pointer-events-none absolute inset-0 overflow-hidden">
      {sparks.map((i) => {
        const left = (i * 53) % 100;
        const size = 2 + ((i * 7) % 3);
        return (
          <motion.span
            key={i}
            className="absolute bottom-0 rounded-full bg-gold-200 shadow-[0_0_8px_#e9c46a]"
            style={{ left: `${left}%`, width: size, height: size }}
            initial={{ y: 20, opacity: 0 }}
            animate={{ y: [-10, -260], x: [0, (i % 2 ? 1 : -1) * 24], opacity: [0, 0.9, 0] }}
            transition={{ duration: 4 + (i % 5), repeat: Infinity, delay: (i * 0.37) % 4, ease: "easeOut" }}
          />
        );
      })}
    </div>
  );
}
