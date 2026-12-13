#!/usr/bin/env node
// Generate or verify the frozen UI control registry and its human inventory.
//
// Source of truth: mockups/src/screens/control-spec.json (ordered screens + controls + semantics).
// Outputs:
//   docs/ui-control-registry.json   (schema 2; never hand-edit)
//   docs/ui/UI-INVENTORY.md         (generated table; never hand-edit)
//
// Usage:
//   node scripts/gen-ui-registry.mjs --check   # default; exit 1 on drift
//   node scripts/gen-ui-registry.mjs --write   # regenerate both outputs
//   node scripts/gen-ui-registry.mjs --help

import { existsSync, mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { dirname, join, relative } from "node:path";
import { fileURLToPath } from "node:url";

const ROOT = join(dirname(fileURLToPath(import.meta.url)), "..");
const SOURCE_PATH = join(ROOT, "mockups/src/screens/control-spec.json");
const OUTPUT_PATH = join(ROOT, "docs/ui-control-registry.json");
const INVENTORY_PATH = join(ROOT, "docs/ui/UI-INVENTORY.md");
const COPY_DECK_PATH = join(ROOT, "docs/ui/UI-COPY-DECK.md");

const SCHEMA_VERSION = 2;
const MAX_DIFF_LINES = 400;
const TOKEN_PATTERN = /^[a-z0-9-]+$/;
const COPY_KEY_PATTERN = /^[a-z0-9.-]+$/;
const ROLES = new Set([
  "button",
  "switch",
  "link",
  "row",
  "status",
  "dialog",
  "text",
  "progress",
  "group",
  "input",
  "list",
  "segment",
]);
const OWNERS = new Set(["screen", "host"]);
const ORIGINS = new Set(["evidence", "structure", "proposal", "port"]);

function usage() {
  console.log(`Usage: node scripts/gen-ui-registry.mjs [--check|--write]

  --check   (default) verify docs/ui-control-registry.json and docs/ui/UI-INVENTORY.md
            match mockups/src/screens/control-spec.json; exit 1 and print a diff on drift.
  --write   regenerate both outputs from control-spec.json.
  -h, --help
            show this help.

Frozen shape (schema 2):
  { "version": 2,
    "screens": [ { "number", "route", "title", "surface", "origin",
                   "controls": [ { "id", "testid", "a11y", "role", "kind", "owner",
                                   "origin", "default", "states", "visibleWhen",
                                   "enabledWhen", "action", "copyKey" } ] } ],
    "chrome": [ { "id", "owner", "note" } ] }

  id    = <screen>.<testid>, where <screen> is the route without its NN- prefix
  a11y  = anton-cu.<id>        (Swift accessibility identifier)`);
}

function readSpec() {
  if (!existsSync(SOURCE_PATH)) {
    throw new Error(`control spec not found at ${relative(ROOT, SOURCE_PATH)}`);
  }
  let spec;
  try {
    spec = JSON.parse(readFileSync(SOURCE_PATH, "utf8"));
  } catch (error) {
    throw new Error(`control spec is not valid JSON: ${error.message}`);
  }
  return spec;
}

function requireString(value, context, field) {
  if (typeof value !== "string" || value.trim() === "") {
    throw new Error(`${context}: ${field} must be a non-empty string`);
  }
}

function validate(spec) {
  if (spec.schema !== SCHEMA_VERSION) {
    throw new Error(`control spec: schema must be ${SCHEMA_VERSION}, found ${spec.schema}`);
  }
  if (!Array.isArray(spec.screens) || spec.screens.length === 0) {
    throw new Error("control spec: screens must be a non-empty array");
  }
  if (!Array.isArray(spec.chrome)) {
    throw new Error("control spec: chrome must be an array");
  }

  const routes = new Set();
  const ids = new Set();
  const chromeIds = new Set();

  spec.screens.forEach((screen, index) => {
    const context = `screen #${index + 1}`;
    requireString(screen.number, context, "number");
    requireString(screen.slug, context, "slug");
    requireString(screen.title, context, "title");
    requireString(screen.surface, context, "surface");
    if (!ORIGINS.has(screen.origin)) {
      throw new Error(`${context}: origin must be one of ${[...ORIGINS].join(", ")}`);
    }
    if (!/^\d+-/.test(screen.slug)) {
      throw new Error(`${context}: slug "${screen.slug}" must start with \`NN-\``);
    }
    if (!screen.slug.startsWith(`${screen.number}-`)) {
      throw new Error(`${context}: number "${screen.number}" does not prefix slug "${screen.slug}"`);
    }
    if (routes.has(screen.slug)) throw new Error(`${context}: duplicate route "${screen.slug}"`);
    routes.add(screen.slug);

    const token = screen.slug.replace(/^\d+-/, "");
    if (!TOKEN_PATTERN.test(token)) {
      throw new Error(`${context}: screen token "${token}" must match ${TOKEN_PATTERN}`);
    }
    if (!Array.isArray(screen.controls) || screen.controls.length === 0) {
      throw new Error(`${context} (${screen.slug}): controls must be a non-empty array`);
    }

    const seen = new Set();
    screen.controls.forEach((control, controlIndex) => {
      const ctxt = `${context} (${screen.slug}) control #${controlIndex + 1}`;
      requireString(control.testid, ctxt, "testid");
      if (!TOKEN_PATTERN.test(control.testid)) {
        throw new Error(`${ctxt}: testid "${control.testid}" must match ${TOKEN_PATTERN}`);
      }
      if (seen.has(control.testid)) {
        throw new Error(`${ctxt}: duplicate testid "${control.testid}"`);
      }
      seen.add(control.testid);

      if (!ROLES.has(control.role)) {
        throw new Error(`${ctxt}: role must be one of ${[...ROLES].join(", ")}`);
      }
      requireString(control.kind, ctxt, "kind");
      if (!OWNERS.has(control.owner)) {
        throw new Error(`${ctxt}: owner must be one of ${[...OWNERS].join(", ")}`);
      }
      if (!ORIGINS.has(control.origin)) {
        throw new Error(`${ctxt}: origin must be one of ${[...ORIGINS].join(", ")}`);
      }
      if (!Array.isArray(control.states)) {
        throw new Error(`${ctxt}: states must be an array`);
      }
      for (const state of control.states) {
        requireString(state, ctxt, "states[]");
      }
      for (const field of ["visibleWhen", "enabledWhen"]) {
        if (control[field] !== null && typeof control[field] !== "string") {
          throw new Error(`${ctxt}: ${field} must be a string or null`);
        }
      }
      requireString(control.action, ctxt, "action");
      requireString(control.copyKey, ctxt, "copyKey");
      if (!COPY_KEY_PATTERN.test(control.copyKey)) {
        throw new Error(`${ctxt}: copyKey "${control.copyKey}" must match ${COPY_KEY_PATTERN}`);
      }

      const id = `${token}.${control.testid}`;
      if (ids.has(id)) throw new Error(`duplicate control id "${id}"`);
      ids.add(id);
    });
  });

  spec.chrome.forEach((entry, index) => {
    const context = `chrome #${index + 1}`;
    requireString(entry.id, context, "id");
    requireString(entry.note, context, "note");
    if (!OWNERS.has(entry.owner)) {
      throw new Error(`${context}: owner must be one of ${[...OWNERS].join(", ")}`);
    }
    if (!entry.id.startsWith("chrome.")) {
      throw new Error(`${context}: chrome id "${entry.id}" must start with "chrome."`);
    }
    if (chromeIds.has(entry.id)) throw new Error(`${context}: duplicate chrome id "${entry.id}"`);
    chromeIds.add(entry.id);
  });
}

function buildRegistry(spec) {
  return {
    version: SCHEMA_VERSION,
    screens: spec.screens.map((screen) => {
      const token = screen.slug.replace(/^\d+-/, "");
      return {
        number: screen.number,
        route: screen.slug,
        title: screen.title,
        surface: screen.surface,
        origin: screen.origin,
        controls: screen.controls.map((control) => ({
          id: `${token}.${control.testid}`,
          testid: control.testid,
          a11y: `anton-cu.${token}.${control.testid}`,
          role: control.role,
          kind: control.kind,
          owner: control.owner,
          origin: control.origin,
          default: control.default,
          states: control.states,
          visibleWhen: control.visibleWhen,
          enabledWhen: control.enabledWhen,
          action: control.action,
          copyKey: control.copyKey,
        })),
      };
    }),
    chrome: spec.chrome,
  };
}

function serialize(registry) {
  return `${JSON.stringify(registry, null, 2)}\n`;
}

function cell(value) {
  if (value === null || value === undefined || value === "") return "—";
  return String(value).replace(/\|/g, "\\|");
}

function buildInventory(registry) {
  const total = registry.screens.reduce((n, screen) => n + screen.controls.length, 0);
  const lines = [
    "<!-- GENERATED FILE — do not edit. Source: mockups/src/screens/control-spec.json.",
    "     Regenerate with: node scripts/gen-ui-registry.mjs --write -->",
    "",
    "# Anton-CU UI control inventory",
    "",
    "This is the complete, ordered control inventory for the SwiftUI shell. It is generated from",
    "`mockups/src/screens/control-spec.json`; the machine-readable form is",
    "[`../ui-control-registry.json`](../ui-control-registry.json). The narrative contract is",
    "[`UI-CONTRACT.md`](../UI-CONTRACT.md); behaviour, copy, geometry and data binding live in the",
    "sibling documents linked from [`README.md`](README.md).",
    "",
    `${registry.screens.length} screens, **${total} controls**. Roles are VoiceOver roles; owners are`,
    "`screen` (the route renders it) or `host` (the shell or a floating surface owns it).",
    "",
    "| Screen | Route | Surface | Controls |",
    "|---|---|---|---|",
    ...registry.screens.map(
      (screen) =>
        `| ${cell(screen.title)} | \`${screen.route}\` | ${cell(screen.surface)} | ${screen.controls.length} |`,
    ),
    "",
  ];

  for (const screen of registry.screens) {
    lines.push(`## ${screen.number} — ${screen.title}`, "");
    lines.push(
      `Route \`#/${screen.route}\` · surface \`${screen.surface}\` · origin **${screen.origin}** · ${screen.controls.length} controls.`,
      "",
    );
    lines.push(
      "| # | Control | testid | a11y | Role | Kind | Owner | Origin | Default | States | Visible when | Enabled when | Action | Copy key |",
      "|---|---|---|---|---|---|---|---|---|---|---|---|---|---|",
    );
    screen.controls.forEach((control, index) => {
      lines.push(
        `| ${index + 1} | ${cell(control.id)} | \`${control.testid}\` | \`${control.a11y}\` | ${control.role} | ${control.kind} | ${control.owner} | ${control.origin} | ${cell(control.default)} | ${cell(control.states.join(", "))} | ${cell(control.visibleWhen)} | ${cell(control.enabledWhen)} | \`${control.action}\` | \`${control.copyKey}\` |`,
      );
    });
    lines.push("");
  }

  lines.push("## Shared chrome and host-owned surfaces", "");
  lines.push("These are not per-screen controls; they have no screen-scoped id.", "");
  lines.push("| Id | Owner | Note |", "|---|---|---|");
  for (const entry of registry.chrome) {
    lines.push(`| \`${entry.id}\` | ${entry.owner} | ${cell(entry.note)} |`);
  }
  lines.push("");
  return lines.join("\n");
}

function diffOps(a, b) {
  const m = a.length;
  const n = b.length;
  const width = n + 1;
  const dp = new Uint32Array((m + 1) * width);
  for (let i = m - 1; i >= 0; i -= 1) {
    for (let j = n - 1; j >= 0; j -= 1) {
      dp[i * width + j] =
        a[i] === b[j]
          ? dp[(i + 1) * width + j + 1] + 1
          : Math.max(dp[(i + 1) * width + j], dp[i * width + j + 1]);
    }
  }
  const ops = [];
  let i = 0;
  let j = 0;
  while (i < m && j < n) {
    if (a[i] === b[j]) {
      ops.push({ type: " ", text: a[i] });
      i += 1;
      j += 1;
    } else if (dp[(i + 1) * width + j] >= dp[i * width + j + 1]) {
      ops.push({ type: "-", text: a[i] });
      i += 1;
    } else {
      ops.push({ type: "+", text: b[j] });
      j += 1;
    }
  }
  while (i < m) {
    ops.push({ type: "-", text: a[i] });
    i += 1;
  }
  while (j < n) {
    ops.push({ type: "+", text: b[j] });
    j += 1;
  }
  return ops;
}

function formatDiff(expected, actual) {
  const ops = diffOps(expected.split("\n"), actual.split("\n"));
  const keep = new Set();
  ops.forEach((op, index) => {
    if (op.type === " ") return;
    for (let k = index - 3; k <= index + 3; k += 1) {
      if (k >= 0 && k < ops.length) keep.add(k);
    }
  });
  const shown = [];
  let lastKept = -2;
  ops.forEach((op, index) => {
    if (!keep.has(index)) return;
    if (index !== lastKept + 1) shown.push("…");
    shown.push(`${op.type}${op.text}`);
    lastKept = index;
  });
  if (shown.length > MAX_DIFF_LINES) {
    shown.length = MAX_DIFF_LINES;
    shown.push(`… diff truncated at ${MAX_DIFF_LINES} lines …`);
  }
  return shown.join("\n");
}

function countControls(registry) {
  return registry.screens.reduce((total, screen) => total + screen.controls.length, 0);
}

function describe(registry) {
  return `${registry.screens.length} screens, ${countControls(registry)} controls`;
}

function generate() {
  const spec = readSpec();
  validate(spec);
  const registry = buildRegistry(spec);
  if (countControls(registry) === 0) throw new Error("refusing to write an empty registry");
  return { registry, inventory: buildInventory(registry) };
}

function checkCopyKeys(registry) {
  if (!existsSync(COPY_DECK_PATH)) {
    // The deck lands with the UI document set; once present, every key must be defined.
    return { checked: false, missing: [] };
  }
  const deck = readFileSync(COPY_DECK_PATH, "utf8");
  const keys = new Set();
  for (const screen of registry.screens) {
    for (const control of screen.controls) keys.add(control.copyKey);
  }
  const missing = [...keys].filter((key) => !deck.includes(key));
  return { checked: true, missing };
}

function compare(path, expected, label) {
  if (!existsSync(path)) {
    console.error(`${label} missing: ${relative(ROOT, path)}`);
    return false;
  }
  const actual = readFileSync(path, "utf8");
  if (actual === expected) return true;
  console.error(`${label} drift: ${relative(ROOT, path)} does not match ${relative(ROOT, SOURCE_PATH)}.`);
  console.error(`--- ${relative(ROOT, SOURCE_PATH)} (generated; expected)`);
  console.error(`+++ ${relative(ROOT, path)} (on disk; actual)`);
  console.error(formatDiff(expected, actual));
  console.error("");
  return false;
}

function check() {
  const { registry, inventory } = generate();
  let ok = true;
  ok = compare(OUTPUT_PATH, serialize(registry), "UI registry") && ok;
  ok = compare(INVENTORY_PATH, inventory, "UI inventory") && ok;
  if (!ok) {
    console.error("Run: node scripts/gen-ui-registry.mjs --write");
    return 1;
  }
  const copy = checkCopyKeys(registry);
  if (copy.checked && copy.missing.length > 0) {
    console.error(`UI copy deck is missing ${copy.missing.length} key(s):`);
    for (const key of copy.missing) console.error(`- ${key}`);
    return 1;
  }
  console.log(
    `UI registry OK: ${describe(registry)} — ${relative(ROOT, OUTPUT_PATH)} and ${relative(ROOT, INVENTORY_PATH)} match ${relative(ROOT, SOURCE_PATH)}.`,
  );
  if (copy.checked) console.log(`UI copy keys OK: ${relative(ROOT, COPY_DECK_PATH)} defines every key.`);
  return 0;
}

function write() {
  const { registry, inventory } = generate();
  mkdirSync(dirname(OUTPUT_PATH), { recursive: true });
  mkdirSync(dirname(INVENTORY_PATH), { recursive: true });
  writeFileSync(OUTPUT_PATH, serialize(registry), "utf8");
  writeFileSync(INVENTORY_PATH, inventory, "utf8");
  console.log(
    `Wrote ${relative(ROOT, OUTPUT_PATH)} and ${relative(ROOT, INVENTORY_PATH)}: ${describe(registry)}.`,
  );
  return 0;
}

const arg = process.argv[2] ?? "--check";
if (arg === "--help" || arg === "-h") {
  usage();
  process.exit(0);
}
if (arg !== "--check" && arg !== "--write") {
  usage();
  process.exit(2);
}
try {
  process.exit(arg === "--write" ? write() : check());
} catch (error) {
  console.error(`gen-ui-registry: ${error.message}`);
  process.exit(1);
}
