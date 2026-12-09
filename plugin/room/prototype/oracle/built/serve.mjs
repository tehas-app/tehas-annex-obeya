// The fixture of the built view (the serving side of fake F2
// FakeRelayHost): starts `tehas-obeya serve --fixture` on a free port of
// 127.0.0.1 with a state folder of its own, serves dist/view/ under /app
// on another free port, and says where on stderr, as the kit's serve.js
// asks. POST /fixture/reset and /api/* are proxied to the program, each
// with the address it was called on as its parser settles it, path and
// query alike, and the Origin the program expects.
//
// OBEYA_BIN names the binary the gate and CI built. This file never builds
// one: without the setting it says so plainly and ends, so no cargo run
// can start under a test. A program out of reach answers 502, the serving
// side's own outcome; the relay's status 0 (built/relay.mjs) is a call
// that was never made at all. When this process ends, by exit or by a
// signal, or when the process that started it is gone, the program ends
// with it and the scratch folders go: no orphan is left on the machine.
// OBEYA_SERVE_PARENT names the process that started this one; when it is
// gone, at start or later, this one ends (the check below says why).
//
// The page it serves is the view's own, opened at its base: the serving
// side names the view its base with a `<base>` (route.ts reads routes
// under it), and the foot names the release this serving side names for
// it, as the 1.x page shell filled it in. The committed page keeps both
// open: what it cannot read it shows as unread, never guessed (hard rule 4).
//
// The annex's live stream is passed on as it comes (P6), and a reset may
// ask this side to stand in for an annex out of reach or refusing its
// stream for a while (`cut` below), as the stream's scenarios need.

import { spawn } from "node:child_process";
import fs from "node:fs";
import http from "node:http";
import os from "node:os";
import path from "node:path";
import { fileURLToPath } from "node:url";

const ROOT = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "..", "..", "..");
const VIEW = path.join(ROOT, "dist", "view");
const TYPES = { ".html": "text/html", ".js": "text/javascript", ".css": "text/css" };

// The sample's release, a fact of this serving side alone: the fixture
// program names no release, and the view reads none and never writes the
// foot (the page says so). This constant is what names the foot when the
// fixture serves the page, as the 1.x shell filled it in; the prototype's
// foot names the same (prototype/index.html), because its world is the
// one the sample describes.
const SAMPLE_RELEASE = "0.36.1";

if (!fs.existsSync(path.join(VIEW, "index.html"))) {
  console.error("the fixture: build the room plugin first (npm run build in plugin/room)");
  process.exit(1);
}

/** Says what ended the run and ends it failed. @param {string} message */
function refuse(message) {
  console.error("the fixture: " + message);
  process.exit(1);
}

/** The `tehas-obeya` binary the gate or CI built; never built here. */
function binary() {
  if (!process.env.OBEYA_BIN) {
    refuse("OBEYA_BIN must name the built tehas-obeya the tests run against (scripts/gate.sh and CI do); nothing is built at test time");
  }
  return process.env.OBEYA_BIN;
}

/** Folders and programs of this run, each ended when the process ends. */
const scratchDirs = [];
const children = [];

function scratch(what) {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), "obeya-" + what + "-"));
  scratchDirs.push(dir);
  return dir;
}

let stopping = false;
/** Ends the programs and removes the scratch folders; safe to call twice. */
function stop() {
  if (stopping) return;
  stopping = true;
  for (const child of children) {
    try {
      child.kill();
    } catch {
      /* already gone */
    }
  }
  for (const dir of scratchDirs) fs.rmSync(dir, { recursive: true, force: true });
}
process.on("exit", stop);
for (const signal of ["SIGTERM", "SIGINT", "SIGHUP"]) {
  process.on(signal, () => {
    stop();
    process.exit(0);
  });
}
// The process that started this one may be killed outright, by a timeout
// or a signal it could not pass on, and so never end this one: when it is
// gone, this process ends too, and its program with it, rather than serve
// on with no one to stop it. The starter names itself in
// OBEYA_SERVE_PARENT (the kit's config and the tests do), because a
// starter killed while this process boots is gone before it could be
// looked at: the parent read here would already be whoever adopted it.
// Without the setting the parent at start is the starter, and a parent of
// 1 at start is a starter already gone.
const NAMED = Number(process.env.OBEYA_SERVE_PARENT) || 0;
const PARENT = process.ppid;

/** Whether a process is there to signal. @param {number} pid */
function alive(pid) {
  try {
    process.kill(pid, 0);
    return true;
  } catch (e) {
    return /** @type {NodeJS.ErrnoException} */ (e).code === "EPERM";
  }
}

/** Whether the process that started this one is gone. */
function starterGone() {
  if (process.ppid !== PARENT) return true;
  return NAMED > 0 ? !alive(NAMED) : PARENT === 1;
}

if (starterGone()) refuse("the process that started it is gone, so it ends before it starts a program");
setInterval(() => {
  if (starterGone()) {
    stop();
    process.exit(0);
  }
}, 250).unref();

/**
 * Runs `bin` with `args` and resolves once its stderr has a line matching
 * `ready`, with that match. The program ends when this process does.
 * @param {string} bin @param {string[]} args @param {RegExp} ready
 * @returns {Promise<RegExpMatchArray>}
 */
function run(bin, args, ready) {
  const child = spawn(bin, args, { stdio: ["ignore", "inherit", "pipe"] });
  children.push(child);
  return new Promise((done, failWith) => {
    let said = "";
    child.stderr.setEncoding("utf8");
    child.stderr.on("data", (s) => {
      said += s;
      const m = said.match(ready);
      if (m) { done(m); child.stderr.removeAllListeners("data"); child.stderr.resume(); }
    });
    child.on("error", (e) => failWith(new Error(bin + " would not start: " + e.message)));
    child.on("exit", (code) => failWith(new Error("tehas-obeya ended (" + code + "): " + said.trim())));
  });
}

/** Starts the fixture and resolves with its base address. */
async function startFixture() {
  const m = await run(binary(), ["serve", "--fixture", "--state", path.join(scratch("fixture"), "state"), "--listen", "127.0.0.1:0"],
    /the fixture serves (http:\/\/[^/\s]+)/);
  return m[1];
}

const FIXTURE = startFixture().catch((e) => {
  stop();
  refuse(e.message);
});

/**
 * The annex this side stands in for, out of reach or refusing its stream,
 * as the last reset asked (`{"annex": {"after": ms, "for": ms, "as":
 * "down" | "refused"}}`, a key the program passes over): from `after` ms
 * past the reset, for `for` ms or for good, the streams open then are cut
 * and the program is not asked. "down" answers every /api call 502, the
 * serving side's own outcome for a program out of reach; "refused"
 * answers the stream alone 403, the annex's refusal of a read, and the
 * rest as before. A reset without it ends any such time.
 * @type {{ from: number, until: number, as: string, timer: ReturnType<typeof setTimeout> } | null}
 */
let cut = null;
/** The event streams open now, each a response this side is passing on. */
const streams = new Set();

/** Reads the reset's ask for the annex's time out of reach or refusing. @param {string} body */
function cutFrom(body) {
  if (cut) clearTimeout(cut.timer);
  cut = null;
  let a = null;
  try {
    a = JSON.parse(body || "null")?.annex ?? null;
  } catch {
    a = null;
  }
  if (!a || (a.as !== "down" && a.as !== "refused")) return;
  const from = Date.now() + Math.max(0, Number(a.after) || 0);
  const until = Number(a.for) > 0 ? from + Number(a.for) : Infinity;
  const timer = setTimeout(() => {
    for (const res of [...streams]) res.destroy();
  }, from - Date.now());
  cut = { from, until, as: a.as, timer };
}

/** What this side answers for the annex now, or null when the program is asked. @param {string} pathname */
function cutAnswer(pathname) {
  const now = Date.now();
  if (!cut || now < cut.from || now >= cut.until) return null;
  if (cut.as === "down") return { status: 502, type: "text/plain", text: "the fixture would not answer: the annex is out of reach" };
  if (/\/live$/.test(pathname)) return { status: 403, type: "application/json", text: JSON.stringify({ error: "You may not read this factory's live updates." }) };
  return null;
}

/**
 * Forwards one call to the program and answers this server's caller with
 * what came back. `address` is the whole address it was called on, query
 * included: a search or a paging ask arrives whole. `origin` names the
 * address the program expects to hear. `heard`, when given, is told the
 * program's status before its caller is answered.
 * @param {string} base @param {import("node:http").IncomingMessage} req
 * @param {import("node:http").ServerResponse} res @param {string} address @param {string} [body]
 * @param {(status: number) => void} [heard]
 */
function forward(base, req, res, address, body, heard) {
  const at = new URL(base);
  const send = http.request({
    hostname: at.hostname,
    port: at.port,
    path: address,
    method: req.method,
    headers: {
      host: at.host,
      origin: base,
      ...(req.headers["content-type"] ? { "content-type": req.headers["content-type"] } : {}),
      ...(body === undefined ? {} : { "content-length": String(Buffer.byteLength(body)) }),
    },
  }, (up) => {
    // A stream is passed on as it comes, not kept to its end: the annex's
    // live stream stays open for minutes. Its caller going ends it.
    if (String(up.headers["content-type"] || "").startsWith("text/event-stream")) {
      res.writeHead(up.statusCode || 502, { "content-type": up.headers["content-type"], "cache-control": "no-store" });
      streams.add(res);
      res.on("close", () => {
        streams.delete(res);
        send.destroy();
      });
      up.pipe(res);
      return;
    }
    const chunks = [];
    up.on("data", (c) => chunks.push(c));
    up.on("end", () => {
      heard?.(up.statusCode || 502);
      res.writeHead(up.statusCode || 502, { "content-type": up.headers["content-type"] || "application/json" });
      res.end(Buffer.concat(chunks));
    });
  });
  send.on("error", (e) => {
    res.writeHead(502).end("the fixture would not answer: " + e.message);
  });
  if (body !== undefined) send.end(body);
  else if (req.method !== "GET" && req.method !== "HEAD") req.pipe(send);
  else send.end();
}

/**
 * The bytes of one served file. The page carries its base and its release,
 * both named by this side and not by the committed page: the base is where
 * it is served from, the release is this serving side's own fact (the
 * header says why).
 * @param {string} file
 */
function pageText(file) {
  const text = fs.readFileSync(path.join(VIEW, file), "utf8");
  if (file !== "index.html") return text;
  return text
    .replace("<head>", '<head>\n<base href="/app/">')
    .replace('<footer class="foot slim">unread</footer>', '<footer class="foot slim">tehas industry v' + SAMPLE_RELEASE + "</footer>");
}

const server = http.createServer((req, res) => {
  const { pathname, search } = new URL(req.url, "http://localhost");
  // What the branch below checks is what goes out: the address as this
  // parser settled it, not the bytes it was handed before the settling.
  const settled = pathname + search;
  const asked = () => FIXTURE.then((base) => {
    if (pathname === "/fixture/reset") {
      // A reset is a POST alone, and its ask for the annex's time is
      // taken only once the program has taken the reset.
      if (req.method !== "POST") return res.writeHead(405, { allow: "POST" }).end();
      let body = "";
      req.on("data", (c) => (body += c));
      req.on("end", () => {
        forward(base, req, res, settled, body, (status) => {
          if (status >= 200 && status < 300) cutFrom(body);
        });
      });
      return;
    }
    if (!pathname.startsWith("/api/")) return res.writeHead(404).end();
    const instead = cutAnswer(pathname);
    if (instead) return res.writeHead(instead.status, { "content-type": instead.type }).end(instead.text);
    forward(base, req, res, settled);
  });
  if (pathname === "/fixture/reset" || pathname.startsWith("/api/")) {
    asked().catch((e) => res.writeHead(502).end(e.message));
    return;
  }
  if (req.method !== "GET") return res.writeHead(405).end();
  if (pathname !== "/app" && !pathname.startsWith("/app/")) return res.writeHead(404).end();
  // Any address under /app is the view's own route, read under its base
  // (route.ts); a file of the view is what the page loads.
  const name = pathname.slice("/app/".length);
  const file = /^[a-z0-9.]+\.(html|js|css)$/.test(name) && fs.existsSync(path.join(VIEW, name)) ? name : "index.html";
  res.writeHead(200, { "content-type": TYPES[path.extname(file)] + "; charset=utf-8" });
  res.end(pageText(file));
});

server.listen(0, "127.0.0.1", () => {
  console.error("the fixture serves http://127.0.0.1:" + server.address().port + "/app/");
});
