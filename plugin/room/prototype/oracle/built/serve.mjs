// The fixture of the built view (the serving side of fake F2
// FakeRelayHost): serves dist/view/ under /app on a free port of
// 127.0.0.1 and says where on stderr, as the kit's serve.js asks.
//
// The skeleton view speaks only on the port its host hands it
// (built/page.mjs), so the built run needs no Obeya program yet: this
// fixture starts no `tehas-obeya serve --fixture`, and a cargo build never
// runs on the oracle's path. When the view begins to ask its annex through
// the port (P4 to P6, with the U1 relay of tehas-app/tehas-factory#4485
// and tehas-app/tehas-industry#2528), this fixture starts
// `tehas-obeya serve --fixture --state <scratch> --listen 127.0.0.1:0`
// (OBEYA_BIN names the binary the gate and CI built), it proxies
// /api/* and /fixture/* to it with the Origin it expects, and
// POST /fixture/reset forwards the sample to its reset.

import fs from "node:fs";
import http from "node:http";
import path from "node:path";
import { fileURLToPath } from "node:url";

const ROOT = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "..", "..", "..");
const VIEW = path.join(ROOT, "dist", "view");
const TYPES = { ".html": "text/html", ".js": "text/javascript", ".css": "text/css" };

if (!fs.existsSync(path.join(VIEW, "index.html"))) {
  console.error("the fixture: build the room plugin first (npm run build in plugin/room)");
  process.exit(1);
}

// The named reset hook: the kit's built driver posts the sample world here
// before each page once oracle.config.js names `built.reset`. The skeleton
// view opens no world of its own, so the config leaves `built.reset` out
// until the view asks its annex (P6); until then the hook answers 501 by
// name rather than pretend a world was reset. Every prototype sample has
// its fixture counterpart already, as the 1.x built driver mapped them onto
// the fixture's ResetAsk.
function resetWorld(sample) {
  throw new Error("the fixture reset waits for `tehas-obeya serve --fixture` (P6): asked for " + JSON.stringify(sample));
}

const server = http.createServer((req, res) => {
  const { pathname } = new URL(req.url, "http://localhost");
  if (req.method === "POST" && pathname === "/fixture/reset") {
    let body = "";
    req.on("data", (c) => (body += c));
    req.on("end", () => {
      try {
        resetWorld(body.trim());
        res.writeHead(204).end();
      } catch (e) {
        res.writeHead(501).end(e.message);
      }
    });
    return;
  }
  if (req.method !== "GET") return res.writeHead(405).end();
  if (pathname !== "/app" && !pathname.startsWith("/app/")) return res.writeHead(404).end();
  // Any address under /app is the view's own route, as in the prototype's
  // hash routes; a file of the view is what the page loads.
  const name = pathname.slice("/app/".length);
  const file = /^[a-z0-9.]+\.(html|js|css)$/.test(name) && fs.existsSync(path.join(VIEW, name)) ? name : "index.html";
  res.writeHead(200, { "content-type": TYPES[path.extname(file)] + "; charset=utf-8" });
  res.end(fs.readFileSync(path.join(VIEW, file)));
});

server.listen(0, "127.0.0.1", () => {
  console.error("the fixture serves http://127.0.0.1:" + server.address().port + "/app/");
});
