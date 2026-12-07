import { mkdir, readFile, writeFile } from "node:fs/promises";
import { join, resolve } from "node:path";
import { availableParallelism } from "node:os";
import { parseArgs } from "node:util";
import { chromium } from "playwright";
import { preview } from "vite";

const argv = process.argv.slice(2);
const { values: options } = parseArgs({ args: argv[0] === "--" ? argv.slice(1) : argv, options: {
  channel: { type: "string" },
  only: { type: "string", multiple: true },
  out: { type: "string" },
  // The setup window (setup.html, crates/setup) instead of the app: its states at 760 × 600.
  setup: { type: "boolean" },
} });
// The setup's states, from its simulator's query parameters (src/setup/bridge.ts).
const SETUP_STATES = [
  { id: "setup-new", query: "mode=install&state=new", goal: "Install Sovngarde for the first time: where, and whether to add a desktop shortcut." },
  { id: "setup-update", query: "mode=install&state=update", goal: "Update an older install, knowing the game and settings stay." },
  { id: "setup-same", query: "mode=install&state=same", goal: "Open Sovngarde, or reinstall the version already installed." },
  { id: "setup-newer", query: "mode=install&state=newer", goal: "Understand that a newer version is installed before going back." },
  { id: "setup-app-open", query: "mode=install&state=update&running=1&screen=start", goal: "Close Sovngarde so the update can go on." },
  { id: "setup-progress", query: "mode=install&state=new&screen=progress", goal: "Follow the install." },
  { id: "setup-done", query: "mode=install&state=new&screen=done", goal: "Open Sovngarde after installing, and know where to find it." },
  { id: "setup-auto-done", query: "mode=install&state=update&auto=1&screen=done", goal: "See the update finish and Sovngarde open again." },
  { id: "setup-error", query: "mode=install&state=new&screen=error", goal: "Recover from a failed install, or report it." },
  { id: "setup-uninstall", query: "mode=uninstall", goal: "Decide whether to uninstall, knowing the game stays, and whether to keep the settings." },
  { id: "setup-uninstall-progress", query: "mode=uninstall&screen=progress", goal: "Follow the uninstall." },
  { id: "setup-removed", query: "mode=uninstall&screen=removed", goal: "Confirm Sovngarde is gone and where the game still is." },
];
const allScenarios = options.setup
  ? SETUP_STATES
  : JSON.parse(await readFile(new URL("../src/lib/review-scenarios.json", import.meta.url), "utf8"));
const selected = new Set(options.only);
const scenarios = selected.size ? allScenarios.filter(({ id }) => selected.has(id)) : allScenarios;
if (selected.size && scenarios.length !== selected.size) throw new Error("Unknown scenario passed to --only.");
const sizes = options.setup ? [[760, 600]] : [[1280, 800], [1600, 900], [1920, 1080]];
const languages = ["pt-BR", "en-US"];
const date = new Intl.DateTimeFormat("sv-SE").format(new Date());
const output = resolve(options.out ?? join("review", date));
await mkdir(output, { recursive: true });

const filename = (id, lang, width, height) => `${id}-${lang}-${width}x${height}.png`;
const tasks = scenarios.flatMap(({ id, stage, view, scroll, open, query }) => languages.flatMap((lang) =>
  sizes.map(([width, height]) => ({ id, stage, view, scroll, open, query, lang, width, height })),
));
const server = await preview({
  ...(options.setup && { configFile: "vite.setup.config.ts" }),
  preview: { host: "127.0.0.1", port: 0, strictPort: true },
});
let browser;
try {
  const port = server.httpServer.address().port;
  browser = await chromium.launch({ channel: options.channel, headless: true });
  const origin = `http://127.0.0.1:${port}/`;
  const workers = Math.min(8, availableParallelism(), tasks.length);
  const errors = [];
  await Promise.all(Array.from({ length: workers }, async () => {
    for (let task = tasks.shift(); task; task = tasks.shift()) {
      const { id, stage, view, scroll, open, query, lang, width, height } = task;
      const name = filename(id, lang, width, height);
      const context = await browser.newContext({ viewport: { width, height }, locale: lang, reducedMotion: "reduce" });
      try {
        await context.addInitScript(() => {
          let seed = 187_435;
          Math.random = () => ((seed = (Math.imul(1_664_525, seed) + 1_013_904_223) >>> 0) / 2 ** 32);
        });
        const page = await context.newPage();
        const pageErrors = [];
        page.on("pageerror", (error) => pageErrors.push(error.message));
        if (query) {
          await page.goto(`${origin}setup.html?${query}&lang=${lang}`, { timeout: 20_000 });
          await page.getByRole("heading", { level: 1 }).first().waitFor({ timeout: 10_000 });
        } else {
          await page.goto(`${origin}?scenario=${id}&lang=${lang}`, { timeout: 20_000 });
          // A scenario opens on a journey stage, or on another view (`view`).
          const stageView = page.locator(view ? `[data-view="${view}"]` : `[data-journey-stage="${stage}"]`);
          await stageView.getByRole("heading", { level: 1 }).waitFor({ timeout: 10_000 });
        }
        await page.evaluate(() => document.fonts.ready);
        // Framer Motion still animates opacity in reduced-motion mode. Let the entrance settle.
        await page.waitForTimeout(1_450);
        // A scenario about a folded block (`open`, a CSS selector of a <details>) unfolds it first.
        if (open) {
          await page.locator(open).first().evaluate((el) => { el.open = true; });
          await page.waitForTimeout(200);
        }
        // A scenario about a block lower on the page (`scroll`, a CSS selector) scrolls it to the top.
        if (scroll) {
          await page.locator(scroll).first().evaluate((el) => el.scrollIntoView({ block: "start" }));
          await page.waitForTimeout(400);
        }
        if (pageErrors.length) throw new Error(pageErrors.join(", "));
        await page.screenshot({ path: join(output, name), animations: "disabled" });
      } catch (error) {
        errors.push(`${name}: ${error.message}`);
      } finally {
        await context.close();
      }
    }
  }));
  if (errors.length) throw new Error(errors.join("\n"));
} finally {
  await browser?.close();
  await server.close();
}

const escape = (value) => value.replace(/[&<>"]/g, (c) => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;" }[c]));
const sheets = scenarios.map(({ id, goal }) => `<section id="${id}"><h2>${id}</h2><p>${escape(goal)}</p>
${languages.map((lang) => `<div class="row">${sizes.map(([width, height]) => {
  const file = filename(id, lang, width, height);
  const title = `${lang} · ${width} × ${height}`;
  return `<figure><a href="${file}"><img src="${file}" width="${width}" height="${height}" loading="lazy" alt="${id} · ${title}"></a><figcaption>${title}</figcaption></figure>`;
}).join("")}</div>`).join("")}</section>`).join("\n");
await writeFile(join(output, "index.html"), `<!doctype html>
<html lang="en"><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1">
<title>Sovngarde UI review</title><style>
html{color-scheme:dark}body{font-family:system-ui,sans-serif;max-width:1600px;margin:auto;padding:24px}
nav{display:flex;flex-wrap:wrap;gap:8px 16px}a{color:#9bd7ff}section{margin:36px 0}
.row{display:grid;grid-template-columns:repeat(${sizes.length},minmax(0,1fr));gap:12px;margin:12px 0;max-width:${sizes.length === 1 ? "800px" : "none"}}
figure{margin:0}img{width:100%;height:auto;border:1px solid #555}figcaption{margin-top:4px}
@media(max-width:700px){.row{grid-template-columns:1fr}}
</style><h1>Sovngarde UI review</h1><p>${date} · ${scenarios.length} scenarios</p>
<nav>${scenarios.map(({ id }) => `<a href="#${id}">${id}</a>`).join("")}</nav>${sheets}</html>`, "utf8");
console.log(`Captured ${scenarios.length * languages.length * sizes.length} screenshots in ${output}`);
