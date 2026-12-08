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
