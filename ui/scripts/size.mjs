// Enforces the bundle budget after `vite build`; the build fails if either grows past it.
// The ceilings started as the sizes of the dashboard this one replaced (2026-10-02: JS
// 42,642 B, CSS 6,853 B). JS was raised on 2026-10-03 to 47,200 B for the owner-requested
// beginner onboarding (first-run checklist, Use with tools page, limits on the overview,
// sign-in help), and again the same day to 49,500 B for the owner-requested Claude usage
// parser (plain names, money, the newer limits list) and plan limits on the overview, and on
// 2026-11-03 to 52,000 B for 0.4.2's owner-approved Accounts page, Connect result and
// sign-in recovery, and on 2026-11-05 to 53,500 B once the Connect result was built (the
// 52,000 B line was set before it existed; the Accounts search box was already cut), and on
// 2026-11-18 to 53,800 B for the owner-approved quick start fix: the Add group form takes a
// model and alias, and the Claude Code and Codex CLI setup names the model, copies the Codex
// config and its key separately, and waits for a model before it copies.
// Raised on 2026-12-09 to 64,000 B for full OmniRoute settings (health-first, Laya, guards,
// target weights), combo target autocomplete, Test combo playground, and health table filters,
// to 66,500 B for Overview model statistics, API-key provider traffic and cpa-smart-router
// support, and to 88,000 B for the OmniRoute parity pass: Playground (Chat/Compare/Protocol),
// Cmd+K palette, 35 provider presets with advanced group fields, route simulator, usage
// breakdown + cost estimator, logs/payload editors, and structured Settings forms.
import { readdirSync, readFileSync, copyFileSync } from "node:fs";
import { gzipSync } from "node:zlib";

const BUDGET = { js: 88_000, css: 7_000 };

copyFileSync("dist/index.html", "dist/management.html");
const html = readFileSync("dist/index.html", "utf8");
const assets = readdirSync("dist/assets");
const gz = (text) => gzipSync(text).length;
const inline = [...html.matchAll(/<script>([\s\S]*?)<\/script>/g)].map((m) => m[1]).join("\n");
const size = (ext) =>
  assets.filter((f) => f.endsWith(ext)).reduce((n, f) => n + gz(readFileSync(`dist/assets/${f}`)), 0);
const total = { js: size(".js") + (inline ? gz(inline) : 0), css: size(".css") };

let failed = false;
for (const kind of ["js", "css"]) {
  const over = total[kind] > BUDGET[kind];
  failed ||= over;
  console.log(
    `${kind.toUpperCase().padEnd(3)} ${String(total[kind]).padStart(6)} B gzip  budget ${BUDGET[kind]} B  ${over ? "OVER" : `${BUDGET[kind] - total[kind]} B spare`}`,
  );
}
console.log(`HTML ${gz(html)} B gzip (icon sprite and theme script)`);
const panel = readFileSync("dist-panel/management.html");
console.log(`Panel ${gz(panel)} B gzip, ${panel.length} B raw (dist-panel/management.html, font inlined)`);
if (failed) {
  console.error("Bundle budget exceeded.");
  process.exitCode = 1;
}
