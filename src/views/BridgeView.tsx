// The AI bridge: how to plug Claude (or any MCP client) into Sovngarde, what
// the AI is allowed to do, and the live context briefing it reads.

import { BookText, BrainCircuit, Check, ShieldCheck, Terminal, Wrench } from "lucide-react";
import { motion } from "motion/react";
import { useEffect, useState } from "react";
import { Emblem } from "@/components/Emblem";
import { Card, CopyButton, SectionLabel } from "@/components/ui";
import { useT } from "@/lib/i18n";
import { EASE_OUT_EXPO, stageItem } from "@/lib/motion";
import { useStore } from "@/lib/store";
import type { BridgeInfo } from "@/lib/types";
import { ViewHeader, ViewShell } from "./ViewShell";

export function BridgeView() {
  const t = useT();
  const backend = useStore((s) => s.backend);
  const status = useStore((s) => s.status);
  const [info, setInfo] = useState<BridgeInfo | null>(null);
  const [context, setContext] = useState<string | null>(null);

  useEffect(() => {
    backend?.bridgeInfo().then(setInfo).catch(() => setInfo(null));
    backend?.aiContext().then(setContext).catch((e) => setContext(String(e)));
  }, [backend, status]);

  return (
    <ViewShell>
      <ViewHeader icon={BrainCircuit} title={t("bridge.title")} lead={t("bridge.lead")} />

      <motion.div variants={stageItem}>
        <BridgeIllustration />
      </motion.div>

      <div className="grid grid-cols-2 gap-5">
        <Card variants={stageItem} className="flex flex-col gap-3 p-5">
          <div className="flex items-center gap-2.5">
            <Terminal className="size-4 text-gold-300" />
            <h3 className="text-[15px] font-semibold text-snow-50">{t("bridge.claudeCode")}</h3>
          </div>
          <p className="text-[12.5px] text-snow-400">{t("bridge.claudeCodeBody")}</p>
          <CodeBlock text={info?.claudeCommand ?? null} />
        </Card>
        <Card variants={stageItem} className="flex flex-col gap-3 p-5">
          <div className="flex items-center gap-2.5">
            <BrainCircuit className="size-4 text-frost-300" />
            <h3 className="text-[15px] font-semibold text-snow-50">{t("bridge.mcpJson")}</h3>
          </div>
          <p className="text-[12.5px] text-snow-400">{t("bridge.mcpJsonBody")}</p>
          <CodeBlock text={info?.mcpJson ?? null} />
        </Card>
      </div>

      <div className="grid grid-cols-2 gap-5">
        <Card variants={stageItem} className="p-5">
          <SectionLabel className="flex items-center gap-2">
            <Wrench className="size-3.5" />
            {t("bridge.tools")}
          </SectionLabel>
          <CheckList items={[t("bridge.tool1"), t("bridge.tool2"), t("bridge.tool3"), t("bridge.tool4")]} tone="frost" />
        </Card>
        <Card variants={stageItem} className="p-5">
          <SectionLabel className="flex items-center gap-2">
            <ShieldCheck className="size-3.5" />
            {t("bridge.rules")}
          </SectionLabel>
          <CheckList items={[t("bridge.rule1"), t("bridge.rule2"), t("bridge.rule3")]} tone="gold" />
        </Card>
      </div>

      <Card variants={stageItem} className="overflow-hidden p-0">
        <div className="flex items-center gap-3 border-b border-white/[0.06] px-5 py-3.5">
          <BookText className="size-4 text-gold-300" />
          <div className="min-w-0 flex-1">
            <h3 className="text-[14px] font-semibold text-snow-50">{t("bridge.context")}</h3>
            <p className="text-[12px] text-snow-400">{t("bridge.contextBody")}</p>
          </div>
          {context && <CopyButton text={context} label={t("bridge.copyContext")} />}
        </div>
        <pre className="selectable max-h-[360px] overflow-auto p-5 font-mono text-[12px] leading-[1.7] whitespace-pre-wrap text-snow-200">
          {context ?? (
            <span className="flex flex-col gap-2">
              {[40, 75, 60, 85, 50].map((w, i) => (
                <span key={i} className="skeleton block h-3 rounded" style={{ width: `${w}%` }} />
              ))}
            </span>
          )}
        </pre>
      </Card>
    </ViewShell>
  );
}

function CodeBlock({ text }: { text: string | null }) {
  return (
    <div className="group relative rounded-xl border border-white/[0.07] bg-ink-950/70">
      <pre className="selectable max-h-[220px] overflow-auto p-4 pr-24 font-mono text-[11.5px] leading-relaxed whitespace-pre-wrap break-all text-frost-100">
        {text ?? <span className="skeleton block h-3 w-3/4 rounded" />}
      </pre>
      {text && (
        <div className="absolute top-2.5 right-2.5">
          <CopyButton text={text} />
        </div>
      )}
    </div>
  );
}

function CheckList({ items, tone }: { items: string[]; tone: "gold" | "frost" }) {
  return (
    <ul className="mt-3.5 flex flex-col gap-2.5">
      {items.map((item, i) => (
        <motion.li
          key={item}
          initial={{ opacity: 0, x: -8 }}
          animate={{ opacity: 1, x: 0 }}
          transition={{ delay: 0.25 + i * 0.06, duration: 0.5, ease: EASE_OUT_EXPO }}
          className="flex items-start gap-3 text-[13px] leading-relaxed text-snow-200"
        >
          <span
            className={
              tone === "gold"
                ? "mt-0.5 grid size-5 shrink-0 place-items-center rounded-full bg-gold-400/15 text-gold-200"
                : "mt-0.5 grid size-5 shrink-0 place-items-center rounded-full bg-frost-400/15 text-frost-200"
            }
          >
            <Check className="size-3" strokeWidth={3} />
          </span>
          {item}
        </motion.li>
      ))}
    </ul>
  );
}

/**
 * Sovngarde's emblem on the left, the AI on the right, a luminous cable
 * between them with data packets flowing both ways.
 */
function BridgeIllustration() {
  const path = "M 150 90 C 300 20, 460 160, 610 90";
  return (
    <div className="glass-strong relative h-[180px] overflow-hidden rounded-3xl">
      <div className="absolute inset-0 bg-[radial-gradient(60%_120%_at_20%_50%,rgb(233_196_106/0.10),transparent_60%),radial-gradient(60%_120%_at_80%_50%,rgb(111_211_247/0.12),transparent_60%)]" />
      <svg viewBox="0 0 760 180" className="absolute inset-0 h-full w-full" preserveAspectRatio="xMidYMid meet">
        <defs>
          <linearGradient id="bridge-cable" x1="0" x2="1">
            <stop offset="0%" stopColor="var(--color-gold-300)" />
            <stop offset="100%" stopColor="var(--color-frost-300)" />
          </linearGradient>
          <filter id="bridge-glow" x="-20%" y="-50%" width="140%" height="200%">
            <feGaussianBlur stdDeviation="4" />
          </filter>
        </defs>
        <path d={path} stroke="url(#bridge-cable)" strokeWidth="6" fill="none" opacity="0.25" filter="url(#bridge-glow)" />
        <motion.path
          d={path}
          stroke="url(#bridge-cable)"
          strokeWidth="1.6"
          fill="none"
          initial={{ pathLength: 0 }}
          animate={{ pathLength: 1 }}
          transition={{ duration: 1.4, ease: EASE_OUT_EXPO, delay: 0.3 }}
        />
        <path d={path} stroke="white" strokeOpacity="0.5" strokeWidth="1.2" fill="none" strokeDasharray="2 14" className="animate-dash" />
        {[0, 1, 2].map((i) => (
          <circle key={`r${i}`} r="3.2" fill="var(--color-gold-200)">
            <animateMotion dur="3.2s" begin={`${i * 1.07}s`} repeatCount="indefinite" path={path} />
            <animate attributeName="opacity" values="0;1;1;0" dur="3.2s" begin={`${i * 1.07}s`} repeatCount="indefinite" />
          </circle>
        ))}
        {[0, 1].map((i) => (
          <circle key={`l${i}`} r="2.6" fill="var(--color-frost-200)">
            <animateMotion dur="3.8s" begin={`${0.5 + i * 1.9}s`} repeatCount="indefinite" keyPoints="1;0" keyTimes="0;1" calcMode="linear" path={path} />
            <animate attributeName="opacity" values="0;1;1;0" dur="3.8s" begin={`${0.5 + i * 1.9}s`} repeatCount="indefinite" />
          </circle>
        ))}
      </svg>

      <div className="absolute top-1/2 left-[12%] flex -translate-y-1/2 flex-col items-center gap-2">
        <div className="relative">
          <span className="absolute -inset-4 animate-breathe rounded-full bg-gold-400/20 blur-xl" />
          <Emblem size={64} />
        </div>
        <span className="font-display text-[12px] font-semibold tracking-[0.25em] text-gold-200">SOVNGARDE</span>
      </div>

      <div className="absolute top-1/2 right-[12%] flex -translate-y-1/2 flex-col items-center gap-2">
        <div className="relative grid size-16 place-items-center rounded-2xl border border-frost-300/30 bg-[radial-gradient(circle_at_30%_25%,#1d3550,#0b1320_70%)] text-frost-200 shadow-[0_0_40px_-8px_rgb(111_211_247/0.6)]">
          <span className="absolute inset-0 animate-ping-soft rounded-2xl border border-frost-300/30" />
          <BrainCircuit className="size-8" strokeWidth={1.5} />
        </div>
        <span className="text-[12px] font-semibold tracking-[0.25em] text-frost-200">MCP · AI</span>
      </div>
    </div>
  );
}
