import type { LucideIcon } from "lucide-react";
import { ArrowRight, BrainCircuit, HardDrive, History, ShieldCheck, Smartphone, Store } from "lucide-react";
import { motion, useMotionTemplate, useMotionValue, useSpring, useTransform, type Variants } from "motion/react";
import type { ReactNode } from "react";
import { Emblem } from "@/components/Emblem";
import { Button } from "@/components/ui";
import { useT } from "@/lib/i18n";
import { currentStage, isStageComplete } from "@/lib/journey";
import { EASE_OUT_EXPO, stageItem } from "@/lib/motion";
import { useStore } from "@/lib/store";
import { RevealTitle } from "./StageShell";

const eyebrow: Variants = {
  enter: { opacity: 0, letterSpacing: "0.6em" },
  center: { opacity: 1, letterSpacing: "0.32em", transition: { duration: 1.2, ease: EASE_OUT_EXPO } },
};

export function WelcomeStage() {
  const t = useT();
  const ack = useStore((s) => s.ack);
  const status = useStore((s) => s.status);
  const live = useStore((s) => s.liveStatus);
  const acknowledge = useStore((s) => s.acknowledge);
  const goToStage = useStore((s) => s.goToStage);
  const returning = status ? isStageComplete("welcome", status, ack, live) : ack.has("welcome");

  return (
    <div className="mx-auto flex w-full max-w-[920px] flex-col items-center px-10 pt-12 pb-16 text-center">
      <motion.div variants={stageItem} className="relative mb-8 grid size-[184px] place-items-center">
        <motion.svg
          viewBox="0 0 200 200"
          className="absolute inset-0"
          animate={{ rotate: 360 }}
          transition={{ duration: 60, repeat: Infinity, ease: "linear" }}
        >
          <circle cx="100" cy="100" r="96" fill="none" stroke="rgb(233 196 106 / 0.35)" strokeWidth="0.8" strokeDasharray="2 6" />
        </motion.svg>
        <motion.svg
          viewBox="0 0 200 200"
          className="absolute inset-[14px]"
          animate={{ rotate: -360 }}
          transition={{ duration: 90, repeat: Infinity, ease: "linear" }}
        >
          <circle cx="100" cy="100" r="97" fill="none" stroke="rgb(111 211 247 / 0.28)" strokeWidth="0.7" strokeDasharray="30 12 4 12" />
        </motion.svg>
        <div className="absolute inset-8 animate-breathe rounded-full bg-gold-400/25 blur-3xl" />
        <div className="animate-float relative drop-shadow-[0_18px_40px_rgb(233_196_106/0.35)]">
          <Emblem size={118} />
        </div>
      </motion.div>

      <motion.div variants={eyebrow} className="text-[12px] font-semibold text-gold-300 uppercase">
        {t("welcome.eyebrow")}
      </motion.div>
      <RevealTitle text={t("welcome.title")} className="text-gilded mt-4 max-w-[760px] text-[46px] leading-[1.1]" />
      <motion.p variants={stageItem} className="mt-5 max-w-[660px] text-[15.5px] leading-[1.75] text-snow-300">
        {t("welcome.body")}
      </motion.p>

      <motion.div variants={stageItem} className="mt-9 flex flex-wrap items-center justify-center gap-3">
        {returning && status ? (
          <Button variant="primary" size="xl" trailingIcon={ArrowRight} onClick={() => goToStage(currentStage(status, ack, live), false)}>
            {t("welcome.resume")}
          </Button>
        ) : (
          <div className="relative">
            <div className="absolute -inset-3 animate-breathe rounded-3xl bg-gold-400/25 blur-2xl" />
            <Button variant="primary" size="xl" trailingIcon={ArrowRight} onClick={() => acknowledge("welcome")} className="relative">
              {t("welcome.cta")}
            </Button>
          </div>
        )}
      </motion.div>

      <div className="mt-12 grid w-full grid-cols-3 gap-4 text-left">
        <Pillar icon={ShieldCheck} tone="frost" title={t("welcome.pillar1Title")}>
          {t("welcome.pillar1Body")}
        </Pillar>
        <Pillar icon={History} tone="gold" title={t("welcome.pillar2Title")}>
          {t("welcome.pillar2Body")}
        </Pillar>
        <Pillar icon={BrainCircuit} tone="violet" title={t("welcome.pillar3Title")}>
          {t("welcome.pillar3Body")}
        </Pillar>
      </div>

      <motion.div variants={stageItem} className="mt-8 flex w-full flex-col items-center gap-3">
        <span className="text-[11px] font-semibold tracking-[0.22em] text-snow-400 uppercase">{t("welcome.needs")}</span>
        <div className="flex flex-wrap justify-center gap-2.5">
          <Need icon={Store}>{t("welcome.need1")}</Need>
          <Need icon={HardDrive}>{t("welcome.need2")}</Need>
          <Need icon={Smartphone}>{t("welcome.need3")}</Need>
        </div>
      </motion.div>
    </div>
  );
}

const toneMap = {
  frost: { icon: "text-frost-200 bg-frost-400/12 border-frost-400/25", glow: "rgb(111 211 247 / 0.16)" },
  gold: { icon: "text-gold-200 bg-gold-400/12 border-gold-400/25", glow: "rgb(233 196 106 / 0.16)" },
  violet: { icon: "text-violet-200 bg-aurora-violet/12 border-aurora-violet/25", glow: "rgb(167 139 250 / 0.18)" },
} as const;

/** A card that tilts toward the pointer and follows it with a soft light. */
function Pillar({ icon: Icon, title, children, tone }: { icon: LucideIcon; title: string; children: ReactNode; tone: keyof typeof toneMap }) {
  const px = useMotionValue(0.5);
  const py = useMotionValue(0.5);
  const rx = useSpring(useTransform(py, [0, 1], [7, -7]), { stiffness: 200, damping: 20 });
  const ry = useSpring(useTransform(px, [0, 1], [-9, 9]), { stiffness: 200, damping: 20 });
  const lx = useTransform(px, (v) => `${v * 100}%`);
  const ly = useTransform(py, (v) => `${v * 100}%`);
  const light = useMotionTemplate`radial-gradient(240px circle at ${lx} ${ly}, ${toneMap[tone].glow}, transparent 70%)`;

  return (
    <motion.div variants={stageItem} style={{ perspective: 900 }}>
      <motion.div
        onPointerMove={(e) => {
          const r = e.currentTarget.getBoundingClientRect();
          px.set((e.clientX - r.left) / r.width);
          py.set((e.clientY - r.top) / r.height);
        }}
        onPointerLeave={() => {
          px.set(0.5);
          py.set(0.5);
        }}
        whileHover={{ y: -4 }}
        style={{ rotateX: rx, rotateY: ry, transformStyle: "preserve-3d" }}
        className="glass relative h-full overflow-hidden rounded-2xl p-5"
      >
        <motion.div className="pointer-events-none absolute inset-0" style={{ background: light }} />
        <div className={`relative grid size-10 place-items-center rounded-xl border ${toneMap[tone].icon}`} style={{ transform: "translateZ(30px)" }}>
          <Icon className="size-5" strokeWidth={1.9} />
        </div>
        <h3 className="relative mt-4 text-[15px] font-semibold text-snow-50" style={{ transform: "translateZ(20px)" }}>
          {title}
        </h3>
        <p className="relative mt-1.5 text-[13px] leading-relaxed text-snow-300">{children}</p>
      </motion.div>
    </motion.div>
  );
}

function Need({ icon: Icon, children }: { icon: LucideIcon; children: ReactNode }) {
  return (
    <span className="inline-flex items-center gap-2 rounded-full border border-white/10 bg-white/[0.04] px-3.5 py-1.5 text-[12.5px] text-snow-200">
      <Icon className="size-3.5 text-frost-300" />
      {children}
    </span>
  );
}
