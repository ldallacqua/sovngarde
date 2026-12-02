import clsx from "clsx";
import { Boxes, Castle, ExternalLink, FileBox, FlaskConical, Package, Puzzle, RefreshCw, Sparkles } from "lucide-react";
import { motion } from "motion/react";
import { useCallback, useEffect, useState, type ReactNode } from "react";
import { Badge, Button, Card, SectionLabel } from "@/components/ui";
import { useT } from "@/lib/i18n";
import { EASE_OUT_EXPO, stageItem } from "@/lib/motion";
import { useStore } from "@/lib/store";
import type { BuildMod, BuildPlugin, Builds } from "@/lib/types";
import { EmptyState, ViewHeader, ViewShell } from "./ViewShell";

const NEXUS_MOD_URL = "https://www.nexusmods.com/skyrimspecialedition/mods/";

/**
 * What each build loads. Without a release candidate: the installed list's mods and plugins. With one (curators):
 * both builds side by side, the trial mods highlighted, and a List / RC column on every row.
 */
export function ModsView() {
  const t = useT();
  const backend = useStore((s) => s.backend);
  const status = useStore((s) => s.status);
  const [builds, setBuilds] = useState<Builds | null>(null);

  const load = useCallback(async () => {
    if (!backend) return;
    setBuilds(await backend.listBuilds().catch(() => null));
  }, [backend]);

  useEffect(() => {
    void load();
  }, [load]);

  const compare = builds?.candidate === true;
  const listMods = builds?.mods.filter((m) => m.inList) ?? [];
  const candidateMods = builds?.mods.filter((m) => m.inCandidate) ?? [];

  return (
    <ViewShell>
      <ViewHeader icon={Puzzle} title={t("mods.title")} lead={t(compare ? "mods.leadCandidate" : "mods.lead")}>
        <Button icon={RefreshCw} onClick={() => void load()}>
          {t("common.refresh")}
        </Button>
      </ViewHeader>
      {!status?.mo2Installed ? (
        <EmptyState icon={Boxes} text={t("studio.unavailable")} />
      ) : (
        <>
          {builds && compare && (
            <motion.div variants={stageItem} className="grid grid-cols-2 gap-5">
              <BuildCard
                tone="gold"
                icon={Package}
                title={t("mods.list")}
                version={status.modlistInstalledVersion}
                profile={t("mods.defaultProfile")}
                mods={listMods.length}
                plugins={builds.plugins.filter((p) => p.inList).length}
              />
              <BuildCard
                tone="frost"
                icon={FlaskConical}
                title={t("mods.candidate")}
                profile={t("mods.curation")}
                mods={candidateMods.length}
                plugins={builds.plugins.filter((p) => p.inCandidate).length}
                trial={candidateMods.filter((m) => m.trial).length}
              />
            </motion.div>
          )}
          <div className="flex flex-col gap-5">
            <Card variants={stageItem} className="flex flex-col p-5">
              <ListHeader compare={compare}>
                {t("mods.mods")} · {t("mods.priority")}
              </ListHeader>
              {builds && builds.mods.length === 0 && builds.gameContent === 0 ? (
                <p className="mt-6 text-[13px] text-snow-400">{t("mods.emptyMods")}</p>
              ) : (
                <ul className="mt-2 flex flex-col gap-0.5">
                  {(builds?.mods ?? []).map((m, i, all) => (
                    <ModRow key={m.name} mod={m} index={i} rank={all.length - i} compare={compare} />
                  ))}
                  {builds && builds.gameContent > 0 && (
                    <GroupRow
                      index={builds.mods.length}
                      icon={Castle}
                      label={t("mods.gameContent")}
                      hint={t("mods.gameContentHint", { n: builds.gameContent })}
                      compare={compare}
                    />
                  )}
                </ul>
              )}
            </Card>
            <Card variants={stageItem} className="flex flex-col p-5">
              <ListHeader compare={compare}>
                {t("mods.plugins")} · {t("mods.loadOrder")}
              </ListHeader>
              {builds && builds.plugins.length === 0 && builds.anniversaryPlugins === 0 ? (
                <p className="mt-6 text-[13px] text-snow-400">{t("mods.emptyPlugins")}</p>
              ) : (
                <ul className="mt-2 flex flex-col gap-0.5">
                  {builds && builds.anniversaryPlugins > 0 && (
                    <GroupRow
                      index={0}
                      icon={Sparkles}
                      label={t("mods.anniversary")}
                      hint={t("mods.anniversaryHint", { n: builds.anniversaryPlugins })}
                      compare={compare}
                    />
                  )}
                  {(builds?.plugins ?? []).map((p, i) => (
                    <PluginRow key={p.name} plugin={p} index={i + 1} compare={compare} />
                  ))}
                </ul>
              )}
              {builds && builds.plugins.length === 0 && builds.anniversaryPlugins > 0 && (
                <p className="mt-4 text-[12.5px] text-snow-400">{t("mods.emptyPlugins")}</p>
              )}
            </Card>
          </div>
        </>
      )}
    </ViewShell>
  );
}

/** One build at a glance: gold for the installed list, frost for the release candidate. */
function BuildCard({
  tone,
  icon: Icon,
  title,
  version,
  profile,
  mods,
  plugins,
  trial,
}: {
  tone: "gold" | "frost";
  icon: typeof Package;
  title: string;
  version?: string | null;
  profile: string;
  mods: number;
  plugins: number;
  trial?: number;
}) {
  const t = useT();
  const gold = tone === "gold";
  return (
    <div
      className={clsx(
        "relative flex items-center gap-4 overflow-hidden rounded-2xl border px-5 py-4",
        gold
          ? "border-gold-400/20 bg-[radial-gradient(120%_140%_at_0%_0%,rgb(233_196_106/0.14),transparent_60%)]"
          : "border-frost-300/20 bg-[radial-gradient(120%_140%_at_0%_0%,rgb(143_223_251/0.13),transparent_60%)]",
      )}
    >
      <span
        className={clsx(
          "grid size-11 shrink-0 place-items-center rounded-xl ring-1",
          gold ? "bg-gold-400/12 text-gold-200 ring-gold-400/25" : "bg-frost-300/12 text-frost-200 ring-frost-300/25",
        )}
      >
        <Icon className="size-5" strokeWidth={1.75} />
      </span>
      <div className="min-w-0 flex-1">
        <div className="flex items-center gap-2">
          <span className="truncate text-[15px] font-semibold text-snow-50">{title}</span>
          {version && <Badge tone="gold">{version}</Badge>}
        </div>
        <div className="mt-0.5 truncate text-[12px] text-snow-400">
          {profile} · {t(mods === 1 ? "mods.countModsOne" : "mods.countMods", { n: mods })} ·{" "}
          {t(plugins === 1 ? "mods.countPluginsOne" : "mods.countPlugins", { n: plugins })}
        </div>
      </div>
      {trial !== undefined && trial > 0 && (
        <Badge tone="frost" icon={FlaskConical}>
          {t("mods.countTrial", { n: trial })}
        </Badge>
      )}
    </div>
  );
}

/** The card's label, and the List / RC column heads when the builds are compared. */
function ListHeader({ compare, children }: { compare: boolean; children: ReactNode }) {
  const t = useT();
  return (
    <div className="flex items-center gap-3">
      <SectionLabel className="min-w-0 flex-1">{children}</SectionLabel>
      {compare && (
        <div aria-hidden className="flex shrink-0 text-[11px] font-semibold tracking-[0.14em] uppercase">
          <span className="w-10 text-center text-gold-300" title={t("mods.list")}>
            {t("mods.colList")}
          </span>
          <span className="w-10 text-center text-frost-300" title={t("mods.candidate")}>
            {t("mods.colCandidate")}
          </span>
        </div>
      )}
    </div>
  );
}

function ModRow({ mod, index, rank, compare }: { mod: BuildMod; index: number; rank: number; compare: boolean }) {
  const t = useT();
  const backend = useStore((s) => s.backend);
  const on = compare ? mod.inList || mod.inCandidate : mod.inList;
  return (
    <Row index={index} trial={mod.trial && compare}>
      <span className="w-6 shrink-0 text-right font-mono text-[11px] text-snow-500">{rank}</span>
      <Boxes className={clsx("size-4 shrink-0", mod.trial && compare ? "text-frost-200" : on ? "text-frost-300" : "text-snow-500")} strokeWidth={1.8} />
      <span className="flex min-w-0 flex-1 items-center gap-2">
        <span className={clsx("min-w-0 truncate text-[13px]", on ? "text-snow-100" : "text-snow-500 line-through")} title={mod.name}>
          {mod.name}
        </span>
        {mod.version && <span className="shrink-0 font-mono text-[11px] text-snow-400">{mod.version}</span>}
        {mod.modId !== null && backend && (
          <button
            type="button"
            aria-label={t("mods.openNexus", { name: mod.name })}
            title={t("mods.openNexus", { name: mod.name })}
            onClick={() => void backend.openLink(`${NEXUS_MOD_URL}${mod.modId}`)}
            className="grid size-6 shrink-0 place-items-center rounded-md text-snow-400 opacity-0 transition-opacity group-hover:opacity-100 hover:text-frost-200 focus-visible:opacity-100"
          >
            <ExternalLink className="size-3.5" />
          </button>
        )}
      </span>
      {compare && mod.trial && <Badge tone="frost">{t("mods.trial")}</Badge>}
      {compare && !mod.trial && mod.inList && !mod.inCandidate && <Badge tone="muted">{t("mods.notInCandidate")}</Badge>}
      {compare && <Marks inList={mod.inList} inCandidate={mod.inCandidate} />}
    </Row>
  );
}

function PluginRow({ plugin, index, compare }: { plugin: BuildPlugin; index: number; compare: boolean }) {
  const t = useT();
  const on = compare ? plugin.inList || plugin.inCandidate : plugin.inList;
  return (
    <Row index={index} trial={plugin.trial && compare}>
      <span className="w-6 shrink-0 text-right font-mono text-[11px] text-snow-500">{index}</span>
      <FileBox className={clsx("size-4 shrink-0", plugin.trial && compare ? "text-frost-200" : on ? "text-frost-300" : "text-snow-500")} strokeWidth={1.8} />
      <span className={clsx("min-w-0 flex-1 truncate text-[13px]", on ? "text-snow-100" : "text-snow-500 line-through")} title={plugin.name}>
        {plugin.name}
      </span>
      {compare && plugin.trial && <Badge tone="frost">{t("mods.trial")}</Badge>}
      {compare && !plugin.trial && plugin.inList && !plugin.inCandidate && <Badge tone="muted">{t("mods.notInCandidate")}</Badge>}
      {compare && <Marks inList={plugin.inList} inCandidate={plugin.inCandidate} />}
    </Row>
  );
}

/** Content the game brings (DLCs, Creation Club), summed up in one row: it is in every build. */
function GroupRow({ index, icon: Icon, label, hint, compare }: { index: number; icon: typeof Castle; label: string; hint: string; compare: boolean }) {
  return (
    <Row index={index}>
      <span className="w-6 shrink-0" />
      <Icon className="size-4 shrink-0 text-gold-300/80" strokeWidth={1.8} />
      <span className="flex min-w-0 flex-1 flex-col">
        <span className="truncate text-[13px] text-snow-200">{label}</span>
        <span className="truncate text-[11.5px] text-snow-400">{hint}</span>
      </span>
      {compare && <Marks inList inCandidate />}
    </Row>
  );
}

function Row({ index, trial, children }: { index: number; trial?: boolean; children: ReactNode }) {
  return (
    <motion.li
      initial={{ opacity: 0, x: -10 }}
      animate={{ opacity: 1, x: 0 }}
      transition={{ delay: Math.min(index, 20) * 0.03, duration: 0.45, ease: EASE_OUT_EXPO }}
      className={clsx(
        "group relative flex min-h-9 items-center gap-3 rounded-lg px-2 py-1.5 transition-colors",
        trial
          ? "bg-[linear-gradient(90deg,rgb(143_223_251/0.10),rgb(143_223_251/0.03))] shadow-[inset_0_0_0_1px_rgb(143_223_251/0.14)]"
          : "hover:bg-white/[0.03]",
      )}
    >
      {trial && <span aria-hidden className="absolute inset-y-1.5 left-0 w-[3px] rounded-full bg-frost-300/80" />}
      {children}
    </motion.li>
  );
}

/** A row's presence in each build: a gold dot for the list, a frost dot for the release candidate, a ring for absent. */
function Marks({ inList, inCandidate }: { inList: boolean; inCandidate: boolean }) {
  const t = useT();
  return (
    <span className="flex shrink-0">
      <Mark on={inList} tone="gold" label={t(inList ? "mods.inList" : "mods.notInList")} />
      <Mark on={inCandidate} tone="frost" label={t(inCandidate ? "mods.inCandidate" : "mods.notInCandidate")} />
    </span>
  );
}

function Mark({ on, tone, label }: { on: boolean; tone: "gold" | "frost"; label: string }) {
  return (
    <span role="img" aria-label={label} title={label} className="grid w-10 place-items-center">
      <span
        className={clsx(
          "size-2.5 rounded-full transition-colors",
          on
            ? tone === "gold"
              ? "bg-gold-300 shadow-[0_0_8px_rgb(233_196_106/0.6)]"
              : "bg-frost-300 shadow-[0_0_8px_rgb(111_211_247/0.6)]"
            : "border border-white/35",
        )}
      />
    </span>
  );
}
