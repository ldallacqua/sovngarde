import clsx from "clsx";
import { Copy, FolderOpen, Gauge, HardDrive, Mountain, RotateCcw, TriangleAlert } from "lucide-react";
import { motion } from "motion/react";
import type { ReactNode } from "react";
import { Point, StageBlock } from "@/components/ui";
import { formatBytes, shortPath } from "@/lib/format";
import { useT } from "@/lib/i18n";
import { hasAnniversary } from "@/lib/journey";
import { listStagger } from "@/lib/motion";
import { useStore } from "@/lib/store";
import { StageShell, useStage } from "./StageShell";

export function CopyStage() {
  const t = useT();
  const { status, state } = useStage("copy");
  const backend = useStore((s) => s.backend);
  const saveSettings = useStore((s) => s.saveSettings);
  const fraction = useStore((s) => s.progress["stock-copy"]?.fraction ?? null);
  const running = state === "running";
  const root = status.settings.workspaceRoot;
  const inProgramFiles = /program files/i.test(root);
  const canCopy = hasAnniversary(status);

  const pick = async () => {
    const picked = await backend?.pickFolder(t("copy.pick"));
    if (picked) await saveSettings({ workspaceRoot: picked });
  };

  return (
    <StageShell id="copy" runLabel={t("copy.run")} canRun={canCopy && !inProgramFiles}>
      <StageBlock className="p-6">
        <div className="grid grid-cols-[1fr_auto_1fr] items-center gap-4">
          <PathCard icon={Mountain} label={t("copy.from")} title="Steam" path={status.sourceGame?.path} size={status.sourceGame?.sizeBytes} />
          <FlowArrow running={running} fraction={fraction} />
          <PathCard
            icon={HardDrive}
            label={t("copy.to")}
            title="Stock Game"
            path={status.paths.stockGame}
            highlight
            action={
              <button
                type="button"
                onClick={() => void pick()}
                disabled={running}
                className="inline-flex items-center gap-1 rounded-md px-1.5 py-0.5 text-[11.5px] text-frost-300 transition-colors hover:bg-frost-400/10 hover:text-frost-100 disabled:opacity-40"
              >
                <FolderOpen className="size-3.5" />
                {t("common.change")}
              </button>
            }
          />
        </div>
        {inProgramFiles && (
          <motion.div
            initial={{ opacity: 0, y: -4 }}
            animate={{ opacity: 1, y: 0 }}
            className="mt-4 flex items-center gap-2 rounded-xl border border-amber-400/25 bg-amber-400/[0.07] px-3.5 py-2.5 text-[13px] text-amber-100"
          >
            <TriangleAlert className="size-4 shrink-0 text-amber-300" />
            {t("copy.programFiles")}
          </motion.div>
        )}
      </StageBlock>

      {!canCopy && state !== "done" && (
        <p className="text-[13.5px] text-frost-100">{t("dlc.blocked")}</p>
      )}
      <StageBlock className="p-6">
        <motion.ul className="flex flex-col gap-3.5" variants={listStagger}>
          <Point icon={Copy} done={state === "done"}>
            {t("copy.point1")}
          </Point>
          <Point icon={RotateCcw} done={state === "done"}>
            {t("copy.point2")}
          </Point>
          <Point icon={Gauge} done={state === "done"}>
            {t("copy.point3")}
          </Point>
        </motion.ul>
      </StageBlock>
    </StageShell>
  );
}

function PathCard({
  icon: Icon,
  label,
  title,
  path,
  size,
  highlight,
  action,
}: {
  icon: typeof HardDrive;
  label: string;
  title: string;
  path: string | null | undefined;
  size?: number;
  highlight?: boolean;
  action?: ReactNode;
}) {
  return (
    <div
      className={clsx(
        "min-w-0 rounded-xl border p-4",
        highlight ? "border-gold-400/25 bg-gold-400/[0.05]" : "border-white/8 bg-black/20",
      )}
    >
      <div className="flex items-center gap-2 text-[10.5px] font-semibold tracking-[0.18em] text-snow-400 uppercase">
        {label}
        <span className="ml-auto normal-case tracking-normal">{action}</span>
      </div>
      <div className="mt-2.5 flex items-center gap-2.5">
        <Icon className={clsx("size-5 shrink-0", highlight ? "text-gold-300" : "text-frost-300")} strokeWidth={1.8} />
        <span className="font-display text-[15px] font-semibold text-snow-50">{title}</span>
        {size ? <span className="ml-auto font-mono text-[11.5px] text-snow-400">{formatBytes(size)}</span> : null}
      </div>
      <div className="mt-2 truncate font-mono text-[11.5px] text-snow-400" title={path ?? undefined}>
        {shortPath(path, 52)}
      </div>
    </div>
  );
}

/** Dashed arrow with packets flowing from the Steam install to the Stock Game. */
function FlowArrow({ running, fraction }: { running: boolean; fraction: number | null }) {
  return (
    <div className="relative h-12 w-28">
      <svg viewBox="0 0 112 48" className="absolute inset-0">
        <defs>
          <linearGradient id="flow" x1="0" x2="1">
            <stop offset="0" stopColor="#6fd3f7" />
            <stop offset="1" stopColor="#e9c46a" />
          </linearGradient>
        </defs>
        <path
          d="M6 24 C 36 6, 76 42, 100 24"
          fill="none"
          stroke="url(#flow)"
          strokeOpacity={running ? 0.9 : 0.45}
          strokeWidth="1.6"
          strokeDasharray="4 8"
          className={running ? "animate-dash" : undefined}
        />
        <path d="M96 18 L104 24 L96 30" fill="none" stroke="#e9c46a" strokeWidth="1.8" strokeLinecap="round" strokeLinejoin="round" />
      </svg>
      {running &&
        [0, 1, 2].map((i) => (
          <motion.span
            key={i}
            className="absolute top-0 left-0 size-1.5 rounded-full bg-gold-200 shadow-[0_0_8px_#e9c46a]"
            style={{ offsetPath: "path('M6 24 C 36 6, 76 42, 100 24')" }}
            initial={{ offsetDistance: "0%", opacity: 0 }}
            animate={{ offsetDistance: ["0%", "100%"], opacity: [0, 1, 1, 0] }}
            transition={{ duration: 1.6, repeat: Infinity, delay: i * 0.53, ease: "easeInOut" }}
          />
        ))}
      {fraction != null && running && (
        <span className="absolute -bottom-4 left-1/2 -translate-x-1/2 font-mono text-[10.5px] text-gold-200">{Math.round(fraction * 100)}%</span>
      )}
    </div>
  );
}
