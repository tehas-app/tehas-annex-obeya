// The cheap vocabulary check of the sync design (plan 4a.3 item f): every
// obeya- name the built view uses, its ids, classes, data attributes and
// custom properties, is a name the prototype carries too, so built-only UI
// cannot slip in without a change to the design. This runs with the
// plugin's `npm test`, which the gate and CI run. A name counts only as a
// whole name: the prototype's names are gathered with the same pattern
// and the view's must be among them, so a prefix of a longer prototype
// name does not pass. Names the view builds at run time from parts, and
// data attribute names written in camelCase through dataset, are not
// seen here; review holds those until scenarios run on the built view.
// The D-rule that every prototype name starts obeya- is in
// docs/decisions.md.
import { readFileSync, readdirSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import test from "node:test";
import assert from "node:assert/strict";

const room = dirname(dirname(fileURLToPath(import.meta.url)));
const NAME = /--obeya-[a-z0-9-]+|\bobeya-[a-z0-9-]+/g;
const namesIn = (text) => new Set([...text.matchAll(NAME)].map((m) => m[0]));
const PROTOTYPE = namesIn(readFileSync(join(room, "prototype", "index.html"), "utf8"));

// Every obeya- name in the view's sources: a plain name or a custom
// property, wherever it sits (an id, a class, a data attribute, a
// declaration).
const names = new Set();
for (const entry of readdirSync(join(room, "src", "view"), { recursive: true, withFileTypes: true })) {
  if (!entry.isFile()) continue;
  const text = readFileSync(join(entry.parentPath ?? entry.path, entry.name), "utf8");
  for (const name of namesIn(text)) names.add(name);
}

test("every obeya- name in the built view is a name the prototype has", () => {
  const missing = [...names].filter((name) => !PROTOTYPE.has(name));
  assert.deepEqual(missing, [], "built-only names: " + missing.join(", "));
});
