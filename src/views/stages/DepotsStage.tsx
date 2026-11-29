import clsx from "clsx";
import type { LucideIcon } from "lucide-react";
import { Info, KeyRound, QrCode, Server } from "lucide-react";
import { AnimatePresence, motion } from "motion/react";
import { useEffect, useState } from "react";
import { SteamQr } from "@/components/SteamQr";
import { Badge, Field, SectionLabel, StageBlock, inputClass } from "@/components/ui";
import { useT } from "@/lib/i18n";
import { EASE_OUT_EXPO, spring } from "@/lib/motion";
import { useStore } from "@/lib/store";
import type { SteamLogin } from "@/lib/types";
import { StageShell, useStage } from "./StageShell";

const DEPOTS = [
  { id: 489831, label: "Game", manifest: "7848722008564294070" },
  { id: 489832, label: "Launcher", manifest: "8702665189575304780" },
  { id: 489833, label: "English", manifest: "2289561010626853674" },
];

export function DepotsStage() {
  const t = useT();
  const { status, state } = useStage("depots");
  const saveSettings = useStore((s) => s.saveSettings);
  const qr = useStore((s) => s.qr);
  const signedIn = useStore((s) => s.qrSignedIn);
  const login = status.settings.steamLogin;
  const running = state === "running";
  const [username, setUsername] = useState(status.settings.steamUsername ?? "");

  useEffect(() => setUsername(status.settings.steamUsername ?? ""), [status.settings.steamUsername]);

  const showQr = login === "qr" && (running || qr !== null || signedIn);
  const alreadyTarget = status.stockGame?.isTargetVersion === true;

  return (
    <StageShell
      id="depots"
      runLabel={t("depots.run")}
      canRun={status.stockGame !== null && (login === "qr" || username.trim().length > 0)}
    >
      <AnimatePresence initial={false}>
        {showQr && (
          <motion.div
            key="qr"
            initial={{ opacity: 0, height: 0, scale: 0.98 }}
            animate={{ opacity: 1, height: "auto", scale: 1 }}
            exit={{ opacity: 0, height: 0, scale: 0.98 }}
            transition={{ duration: 0.55, ease: EASE_OUT_EXPO }}
            className="overflow-hidden"
          >
            <div className="glass-strong gold-ring rounded-3xl p-7">
              <SteamQr rows={qr?.rows ?? null} signedIn={signedIn} />
            </div>
          </motion.div>
        )}
      </AnimatePresence>

      {alreadyTarget && !running && (
        <StageBlock className="flex items-center gap-3 px-5 py-4">
          <Info className="size-4.5 shrink-0 text-frost-300" />
          <p className="text-[13.5px] text-frost-100">{t("depots.skippedNote")}</p>
        </StageBlock>
      )}

      <StageBlock className="p-6">
        <SectionLabel>{t("depots.login")}</SectionLabel>
        <div className="mt-4 grid grid-cols-2 gap-3">
          <LoginOption
            value="qr"
            current={login}
            icon={QrCode}
            title={t("depots.qr")}
            body={t("depots.qrBody")}
            badge={t("depots.recommended")}
            disabled={running}
            onSelect={(v) => void saveSettings({ steamLogin: v })}
          />
          <LoginOption
            value="username"
            current={login}
            icon={KeyRound}
            title={t("depots.username")}
            body={t("depots.usernameBody")}
            disabled={running}
            onSelect={(v) => void saveSettings({ steamLogin: v })}
          />
        </div>
        <AnimatePresence initial={false}>
          {login === "username" && (
            <motion.div
              key="user"
              initial={{ opacity: 0, height: 0 }}
              animate={{ opacity: 1, height: "auto" }}
              exit={{ opacity: 0, height: 0 }}
              transition={{ duration: 0.4, ease: EASE_OUT_EXPO }}
              className="overflow-hidden"
            >
              <Field label={t("depots.usernameLabel")} className="pt-5">
                <input
                  className={inputClass}
                  value={username}
                  disabled={running}
                  spellCheck={false}
                  autoComplete="off"
                  onChange={(e) => setUsername(e.target.value)}
                  onBlur={() => void saveSettings({ steamUsername: username.trim() || null })}
                />
              </Field>
            </motion.div>
          )}
        </AnimatePresence>
      </StageBlock>

      <StageBlock className="p-6">
        <SectionLabel>{t("depots.depots")}</SectionLabel>
        <ul className="mt-4 flex flex-col divide-y divide-white/[0.05]">
          {DEPOTS.map((d, i) => (
            <motion.li
              key={d.id}
              initial={{ opacity: 0, x: -10 }}
              animate={{ opacity: 1, x: 0 }}
              transition={{ delay: 0.25 + i * 0.08, duration: 0.5, ease: EASE_OUT_EXPO }}
              className="flex items-center gap-3 py-2.5"
            >
              <Server className="size-4 text-frost-300" strokeWidth={1.8} />
              <span className="font-mono text-[12.5px] text-snow-100">{d.id}</span>
              <Badge tone="muted">{d.label}</Badge>
              <span className="ml-auto font-mono text-[11.5px] text-snow-400">manifest {d.manifest}</span>
            </motion.li>
          ))}
        </ul>
      </StageBlock>
    </StageShell>
  );
}

function LoginOption({
  value,
  current,
  icon: Icon,
  title,
  body,
  badge,
  disabled,
  onSelect,
}: {
  value: SteamLogin;
  current: SteamLogin;
  icon: LucideIcon;
  title: string;
  body: string;
  badge?: string;
  disabled?: boolean;
  onSelect: (value: SteamLogin) => void;
}) {
  const active = value === current;
  return (
    <motion.button
      type="button"
      disabled={disabled}
      onClick={() => onSelect(value)}
      whileHover={disabled ? undefined : { y: -2 }}
      whileTap={disabled ? undefined : { scale: 0.98 }}
      className={clsx(
        "relative flex flex-col items-start gap-2 rounded-2xl border p-4 text-left transition-colors duration-300 disabled:opacity-50",
        active ? "border-transparent" : "border-white/8 bg-black/20 hover:border-white/15",
      )}
    >
      {active && (
        <motion.span
          layoutId="login-option"
          transition={spring}
          className="absolute inset-0 rounded-2xl border border-gold-400/45 bg-gold-400/[0.07] shadow-[0_0_30px_-10px_rgb(233_196_106/0.6)]"
        />
      )}
      <div className="relative flex w-full items-center gap-2.5">
        <span
          className={clsx(
            "grid size-9 place-items-center rounded-xl border transition-colors",
            active ? "border-gold-400/40 bg-gold-400/15 text-gold-200" : "border-white/10 bg-white/[0.04] text-frost-200",
          )}
        >
          <Icon className="size-4.5" strokeWidth={1.9} />
        </span>
        <span className="text-[14.5px] font-semibold text-snow-50">{title}</span>
        {badge && (
          <Badge tone="gold" className="ml-auto">
            {badge}
          </Badge>
        )}
      </div>
      <p className="relative text-[12.5px] leading-relaxed text-snow-400">{body}</p>
    </motion.button>
  );
}
