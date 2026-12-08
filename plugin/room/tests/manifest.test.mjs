// The manifest against the vendored plugin contract: the closed schema,
// then the fields the room plugin is pinned to, one by one, and the
// absence of the fields the contract does not have yet.
//
// F1: the manifest has no field naming its annex. The vendored contract
// has none (tehas-app/tehas-factory#4479 is to add the annex field for
// embedded plugins), so the manifest names no annex and this test holds
// the fake: an embedded plugin is placed by its package, not named by
// its manifest.
import { readFileSync } from "node:fs";
import { createRequire } from "node:module";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import test from "node:test";
import assert from "node:assert/strict";

const require = createRequire(import.meta.url);
const { Ajv2020 } = require("ajv/dist/2020.js");

const room = dirname(dirname(fileURLToPath(import.meta.url)));
const read = (...parts) => JSON.parse(readFileSync(join(room, ...parts), "utf8"));

const manifest = read("tehas-plugin.json");
const manifestSchema = read("vendor", "tehas", "api", "plugin-manifest.schema.json");

const ajv = new Ajv2020({ strict: false, allErrors: true });
const validateManifest = ajv.compile(manifestSchema);

test("the manifest reads against the vendored plugin manifest schema", () => {
  assert.equal(validateManifest(manifest), true, ajv.errorsText(validateManifest.errors));
});

test("the manifest is the room plugin's, at the vendored revision", () => {
  assert.equal(manifest.plugin, 2, "the contract's major, the schema's const");
  // The revision the vendored schema states: its description names the
  // operator spec at revision 8.1, and the schema's own pattern refuses
  // a dotted form, so 2.0.0-r8 is the closest it allows.
  assert.equal(manifest.spec, "2.0.0-r8");
  assert.match(manifest.name, /^[a-z][a-z0-9]{0,11}$/);
  assert.equal(manifest.name, "room", "the manifest name is the root folder's name, plugin/<name>/, as the standard's vouched set keys it");
  assert.equal(manifest.label, "Obeya");
});

test("the manifest asks for the room view only", () => {
  // No driver in rc.2: the room is a view, and its asks name it alone.
  assert.deepEqual(manifest.asks, ["view:room"]);
});

test("the manifest holds one view, the room, opened as a page", () => {
  assert.equal(manifest.views.length, 1);
  const [view] = manifest.views;
  assert.deepEqual(Object.keys(view).sort(), ["entry", "id", "open"]);
  assert.equal(view.id, "room", "the view's id names its ask, view:room");
  assert.match(view.entry, /^dist\/view(?:\/[A-Za-z0-9._-]+)+$/);
  assert.equal(view.entry, "dist/view/index.html");
  // The room is the page inside the shell's frame (decision D46).
  assert.equal(view.open, "page");
});

test("the manifest carries no version: the tie waits for the contract", () => {
  // The schema's version pattern refuses a prerelease, so an
  // `X.Y.Z-rc.N` tie cannot be written yet; the field and the rule
  // wait for tehas-app/tehas-factory#4479.
  assert.equal("version" in manifest, false);
});

test("the manifest names no annex (F1)", () => {
  // F1: tehas-app/tehas-factory#4479 will give an embedded plugin's
  // manifest a field naming its annex. Until it does, nothing in the
  // manifest or the vendored contract may name one: the object is
  // closed, so a field could not slip in unheard.
  assert.equal("annex" in manifest, false, "the manifest names no annex");
  assert.equal("annex" in manifestSchema.properties, false, "the vendored contract has no annex field to name");
  for (const key of Object.keys(manifest)) {
    assert.ok(
      Object.hasOwn(manifestSchema.properties, key),
      `the manifest holds ${key}, which the closed vendored schema does not know`,
    );
  }
});
