import type { LucideIcon } from "lucide-react";
import { ArrowRight, Castle, Home, Play, Sparkles, Swords } from "lucide-react";
import { motion } from "motion/react";
import { Badge, Button, SectionLabel, StageBlock, Switch } from "@/components/ui";
import { useT } from "@/lib/i18n";
import { stagger, stageItem } from "@/lib/motion";
import { useStore } from "@/lib/store";
import { StageShell, useStage } from "./StageShell";

const BASE_DLC: { name: string; icon: LucideIcon; hue: string }[] = [
  { name: "Dawnguard", icon: Castle, hue: "from-rose-400/25 to-violet-500/10 text-rose-200" },
  { name: "Hearthfire", icon: Home, hue: "from-amber-300/25 to-orange-500/10 text-amber-200" },
  { name: "Dragonborn", icon: Swords, hue: "from-teal-300/25 to-cyan-500/10 text-teal-200" },
];

export function DlcStage() {
  const t = useT();
  const { status } = useStage("dlc");
  const backend = useStore((s) => s.backend);
  const saveSettings = useStore((s) => s.saveSettings);
  const acknowledge = useStore((s) => s.acknowledge);
  const cc = status.sourceGame?.creationClubPlugins ?? status.stockGame?.creationClubPlugins ?? 0;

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

      <StageBlock glow={cc > 0 ? "frost" : null} className="p-6">
        <div className="flex items-start gap-4">
          <div className="grid size-12 shrink-0 place-items-center rounded-2xl border border-aurora-violet/25 bg-aurora-violet/10 text-violet-200">
            <Sparkles className="size-6" strokeWidth={1.8} />
          </div>
          <div className="flex-1">
            <div className="flex items-center gap-2">
              <h3 className="font-display text-[18px] font-semibold text-snow-50">
                {cc > 0 ? t("dlc.detected", { count: cc }) : t("dlc.none")}
              </h3>
              {cc > 0 && <Badge tone="violet">Anniversary</Badge>}
            </div>
            {cc === 0 && <p className="mt-1.5 text-[13.5px] leading-relaxed text-snow-300">{t("dlc.noneBody")}</p>}
            {cc === 0 && (
              <Button className="mt-4" variant="secondary" icon={Play} onClick={() => void backend?.openSteam("run")}>
                {t("dlc.launch")}
              </Button>
            )}
          </div>
        </div>

        <motion.div variants={stageItem} className="mt-6 flex items-start gap-4 rounded-xl border border-white/8 bg-black/20 p-4">
          <div className="flex-1">
            <div className="text-[14px] font-medium text-snow-50">{t("dlc.keep")}</div>
            <p className="mt-1 text-[12.5px] leading-relaxed text-snow-400">{t("dlc.keepBody")}</p>
          </div>
          <Switch
            checked={status.settings.keepCreationClub}
            onChange={(v) => void saveSettings({ keepCreationClub: v })}
            label={t("dlc.keep")}
          />
        </motion.div>
      </StageBlock>

      <motion.div variants={stageItem}>
        <Button variant="primary" size="lg" trailingIcon={ArrowRight} onClick={() => acknowledge("dlc")}>
          {t("dlc.continue")}
        </Button>
      </motion.div>
    </StageShell>
  );
}
