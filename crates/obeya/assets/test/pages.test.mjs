// The page's bytes against their ceilings in pages.max (tehas host/docs/
// frontend.md, Budgets): raw bytes as served, before compression. The first
// view's script is the boot module and every module it imports statically,
// at any depth, each file once, with the render module each of its islands
// loads at once; any other module loaded by `import()` is not in it. The
// tehas kit's Solid (kit/vendor/solid.js) is counted once, on its own line,
// and in no other. The first view's style is obeya.css and the business
// rules Obeya picks (spec section 12), wrapped as they are served. A line
// may go down; a line going up is a person's call, made in a commit of its
// own that says why.
//
// It also holds the tehas kit's rules (tehas host/fun/pages.max and
// console/ops/src/update/{pages,kit}.rs, as of kit 1): only a .render.js
// file, or a kit file that draws, imports the library, by a relative path to
// kit/vendor/solid.js and by the names of its export list; an element file
// or a model never reaches the library or the kit's drawing files, but
// through a .render.js; no Solid 1.x names; templates are html tagged
// templates whose data is bound, never pasted; the kit matches its MANIFEST.
import { test } from "node:test";
import assert from "node:assert/strict";
import { readFileSync, readdirSync, existsSync } from "node:fs";
import { createHash } from "node:crypto";
import { join, dirname, posix } from "node:path";
import { fileURLToPath } from "node:url";

const HERE = join(dirname(fileURLToPath(import.meta.url)), "..");
const BUSINESS = join(HERE, "..", "..", "..", "vendor", "tehas", "host", "fun", "business.css");

/** The dashboard's rules the first view takes, from business.rules, which build.rs serves too. */
export const SHARED = readFileSync(join(HERE, "business.rules"), "utf8").split("\n").map((l) => l.trim()).filter((l) => l && !l.startsWith("#"));

/** @param {string} name */
const bytes = (name) => readFileSync(join(HERE, name)).length;
/** @param {string} name */
const text = (name) => readFileSync(join(HERE, name), "utf8");

/** A file's source, comments left out. @param {string} name */
const code = (name) => text(name).replace(/\/\*[\s\S]*?\*\//g, "").replace(/^\s*\/\/.*$/gm, "");

/** The relative modules a file imports, statically and by import(), each by its path from assets/. @param {string} name */
export function imports(name) {
  const src = code(name), at = (/** @type {string} */ m) => posix.normalize(posix.join(posix.dirname(name), m));
  const stat = [...src.matchAll(/(?:^|[;\n])\s*(?:import|export)\s[^;()]*?from\s*"(\.\.?\/[^"]+)"|(?:^|[;\n])\s*import\s*"(\.\.?\/[^"]+)"/g)].map((m) => at(m[1] || m[2]));
  const lazy = [...src.matchAll(/import\(\s*"(\.\.?\/[^"]+)"\s*\)/g)].map((m) => at(m[1]));
  return { stat, lazy };
}

/** An island's element file: `<name>.js` beside a `<name>.render.js`. @param {string} f */
export const isElement = (f) => f.endsWith(".js") && !f.endsWith(".render.js") && existsSync(join(HERE, f)) && existsSync(join(HERE, f.replace(/\.js$/, ".render.js")));

/**
 * A module and everything it imports statically, with the render module an
 * island's element file loads at once.
 * @param {string} root
 */
export function closure(root) {
  const seen = new Set(), todo = [root];
  while (todo.length) {
    const f = /** @type {string} */ (todo.pop());
    if (seen.has(f)) continue;
    seen.add(f);
    const { stat, lazy } = imports(f);
    todo.push(...stat, ...(isElement(f) ? lazy.filter((m) => m.endsWith(".render.js")) : []));
  }
  return seen;
}

export const LIBRARY = "kit/vendor/solid.js";
/** The kit's files that draw, which may import the library. */
const KIT_DRAWS = ["kit/feed.js", "kit/parts.js", "kit/state.js", "kit/stream.js"];
/** The library's export list in kit 1, the only names a page may import. */
export const EXPORTS = ["createSignal", "createMemo", "createStore", "createRoot", "createEffect", "createRenderEffect", "onCleanup", "onSettled", "untrack", "flush",
  "isPending", "latest", "refresh", "action", "createOptimistic", "createOptimisticStore", "snapshot", "getOwner", "runWithOwner", "For", "Show", "Switch", "Match",
  "Loading", "Errored", "render", "html"];
/** Solid 1.x names, which kit 1 does not have. */
const OLD = ["createResource", "startTransition", "useTransition", "batch(", "onMount", "Suspense", "ErrorBoundary", "createMutable", "produce(", "mergeProps", "splitProps",
  "solid-js/web", "solid-js/store", "solid-js/html"];

/** The page's own modules, at the top of assets/. */
const own = () => readdirSync(HERE).filter((f) => f.endsWith(".js")).sort();
/** The kit's files, by their path from assets/. */
function kitFiles() {
  /** @type {string[]} */
  const out = [];
  const walk = (/** @type {string} */ d) => { for (const e of readdirSync(join(HERE, d), { withFileTypes: true })) { const r = d + "/" + e.name; if (e.isDirectory()) walk(r); else out.push(r); } };
  walk("kit");
  return out.sort();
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
  const scripts = own().concat(kitFiles().filter((f) => f.endsWith(".js") && f !== LIBRARY));
  // The kit's kit.css is served but not linked: Obeya's own stylesheets lay out its islands.
  const styles = readdirSync(HERE).filter((f) => f.endsWith(".css")).sort();
  const first = closure("obeya-boot.js");
  const pick = Buffer.byteLength(picked());
  const sum = (/** @type {Iterable<string>} */ names) => [...names].filter((f) => f !== LIBRARY).reduce((a, f) => a + bytes(f), 0);
  /** @type {Map<string, number[]>} */
  const lines = new Map();
  lines.set("library solid", [bytes(LIBRARY)]);
  lines.set("page obeya", [sum(first), bytes("obeya.css") + pick]);
  lines.set("total obeya", [sum(scripts), sum(styles) + pick]);
  const lazy = new Set(scripts.flatMap((f) => imports(f).lazy).filter((l) => !first.has(l) && !(l.endsWith(".render.js") && isElement(l.replace(/\.render\.js$/, ".js")))));
  for (const l of [...lazy].sort()) {
    const mine = [...closure(l)].filter((f) => !first.has(f));
    const css = l.replace(/(\.render)?\.js$/, ".css");
    lines.set("lazy " + l.replace(/^obeya-|(\.render)?\.js$/g, ""), [sum(mine) + (existsSync(join(HERE, css)) ? bytes(css) : 0)]);
  }
  for (const f of own().filter(isElement)) {
    const n = f.replace(/\.js$/, "");
    lines.set("island " + n.replace(/^obeya-/, ""), [sum([f, n + ".model.js", n + ".render.js"].filter((x) => existsSync(join(HERE, x))))]);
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
  for (const f of own().concat(kitFiles().filter((x) => x.endsWith(".js")))) {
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

/** The import statements of a file that name the library, as written. @param {string} f */
function libraryImports(f) {
  const src = code(f), out = [];
  for (const m of src.matchAll(/(?:^|[;\n])\s*(import|export)\s+([^;]*?)\s*from\s*"([^"]+)"/g)) {
    const to = m[3].startsWith(".") ? posix.normalize(posix.join(posix.dirname(f), m[3])) : m[3];
    if (to === LIBRARY || !m[3].startsWith(".")) out.push({ what: m[2], to, raw: m[3], kind: m[1] });
  }
  return out;
}

test("only a .render.js file or a kit file that draws imports the library, by path and by its names", () => {
  const wrong = [];
  for (const f of own().concat(kitFiles().filter((x) => x.endsWith(".js") && x !== LIBRARY))) {
    for (const i of libraryImports(f)) {
      if (i.to !== LIBRARY) { wrong.push(f + " imports " + i.raw + ": only the vendored library, by a relative path"); continue; }
      if (!f.endsWith(".render.js") && !KIT_DRAWS.includes(f)) wrong.push(f + " imports the library");
      const names = i.what.match(/^\{([^}]*)\}$/);
      if (!names) { wrong.push(f + ": " + i.kind + " " + i.what + " from the library: by name only, never * or a default"); continue; }
      for (const part of names[1].split(",").map((x) => x.trim()).filter(Boolean)) {
        const [name, as] = part.split(/\s+as\s+/);
        if (!EXPORTS.includes(name)) wrong.push(f + " imports " + name + ", not in kit 1's export list");
        if (name === "html" && as && as !== "html") wrong.push(f + " imports html as " + as + ": the template checks read the name html");
      }
    }
    if (/\bimport\s*\(\s*"[^"]*vendor\/solid\.js"/.test(code(f))) wrong.push(f + " loads the library by import()");
  }
  assert.deepEqual(wrong, []);
});

test("an element file or a model reaches neither the library nor the kit's drawing files", () => {
  const banned = [LIBRARY, ...KIT_DRAWS], wrong = [];
  for (const f of own().filter((x) => isElement(x) || x.endsWith(".model.js"))) {
    const seen = new Set([f]), todo = [f];
    while (todo.length) {
      const g = /** @type {string} */ (todo.pop());
      const { stat, lazy } = imports(g);
      for (const m of stat.concat(lazy)) {
        if (m.endsWith(".render.js") || seen.has(m)) continue;
        if (banned.includes(m)) wrong.push(f + " reaches " + m + " through " + g);
        seen.add(m);
        todo.push(m);
      }
    }
  }
  assert.deepEqual(wrong, []);
});

test("no Solid 1.x names", () => {
  const wrong = [];
  for (const f of own()) for (const n of OLD) if (code(f).includes(n)) wrong.push(f + " names " + n);
  assert.deepEqual(wrong, []);
});

/**
 * The html templates of a source and what lies around them: a small reader
 * of strings, comments, regular expressions and template literals.
 * @param {string} src
 * @returns {{ problems: string[], templates: number }}
 */
export function templates(src) {
  const problems = [];
  let i = 0, templates = 0, last = "";
  const at = () => src.slice(0, i).split("\n").length;
  const skipSpace = (/** @type {number} */ j) => {
    for (;;) {
      while (j < src.length && /\s/.test(src[j])) j++;
      if (src.startsWith("//", j)) { j = src.indexOf("\n", j); if (j < 0) return src.length; continue; }
      if (src.startsWith("/*", j)) { j = src.indexOf("*/", j + 2) + 2; continue; }
      return j;
    }
  };
  const back = (/** @type {number} */ j) => {
    for (;;) {
      while (j >= 0 && /\s/.test(src[j])) j--;
      if (src[j] === "/" && src[j - 1] === "*") { j = src.lastIndexOf("/*", j - 2) - 1; continue; }
      return j;
    }
  };
  /** A template literal from its backtick; `tagged` when html tags it. @param {boolean} tagged @param {number} depth */
  const template = (tagged, depth) => {
    const open = i;
    i++;
    let textPart = "";
    while (i < src.length && src[i] !== "`") {
      if (src[i] === "\\") { i += 2; continue; }
      if (src[i] === "$" && src[i + 1] === "{") {
        if (tagged && /\bstyle\s*=\s*$/.test(textPart)) problems.push("line " + at() + ": style= in a template");
        i += 2;
        code_(depth + 1, tagged);
        i++;
        textPart = "";
        continue;
      }
      textPart += src[i];
      if (tagged && /\bstyle\s*=\s*["']/.test(textPart)) { problems.push("line " + at() + ": style= in a template"); textPart = ""; }
      i++;
    }
    i++;
    if (tagged) {
      templates++;
      const before = back(open - 1), b2 = back(before - 4);
      if (src[b2] === "+") problems.push("line " + at() + ": an html template joined with +");
      if (src[skipSpace(i)] === "+") problems.push("line " + at() + ": an html template joined with +");
    }
  };
  /** Code until the brace that closes `depth`, or the end. @param {number} depth @param {boolean} inTemplate */
  const code_ = (depth, inTemplate) => {
    let braces = 0;
    while (i < src.length) {
      const c = src[i];
      if (src.startsWith("//", i)) { i = src.indexOf("\n", i); if (i < 0) i = src.length; continue; }
      if (src.startsWith("/*", i)) { i = src.indexOf("*/", i + 2) + 2; continue; }
      if (c === '"' || c === "'") { const q = c; i++; while (i < src.length && src[i] !== q) i += src[i] === "\\" ? 2 : 1; i++; last = "x"; continue; }
      if (c === "/" && /[(,=:[!&|?{};+\-*%<>~^]$|^$|\breturn$/.test(last)) {
        i++;
        let cls = false;
        while (i < src.length && (src[i] !== "/" || cls)) { if (src[i] === "\\") i++; else if (src[i] === "[") cls = true; else if (src[i] === "]") cls = false; i++; }
        i++;
        while (/[a-z]/.test(src[i] || "")) i++;
        last = "x";
        continue;
      }
      if (c === "`") {
        const before = back(i - 1);
        const word = src.slice(Math.max(0, before - 3), before + 1);
        const tagged = word === "html" && !/[\w$.]/.test(src[before - 4] || "");
        if (inTemplate && !tagged) problems.push("line " + at() + ": an untagged template literal inside an html template");
        template(tagged, depth);
        last = "x";
        continue;
      }
      if (depth > 0) {
        if (c === "{") braces++;
        if (c === "}") { if (braces === 0) return; braces--; }
      }
      if (/\bhtml\s*\($/.test(src.slice(Math.max(0, i - 12), i + 1)) && c === "(" && !/[\w$.]/.test(src[src.slice(0, i).search(/html\s*$/) - 1] || "")) {
        problems.push("line " + at() + ": html called as a function");
      }
      if (!/\s/.test(c)) last = /[\w$]/.test(c) ? (/[\w$]/.test(last.slice(-1)) ? last + c : c) : c;
      i++;
    }
  };
  code_(0, false);
  return { problems, templates };
}

test("templates bind their data and are never built by hand", () => {
  const wrong = [];
  for (const f of own().filter((x) => libraryImports(x).length)) for (const p of templates(text(f)).problems) wrong.push(f + ": " + p);
  assert.deepEqual(wrong, []);
});

test("the template check finds what it is for", () => {
  const bad = (/** @type {string} */ src) => templates(src).problems.length > 0;
  assert.ok(!bad("const a = html`<p>${() => m.title}</p>`, r = /[*_`>]/g;"));
  assert.ok(bad("const a = html`<p>` + html`</p>`;"));
  assert.ok(bad("const a = '<p>' + html `x`;"));
  assert.ok(bad("const a = html /* c */ `<p>${`untagged ${x}`}</p>`;"));
  assert.ok(bad("const a = html(['<p>']);"));
  assert.ok(bad("const a = html (s);"));
  assert.ok(bad("const a = html`<p style=\"color: red\">`;"));
  assert.ok(bad("const a = html`<p style = ${s}>`;"));
  assert.ok(!bad("const a = html`<p>${html`<b>${x}</b>`}</p>`;"));
});

test("the kit is as its MANIFEST says, every file listed", () => {
  const lines = text("kit/MANIFEST").trim().split("\n");
  assert.equal(lines[0], "kit 1");
  const listed = lines.slice(1).map((l) => l.split(" "));
  for (const [word, sha, size, name] of listed) {
    assert.equal(word, "file");
    const data = readFileSync(join(HERE, "kit", name));
    assert.equal(createHash("sha256").update(data).digest("hex"), sha, name);
    assert.equal(String(data.length), size, name);
  }
  assert.deepEqual(kitFiles().filter((f) => f !== "kit/MANIFEST").map((f) => f.slice(4)), listed.map((l) => l[3]).sort());
});

test("the kit's types name what the kit exports", () => {
  // An overload is one name.
  const types = (/** @type {string} */ f) => [...new Set([...readFileSync(join(HERE, "test", "types", f), "utf8").matchAll(/^export (?:function|const|class) (\w+)/gm)].map((m) => m[1]))].sort();
  const lib = text(LIBRARY).match(/export\{([^}]*)\}/);
  assert.ok(lib, "the library has one export list");
  assert.deepEqual(lib[1].split(",").map((x) => x.split(" as ").pop().trim()).sort(), [...EXPORTS].sort());
  assert.deepEqual(types("kit/vendor/solid.d.ts"), [...EXPORTS].sort());
  for (const f of ["island", "feed", "state", "parts", "stream", "press", "request"]) {
    const js = [...code("kit/" + f + ".js").matchAll(/^export (?:async )?(?:function|const|class) (\w+)/gm)].map((m) => m[1]).sort();
    assert.deepEqual(types("kit/" + f + ".d.ts"), js, f);
  }
});
