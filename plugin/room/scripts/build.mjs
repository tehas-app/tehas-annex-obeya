// Makes dist/view from src/view: the view's TypeScript through the pinned
// tsc, then the page, every stylesheet beside it, and the vendored Solid
// the islands import. dist/ is not committed: the plugin's release pack
// takes it when it comes, and the host reads only dist/. npm run build
// calls this; npm test builds first through it.
import { execFileSync } from "node:child_process";
import { copyFileSync, readFileSync, readdirSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const room = dirname(dirname(fileURLToPath(import.meta.url)));
const src = join(room, "src", "view");
const dist = join(room, "dist", "view");
const tsc = join(room, "node_modules", "typescript", "bin", "tsc");
execFileSync(process.execPath, [tsc, "-p", join(room, "tsconfig.json")], { stdio: "inherit" });
copyFileSync(join(src, "index.html"), join(dist, "index.html"));
for (const name of readdirSync(src)) {
  if (name.endsWith(".css")) copyFileSync(join(src, name), join(dist, name));
}
// One copy of Solid under dist, the module the islands import as
// ./solid.js. The kit's page store asks for it at the kit's own path,
// ./vendor/solid.js, where upstream both sit together under
// host/fun/kit/; here there is one copy and the build names it so, and
// the store's signals and the drawing's inserts are one module. Two
// copies would be two libraries: the store would tell signals the
// drawing never heard.
const solid = join(room, "vendor", "tehas", "host", "fun", "kit", "vendor", "solid.js");
copyFileSync(solid, join(dist, "solid.js"));
const state = readFileSync(join(room, "vendor", "tehas", "host", "fun", "kit", "state.js"), "utf8");
writeFileSync(join(dist, "state.js"), state.replace('from "./vendor/solid.js"', 'from "./solid.js"'));
console.log("build: dist/view made from src/view");
