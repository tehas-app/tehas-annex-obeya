// The pages' type check: tsc, strict, over every module of the page, with
// the tehas kit read from its types in test/types/kit/ rather than from
// kit/: the kit's files are vendored as they are, untyped, and its Solid is
// one minified bundle, which no strict check can read. The modules are
// copied beside those types into a folder of their own, so `./kit/...`
// resolves to the types there.
//
//   node test/tsc.mjs        (from crates/obeya/assets)
//
// Exits as tsc does. Runs typescript@7.0.2 through npx, as the README says.
import { cpSync, mkdtempSync, readdirSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { spawnSync } from "node:child_process";

const HERE = join(dirname(fileURLToPath(import.meta.url)), "..");
const tmp = mkdtempSync(join(tmpdir(), "obeya-tsc-"));
const files = readdirSync(HERE).filter((f) => f.endsWith(".js")).sort();
let status = 1;
try {
  for (const f of files) cpSync(join(HERE, f), join(tmp, f));
  cpSync(join(HERE, "test", "types", "kit"), join(tmp, "kit"), { recursive: true });
  const r = spawnSync("npx", ["-y", "-p", "typescript@7.0.2", "tsc", "--noEmit", "--allowJs", "--checkJs", "--strict",
    "--target", "es2022", "--module", "esnext", "--moduleResolution", "bundler", "--moduleDetection", "force",
    "--lib", "es2023,dom,dom.iterable", ...files], { cwd: tmp, stdio: "inherit" });
  status = r.status ?? 1;
} finally {
  rmSync(tmp, { recursive: true, force: true });
}
process.exit(status);
