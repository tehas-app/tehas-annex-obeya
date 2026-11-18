// The page's bytes against their ceilings in pages.max (tehas host/docs/
// frontend.md, Budgets): raw bytes as served, before compression. The first
// view's script is the boot module and every module it imports statically,
// at any depth, each file once; a module loaded by `import()` is not in it.
// The first view's style is obeya.css and the business rules Obeya picks
// (spec section 12), wrapped as they are served. A line may go down; a
// line going up is a person's call, made in the change that grows the page.
import { test } from "node:test";
import assert from "node:assert/strict";
import { readFileSync, readdirSync, existsSync } from "node:fs";
import { join, dirname } from "node:path";
import { fileURLToPath } from "node:url";

const HERE = join(dirname(fileURLToPath(import.meta.url)), "..");
const BUSINESS = join(HERE, "..", "..", "..", "vendor", "tehas", "host", "fun", "business.css");

/** The dashboard's rules the pages share, as industry's web_kit::theme::SHARED. */
export const SHARED = ["*", "[hidden]", "html", "body", "a", "a:focus-visible, button:focus-visible", "h1, h2, h3, p", "b",
  ".topbar", ".mark", ".mark img", ".mark small", ".panel", ".panel-head", ".panel-head h2", ".panel-head > span", ".foot"];

/** @param {string} name */
const bytes = (name) => readFileSync(join(HERE, name)).length;
/** @param {string} name */
const text = (name) => readFileSync(join(HERE, name), "utf8");

/** The relative modules a file imports, statically and by import(). @param {string} name */
export function imports(name) {
  const src = text(name).replace(/\/\*[\s\S]*?\*\//g, "").replace(/^\s*\/\/.*$/gm, "");
  const stat = [...src.matchAll(/(?:^|[;\n])\s*(?:import|export)\s[^;()]*?from\s*"\.\/([^"]+)"|(?:^|[;\n])\s*import\s*"\.\/([^"]+)"/g)].map((m) => m[1] || m[2]);
  const lazy = [...src.matchAll(/import\(\s*"\.\/([^"]+)"\s*\)/g)].map((m) => m[1]);
  return { stat, lazy };
}

/** A module and everything it imports statically. @param {string} root */
export function closure(root) {
  const seen = new Set(), todo = [root];
  while (todo.length) {
    const f = /** @type {string} */ (todo.pop());
    if (seen.has(f)) continue;
    seen.add(f);
    todo.push(...imports(f).stat);
  }
  return seen;
}

/** The top-level rules of a stylesheet, comments left out. @param {string} css */
function rules(css) {
  const out = [];
  let depth = 0, start = -1, at = false;
  for (let i = 0; i < css.length; i++) {
    if (css.startsWith("/*", i)) { i = css.indexOf("*/", i + 2) + 1; if (i <= 0) throw new Error("a comment that does not end"); continue; }
    const c = css[i];
    if (depth === 0 && start < 0 && !/\s/.test(c)) { start = i; at = c === "@"; }
    if (c === "{") depth++;
    else if (c === "}") { depth--; if (depth === 0) { if (!at) out.push(css.slice(start, i + 1)); start = -1; } }
    else if (c === ";" && depth === 0) start = -1;
  }
  return out;
}

/** The picked rules, wrapped in the base layer as they are served. */
export function picked() {
  const seen = new Set();
  let body = "";
  for (const r of rules(readFileSync(BUSINESS, "utf8"))) {
    const head = r.slice(0, r.indexOf("{")).split(/\s+/).filter(Boolean).join(" ");
    if (!SHARED.includes(head)) continue;
    if (seen.has(head)) throw new Error(head + ": two rules");
    seen.add(head);
    body += r.trim() + "\n";
  }
  const missing = SHARED.filter((s) => !seen.has(s));
  if (missing.length) throw new Error("business.css has no rule for " + missing.join(" | "));
  return "@layer theme, base, kit, page;\n@layer base {\n" + body + "\n}\n";
}

/** Everything measured, as pages.max writes it. */
export function measure() {
  const files = readdirSync(HERE).filter((f) => /\.(js|css)$/.test(f)).sort();
  const first = closure("obeya-boot.js");
  const pick = Buffer.byteLength(picked());
  const sum = (/** @type {Iterable<string>} */ names) => [...names].reduce((a, f) => a + bytes(f), 0);
  /** @type {Map<string, number[]>} */
  const lines = new Map();
  lines.set("page obeya", [sum(first), bytes("obeya.css") + pick]);
  lines.set("total obeya", [sum(files.filter((f) => f.endsWith(".js"))), sum(files.filter((f) => f.endsWith(".css"))) + pick]);
  const lazy = new Set(files.filter((f) => f.endsWith(".js")).flatMap((f) => imports(f).lazy));
  for (const l of [...lazy].sort()) {
    const own = [...closure(l)].filter((f) => !first.has(f));
    const css = l.replace(/\.js$/, ".css");
    lines.set("lazy " + l.replace(/^obeya-|\.js$/g, ""), [sum(own) + (existsSync(join(HERE, css)) ? bytes(css) : 0)]);
  }
  return lines;
}

/** The ceilings. @returns {Map<string, number[]>} */
function ceilings() {
  const out = new Map();
  for (const raw of text("pages.max").split("\n")) {
    const l = raw.replace(/#.*/, "").trim();
    if (!l) continue;
    const parts = l.split(/\s+/), nums = parts.filter((p) => /^\d+$/.test(p)).map(Number);
    out.set(parts.filter((p) => !/^\d+$/.test(p)).join(" "), nums);
  }
  return out;
}

test("every module the page names is there", () => {
  for (const f of readdirSync(HERE).filter((x) => x.endsWith(".js"))) {
    const { stat, lazy } = imports(f);
    for (const m of stat.concat(lazy)) assert.ok(existsSync(join(HERE, m)), f + " imports " + m + ", which is not there");
  }
});

test("the first view and every part loaded later are within pages.max", (t) => {
  const got = measure(), max = ceilings(), over = [];
  for (const [k, v] of got) {
    t.diagnostic(k + " " + v.join(" "));
    const m = max.get(k);
    if (!m) { over.push(k + " has no line in pages.max"); continue; }
    v.forEach((n, i) => { if (n > (m[i] ?? -1)) over.push(k + " is " + v.join(" ") + ", over its line " + m.join(" ")); });
  }
  for (const k of max.keys()) if (!got.has(k)) over.push(k + " in pages.max names nothing");
  assert.deepEqual(over, []);
});
