// The cheap vocabulary check of the sync design (plan 4a.3 item f): every
// obeya- name the built view uses, its ids, classes, data attributes and
// custom properties, is a name the prototype carries too, so built-only UI
// cannot slip in without a change to the design. This runs with the
// plugin's `npm test`, which the gate and CI run. The comparison lives in
// scripts/vocabulary.mjs, which the oracle-enforcement test also calls; its
// mode comes from the oracle's enforcement setting beside the scenarios:
// enforced, and a drift fails as today; disabled, and the drift is reported
// and this test passes. A name counts only as a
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
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import test from "node:test";
import assert from "node:assert/strict";
import { namesIn, syncCheck } from "../scripts/vocabulary.mjs";

const room = dirname(dirname(fileURLToPath(import.meta.url)));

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

test("every obeya- name in the built view is a name the prototype has, as the same kind", (t) => {
  syncCheck(t, {
    prototypeDir: join(room, "prototype"),
    oracleDir: join(room, "prototype", "oracle"),
    viewDir: join(room, "src", "view"),
  });
});
