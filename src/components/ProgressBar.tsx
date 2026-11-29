import clsx from "clsx";
import { motion, useReducedMotion, useSpring, useTransform } from "motion/react";
import { useEffect } from "react";

type Tone = "gold" | "frost" | "teal" | "ember";

const fills: Record<Tone, string> = {
  gold: "from-gold-600 via-gold-400 to-gold-100",
  frost: "from-frost-600 via-frost-400 to-frost-100",
  teal: "from-teal-700 via-aurora-teal to-aurora-green",
  ember: "from-ember-500 via-ember-400 to-ember-300",
};
const heads: Record<Tone, string> = {
  gold: "bg-gold-100",
  frost: "bg-frost-100",
  teal: "bg-aurora-green",
  ember: "bg-ember-300",
};

/** Spring-smoothed progress with a shimmering fill and a glowing head.
 *  `fraction === null` while `active` renders an indeterminate sweep. */
export function ProgressBar({
  fraction,
  active = false,
  tone = "gold",
  size = "md",
  className,
  label,
}: {
  fraction: number | null;
  active?: boolean;
  tone?: Tone;
  size?: "sm" | "md" | "lg";
  className?: string;
  label?: string;
}) {
  const reducedMotion = useReducedMotion();
  const value = useSpring(fraction ?? 0, { stiffness: 70, damping: 20, mass: 0.8 });
  const width = useTransform(value, (v) => `${Math.max(0, Math.min(1, v)) * 100}%`);

  useEffect(() => {
    value.set(fraction ?? 0);
  }, [fraction, value]);

  const height = size === "sm" ? "h-1" : size === "lg" ? "h-2.5" : "h-1.5";
  const indeterminate = fraction == null && active;
  const displayedWidth = reducedMotion ? `${Math.max(0, Math.min(1, fraction ?? 0)) * 100}%` : width;

  return (
    <div
      className={clsx("relative w-full overflow-hidden rounded-full bg-white/[0.08]", height, className)}
      role={label ? "progressbar" : undefined}
      aria-label={label}
      aria-valuenow={label && fraction !== null ? Math.round(Math.max(0, Math.min(1, fraction)) * 100) : undefined}
    >
      <div className="absolute inset-0 overflow-hidden rounded-full">
        {indeterminate && reducedMotion ? (
          <div className="absolute inset-0 bg-[repeating-linear-gradient(135deg,transparent_0_5px,currentColor_5px_8px)] text-frost-300/65" />
        ) : indeterminate ? (
          <motion.div
            className={clsx("absolute inset-y-0 w-2/5 rounded-full bg-gradient-to-r", fills[tone])}
            initial={{ x: "-110%" }}
            animate={{ x: ["-110%", "260%"] }}
            transition={{ duration: 1.5, repeat: Infinity, ease: [0.65, 0, 0.35, 1] }}
          />
        ) : (
          <motion.div className={clsx("relative h-full rounded-full bg-gradient-to-r", fills[tone])} style={{ width: displayedWidth }}>
            {active && <div className="shimmer-bar absolute inset-0 rounded-full opacity-70" />}
          </motion.div>
        )}
      </div>
      {!indeterminate && active && (
        <motion.div className="pointer-events-none absolute inset-y-0 left-0" style={{ width: displayedWidth }}>
          <div
            className={clsx(
              "absolute top-1/2 right-0 size-3 translate-x-1/2 -translate-y-1/2 rounded-full blur-[5px]",
              heads[tone],
            )}
          />
        </motion.div>
      )}
    </div>
  );
}

/** Circular progress ring (used for the journey summary). */
export function ProgressRing({ value, size = 44, stroke = 3.5 }: { value: number; size?: number; stroke?: number }) {
  const r = (size - stroke) / 2;
  const c = 2 * Math.PI * r;
  const spring = useSpring(value, { stiffness: 60, damping: 18 });
  const offset = useTransform(spring, (v) => c * (1 - Math.max(0, Math.min(1, v))));
  useEffect(() => {
    spring.set(value);
  }, [spring, value]);
  return (
    <svg width={size} height={size} className="-rotate-90">
      <defs>
        <linearGradient id="ring-gold" x1="0" y1="0" x2="1" y2="1">
          <stop offset="0" stopColor="#f6e3b0" />
          <stop offset="1" stopColor="#d4a24c" />
        </linearGradient>
      </defs>
      <circle cx={size / 2} cy={size / 2} r={r} fill="none" stroke="rgb(255 255 255 / 0.08)" strokeWidth={stroke} />
      <motion.circle
        cx={size / 2}
        cy={size / 2}
        r={r}
        fill="none"
        stroke="url(#ring-gold)"
        strokeWidth={stroke}
        strokeLinecap="round"
        strokeDasharray={c}
        style={{ strokeDashoffset: offset }}
      />
    </svg>
  );
}
