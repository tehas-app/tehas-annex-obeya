// What the laws of the room's forms are run in: a page that frames the room
// as each host of it does, an annex of one ticket that keeps what it was
// asked, and the bare pages the browser's own way is read from. It is served
// on 127.0.0.1 alone and fetches nothing. Not a test of its own.
import { existsSync, readFileSync } from "node:fs";
import { createServer } from "node:http";
import { extname, join } from "node:path";

const ROOM = new URL("../", import.meta.url).pathname;
const VIEW = join(ROOM, "dist", "view");
const TYPES = { ".html": "text/html", ".js": "text/javascript", ".css": "text/css" };

/**
 * The frames. The sandbox is the host element's own word (SANDBOX of
 * tehas-factory's host/fun/kit/plugin-view.js, which the page below reads
 * from the vendored copy); industry v2.2.3 and v2.3 draw that
 * element, unchanged between them, in their view.html. The policy is what
 * each sends with every file of a view, by its fn policy, for a plugin
 * without modules (crates/workshop/src/web/annex_view.rs).
 * The last two are the counter-checks: a frame that allows forms, and no
 * sandbox and no policy at all.
 */
export const FRAMES = {
  "industry v2.2.3": { policy: (own, host) => `default-src 'self'; connect-src 'none'; frame-ancestors ${host}` },
  "industry v2.3": { policy: (own, host) => `default-src 'self' ${own}; connect-src 'none'; frame-ancestors ${host}; form-action 'none'; base-uri 'none'` },
  "a frame that allows forms": { sandbox: "allow-scripts allow-forms", policy: (own, host) => `default-src 'self' ${own}; connect-src 'none'; frame-ancestors ${host}; form-action 'none'; base-uri 'none'` },
  "no sandbox": { sandbox: null, policy: () => null },
};

const CHAT = { cid: "tk443aaaa", helper: "Käenkaali", title: "Ticket page shows who asked", kind: "ticket", ticket: 443, draft: "none", filed: null, joined: false, pinned: false, unread: null, busy: false, waiting: false, at: 1798271692634, version: 1 };
const FRESH = { ...CHAT, cid: "new2aaaaa", helper: "Apila", title: null, kind: "wizard", ticket: null };
const TICKET = { n: 443, title: CHAT.title, url: "https://example.com/acme/acme-web/issues/443", author: "bea", stage: "stop", kind: "question", says: "Waiting on an answer", urgent: false, frozen: false, pinned: false, epic: null, isEpic: false, parts: [], release: "backlog", hold: null, asked: false, tryIt: null, labels: [], pulls: [] };
const SEEN = {
  factory: "acme-web", issue: 443, title: CHAT.title, url: TICKET.url, you: "alice", managed: true, state: { kind: "question", says: "Waiting on an answer", tone: "ask" }, lock: null, waits: null, stop: null,
  question: { answers: [{ label: "Update this issue", choice: "update" }], why: null },
  actions: [{ kind: "hold", text: "Hold", enabled: true, why: null }, { kind: "close", text: "Close", enabled: true, why: null, reasons: ["completed", "not_planned", "duplicate"] }, { kind: "reply", text: "Reply to the planner", enabled: true, why: null }],
  chat: [], logbook: [], assistant: { on: false, thinking: false }, progress: null, text: "What it is.", walk: { may_withdraw: false, may_change: true }, millwright: { ask: null, acts: [] }, changes_unread: false, pending: null, tryIt: null, stage: "stop", frozen: false,
};
/** The ticket's view, as the annex gives it. */
export const VIEW_OF_443 = SEEN;
const STATE = { login: "alice", factory: "acme-web", attachments: true, canFile: true, experimental: true, readable: true, chats: [CHAT], pins: [], anchors: { tasks: false, milestones: false }, recent: [], toured: true, needs: [], commands: [{ name: "commands", text: "See and manage commands", by: null, cid: null, shared: false, builtin: true }] };

/** What the annex answers; what was said in the chat is kept in `lines`, and `busy` says that its helper works. @param {string} method @param {string} path under the factory's scope */
function answer(method, path, body, seq, { lines, busy, needs }) {
  const ok = (b) => ({ status: 200, body: b });
  const p = path.split("?")[0];
  if (p === "state") return ok({ ...STATE, needs });
  if (p === "tickets") return ok({ tickets: [TICKET], left_out: [], places_unread: false });
  if (p === "releases") return ok({ slots: [] });
  if (method === "POST" && p === "chats") return ok({ chat: FRESH });
  if (p === "t/443") return ok({ chat: CHAT, lines, busy });
  if (p === "t/443/view") return ok(SEEN);
  if (p === "t/443/debug") return ok({ title: "", capped: false, report: { can: true, repo: "acme/reports", private: true }, text: "What happened.", flow: "What happened.", markdown: "What happened.", jsonl: "{}" });
  if (p === "t/443/comment") return ok({ url: TICKET.url + "#new" });
  if (p === "t/443/act") return ok({ said: "Done.", view: SEEN });
  if (p === "t/443/report") return ok({ number: 7, url: "https://example.com/acme/reports/issues/7", repo: "acme/reports" });
  if (p === "commands") return ok({ command: { ...body, by: "alice", cid: null, builtin: false } });
  if (/^chats\/[^/]+\/say$/.test(p)) {
    lines.push({ seq, at: 1798271692706, who: "person", text: body.text });
    return ok({ line: lines.at(-1), version: body.version + 1 });
  }
  if (/^chats\/[^/]+$/.test(p)) return ok({ chat: p.endsWith(CHAT.cid) ? CHAT : FRESH, lines, busy });
  return { status: 404, body: { error: "Not found." } };
}

/** The page around the room: the element's frame and handshake, and a relay to the annex above. */
const HOST = (frame, room) => `<!doctype html><meta charset="utf-8"><meta name="viewport" content="width=device-width, initial-scale=1"><title>host</title><link rel="stylesheet" href="/host.css"><script type="module">
import { SANDBOX } from "/plugin-view.js";
const said = ${JSON.stringify(frame.sandbox === undefined ? "the element's" : frame.sandbox)};
const f = document.createElement("iframe");
if (said !== null) f.setAttribute("sandbox", said === "the element's" ? SANDBOX : said);
f.setAttribute("referrerpolicy", "no-referrer");
f.addEventListener("load", () => {
  const { port1, port2 } = new MessageChannel();
  port1.onmessage = async ({ data: m }) => {
    if (m.type === "ready") {
      port1.postMessage({ type: "context", v: 1, part: "acme-web", view: "room", theme: "light", locale: "en-GB", protocol: 1, framed: null });
      port1.postMessage({ type: "output", v: 1, run: null, files: [], next: "n1" });
    }
    if (m.type === "request") {
      const r = await (await fetch("/ask" + location.search, { method: "POST", body: JSON.stringify(m) })).json();
      port1.postMessage({ type: "response", v: 1, id: m.id, status: r.status, body: r.body });
    }
  };
  f.contentWindow.postMessage({ type: "port", v: 1 }, "*", [port2]);
});
f.src = ${JSON.stringify(room)};
document.body.append(f);
</script><body></body>`;

/** A page with nothing of the room, to read from it what the browser itself does. */
const BARE = "<!doctype html><meta charset=\"utf-8\"><title>bare</title><body></body>";

/**
 * Serves the pages. `given` is the address of a room served elsewhere (its
 * index.html), else the built view is served here under the frame's policy.
 * @param {string | undefined} given
 */
export async function serveWorld(given) {
  /** The rooms open, each with its frame and what it asked for but for its reads. */
  const rooms = [];
  let seq = 10;
  let own = "";
  let host = "";
  const send = (res, status, type, body, more = {}) => res.writeHead(status, { "content-type": type + "; charset=utf-8", "cache-control": "no-store", ...more }).end(body);
  const listen = (fn) => new Promise((done) => {
    const s = createServer(fn);
    s.listen(0, "127.0.0.1", () => done(s));
  });
  // The view's site, an origin of its own as it is beside industry.
  const view = await listen((req, res) => {
    const [, id, name = ""] = new URL(req.url, "http://x").pathname.split("/");
    const file = join(VIEW, name);
    if (!rooms[id] || !/^[a-z0-9.]+$/.test(name) || !existsSync(file)) return send(res, 404, "text/plain", "Not found.");
    const policy = rooms[id].frame.policy(own, host);
    send(res, 200, TYPES[extname(name)], readFileSync(file), { "access-control-allow-origin": "*", ...(policy ? { "content-security-policy": policy } : {}) });
  });
  own = "http://127.0.0.1:" + view.address().port;
  const page = await listen((req, res) => {
    const { pathname, search } = new URL(req.url, "http://x");
    const id = search.slice(1);
    if (pathname === "/host") return send(res, 200, "text/html", HOST(rooms[id].frame, (given ?? `${own}/${id}/index.html`) + rooms[id].place));
    if (pathname === "/host.css") return send(res, 200, "text/css", "html,body{margin:0;height:100%;overflow:hidden}iframe{border:0;display:block;width:100%;height:100%}");
    if (pathname === "/plugin-view.js") return send(res, 200, "text/javascript", readFileSync(join(ROOM, "vendor/tehas/host/fun/kit/plugin-view.js")));
    if (pathname === "/bare") return send(res, 200, "text/html", BARE);
    if (pathname === "/prototype") return send(res, 200, "text/html", readFileSync(join(ROOM, "prototype/index.html")));
    if (pathname !== "/ask") return send(res, 404, "text/plain", "Not found.");
    let text = "";
    req.on("data", (c) => (text += c));
    req.on("end", () => {
      const { method, path, body } = JSON.parse(text);
      rooms[id].at = Date.now();
      if (method === "GET") rooms[id].reads++;
      if (method !== "GET" && !/\/read$/.test(path)) rooms[id].asked.push([method, path, body]);
      const made = answer(method, path.replace(/^f\/acme-web\//, ""), body, ++seq, rooms[id]);
      // A write takes its time, so that a second press finds the first on its way.
      setTimeout(() => send(res, 200, "application/json", JSON.stringify(made)), method === "GET" ? 0 : 150);
    });
  });
  host = "http://127.0.0.1:" + page.address().port;
  return {
    host,
    /** A room in the frame `name`: the address of the page around it, and what it has asked. `place` is the fragment the host puts on the frame's address, none for the room's front. @param {keyof typeof FRAMES} name @param {string} [place] */
    room(name, place = "") {
      const asked = [];
      const room = { frame: FRAMES[name], place, asked, lines: [], busy: false, needs: [], reads: 0, at: Date.now() };
      const id = rooms.push(room) - 1;
      return { url: `${host}/host?${id}`, asked, /** The room as the annex has it: its lines, whether its helper works, and what needs the person. */ kept: room, /** How long the room has asked nothing (ms). */ quiet: () => Date.now() - room.at };
    },
    close: () => [view, page].forEach((s) => (s.closeAllConnections(), s.close())),
  };
}
