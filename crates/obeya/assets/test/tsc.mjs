// The pages' type check: tsc, strict, over every module of the page, run
// where the modules are. The tehas kit is read as it is vendored (kit/, a
// link to vendor/tehas/host/fun/kit): its modules carry JSDoc types, and
// its Solid bundle has a .d.ts beside it, which tsc reads in its place.
//
//   node test/tsc.mjs        (from crates/obeya/assets)
//
// Exits as tsc does. Runs typescript@7.0.2 through npx, as the README says.
import { readdirSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { spawnSync } from "node:child_process";

const HERE = join(dirname(fileURLToPath(import.meta.url)), "..");
const files = readdirSync(HERE).filter((f) => f.endsWith(".js")).sort();
const r = spawnSync("npx", ["-y", "-p", "typescript@7.0.2", "tsc", "--noEmit", "--allowJs", "--checkJs", "--strict",
  "--target", "es2022", "--module", "esnext", "--moduleResolution", "bundler", "--moduleDetection", "force",
  "--lib", "es2023,dom,dom.iterable", ...files], { cwd: HERE, stdio: "inherit" });
process.exit(r.status ?? 1);
