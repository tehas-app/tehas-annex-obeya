// The cheap vocabulary check of the sync design (plan 4a.3 item f): every
// obeya- name the built view uses, its ids, classes, data attributes and
// custom properties, is a name the prototype carries too, so built-only UI
// cannot slip in without a change to the design. This runs with the
// plugin's `npm test`, which the gate and CI run. A name counts only as a
// whole name: the prototype's names are gathered with the same pattern
// and the view's must be among them, so a prefix of a longer prototype
// name does not pass. A name keeps its kind on both sides: a data
// attribute, a custom property and a plain name are three kinds, and a
// data-obeya-name in the view is not the plain class obeya-name, even
// though the old pattern read one as the other. Names the view builds at
// run time from parts, and data attribute names written in camelCase
// through dataset, are not seen here; review holds those until scenarios
// run on the built view. The D-rule that every prototype name starts
// obeya- is in docs/decisions.md.
import { readFileSync, readdirSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import test from "node:test";
import assert from "node:assert/strict";

const room = dirname(dirname(fileURLToPath(import.meta.url)));
// Three kinds, matched whole and at the start of a name: a custom
// property, a data attribute, and a plain name. The data branch comes
// first so its prefix is not read as a plain name, and both the data and
// the plain branch refuse a name that runs on from a dash or a word: the
// custom property --data-obeya-x is not the data attribute data-obeya-x,
// just as --obeya-x is not the plain name obeya-x.
const NAME = /(--obeya-[a-z0-9-]+|(?<![-\w])data-obeya-[a-z0-9-]+|(?<![-\w])obeya-[a-z0-9-]+)/g;
const kindOf = (name) =>
  name.startsWith("--") ? "property" : name.startsWith("data-") ? "data" : "plain";
const namesIn = (text) => {
  const byKind = { property: new Set(), data: new Set(), plain: new Set() };
  for (const m of text.matchAll(NAME)) byKind[kindOf(m[0])].add(m[0]);
  return byKind;
};
const PROTOTYPE = namesIn(readFileSync(join(room, "prototype", "index.html"), "utf8"));

// Every obeya- name in the view's sources, by kind.
const view = { property: new Set(), data: new Set(), plain: new Set() };
for (const entry of readdirSync(join(room, "src", "view"), { recursive: true, withFileTypes: true })) {
  if (!entry.isFile()) continue;
  const text = readFileSync(join(entry.parentPath ?? entry.path, entry.name), "utf8");
  const found = namesIn(text);
  for (const kind of ["property", "data", "plain"]) {
    for (const name of found[kind]) view[kind].add(name);
  }
}

// The kind split, pinned on texts of the test's own: without it a
// data-obeya-name in the view passed as the plain class obeya-name (the
// old pattern), and a custom property --data-obeya-name passed as the
// data attribute. These cases fail on the old pattern and hold the fix.
test("a name keeps its kind: data is not plain, and a property is neither", () => {
  const found = namesIn('.row { --data-obeya-flag: 1px; } li[data-obeya-mark] { color: red } .obeya-flag { color: blue } --obeya-bar {} obeya-baz {}');
  assert.deepEqual([...found.data], ["data-obeya-mark"], "only the attribute is the data kind; the custom property is not");
  assert.deepEqual([...found.property], ["--obeya-bar"]);
  assert.deepEqual([...found.plain], ["obeya-flag", "obeya-baz"], "the plain names are whole names, and the data one is not among them");
});

test("every obeya- name in the built view is a name the prototype has, as the same kind", () => {
  const missing = [];
  for (const kind of ["property", "data", "plain"]) {
    for (const name of view[kind]) {
      if (!PROTOTYPE[kind].has(name)) missing.push(kind + ":" + name);
    }
  }
  assert.deepEqual(missing, [], "built-only names: " + missing.join(", "));
});
