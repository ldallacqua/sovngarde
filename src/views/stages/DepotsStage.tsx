import clsx from "clsx";
import { Info, KeyRound, QrCode, Server, SquareTerminal, type LucideIcon } from "lucide-react";
import { useEffect, useState } from "react";
import { SteamQr } from "@/components/SteamQr";
import { Field, SectionLabel, StageBlock, inputClass } from "@/components/ui";
import { useT } from "@/lib/i18n";
import { useStore } from "@/lib/store";
import type { SteamLogin } from "@/lib/types";
import { StageShell, useStage } from "./StageShell";

const METHODS = [
  { value: "steam-console", icon: SquareTerminal, title: "depots.console", body: "depots.consoleBody" },
  { value: "qr", icon: QrCode, title: "depots.qr", body: "depots.qrBody" },
  { value: "username", icon: KeyRound, title: "depots.username", body: "depots.usernameBody" },
] satisfies { value: SteamLogin; icon: LucideIcon; title: string; body: string }[];

export function DepotsStage() {
  const t = useT();
  const { status, state } = useStage("depots");
  const saveSettings = useStore((s) => s.saveSettings);
  const qr = useStore((s) => s.qr);
  const signedIn = useStore((s) => s.qrSignedIn);
  const running = useStore((s) => s.running);
  const run = useStore((s) => s.run);
  const login = status.settings.steamLogin;
  const [username, setUsername] = useState(status.settings.steamUsername ?? "");
  const consoleMode = login === "steam-console";
  const showQr = login === "qr" && state === "running";
  const alreadyTarget = status.stockGame?.isTargetVersion === true;
  const steamMissing = consoleMode && !status.steamInstalled;
  const usernameChanged = login === "username" && username.trim() !== status.settings.steamUsername;

  useEffect(() => setUsername(status.settings.steamUsername ?? ""), [status.settings.steamUsername]);

  const start = async (steps: Parameters<typeof run>[0]) => {
    if (usernameChanged) await saveSettings({ steamUsername: username.trim() || null });
    await run(steps);
  };

  return (
    <StageShell
      id="depots"
      hideLive={(consoleMode && !alreadyTarget) || (showQr && !signedIn)}
      runLabel={consoleMode ? t("depots.start") : t("depots.run")}
      canRun={status.stockGame !== null && !steamMissing && (login !== "username" || username.trim().length > 0)}
      onRun={(steps) => void start(steps)}
    >
      {showQr && (
        <StageBlock className="p-5">
          <SteamQr rows={qr?.rows ?? null} signedIn={signedIn} />
        </StageBlock>
      )}

      {alreadyTarget ? (
        <StageBlock className="flex items-center gap-3 px-5 py-4">
          <Info className="size-4.5 shrink-0 text-frost-300" />
          <p className="text-[13.5px] text-frost-100">{t("depots.skippedNote")}</p>
        </StageBlock>
      ) : state !== "running" && (
        <StageBlock className="p-5">
          <SectionLabel>{t("depots.login")}</SectionLabel>
          <div className="mt-3 grid grid-cols-3 gap-3">
            {METHODS.map(({ value, icon: Icon, title, body }) => (
              <button
                key={value}
                type="button"
                aria-pressed={login === value}
                disabled={running}
                onClick={() => void saveSettings({ steamLogin: value })}
                className={clsx(
                  "flex flex-col items-start gap-2 rounded-xl border px-3.5 py-3 text-left transition-colors",
                  login === value ? "border-gold-400/55 bg-gold-400/[0.10]" : "border-white/10 bg-black/20 hover:border-white/25",
                  running && login !== value && "opacity-60",
                )}
              >
                <span className="flex items-center gap-2 text-sm font-semibold text-snow-50">
                  <Icon className={clsx("size-4.5 shrink-0", login === value ? "text-gold-200" : "text-frost-200")} />
                  {t(title)}
                </span>
                <span className="text-[12.5px] leading-relaxed text-snow-300">{t(body)}</span>
              </button>
            ))}
          </div>
          {login === "username" && (
            <Field label={t("depots.usernameLabel")} className="mt-3 max-w-sm">
              <input
                className={inputClass}
                value={username}
                disabled={running}
                spellCheck={false}
                autoComplete="off"
                onChange={(event) => setUsername(event.target.value)}
                onBlur={() => { if (usernameChanged) void saveSettings({ steamUsername: username.trim() || null }); }}
              />
            </Field>
          )}
          {!status.stockGame && <p className="mt-3 text-[13px] text-frost-100">{t("depots.copyFirst")}</p>}
          {consoleMode && (
            <p className={clsx("mt-3 flex items-start gap-2 text-[12.5px]", steamMissing ? "text-ember-200" : "text-snow-300")}>
              <Info className="mt-0.5 size-4 shrink-0 text-frost-300" />
              {t(steamMissing ? "depots.consoleNoSteam" : "depots.consolePreview")}
            </p>
          )}
        </StageBlock>
      )}

      {!alreadyTarget && state !== "running" && (
        <StageBlock className="px-5 py-4">
          <SectionLabel>{t("depots.depots")}</SectionLabel>
          <ul className="mt-2 grid grid-cols-3 gap-3">
            {(["depots.depotData", "depots.depotCore", "depots.depotExe"] as const).map((label) => (
              <li key={label} className="flex items-center gap-2 text-[13px] text-snow-200">
                <Server className="size-4 shrink-0 text-frost-300" />{t(label)}
              </li>
            ))}
          </ul>
        </StageBlock>
      )}
    </StageShell>
  );
}
