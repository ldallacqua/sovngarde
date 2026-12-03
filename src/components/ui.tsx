// Design-system primitives. Everything interactive has a tactile response
// (hover lift, press squash, spring-driven state changes).

import clsx from "clsx";
import type { LucideIcon } from "lucide-react";
import { Check, Copy, LoaderCircle } from "lucide-react";
import { AnimatePresence, motion, useSpring, useTransform, type HTMLMotionProps } from "motion/react";
import { useEffect, useId, useState, type ReactNode } from "react";
import { copyText } from "@/lib/format";
import { useT } from "@/lib/i18n";
import { spring, stageItem } from "@/lib/motion";
import { useStore } from "@/lib/store";

/* ───────────── Button ───────────── */

type ButtonVariant = "primary" | "secondary" | "ghost" | "danger" | "frost";
type ButtonSize = "sm" | "md" | "lg" | "xl";

export interface ButtonProps extends Omit<HTMLMotionProps<"button">, "children"> {
  variant?: ButtonVariant;
  size?: ButtonSize;
  icon?: LucideIcon;
  trailingIcon?: LucideIcon;
  loading?: boolean;
  children?: ReactNode;
}

const buttonBase =
  "group relative inline-flex select-none items-center justify-center gap-2 overflow-hidden whitespace-nowrap font-medium tracking-wide outline-none transition-[color,background,box-shadow,opacity] duration-300 disabled:opacity-45";

const buttonVariants: Record<ButtonVariant, string> = {
  primary:
    "text-ink-950 bg-[linear-gradient(180deg,var(--color-gold-200),var(--color-gold-400)_45%,var(--color-gold-500))] shadow-[inset_0_1px_0_rgb(255_255_255/0.55),inset_0_-2px_0_rgb(0_0_0/0.18),0_10px_30px_-10px_color-mix(in_oklab,var(--color-gold-400)_70%,transparent)] hover:shadow-[inset_0_1px_0_rgb(255_255_255/0.6),inset_0_-2px_0_rgb(0_0_0/0.18),0_16px_44px_-10px_color-mix(in_oklab,var(--color-gold-400)_90%,transparent)]",
  frost:
    "text-ink-950 bg-[linear-gradient(180deg,var(--color-frost-200),var(--color-frost-400)_55%,var(--color-frost-500))] shadow-[inset_0_1px_0_rgb(255_255_255/0.6),0_10px_30px_-12px_color-mix(in_oklab,var(--color-frost-400)_80%,transparent)]",
  secondary:
    "text-snow-100 bg-white/[0.06] border border-white/10 hover:bg-white/[0.1] hover:border-white/20 shadow-[inset_0_1px_0_rgb(255_255_255/0.06)]",
  ghost: "text-snow-300 hover:text-snow-50 hover:bg-white/[0.06]",
  danger: "text-ember-300 bg-ember-500/10 border border-ember-400/25 hover:bg-ember-500/20",
};

const buttonSizes: Record<ButtonSize, string> = {
  sm: "h-8 rounded-lg px-3 text-[12.5px]",
  md: "h-10 rounded-xl px-4 text-[13.5px]",
  lg: "h-12 rounded-xl px-6 text-[14.5px]",
  xl: "h-14 rounded-2xl px-8 text-[15.5px]",
};

export function Button({
  variant = "secondary",
  size = "md",
  icon: Icon,
  trailingIcon: Trailing,
  loading,
  className,
  children,
  disabled,
  ...rest
}: ButtonProps) {
  const isDisabled = disabled || loading;
  return (
    <motion.button
      type="button"
      whileHover={isDisabled ? undefined : { y: -1.5, scale: 1.015 }}
      whileTap={isDisabled ? undefined : { scale: 0.965, y: 0 }}
      transition={spring}
      disabled={isDisabled}
      className={clsx(buttonBase, buttonVariants[variant], buttonSizes[size], className)}
      {...rest}
    >
      {(variant === "primary" || variant === "frost") && (
        <span
          aria-hidden
          className="pointer-events-none absolute inset-y-0 left-0 w-1/3 bg-gradient-to-r from-transparent via-white/60 to-transparent opacity-0 transition-opacity duration-300 group-hover:animate-sheen group-hover:opacity-100"
        />
      )}
      <AnimatePresence mode="popLayout" initial={false}>
        {loading ? (
          <motion.span key="spin" initial={{ opacity: 0, scale: 0.4 }} animate={{ opacity: 1, scale: 1 }} exit={{ opacity: 0, scale: 0.4 }}>
            <LoaderCircle className="size-4 animate-spin" />
          </motion.span>
        ) : Icon ? (
          <motion.span key="icon" initial={{ opacity: 0, scale: 0.4 }} animate={{ opacity: 1, scale: 1 }} exit={{ opacity: 0, scale: 0.4 }}>
            <Icon className={clsx(size === "xl" || size === "lg" ? "size-[18px]" : "size-4")} strokeWidth={2.1} />
          </motion.span>
        ) : null}
      </AnimatePresence>
      {children != null && <span className="relative">{children}</span>}
      {Trailing && (
        <Trailing className="size-4 transition-transform duration-300 group-hover:translate-x-0.5" strokeWidth={2.1} />
      )}
    </motion.button>
  );
}

/* ───────────── Card ───────────── */

export function Card({
  className,
  children,
  glow,
  strong,
  ...rest
}: HTMLMotionProps<"div"> & { glow?: "gold" | "frost" | "teal" | "ember" | null; strong?: boolean }) {
  return (
    <motion.div
      className={clsx(
        "relative rounded-2xl",
        strong ? "glass-strong" : "glass",
        glow === "gold" && "shadow-[0_0_0_1px_color-mix(in_oklab,var(--color-gold-400)_28%,transparent),0_30px_80px_-30px_color-mix(in_oklab,var(--color-gold-500)_45%,transparent)]",
        glow === "frost" && "shadow-[0_0_0_1px_color-mix(in_oklab,var(--color-frost-400)_28%,transparent),0_30px_80px_-30px_color-mix(in_oklab,var(--color-frost-500)_45%,transparent)]",
        glow === "teal" && "shadow-[0_0_0_1px_color-mix(in_oklab,var(--color-aurora-teal)_30%,transparent),0_30px_80px_-30px_color-mix(in_oklab,var(--color-aurora-teal)_40%,transparent)]",
        glow === "ember" && "shadow-[0_0_0_1px_color-mix(in_oklab,var(--color-ember-400)_35%,transparent),0_30px_80px_-30px_color-mix(in_oklab,var(--color-ember-500)_40%,transparent)]",
        className,
      )}
      {...rest}
    >
      {children}
    </motion.div>
  );
}

/** A card that takes part in the journey's staggered entrance. */
export function StageBlock(props: HTMLMotionProps<"div"> & { glow?: "gold" | "frost" | "teal" | "ember" | null; strong?: boolean }) {
  return <Card variants={stageItem} {...props} />;
}

/* ───────────── Badge ───────────── */

export type Tone = "gold" | "frost" | "teal" | "violet" | "ember" | "moss" | "muted" | "amber";

const toneClasses: Record<Tone, string> = {
  gold: "text-gold-200 bg-gold-400/12 border-gold-400/25",
  frost: "text-frost-200 bg-frost-400/10 border-frost-400/25",
  teal: "text-aurora-green bg-aurora-teal/10 border-aurora-teal/25",
  violet: "text-violet-200 bg-aurora-violet/12 border-aurora-violet/25",
  ember: "text-ember-300 bg-ember-500/12 border-ember-400/30",
  moss: "text-moss-300 bg-moss-400/10 border-moss-400/25",
  amber: "text-amber-200 bg-amber-400/10 border-amber-400/25",
  muted: "text-snow-300 bg-white/[0.05] border-white/10",
};

export function Badge({
  tone = "muted",
  icon: Icon,
  children,
  className,
  pulse,
}: {
  tone?: Tone;
  icon?: LucideIcon;
  children: ReactNode;
  className?: string;
  pulse?: boolean;
}) {
  return (
    <span
      className={clsx(
        "inline-flex h-6 items-center gap-1.5 rounded-full border px-2.5 text-[11.5px] font-medium tracking-wide whitespace-nowrap",
        toneClasses[tone],
        className,
      )}
    >
      {pulse && (
        <span className="relative flex size-1.5">
          <span className="absolute inset-0 animate-ping-soft rounded-full bg-current" />
          <span className="relative size-1.5 rounded-full bg-current" />
        </span>
      )}
      {Icon && <Icon className="size-3.5" strokeWidth={2.2} />}
      {children}
    </span>
  );
}

/* ───────────── Switch ───────────── */

export function Switch({
  checked,
  onChange,
  disabled,
  label,
  tone = "gold",
}: {
  checked: boolean;
  onChange: (value: boolean) => void;
  disabled?: boolean;
  label?: string;
  tone?: "gold" | "frost" | "ember";
}) {
  const on =
    tone === "gold"
      ? "bg-[linear-gradient(180deg,var(--color-gold-300),var(--color-gold-500))] border-gold-300/50"
      : tone === "frost"
        ? "bg-[linear-gradient(180deg,var(--color-frost-300),var(--color-frost-500))] border-frost-300/50"
        : "bg-[linear-gradient(180deg,var(--color-ember-300),var(--color-ember-500))] border-ember-300/50";
  return (
    <button
      type="button"
      role="switch"
      aria-checked={checked}
      aria-label={label}
      disabled={disabled}
      onClick={() => onChange(!checked)}
      className={clsx(
        "relative inline-flex h-[26px] w-[46px] shrink-0 items-center rounded-full border p-[3px] transition-colors duration-300 disabled:opacity-40",
        checked ? on : "border-white/10 bg-white/[0.07]",
        checked ? "justify-end" : "justify-start",
      )}
    >
      <motion.span
        layout
        transition={{ type: "spring", stiffness: 700, damping: 36 }}
        className={clsx(
          "block size-[18px] rounded-full shadow-[0_2px_6px_rgb(0_0_0/0.45)]",
          checked ? "bg-ink-950" : "bg-snow-200",
        )}
      >
        <AnimatePresence initial={false}>
          {checked && (
            <motion.span
              key="dot"
              initial={{ scale: 0 }}
              animate={{ scale: 1 }}
              exit={{ scale: 0 }}
              className={clsx(
                "m-auto mt-[6px] block size-1.5 rounded-full",
                tone === "gold" ? "bg-gold-300" : tone === "frost" ? "bg-frost-300" : "bg-ember-300",
              )}
            />
          )}
        </AnimatePresence>
      </motion.span>
    </button>
  );
}

/* ───────────── Segmented ───────────── */

export interface SegmentOption<T extends string> {
  value: T;
  label: ReactNode;
  icon?: LucideIcon;
  disabled?: boolean;
  /** Tooltip, e.g. why the option is disabled. */
  title?: string;
}

export function Segmented<T extends string>({
  options,
  value,
  onChange,
  size = "md",
  className,
  label,
}: {
  options: SegmentOption<T>[];
  value: T;
  onChange: (value: T) => void;
  size?: "sm" | "md";
  className?: string;
  /** Names the group for screen readers. */
  label?: string;
}) {
  const id = useId();
  return (
    <div role="group" aria-label={label} className={clsx("relative inline-flex rounded-xl border border-white/8 bg-black/25 p-1", className)}>
      {options.map((o) => {
        const active = o.value === value;
        const Icon = o.icon;
        return (
          <button
            key={o.value}
            type="button"
            aria-pressed={active}
            disabled={o.disabled}
            title={o.title}
            onClick={() => onChange(o.value)}
            className={clsx(
              "relative z-0 inline-flex items-center gap-1.5 rounded-lg font-medium whitespace-nowrap transition-colors duration-200 disabled:cursor-not-allowed disabled:opacity-60 disabled:hover:text-snow-300",
              size === "sm" ? "h-7 px-2.5 text-[12px]" : "h-8 px-3.5 text-[13px]",
              active ? "text-ink-950" : "text-snow-300 hover:text-snow-50",
            )}
          >
            {active && (
              <motion.span
                layoutId={`seg-${id}`}
                transition={spring}
                className="absolute inset-0 -z-10 rounded-lg bg-[linear-gradient(180deg,var(--color-snow-50),var(--color-snow-200))] shadow-[0_4px_14px_-4px_rgb(0_0_0/0.6)]"
              />
            )}
            {Icon && <Icon className="size-3.5" strokeWidth={2.2} />}
            {o.label}
          </button>
        );
      })}
    </div>
  );
}

/* ───────────── Inputs ───────────── */

export function Field({ label, hint, children, className }: { label: ReactNode; hint?: ReactNode; children: ReactNode; className?: string }) {
  return (
    <label className={clsx("flex flex-col gap-2", className)}>
      <span className="text-[12px] font-semibold tracking-[0.08em] text-snow-300 uppercase">{label}</span>
      {children}
      {hint && <span className="text-[12px] leading-relaxed text-snow-400">{hint}</span>}
    </label>
  );
}

export const inputClass =
  "h-11 w-full rounded-xl border border-white/10 bg-black/30 px-4 text-[14px] text-snow-50 placeholder:text-snow-500 outline-none transition-[border,box-shadow,background] duration-300 focus:border-frost-400/60 focus:bg-black/40 focus:shadow-[0_0_0_4px_color-mix(in_oklab,var(--color-frost-400)_16%,transparent)]";

/* ───────────── Misc ───────────── */

export function SectionLabel({ children, className }: { children: ReactNode; className?: string }) {
  return (
    <div className={clsx("flex items-center gap-3 text-[11px] font-semibold tracking-[0.22em] text-snow-400 uppercase", className)}>
      <span>{children}</span>
      <span className="h-px flex-1 bg-gradient-to-r from-white/12 to-transparent" />
    </div>
  );
}

export function AnimatedNumber({ value, suffix = "", className }: { value: number; suffix?: string; className?: string }) {
  const spring = useSpring(value, { stiffness: 90, damping: 20 });
  const text = useTransform(spring, (v) => `${Math.round(v)}${suffix}`);
  useEffect(() => {
    spring.set(value);
  }, [spring, value]);
  return <motion.span className={clsx("tabular-nums", className)}>{text}</motion.span>;
}

export function CopyButton({ text, label, accessibleLabel, size = "sm" }: { text: string; label?: string; accessibleLabel?: string; size?: ButtonSize }) {
  const t = useT();
  const toast = useStore((s) => s.toast);
  const [copied, setCopied] = useState(false);
  return (
    <Button
      size={size}
      variant="secondary"
      icon={copied ? Check : Copy}
      aria-label={copied ? t("common.copied") : accessibleLabel}
      onClick={async () => {
        if (await copyText(text)) {
          setCopied(true);
          toast("success", t("toast.copied"));
          setTimeout(() => setCopied(false), 1600);
        }
      }}
    >
      {copied ? t("common.copied") : (label ?? t("common.copy"))}
    </Button>
  );
}

/** A link-styled button that leads to another place in the app: in a line of text, or under a block. */
export function LinkButton({
  children,
  onClick,
  label,
  trailingIcon: Trailing,
  className,
}: {
  children: ReactNode;
  onClick: () => void;
  /** Accessible name, when the text alone is too short to say where it goes. */
  label?: string;
  trailingIcon?: LucideIcon;
  className?: string;
}) {
  return (
    <button
      type="button"
      aria-label={label}
      onClick={onClick}
      className={clsx(
        "inline-flex items-center gap-1 rounded font-medium text-frost-300 underline-offset-4 outline-none transition-colors hover:text-frost-200 hover:underline focus-visible:ring-2 focus-visible:ring-frost-400/60",
        className,
      )}
    >
      {children}
      {Trailing && <Trailing className="size-3.5 shrink-0" strokeWidth={2.2} />}
    </button>
  );
}

export function Kbd({ children }: { children: ReactNode }) {
  return (
    <kbd className="rounded-md border border-white/12 bg-white/[0.06] px-1.5 py-0.5 font-mono text-[11px] text-snow-200">{children}</kbd>
  );
}

/** Animated check list item used for "what happens" bullets. */
export function Point({ icon: Icon, children, done }: { icon: LucideIcon; children: ReactNode; done?: boolean }) {
  return (
    <motion.li variants={stageItem} className="flex items-start gap-3">
      <span
        className={clsx(
          "mt-0.5 grid size-7 shrink-0 place-items-center rounded-lg border transition-colors duration-500",
          done ? "border-gold-400/40 bg-gold-400/15 text-gold-200" : "border-white/10 bg-white/[0.04] text-frost-300",
        )}
      >
        <AnimatePresence mode="wait" initial={false}>
          {done ? (
            <motion.span key="done" initial={{ scale: 0, rotate: -45 }} animate={{ scale: 1, rotate: 0 }} exit={{ scale: 0 }}>
              <Check className="size-3.5" strokeWidth={2.6} />
            </motion.span>
          ) : (
            <motion.span key="icon" initial={{ scale: 0 }} animate={{ scale: 1 }} exit={{ scale: 0 }}>
              <Icon className="size-3.5" strokeWidth={2.2} />
            </motion.span>
          )}
        </AnimatePresence>
      </span>
      <span className="pt-1 text-[13.5px] leading-relaxed text-snow-200">{children}</span>
    </motion.li>
  );
}

export function Stat({ label, value, mono }: { label: ReactNode; value: ReactNode; mono?: boolean }) {
  return (
    <div className="min-w-0">
      <div className="text-[10.5px] font-semibold tracking-[0.16em] text-snow-400 uppercase">{label}</div>
      <div className={clsx("mt-1 truncate text-[14px] text-snow-50", mono && "font-mono text-[12.5px]")}>{value}</div>
    </div>
  );
}
