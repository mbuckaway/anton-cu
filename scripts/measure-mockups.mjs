#!/usr/bin/env node
// Measure the Anton-CU mockup surfaces so the SwiftUI shell can freeze real geometry.
//
// The mockups are the design source (mockups/README.md). Their panel is auto-height inside a
// fixed 1280x800 canvas, so a per-route height cannot be read from CSS alone. This script serves
// the built mockups, drives the existing `playwright-cli` install (the same one
// scripts/capture-mockups.sh uses), and records the rendered rect plus the scroll/client heights.
//
// Usage:
//   (cd mockups && npm run build)
//   node scripts/measure-mockups.mjs            # write docs/ui/ui-measurements.json
//   node scripts/measure-mockups.mjs --check    # compare, exit 1 on drift
//
// No new npm dependency: playwright-cli is the capture harness's existing tool.

import { execFileSync, spawn } from "node:child_process";
import { existsSync, mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const ROOT = join(dirname(fileURLToPath(import.meta.url)), "..");
const MOCKUPS = join(ROOT, "mockups");
const OUT = join(ROOT, "docs/ui/ui-measurements.json");
const PORT = Number(process.env.MOCKUPS_MEASURE_PORT ?? 8767);
const BASE = `http://127.0.0.1:${PORT}`;
const SESSION = "anton-cu-measure";
const VIEWPORT = { width: 1280, height: 800 };
const THEMES = ["light", "dark"];

// The selector is the outermost surface a route renders. 01/02/04/05/08/09 are panel routes;
// 03 is two floating cards (card + System Settings guide); 06 is the HUD; 07 is the preview stack.
const ROUTES = [
  { slug: "01-panel-dashboard", surface: "panel", selector: ".panel" },
  { slug: "02-computer-apps", surface: "panel", selector: ".panel" },
  { slug: "03-permissions-onboarding", surface: "floating", selector: ".onboarding-card" },
  { slug: "04-browser-bridge", surface: "panel", selector: ".panel" },
  { slug: "05-agent-connections", surface: "panel", selector: ".panel" },
  { slug: "06-recording-hud", surface: "hud", selector: ".hud" },
  { slug: "07-operation-preview", surface: "preview", selector: ".preview" },
  { slug: "08-settings-updates", surface: "panel", selector: ".panel" },
  { slug: "09-security-local-only", surface: "panel", selector: ".panel" },
];

const check = process.argv.includes("--check");

function run(args, options = {}) {
  return execFileSync("playwright-cli", [`-s=${SESSION}`, ...args], {
    encoding: "utf8",
    stdio: ["ignore", "pipe", "pipe"],
    ...options,
  });
}

function sleep(ms) {
  return new Promise((resolve) => setTimeout(resolve, ms));
}

async function waitForServer(timeoutMs = 15000) {
  const start = Date.now();
  while (Date.now() - start < timeoutMs) {
    try {
      const res = await fetch(`${BASE}/`, { signal: AbortSignal.timeout(1000) });
      if (res.ok) return true;
    } catch {
      // not up yet
    }
    await sleep(250);
  }
  return false;
}

async function ensureServer() {
  if (await waitForServer(1500)) return null;
  const child = spawn(
    join(MOCKUPS, "node_modules/.bin/vite"),
    ["preview", "--host", "127.0.0.1", "--port", String(PORT), "--strictPort"],
    { cwd: MOCKUPS, stdio: "ignore", detached: true },
  );
  child.unref();
  if (!(await waitForServer())) {
    throw new Error(`preview server did not start on ${BASE}`);
  }
  return child;
}

function evalOnPage(expression) {
  const out = run(["eval", expression]);
  const lines = out.split("\n");
  const start = lines.findIndex((line) => line.trim() === "### Result");
  if (start === -1) throw new Error(`no result block from eval: ${out}`);
  const body = [];
  for (const line of lines.slice(start + 1)) {
    if (line.startsWith("### ")) break;
    body.push(line);
  }
  const text = body.join("\n").trim();
  if (!text) throw new Error(`empty result block from eval: ${out}`);
  const value = JSON.parse(text);
  // A string result arrives quoted twice (once as the eval value, once as the printed JSON).
  return typeof value === "string" ? JSON.parse(value) : value;
}

function measureExpression(selector) {
  // Returns every match (03 renders two cards, 07 two previews). Wait for fonts so text metrics
  // are settled before reading the boxes.
  return `async () => {
    await document.fonts.ready;
    await new Promise((r) => requestAnimationFrame(() => requestAnimationFrame(r)));
    const nodes = Array.from(document.querySelectorAll(${JSON.stringify(selector)}));
    return nodes.map((node, index) => {
      const rect = node.getBoundingClientRect();
      const body = node.querySelector(".panel__body");
      const target = body ?? node;
      return {
        index,
        rect: { x: Math.round(rect.x), y: Math.round(rect.y), width: Math.round(rect.width), height: Math.round(rect.height) },
        scrollHeight: target.scrollHeight,
        clientHeight: target.clientHeight,
        scrollWidth: target.scrollWidth,
        clientWidth: target.clientWidth,
      };
    });
  }`;
}

async function main() {
  if (!existsSync(join(MOCKUPS, "dist/index.html"))) {
    throw new Error("mockups/dist missing. Run: (cd mockups && npm run build)");
  }
  const server = await ensureServer();
  const result = {
    schema: 1,
    generated_by: "scripts/measure-mockups.mjs",
    viewport: VIEWPORT,
    canvas: "1280x800 fixed mockup canvas; panel max-height 736px (styles.css:130-148)",
    routes: [],
  };

  try {
    run(["open", `${BASE}/#/${ROUTES[0].slug}?theme=light`]);
    run(["resize", String(VIEWPORT.width), String(VIEWPORT.height)]);

    for (const route of ROUTES) {
      for (const theme of THEMES) {
        run(["goto", `${BASE}/#/${route.slug}?theme=${theme}`]);
        run(["reload"]);
        const measured = evalOnPage(measureExpression(route.selector));
        if (measured.length === 0) {
          throw new Error(`${route.slug}/${theme}: selector ${route.selector} matched nothing`);
        }
        for (const m of measured) {
          result.routes.push({
            route: route.slug,
            surface: route.surface,
            selector: route.selector,
            theme,
            ...m,
            fits: m.scrollHeight <= m.clientHeight + 1 && m.scrollWidth <= m.clientWidth + 1,
          });
        }
      }
    }
  } finally {
    try {
      run(["close"]);
    } catch {
      // session may already be gone
    }
    if (server?.pid) {
      try {
        process.kill(-server.pid, "SIGTERM");
      } catch {
        // already gone
      }
    }
  }

  mkdirSync(dirname(OUT), { recursive: true });
  const serialized = `${JSON.stringify(result, null, 2)}\n`;

  if (check) {
    if (!existsSync(OUT)) {
      console.error(`measure-mockups: FAIL: ${OUT} does not exist`);
      process.exit(1);
    }
    const current = readFileSync(OUT, "utf8");
    if (current !== serialized) {
      console.error("measure-mockups: FAIL: measurement drift (re-run without --check)");
      process.exit(1);
    }
    console.log(`measure-mockups: OK (${result.routes.length} route/theme measurements match)`);
    return;
  }

  writeFileSync(OUT, serialized);
  const fits = result.routes.filter((r) => r.fits).length;
  console.log(
    `measure-mockups: wrote ${OUT} (${result.routes.length} measurements, ${fits} fit, ${result.routes.length - fits} at clamp/scroll)`,
  );
}

main().catch((error) => {
  console.error(`measure-mockups: ${error.message}`);
  process.exit(1);
});
