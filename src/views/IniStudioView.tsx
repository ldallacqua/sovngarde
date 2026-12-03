import clsx from "clsx";
import { ArrowRight, FileCode2, SlidersHorizontal } from "lucide-react";
import { AnimatePresence, motion } from "motion/react";
import { useEffect, useMemo, useState } from "react";
import { Badge, Card, LinkButton, SectionLabel, Segmented, Switch } from "@/components/ui";
import { useT, tweakText } from "@/lib/i18n";
import { EASE_OUT_EXPO } from "@/lib/motion";
import { useStore } from "@/lib/store";
import { PROFILE_INIS, type ProfileIni, type TweakState } from "@/lib/types";
import { EmptyState, ViewHeader, ViewShell } from "./ViewShell";

export function IniStudioView() {
  const t = useT();
  const status = useStore((s) => s.status);
  const setView = useStore((s) => s.setView);
  const [tab, setTab] = useState<"tweaks" | "files">("tweaks");
  const ready = status?.profileReady === true;

  return (
    <ViewShell>
      <ViewHeader
        icon={SlidersHorizontal}
        title={t("studio.title")}
        lead={
          <>
            {t("studio.lead")}{" "}
            <LinkButton trailingIcon={ArrowRight} onClick={() => setView("game")}>
              {t("studio.gameLink")}
            </LinkButton>
          </>
        }
      >
        <Segmented
          value={tab}
          onChange={setTab}
          options={[
            { value: "tweaks", label: t("studio.tweaks"), icon: SlidersHorizontal },
            { value: "files", label: t("studio.files"), icon: FileCode2 },
          ]}
        />
      </ViewHeader>
      {!ready ? (
        <EmptyState icon={FileCode2} text={t("studio.unavailable")} />
      ) : (
        <AnimatePresence mode="wait">
          <motion.div
            key={tab}
            initial={{ opacity: 0, y: 12 }}
            animate={{ opacity: 1, y: 0 }}
            exit={{ opacity: 0, y: -8 }}
            transition={{ duration: 0.4, ease: EASE_OUT_EXPO }}
          >
            {tab === "tweaks" ? <TweakList /> : <RawFiles />}
          </motion.div>
        </AnimatePresence>
      )}
    </ViewShell>
  );
}

function TweakList() {
  const t = useT();
  const backend = useStore((s) => s.backend);
  const language = useStore((s) => s.language);
  const toast = useStore((s) => s.toast);
  const [tweaks, setTweaks] = useState<TweakState[]>([]);

  useEffect(() => {
    backend?.listTweaks().then(setTweaks).catch((e) => toast("error", String(e)));
  }, [backend, toast]);

  const groups = useMemo(() => {
    const map = new Map<string, TweakState[]>();
    for (const tw of tweaks) map.set(tw.category, [...(map.get(tw.category) ?? []), tw]);
    return [...map.entries()];
  }, [tweaks]);

  const toggle = async (id: string, enable: boolean) => {
    if (!backend) return;
    setTweaks((list) => list.map((x) => (x.id === id ? { ...x, enabled: enable } : x)));
    try {
      setTweaks(await backend.setTweaks(enable ? [id] : [], enable ? [] : [id]));
    } catch (e) {
      toast("error", e instanceof Error ? e.message : String(e));
    }
  };

  let n = 0;
  return (
    <div className="flex flex-col gap-8">
      {groups.map(([category, list]) => (
        <section key={category} className="flex flex-col gap-3">
          <SectionLabel>{t(`studio.categories.${category}`)}</SectionLabel>
          <div className="grid grid-cols-2 gap-3">
            {list.map((tw) => {
              const text = tweakText(language, tw.id, tw);
              const delay = 0.03 * n++;
              return (
                <motion.div
                  key={tw.id}
                  initial={{ opacity: 0, y: 10, scale: 0.98 }}
                  animate={{ opacity: 1, y: 0, scale: 1 }}
                  transition={{ delay, duration: 0.5, ease: EASE_OUT_EXPO }}
                  whileHover={{ y: -2 }}
                  className={clsx(
                    "glass flex items-start gap-4 rounded-2xl p-4 transition-shadow duration-500",
                    tw.enabled && "shadow-[0_0_0_1px_rgb(233_196_106/0.22),0_20px_50px_-30px_rgb(233_196_106/0.5)]",
                  )}
                >
                  <div className="min-w-0 flex-1">
                    <div className="text-[14px] font-semibold text-snow-50">{text.title}</div>
                    <p className="mt-1 text-[12.5px] leading-relaxed text-snow-400">{text.description}</p>
                    <div className="mt-2.5 flex flex-wrap gap-1.5">
                      <Badge tone="muted">{tw.settings.length === 1 ? t("studio.changesOne") : t("studio.changes", { n: tw.settings.length })}</Badge>
                      {[...new Set(tw.settings.map((s) => s.file))].map((f) => (
                        <Badge key={f} tone="frost">
                          {f}
                        </Badge>
                      ))}
                    </div>
                  </div>
                  <Switch checked={tw.enabled} onChange={(v) => void toggle(tw.id, v)} label={text.title} />
                </motion.div>
              );
            })}
          </div>
        </section>
      ))}
    </div>
  );
}

function RawFiles() {
  const backend = useStore((s) => s.backend);
  const [file, setFile] = useState<ProfileIni>("SkyrimPrefs.ini");
  const [text, setText] = useState<string | null>(null);

  useEffect(() => {
    setText(null);
    backend
      ?.readIni(file)
      .then(setText)
      .catch((e) => setText(`; ${String(e)}`));
  }, [backend, file]);

  return (
    <div className="flex flex-col gap-4">
      <Segmented value={file} onChange={setFile} options={PROFILE_INIS.map((f) => ({ value: f, label: f }))} />
      <Card
        initial={{ opacity: 0, y: 12 }}
        animate={{ opacity: 1, y: 0 }}
        transition={{ duration: 0.5, ease: EASE_OUT_EXPO }}
        className="overflow-hidden p-0"
      >
        <div className="flex items-center gap-2 border-b border-white/[0.06] px-4 py-2.5">
          <span className="size-2.5 rounded-full bg-ember-400/70" />
          <span className="size-2.5 rounded-full bg-amber-400/70" />
          <span className="size-2.5 rounded-full bg-moss-400/70" />
          <span className="ml-3 font-mono text-[11.5px] text-snow-400">profiles/Default/{file}</span>
        </div>
        <pre className="selectable max-h-[56vh] overflow-auto p-5 font-mono text-[12px] leading-[1.7]">
          {text === null ? (
            <div className="flex flex-col gap-2">
              {[60, 45, 80, 35, 70, 50].map((w, i) => (
                <div key={i} className="skeleton h-3 rounded" style={{ width: `${w}%` }} />
              ))}
            </div>
          ) : (
            <IniHighlight text={text} />
          )}
        </pre>
      </Card>
    </div>
  );
}

function IniHighlight({ text }: { text: string }) {
  return (
    <>
      {text.split(/\r?\n/).map((line, i) => {
        const trimmed = line.trim();
        let node: React.ReactNode;
        if (trimmed.startsWith(";") || trimmed.startsWith("#")) node = <span className="text-snow-500 italic">{line}</span>;
        else if (/^\[.*\]$/.test(trimmed)) node = <span className="font-semibold text-gold-300">{line}</span>;
        else if (line.includes("=")) {
          const at = line.indexOf("=");
          node = (
            <>
              <span className="text-frost-300">{line.slice(0, at)}</span>
              <span className="text-snow-500">=</span>
              <span className="text-snow-100">{line.slice(at + 1)}</span>
            </>
          );
        } else node = <span className="text-snow-300">{line}</span>;
        return (
          <div key={i} className="flex">
            <span className="mr-5 inline-block w-8 shrink-0 text-right text-snow-500/60 select-none">{i + 1}</span>
            <span className="whitespace-pre">{node}</span>
          </div>
        );
      })}
    </>
  );
}
