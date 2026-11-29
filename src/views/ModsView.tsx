import clsx from "clsx";
import { Boxes, FileBox, Puzzle, RefreshCw } from "lucide-react";
import { motion } from "motion/react";
import { useCallback, useEffect, useState } from "react";
import { Badge, Button, Card, SectionLabel } from "@/components/ui";
import { useT } from "@/lib/i18n";
import { EASE_OUT_EXPO, stageItem } from "@/lib/motion";
import { useStore } from "@/lib/store";
import type { ModEntry, PluginEntry } from "@/lib/types";
import { EmptyState, ViewHeader, ViewShell } from "./ViewShell";

export function ModsView() {
  const t = useT();
  const backend = useStore((s) => s.backend);
  const status = useStore((s) => s.status);
  const [mods, setMods] = useState<ModEntry[] | null>(null);
  const [plugins, setPlugins] = useState<PluginEntry[] | null>(null);

  const load = useCallback(async () => {
    if (!backend) return;
    const [m, p] = await Promise.all([backend.listMods().catch(() => []), backend.listPlugins().catch(() => [])]);
    setMods(m);
    setPlugins(p);
  }, [backend]);

  useEffect(() => {
    void load();
  }, [load]);

  return (
    <ViewShell>
      <ViewHeader icon={Puzzle} title={t("mods.title")} lead={t("mods.lead")}>
        <Button icon={RefreshCw} onClick={() => void load()}>
          {t("common.refresh")}
        </Button>
      </ViewHeader>
      {!status?.mo2Installed ? (
        <EmptyState icon={Boxes} text={t("studio.unavailable")} />
      ) : (
        <div className="grid grid-cols-2 gap-5">
          <Card variants={stageItem} className="flex min-h-[320px] flex-col p-5">
            <SectionLabel>
              {t("mods.mods")} · {t("mods.priority")}
            </SectionLabel>
            {mods && mods.length === 0 ? (
              <p className="mt-6 text-[13px] text-snow-400">{t("mods.emptyMods")}</p>
            ) : (
              <ul className="mt-3 flex flex-col">
                {(mods ?? []).map((m, i) => (
                  <Row key={m.name} index={i} enabled={m.enabled} icon={Boxes} label={m.name} hint={`#${m.priority}`}>
                    {m.managed && <Badge tone="gold">{t("mods.managed")}</Badge>}
                  </Row>
                ))}
              </ul>
            )}
          </Card>
          <Card variants={stageItem} className="flex min-h-[320px] flex-col p-5">
            <SectionLabel>
              {t("mods.plugins")} · {t("mods.loadOrder")}
            </SectionLabel>
            {plugins && plugins.length === 0 ? (
              <p className="mt-6 text-[13px] text-snow-400">{t("mods.emptyPlugins")}</p>
            ) : (
              <ul className="mt-3 flex flex-col">
                {(plugins ?? []).map((p, i) => (
                  <Row
                    key={p.name}
                    index={i}
                    enabled={p.enabled}
                    icon={FileBox}
                    label={p.name}
                    hint={p.loadIndex.toString(16).toUpperCase().padStart(2, "0")}
                  />
                ))}
              </ul>
            )}
          </Card>
        </div>
      )}
    </ViewShell>
  );
}

function Row({
  index,
  enabled,
  icon: Icon,
  label,
  hint,
  children,
}: {
  index: number;
  enabled: boolean;
  icon: typeof Boxes;
  label: string;
  hint: string;
  children?: React.ReactNode;
}) {
  return (
    <motion.li
      initial={{ opacity: 0, x: -10 }}
      animate={{ opacity: 1, x: 0 }}
      transition={{ delay: Math.min(index, 20) * 0.03, duration: 0.45, ease: EASE_OUT_EXPO }}
      className="flex items-center gap-3 rounded-lg px-2 py-2 transition-colors hover:bg-white/[0.03]"
    >
      <span className="w-7 text-right font-mono text-[11px] text-snow-500">{hint}</span>
      <Icon className={clsx("size-4", enabled ? "text-frost-300" : "text-snow-500")} strokeWidth={1.8} />
      <span className={clsx("min-w-0 flex-1 truncate text-[13px]", enabled ? "text-snow-100" : "text-snow-500 line-through")}>{label}</span>
      {children}
    </motion.li>
  );
}
