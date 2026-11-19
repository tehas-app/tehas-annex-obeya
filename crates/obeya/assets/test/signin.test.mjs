import { test } from "node:test";
import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { b64url, sha256 } from "../obeya-signin.js";

test("SHA-256 matches node's, at every block edge", () => {
  for (const n of [0, 1, 55, 56, 63, 64, 65, 119, 120, 1000]) {
    const data = new Uint8Array(n).map((_, i) => (i * 7 + n) & 255);
    assert.equal(Buffer.from(sha256(data)).toString("hex"), createHash("sha256").update(data).digest("hex"));
  }
});

test("the challenge is base64url without padding", () => {
  assert.equal(b64url(new Uint8Array([251, 255, 254])), "-__-");
});
