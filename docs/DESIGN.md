# Design system

Mood: a clear Nordic night above the Throat of the World — deep ink sky, aurora, snow, and the warm gold of
Sovngarde's hall. Glass panels float over a living backdrop; motion is calm in the background and crisp in
the foreground.

## Tokens (`src/styles.css`, Tailwind v4 `@theme`)

| Group | Tokens | Use |
|-------|--------|-----|
| Ink | `ink-950 … ink-500` | Backgrounds, panels. |
| Snow | `snow-50 … snow-500` | Text, from headings (50) to hints (500). |
| Frost | `frost-100 … frost-600` | Information, links, "in progress", secondary accents. |
| Gold | `gold-100 … gold-700` | Primary actions, completion, brand. Use sparingly. |
| Aurora | `aurora-teal`, `aurora-green`, `aurora-violet`, `aurora-rose` | Running states, backdrop, AI. |
| Ember | `ember-200 … ember-500` | Errors, destructive actions, adult-content switch. |
| Moss / Amber | `moss-300/400`, `amber-*` | Success and warnings in logs. |

Type: **Cinzel Variable** for display (titles, wordmark), **Inter Variable** for UI, **JetBrains Mono
Variable** for paths, logs and code. Utilities: `glass`, `glass-strong`, `glass-subtle`, `gold-ring`,
`text-gilded`, `text-frosted`, `shimmer-bar`, `skeleton`.

## Components (`src/components/ui.tsx`)

`Button` (primary / frost / secondary / ghost / danger; sm–xl; icon, loading), `Card` / `StageBlock`,
`Badge` (tones), `Switch`, `Segmented` (shared-layout pill), `Field` + `inputClass`, `SectionLabel`,
`AnimatedNumber`, `CopyButton`, `Point`, `Stat`. Larger pieces: `Background`, `TitleBar`,
`StepLog` / `LogTicker`, `ProgressBar` / `ProgressRing`, `SteamQr`, `Emblem`, `Toasts`.

## Live feedback

No side panels. A run reports inside the journey, stage by stage (each stage maps to at most one core step):

- **Rail item:** the running stage shows its current action, its percent and a thin bar of its own; stages
  waiting in the same run say "Queued".
- **Stage page:** `StageLive` (`src/views/stages/StageShell.tsx`) is the stage's live card: action, percent,
  progress bar and a short ticker of the latest log lines, with that step's full log behind a toggle (open by
  default when the step failed).
- **Following the run:** the journey follows the running stage until the user picks another one; the rail's
  "Follow live" button (or the title-bar pill) resumes it.

## Motion (`src/lib/motion.ts`)

- One easing family: `EASE_OUT_EXPO` for entrances, springs (`spring`, `softSpring`, `bouncy`) for UI.
- Pages: `stagePage` slides in the direction of travel with a short blur; children stagger with `stageItem`.
- Shared-layout highlights (`layoutId`): nav pill, rail selection, segmented controls, preset ring.
- Ambient: aurora drift, star twinkle, snow and meteors on a canvas (paused when the window is hidden).
- Feedback: progress sheen, live dots, QR modules appearing from the center, a drawn check when signed in.
- `MotionConfig reducedMotion="user"` plus CSS overrides: with reduced motion, ambient animation stops and
  transitions become fades.

## Copy

Short, warm, concrete. Say what will happen and what will never happen ("your Steam install stays untouched").
Every string exists in en-US and pt-BR (`src/lib/i18n.ts`).
