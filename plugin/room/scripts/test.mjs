// Runs the plugin's tests: build first (the view's JavaScript, as the
// host will read it), then the tests with node's own runner. Extra
// arguments go to the runner, for example
// `npm test -- --test-name-pattern=handshake`. npm test calls this.
import { execFileSync } from "node:child_process";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const room = dirname(dirname(fileURLToPath(import.meta.url)));
const run = (...args) => execFileSync(process.execPath, args, { cwd: room, stdio: "inherit" });
run(join(room, "scripts", "build.mjs"));
run("--test", "tests/*.test.mjs");
