// The Sovngarde emblem as the setup's living centerpiece. It rises in on open, a gold orbit circles it while
// work runs, a seal lands on it when the work ends (a check and a burst of embers, or an ember "!"), and it fades
// to stone once Sovngarde is uninstalled.

import { Check } from "lucide-react";
import { AnimatePresence, motion, useReducedMotion } from "motion/react";
import { useEffect, useState } from "react";
import { Emblem } from "@/components/Emblem";
import { bouncy } from "@/lib/motion";

export type CrestMood = "idle" | "working" | "ok" | "error" | "gone";

const EMBERS = ["#f6e3b0", "#e9c46a", "#d4a24c", "#8fdffb", "#5eead4", "#fbf1d6"];

export function Crest({ mood, size, y }: { mood: CrestMood; size: number; y: number }) {
  const reduced = useReducedMotion();
  const [burst, setBurst] = useState(0);
  useEffect(() => {
    if (mood === "ok") setBurst((b) => b + 1);
  }, [mood]);

  return (
    <motion.div
      aria-hidden
      className="pointer-events-none absolute top-0 left-1/2 z-10"
      initial={false}
      animate={{ y, width: size, height: size, x: -size / 2 }}
      transition={{ type: "spring", stiffness: 140, damping: 20, mass: 0.9 }}
    >
      <motion.div
        className="relative size-full"
        initial={reduced ? false : { scale: 0.4, rotate: -14, opacity: 0, filter: "blur(10px)" }}
        animate={{ scale: 1, rotate: 0, opacity: 1, filter: mood === "gone" ? "grayscale(1) brightness(0.7)" : "grayscale(0) brightness(1)" }}
        transition={{ type: "spring", stiffness: 170, damping: 15, delay: 0.1, filter: { duration: 1.2 } }}
      >
        {/* Warm glow behind the emblem */}
        <motion.div
          className="absolute -inset-[45%] rounded-full bg-[radial-gradient(closest-side,rgb(233_196_106/0.42),rgb(233_196_106/0.1)_55%,transparent)]"
          animate={
            reduced
              ? { opacity: mood === "gone" ? 0.15 : 0.8 }
              : {
                  opacity: mood === "gone" ? 0.12 : mood === "error" ? 0.35 : mood === "working" ? [0.75, 1, 0.75] : [0.55, 0.85, 0.55],
                  scale: mood === "working" ? [1, 1.12, 1] : [1, 1.05, 1],
                }
          }
          transition={{ duration: mood === "working" ? 1.6 : 4.2, repeat: Infinity, ease: "easeInOut" }}
        />
        {/* Ember-red wash on error */}
        <motion.div
          className="absolute -inset-[35%] rounded-full bg-[radial-gradient(closest-side,rgb(239_68_68/0.38),transparent)]"
          animate={{ opacity: mood === "error" ? 1 : 0 }}
          transition={{ duration: 0.8 }}
        />

        {/* The orbit while working */}
        <AnimatePresence>
          {mood === "working" && (
            <motion.div
              key="orbit"
              className="absolute -inset-[13%]"
              initial={{ opacity: 0, scale: 0.85 }}
              animate={{ opacity: 1, scale: 1 }}
              exit={{ opacity: 0, scale: 1.12 }}
              transition={bouncy}
            >
              <div
                className="size-full animate-spin-med rounded-full"
                style={{
                  background: "conic-gradient(from 0deg, transparent 0 58%, rgb(143 223 251 / 0.15) 70%, var(--color-gold-300) 94%, #fff 100%)",
                  mask: "radial-gradient(farthest-side, transparent calc(100% - 2.5px), #000 calc(100% - 2px))",
                  WebkitMask: "radial-gradient(farthest-side, transparent calc(100% - 2.5px), #000 calc(100% - 2px))",
                }}
              />
            </motion.div>
          )}
        </AnimatePresence>

        {/* Soft rings while idle */}
        {mood === "idle" && !reduced && (
          <>
            {[0, 1.3, 2.6].map((delay) => (
              <motion.div
                key={delay}
                className="absolute inset-[6%] rounded-[28%] border border-gold-300/40"
                initial={{ opacity: 0, scale: 1 }}
                animate={{ opacity: [0.32, 0], scale: [1, 1.75] }}
                transition={{ duration: 3.9, delay: 1.2 + delay, repeat: Infinity, ease: [0.15, 0.6, 0.3, 1] }}
              />
            ))}
          </>
        )}

        <motion.div
          className="relative size-full drop-shadow-[0_18px_40px_rgb(233_196_106/0.35)]"
          animate={reduced || mood !== "idle" ? { y: 0 } : { y: [0, -5, 0] }}
          transition={{ duration: 6, repeat: Infinity, ease: "easeInOut" }}
        >
          <Emblem size={size} animated={!reduced && mood !== "gone"} className="size-full" />
        </motion.div>

        {/* Burst on success */}
        {!reduced && burst > 0 && <Burst key={burst} />}

        {/* Seals */}
        <AnimatePresence>
          {mood === "ok" && (
            <motion.div
              key="ok"
              className="absolute -right-[6%] -bottom-[6%] grid size-[34%] place-items-center rounded-full bg-[linear-gradient(140deg,var(--color-gold-100),var(--color-gold-400)_55%,var(--color-gold-600))] text-ink-950 shadow-[0_0_0_4px_var(--color-ink-950),0_10px_24px_-6px_rgb(233_196_106/0.8)]"
              initial={{ scale: 0, rotate: -40 }}
              animate={{ scale: 1, rotate: 0 }}
              exit={{ scale: 0 }}
              transition={{ ...bouncy, delay: 0.25 }}
            >
              <Check className="size-[58%]" strokeWidth={3.2} />
            </motion.div>
          )}
          {mood === "error" && (
            <motion.div
              key="error"
              className="absolute -right-[6%] -bottom-[6%] grid size-[34%] place-items-center rounded-full bg-[linear-gradient(140deg,var(--color-ember-200),var(--color-ember-500))] font-display text-[min(22px,40%)] font-bold text-white shadow-[0_0_0_4px_var(--color-ink-950),0_10px_24px_-6px_rgb(239_68_68/0.7)]"
              initial={{ scale: 0 }}
              animate={{ scale: 1, x: reduced ? 0 : [0, -5, 5, -4, 4, 0] }}
              exit={{ scale: 0 }}
              transition={{ ...bouncy, delay: 0.2, x: { duration: 0.5, delay: 0.45 } }}
            >
              !
            </motion.div>
          )}
        </AnimatePresence>
      </motion.div>
    </motion.div>
  );
}

/** A ring and embers flying out from the emblem. */
function Burst() {
  const embers = Array.from({ length: 26 }, (_, i) => {
    const angle = (i / 26) * Math.PI * 2 + Math.random() * 0.4;
    const distance = 70 + Math.random() * 80;
    return { i, x: Math.cos(angle) * distance, y: Math.sin(angle) * distance, size: 3 + Math.random() * 5, color: EMBERS[i % EMBERS.length]! };
  });
  return (
    <>
      <motion.div
        className="absolute inset-0 rounded-[26%] border-2 border-gold-200"
        initial={{ scale: 1, opacity: 0.9 }}
        animate={{ scale: 2.6, opacity: 0 }}
        transition={{ duration: 1.1, ease: [0.1, 0.7, 0.3, 1] }}
      />
      {embers.map((e) => (
        <motion.span
          key={e.i}
          className="absolute top-1/2 left-1/2 rounded-full"
          style={{ width: e.size, height: e.size, marginLeft: -e.size / 2, marginTop: -e.size / 2, background: e.color, boxShadow: `0 0 10px ${e.color}` }}
          initial={{ x: 0, y: 0, scale: 1, opacity: 1 }}
          animate={{ x: e.x, y: e.y, scale: 0, opacity: 0 }}
          transition={{ duration: 0.9 + Math.random() * 0.6, delay: 0.15 + Math.random() * 0.12, ease: [0.1, 0.8, 0.3, 1] }}
        />
      ))}
    </>
  );
}
