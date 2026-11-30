import { ArrowRight, Crown, ExternalLink, Eye, EyeOff, Heart, Link2, ShieldCheck, Unlink, UserRound } from "lucide-react";
import { AnimatePresence, motion } from "motion/react";
import { useState } from "react";
import { Badge, Button, StageBlock, Switch, inputClass } from "@/components/ui";
import { useT } from "@/lib/i18n";
import type { Variants } from "motion/react";
import { EASE_OUT_EXPO, bouncy, stageItem } from "@/lib/motion";
import { useStore } from "@/lib/store";
import { StageShell, useStage } from "./StageShell";

const API_KEYS_URL = "https://next.nexusmods.com/settings/api-keys";

// These cards swap in after the stage has entered, so they drive their own variants (the
// StageBlock inside follows them); inheriting the stage's would leave it hidden.
const connectedCard: Variants = {
  enter: { opacity: 0, scale: 0.96, filter: "blur(6px)" },
  center: { opacity: 1, scale: 1, filter: "blur(0px)", transition: { duration: 0.55, ease: EASE_OUT_EXPO } },
  exit: { opacity: 0, scale: 0.97, transition: { duration: 0.3, ease: EASE_OUT_EXPO } },
};
const formCard: Variants = {
  enter: { opacity: 0, y: 10 },
  center: { opacity: 1, y: 0, transition: { duration: 0.45, ease: EASE_OUT_EXPO } },
  exit: { opacity: 0, y: -10, transition: { duration: 0.3, ease: EASE_OUT_EXPO } },
};

export function NexusStage() {
  const t = useT();
  const { status } = useStage("nexus");
  const backend = useStore((s) => s.backend);
  const refresh = useStore((s) => s.refresh);
  const toast = useStore((s) => s.toast);
  const goToStage = useStore((s) => s.goToStage);
  const [key, setKey] = useState("");
  const [reveal, setReveal] = useState(false);
  const [share, setShare] = useState(true);
  const [busy, setBusy] = useState(backend?.preview?.id === "nexus-running");
  const [error, setError] = useState<string | null>(backend?.preview?.id === "nexus-failed" ? t("nexus.invalidKey") : null);
  const account = status.settings.nexus;

  const connect = async () => {
    if (!backend || key.trim().length === 0) return;
    setBusy(true);
    setError(null);
    try {
      await backend.nexusConnect(key.trim(), share);
      setKey("");
      toast("success", t("toast.nexusConnected"));
      await refresh();
    } catch (e) {
      const language = useStore.getState().language;
      setError(language === "pt-BR" ? t("nexus.invalidKey") : e instanceof Error ? e.message : String(e));
    } finally {
      setBusy(false);
    }
  };

  const disconnect = async () => {
    if (!backend) return;
    setBusy(true);
    try {
      await backend.nexusDisconnect();
      await refresh();
    } finally {
      setBusy(false);
    }
  };

  return (
    <StageShell id="nexus" hideControls>
      <AnimatePresence mode="wait">
        {account ? (
          <motion.div key="connected" variants={connectedCard} initial="enter" animate="center" exit="exit">
            <StageBlock glow="gold" className="flex items-center gap-5 p-6">
              <motion.div
                initial={{ scale: 0.4, rotate: -20 }}
                animate={{ scale: 1, rotate: 0 }}
                transition={bouncy}
                className="grid size-16 place-items-center rounded-2xl bg-[radial-gradient(circle_at_30%_20%,var(--color-gold-200),var(--color-gold-500)_60%,var(--color-gold-700))] font-display text-[26px] font-bold text-ink-950 shadow-[0_10px_40px_-10px_rgb(233_196_106/0.8)]"
              >
                {account.name.slice(0, 1).toUpperCase()}
              </motion.div>
              <div className="min-w-0 flex-1">
                <div className="text-[12px] text-snow-400">{t("nexus.connectedAs", { name: "" }).trim()}</div>
                <div className="mt-0.5 truncate font-display text-[22px] font-semibold text-snow-50">{account.name}</div>
                <div className="mt-2 flex flex-wrap gap-2">
                  {account.isPremium ? (
                    <Badge tone="gold" icon={Crown}>
                      {t("nexus.premium")}
                    </Badge>
                  ) : account.isSupporter ? (
                    <Badge tone="violet" icon={Heart}>
                      {t("nexus.supporter")}
                    </Badge>
                  ) : (
                    <Badge tone="amber" icon={UserRound}>
                      {t("nexus.free")}
                    </Badge>
                  )}
                  {account.sharedWithMo2 && (
                    <Badge tone="frost" icon={Link2}>
                      Mod Organizer 2
                    </Badge>
                  )}
                  <Badge tone="moss" icon={ShieldCheck}>
                    {t("nexus.credentialManager")}
                  </Badge>
                </div>
              </div>
              <Button variant="ghost" icon={Unlink} loading={busy} onClick={() => void disconnect()}>
                {t("nexus.disconnect")}
              </Button>
            </StageBlock>
            {!account.isPremium && (
              <p className="mt-3 flex items-start gap-2 px-1 text-[12.5px] leading-relaxed text-amber-200">
                <Crown className="mt-0.5 size-3.5 shrink-0" />
                {t("nexus.freeNote")}
              </p>
            )}
          </motion.div>
        ) : (
          <motion.div key="form" variants={formCard} initial="enter" animate="center" exit="exit">
            <StageBlock className="p-6">
              <motion.div
                className="relative"
                animate={error ? { x: [0, -8, 8, -5, 5, 0] } : { x: 0 }}
                transition={{ duration: 0.45 }}
              >
                <input
                  className={`${inputClass} h-12 pr-12 font-mono text-[13px] ${error ? "border-ember-400/60" : ""}`}
                  type={reveal ? "text" : "password"}
                  value={key}
                  placeholder={t("nexus.placeholder")}
                  spellCheck={false}
                  autoComplete="off"
                  onChange={(e) => {
                    setKey(e.target.value);
                    setError(null);
                  }}
                  onKeyDown={(e) => e.key === "Enter" && void connect()}
                />
                <button
                  type="button"
                  onClick={() => setReveal((v) => !v)}
                  className="absolute top-1/2 right-2 grid size-8 -translate-y-1/2 place-items-center rounded-lg text-snow-400 transition-colors hover:bg-white/[0.06] hover:text-snow-50"
                >
                  {reveal ? <EyeOff className="size-4" /> : <Eye className="size-4" />}
                </button>
              </motion.div>
              <AnimatePresence>
                {error && (
                  <motion.p
                    initial={{ opacity: 0, height: 0 }}
                    animate={{ opacity: 1, height: "auto" }}
                    exit={{ opacity: 0, height: 0 }}
                    className="mt-2 text-[12.5px] text-ember-300"
                  >
                    {error}
                  </motion.p>
                )}
              </AnimatePresence>
              <p className="mt-3 text-[12.5px] leading-relaxed text-snow-400">{t("nexus.howTo")}</p>

              <div className="mt-5 flex items-center justify-between gap-4 rounded-xl border border-white/8 bg-black/20 px-4 py-3">
                <span className="text-[13.5px] text-snow-200">{t("nexus.shareMo2")}</span>
                <Switch checked={share} onChange={setShare} tone="frost" label={t("nexus.shareMo2")} />
              </div>

              <div className="mt-6 flex flex-wrap gap-3">
                <Button variant="primary" size="lg" icon={Link2} loading={busy} disabled={key.trim().length === 0} onClick={() => void connect()}>
                  {busy ? t("nexus.connecting") : t("nexus.connect")}
                </Button>
                <Button variant="secondary" size="lg" icon={ExternalLink} onClick={() => void backend?.openLink(API_KEYS_URL)}>
                  {t("nexus.getKey")}
                </Button>
              </div>
            </StageBlock>
          </motion.div>
        )}
      </AnimatePresence>

      {account && (
        <motion.div className="flex gap-3" variants={stageItem} initial="enter" animate="center">
          <Button variant="primary" size="lg" trailingIcon={ArrowRight} onClick={() => goToStage("modlist", false)}>
            {t("common.next")}
          </Button>
        </motion.div>
      )}
    </StageShell>
  );
}
