// Renders DepotDownloader's Steam sign-in QR as a crisp SVG. Modules
// "materialize" outward from the center, a frost scan line sweeps across it,
// and on sign-in the code morphs into a success seal.

import clsx from "clsx";
import { Contrast, Lock, ShieldCheck, Smartphone } from "lucide-react";
import { AnimatePresence, motion } from "motion/react";
import { useMemo, useState } from "react";
import { useT } from "@/lib/i18n";
import { EASE_OUT_EXPO, bouncy } from "@/lib/motion";
import { darkRuns, parseConsoleQr } from "@/lib/qr";

const QUIET = 3;

export function SteamQr({ rows, signedIn }: { rows: string[] | null; signedIn: boolean }) {
  const t = useT();
  const [inverted, setInverted] = useState(false);
  const grid = useMemo(() => (rows ? parseConsoleQr(rows) : null), [rows]);
  const runs = useMemo(() => (grid ? darkRuns(grid) : []), [grid]);
  const key = useMemo(() => (rows ? rows.join("|").length + ":" + (rows[Math.floor(rows.length / 2)] ?? "") : "none"), [rows]);

  const state: "signed" | "qr" | "waiting" = signedIn ? "signed" : grid ? "qr" : "waiting";

  return (
    <div className="flex flex-col items-center gap-5 md:flex-row md:items-center md:gap-8">
      <div className="relative grid size-[248px] shrink-0 place-items-center">
        {/* Corner brackets */}
        <motion.div
          className="pointer-events-none absolute inset-0"
          initial={{ scale: 1.12, opacity: 0 }}
          animate={{ scale: 1, opacity: 1 }}
          transition={{ duration: 0.8, ease: EASE_OUT_EXPO }}
        >
          {(["top-0 left-0 border-t-2 border-l-2 rounded-tl-2xl", "top-0 right-0 border-t-2 border-r-2 rounded-tr-2xl", "bottom-0 left-0 border-b-2 border-l-2 rounded-bl-2xl", "bottom-0 right-0 border-b-2 border-r-2 rounded-br-2xl"] as const).map(
            (pos) => (
              <span
                key={pos}
                className={clsx(
                  "absolute size-9 transition-colors duration-700",
                  pos,
                  state === "signed" ? "border-moss-400/80" : "border-gold-300/80",
                )}
              />
            ),
          )}
        </motion.div>

        <AnimatePresence mode="wait">
          {state === "qr" && grid && (
            <motion.div
              key={key}
              className="relative size-[216px] overflow-hidden rounded-xl shadow-[0_0_0_1px_rgb(255_255_255/0.2),0_20px_60px_-20px_rgb(111_211_247/0.55)]"
              initial={{ opacity: 0, scale: 0.92, rotateX: 18 }}
              animate={{ opacity: 1, scale: 1, rotateX: 0 }}
              exit={{ opacity: 0, scale: 0.6, rotate: -8, filter: "blur(8px)" }}
              transition={{ duration: 0.6, ease: EASE_OUT_EXPO }}
              style={{ transformPerspective: 800 }}
            >
              <svg
                viewBox={`0 0 ${grid.size + QUIET * 2} ${grid.size + QUIET * 2}`}
                className="block size-full"
                shapeRendering="crispEdges"
                role="img"
                aria-label={t("depots.scanTitle")}
              >
                <rect width="100%" height="100%" fill={inverted ? "#05070b" : "#f8fafc"} />
                <g fill={inverted ? "#f8fafc" : "#05070b"}>
                  {runs.map((r) => {
                    const cx = r.x + r.w / 2 - grid.size / 2;
                    const cy = r.y - grid.size / 2;
                    const d = Math.sqrt(cx * cx + cy * cy) / (grid.size * 0.71);
                    return (
                      <rect
                        key={`${r.x}-${r.y}`}
                        className="qr-module"
                        x={r.x + QUIET}
                        y={r.y + QUIET}
                        width={r.w}
                        height={1.02}
                        style={{ animationDelay: `${Math.round(d * 650)}ms` }}
                      />
                    );
                  })}
                </g>
              </svg>
              <div className="pointer-events-none absolute inset-x-0 top-0 h-full">
                <div className="animate-scan absolute inset-x-0 h-10 bg-gradient-to-b from-transparent via-frost-300/30 to-transparent mix-blend-multiply" />
              </div>
            </motion.div>
          )}

          {state === "waiting" && (
            <motion.div
              key="waiting"
              className="relative grid size-[216px] place-items-center overflow-hidden rounded-xl border border-white/10 bg-white/[0.03]"
              initial={{ opacity: 0 }}
              animate={{ opacity: 1 }}
              exit={{ opacity: 0, scale: 0.9 }}
            >
              <div className="absolute inset-4 grid grid-cols-7 gap-1.5 opacity-60">
                {Array.from({ length: 49 }, (_, i) => (
                  <motion.span
                    key={i}
                    className="rounded-[3px] bg-white/10"
                    animate={{ opacity: [0.15, 0.6, 0.15] }}
                    transition={{ duration: 1.8, repeat: Infinity, delay: ((i % 7) + Math.floor(i / 7)) * 0.08 }}
                  />
                ))}
              </div>
              <Lock className="relative size-7 text-frost-300" />
            </motion.div>
          )}

          {state === "signed" && (
            <motion.div
              key="signed"
              className="relative grid size-[216px] place-items-center"
              initial={{ opacity: 0, scale: 0.6 }}
              animate={{ opacity: 1, scale: 1 }}
              transition={bouncy}
            >
              <motion.span
                className="absolute size-40 rounded-full border border-moss-400/40"
                initial={{ scale: 0.6, opacity: 1 }}
                animate={{ scale: 1.6, opacity: 0 }}
                transition={{ duration: 1.4, ease: EASE_OUT_EXPO }}
              />
              <div className="grid size-32 place-items-center rounded-full bg-[radial-gradient(circle_at_30%_25%,#bbf7d0,#4ade80_55%,#15803d)] shadow-[0_0_60px_-6px_rgb(74_222_128/0.7)]">
                <svg viewBox="0 0 52 52" className="size-16">
                  <motion.path
                    d="M14 27 L23 36 L39 18"
                    fill="none"
                    stroke="#052e16"
                    strokeWidth="5"
                    strokeLinecap="round"
                    strokeLinejoin="round"
                    initial={{ pathLength: 0 }}
                    animate={{ pathLength: 1 }}
                    transition={{ duration: 0.6, delay: 0.25, ease: EASE_OUT_EXPO }}
                  />
                </svg>
              </div>
            </motion.div>
          )}
        </AnimatePresence>
      </div>

      <div className="flex max-w-sm flex-col gap-3 text-center md:text-left">
        <AnimatePresence mode="wait">
          <motion.div
            key={state}
            initial={{ opacity: 0, y: 8 }}
            animate={{ opacity: 1, y: 0 }}
            exit={{ opacity: 0, y: -8 }}
            transition={{ duration: 0.35 }}
            className="flex flex-col gap-2"
          >
            <h3 className="font-display text-[19px] font-semibold text-snow-50">
              {state === "signed" ? t("depots.signedIn") : state === "qr" ? t("depots.scanTitle") : t("depots.waitingQr")}
            </h3>
            {state === "qr" && (
              <p className="flex items-start gap-2 text-[13px] leading-relaxed text-snow-300">
                <Smartphone className="mt-0.5 size-4 shrink-0 text-frost-300" />
                {t("depots.scanHint")}
              </p>
            )}
          </motion.div>
        </AnimatePresence>
        <p className="flex items-start gap-2 text-[12px] leading-relaxed text-snow-400">
          <ShieldCheck className="mt-0.5 size-3.5 shrink-0 text-moss-300" />
          {t("depots.privacy")}
        </p>
        {state === "qr" && (
          <button
            type="button"
            onClick={() => setInverted((v) => !v)}
            className="inline-flex w-fit items-center gap-1.5 self-center rounded-lg px-2 py-1 text-[12px] text-snow-400 transition-colors hover:bg-white/5 hover:text-snow-100 md:self-start"
          >
            <Contrast className="size-3.5" />
            {t("depots.invert")}
          </button>
        )}
      </div>
    </div>
  );
}
