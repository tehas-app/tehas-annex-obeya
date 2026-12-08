// Makes dist/view from src/view: the view's TypeScript through the pinned
// tsc, then the entry HTML as it stands. dist/ is not committed: the
// plugin's release pack takes it when it comes, and the host reads only
// dist/. npm run build calls this; npm test builds first through it.
import { execFileSync } from "node:child_process";
import { copyFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const room = dirname(dirname(fileURLToPath(import.meta.url)));
const tsc = join(room, "node_modules", "typescript", "bin", "tsc");
execFileSync(process.execPath, [tsc, "-p", join(room, "tsconfig.json")], { stdio: "inherit" });
copyFileSync(join(room, "src", "view", "index.html"), join(room, "dist", "view", "index.html"));
console.log("build: dist/view made from src/view");
