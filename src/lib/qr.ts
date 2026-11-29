// Turns DepotDownloader's console QR code (block glyphs) into a clean module
// grid, so the UI can draw a crisp, standard dark-on-light QR code.
//
// Two console styles exist: "██"/"  " per module (one row per module row), and
// half blocks "▀▄█ " (one char per module column, two module rows per line).
// Depending on the console theme the glyphs mean dark *or* light modules; the
// quiet zone / finder pattern tells us which.

export interface QrGrid {
  size: number;
  /** modules[y][x] === true means a dark module. */
  modules: boolean[][];
}

export function parseConsoleQr(rows: string[]): QrGrid | null {
  const lines = rows.filter((r) => r.length > 0);
  if (lines.length < 8) return null;
  const halfBlocks = lines.some((r) => r.includes("▀") || r.includes("▄"));

  let grid: boolean[][];
  if (halfBlocks) {
    const width = Math.max(...lines.map((r) => [...r].length));
    grid = [];
    for (const line of lines) {
      const chars = [...line];
      const top: boolean[] = [];
      const bottom: boolean[] = [];
      for (let x = 0; x < width; x++) {
        const c = chars[x] ?? " ";
        top.push(c === "█" || c === "▀");
        bottom.push(c === "█" || c === "▄");
      }
      grid.push(top, bottom);
    }
  } else {
    const width = Math.ceil(Math.max(...lines.map((r) => [...r].length)) / 2);
    grid = lines.map((line) => {
      const chars = [...line];
      return Array.from({ length: width }, (_, x) => chars[x * 2] === "█");
    });
  }

  // Which meaning do the glyphs have?
  const first = grid[0] ?? [];
  let glyphIsDark: boolean;
  if (first.every(Boolean)) glyphIsDark = false; // quiet zone drawn with glyphs
  else if (!first.some(Boolean)) glyphIsDark = true; // quiet zone drawn with spaces
  else glyphIsDark = first[0] === true; // no quiet zone: the finder corner is dark

  let modules = grid.map((row) => row.map((on) => (glyphIsDark ? on : !on)));

  // Trim the quiet zone (light border) so we control its size.
  const darkRows = modules.map((r) => r.some(Boolean));
  const top = darkRows.indexOf(true);
  const bottom = darkRows.lastIndexOf(true);
  if (top < 0) return null;
  const cols = modules[0]?.length ?? 0;
  let left = cols;
  let right = -1;
  for (const row of modules) {
    const l = row.indexOf(true);
    const r = row.lastIndexOf(true);
    if (l >= 0) left = Math.min(left, l);
    if (r >= 0) right = Math.max(right, r);
  }
  modules = modules.slice(top, bottom + 1).map((r) => r.slice(left, right + 1));
  const size = Math.max(modules.length, modules[0]?.length ?? 0);
  if (size < 17) return null;
  // Pad to a square (half-block output can carry one spare row).
  modules = Array.from({ length: size }, (_, y) => Array.from({ length: size }, (_, x) => modules[y]?.[x] ?? false));
  return { size, modules };
}

/** Horizontal runs of dark modules, for a compact SVG. */
export function darkRuns(grid: QrGrid): { x: number; y: number; w: number }[] {
  const runs: { x: number; y: number; w: number }[] = [];
  grid.modules.forEach((row, y) => {
    let start = -1;
    row.forEach((on, x) => {
      if (on && start < 0) start = x;
      if ((!on || x === row.length - 1) && start >= 0) {
        const end = on ? x + 1 : x;
        runs.push({ x: start, y, w: end - start });
        start = -1;
      }
    });
  });
  return runs;
}
