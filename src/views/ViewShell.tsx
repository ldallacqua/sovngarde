import clsx from "clsx";
import type { LucideIcon } from "lucide-react";
import { motion } from "motion/react";
import type { ReactNode } from "react";
import { stageItem, viewPage } from "@/lib/motion";

/** `wide`: from 1440 px, the view grows to 1680 px for content laid out in columns (the Mods view's two panes). */
export function ViewShell({ wide, children }: { wide?: boolean; children: ReactNode }) {
  return (
    <motion.div variants={viewPage} initial="enter" animate="center" exit="exit" className="h-full overflow-y-auto">
      <div className={clsx("mx-auto flex w-full max-w-[1040px] flex-col gap-7 px-10 pt-9 pb-16", wide && "min-[1440px]:max-w-[1680px]")}>
        {children}
      </div>
    </motion.div>
  );
}

export function ViewHeader({ icon: Icon, title, lead, children }: { icon: LucideIcon; title: string; lead: ReactNode; children?: ReactNode }) {
  return (
    <motion.header variants={stageItem} className="flex items-end gap-6">
      <div className="flex min-w-0 flex-1 items-start gap-5">
        <div className="relative grid size-14 shrink-0 place-items-center rounded-[18px] border border-white/10 bg-[radial-gradient(circle_at_30%_20%,#1b2638,#0a0e15_70%)] text-frost-200 shadow-[0_10px_40px_-14px_rgb(111_211_247/0.45)]">
          <Icon className="size-6" strokeWidth={1.7} />
        </div>
        <div className="min-w-0">
          <h1 className="text-frosted font-display text-[30px] leading-tight font-semibold">{title}</h1>
          <p className="mt-1.5 max-w-[640px] text-[14px] leading-relaxed text-snow-300">{lead}</p>
        </div>
      </div>
      {children}
    </motion.header>
  );
}

export function EmptyState({ icon: Icon, text }: { icon: LucideIcon; text: string }) {
  return (
    <motion.div variants={stageItem} className="glass flex flex-col items-center gap-4 rounded-3xl px-10 py-16 text-center">
      <motion.div
        className="grid size-16 place-items-center rounded-2xl border border-white/10 bg-white/[0.04] text-frost-300"
        animate={{ y: [0, -6, 0] }}
        transition={{ duration: 5, repeat: Infinity, ease: "easeInOut" }}
      >
        <Icon className="size-7" strokeWidth={1.6} />
      </motion.div>
      <p className="max-w-md text-[14px] leading-relaxed text-snow-300">{text}</p>
    </motion.div>
  );
}
