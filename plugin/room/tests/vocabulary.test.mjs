// The cheap vocabulary check of the sync design (plan 4a.3 item f): every
// obeya- name the built view uses, its ids, classes, data attributes and
// custom properties, is a name the prototype carries too, so built-only UI
// cannot slip in without a change to the design. This runs with the
// plugin's `npm test`, from the oracle's folder as well: the gate and CI
// run it with the plugin's tests. The D-rule that every prototype name
// starts obeya- is in docs/decisions.md.
import { readFileSync, readdirSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import test from "node:test";
import assert from "node:assert/strict";

const room = dirname(dirname(fileURLToPath(import.meta.url)));
const PROTOTYPE = readFileSync(join(room, "prototype", "index.html"), "utf8");

// Every obeya- name in the view's sources: a plain name or a custom
// property, wherever it sits (an id, a class, a data attribute, a
// declaration).
const names = new Set();
for (const file of readdirSync(join(room, "src", "view"), { recursive: true })) {
  const text = readFileSync(join(room, "src", "view", file), "utf8");
  for (const m of text.matchAll(/--obeya-[a-z0-9-]+|\bobeya-[a-z0-9-]+/g)) names.add(m[0]);
}

test("every obeya- name in the built view is a name the prototype has", () => {
  const missing = [...names].filter((name) => !PROTOTYPE.includes(name));
  assert.deepEqual(missing, [], "built-only names: " + missing.join(", "));
});
