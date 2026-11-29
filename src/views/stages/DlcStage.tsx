// Step 3: base DLC and Anniversary content. Sovngarde supports Anniversary
// Edition only (docs/MODLIST.md), so this stage blocks until the Anniversary
// Upgrade content is found in the game folder.

import type { LucideIcon } from "lucide-react";
import { ArrowRight, Castle, Check, Home, Lock, Play, RefreshCw, Sparkles, Store, Swords } from "lucide-react";
import { AnimatePresence, motion } from "motion/react";
import { useEffect, useState } from "react";
import { Badge, Button, SectionLabel, StageBlock } from "@/components/ui";
import { useT } from "@/lib/i18n";
import { hasAnniversary } from "@/lib/journey";
import { stagger, stageItem } from "@/lib/motion";
import { useStore } from "@/lib/store";
import { StageShell, useStage } from "./StageShell";

const BASE_DLC: { name: string; icon: LucideIcon; hue: string }[] = [
  { name: "Dawnguard", icon: Castle, hue: "from-rose-400/25 to-violet-500/10 text-rose-200" },
  { name: "Hearthfire", icon: Home, hue: "from-amber-300/25 to-orange-500/10 text-amber-200" },
  { name: "Dragonborn", icon: Swords, hue: "from-teal-300/25 to-cyan-500/10 text-teal-200" },
];

const swap = {
  initial: { opacity: 0, y: 10, filter: "blur(4px)" },
  animate: { opacity: 1, y: 0, filter: "blur(0px)" },
  exit: { opacity: 0, y: -8, filter: "blur(4px)" },
  transition: { duration: 0.3, ease: [0.22, 1, 0.36, 1] as const },
};

export function DlcStage() {
  const t = useT();
  const { status } = useStage("dlc");
  const backend = useStore((s) => s.backend);
  const refresh = useStore((s) => s.refresh);
  const acknowledge = useStore((s) => s.acknowledge);
  const [checking, setChecking] = useState(false);

  const ae = hasAnniversary(status);
  const cc = Math.max(status.sourceGame?.creationClubPlugins ?? 0, status.stockGame?.creationClubPlugins ?? 0);
  const resourcePack = Boolean(status.sourceGame?.hasResourcePack || status.stockGame?.hasResourcePack);

  // Notice the upgrade as soon as Steam finishes downloading it.
  useEffect(() => {
    if (ae) return;
    const timer = setInterval(() => void refresh(), 4000);
    return () => clearInterval(timer);
  }, [ae, refresh]);

  const check = async () => {
    setChecking(true);
    await refresh();
    setTimeout(() => setChecking(false), 500);
  };

  return (
    <StageShell id="dlc" hideControls>
      <StageBlock className="p-6">
        <SectionLabel>{t("dlc.baseDlc")}</SectionLabel>
        <motion.div className="mt-4 grid grid-cols-3 gap-3" variants={stagger(0.08, 0.2)} initial="hidden" animate="show">
          {BASE_DLC.map(({ name, icon: Icon, hue }) => (
            <motion.div
              key={name}
              variants={{ hidden: { opacity: 0, y: 12, scale: 0.96 }, show: { opacity: 1, y: 0, scale: 1 } }}
              whileHover={{ y: -3 }}
              className={`flex items-center gap-3 rounded-xl border border-white/8 bg-gradient-to-br p-3.5 ${hue}`}
            >
              <Icon className="size-5" strokeWidth={1.8} />
              <span className="font-display text-[14px] font-semibold text-snow-50">{name}</span>
              <motion.span
                className="ml-auto text-moss-300"
                initial={{ scale: 0 }}
                animate={{ scale: 1 }}
                transition={{ type: "spring", stiffness: 500, damping: 15, delay: 0.5 }}
              >
                ✓
              </motion.span>
            </motion.div>
          ))}
        </motion.div>
      </StageBlock>

      <StageBlock glow={ae ? "gold" : "ember"} className="overflow-hidden p-6">
        <AnimatePresence mode="wait" initial={false}>
          {ae ? (
            <motion.div key="anniversary" {...swap}>
              <div className="flex items-start gap-4">
                <motion.div
                  initial={{ scale: 0.6, rotate: -14 }}
                  animate={{ scale: 1, rotate: 0 }}
                  transition={{ type: "spring", stiffness: 320, damping: 14 }}
                  className="grid size-12 shrink-0 place-items-center rounded-2xl border border-aurora-violet/25 bg-aurora-violet/10 text-violet-200"
                >
                  <Sparkles className="size-6" strokeWidth={1.8} />
                </motion.div>
                <div className="flex-1">
                  <div className="flex flex-wrap items-center gap-2">
                    <h3 className="font-display text-[18px] font-semibold text-snow-50">{t("dlc.detected", { count: cc })}</h3>
                    <Badge tone="violet">Anniversary</Badge>
                  </div>
                  <p className="mt-1.5 text-[13.5px] leading-relaxed text-snow-300">{t("dlc.aeBody")}</p>
                </div>
              </div>
              <motion.div className="mt-5 grid grid-cols-3 gap-3" variants={stagger(0.07, 0.15)} initial="hidden" animate="show">
                <Fact label={t("dlc.factPlugins")} value={String(cc)} tone="gold" />
                <Fact
                  label={t("dlc.factResource")}
                  value={resourcePack ? t("dlc.present") : t("dlc.absent")}
                  tone={resourcePack ? "gold" : "muted"}
                />
                <Fact label={t("dlc.factBees")} value={t("dlc.beesLater")} tone="frost" />
              </motion.div>
            </motion.div>
          ) : (
            <motion.div key="required" {...swap}>
              <div className="flex items-start gap-4">
                <motion.div
                  animate={{ rotate: [0, -8, 8, -4, 0] }}
                  transition={{ duration: 0.6, delay: 0.2 }}
                  className="grid size-12 shrink-0 place-items-center rounded-2xl border border-ember-400/30 bg-ember-500/12 text-ember-300"
                >
                  <Lock className="size-6" strokeWidth={1.8} />
                </motion.div>
                <div className="flex-1">
                  <div className="flex flex-wrap items-center gap-2">
                    <h3 className="font-display text-[18px] font-semibold text-snow-50">{t("dlc.required")}</h3>
                    <Badge tone="ember">{t("dlc.requiredBadge")}</Badge>
                  </div>
                  <p className="mt-1.5 text-[13.5px] leading-relaxed text-snow-300">{t("dlc.requiredBody", { count: cc })}</p>
                </div>
              </div>

              <motion.ol className="mt-5 space-y-2" variants={stagger(0.08, 0.15)} initial="hidden" animate="show">
                {(["dlc.step1", "dlc.step2", "dlc.step3"] as const).map((key, i) => (
                  <motion.li
                    key={key}
                    variants={{ hidden: { opacity: 0, x: -8 }, show: { opacity: 1, x: 0 } }}
                    className="flex items-center gap-3 rounded-xl border border-white/8 bg-black/20 px-3.5 py-2.5 text-[13px] text-snow-200"
                  >
                    <span className="grid size-6 shrink-0 place-items-center rounded-full border border-white/12 bg-white/[0.05] font-mono text-[11px] text-snow-300">
                      {i + 1}
                    </span>
                    {t(key)}
                  </motion.li>
                ))}
              </motion.ol>

              <div className="mt-5 flex flex-wrap gap-2.5">
                <Button variant="frost" icon={Store} onClick={() => void backend?.openSteam("anniversary-store")}>
                  {t("dlc.store")}
                </Button>
                <Button variant="secondary" icon={Play} onClick={() => void backend?.openSteam("run")}>
                  {t("dlc.launch")}
                </Button>
                <Button variant="ghost" icon={RefreshCw} loading={checking} onClick={() => void check()}>
                  {t("dlc.check")}
                </Button>
              </div>
            </motion.div>
          )}
        </AnimatePresence>
      </StageBlock>

      <motion.div variants={stageItem} className="flex flex-wrap items-center gap-4">
        <Button variant="primary" size="lg" trailingIcon={ArrowRight} disabled={!ae} onClick={() => acknowledge("dlc")}>
          {t("dlc.continue")}
        </Button>
        <AnimatePresence>
          {!ae && (
            <motion.span
              initial={{ opacity: 0, x: -6 }}
              animate={{ opacity: 1, x: 0 }}
              exit={{ opacity: 0, x: -6 }}
              className="text-[12.5px] text-snow-400"
            >
              {t("dlc.blocked")}
            </motion.span>
          )}
        </AnimatePresence>
      </motion.div>
    </StageShell>
  );
}

function Fact({ label, value, tone }: { label: string; value: string; tone: "gold" | "frost" | "muted" }) {
  const color = tone === "gold" ? "text-gold-200" : tone === "frost" ? "text-frost-200" : "text-snow-300";
  return (
    <motion.div
      variants={{ hidden: { opacity: 0, y: 10 }, show: { opacity: 1, y: 0 } }}
      className="rounded-xl border border-white/8 bg-black/20 p-3.5"
    >
      <div className="text-[10.5px] font-semibold tracking-[0.14em] text-snow-500 uppercase">{label}</div>
      <div className={`mt-1.5 flex items-center gap-1.5 font-display text-[15px] font-semibold ${color}`}>
        {tone === "gold" && <Check className="size-4" strokeWidth={2.4} />}
        {value}
      </div>
    </motion.div>
  );
}
