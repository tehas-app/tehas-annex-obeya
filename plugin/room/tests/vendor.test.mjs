// The vendored tehas files against their MANIFEST: every listed file
// hashes to its line, and nothing else sits in the folder. The standard's
// repository tool knows only the root vendor/tehas folder, so until it
// learns an embedded plugin root (decision D46) this test is what stops a
// hand edit here.
import { createHash } from "node:crypto";
import { readFileSync, readdirSync } from "node:fs";
import { dirname, join, relative } from "node:path";
import { fileURLToPath } from "node:url";
import test from "node:test";
import assert from "node:assert/strict";

const room = dirname(dirname(fileURLToPath(import.meta.url)));
const vendor = join(room, "vendor", "tehas");

const listed = new Map(
  readFileSync(join(vendor, "MANIFEST"), "utf8")
    .split("\n")
    .filter((line) => line.startsWith("file "))
    .map((line) => {
      const [, sha, path] = line.split(" ");
      return [path, sha];
    }),
);

const walk = (dir) =>
  readdirSync(dir, { withFileTypes: true }).flatMap((e) =>
    e.isDirectory() ? walk(join(dir, e.name)) : [join(dir, e.name)],
  );

test("every vendored file hashes to its MANIFEST line", () => {
  assert.ok(listed.size > 0, "the MANIFEST lists files");
  for (const [path, sha] of listed) {
    const got = createHash("sha256").update(readFileSync(join(vendor, path))).digest("hex");
    assert.equal(got, sha, path);
  }
});

test("the folder holds the MANIFEST and the listed files only", () => {
  const present = walk(vendor).map((f) => relative(vendor, f)).filter((f) => f !== "MANIFEST").sort();
  assert.deepEqual(present, [...listed.keys()].sort());
});

test("the view's own types for Solid are the vendored copy's types", () => {
  // The MANIFEST says src/view/solid.d.ts is the vendored folder's own
  // copy for the types: it must stay that, or the view types what it
  // draws with against a library it does not load.
  const vendored = readFileSync(join(vendor, "host", "fun", "kit", "vendor", "solid.d.ts"), "utf8");
  const beside = readFileSync(join(room, "src", "view", "solid.d.ts"), "utf8");
  const body = (t) => t.split("\n").filter((l) => !l.startsWith("//")).join("\n").trim();
  assert.equal(body(beside), body(vendored), "src/view/solid.d.ts drifted from the vendored types");
});
