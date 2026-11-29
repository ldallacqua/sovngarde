// Shared motion language. Keep durations and springs here so the whole app
// moves with one rhythm: quick, weighty springs for UI, slow eases for ambience.

import type { Transition, Variants } from "motion/react";

export const EASE_OUT_EXPO = [0.16, 1, 0.3, 1] as const;
export const EASE_IN_OUT = [0.65, 0, 0.35, 1] as const;

export const spring: Transition = { type: "spring", stiffness: 420, damping: 34, mass: 0.7 };
export const softSpring: Transition = { type: "spring", stiffness: 170, damping: 24, mass: 0.9 };
export const bouncy: Transition = { type: "spring", stiffness: 520, damping: 18, mass: 0.6 };

export const stagger = (each = 0.06, delay = 0): Variants => ({
  hidden: {},
  show: { transition: { staggerChildren: each, delayChildren: delay } },
});

export const fadeUp: Variants = {
  hidden: { opacity: 0, y: 16, filter: "blur(6px)" },
  show: { opacity: 1, y: 0, filter: "blur(0px)", transition: { duration: 0.7, ease: EASE_OUT_EXPO } },
};

export const fadeIn: Variants = {
  hidden: { opacity: 0 },
  show: { opacity: 1, transition: { duration: 0.5, ease: EASE_OUT_EXPO } },
};

export const popIn: Variants = {
  hidden: { opacity: 0, scale: 0.85 },
  show: { opacity: 1, scale: 1, transition: bouncy },
};

/** Direction-aware page transition for the journey (custom = +1 forward, -1 back). */
export const stagePage: Variants = {
  enter: (dir: number) => ({ opacity: 0, y: 36 * dir, filter: "blur(10px)", scale: 0.985 }),
  center: {
    opacity: 1,
    y: 0,
    filter: "blur(0px)",
    scale: 1,
    transition: { duration: 0.65, ease: EASE_OUT_EXPO, staggerChildren: 0.055, delayChildren: 0.08 },
  },
  exit: (dir: number) => ({
    opacity: 0,
    y: -28 * dir,
    filter: "blur(8px)",
    scale: 0.99,
    transition: { duration: 0.28, ease: EASE_IN_OUT },
  }),
};

/** Child of `stagePage` — inherits the stagger. */
export const stageItem: Variants = {
  enter: { opacity: 0, y: 14, filter: "blur(4px)" },
  center: { opacity: 1, y: 0, filter: "blur(0px)", transition: { duration: 0.6, ease: EASE_OUT_EXPO } },
  exit: { opacity: 0 },
};

export const viewPage: Variants = {
  enter: { opacity: 0, y: 18, filter: "blur(8px)" },
  center: {
    opacity: 1,
    y: 0,
    filter: "blur(0px)",
    transition: { duration: 0.6, ease: EASE_OUT_EXPO, staggerChildren: 0.05, delayChildren: 0.05 },
  },
  exit: { opacity: 0, y: -10, filter: "blur(6px)", transition: { duration: 0.22, ease: EASE_IN_OUT } },
};

/** For lists inside a stage: staggers `stageItem` children when the stage enters. */
export const listStagger: Variants = {
  enter: {},
  center: { transition: { staggerChildren: 0.07, delayChildren: 0.12 } },
};
