export function formatBytes(bytes: number | null | undefined): string {
  if (bytes == null || !Number.isFinite(bytes)) return "—";
  const units = ["B", "KB", "MB", "GB", "TB"];
  let value = bytes;
  let unit = 0;
  while (value >= 1024 && unit < units.length - 1) {
    value /= 1024;
    unit++;
  }
  return `${value.toFixed(value >= 100 || unit === 0 ? 0 : 1)} ${units[unit]}`;
}

/** Log timestamps: the core already sends local "HH:MM:SS"; ISO strings are converted. */
export function formatClock(iso: string): string {
  if (/^\d{1,2}:\d{2}(:\d{2})?$/.test(iso)) return iso;
  const d = new Date(iso);
  if (Number.isNaN(d.getTime())) return "";
  return d.toLocaleTimeString([], { hour: "2-digit", minute: "2-digit", second: "2-digit", hour12: false });
}

/** Keeps the start (drive) and the end (leaf folders) of a long Windows path. */
export function shortPath(path: string | null | undefined, max = 46): string {
  if (!path) return "—";
  if (path.length <= max) return path;
  const parts = path.split(/[\\/]/);
  const head = parts[0] ?? "";
  let tail = parts[parts.length - 1] ?? "";
  for (let i = parts.length - 2; i > 0; i--) {
    const next = `${parts[i]}\\${tail}`;
    if (head.length + next.length + 4 > max) break;
    tail = next;
  }
  return `${head}\\…\\${tail}`;
}

export function percent(fraction: number | null | undefined): string {
  if (fraction == null) return "";
  return `${Math.round(Math.min(1, Math.max(0, fraction)) * 100)}%`;
}

export async function copyText(text: string): Promise<boolean> {
  try {
    await navigator.clipboard.writeText(text);
    return true;
  } catch {
    return false;
  }
}
