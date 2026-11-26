// Signing in to the built Obeya, end to end (the spec, section 4): the real
// program, not the fixture, with its config, secrets and key, against a
// stand-in for industry served here over HTTP. The page is the server's
// shell in jsdom with the page's modules imported in Node, as in
// driver-built.js (page.js); the landing site's pop-up is stood in for by
// the window the page opens and the message it would post.
//
// Run: node signin-built.js (npm run test:built runs it after the
// scenarios). OBEYA_BIN names a binary to use instead of building one.
// Exits 1 on any failure.

import crypto from "node:crypto";
import fs from "node:fs";
import http from "node:http";
import net from "node:net";
import path from "node:path";
import { JSDOM, VirtualConsole } from "jsdom";
import { until, untilAsync } from "./poll.js";
import { binary, scratch, run } from "./serve-built.js";
import { fetchHere as fetch, pageFor, shut } from "./page.js";

const fails = [];
const check = (what, ok) => { console.log((ok ? "ok   " : "FAIL ") + what); if (!ok) fails.push(what); };
const b64url = (b) => Buffer.from(b).toString("base64url");

/** A port no one listens on now. */
const freePort = () => new Promise((done) => {
  const s = net.createServer().listen(0, "127.0.0.1", () => { const p = s.address().port; s.close(() => done(p)); });
});

// ---- A stand-in for industry ----
// It keeps to the routes Obeya asks (the spec, section 7) and checks what
// industry would: Obeya's key on every call, the landing site as Host, the
// verifier against the challenge the pop-up was opened with, and the
// person's session on the person's calls.

const key = crypto.randomBytes(24).toString("hex");
const industryPort = await freePort();
const landing = "http://127.0.0.1:" + industryPort;
const seen = { take: [], who: [], session: [], keyless: 0, wrongHost: 0, signout: 0 };
let challenge = null;
const SESSION = "frame-" + crypto.randomBytes(8).toString("hex");
const ticket = (n, title, kind) => ({
  issue: n, title, url: "https://example.com/acme/acme-web/issues/" + n, author: "alice", createdAt: "2026-11-01T09:00:00Z",
  state: { kind, says: "", tone: "info" }, hold: null, waits: null, epic: null, isEpic: false, parts: [],
  release: null, queue: null, place: null, labels: [], urgent: false, pinned: false, asked: false,
  pulls: [], preview: null,
});
const industry = http.createServer((req, res) => {
  const send = (status, body) => { res.writeHead(status, { "content-type": "application/json" }); res.end(JSON.stringify(body)); };
  let raw = "";
  req.on("data", (c) => { raw += c; });
  req.on("end", () => {
    if (req.headers["x-industry-obeya"] !== key) { seen.keyless++; return send(401, { error: "no key" }); }
    if (req.headers.host !== "127.0.0.1:" + industryPort) { seen.wrongHost++; return send(404, { error: "not here" }); }
    const url = new URL(req.url, landing);
    const person = req.headers["x-industry-session"] === SESSION;
    if (req.headers["x-industry-session"]) seen.session.push(url.pathname);
    if (req.method === "POST" && url.pathname === "/obeya/take") {
      const body = JSON.parse(raw || "{}");
      seen.take.push(body);
      const fits = typeof body.verifier === "string" && b64url(crypto.createHash("sha256").update(body.verifier).digest()) === challenge;
      return body.code === "code-1" && fits ? send(200, { session: SESSION }) : send(401, { error: "That sign-in has ended." });
    }
    if (!person) return send(401, { error: "Sign in again." });
    if (req.method === "GET" && url.pathname === "/obeya/who") {
      seen.who.push(url.search);
      return send(200, { login: "alice", can_read: true, can_file: true, visibility: "private", allowed: true });
    }
    if (req.method === "POST" && url.pathname === "/obeya/signout") { seen.signout++; return send(200, { signed_out: true }); }
    if (req.method === "GET" && url.pathname === "/obeya/f/acme-web/tickets") {
      return send(200, { factory: "acme-web", managed: true, generatedAt: "2026-11-18T12:00:00Z", age: 0,
        tickets: [ticket(431, "Faster first load of the board", "running"), ticket(432, "Keyboard shortcuts", "queued")] });
    }
    if (req.method === "GET" && url.pathname === "/obeya/f/acme-web/releases") return send(200, { error: "The releases are not made yet." });
    if (req.method === "GET" && url.pathname === "/obeya/f/acme-web/events") {
      res.writeHead(200, { "content-type": "text/event-stream" });
      res.write(": keep\n\n");
      const t = setInterval(() => res.write(": keep\n\n"), 5000);
      req.on("close", () => clearInterval(t));
      return;
    }
    send(404, { error: "not here" });
  });
});
await new Promise((r) => industry.listen(industryPort, "127.0.0.1", r));

// ---- Obeya, as industry would start it ----

const obeyaPort = await freePort();
const OBEYA = "http://127.0.0.1:" + obeyaPort;
const dir = scratch("signin");
fs.mkdirSync(path.join(dir, "secrets"), { mode: 0o700 });
fs.writeFileSync(path.join(dir, "secrets", "INDUSTRY_GATEWAY_KEY_MILLWRIGHT"), crypto.randomBytes(24).toString("hex"), { mode: 0o600 });
fs.writeFileSync(path.join(dir, "config.json"), JSON.stringify({
  obeya: { listen: "127.0.0.1:" + obeyaPort, url: OBEYA, model: "stand-in", pool: "obeya",
    limits: { messages_per_10_minutes: 30, tokens_per_person_per_day: 2000000 }, attachments: false, memory: "local" },
  gateway_url: "http://127.0.0.1:9",
  workshop: { url: landing, landing },
  industry_version: "0.36.1",
  factories: { "acme-web": { dashboard: null } },
}));
const bin = binary();
run(bin, ["serve", "--config", path.join(dir, "config.json"), "--state", path.join(dir, "state"), "--secrets", path.join(dir, "secrets")],
  /$^/, { ...process.env, INDUSTRY_OBEYA_KEY: key }).catch((e) => { console.error(e.message); process.exit(1); });
// Up once it answers its health; the poll's deadline, not a count of tries.
await untilAsync(async () => { try { return (await fetch(OBEYA + "/health")).ok; } catch (_) { return false; /* not up yet */ } });

// ---- The page, in jsdom, with a browser's cookie and origin ----

let cookie = "";
const setCookies = [];
/** The page's calls still out, for a check that a message started none. */
let out = 0;
const get = async (url, init = {}) => {
  const headers = { ...(init.headers || {}), origin: OBEYA };
  if (cookie) headers.cookie = cookie;
  out++;
  try {
    const r = await fetch(new URL(url, OBEYA), { ...init, headers });
    const set = r.headers.get("set-cookie");
    if (set) { setCookies.push(set); cookie = set.split(";")[0]; if (/=;|=$/.test(cookie)) cookie = ""; }
    return r;
  } finally { out--; }
};
const errors = [];
// The driver's copy sink, kept for parity so the execCommand stand-in is
// word for word its own. The sign-in checks read no copies.
const copied = [];
let dom = null, page = null, opened = null;
const popup = { closed: false, close() { this.closed = true; } };
async function open(url) {
  if (page) page.stop();
  if (dom) shut(dom.window);
  const vc = new VirtualConsole();
  vc.on("jsdomError", (e) => errors.push(e.message));
  dom = new JSDOM(await (await get(url)).text(), {
    pretendToBeVisual: true, url, virtualConsole: vc,
    beforeParse(w) {
      w.HTMLDialogElement.prototype.showModal = function () { this.open = true; };
      w.HTMLDialogElement.prototype.close = function () { this.open = false; this.dispatchEvent(new w.Event("close")); };
      w.matchMedia = () => ({ matches: false, addEventListener() {} });
      w.Element.prototype.scrollIntoView = function () {};
      // No layout here, so nothing to observe.
      w.ResizeObserver = class { observe() {} unobserve() {} disconnect() {} };
      w.Element.prototype.animate = function () { const a = { onfinish: null, cancel() {} }; setTimeout(() => a.onfinish && a.onfinish(), 10); return a; };
      w.document.execCommand = (cmd) => {
        const f = w.document.querySelector("textarea.obeya-copy-field[readonly]");
        if (cmd === "copy" && f) copied.push(f.value);
        return cmd === "copy";
      };
      w.open = (u, name) => { opened = { url: u, name }; return popup; };
    },
  });
  page = (await pageFor(dom.window, get)).start({ window: dom.window, document: dom.window.document, fetch: get });
  // Drawn once it has read its state, or found it must ask for a sign-in.
  await until(() => dom.window.document.body.getAttribute("aria-busy") === "false");
}
/** The message the landing site's pop-up posts. */
function post(origin, source, data) {
  const e = new dom.window.Event("message");
  Object.defineProperties(e, { origin: { value: origin }, source: { value: source }, data: { value: data } });
  dom.window.dispatchEvent(e);
}
const d = () => dom.window.document;
const signInButton = () => [...d().querySelectorAll(".obeya-signed-out button")].find((b) => b.textContent === "Sign in");

try {
  await open(OBEYA + "/f/acme-web/t/431");
  const card = await until(() => signInButton() && d().querySelector(".obeya-signed-out"));
  check("with no session the page asks for a sign-in", !!card && /Sign in to carry on/.test(card.textContent) && /Your chats are kept/.test(card.textContent) && !!signInButton());
  check("it says that its chats are kept once", !!card && card.textContent.split("Your chats are kept").length === 2);
  check("the sign-in card carries the tehas wordmark", !!card && !!card.querySelector(".obeya-signed-out-mark.obeya-wordmark"));
  check("the page keeps its address", dom.window.location.pathname === "/f/acme-web/t/431");

  signInButton().click();
  await until(() => opened);
  const asked = opened && new URL(opened.url);
  challenge = asked && asked.searchParams.get("challenge");
  check("the landing site's sign-in opens in a pop-up", !!asked && asked.origin === landing && asked.pathname === "/auth/frame" && opened.name === "obeya-sign-in");
  check("it names Obeya's origin and a challenge", !!asked && asked.searchParams.get("origin") === OBEYA && /^[A-Za-z0-9_-]{43}$/.test(challenge || ""));

  post("http://127.0.0.1:1", popup, { code: "code-1" });
  post(landing, {}, { code: "code-1" });
  // A code taken would be a call from the page: it starts within a task of
  // the message, and is answered before the page has nothing out.
  await new Promise((r) => setTimeout(r, 0));
  check("the page's calls after the messages are answered", await until(() => out === 0));
  check("a code from another origin or window is not taken", seen.take.length === 0);

  post(landing, popup, { code: "code-1" });
  await until(() => seen.take.length && !d().querySelector(".obeya-signed-out") && /#431/.test(d().querySelector("#obeya-topic")?.textContent || ""));
  check("the code is traded once, with the verifier of the challenge", seen.take.length === 1);
  const set = setCookies.find((s) => s.startsWith("obeya_session="));
  check("Obeya keeps its own session in an HttpOnly cookie", !!set && /HttpOnly/i.test(set) && /SameSite=Lax/i.test(set) && /Path=\//.test(set));
  check("the view comes back, signed in", !d().querySelector(".obeya-signed-out") && /#431/.test(d().querySelector("#obeya-topic").textContent));
  check("Obeya asks industry who may read the factory, as the person", seen.who.some((q) => q === "?factory=acme-web") && seen.session.includes("/obeya/f/acme-web/tickets"));
  check("every call carried the key and the landing site's host", seen.keyless === 0 && seen.wrongHost === 0);

  await open(OBEYA + "/f/acme-web/");
  check("a reload keeps the session", await until(() => !d().querySelector(".obeya-signed-out") && /, @alice\.$/.test(d().querySelector(".obeya-hello h1").textContent)));
  check("the foot names industry's release", d().querySelector("body > .foot").textContent === "tehas industry v0.36.1");

  const left = await get("/api/signout", { method: "POST", headers: { "content-type": "application/json" }, body: "{}" });
  check("signing out ends industry's session too", left.status === 200 && seen.signout === 1);
  const after = await get("/api/f/acme-web/state");
  const said = await after.json();
  check("after it the page's calls ask for a sign-in", after.status === 401 && said.sign_in === true);

  // Signed in again partway through: /state answers as it did before the
  // session ended, and the page still comes back.
  check("the open page asks for a sign-in once its session ends", !!(await until(() => signInButton())));
  opened = null;
  signInButton().click();
  await until(() => opened);
  challenge = new URL(opened.url).searchParams.get("challenge");
  post(landing, popup, { code: "code-1" });
  check("signed in again, the page comes back with the same state", !!(await until(() => seen.take.length === 2 && !d().querySelector(".obeya-signed-out")
    && d().body.getAttribute("aria-busy") === "false" && /, @alice\.$/.test(d().querySelector(".obeya-hello h1")?.textContent || ""))));
  check("nothing went wrong on the page", errors.length === 0);
  for (const e of errors) console.log("       page error: " + e);
} catch (e) {
  check("threw: " + e.message, false);
} finally {
  if (page) page.stop();
  if (dom) shut(dom.window);
  industry.closeAllConnections();
  industry.close();
}
console.log(fails.length ? "\n" + fails.length + " sign-in checks failed" : "\nsigning in works end to end");
process.exit(fails.length ? 1 : 0);
