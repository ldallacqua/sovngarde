import type { LucideIcon } from "lucide-react";
import {
  Archive,
  ArrowRight,
  Boxes,
  Download,
  FileCog,
  FolderOpen,
  FolderSearch,
  FolderTree,
  Gamepad2,
  Info,
  Languages,
  Layers,
  QrCode,
  RotateCcw,
  Settings2,
  ShieldAlert,
  Terminal,
  UserRound,
} from "lucide-react";
import { motion } from "motion/react";
import type { ReactNode } from "react";
import { Button, Card, SectionLabel, Segmented } from "@/components/ui";
import { UpdatesCard } from "@/components/Update";
import { shortPath } from "@/lib/format";
import { useT } from "@/lib/i18n";
import { EASE_OUT_EXPO, stageItem } from "@/lib/motion";
import { useStore } from "@/lib/store";
import type { FolderId, Language, SteamLogin } from "@/lib/types";
import { ViewHeader, ViewShell } from "./ViewShell";

const FOLDERS: { id: FolderId; icon: LucideIcon }[] = [
  { id: "workspace", icon: FolderTree },
  { id: "stock", icon: Layers },
  { id: "mo2", icon: Boxes },
  { id: "profile", icon: FileCog },
  { id: "downloads", icon: Download },
  { id: "quarantine", icon: ShieldAlert },
  { id: "backups", icon: Archive },
  { id: "source", icon: Gamepad2 },
];

export function SettingsView() {
  const t = useT();
  const status = useStore((s) => s.status);
  const backend = useStore((s) => s.backend);
  const saveSettings = useStore((s) => s.saveSettings);
  const setView = useStore((s) => s.setView);
  const setLanguage = useStore((s) => s.setLanguage);
  const running = useStore((s) => s.running);
  if (!status) return null;
  const { settings } = status;

  const pickWorkspace = async () => {
    const picked = await backend?.pickFolder(t("settings.workspace"));
    if (picked) await saveSettings({ workspaceRoot: picked });
  };
  const pickGame = async () => {
    const picked = await backend?.pickFolder(t("settings.gamePath"));
    if (picked) await saveSettings({ gamePathOverride: picked });
  };

  return (
    <ViewShell>
      <ViewHeader icon={Settings2} title={t("settings.title")} lead={t("settings.lead")} />

      <Card variants={stageItem} className="divide-y divide-white/[0.06] p-0">
        <Row icon={Languages} title={t("settings.language")}>
          <Segmented<"auto" | Language>
            value={settings.language ?? "auto"}
            onChange={(v) => void setLanguage(v === "auto" ? null : v)}
            options={[
              { value: "auto", label: t("settings.languageAuto") },
              { value: "en-US", label: "English" },
              { value: "pt-BR", label: "Português" },
            ]}
          />
        </Row>
        <Row icon={FolderTree} title={t("settings.workspace")} body={t("settings.workspaceBody")}>
          <PathValue path={settings.workspaceRoot} />
          <Button size="sm" variant="secondary" icon={FolderOpen} disabled={running} onClick={() => void pickWorkspace()}>
            {t("common.change")}
          </Button>
        </Row>
        <Row icon={FolderSearch} title={t("settings.gamePath")} body={t("settings.gamePathBody")}>
          <PathValue path={settings.gamePathOverride ?? status.sourceGame?.path ?? null} fallback={t("settings.gamePathAuto")} />
          {settings.gamePathOverride && (
            <Button size="sm" variant="ghost" icon={RotateCcw} disabled={running} onClick={() => void saveSettings({ gamePathOverride: null })}>
              {t("settings.reset")}
            </Button>
          )}
          <Button size="sm" variant="secondary" icon={FolderOpen} disabled={running} onClick={() => void pickGame()}>
            {t("common.change")}
          </Button>
        </Row>
        <Row icon={Download} title={t("settings.steam")}>
          <Segmented<SteamLogin>
            value={settings.steamLogin}
            onChange={(v) => void saveSettings({ steamLogin: v })}
            options={[
              { value: "steam-console", label: t("depots.console"), icon: Terminal },
              { value: "qr", label: t("depots.qr"), icon: QrCode },
              { value: "username", label: t("depots.username"), icon: UserRound },
            ]}
          />
        </Row>
        {/* The game's own options (graphics, tweaks, adult content) live in the Game tab. */}
        <Row icon={Gamepad2} title={t("settings.gameOptions")} body={t("settings.gameOptionsBody")}>
          <Button size="sm" variant="secondary" trailingIcon={ArrowRight} onClick={() => setView("game")}>
            {t("settings.openGame")}
          </Button>
        </Row>
      </Card>

      <motion.section variants={stageItem} className="flex flex-col gap-3">
        <SectionLabel>{t("settings.folders")}</SectionLabel>
        <div className="grid grid-cols-4 gap-3">
          {FOLDERS.map(({ id, icon: Icon }, i) => (
            <motion.button
              key={id}
              type="button"
              onClick={() => void backend?.openFolder(id)}
              initial={{ opacity: 0, y: 10 }}
              animate={{ opacity: 1, y: 0 }}
              transition={{ delay: 0.15 + i * 0.04, duration: 0.5, ease: EASE_OUT_EXPO }}
              whileHover={{ y: -3 }}
              whileTap={{ scale: 0.97 }}
              className="glass group flex flex-col items-start gap-3 rounded-2xl p-4 text-left"
            >
              <span className="grid size-9 place-items-center rounded-xl border border-white/10 bg-white/[0.04] text-frost-200 transition-colors group-hover:text-gold-200">
                <Icon className="size-4.5" strokeWidth={1.7} />
              </span>
              <span className="text-[13px] font-medium text-snow-100">{t(`settings.folderNames.${id}`)}</span>
            </motion.button>
          ))}
        </div>
      </motion.section>

      <UpdatesCard />

      <Card variants={stageItem} className="flex items-center gap-4 p-5">
        <Info className="size-4 text-snow-400" />
        <div className="text-[13px] text-snow-300">
          <span className="font-semibold text-snow-100">{t("settings.about")} · </span>
          {t("settings.aboutBody", { version: status.appVersion, target: status.targetVersion, skse: status.skseVersion })}
        </div>
      </Card>
    </ViewShell>
  );
}

function Row({ icon: Icon, title, body, children }: { icon: LucideIcon; title: string; body?: string; children: ReactNode }) {
  return (
    <div className="flex items-center gap-4 px-5 py-4">
      <span className="grid size-9 shrink-0 place-items-center rounded-xl border border-white/10 bg-white/[0.03] text-snow-300">
        <Icon className="size-4" strokeWidth={1.8} />
      </span>
      <div className="min-w-0 flex-1">
        <div className="text-[14px] font-medium text-snow-50">{title}</div>
        {body && <p className="mt-0.5 text-[12px] text-snow-400">{body}</p>}
      </div>
      <div className="flex shrink-0 items-center gap-2">{children}</div>
    </div>
  );
}

function PathValue({ path, fallback }: { path: string | null; fallback?: string }) {
  return (
    <span title={path ?? undefined} className="selectable max-w-[280px] truncate rounded-lg bg-ink-950/60 px-2.5 py-1.5 font-mono text-[11.5px] text-snow-300">
      {path ? shortPath(path, 40) : fallback}
    </span>
  );
}
