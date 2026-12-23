// Mod list: SKSE64 first (the `skse` step), then the curated list the app offers:
// the one compiled in (modlist/manifest.json), or a newer one published on GitHub
// (crates/core/src/listfeed.rs). Both are downloaded from Nexus Mods with the
// user's Premium account and installed into MO2, the list with a pinned load
// order (crates/core/src/modlist.rs). A newer list than the installed one is an
// update the player starts here.

import clsx from "clsx";
import {
  ArrowRight,
  Braces,
  BrushCleaning,
  ChevronDown,
  CircleCheck,
  Crown,
  Download,
  ExternalLink,
  FileText,
  FolderOpen,
  Layers,
  ListOrdered,
  LoaderCircle,
  Package,
  RefreshCw,
  SlidersHorizontal,
  Sparkles,
  TriangleAlert,
} from "lucide-react";
import { AnimatePresence, motion, type Variants } from "motion/react";
import { useEffect, useState } from "react";
import { Badge, Button, StageBlock, Switch } from "@/components/ui";
import { formatBytes } from "@/lib/format";
import { listOptionNames, modDescription, useT, type Translate } from "@/lib/i18n";
import { listStagger, stageItem } from "@/lib/motion";
import { useStore } from "@/lib/store";
import type { CleanPluginView, CleanView, ListUpdate, ModView, ModlistStatus, PgPatcherPhase, PgPatcherView } from "@/lib/types";
import { StageShell, useStage } from "./StageShell";
import { duration } from "./StartupTest";

const PREMIUM_URL = "https://www.nexusmods.com/premium";

// Can appear after the stage has entered (disconnecting Nexus), so it drives its own variants;
// the StageBlock inside follows them instead of waiting for the stage's finished entrance.
const blockedCard: Variants = {
  enter: { opacity: 0, height: 0 },
  center: { opacity: 1, height: "auto" },
  exit: { opacity: 0, height: 0 },
};
// SKSE64 2.0.20 is file 233411 of mod 30379, under "Old files" (crates/core/src/constants.rs).
const SKSE_URL = "https://www.nexusmods.com/skyrimspecialedition/mods/30379?tab=files";
// The support link xEdit's developer shows in SSEEdit's own message, which the cleaning skips (crates/core/src/clean.rs).
const XEDIT_SUPPORT_URL = "https://www.patreon.com/ElminsterAU";
// PGPatcher's source and releases (crates/core/src/pgpatcher.rs pins the version).
const PGPATCHER_URL = "https://github.com/hakasapl/PGPatcher";

/** Reads the list once, then every second while the step runs (the lockfile is saved after each mod). */
function useModlistStatus(running: boolean, installedVersion: string | null): ModlistStatus | null {
  const backend = useStore((s) => s.backend);
  const [list, setList] = useState<ModlistStatus | null>(null);
  useEffect(() => {
    if (!backend) return;
    let alive = true;
    const tick = async () => {
      try {
        const next = await backend.modlistStatus();
        if (alive) setList(next);
      } catch {
        /* keep the last good read */
      }
    };
    void tick();
    const timer = running ? window.setInterval(() => void tick(), 1000) : undefined;
    return () => {
      alive = false;
      window.clearInterval(timer);
    };
  }, [backend, running, installedVersion]);
  return list;
}

export function ModlistStage() {
  const t = useT();
  const { status, state } = useStage("modlist");
  const backend = useStore((s) => s.backend);
  const goToStage = useStore((s) => s.goToStage);
  const run = useStore((s) => s.run);
  const refresh = useStore((s) => s.refresh);
  const busy = useStore((s) => s.running);
  const [rechecking, setRechecking] = useState(false);
  // An update that breaks saves waits for the player to say they understand.
  const [newGameAccepted, setNewGameAccepted] = useState(false);
  const running = state === "running";
  const list = useModlistStatus(running, status.modlistInstalledVersion);
  const account = status.settings.nexus;
  const blocked = account === null ? "connect" : account.isPremium ? null : "premium";
  const needsAccount = blocked !== null && state !== "running" && state !== "done";
  const vc = status.vcRuntime;
  const needsRuntime = !vc.ok && !running;
  const update = status.modlistUpdate;
  const offerUpdate = update !== null && state === "done";
  const updateBlocked = update !== null && !update.savesSafe && !newGameAccepted;
  const recheck = async () => {
    setRechecking(true);
    try {
      await refresh();
    } finally {
      setRechecking(false);
    }
  };
  const skseRunning = useStore((s) => s.liveStatus.skse === "running");
  // SKSE goes first, then the game's plugins are cleaned; then mods install in list order, so the first one not
  // installed yet is the one being worked on.
  const cleaning = running && (list?.clean?.plugins.some((p) => p.state === "working") ?? false);
  const activeId = skseRunning ? "skse" : running && !cleaning ? list?.mods.find((m) => m.state !== "installed")?.id : undefined;
  // The installed list is whole and only its PGPatcher run is missing: the step runs PGPatcher alone.
  const pgOnly = list !== null && list.installedVersion === list.version && list.pgpatcher !== null && !list.pgpatcher.current
    && list.mods.every((m) => m.state === "installed");
  // PGPatcher runs last, once every mod is in.
  const pgTurn = running && !skseRunning && !cleaning && (list?.mods.every((m) => m.state === "installed") ?? false);
  const skse: ModView = {
    id: "skse",
    name: "SKSE64",
    why: t("modlist.skseWhy"),
    version: status.skseVersion,
    size: 813_935,
    modId: 30379,
    fileId: 233411,
    pageUrl: SKSE_URL,
    source: "nexus",
    state: status.skseInstalled ? "installed" : "pending",
  };
  // SKSE comes from Nexus too, so it counts toward what this stage downloads.
  const toDownload = (list && !list.upToDate ? list.downloadSize : 0) + (status.skseInstalled ? 0 : skse.size);

  return (
    <StageShell
      id="modlist"
      runLabel={update ? t("modlist.updateTo", { version: update.version }) : pgOnly ? t("ready.pgpatcher.run") : t("modlist.run")}
      canRun={status.mo2Installed && blocked === null && vc.ok}
      lead={t("modlist.lead")}
      actions={needsAccount ? (
        blocked === "connect" ? (
          <Button variant="primary" size="lg" trailingIcon={ArrowRight} onClick={() => goToStage("nexus", false)}>
            {t("modlist.goNexus")}
          </Button>
        ) : (
          <Button variant="primary" size="lg" trailingIcon={ExternalLink} onClick={() => void backend?.openLink(PREMIUM_URL)}>
            {t("modlist.getPremium")}
          </Button>
        )
      ) : needsRuntime ? (
        <>
          <Button variant="primary" size="lg" trailingIcon={ExternalLink} onClick={() => void backend?.openLink(vc.downloadUrl)}>
            {t("modlist.vcDownload")}
          </Button>
          <Button variant="secondary" size="lg" icon={RefreshCw} loading={rechecking} onClick={() => void recheck()}>
            {t(rechecking ? "modlist.vcRechecking" : "modlist.vcRecheck")}
          </Button>
        </>
      ) : offerUpdate ? (
        <>
          <Button
            variant="primary"
            size="lg"
            icon={Download}
            disabled={busy || updateBlocked}
            aria-describedby={updateBlocked ? CONFIRM_ID : undefined}
            onClick={() => void run(["skse", "modlist"])}
          >
            {t("modlist.updateTo", { version: update.version })}
          </Button>
          <Button variant="secondary" size="lg" trailingIcon={ArrowRight} disabled={busy} onClick={() => goToStage("ready", false)}>
            {t("modlist.updateLater")}
          </Button>
        </>
      ) : undefined}
    >
      <AnimatePresence initial={false}>
        {needsAccount && (
          <motion.div key="blocked" variants={blockedCard} initial="enter" animate="center" exit="exit" className="overflow-hidden">
            <StageBlock glow="gold" className="flex items-center gap-4 p-5">
              <div className="grid size-11 shrink-0 place-items-center rounded-xl bg-gold-400/12 text-gold-200">
                <Crown className="size-5" />
              </div>
              <div className="min-w-0 flex-1">
                <div className="text-[14px] font-medium text-snow-50">
                  {t(blocked === "connect" ? "modlist.needNexus" : "modlist.needPremium")}
                </div>
                <p className="mt-0.5 text-[12.5px] leading-relaxed text-snow-400">{t("modlist.premiumWhy")}</p>
              </div>
            </StageBlock>
          </motion.div>
        )}
        {needsRuntime && (
          <motion.div key="runtime" variants={blockedCard} initial="enter" animate="center" exit="exit" className="overflow-hidden">
            <StageBlock glow="gold" className="flex items-center gap-4 p-5">
              <div className="grid size-11 shrink-0 place-items-center rounded-xl bg-gold-400/12 text-gold-200">
                <Package className="size-5" />
              </div>
              <div className="min-w-0 flex-1">
                <div className="flex flex-wrap items-center gap-2">
                  <span className="text-[14px] font-medium text-snow-50">{t(vc.version ? "modlist.vcOld" : "modlist.vcMissing")}</span>
                  {vc.version && <Badge tone="amber">{t("modlist.vcFound", { version: vc.version })}</Badge>}
                </div>
                <p className="mt-0.5 text-[12.5px] leading-relaxed text-snow-400">{t("modlist.vcWhy", { min: vc.minimum })}</p>
              </div>
            </StageBlock>
          </motion.div>
        )}
      </AnimatePresence>

      {update && (
        <UpdateCard
          update={update}
          accepted={newGameAccepted}
          onAccept={setNewGameAccepted}
          confirmable={offerUpdate}
          onNotes={() => void backend?.openLink(update.notesUrl)}
          onSaves={() => void backend?.openFolder("saves").catch(() => undefined)}
        />
      )}

      <StageBlock className="p-4">
        {list ? (
          <>
            <div className="flex flex-wrap items-center gap-2.5">
              <span className="font-display text-[17px] font-semibold text-snow-50">{list.name}</span>
              <Badge tone="gold">v{list.version}</Badge>
              <Badge tone="violet">{list.channel === "stable" ? t("modlist.stable") : list.channel}</Badge>
              {list.upToDate ? (
                <Badge tone="moss" icon={CircleCheck}>
                  {t("modlist.upToDate")}
                </Badge>
              ) : (
                list.installedVersion && list.installedVersion !== list.version && !update && (
                  <Badge tone="amber" icon={RefreshCw}>
                    {t("modlist.updateFrom", { version: list.installedVersion })}
                  </Badge>
                )
              )}
            </div>
            <div className="mt-1.5 flex flex-wrap gap-x-4 gap-y-1 text-[12.5px] text-snow-400">
              <span>{t("modlist.countWithBase", { n: list.mods.length })}</span>
              <span>{formatBytes(list.totalSize + skse.size)}</span>
              <span>Skyrim SE {list.game.version} · Anniversary</span>
              {toDownload > 0 && <span className="text-frost-200">{t("modlist.toDownload", { size: formatBytes(toDownload) })}</span>}
            </div>
            <motion.ul className="mt-3 flex flex-col gap-1" variants={listStagger} initial="enter" animate="center" data-review="mod-rows">
              <ModRow
                mod={skse}
                index={-1}
                active={activeId === "skse"}
                base
                linkLabel={t("modlist.openNexus")}
                onOpen={() => void backend?.openLink(SKSE_URL)}
              />
              {list.clean && (
                <CleanRow clean={list.clean} running={running} onSupport={() => void backend?.openLink(XEDIT_SUPPORT_URL)} />
              )}
              {list.mods.map((mod, i) => {
                const page = mod.pageUrl;
                return (
                  <ModRow
                    key={mod.id}
                    mod={mod}
                    index={i}
                    active={mod.id === activeId}
                    linkLabel={t("modlist.openNexus")}
                    onOpen={page ? () => void backend?.openLink(page) : undefined}
                  />
                );
              })}
              {list.pgpatcher && (
                <PgPatcherRow
                  pg={list.pgpatcher}
                  running={running}
                  turn={pgTurn}
                  busy={busy}
                  onRun={() => void run(["modlist"])}
                  onLog={() => void backend?.openFolder("pgpatcherLog").catch(() => undefined)}
                  onSource={() => void backend?.openLink(PGPATCHER_URL)}
                />
              )}
            </motion.ul>
          </>
        ) : (
          <div className="flex items-center gap-3 py-6 text-[13px] text-snow-400">
            <LoaderCircle className="size-4 animate-spin" />
            {t("modlist.loading")}
          </div>
        )}
      </StageBlock>

      {list && (
        <StageBlock className="p-6">
          <div className="mb-4 flex items-center gap-2.5">
            <ListOrdered className="size-4 text-frost-300" />
            <span className="text-[14px] font-medium text-snow-50">{t("modlist.loadOrder")}</span>
          </div>
          <ol className="flex flex-col gap-1.5 font-mono text-[12.5px]">
            <li className="flex items-center gap-3 text-snow-400">
              <span className="w-6 text-right text-snow-500">·</span>
              {t("modlist.loadOrderBase")}
            </li>
            {list.plugins.map((plugin, i) => (
              <li key={plugin} className="flex items-center gap-3 text-snow-100">
                <span className="w-6 text-right text-gold-300/80">{i + 1}</span>
                {plugin}
              </li>
            ))}
          </ol>
          <p className="mt-4 text-[12.5px] leading-relaxed text-snow-400">{t("modlist.loadOrderNote")}</p>
        </StageBlock>
      )}
    </StageShell>
  );
}

/** What an update cleans first, and how long it takes. Nothing when the game's plugins are already cleaned. */
export function UpdateCleanLine({ update }: { update: ListUpdate }) {
  const t = useT();
  if (update.cleanPlugins === 0) return null;
  return (
    <p className="mt-1.5 flex items-start gap-2 text-[12.5px] leading-relaxed text-frost-200">
      <BrushCleaning className="mt-[3px] size-3.5 shrink-0" strokeWidth={2.2} />
      <span>{t("modlist.updateClean", { n: update.cleanPlugins })}</span>
    </p>
  );
}

/** One plugin's line: SSEEdit's counts once cleaned, or why it stays as it is. */
function cleanDetail(t: Translate, p: CleanPluginView): string {
  if (p.state === "working") return t("modlist.cleanWorking");
  if (p.state === "pending") return t("modlist.cleanWaiting");
  if (p.state === "skipped") return t(`modlist.cleanReason.${p.reason ?? "failed"}`);
  const c = p.counts;
  if (!c) return t("modlist.cleanNothing");
  const count = (n: number, key: "cleanRemoved" | "cleanUndeleted" | "cleanNavmeshes") =>
    n === 0 ? null : t(n === 1 ? `modlist.${key}One` : `modlist.${key}`, { n });
  const parts = [count(c.removed, "cleanRemoved"), count(c.undeleted, "cleanUndeleted"), count(c.navmeshes, "cleanNavmeshes")].filter(Boolean);
  return parts.length > 0 ? parts.join(" · ") : t("modlist.cleanNothing");
}

/**
 * Bethesda's plugins the list cleans with SSEEdit, which the step does after SKSE and before the mods: a row like a
 * mod's, with the plugin SSEEdit is on and how many are done while it runs, and each plugin's result when it opens.
 * A plugin left as it is is amber, not red: the game runs with it as it came.
 */
function CleanRow({ clean, running, onSupport }: { clean: CleanView; running: boolean; onSupport: () => void }) {
  const t = useT();
  // Outside a run, a report that isn't final (a run that stopped) isn't what the game has: it all waits again.
  const live = running || clean.done;
  const plugins = clean.plugins.map((p): CleanPluginView => (live ? p : { plugin: p.plugin, state: "pending" }));
  const total = plugins.length;
  const cleaned = plugins.filter((p) => p.state === "cleaned").length;
  const left = plugins.filter((p) => p.state === "skipped");
  const working = running ? plugins.find((p) => p.state === "working") : undefined;
  const active = working !== undefined;
  const done = clean.done && !active;
  const good = done && cleaned > 0;
  // Once done, the plugins left as they are come first: they're the ones worth reading. While SSEEdit runs, load order.
  const shown = done ? [...left, ...plugins.filter((p) => p.state !== "skipped")] : plugins;

  return (
    <motion.li
      variants={stageItem}
      data-review="clean-row"
      className={clsx(
        "grid grid-cols-[minmax(0,1fr)_auto] items-start rounded-xl border px-2 transition-colors duration-500",
        good ? "border-moss-400/20 bg-moss-400/[0.04]" : active ? "border-aurora-teal/30 bg-aurora-teal/[0.05]" : "border-white/8 bg-black/20",
      )}
    >
      <details className="group min-w-0">
        <summary className="flex min-h-9 cursor-pointer list-none flex-wrap items-center gap-x-2 gap-y-1 rounded-lg px-1 py-1 text-left hover:bg-white/[0.04] [&::-webkit-details-marker]:hidden">
          <span
            aria-hidden="true"
            className={clsx(
              "grid size-6 shrink-0 place-items-center rounded-md",
              good ? "bg-moss-400/10 text-moss-300" : active ? "bg-aurora-teal/10 text-aurora-teal" : "bg-white/[0.04] text-snow-300",
            )}
          >
            {good ? <CircleCheck className="size-3.5" /> : active ? <LoaderCircle className="size-3.5 animate-spin" /> : <BrushCleaning className="size-3.5" />}
          </span>
          <span className="text-[13.5px] font-medium text-snow-50">{t("modlist.cleanName")}</span>
          <span className="font-mono text-[11px] text-snow-400">SSEEdit {clean.sseedit}</span>
          {done ? (
            <>
              {cleaned > 0 && <Badge tone="moss">{t("modlist.cleanDone", { n: cleaned })}</Badge>}
              {left.length > 0 && <Badge tone="amber">{t("modlist.cleanLeft", { n: left.length })}</Badge>}
            </>
          ) : (
            <Badge tone={active ? "teal" : "muted"} pulse={active}>
              {active ? t("modlist.stateCleaning") : t("modlist.statePending")}
            </Badge>
          )}
          <span className="ml-auto shrink-0 font-mono text-[11.5px] text-snow-400">{t("modlist.cleanCount", { n: total })}</span>
          <ChevronDown aria-hidden="true" className="size-4 shrink-0 text-snow-300 group-open:rotate-180" />
        </summary>
        <div className="px-2 pt-1 pb-3 pl-9">
          <p className="text-[12.5px] leading-relaxed text-snow-300">{t("modlist.cleanWhy", { n: total })}</p>
          <ul className="mt-3 grid gap-1 sm:grid-cols-2" data-review="clean-plugins">
            {shown.map((p) => (
              <CleanPluginLine key={p.plugin} plugin={p} />
            ))}
          </ul>
          <div className="mt-3 flex flex-wrap items-center gap-x-3 gap-y-1 text-[12px] text-snow-400">
            <span>{t("modlist.cleanCredit")}</span>
            <Button variant="ghost" size="sm" trailingIcon={ExternalLink} onClick={onSupport}>
              {t("modlist.cleanSupport")}
            </Button>
          </div>
        </div>
      </details>
      {/* No page to open: an empty slot keeps the chevron in line with the mods' rows. */}
      <span aria-hidden="true" className="size-8 shrink-0" />
      {active && (
        <div className="col-span-2 flex flex-wrap items-center gap-x-4 gap-y-1 px-1 pb-2 pl-9 text-[12.5px]" aria-live="polite">
          <span className="min-w-0 truncate font-mono text-aurora-teal">{t("modlist.cleanNow", { plugin: working.plugin })}</span>
          <span className="ml-auto font-mono text-snow-300">{t("modlist.cleanProgress", { done: cleaned + left.length, total })}</span>
        </div>
      )}
      {done && left.length > 0 && (
        <p className="col-span-2 px-1 pb-2 pl-9 text-[12.5px] leading-relaxed text-amber-200">
          {t("modlist.cleanLeftList", { plugins: left.map((p) => p.plugin).join(", ") })}
        </p>
      )}
    </motion.li>
  );
}

function CleanPluginLine({ plugin: p }: { plugin: CleanPluginView }) {
  const t = useT();
  const icon =
    p.state === "cleaned" ? <CircleCheck className="size-3.5 text-moss-300" />
      : p.state === "working" ? <LoaderCircle className="size-3.5 animate-spin text-aurora-teal" />
        : p.state === "skipped" ? <TriangleAlert className="size-3.5 text-amber-300" />
          : <span className="size-1.5 rounded-full bg-snow-500" />;
  return (
    <li className={clsx("flex items-start gap-2 rounded-lg px-2 py-1.5", p.state === "working" ? "bg-aurora-teal/[0.06]" : "bg-white/[0.02]")}>
      <span aria-hidden="true" className="mt-0.5 grid size-3.5 shrink-0 place-items-center">{icon}</span>
      <div className="min-w-0">
        <div className="truncate font-mono text-[12px] text-snow-100" title={p.plugin}>{p.plugin}</div>
        <div className={clsx("text-[11.5px] leading-snug", p.state === "skipped" ? "text-amber-200" : "text-snow-400")}>
          {cleanDetail(t, p)}
        </div>
        {p.state === "skipped" && p.detail && (
          <div className="mt-0.5 font-mono text-[11px] break-words text-snow-500">{p.detail}</div>
        )}
      </div>
    </li>
  );
}

/** PGPatcher's own names for the patchers, as its options window shows them. */
const PATCHER_NAMES: Record<string, string> = {
  truepbr: "TruePBR",
  parallax: "Parallax",
  "complex-material": "Complex Material",
  "parallax-to-cm": "Upgrade Parallax to Complex Material",
  "fix-sss": "Fix Vanilla Subsurface Scattering",
  "hair-flow-map": "Add Hair Flow Map",
};

/** Seconds since `started`, every second while there is one. */
export function useElapsed(started: string | undefined): number | null {
  const [now, setNow] = useState(() => Date.now());
  useEffect(() => {
    if (!started) return;
    setNow(Date.now());
    const timer = window.setInterval(() => setNow(Date.now()), 1000);
    return () => window.clearInterval(timer);
  }, [started]);
  const since = started ? Date.parse(started) : Number.NaN;
  return Number.isNaN(since) ? null : Math.max(0, Math.round((now - since) / 1000));
}

/**
 * PGPatcher, last in the step (decision 0003): a row like the cleaning's, after the mods. While it runs, its phase,
 * its own count and the time so far; once done, the files it patched and its warnings. The output depends on the
 * player's mods, so a change in MO2 makes it out of date (amber), not failed (ember: the run stopped).
 */
function PgPatcherRow({
  pg,
  running,
  turn,
  busy,
  onRun,
  onLog,
  onSource,
}: {
  pg: PgPatcherView;
  /** The step runs (PGPatcher's turn or not). */
  running: boolean;
  /** The step is on PGPatcher: every mod is in. */
  turn: boolean;
  /** Something runs: the button to run it again waits. */
  busy: boolean;
  onRun: () => void;
  onLog: () => void;
  onSource: () => void;
}) {
  const t = useT();
  const language = useStore((s) => s.language);
  const last = pg.last;
  // A record that says why it stopped is the last attempt's, until a new run starts.
  const live = pg.live && !pg.live.failed ? pg.live : null;
  const stopped = !running && pg.live?.failed ? pg.live : null;
  const working = turn;
  const done = !running && pg.current && last !== null;
  const stale = !running && !stopped && !pg.current && last !== null;
  const phase: PgPatcherPhase = working && live ? live.phase : "starting";
  const count = working ? live?.count : undefined;
  const elapsed = useElapsed(working ? live?.started : undefined);
  const number = (n: number) => n.toLocaleString(language);
  const warnings = done ? last.warnings : [];
  const errors = done ? last.errors : [];
  const plural = (n: number, key: "pgWarnings" | "pgErrors") => t(n === 1 ? `modlist.${key}One` : `modlist.${key}`, { n });

  return (
    <motion.li
      variants={stageItem}
      data-review="pgpatcher-row"
      className={clsx(
        "grid grid-cols-[minmax(0,1fr)_auto] items-start rounded-xl border px-2 transition-colors duration-500",
        done ? "border-moss-400/20 bg-moss-400/[0.04]"
          : working ? "border-aurora-teal/30 bg-aurora-teal/[0.05]"
            : stopped ? "border-ember-400/25 bg-ember-500/[0.05]"
              : stale ? "border-amber-400/25 bg-amber-400/[0.04]"
                : "border-white/8 bg-black/20",
      )}
    >
      <details className="group min-w-0">
        <summary className="flex min-h-9 cursor-pointer list-none flex-wrap items-center gap-x-2 gap-y-1 rounded-lg px-1 py-1 text-left hover:bg-white/[0.04] [&::-webkit-details-marker]:hidden">
          <span
            aria-hidden="true"
            className={clsx(
              "grid size-6 shrink-0 place-items-center rounded-md",
              done ? "bg-moss-400/10 text-moss-300"
                : working ? "bg-aurora-teal/10 text-aurora-teal"
                  : stopped ? "bg-ember-500/12 text-ember-300"
                    : stale ? "bg-amber-400/10 text-amber-200"
                      : "bg-white/[0.04] text-snow-300",
            )}
          >
            {done ? <CircleCheck className="size-3.5" />
              : working ? <LoaderCircle className="size-3.5 animate-spin" />
                : stopped || stale ? <TriangleAlert className="size-3.5" />
                  : <Layers className="size-3.5" />}
          </span>
          <span className="text-[13.5px] font-medium text-snow-50">{t("modlist.pgName")}</span>
          <span className="font-mono text-[11px] text-snow-400">PGPatcher {pg.version}</span>
          {done ? (
            <>
              <Badge tone="moss">{t("modlist.pgFiles", { n: number(last.files) })}</Badge>
              {warnings.length > 0 && <Badge tone="amber">{plural(warnings.length, "pgWarnings")}</Badge>}
              {errors.length > 0 && <Badge tone="ember">{plural(errors.length, "pgErrors")}</Badge>}
            </>
          ) : (
            <Badge tone={working ? "teal" : stopped ? "ember" : stale ? "amber" : "muted"} pulse={working}>
              {t(working ? "modlist.pgRunning" : stopped ? "modlist.pgStopped" : stale ? "modlist.pgStale" : "modlist.statePending")}
            </Badge>
          )}
          {(done || stale) && <span className="ml-auto shrink-0 font-mono text-[11.5px] text-snow-400">{duration(last.seconds, t)}</span>}
          <ChevronDown aria-hidden="true" className={clsx("size-4 shrink-0 text-snow-300 group-open:rotate-180", !(done || stale) && "ml-auto")} />
        </summary>
        <div className="px-2 pt-1 pb-3 pl-9" data-review="pgpatcher-details">
          <p className="text-[12.5px] leading-relaxed text-snow-300">{t("modlist.pgWhy")}</p>
          {last && (
            <dl className="mt-3 grid grid-cols-2 gap-x-6 gap-y-2 sm:grid-cols-4">
              <PgFact label={t("modlist.pgFactFiles")} value={number(last.files)} />
              <PgFact label={t("modlist.pgFactTime")} value={duration(last.seconds, t)} />
              {last.truepbrEntries !== null && <PgFact label={t("modlist.pgFactPbr")} value={number(last.truepbrEntries)} />}
              <PgFact
                label={t("modlist.pgFactWhen")}
                value={new Date(last.finished).toLocaleString(language, { day: "numeric", month: "short", hour: "2-digit", minute: "2-digit" })}
              />
            </dl>
          )}
          <dl className="mt-3 grid grid-cols-[auto_minmax(0,1fr)] gap-x-3 gap-y-1 text-[12px]">
            <dt className="text-snow-400">{t("modlist.pgPatchers")}</dt>
            <dd className="text-snow-200">{pg.patchers.map((id) => PATCHER_NAMES[id] ?? id).join(" · ")}</dd>
            {last && (
              <>
                <dt className="text-snow-400">{t("modlist.pgFactPlugins")}</dt>
                <dd className="font-mono text-snow-200">{last.plugins.join(", ")}</dd>
              </>
            )}
          </dl>
          <PgMessages title={t("modlist.pgWarningsTitle")} lines={warnings} tone="amber" note={t("modlist.pgWarningsNote")} />
          <PgMessages title={t("modlist.pgErrorsTitle")} lines={errors} tone="ember" />
          {stopped?.failed && <PgMessages title={t("modlist.pgStoppedTitle")} lines={[stopped.failed]} tone="ember" />}
          <div className="mt-3 flex flex-wrap items-center gap-x-3 gap-y-1 text-[12px] text-snow-400">
            <span>{t("modlist.pgCredit")}</span>
            <Button variant="ghost" size="sm" trailingIcon={ExternalLink} onClick={onSource}>
              {t("modlist.pgSource")}
            </Button>
            {last && !stopped && (
              <Button variant="ghost" size="sm" icon={FileText} onClick={onLog}>
                {t("modlist.pgOpenLog")}
              </Button>
            )}
          </div>
        </div>
      </details>
      {/* No page to open: an empty slot keeps the chevron in line with the mods' rows. */}
      <span aria-hidden="true" className="size-8 shrink-0" />
      {working && (
        <div className="col-span-2 flex flex-wrap items-center gap-x-4 gap-y-1 px-1 pb-2 pl-9 text-[12.5px]" data-review="pgpatcher-live">
          <span className="font-mono text-aurora-teal" aria-live="polite">{t(`modlist.pgPhase.${phase}`)}</span>
          {count && (
            <span className="font-mono text-snow-300 tabular-nums">
              {t(phase === "textures" ? "modlist.pgCountTextures" : "modlist.pgCountMeshes", { done: number(count[0]), total: number(count[1]) })}
            </span>
          )}
          {elapsed !== null && (
            <span className="ml-auto font-mono text-snow-300 tabular-nums">{t("modlist.pgSoFar", { time: duration(elapsed, t) })}</span>
          )}
        </div>
      )}
      {stopped && (
        <div className="col-span-2 flex flex-wrap items-center gap-x-4 gap-y-2 px-1 pb-2 pl-9">
          <p className="min-w-[220px] flex-1 text-[12.5px] leading-relaxed text-ember-300">
            {t("modlist.pgStoppedAt", { phase: t(`modlist.pgPhase.${stopped.phase}`) })}
          </p>
          <Button variant="ghost" size="sm" icon={FileText} onClick={onLog}>
            {t("modlist.pgOpenLog")}
          </Button>
        </div>
      )}
      {stale && (
        <div className="col-span-2 flex flex-wrap items-center gap-x-4 gap-y-2 px-1 pb-2 pl-9">
          <p className="min-w-[220px] flex-1 text-[12.5px] leading-relaxed text-amber-200">{t("modlist.pgStaleWhy")}</p>
          <Button variant="secondary" size="sm" icon={RefreshCw} disabled={busy} onClick={onRun}>
            {t("modlist.pgRunAgain")}
          </Button>
        </div>
      )}
    </motion.li>
  );
}

function PgFact({ label, value }: { label: string; value: string }) {
  return (
    <div className="min-w-0">
      <dt className="text-[11.5px] text-snow-400">{label}</dt>
      <dd className="font-mono text-[13px] text-snow-50 tabular-nums">{value}</dd>
    </div>
  );
}

/** PGPatcher's own lines (its warnings, its errors, why it stopped), in English as it wrote them. */
function PgMessages({ title, lines, tone, note }: { title: string; lines: string[]; tone: "amber" | "ember"; note?: string }) {
  if (lines.length === 0) return null;
  return (
    <div className="mt-3">
      <div className={clsx("text-[12px] font-medium", tone === "amber" ? "text-amber-200" : "text-ember-300")}>{title}</div>
      <ul className="mt-1 flex flex-col gap-1">
        {lines.map((line, i) => (
          <li key={i} className="rounded-lg bg-white/[0.02] px-2 py-1.5 font-mono text-[11.5px] break-words text-snow-300">
            {line}
          </li>
        ))}
      </ul>
      {note && <p className="mt-1 text-[12px] leading-relaxed text-snow-400">{note}</p>}
    </div>
  );
}

/** The new-game confirmation, which the disabled Update button points to. */
const CONFIRM_ID = "list-update-confirm";

/** "24 new mods · 1 removed": the counts that aren't zero. */
/** The settings an update adds or changes, and where the player changes them. Nothing when it has none. */
export function UpdateOptionsLine({ update }: { update: ListUpdate }) {
  const t = useT();
  const language = useStore((s) => s.language);
  if (update.optionsAdded.length === 0 && update.optionsChanged.length === 0) return null;
  const parts = [
    update.optionsAdded.length > 0 ? t("modlist.updateOptionsNew", { names: listOptionNames(language, update.optionsAdded) }) : null,
    update.optionsChanged.length > 0
      ? t("modlist.updateOptionsChanged", { names: listOptionNames(language, update.optionsChanged) })
      : null,
    t("modlist.updateOptionsWhere"),
  ].filter(Boolean);
  return (
    <p className="mt-1.5 flex items-start gap-2 text-[12.5px] leading-relaxed text-frost-200">
      <SlidersHorizontal className="mt-[3px] size-3.5 shrink-0" strokeWidth={2.2} />
      <span>{parts.join(" ")}</span>
    </p>
  );
}

export function updateSummary(t: Translate, update: ListUpdate): string {
  const parts = (
    [
      [update.added, "modlist.updateAdded"],
      [update.changed, "modlist.updateChanged"],
      [update.removed, "modlist.updateRemoved"],
    ] as const
  )
    .filter(([n]) => n > 0)
    .map(([n, key]) => t(n === 1 ? `${key}One` : `${key}Many`, { n }));
  return parts.length > 0 ? parts.join(" · ") : t("modlist.updateNoMods");
}

/**
 * What the update to a newer list does: counts, download size, and whether saves keep working. An update that
 * needs a new game is amber, not red (nothing failed), and asks the player to confirm before it can start.
 */
function UpdateCard({
  update,
  accepted,
  onAccept,
  confirmable,
  onNotes,
  onSaves,
}: {
  update: ListUpdate;
  accepted: boolean;
  onAccept: (value: boolean) => void;
  /** The update can start now (not while it runs). */
  confirmable: boolean;
  onNotes: () => void;
  onSaves: () => void;
}) {
  const t = useT();
  const safe = update.savesSafe;
  return (
    <StageBlock glow={safe ? "frost" : "gold"} className="p-5">
      <div className="flex items-start gap-4">
        <div className={clsx("grid size-11 shrink-0 place-items-center rounded-xl", safe ? "bg-frost-400/10 text-frost-200" : "bg-amber-400/10 text-amber-200")}>
          {safe ? <Sparkles className="size-5" /> : <TriangleAlert className="size-5" />}
        </div>
        <div className="min-w-0 flex-1">
          <div className="flex flex-wrap items-center gap-2">
            <span className="text-[14px] font-medium text-snow-50">{t("modlist.updateTitle", { version: update.version })}</span>
            <Badge tone="muted">v{update.from} → v{update.version}</Badge>
          </div>
          <div className="mt-1 flex flex-wrap gap-x-4 gap-y-1 text-[12.5px] text-snow-400">
            <span>{updateSummary(t, update)}</span>
            {update.downloadSize > 0 && <span className="text-frost-200">{t("modlist.toDownload", { size: formatBytes(update.downloadSize) })}</span>}
          </div>
          <p className={clsx("mt-2 text-[12.5px] leading-relaxed", safe ? "text-moss-300" : "text-amber-200")}>
            {safe ? t("modlist.updateSavesSafe") : t("modlist.updateNewGame")}
          </p>
          <UpdateOptionsLine update={update} />
          <UpdateCleanLine update={update} />
        </div>
        <Button variant="ghost" size="sm" trailingIcon={ExternalLink} onClick={onNotes} className="shrink-0">
          {t("modlist.updateNotes")}
        </Button>
      </div>
      {!safe && confirmable && (
        <div className="mt-4 flex flex-wrap items-center gap-x-4 gap-y-2 border-t border-white/[0.06] pt-4 pl-15">
          <label className="flex min-w-0 flex-1 cursor-pointer items-center gap-3">
            <Switch checked={accepted} onChange={onAccept} label={t("modlist.updateConfirm", { from: update.from })} />
            <span id={CONFIRM_ID} className="text-[13px] text-snow-100">{t("modlist.updateConfirm", { from: update.from })}</span>
          </label>
          <Button variant="ghost" size="sm" icon={FolderOpen} onClick={onSaves}>
            {t("modlist.updateOpenSaves")}
          </Button>
        </div>
      )}
    </StageBlock>
  );
}

function ModRow({
  mod,
  index,
  active,
  base = false,
  linkLabel,
  onOpen,
}: {
  mod: ModView;
  index: number;
  active: boolean;
  /** Installed before the list (SKSE): shows a "base" mark instead of a list position. */
  base?: boolean;
  linkLabel: string;
  /** Opens the mod's Nexus page. Left out for a mod that isn't a Nexus file (the list's own files, a link). */
  onOpen?: () => void;
}) {
  const t = useT();
  const language = useStore((s) => s.language);
  const description = modDescription(language, mod.id, mod.why);
  const installed = mod.state === "installed";
  const changed = mod.state === "changed";
  const tone = installed ? "moss" : active ? "teal" : changed ? "amber" : "muted";
  const label = installed
    ? t("modlist.stateInstalled")
    : active
      ? t("modlist.stateWorking")
      : changed
        ? t("modlist.stateChanged")
        : t("modlist.statePending");
  const version = /^\d/.test(mod.version) ? `v${mod.version}` : mod.version;

  return (
    <motion.li
      variants={stageItem}
      className={clsx(
        "grid grid-cols-[minmax(0,1fr)_auto] items-start rounded-xl border px-2 transition-colors duration-500",
        installed
          ? "border-moss-400/20 bg-moss-400/[0.04]"
          : active
            ? "border-aurora-teal/30 bg-aurora-teal/[0.05]"
            : "border-white/8 bg-black/20",
      )}
    >
      <details className="group min-w-0">
        <summary className="flex min-h-9 cursor-pointer list-none flex-wrap items-center gap-x-2 gap-y-1 rounded-lg px-1 py-1 text-left hover:bg-white/[0.04] [&::-webkit-details-marker]:hidden">
          <span
            aria-hidden="true"
            className={clsx(
              "grid size-6 shrink-0 place-items-center rounded-md font-mono text-[11px]",
              installed ? "bg-moss-400/10 text-moss-300" : active ? "bg-aurora-teal/10 text-aurora-teal" : "bg-white/[0.04] text-snow-300",
            )}
          >
            {installed ? <CircleCheck className="size-3.5" /> : active ? <LoaderCircle className="size-3.5 animate-spin" /> : base ? <Braces className="size-3.5" /> : index + 1}
          </span>
          <span className="text-[13.5px] font-medium text-snow-50">{mod.name}</span>
          <span className="font-mono text-[11px] text-snow-400">{version}</span>
          {base && <Badge tone="frost">{t("modlist.base")}</Badge>}
          {mod.source !== "nexus" && <Badge>{t(mod.source === "bundled" ? "modlist.sourceList" : "modlist.sourceLink")}</Badge>}
          <Badge tone={tone} pulse={active}>{label}</Badge>
          {mod.size > 0 && <span className="ml-auto shrink-0 font-mono text-[11.5px] text-snow-400">{formatBytes(mod.size)}</span>}
          <ChevronDown aria-hidden="true" className={clsx("size-4 shrink-0 text-snow-300 group-open:rotate-180", mod.size === 0 && "ml-auto")} />
        </summary>
        <p className="px-2 pt-1 pb-2 pl-9 text-[12.5px] leading-relaxed text-snow-300">
          {description}
          {mod.source !== "nexus" && (
            <span className="block pt-1 text-snow-400">
              {t(mod.source === "bundled" ? "modlist.sourceListWhy" : "modlist.sourceLinkWhy")}
            </span>
          )}
        </p>
      </details>
      {onOpen ? (
        <button
          type="button"
          onClick={onOpen}
          title={linkLabel}
          aria-label={t("modlist.openModNexus", { name: mod.name })}
          className="mt-0.5 grid size-8 shrink-0 place-items-center rounded-lg text-snow-300 transition-colors hover:bg-white/[0.06] hover:text-snow-50"
        >
          <ExternalLink className="size-4" />
        </button>
      ) : (
        // No page to open: an empty slot keeps the sizes and chevrons in line with the other rows.
        <span aria-hidden="true" className="size-8 shrink-0" />
      )}
    </motion.li>
  );
}
