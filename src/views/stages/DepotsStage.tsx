import clsx from "clsx";
import type { LucideIcon } from "lucide-react";
import {
  CircleAlert,
  CircleCheck,
  CircleDashed,
  Info,
  KeyRound,
  LoaderCircle,
  QrCode,
  Server,
  SquareTerminal,
  Terminal,
} from "lucide-react";
import { AnimatePresence, motion } from "motion/react";
import { useEffect, useState } from "react";
import { ProgressBar } from "@/components/ProgressBar";
import { SteamQr } from "@/components/SteamQr";
import { Badge, Button, CopyButton, Field, SectionLabel, StageBlock, inputClass } from "@/components/ui";
import { formatBytes } from "@/lib/format";
import { useT } from "@/lib/i18n";
import { EASE_OUT_EXPO, spring } from "@/lib/motion";
import { useStore } from "@/lib/store";
import type { ConsoleDepot, ConsoleDepotState, ConsoleStatus, SteamLogin } from "@/lib/types";
import { StageShell, useStage } from "./StageShell";

/** Same pins as `DOWNGRADE_DEPOTS` in crates/core/src/constants.rs. */
const DEPOTS = [
  { id: 489831, label: "depots.depotData", manifest: "7848722008564294070" },
  { id: 489832, label: "depots.depotCore", manifest: "8702665189575304780" },
  { id: 489833, label: "depots.depotExe", manifest: "2289561010626853674" },
] as const;

const labelOf = (depotId: number): string => DEPOTS.find((d) => d.id === depotId)?.label ?? "depots.depotData";

/** Polls the Steam client's console downloads while the console route is selected. */
function useConsoleStatus(enabled: boolean): ConsoleStatus | null {
  const backend = useStore((s) => s.backend);
  const [status, setStatus] = useState<ConsoleStatus | null>(null);
  useEffect(() => {
    if (!enabled || !backend) return;
    let alive = true;
    const tick = async () => {
      try {
        const next = await backend.steamConsoleStatus();
        if (alive) setStatus(next);
      } catch {
        /* Steam folder unreadable for a moment; try again on the next tick */
      }
    };
    void tick();
    const timer = window.setInterval(() => void tick(), 1200);
    return () => {
      alive = false;
      window.clearInterval(timer);
    };
  }, [enabled, backend]);
  return status;
}

export function DepotsStage() {
  const t = useT();
  const { status, state } = useStage("depots");
  const saveSettings = useStore((s) => s.saveSettings);
  const qr = useStore((s) => s.qr);
  const signedIn = useStore((s) => s.qrSignedIn);
  const login = status.settings.steamLogin;
  const running = state === "running";
  const [username, setUsername] = useState(status.settings.steamUsername ?? "");
  const consoleMode = login === "steam-console";
  const consoleStatus = useConsoleStatus(consoleMode);

  useEffect(() => setUsername(status.settings.steamUsername ?? ""), [status.settings.steamUsername]);

  const showQr = login === "qr" && (running || qr !== null || signedIn);
  const alreadyTarget = status.stockGame?.isTargetVersion === true;
  const steamMissing = consoleMode && consoleStatus?.steamFound === false;
  const select = (v: SteamLogin) => void saveSettings({ steamLogin: v });

  return (
    <StageShell
      id="depots"
      runLabel={consoleMode ? t("depots.start") : t("depots.run")}
      canRun={status.stockGame !== null && !steamMissing && (login !== "username" || username.trim().length > 0)}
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
        <div className="mt-4 grid grid-cols-3 gap-3">
          <LoginOption
            value="steam-console"
            current={login}
            icon={SquareTerminal}
            title={t("depots.console")}
            body={t("depots.consoleBody")}
            badge={t("depots.recommended")}
            disabled={running}
            onSelect={select}
          />
          <LoginOption
            value="qr"
            current={login}
            icon={QrCode}
            title={t("depots.qr")}
            body={t("depots.qrBody")}
            disabled={running}
            onSelect={select}
          />
          <LoginOption
            value="username"
            current={login}
            icon={KeyRound}
            title={t("depots.username")}
            body={t("depots.usernameBody")}
            disabled={running}
            onSelect={select}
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

      <AnimatePresence mode="wait" initial={false}>
        {consoleMode ? (
          <motion.div
            key="console"
            initial={{ opacity: 0, y: 12 }}
            animate={{ opacity: 1, y: 0 }}
            exit={{ opacity: 0, y: -8 }}
            transition={{ duration: 0.45, ease: EASE_OUT_EXPO }}
          >
            <ConsoleCard status={consoleStatus} running={running} />
          </motion.div>
        ) : (
          <motion.div
            key="pinned"
            initial={{ opacity: 0, y: 12 }}
            animate={{ opacity: 1, y: 0 }}
            exit={{ opacity: 0, y: -8 }}
            transition={{ duration: 0.45, ease: EASE_OUT_EXPO }}
          >
            <PinnedDepots />
          </motion.div>
        )}
      </AnimatePresence>
    </StageShell>
  );
}

function PinnedDepots() {
  const t = useT();
  return (
    <StageBlock className="p-6">
      <SectionLabel>{t("depots.depots")}</SectionLabel>
      <ul className="mt-4 flex flex-col divide-y divide-white/[0.05]">
        {DEPOTS.map((d, i) => (
          <motion.li
            key={d.id}
            initial={{ opacity: 0, x: -10 }}
            animate={{ opacity: 1, x: 0 }}
            transition={{ delay: 0.1 + i * 0.08, duration: 0.5, ease: EASE_OUT_EXPO }}
            className="flex items-center gap-3 py-2.5"
          >
            <Server className="size-4 text-frost-300" strokeWidth={1.8} />
            <span className="font-mono text-[12.5px] text-snow-100">{d.id}</span>
            <Badge tone="muted">{t(d.label)}</Badge>
            <span className="ml-auto font-mono text-[11.5px] text-snow-400">manifest {d.manifest}</span>
          </motion.li>
        ))}
      </ul>
    </StageBlock>
  );
}

function ConsoleCard({ status, running }: { status: ConsoleStatus | null; running: boolean }) {
  const t = useT();
  const backend = useStore((s) => s.backend);
  const depots: ConsoleDepot[] =
    status?.depots ??
    DEPOTS.map((d) => ({
      depotId: d.id,
      manifestId: d.manifest,
      description: "",
      command: `download_depot 489830 ${d.id} ${d.manifest}`,
      state: "waiting",
      bytes: 0,
      totalBytes: null,
      files: null,
      message: null,
      confirmed: false,
    }));
  const ready = depots.filter((d) => d.state === "ready").length;

  return (
    <StageBlock className="p-6" glow={running ? "teal" : null}>
      <div className="flex flex-wrap items-center gap-3">
        <span className="grid size-9 place-items-center rounded-xl border border-frost-400/30 bg-frost-400/10 text-frost-200">
          <Terminal className="size-4.5" strokeWidth={1.9} />
        </span>
        <div className="min-w-0 flex-1">
          <h3 className="text-[15px] font-semibold text-snow-50">{t("depots.consoleTitle")}</h3>
          <p className="text-[12px] text-snow-400">
            {t("depots.consoleCount", { ready, total: depots.length })}
          </p>
        </div>
        <Button size="sm" variant="frost" icon={SquareTerminal} onClick={() => void backend?.openSteam("console")}>
          {t("depots.consoleOpen")}
        </Button>
      </div>

      <ol className="mt-5 grid gap-2.5 text-[13px] leading-relaxed text-snow-300">
        {(["depots.consoleStep1", "depots.consoleStep2", "depots.consoleStep3"] as const).map((key, i) => (
          <li key={key} className="flex gap-3">
            <span className="grid size-5.5 shrink-0 place-items-center rounded-full border border-gold-400/35 bg-gold-400/10 text-[11px] font-semibold text-gold-200">
              {i + 1}
            </span>
            <span>{t(key)}</span>
          </li>
        ))}
      </ol>

      <ul className="mt-5 flex flex-col gap-2.5">
        {depots.map((d, i) => (
          <motion.li
            key={d.depotId}
            initial={{ opacity: 0, x: -10 }}
            animate={{ opacity: 1, x: 0 }}
            transition={{ delay: 0.08 + i * 0.07, duration: 0.5, ease: EASE_OUT_EXPO }}
          >
            <DepotRow depot={d} />
          </motion.li>
        ))}
      </ul>

      {status?.steamFound === false ? (
        <p className="mt-4 flex items-start gap-2 text-[12.5px] text-ember-200">
          <CircleAlert className="mt-0.5 size-4 shrink-0" />
          {t("depots.consoleNoSteam")}
        </p>
      ) : (
        <p className="mt-4 flex items-start gap-2 text-[12px] leading-relaxed text-snow-500">
          <Info className="mt-0.5 size-3.5 shrink-0" />
          {t("depots.consoleSize")}
        </p>
      )}
    </StageBlock>
  );
}

const STATE_ICON: Record<ConsoleDepotState, LucideIcon> = {
  waiting: CircleDashed,
  downloading: LoaderCircle,
  ready: CircleCheck,
  failed: CircleAlert,
};

const STATE_LABEL: Record<ConsoleDepotState, string> = {
  waiting: "depots.stateWaiting",
  downloading: "depots.stateDownloading",
  ready: "depots.stateReady",
  failed: "depots.stateFailed",
};

function DepotRow({ depot }: { depot: ConsoleDepot }) {
  const t = useT();
  const Icon = STATE_ICON[depot.state];
  const fraction =
    depot.state === "ready" ? 1 : depot.totalBytes ? Math.min(1, depot.bytes / depot.totalBytes) : null;
  const tone =
    depot.state === "ready" ? "gold" : depot.state === "failed" ? "ember" : depot.state === "downloading" ? "teal" : "muted";

  return (
    <div
      className={clsx(
        "rounded-2xl border px-4 py-3 transition-colors duration-500",
        depot.state === "ready"
          ? "border-gold-400/25 bg-gold-400/[0.05]"
          : depot.state === "failed"
            ? "border-ember-400/30 bg-ember-400/[0.06]"
            : depot.state === "downloading"
              ? "border-aurora-teal/30 bg-aurora-teal/[0.05]"
              : "border-white/8 bg-black/20",
      )}
    >
      <div className="flex items-center gap-3">
        <AnimatePresence mode="wait" initial={false}>
          <motion.span
            key={depot.state}
            initial={{ scale: 0.6, opacity: 0 }}
            animate={{ scale: 1, opacity: 1 }}
            exit={{ scale: 0.6, opacity: 0 }}
            transition={spring}
            className={clsx(
              "grid size-7 shrink-0 place-items-center",
              depot.state === "ready" && "text-gold-300",
              depot.state === "failed" && "text-ember-300",
              depot.state === "downloading" && "text-aurora-teal",
              depot.state === "waiting" && "text-snow-500",
            )}
          >
            <Icon className={clsx("size-4.5", depot.state === "downloading" && "animate-spin")} strokeWidth={2} />
          </motion.span>
        </AnimatePresence>
        <div className="min-w-0 flex-1">
          <div className="flex items-center gap-2">
            <span className="text-[13.5px] font-medium text-snow-100">{t(labelOf(depot.depotId))}</span>
            <Badge tone={tone} pulse={depot.state === "downloading"}>
              {t(STATE_LABEL[depot.state])}
            </Badge>
            {(depot.state === "downloading" || depot.state === "ready") && depot.bytes > 0 && (
              <span className="font-mono text-[11px] text-snow-400">
                {formatBytes(depot.bytes)}
                {depot.totalBytes && depot.state === "downloading" ? ` / ${formatBytes(depot.totalBytes)}` : ""}
              </span>
            )}
          </div>
          <code className="mt-1 block truncate font-mono text-[11.5px] text-frost-200/90 select-all">{depot.command}</code>
        </div>
        <CopyButton text={depot.command} />
      </div>
      <AnimatePresence initial={false}>
        {depot.state === "downloading" && (
          <motion.div
            key="bar"
            initial={{ opacity: 0, height: 0 }}
            animate={{ opacity: 1, height: "auto" }}
            exit={{ opacity: 0, height: 0 }}
            transition={{ duration: 0.35, ease: EASE_OUT_EXPO }}
            className="overflow-hidden"
          >
            <ProgressBar fraction={fraction} active tone="teal" size="sm" className="mt-3" />
          </motion.div>
        )}
        {depot.state === "failed" && (
          <motion.p
            key="failed"
            initial={{ opacity: 0, height: 0 }}
            animate={{ opacity: 1, height: "auto" }}
            exit={{ opacity: 0, height: 0 }}
            className="mt-2 overflow-hidden text-[12px] leading-relaxed text-ember-200"
          >
            {depot.message ? `${depot.message}. ` : ""}
            {t("depots.consoleFailed")}
          </motion.p>
        )}
      </AnimatePresence>
    </div>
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
      <div className="relative flex w-full flex-wrap items-center gap-2.5">
        <span
          className={clsx(
            "grid size-9 place-items-center rounded-xl border transition-colors",
            active ? "border-gold-400/40 bg-gold-400/15 text-gold-200" : "border-white/10 bg-white/[0.04] text-frost-200",
          )}
        >
          <Icon className="size-4.5" strokeWidth={1.9} />
        </span>
        <span className="text-[14px] font-semibold text-snow-50">{title}</span>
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
