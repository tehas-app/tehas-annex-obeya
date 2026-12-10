// The commands' pure parts: where a command comes from, said without its
// chat, and the name rule, as the annex keeps it and as a browser reads
// the form's pattern (with the v flag). The view's modules load Solid,
// which wants a document: the oracle's jsdom lends one, and where the
// oracle has not been installed these tests say so and stay aside.
import { createRequire } from "node:module";
import test from "node:test";
import assert from "node:assert/strict";

const requireFromOracle = createRequire(new URL("../prototype/oracle/package.json", import.meta.url));
let JSDOM = null;
try {
  JSDOM = requireFromOracle("jsdom").JSDOM;
} catch {
  // The pages step installs the oracle.
}

async function load() {
  const w = new JSDOM("<!doctype html><body></body>", { url: "http://127.0.0.1:9/" }).window;
  for (const k of ["window", "document", "Node", "Element", "HTMLElement", "DocumentFragment", "Text", "Comment", "SVGElement", "MutationObserver", "Event"]) globalThis[k] = w[k] ?? w;
  return import(new URL("../dist/view/commands.js", import.meta.url).href);
}

// Under CI, where the oracle is always installed first, a missing jsdom
// fails these tests, so they never pass there unrun.
const skip = (t) => {
  if (JSDOM) return false;
  const why = "the oracle's jsdom is not installed here (npm ci --ignore-scripts in prototype/oracle)";
  if (process.env.CI) assert.fail(why + ", and under CI these tests must run");
  t.skip(why);
  return true;
};

test("a command says who made it and never the chat it was made in", async (t) => {
  if (skip(t)) return;
  const { sourceOf } = await load();
  assert.equal(sourceOf({ name: "status", text: "", builtin: true }, "alice"), "built in");
  assert.equal(sourceOf({ name: "standup", text: "", by: "alice", shared: false }, "alice"), "yours");
  assert.equal(sourceOf({ name: "standup", text: "", by: "alice", shared: true }, "alice"), "yours, shared");
  assert.equal(sourceOf({ name: "weekly", text: "", by: null }, "alice"), "yours", "a command of the person's own may name nobody");
  const other = sourceOf({ name: "check", text: "", by: "bobby", cid: "bq7k4m9x2", shared: true }, "alice");
  assert.equal(other, "from @bobby");
  assert.doesNotMatch(other, /bq7k4m9x2|chat/, "the chat it was made in is never said");
});

test("the name rule is the annex's: a lowercase letter first, at most 32", async (t) => {
  if (skip(t)) return;
  const { NAME_RULE, nameOk } = await load();
  for (const ok of ["weekly", "stand-up", "a", "x".repeat(32)]) assert.ok(NAME_RULE.test(ok), ok);
  for (const no of ["Weekly", "1x", "-a", "", "x".repeat(33), "a b"]) assert.ok(!NAME_RULE.test(no), no);
  const all = [{ name: "status", text: "", builtin: true }, { name: "weekly", text: "", by: "alice" }];
  assert.equal(nameOk("status", all), false, "a built-in name is not taken");
  assert.equal(nameOk("weekly", all), true, "the person's own name is saved again");
});

test("the form's pattern compiles as a browser reads it, with the v flag, and says the same", async (t) => {
  if (skip(t)) return;
  const { NAME_PATTERN, NAME_RULE } = await load();
  const rule = new RegExp(`^(?:${NAME_PATTERN})$`, "v");
  for (const s of ["weekly", "stand-up", "a", "x".repeat(32), "Weekly", "1x", "x".repeat(33), "a-", "-a"]) {
    assert.equal(rule.test(s), NAME_RULE.test(s), s);
  }
});
