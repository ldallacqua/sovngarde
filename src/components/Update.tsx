// The app's self-update (crates/core/src/update.rs): a title bar pill while an update downloads or waits,
// the dialog that restarts into it, and the Updates card in Settings. The installed app checks GitHub by
// itself; nothing here is needed for an update to arrive, only to install it sooner.

import clsx from "clsx";
import type { LucideIcon } from "lucide-react";
import { ArrowDownToLine, CircleCheck, FlaskConical, Gamepad2, LoaderCircle, PowerOff, RefreshCw, RotateCw, TriangleAlert } from "lucide-react";
import { AnimatePresence, motion } from "motion/react";
import { useEffect, useId, useRef, useState, type KeyboardEvent } from "react";
import { Button, Card } from "@/components/ui";
import { ProgressBar } from "@/components/ProgressBar";
import { Emblem } from "@/components/Emblem";
import { useT } from "@/lib/i18n";
import { EASE_OUT_EXPO, bouncy, spring, stageItem } from "@/lib/motion";
import { useStore } from "@/lib/store";
import type { Language, UpdateBlocker, UpdateStatus } from "@/lib/types";

const fraction = (u: UpdateStatus) => (u.total > 0 ? Math.min(1, u.received / u.total) : null);
const percent = (u: UpdateStatus) => Math.round((fraction(u) ?? 0) * 100);

/** What keeps "Restart and update" waiting right now, as the app sees it. */
function useLiveBlocker(): UpdateBlocker | null {
  return useStore((s) =>
    s.running ? "run" : s.gameTest.running || s.worldTest.running ? "test" : s.session?.gameRunning ? "game" : null,
  );
}

const BLOCKER_ICONS: Record<UpdateBlocker, LucideIcon> = { run: LoaderCircle, game: Gamepad2, test: FlaskConical };
const BLOCKER_TEXT: Record<UpdateBlocker, "blockedRun" | "blockedGame" | "blockedTest"> = {
  run: "blockedRun",
  game: "blockedGame",
  test: "blockedTest",
};

/* ───────────── Title bar pill ───────────── */

export function UpdatePill() {
  const t = useT();
  const update = useStore((s) => s.update);
  const setUpdateDialog = useStore((s) => s.setUpdateDialog);
  const setView = useStore((s) => s.setView);
  const phase = update?.phase;
  const show = phase === "downloading" || phase === "ready";

  return (
    <AnimatePresence initial={false}>
      {show && update && (
        <motion.button
          key="update-pill"
          type="button"
          layout
          onClick={() => (phase === "ready" ? setUpdateDialog(true) : setView("settings"))}
          initial={{ opacity: 0, scale: 0.6, filter: "blur(6px)" }}
          animate={{ opacity: 1, scale: 1, filter: "blur(0px)" }}
          exit={{ opacity: 0, scale: 0.7, filter: "blur(4px)" }}
          transition={bouncy}
          whileHover={{ y: -1 }}
          whileTap={{ scale: 0.96 }}
          title={phase === "ready" ? t("update.title", { version: update.version ?? "" }) : t("update.downloading", { version: update.version ?? "", percent: percent(update) })}
          aria-label={phase === "ready" ? t("update.pillReady") : t("update.pillDownloading")}
          className={clsx(
            // Just the icon below 1536 px, so the title bar fits the window's default width.
            "group relative flex h-8 shrink-0 items-center gap-2 overflow-hidden rounded-full border px-[5px] text-[12px] font-medium whitespace-nowrap 2xl:pr-3 2xl:pl-2",
            phase === "ready"
              ? "border-aurora-teal/45 bg-aurora-teal/12 text-teal-50 shadow-[0_0_22px_-6px_color-mix(in_oklab,var(--color-aurora-teal)_70%,transparent)]"
              : "border-white/10 bg-white/[0.04] text-snow-200",
          )}
        >
          {phase === "ready" && (
            <span
              aria-hidden
              className="pointer-events-none absolute inset-y-0 left-0 w-1/2 animate-sheen bg-gradient-to-r from-transparent via-white/25 to-transparent"
            />
          )}
          {phase === "ready" ? (
            <span className="relative grid size-5 place-items-center rounded-full bg-aurora-teal text-ink-950">
              <span className="absolute inset-0 animate-ping-soft rounded-full bg-aurora-teal/70" />
              <ArrowDownToLine className="relative size-3" strokeWidth={2.8} />
            </span>
          ) : (
            <Ring value={fraction(update) ?? 0} />
          )}
          <span className="relative max-2xl:hidden">{phase === "ready" ? t("update.pillReady") : t("update.pillDownloading")}</span>
          {phase === "downloading" && <span className="relative font-mono text-[11px] text-snow-400 tabular-nums max-2xl:hidden">{percent(update)}%</span>}
        </motion.button>
      )}
    </AnimatePresence>
  );
}

/** A small progress ring. */
function Ring({ value }: { value: number }) {
  const r = 7;
  const c = 2 * Math.PI * r;
  return (
    <svg viewBox="0 0 20 20" className="size-5 -rotate-90" aria-hidden>
      <circle cx="10" cy="10" r={r} fill="none" stroke="rgb(255 255 255 / 0.12)" strokeWidth="2.2" />
      <motion.circle
        cx="10"
        cy="10"
        r={r}
        fill="none"
        stroke="var(--color-aurora-teal)"
        strokeWidth="2.2"
        strokeLinecap="round"
        strokeDasharray={c}
        animate={{ strokeDashoffset: c * (1 - value) }}
        transition={{ duration: 0.6, ease: EASE_OUT_EXPO }}
      />
    </svg>
  );
}

/* ───────────── Dialog ───────────── */

export function UpdateDialog() {
  const t = useT();
  const open = useStore((s) => s.updateDialog);
  const update = useStore((s) => s.update);
  const applying = useStore((s) => s.updateApplying);
  const language = useStore((s) => s.language);
  const setUpdateDialog = useStore((s) => s.setUpdateDialog);
  const applyUpdate = useStore((s) => s.applyUpdate);
  const live = useLiveBlocker();
  const [returned, setReturned] = useState<UpdateBlocker | null>(null);
  const dialog = useRef<HTMLDivElement>(null);
  const titleId = useId();
  const bodyId = useId();
  const blocker = live ?? returned;
  const visible = open && update?.phase === "ready";
  const notes = (language === "pt-BR" && update?.notesPt) || update?.notes;

  // A blocker the app reported clears once the live state says it's gone.
  useEffect(() => {
    if (!live) setReturned(null);
  }, [live]);

  useEffect(() => {
    if (!visible) return;
    const before = document.activeElement as HTMLElement | null;
    return () => before?.focus?.();
  }, [visible]);

  const later = () => setUpdateDialog(false);
  const restart = async () => setReturned(await applyUpdate());

  const onKeyDown = (event: KeyboardEvent<HTMLDivElement>) => {
    if (event.key === "Escape") {
      event.preventDefault();
      later();
      return;
    }
    if (event.key !== "Tab" || !dialog.current) return;
    const focusable = Array.from(dialog.current.querySelectorAll<HTMLElement>("button:not(:disabled)"));
    if (focusable.length === 0) return;
    const first = focusable[0]!;
    const last = focusable[focusable.length - 1]!;
    if (event.shiftKey && document.activeElement === first) {
      event.preventDefault();
      last.focus();
    } else if (!event.shiftKey && document.activeElement === last) {
      event.preventDefault();
      first.focus();
    }
  };

  return (
    <AnimatePresence>
      {visible && update && (
        <motion.div
          key="update-dialog"
          className="fixed inset-0 z-40 grid place-items-center p-6"
          initial={{ opacity: 0 }}
          animate={{ opacity: 1 }}
          exit={{ opacity: 0, transition: { duration: 0.2 } }}
          transition={{ duration: 0.3 }}
        >
          <div aria-hidden className="absolute inset-0 bg-ink-950/70 backdrop-blur-[6px]" onClick={later} />
          <motion.div
            ref={dialog}
            role="dialog"
            aria-modal="true"
            aria-labelledby={titleId}
            aria-describedby={bodyId}
            onKeyDown={onKeyDown}
            initial={{ opacity: 0, y: 18, scale: 0.96, filter: "blur(6px)" }}
            animate={{ opacity: 1, y: 0, scale: 1, filter: "blur(0px)" }}
            exit={{ opacity: 0, y: 8, scale: 0.98, filter: "blur(4px)", transition: { duration: 0.18 } }}
            transition={{ duration: 0.5, ease: EASE_OUT_EXPO }}
            className="glass-strong relative flex max-h-[calc(100vh-48px)] w-full max-w-[580px] flex-col gap-5 overflow-hidden rounded-3xl p-7"
          >
            <span
              aria-hidden
              className="pointer-events-none absolute inset-x-0 top-0 h-40 bg-[radial-gradient(70%_100%_at_50%_0%,rgb(45_212_191/0.16),transparent)]"
            />

            <div className="relative flex items-start gap-4">
              <motion.span
                initial={{ scale: 0.5, rotate: -14 }}
                animate={{ scale: 1, rotate: 0 }}
                transition={{ ...bouncy, delay: 0.08 }}
                className="relative shrink-0 drop-shadow-[0_8px_22px_rgb(233_196_106/0.35)]"
              >
                <Emblem size={48} animated />
                <motion.span
                  initial={{ scale: 0 }}
                  animate={{ scale: 1 }}
                  transition={{ ...bouncy, delay: 0.3 }}
                  className="absolute -right-1.5 -bottom-1.5 grid size-6 place-items-center rounded-full bg-aurora-teal text-ink-950 shadow-[0_0_0_3px_var(--color-ink-900)]"
                >
                  <ArrowDownToLine className="size-3.5" strokeWidth={2.8} />
                </motion.span>
              </motion.span>
              <div className="flex min-w-0 flex-col gap-2 pt-0.5">
                <div className="flex flex-wrap items-center gap-x-3 gap-y-1.5">
                  <h2 id={titleId} className="font-display text-[19px] font-semibold tracking-[0.02em] text-snow-50">
                    {t("update.title", { version: update.version ?? "" })}
                  </h2>
                  <span className="inline-flex h-6 items-center gap-1.5 rounded-full border border-white/10 bg-black/30 px-2.5 font-mono text-[11px] text-snow-300">
                    {update.current}
                    <span className="text-aurora-teal">→</span>
                    <span className="text-teal-100">{update.version}</span>
                  </span>
                </div>
                <p id={bodyId} className="text-[13.5px] leading-relaxed text-snow-300">
                  {t("update.body")}
                </p>
              </div>
            </div>

            {notes && (
              <div className="relative flex min-h-0 flex-col gap-2.5">
                <div className="text-[11px] font-semibold tracking-[0.22em] text-snow-400 uppercase">{t("update.notes")}</div>
                <Notes text={notes} />
              </div>
            )}

            <AnimatePresence initial={false}>
              {blocker && (
                <motion.div
                  key={blocker}
                  role="status"
                  initial={{ opacity: 0, height: 0 }}
                  animate={{ opacity: 1, height: "auto" }}
                  exit={{ opacity: 0, height: 0 }}
                  transition={{ duration: 0.35, ease: EASE_OUT_EXPO }}
                  className="relative overflow-hidden"
                >
                  <div className="flex items-center gap-3 rounded-2xl border border-gold-400/25 bg-gold-400/[0.08] px-4 py-3 text-[13px] text-gold-100">
                    <BlockerIcon blocker={blocker} />
                    {t(`update.${BLOCKER_TEXT[blocker]}`)}
                  </div>
                </motion.div>
              )}
            </AnimatePresence>

            <div className="relative flex flex-wrap items-center justify-end gap-x-4 gap-y-3">
              <p className="min-w-[200px] flex-1 text-[12px] leading-snug text-balance text-snow-400">{t("update.laterNote")}</p>
              <div className="flex gap-2.5">
                <Button variant="secondary" onClick={later} disabled={applying}>
                  {t("update.later")}
                </Button>
                <Button variant="primary" icon={RotateCw} loading={applying} disabled={blocker !== null} autoFocus onClick={() => void restart()}>
                  {t("update.restart")}
                </Button>
              </div>
            </div>
          </motion.div>
        </motion.div>
      )}
    </AnimatePresence>
  );
}

function BlockerIcon({ blocker }: { blocker: UpdateBlocker }) {
  const Icon = BLOCKER_ICONS[blocker];
  return <Icon className={clsx("size-4 shrink-0 text-gold-300", blocker === "run" && "animate-spin")} strokeWidth={2} />;
}

/** Release notes: "- " lines become a list, the rest stay paragraphs. */
function Notes({ text }: { text: string }) {
  const lines = text
    .split(/\r?\n/)
    .map((l) => l.trim())
    .filter(Boolean)
    .map((l) => l.replace(/^#+\s*/, ""));
  return (
    <ul className="selectable flex max-h-[200px] flex-col gap-2 overflow-y-auto rounded-2xl border border-white/[0.07] bg-ink-950/50 px-4 py-3.5 text-[13px] leading-relaxed text-snow-200">
      {lines.map((line, i) => {
        const bullet = /^[-*•]\s+/.test(line);
        return (
          <motion.li
            key={i}
            initial={{ opacity: 0, x: -6 }}
            animate={{ opacity: 1, x: 0 }}
            transition={{ delay: 0.15 + i * 0.05, duration: 0.4, ease: EASE_OUT_EXPO }}
            className={clsx("flex gap-2.5", !bullet && "font-medium text-snow-100")}
          >
            {bullet && <span className="mt-[9px] size-1 shrink-0 rounded-full bg-aurora-teal" />}
            <span>{line.replace(/^[-*•]\s+/, "")}</span>
          </motion.li>
        );
      })}
    </ul>
  );
}

/* ───────────── Settings card ───────────── */

export function UpdatesCard() {
  const t = useT();
  const update = useStore((s) => s.update);
  const language = useStore((s) => s.language);
  const checkForUpdate = useStore((s) => s.checkForUpdate);
  const setUpdateDialog = useStore((s) => s.setUpdateDialog);
  if (!update) return null;
  const { phase } = update;
  const off = phase === "dev" || phase === "notConfigured";
  const checking = phase === "checking" || phase === "idle";

  return (
    <Card variants={stageItem} className="flex flex-col gap-4 p-5" data-review="updates">
      <div className="flex items-center gap-4">
        <StatusIcon update={update} />
        <div className="min-w-0 flex-1">
          <div className="flex flex-wrap items-center gap-x-2.5 gap-y-1">
            <span className="text-[14px] font-medium text-snow-50">{t("update.sectionTitle")}</span>
            <span className="rounded-md bg-ink-950/60 px-2 py-0.5 font-mono text-[11px] text-snow-300">{t("update.current", { version: update.current })}</span>
          </div>
          <AnimatePresence mode="wait" initial={false}>
            <motion.p
              key={`${phase}-${phase === "downloading" ? "" : update.checkedAt}`}
              initial={{ opacity: 0, y: 4 }}
              animate={{ opacity: 1, y: 0 }}
              exit={{ opacity: 0, y: -4 }}
              transition={{ duration: 0.22 }}
              className={clsx("mt-0.5 text-[12.5px]", phase === "ready" ? "text-teal-100" : phase === "failed" ? "text-ember-300" : "text-snow-400")}
            >
              {statusLine(update, t, language)}
            </motion.p>
          </AnimatePresence>
        </div>
        <div className="flex shrink-0 items-center gap-2">
          {phase === "ready" ? (
            <Button size="sm" variant="primary" icon={RotateCw} onClick={() => setUpdateDialog(true)}>
              {t("update.install")}
            </Button>
          ) : (
            !off &&
            phase !== "downloading" && (
              <Button size="sm" variant="secondary" icon={RefreshCw} loading={checking} onClick={() => void checkForUpdate()}>
                {t("update.check")}
              </Button>
            )
          )}
        </div>
      </div>
      {phase === "downloading" && <ProgressBar fraction={fraction(update)} active tone="teal" size="sm" />}
      {phase === "failed" && update.error && (
        <p className="selectable rounded-xl bg-ink-950/60 px-3 py-2 font-mono text-[11.5px] leading-relaxed break-words text-snow-300">{update.error}</p>
      )}
      {!off && phase !== "failed" && <p className="text-[12px] text-snow-400">{t("update.auto")}</p>}
    </Card>
  );
}

function statusLine(u: UpdateStatus, t: ReturnType<typeof useT>, language: Language): string {
  switch (u.phase) {
    case "dev":
      return t("update.dev");
    case "notConfigured":
      return t("update.notConfigured");
    case "idle":
    case "checking":
      return t("update.checking");
    case "downloading":
      return t("update.downloading", { version: u.version ?? "", percent: percent(u) });
    case "ready":
      return t("update.ready", { version: u.version ?? "" });
    case "failed":
      return t("update.failed");
    case "upToDate": {
      if (!u.checkedAt) return t("update.upToDate");
      const time = new Date(u.checkedAt).toLocaleTimeString(language, { hour: "2-digit", minute: "2-digit" });
      return `${t("update.upToDate")} · ${t("update.checkedAt", { time })}`;
    }
  }
}

function StatusIcon({ update }: { update: UpdateStatus }) {
  const { phase } = update;
  const Icon: LucideIcon =
    phase === "upToDate" ? CircleCheck
      : phase === "ready" || phase === "downloading" ? ArrowDownToLine
        : phase === "failed" ? TriangleAlert
          : phase === "dev" || phase === "notConfigured" ? PowerOff
            : RefreshCw;
  return (
    <span
      className={clsx(
        "relative grid size-9 shrink-0 place-items-center rounded-xl border transition-colors duration-500",
        phase === "upToDate" && "border-moss-400/25 bg-moss-400/10 text-moss-300",
        (phase === "ready" || phase === "downloading") && "border-aurora-teal/30 bg-aurora-teal/10 text-teal-100",
        phase === "failed" && "border-ember-400/25 bg-ember-500/10 text-ember-300",
        (phase === "dev" || phase === "notConfigured" || phase === "checking" || phase === "idle") && "border-white/10 bg-white/[0.03] text-snow-300",
      )}
    >
      <AnimatePresence mode="popLayout" initial={false}>
        <motion.span
          key={Icon.displayName ?? phase}
          initial={{ scale: 0.4, opacity: 0, rotate: -30 }}
          animate={{ scale: 1, opacity: 1, rotate: 0 }}
          exit={{ scale: 0.4, opacity: 0 }}
          transition={spring}
        >
          <Icon className={clsx("size-4", (phase === "checking" || phase === "idle") && "animate-spin")} strokeWidth={1.9} />
        </motion.span>
      </AnimatePresence>
    </span>
  );
}
