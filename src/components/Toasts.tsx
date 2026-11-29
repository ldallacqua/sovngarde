import clsx from "clsx";
import { CircleAlert, CircleCheck, Info, X } from "lucide-react";
import { AnimatePresence, motion } from "motion/react";
import { spring } from "@/lib/motion";
import { useStore } from "@/lib/store";

const icons = { success: CircleCheck, error: CircleAlert, info: Info } as const;
const tones = {
  success: "text-moss-300 bg-moss-400/12",
  error: "text-ember-300 bg-ember-500/15",
  info: "text-frost-200 bg-frost-400/12",
} as const;
const bars = { success: "bg-moss-400", error: "bg-ember-400", info: "bg-frost-400" } as const;

export function Toasts() {
  const toasts = useStore((s) => s.toasts);
  const dismiss = useStore((s) => s.dismissToast);
  return (
    <div className="pointer-events-none fixed bottom-6 left-1/2 z-50 flex w-[420px] -translate-x-1/2 flex-col-reverse items-center gap-2.5">
      <AnimatePresence initial={false}>
        {toasts.map((toast) => {
          const Icon = icons[toast.kind];
          return (
            <motion.div
              key={toast.id}
              layout
              initial={{ opacity: 0, y: 24, scale: 0.92, filter: "blur(6px)" }}
              animate={{ opacity: 1, y: 0, scale: 1, filter: "blur(0px)" }}
              exit={{ opacity: 0, y: 10, scale: 0.95, filter: "blur(4px)", transition: { duration: 0.2 } }}
              transition={spring}
              className="glass-strong pointer-events-auto relative flex w-full items-center gap-3 overflow-hidden rounded-2xl py-3 pr-3 pl-3.5"
            >
              <span className={clsx("grid size-8 shrink-0 place-items-center rounded-xl", tones[toast.kind])}>
                <Icon className="size-4.5" />
              </span>
              <p className="flex-1 text-[13px] leading-snug text-snow-100">{toast.text}</p>
              <button
                type="button"
                onClick={() => dismiss(toast.id)}
                className="grid size-7 place-items-center rounded-lg text-snow-400 transition-colors hover:bg-white/[0.06] hover:text-snow-50"
              >
                <X className="size-3.5" />
              </button>
              <motion.span
                className={clsx("absolute bottom-0 left-0 h-[2px] origin-left", bars[toast.kind])}
                style={{ width: "100%" }}
                initial={{ scaleX: 1 }}
                animate={{ scaleX: 0 }}
                transition={{ duration: toast.kind === "error" ? 7 : 3.8, ease: "linear" }}
              />
            </motion.div>
          );
        })}
      </AnimatePresence>
    </div>
  );
}
