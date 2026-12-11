#!/usr/bin/env node
// Generate or verify the frozen UI control registry from the mockup screen registry.
//
// Source of truth: mockups/src/screens/registry.ts (the ordered `screens` array).
// Output:          docs/ui-control-registry.json (generated; never hand-edit).
//
// Usage:
//   node scripts/gen-ui-registry.mjs --check   # default; exit 1 with a diff on drift
//   node scripts/gen-ui-registry.mjs --write   # regenerate the JSON
//   node scripts/gen-ui-registry.mjs --help

import { existsSync, mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { dirname, join, relative } from "node:path";
import { fileURLToPath } from "node:url";

const ROOT = join(dirname(fileURLToPath(import.meta.url)), "..");
const SOURCE_PATH = join(ROOT, "mockups/src/screens/registry.ts");
const OUTPUT_PATH = join(ROOT, "docs/ui-control-registry.json");
const SCHEMA_VERSION = 1;
const MAX_DIFF_LINES = 400;
const TOKEN_PATTERN = /^[a-z0-9-]+$/;

function usage() {
  console.log(`Usage: node scripts/gen-ui-registry.mjs [--check|--write]

  --check   (default) verify docs/ui-control-registry.json matches the testIds in
            mockups/src/screens/registry.ts; exit 1 and print a diff on drift.
  --write   regenerate docs/ui-control-registry.json from registry.ts.
  -h, --help
            show this help.

Every mode first runs the parser self-test: commented-out ids and titles are
ignored, and any test id or screen token outside ^[a-z0-9-]+$ fails.

Frozen shape:
  { "version": 1,
    "screens": [ { "route", "title", "controls": [ { "id", "testid", "a11y" } ] } ] }

  route = registry slug, e.g. "01-panel-dashboard"
  id    = <screen>.<testid>, where <screen> is the route without its NN- prefix
  a11y  = anton-cu.<id>        (Swift accessibility identifier)

The registry is ordered exactly as registry.ts lists screens and testIds.`);
}

function skipQuoted(src, start) {
  const quote = src[start];
  let i = start + 1;
  while (i < src.length) {
    if (src[i] === "\\") {
      i += 2;
      continue;
    }
    if (src[i] === quote) return i + 1;
    i += 1;
  }
  throw new Error(`unterminated string starting at offset ${start}`);
}

function skipComment(src, start) {
  if (src[start] !== "/" || (src[start + 1] !== "/" && src[start + 1] !== "*")) {
    return start;
  }
  if (src[start + 1] === "/") {
    const newline = src.indexOf("\n", start + 2);
    return newline === -1 ? src.length : newline;
  }
  const end = src.indexOf("*/", start + 2);
  if (end === -1) throw new Error(`unterminated block comment at offset ${start}`);
  return end + 2;
}

// Replace every comment with spaces so offsets and newlines are preserved while
// commented-out fields and test ids can no longer be extracted.
function stripComments(src) {
  let out = "";
  let i = 0;
  while (i < src.length) {
    const ch = src[i];
    if (ch === '"' || ch === "'" || ch === "`") {
      const end = skipQuoted(src, i);
      out += src.slice(i, end);
      i = end;
      continue;
    }
    if (ch === "/" && (src[i + 1] === "/" || src[i + 1] === "*")) {
      const end = skipComment(src, i);
      out += src.slice(i, end).replace(/[^\n]/g, " ");
      i = end;
      continue;
    }
    out += ch;
    i += 1;
  }
  return out;
}

function matchingIndex(src, start, open, close) {
  let depth = 0;
  for (let i = start; i < src.length; i += 1) {
    const ch = src[i];
    if (ch === '"' || ch === "'" || ch === "`") {
      i = skipQuoted(src, i) - 1;
      continue;
    }
    if (ch === "/") {
      const after = skipComment(src, i);
      if (after !== i) {
        i = after - 1;
        continue;
      }
    }
    if (ch === open) depth += 1;
    else if (ch === close) {
      depth -= 1;
      if (depth === 0) return i;
    }
  }
  throw new Error(`unbalanced ${open}${close} block starting at offset ${start}`);
}

function stringField(block, name, context) {
  const re = new RegExp(`\\b${name}\\s*:\\s*"((?:\\\\.|[^"\\\\])*)"`);
  const match = re.exec(block);
  if (!match) throw new Error(`${context}: missing string field \`${name}\``);
  return JSON.parse(`"${match[1]}"`);
}

function testIdsField(block, context) {
  const marker = /\btestIds\s*:\s*\[/.exec(block);
  if (!marker) throw new Error(`${context}: missing \`testIds\` array`);
  const openIndex = marker.index + marker[0].length - 1;
  const closeIndex = matchingIndex(block, openIndex, "[", "]");
  const body = block.slice(openIndex + 1, closeIndex);
  const ids = [...body.matchAll(/"((?:\\.|[^"\\])*)"/g)].map((hit) =>
    JSON.parse(`"${hit[1]}"`),
  );
  if (ids.length === 0) throw new Error(`${context}: \`testIds\` is empty`);
  return ids;
}

function parseScreens(rawSource) {
  const source = stripComments(rawSource);

  const declaration = source.indexOf("export const screens");
  if (declaration === -1) {
    throw new Error("registry.ts: `export const screens` not found");
  }
  const assignment = source.indexOf("=", declaration);
  const arrayOpen = assignment === -1 ? -1 : source.indexOf("[", assignment);
  if (arrayOpen === -1) {
    throw new Error("registry.ts: screens array not found");
  }
  const arrayClose = matchingIndex(source, arrayOpen, "[", "]");
  const arrayBody = source.slice(arrayOpen + 1, arrayClose);

  const screenBlocks = [];
  for (let i = 0; i < arrayBody.length; i += 1) {
    const ch = arrayBody[i];
    if (ch === '"' || ch === "'" || ch === "`") {
      i = skipQuoted(arrayBody, i) - 1;
      continue;
    }
    if (ch === "/") {
      const after = skipComment(arrayBody, i);
      if (after !== i) {
        i = after - 1;
        continue;
      }
    }
    if (ch === "{") {
      const close = matchingIndex(arrayBody, i, "{", "}");
      screenBlocks.push(arrayBody.slice(i, close + 1));
      i = close;
    }
  }

  if (screenBlocks.length === 0) {
    throw new Error("registry.ts: screens array contains no screen objects");
  }

  const routes = new Set();
  const screens = screenBlocks.map((block, index) => {
    const context = `screen #${index + 1}`;
    const number = stringField(block, "number", context);
    const slug = stringField(block, "slug", context);
    const title = stringField(block, "title", context);
    const testIds = testIdsField(block, context);

    if (!/^\d+-/.test(slug)) {
      throw new Error(
        `${context}: slug "${slug}" must start with \`NN-\` so the a11y prefix is unambiguous`,
      );
    }
    if (!slug.startsWith(`${number}-`)) {
      throw new Error(`${context}: number "${number}" does not prefix slug "${slug}"`);
    }
    if (routes.has(slug)) throw new Error(`${context}: duplicate route "${slug}"`);
    routes.add(slug);

    const token = slug.replace(/^\d+-/, "");
    if (!TOKEN_PATTERN.test(token)) {
      throw new Error(`${context}: screen token "${token}" must match ^[a-z0-9-]+$`);
    }
    const seen = new Set();
    const controls = testIds.map((testid) => {
      if (!TOKEN_PATTERN.test(testid)) {
        throw new Error(`${context} (${slug}): test id "${testid}" must match ^[a-z0-9-]+$`);
      }
      if (seen.has(testid)) {
        throw new Error(`${context} (${slug}): duplicate test id "${testid}"`);
      }
      seen.add(testid);
      const id = `${token}.${testid}`;
      return { id, testid, a11y: `anton-cu.${id}` };
    });

    return { route: slug, title, controls };
  });

  const ids = new Set();
  for (const screen of screens) {
    for (const control of screen.controls) {
      if (ids.has(control.id)) {
        throw new Error(`duplicate control id "${control.id}" (two routes share a screen token?)`);
      }
      ids.add(control.id);
    }
  }

  return screens;
}

function readScreens() {
  if (!existsSync(SOURCE_PATH)) {
    throw new Error(`source registry not found at ${relative(ROOT, SOURCE_PATH)}`);
  }
  return parseScreens(readFileSync(SOURCE_PATH, "utf8"));
}

function buildRegistry(screens) {
  return {
    version: SCHEMA_VERSION,
    screens: screens.map(({ route, title, controls }) => ({ route, title, controls })),
  };
}

function serialize(registry) {
  return `${JSON.stringify(registry, null, 2)}\n`;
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

function generateOrFail() {
  const screens = readScreens();
  const registry = buildRegistry(screens);
  if (registry.screens.length === 0 || countControls(registry) === 0) {
    throw new Error("refusing to write an empty registry");
  }
  return registry;
}

function check() {
  const generated = generateOrFail();
  const expected = serialize(generated);
  const outputLabel = relative(ROOT, OUTPUT_PATH);

  if (!existsSync(OUTPUT_PATH)) {
    console.error(`UI registry missing: ${outputLabel}`);
    console.error("Run: node scripts/gen-ui-registry.mjs --write");
    return 1;
  }

  const actual = readFileSync(OUTPUT_PATH, "utf8");
  if (actual === expected) {
    console.log(
      `UI registry OK: ${describe(generated)} — ${outputLabel} matches ${relative(ROOT, SOURCE_PATH)}.`,
    );
    return 0;
  }

  console.error(`UI registry drift: ${outputLabel} does not match registry.ts.`);
  console.error(`--- ${relative(ROOT, SOURCE_PATH)} (generated; expected)`);
  console.error(`+++ ${outputLabel} (on disk; actual)`);
  console.error(formatDiff(expected, actual));
  console.error("");
  console.error("Run: node scripts/gen-ui-registry.mjs --write");
  return 1;
}

function write() {
  const generated = generateOrFail();
  mkdirSync(dirname(OUTPUT_PATH), { recursive: true });
  writeFileSync(OUTPUT_PATH, serialize(generated), "utf8");
  console.log(`Wrote ${relative(ROOT, OUTPUT_PATH)}: ${describe(generated)}.`);
  return 0;
}

const SELF_TEST_SOURCE = `export const screens: Screen[] = [
  {
    number: "01",
    slug: "01-self-test",
    // title: "Commented-out title",
    title: "Self test",
    testIds: [
      "live-id",
      // "comment-line-id",
      /* "comment-block-id", */
      "other-live-id",
    ],
    Component: null as unknown as ComponentType,
  },
];
`;

const SELF_TEST_BAD_ID = `export const screens: Screen[] = [
  {
    number: "01",
    slug: "01-self-test",
    title: "Bad id",
    testIds: ["good-id", "Bad_Id"],
    Component: null as unknown as ComponentType,
  },
];
`;

function assert(condition, message) {
  if (!condition) throw new Error(message);
}

// Negative self-check: a commented-out title/id must not be extracted, and an
// id outside ^[a-z0-9-]+$ must be refused.
function selfTest() {
  const screens = parseScreens(SELF_TEST_SOURCE);
  assert(screens.length === 1, "self-test: expected exactly one screen");
  const [screen] = screens;
  assert(
    screen.title === "Self test",
    `self-test: commented-out title was extracted (${screen.title})`,
  );
  const ids = screen.controls.map((control) => control.testid);
  assert(
    JSON.stringify(ids) === JSON.stringify(["live-id", "other-live-id"]),
    `self-test: commented-out test id was extracted (${ids.join(", ")})`,
  );

  let refused = false;
  try {
    parseScreens(SELF_TEST_BAD_ID);
  } catch (error) {
    refused = /test id "Bad_Id"/.test(error instanceof Error ? error.message : String(error));
  }
  assert(refused, "self-test: invalid test id was accepted");
}

function main(argv) {
  const args = argv.slice(2);

  if (args.includes("--help") || args.includes("-h")) {
    usage();
    return 0;
  }

  const known = new Set(["--check", "--write"]);
  const unknown = args.filter((arg) => !known.has(arg));
  if (unknown.length > 0 || args.length > 1) {
    if (unknown.length > 0) console.error(`Unknown argument: ${unknown.join(" ")}`);
    usage();
    return 2;
  }

  const mode = args[0] ?? "--check";
  try {
    selfTest();
    return mode === "--write" ? write() : check();
  } catch (error) {
    console.error(`gen-ui-registry: ${error instanceof Error ? error.message : String(error)}`);
    return 1;
  }
}

process.exit(main(process.argv));
