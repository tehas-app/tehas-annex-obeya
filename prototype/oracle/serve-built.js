// Starts the built Obeya for the oracle: builds `tehas-obeya` with cargo,
// then runs it on a free port of 127.0.0.1 with a state folder of its own,
// which goes when this process ends. OBEYA_BIN names a binary to use instead
// of building one.

import { spawn, spawnSync } from "node:child_process";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import { fileURLToPath } from "node:url";

const HERE = path.dirname(fileURLToPath(import.meta.url));
export const ROOT = path.join(HERE, "..", "..");

/** The `tehas-obeya` binary, built now unless OBEYA_BIN names one. */
export function binary() {
  if (process.env.OBEYA_BIN) return process.env.OBEYA_BIN;
  const build = spawnSync("cargo", ["build", "--locked", "--quiet", "--bin", "tehas-obeya"], { cwd: ROOT, stdio: "inherit" });
  if (build.status !== 0) throw new Error("cargo could not build tehas-obeya");
  const meta = spawnSync("cargo", ["metadata", "--format-version", "1", "--no-deps"], { cwd: ROOT, encoding: "utf8", maxBuffer: 1 << 26 });
  if (meta.status !== 0) throw new Error("cargo could not say where it builds");
  return path.join(JSON.parse(meta.stdout).target_directory, "debug", "tehas-obeya");
}

/** A folder that goes when this process ends. @param {string} what */
export function scratch(what) {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), "obeya-" + what + "-"));
  process.on("exit", () => fs.rmSync(dir, { recursive: true, force: true }));
  return dir;
}

/**
 * Runs `bin` with `args` and resolves once its stderr has a line matching
 * `ready`, with that match. The program ends when this process does.
 * @param {string} bin @param {string[]} args @param {RegExp} ready @param {NodeJS.ProcessEnv} [env]
 * @returns {Promise<RegExpMatchArray>}
 */
export function run(bin, args, ready, env = process.env) {
  const child = spawn(bin, args, { env, stdio: ["ignore", "inherit", "pipe"] });
  process.on("exit", () => child.kill());
  return new Promise((done, fail) => {
    let said = "";
    child.stderr.setEncoding("utf8");
    child.stderr.on("data", (s) => {
      said += s;
      const m = said.match(ready);
      if (m) { done(m); child.stderr.removeAllListeners("data"); child.stderr.resume(); }
    });
    child.on("exit", (code) => fail(new Error("tehas-obeya ended (" + code + "): " + said.trim())));
  });
}

/** Starts the fixture and resolves with its base address. */
export async function startFixture() {
  const m = await run(binary(), ["serve", "--fixture", "--state", path.join(scratch("fixture"), "state"), "--listen", "127.0.0.1:0"],
    /the fixture serves (http:\/\/[^/\s]+)\//);
  return m[1];
}
