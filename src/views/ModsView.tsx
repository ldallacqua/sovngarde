import clsx from "clsx";
import {
  Boxes,
  Castle,
  ChevronRight,
  ExternalLink,
  FileBox,
  FlaskConical,
  Package,
  Puzzle,
  RefreshCw,
  Search,
  Sparkles,
  X,
} from "lucide-react";
import { motion, useReducedMotion } from "motion/react";
import { useCallback, useEffect, useId, useMemo, useRef, useState, type KeyboardEvent, type ReactNode, type RefObject } from "react";
import { Badge, Button, Card, Kbd, SectionLabel } from "@/components/ui";
import { sectionBlurb, useT } from "@/lib/i18n";
import { MANIFEST_URL, NEXUS_MOD_URL } from "@/lib/links";
import { EASE_OUT_EXPO, stageItem } from "@/lib/motion";
import { useStore } from "@/lib/store";
import type { BuildMod, BuildPlugin, BuildSection, Builds } from "@/lib/types";
import { EmptyState, ViewHeader, ViewShell } from "./ViewShell";

/** From this many mods and plugins, the toolbar (search, filters) shows and big sections start folded. */
const BIG_LIST = 25;
const UNSORTED = "\u0000unsorted";
const OWN = "\u0000own";
/**
 * From 1440 px wide, mods and plugins sit side by side, as in MO2. In a big list each pane scrolls by itself, and
 * once the page has scrolled the header away, both fill the window below the toolbar: the window less the title bar
 * (58 px), the toolbar (57), a gap and the page's bottom padding (64).
 */
const PANES = "min-[1440px]:grid-cols-[minmax(0,1.15fr)_minmax(0,1fr)]";
const PANE = "min-[1440px]:max-h-[calc(100vh-12rem)]";
const PANE_BODY = "min-[1440px]:-mx-2 min-[1440px]:min-h-0 min-[1440px]:overflow-y-auto min-[1440px]:px-2";

type Filter = "all" | "trial" | "diff";
type Ranked = { mod: BuildMod; rank: number };
/** `unsorted`: list mods outside every section. `own`: the mods Sovngarde makes on this PC, which need none. */
type Group = { key: string; kind: "section" | "unsorted" | "own"; section: BuildSection | null; mods: Ranked[] };

const differs = (row: { inList: boolean; inCandidate: boolean }) => row.inList !== row.inCandidate;
const fold = (text: string) =>
  text
    .normalize("NFD")
    .replace(/\p{Diacritic}/gu, "")
    .toLowerCase();

/**
 * What each build loads. Without a release candidate: the installed list's mods and plugins. With one (curators):
 * both builds side by side, the trial mods highlighted, and a List / RC column on every row. Mods are grouped by the
 * list's sections (MO2 separators); big lists get a search box and filters.
 */
export function ModsView() {
  const t = useT();
  const backend = useStore((s) => s.backend);
  const status = useStore((s) => s.status);
  const [builds, setBuilds] = useState<Builds | null>(null);
  const [query, setQuery] = useState("");
  const [search, setSearch] = useState("");
  const [filter, setFilter] = useState<Filter>("all");
  const [collapsed, setCollapsed] = useState<Set<string> | null>(null);
  const [instant, setInstant] = useState(false);
  const searchRef = useRef<HTMLInputElement>(null);
  const modsCardRef = useRef<HTMLDivElement>(null);
  const modsBodyRef = useRef<HTMLDivElement>(null);
  const pluginsBodyRef = useRef<HTMLDivElement>(null);

  const load = useCallback(async () => {
    if (!backend) return;
    setBuilds(await backend.listBuilds().catch(() => null));
  }, [backend]);

  useEffect(() => {
    void load();
  }, [load]);

  useEffect(() => {
    const id = window.setTimeout(() => setSearch(query), 120);
    return () => window.clearTimeout(id);
  }, [query]);

  const compare = builds?.candidate === true;
  const big = builds !== null && builds.mods.length + builds.plugins.length >= BIG_LIST;
  const groups = useMemo(() => groupMods(builds), [builds]);
  const storageKey = `sovngarde.mods.collapsed.${status?.modlistInstalledVersion ?? "none"}`;

  // Folded sections: remembered per list version; by default a big list shows only what's on trial or differs.
  useEffect(() => {
    if (!builds || collapsed !== null) return;
    setCollapsed(initialCollapsed(groups, builds, storageKey));
  }, [builds, groups, collapsed, storageKey]);

  // "/" jumps to the search box, as in most lists.
  useEffect(() => {
    if (!big) return;
    const onKey = (e: globalThis.KeyboardEvent) => {
      const target = e.target as HTMLElement | null;
      if (e.key !== "/" || e.ctrlKey || e.metaKey || e.altKey) return;
      if (target && (target.isContentEditable || ["INPUT", "TEXTAREA", "SELECT"].includes(target.tagName))) return;
      e.preventDefault();
      searchRef.current?.focus();
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [big]);

  const activeFilter: Filter = compare ? filter : "all";
  const needle = fold(search.trim());
  const filtering = needle !== "" || activeFilter !== "all";

  // In side-by-side panes, new results start at the top of each pane.
  useEffect(() => {
    for (const body of [modsBodyRef.current, pluginsBodyRef.current]) body?.scrollTo({ top: 0 });
  }, [needle, activeFilter]);
  const passes = (row: { trial: boolean; inList: boolean; inCandidate: boolean }) =>
    activeFilter === "all" || (activeFilter === "trial" ? row.trial : differs(row));
  const modVisible = (m: BuildMod) => passes(m) && (!needle || fold(m.name).includes(needle));
  const pluginVisible = (p: BuildPlugin) =>
    passes(p) && (!needle || fold(p.name).includes(needle) || (p.provider !== null && fold(p.provider).includes(needle)));

  const allMods = builds?.mods ?? [];
  const allPlugins = builds?.plugins ?? [];
  const visibleMods = allMods.filter(modVisible).length;
  const visiblePlugins = allPlugins.filter(pluginVisible).length;
  const listMods = allMods.filter((m) => m.inList);
  const candidateMods = allMods.filter((m) => m.inCandidate);
  const sectioned = (builds?.sections.length ?? 0) > 0;

  const setFolded = (next: Set<string>, animate: boolean) => {
    setInstant(!animate);
    setCollapsed(next);
    try {
      localStorage.setItem(storageKey, JSON.stringify([...next]));
    } catch {
      // The choice just isn't remembered.
    }
  };
  const toggle = (key: string) => {
    const next = new Set(collapsed ?? []);
    if (next.has(key)) next.delete(key);
    else next.add(key);
    setFolded(next, true);
  };
  const noMatch = (
    <p className="mt-4 px-2 text-[13px] text-snow-400">
      {needle ? t("mods.noMatch", { q: search.trim() }) : t("mods.noMatchFilter")}
    </p>
  );

  return (
    <ViewShell wide>
      <ViewHeader icon={Puzzle} title={t("mods.title")} lead={t(compare ? "mods.leadCandidate" : "mods.lead")}>
        <div className="flex shrink-0 items-center gap-2">
          {backend && (
            <Button variant="ghost" icon={ExternalLink} title={t("mods.viewManifestHint")} onClick={() => void backend.openLink(MANIFEST_URL)}>
              {t("mods.viewManifest")}
            </Button>
          )}
          <Button icon={RefreshCw} onClick={() => void load()}>
            {t("common.refresh")}
          </Button>
        </div>
      </ViewHeader>
      {!status?.mo2Installed ? (
        <EmptyState icon={Boxes} text={t("studio.unavailable")} />
      ) : (
        <>
          {builds && compare && (
            <motion.div variants={stageItem} className={clsx("grid grid-cols-2 gap-5", PANES)}>
              <BuildCard
                tone="gold"
                icon={Package}
                title={t("mods.list")}
                version={status.modlistInstalledVersion}
                profile={t("mods.defaultProfile")}
                mods={listMods.length}
                plugins={allPlugins.filter((p) => p.inList).length}
              />
              <BuildCard
                tone="frost"
                icon={FlaskConical}
                title={t("mods.candidate")}
                profile={t("mods.curation")}
                mods={candidateMods.length}
                plugins={allPlugins.filter((p) => p.inCandidate).length}
                trial={candidateMods.filter((m) => m.trial).length}
              />
            </motion.div>
          )}
          {big && builds && (
            <Toolbar
              inputRef={searchRef}
              query={query}
              onQuery={setQuery}
              onEscape={() => modsCardRef.current?.querySelector<HTMLElement>("[data-section-toggle]")?.focus()}
              compare={compare}
              filter={activeFilter}
              onFilter={setFilter}
              trialCount={allMods.filter((m) => m.trial).length}
              diffCount={allMods.filter(differs).length}
              sections={sectioned}
              filtering={filtering}
              live={filtering ? t("mods.liveMatches", { mods: visibleMods, plugins: visiblePlugins }) : ""}
              onExpandAll={() => setFolded(new Set(), false)}
              onCollapseAll={() => setFolded(new Set(groups.map((g) => g.key)), false)}
            />
          )}
          <div className={clsx("grid grid-cols-1 gap-5", PANES)}>
            <Card ref={modsCardRef} data-mods-card variants={stageItem} className={clsx("flex flex-col p-5", big && PANE)}>
              <ListHeader compare={compare} count={filtering ? t("mods.matches", { n: visibleMods, total: allMods.length }) : null}>
                {t("mods.mods")} · {t("mods.priority")}
              </ListHeader>
              <div ref={modsBodyRef} className={clsx("flex flex-col", big && PANE_BODY)}>
                {builds && builds.mods.length === 0 && builds.gameContent === 0 ? (
                  <p className="mt-6 text-[13px] text-snow-400">{t("mods.emptyMods")}</p>
                ) : (
                  <div className="mt-2 flex flex-col gap-1">
                    {groups.map((group) => {
                      const shown = group.mods.filter((r) => modVisible(r.mod));
                      if (filtering && shown.length === 0) return null;
                      const open = filtering || !(collapsed?.has(group.key) ?? false);
                      const rows = group.mods.map((r, i) => (
                        <ModRow key={r.mod.name} mod={r.mod} index={i} rank={r.rank} compare={compare} hidden={!modVisible(r.mod)} />
                      ));
                      if (!sectioned) return <ul key={group.key} className="flex flex-col gap-0.5">{rows}</ul>;
                      return (
                        <SectionGroup
                          key={group.key}
                          group={group}
                          compare={compare}
                          open={open}
                          instant={instant}
                          shown={filtering ? shown.length : null}
                          onToggle={filtering ? undefined : () => toggle(group.key)}
                        >
                          {rows}
                        </SectionGroup>
                      );
                    })}
                    {filtering && visibleMods === 0 && noMatch}
                    {builds && builds.gameContent > 0 && !filtering && (
                      <ul className="flex flex-col">
                        <GroupRow
                          index={0}
                          icon={Castle}
                          label={t("mods.gameContent")}
                          hint={t("mods.gameContentHint", { n: builds.gameContent })}
                          compare={compare}
                        />
                      </ul>
                    )}
                  </div>
                )}
              </div>
            </Card>
            <Card variants={stageItem} className={clsx("flex flex-col p-5", big && PANE)}>
              <ListHeader compare={compare} count={filtering ? t("mods.matches", { n: visiblePlugins, total: allPlugins.length }) : null}>
                {t("mods.plugins")} · {t("mods.loadOrder")}
              </ListHeader>
              <div ref={pluginsBodyRef} className={clsx("flex flex-col", big && PANE_BODY)}>
                {builds && builds.plugins.length === 0 && builds.anniversaryPlugins === 0 ? (
                  <p className="mt-6 text-[13px] text-snow-400">{t("mods.emptyPlugins")}</p>
                ) : (
                  <ul className="mt-2 flex flex-col gap-0.5">
                    {builds && builds.anniversaryPlugins > 0 && !filtering && (
                      <GroupRow
                        index={0}
                        icon={Sparkles}
                        label={t("mods.anniversary")}
                        hint={t("mods.anniversaryHint", { n: builds.anniversaryPlugins })}
                        compare={compare}
                      />
                    )}
                    {allPlugins.map((p, i) => (
                      <PluginRow key={p.name} plugin={p} index={i + 1} compare={compare} hidden={!pluginVisible(p)} />
                    ))}
                  </ul>
                )}
                {filtering && visiblePlugins === 0 && allPlugins.length > 0 && noMatch}
                {builds && builds.plugins.length === 0 && builds.anniversaryPlugins > 0 && (
                  <p className="mt-4 text-[12.5px] text-snow-400">{t("mods.emptyPlugins")}</p>
                )}
              </div>
            </Card>
          </div>
        </>
      )}
    </ViewShell>
  );
}

/** The mods by section, in the order MO2 shows them: list mods above every separator first, flagged; Sovngarde's last. */
function groupMods(builds: Builds | null): Group[] {
  if (!builds) return [];
  const ranked = builds.mods.map((mod, i) => ({ mod, rank: builds.mods.length - i }));
  if (builds.sections.length === 0) return [{ key: "", kind: "section", section: null, mods: ranked }];
  const known = (name: string | null) => name !== null && builds.sections.some((s) => s.name.toLowerCase() === name.toLowerCase());
  const theirs = ranked.filter((r) => !r.mod.own);
  const groups: Group[] = [];
  const unsorted = theirs.filter((r) => !known(r.mod.section));
  if (unsorted.length > 0) groups.push({ key: UNSORTED, kind: "unsorted", section: null, mods: unsorted });
  for (const section of builds.sections) {
    const mods = theirs.filter((r) => r.mod.section?.toLowerCase() === section.name.toLowerCase());
    if (mods.length > 0) groups.push({ key: section.name, kind: "section", section, mods });
  }
  // Sovngarde's own mods last, next to the lowest priority: each row keeps its rank.
  const own = ranked.filter((r) => r.mod.own);
  if (own.length > 0) groups.push({ key: OWN, kind: "own", section: null, mods: own });
  return groups;
}

/** A small list shows everything; a big one opens only the sections with trial mods or differences. */
function initialCollapsed(groups: Group[], builds: Builds, storageKey: string): Set<string> {
  try {
    const saved = localStorage.getItem(storageKey);
    if (saved) return new Set(JSON.parse(saved) as string[]);
  } catch {
    // Fall back to the defaults.
  }
  if (builds.mods.length + builds.plugins.length < BIG_LIST) return new Set();
  const interesting = (g: Group) => g.key === UNSORTED || g.mods.some((r) => r.mod.trial || (builds.candidate && differs(r.mod)));
  const open = groups.filter(interesting);
  const keep = open.length > 0 ? open : groups.slice(0, 1);
  return new Set(groups.filter((g) => !keep.includes(g)).map((g) => g.key));
}

function Toolbar({
  inputRef,
  query,
  onQuery,
  onEscape,
  compare,
  filter,
  onFilter,
  trialCount,
  diffCount,
  sections,
  filtering,
  live,
  onExpandAll,
  onCollapseAll,
}: {
  inputRef: RefObject<HTMLInputElement | null>;
  query: string;
  onQuery: (q: string) => void;
  onEscape: () => void;
  compare: boolean;
  filter: Filter;
  onFilter: (f: Filter) => void;
  trialCount: number;
  diffCount: number;
  sections: boolean;
  /** While a search or filter is on, every matching section is open: the buttons wait. */
  filtering: boolean;
  /** Read out by screen readers when the results change. */
  live: string;
  onExpandAll: () => void;
  onCollapseAll: () => void;
}) {
  const t = useT();
  const chips: { id: Filter; label: string; count?: number }[] = [
    { id: "all", label: t("mods.filterAll") },
    { id: "trial", label: t("mods.filterTrial"), count: trialCount },
    { id: "diff", label: t("mods.filterDiff"), count: diffCount },
  ];
  return (
    <motion.div
      variants={stageItem}
      className="sticky top-0 z-20 -mx-3 -my-2 flex flex-wrap items-center gap-3 rounded-2xl bg-ink-950/70 px-3 py-2 backdrop-blur-xl"
    >
      <label className="relative flex h-10 min-w-[260px] flex-1 items-center rounded-xl border border-white/10 bg-white/[0.04] transition-colors focus-within:border-frost-300/40 focus-within:bg-white/[0.06]">
        <Search aria-hidden className="pointer-events-none absolute left-3 size-4 text-snow-400" strokeWidth={1.9} />
        <input
          ref={inputRef}
          type="search"
          value={query}
          onChange={(e) => onQuery(e.target.value)}
          onKeyDown={(e) => {
            if (e.key !== "Escape") return;
            e.preventDefault();
            if (query) onQuery("");
            else onEscape();
          }}
          aria-label={t("mods.search")}
          placeholder={t("mods.search")}
          className="h-full w-full bg-transparent pr-16 pl-9 text-[13.5px] text-snow-50 outline-none placeholder:text-snow-500 [&::-webkit-search-cancel-button]:hidden"
        />
        {query ? (
          <button
            type="button"
            aria-label={t("mods.clearSearch")}
            title={t("mods.clearSearch")}
            onClick={() => {
              onQuery("");
              inputRef.current?.focus();
            }}
            className="absolute right-2 grid size-7 place-items-center rounded-lg text-snow-400 hover:bg-white/[0.08] hover:text-snow-50"
          >
            <X className="size-4" />
          </button>
        ) : (
          <span aria-hidden className="pointer-events-none absolute right-3">
            <Kbd>/</Kbd>
          </span>
        )}
      </label>
      {compare && (
        <div role="group" aria-label={t("mods.filters")} className="flex items-center gap-1 rounded-xl border border-white/10 bg-white/[0.03] p-1">
          {chips.map((chip) => (
            <button
              key={chip.id}
              type="button"
              aria-pressed={filter === chip.id}
              onClick={() => onFilter(chip.id)}
              className={clsx(
                "flex h-8 items-center gap-1.5 rounded-lg px-3 text-[12.5px] font-medium transition-colors",
                filter === chip.id ? "bg-frost-300/15 text-frost-100 shadow-[inset_0_0_0_1px_rgb(143_223_251/0.25)]" : "text-snow-300 hover:bg-white/[0.05] hover:text-snow-50",
              )}
            >
              {chip.label}
              {chip.count !== undefined && <span className="font-mono text-[11px] text-snow-400 tabular-nums">{chip.count}</span>}
            </button>
          ))}
        </div>
      )}
      <p role="status" className="sr-only">
        {live}
      </p>
      {sections && (
        <div className="flex items-center gap-1">
          <Button variant="ghost" size="sm" disabled={filtering} onClick={onExpandAll}>
            {t("mods.expandAll")}
          </Button>
          <Button variant="ghost" size="sm" disabled={filtering} onClick={onCollapseAll}>
            {t("mods.collapseAll")}
          </Button>
        </div>
      )}
    </motion.div>
  );
}

/** A section: a header that folds it, then its mods. */
function SectionGroup({
  group,
  compare,
  open,
  instant,
  shown,
  onToggle,
  children,
}: {
  group: Group;
  compare: boolean;
  open: boolean;
  instant: boolean;
  /** While filtering: how many of its mods match. */
  shown: number | null;
  onToggle?: () => void;
  children: ReactNode;
}) {
  const t = useT();
  const language = useStore((s) => s.language);
  const bodyId = useId();
  const reducedMotion = useReducedMotion();
  const { section, mods } = group;
  const trial = mods.filter((r) => r.mod.trial).length;
  const diff = compare ? mods.filter((r) => differs(r.mod)).length : 0;
  const ranks = mods.map((r) => r.rank);
  const top = Math.max(...ranks);
  const bottom = Math.min(...ranks);
  const unsorted = group.kind === "unsorted";
  const name = section?.name ?? t(group.kind === "own" ? "mods.own" : "mods.unsorted");
  const blurb = section ? sectionBlurb(language, section.name, section.blurb) : group.kind === "own" ? t("mods.ownBlurb") : null;
  // Sovngarde's own mods load at both ends: a range would claim the ranks between. A section keeps its range.
  const contiguous = group.kind !== "own" || top - bottom + 1 === mods.length;
  // A new section whose mods are all on trial says so once.
  const allTrial = section !== null && !section.inList && trial === mods.length;

  // Folding a section with focus inside would drop focus to the page: hand it to the header.
  const headerRef = useRef<HTMLButtonElement>(null);
  const bodyRef = useRef<HTMLDivElement>(null);
  useEffect(() => {
    if (!open && bodyRef.current?.contains(document.activeElement)) headerRef.current?.focus();
  }, [open]);

  const onKeyDown = (e: KeyboardEvent<HTMLButtonElement>) => {
    if (!["ArrowDown", "ArrowUp", "Home", "End"].includes(e.key)) return;
    const card = e.currentTarget.closest("[data-mods-card]");
    const toggles = [...(card?.querySelectorAll<HTMLButtonElement>("[data-section-toggle]") ?? [])];
    const at = toggles.indexOf(e.currentTarget);
    const next =
      e.key === "Home" ? 0 : e.key === "End" ? toggles.length - 1 : e.key === "ArrowDown" ? Math.min(at + 1, toggles.length - 1) : Math.max(at - 1, 0);
    e.preventDefault();
    toggles[next]?.focus();
  };

  return (
    <div className="flex flex-col">
      <button
        ref={headerRef}
        type="button"
        data-section-toggle
        aria-expanded={open}
        aria-controls={bodyId}
        disabled={!onToggle}
        onClick={onToggle}
        onKeyDown={onKeyDown}
        className="group flex min-h-10 w-full items-center gap-2.5 rounded-lg px-2 py-1.5 text-left transition-colors hover:bg-white/[0.035] disabled:cursor-default disabled:hover:bg-transparent"
      >
        <ChevronRight
          aria-hidden
          className={clsx("size-4 shrink-0 text-snow-400 transition-transform duration-200 motion-reduce:transition-none", open && "rotate-90", !onToggle && "opacity-40")}
          strokeWidth={2}
        />
        <span className={clsx("shrink-0 text-[13.5px] font-semibold", unsorted ? "text-amber-200" : "text-snow-50")}>{name}</span>
        {blurb && (
          <span className="hidden min-w-0 truncate text-[12px] text-snow-400 lg:inline" title={blurb}>
            {blurb}
          </span>
        )}
        <span className="min-w-2 flex-1" />
        {unsorted && compare && <Badge tone="amber">{t("mods.needsSection")}</Badge>}
        {compare && section && !section.inList && section.inCandidate && <Badge tone="frost">{t("mods.sectionNew")}</Badge>}
        {compare && section && section.inList && !section.inCandidate && <Badge tone="muted">{t("mods.sectionRemoved")}</Badge>}
        {compare && trial > 0 && !allTrial && (
          <Badge tone="frost" icon={FlaskConical}>
            {t("mods.sectionTrial", { n: trial })}
          </Badge>
        )}
        {diff > 0 && diff !== trial && <Badge tone="muted">{t(diff === 1 ? "mods.sectionDiffOne" : "mods.sectionDiff", { n: diff })}</Badge>}
        <span className="shrink-0 text-[12px] text-snow-400 tabular-nums">
          {shown !== null
            ? t("mods.matches", { n: shown, total: mods.length })
            : t(mods.length === 1 ? "mods.countModsOne" : "mods.countMods", { n: mods.length })}
        </span>
        <span className="w-[76px] shrink-0 text-right font-mono text-[11px] text-snow-400 tabular-nums">
          {top === bottom ? `#${top}` : contiguous ? `#${top}–${bottom}` : null}
        </span>
      </button>
      {/* Grid rows from 0fr to 1fr: the height follows the content, also while a search hides rows. */}
      <div
        ref={bodyRef}
        id={bodyId}
        inert={!open}
        className={clsx(
          "grid transition-[grid-template-rows,opacity] ease-[cubic-bezier(0.16,1,0.3,1)]",
          instant || reducedMotion ? "duration-0" : "duration-300",
          open ? "grid-rows-[1fr] opacity-100" : "grid-rows-[0fr] opacity-0",
        )}
      >
        <div className="min-h-0 overflow-hidden">
          <ul className="flex flex-col gap-0.5 pb-1.5 pl-4">{children}</ul>
        </div>
      </div>
    </div>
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

/** The card's label, the match count while filtering, and the List / RC column heads when the builds are compared. */
function ListHeader({ compare, count, children }: { compare: boolean; count: string | null; children: ReactNode }) {
  const t = useT();
  return (
    <div className="flex items-center gap-3">
      <SectionLabel className="min-w-0 flex-1">{children}</SectionLabel>
      {count && <span className="shrink-0 text-[12px] text-frost-200 tabular-nums">{count}</span>}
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

function ModRow({ mod, index, rank, compare, hidden }: { mod: BuildMod; index: number; rank: number; compare: boolean; hidden: boolean }) {
  const t = useT();
  const backend = useStore((s) => s.backend);
  const on = compare ? mod.inList || mod.inCandidate : mod.inList;
  return (
    <Row index={index} trial={mod.trial && compare} hidden={hidden}>
      <span className="w-8 shrink-0 text-right font-mono text-[11px] text-snow-400 tabular-nums">{rank}</span>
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

function PluginRow({ plugin, index, compare, hidden }: { plugin: BuildPlugin; index: number; compare: boolean; hidden: boolean }) {
  const t = useT();
  const on = compare ? plugin.inList || plugin.inCandidate : plugin.inList;
  return (
    <Row index={index} trial={plugin.trial && compare} hidden={hidden}>
      <span className="w-8 shrink-0 text-right font-mono text-[11px] text-snow-400 tabular-nums">{index}</span>
      <FileBox className={clsx("size-4 shrink-0", plugin.trial && compare ? "text-frost-200" : on ? "text-frost-300" : "text-snow-500")} strokeWidth={1.8} />
      <span className="flex min-w-0 flex-1 items-baseline gap-2">
        <span className={clsx("min-w-0 shrink truncate text-[13px]", on ? "text-snow-100" : "text-snow-500 line-through")} title={plugin.name}>
          {plugin.name}
        </span>
        {plugin.provider && plugin.provider !== plugin.name.replace(/\.(esp|esm|esl)$/i, "") && (
          <span className="min-w-0 truncate text-[11.5px] text-snow-500" title={plugin.provider}>
            {t("mods.providedBy", { mod: plugin.provider })}
          </span>
        )}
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
      <span className="w-8 shrink-0" />
      <Icon className="size-4 shrink-0 text-gold-300/80" strokeWidth={1.8} />
      <span className="flex min-w-0 flex-1 flex-col">
        <span className="truncate text-[13px] text-snow-200">{label}</span>
        <span className="truncate text-[11.5px] text-snow-400">{hint}</span>
      </span>
      {compare && <Marks inList inCandidate />}
    </Row>
  );
}

function Row({ index, trial, hidden, children }: { index: number; trial?: boolean; hidden?: boolean; children: ReactNode }) {
  return (
    <motion.li
      initial={{ opacity: 0, x: -10 }}
      animate={{ opacity: 1, x: 0 }}
      transition={{ delay: Math.min(index, 20) * 0.03, duration: 0.45, ease: EASE_OUT_EXPO }}
      className={clsx(
        "group relative min-h-9 items-center gap-3 rounded-lg px-2 py-1.5 transition-colors",
        hidden ? "hidden" : "flex",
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
