// The page's controller: it reads the person's state and the live stream
// into the store, turns what the islands say into calls to Obeya's server
// and into addresses, and keeps the dialogs and the address in step with
// what is on screen (the spec, sections 3 and 12). A press is drawn from
// the server's answer, never from a guess; only the person's own message
// shows at once. What the first view does not need, the views over the
// chat, the menus, the dialogs and their calls, loads on first use. The
// islands are tehas kit islands drawn in Solid (kit/); they read the page
// store and say what happened by events, which this hears.
import { button, el, face, use } from "./obeya-kit.js";
import { client, why } from "./obeya-api.js";
import { follow } from "./obeya-live.js";
import { CHAT_ID, at, href, order } from "./obeya-route.js";
import { DOWN, chatTitle } from "./obeya-text.js";
import { ticketOf } from "./obeya-store.js";
import { blank, usePage } from "./obeya-page.state.js";
import "./obeya-topbar.js";
import "./obeya-side.js";
import "./obeya-chat.js";

/** @typedef {import("./obeya-store.js").State} State */
/** @typedef {import("./obeya-route.js").Route} Route */
/** @typedef {"push" | "replace"} Mode */

/** The islands loaded on first use, by the part of the state that shows them. */
const LATER = {
  mega: () => import("./obeya-mega.js"),
  dock: () => import("./obeya-dock.js"),
  search: () => import("./obeya-search.js"),
  account: () => import("./obeya-account.js"),
  ticket: () => import("./obeya-ticket.js"),
  milestones: () => import("./obeya-board.js"),
  commands: () => import("./obeya-commands.js"),
  list: () => import("./obeya-list.js"),
};
const acts = () => import("./obeya-acts.js");

/**
 * @param {{ window: Window & typeof globalThis, document: Document, fetch: import("./obeya-api.js").Fetch }} deps
 * @returns {{ stop: () => void }}
 */
function start({ window: w, document: d, fetch }) {
  use(d);
  const body = d.body, f = body.dataset.obeyaFactory || "", base = "/f/" + f, landing = body.dataset.obeyaLanding || "";
  const api = "/api/f/" + f;
  /** @type {State} */
  const init = { ...blank(), factory: f, base, version: body.dataset.obeyaVersion || "", attachments: body.dataset.obeyaAttachments === "true" };
  // The page store holds the state. Its writes land on the next microtask;
  // until then the controller reads what it wrote from `pending`, so a read
  // right after a write sees it, as the islands will once it lands. Every
  // write is of whole top-level parts.
  const page = usePage();
  /** @type {Partial<State> | null} */
  let pending = null;
  /** @returns {State} */
  const S = () => (pending ? { ...page.state, ...pending } : page.state);
  /** @param {Partial<State>} p */
  const set = (p) => {
    if (!alive) return;
    page.actions.patch(p);
    if (pending) Object.assign(pending, p);
    else {
      pending = { ...p };
      // After the store's own commit, queued by the write above.
      queueMicrotask(() => { pending = null; if (alive) landed(); });
    }
  };
  const store = {
    /** @param {string} key @param {boolean} on */
    busy(key, on) {
      const b = { ...S().busy };
      if (on) b[key] = true; else delete b[key];
      set({ busy: b });
    },
  };
  /** @param {Partial<import("./obeya-store.js").Open>} p */
  const setCur = (p) => set({ cur: { ...S().cur, ...p } });
  let alive = true, endLive = () => {}, applying = false, searchTimer = 0;
  set(init);
  const call = client(fetch, () => signedOut(""));
  /** @param {number} ms */
  const wait = (ms) => new Promise((r) => { w.setTimeout(r, ms); });
  const toastEl = /** @type {any} */ (d.querySelector("obeya-toast"));
  /** @param {string} text @param {{ label: string, fn: () => void }} [act] */
  const toast = (text, act) => toastEl && toastEl.say(text, act);
  /** @param {string} id */
  const $ = (id) => /** @type {HTMLElement} */ (d.getElementById(id));
  const sheetDlg = /** @type {HTMLDialogElement} */ ($("obeya-sheet")), listDlg = /** @type {HTMLDialogElement} */ ($("obeya-list"));

  // ---- Loading on first use ----
  /** @type {Record<string, Promise<void>>} */
  const loaded = {};
  /** @type {Set<string>} */
  const ready = new Set();
  // A part is ready once its island has drawn.
  /** @param {keyof typeof LATER} name @returns {Promise<void>} */
  const drawn = (name) => new Promise((r) => {
    const e = d.querySelector("obeya-" + (name === "milestones" ? "board" : name)), done = () => !e || e.hasAttribute("data-tehas-mounted");
    if (done()) return r();
    const o = new w.MutationObserver(() => { if (done()) { o.disconnect(); r(); } });
    o.observe(/** @type {Element} */ (e), { attributes: true, attributeFilter: ["data-tehas-mounted"] });
  });
  /** @param {keyof typeof LATER} name */
  const need = (name) => (loaded[name] ||= Promise.all([LATER[name](), hear()]).then(() => drawn(name)).then(() => {
    if (!alive) return;
    ready.add(name);
    busyMarks();
    settle();
  }));
  // A dialog opened before its part loaded focused itself; once the part
  // shows (its stylesheet in), focus goes to the list's filter or the
  // sheet's close, never to a press.
  const settle = () => {
    const late = [...d.querySelectorAll("link[data-obeya-css]")].filter((l) => !(/** @type {HTMLLinkElement} */ (l).sheet));
    for (const l of late) l.addEventListener("load", settle, { once: true });
    if (!late.length) for (const dlg of [sheetDlg, listDlg]) if (dlg.open && d.activeElement === dlg) /** @type {HTMLElement | null} */ (dlg.querySelector(dlg === listDlg ? "input" : ".obeya-close"))?.focus();
  };
  // A dialog whose view has not loaded yet says it is busy.
  const busyMarks = () => {
    const s = S();
    sheetDlg.setAttribute("aria-busy", String(!!s.sheet && !ready.has(s.sheet.kind)));
    listDlg.setAttribute("aria-busy", String(!!s.list && !ready.has("list")));
  };

  // ---- Addresses ----
  /** @returns {Route} */
  function routeNow() {
    const s = S(), c = s.cur, l = s.list;
    const chatRef = c.missing ? c.ref || null : c.n ? { n: c.n } : c.cid ? { cid: c.cid } : null;
    return {
      chat: chatRef, view: s.sheet ? s.sheet.kind : null, plan: !!(s.sheet && (s.sheet.plan || s.sheet.want)), list: l,
      q: l && l.kind === "search" ? s.listQ : s.folded ? "" : s.q, m: c.found,
    };
  }
  /** @param {Mode} mode */
  function write(mode) {
    if (applying || !alive) return;
    const to = base + href(routeNow()), now = w.location.pathname + w.location.search + w.location.hash;
    if (to === now) return;
    try { w.history[mode === "push" ? "pushState" : "replaceState"](null, "", to); } catch (_) { /* no history here */ }
  }

  // ---- Loading ----
  /** @param {any[]} cs */
  const sortChats = (cs) => [...cs].sort((a, b) => b.at - a.at);
  async function loadState() {
    const a = await call("GET", api + "/state"), b = a.body;
    if (a.status === 200) {
      set({ login: b.login, canFile: b.canFile !== false, attachments: !!b.attachments, chats: sortChats(b.chats || []), pins: b.pins || [], anchors: b.anchors || init.anchors,
        recent: b.recent || [], needs: b.needs || [], commands: b.commands || [], readable: b.readable !== false, phase: "ready" });
    } else if (a.status !== 401) set({ phase: "down", error: why(a) });
    return a.status === 200;
  }
  async function loadTickets() {
    const a = await call("GET", api + "/tickets");
    if (a.status === 200) set({ tickets: a.body.tickets || [], readable: true });
    else set({ readable: false });
  }
  async function loadReleases() {
    const a = await call("GET", api + "/releases");
    if (a.status === 200 && a.body.slots) set({ releases: a.body, releasesError: "" });
    else set({ releasesError: a.status === 200 ? a.body.error || "The releases are not made yet." : DOWN });
  }
  /** @param {number} n */
  async function loadView(n) {
    const a = await call("GET", api + "/t/" + n + "/view");
    if (a.status === 200) set({ view: { ...a.body, issue: a.body.issue || n } });
    else if (S().sheet?.kind === "ticket") set({ view: null, down: true });
  }

  // ---- Chats ----
  /** A chat's answer from the server, into the chat in view. @param {any} b @param {number | null} found */
  function takeChat(b, found) {
    const c = b.chat, lines = /** @type {any[]} */ (b.lines || []);
    upsertChat(c);
    const pending = S().cur.lines.filter((l) => !l.seq && !lines.some((x) => x.who === "person" && x.text === l.text && x.seq > (l.after || 0)));
    setCur({ cid: c.cid, n: c.kind !== "wizard" ? c.ticket : null, chat: c, lines: lines.concat(pending), loading: false, missing: false, found });
    if (c.unread) markRead(c.cid);
  }
  /** @param {any} c */
  function upsertChat(c) {
    const s = S(), cs = s.chats.filter((x) => x.cid !== c.cid).concat([c]);
    const pins = c.pinned ? (s.pins.includes(c.cid) ? s.pins : s.pins.concat([c.cid])) : s.pins.filter((p) => p !== c.cid);
    set({ chats: sortChats(cs), pins });
    if (s.cur.cid !== c.cid) return;
    setCur({ chat: c });
    // News in the chat in view is read as it arrives.
    if (c.unread) markRead(c.cid);
  }
  /** @param {string} cid */
  function markRead(cid) {
    const c = S().chats.find((x) => x.cid === cid);
    if (c && c.unread) upsertChat({ ...c, unread: null });
    call("POST", api + "/chats/" + cid + "/read", {});
  }
  /** What is open, and how the address follows it. @param {Partial<import("./obeya-store.js").Open>} cur @param {Mode} mode @param {Partial<State>} [more] */
  function show(cur, mode, more) {
    set({ cur: { cid: null, n: null, chat: null, lines: [], missing: false, loading: false, found: null, ...cur }, view: null, mega: null, sheet: null, list: null, ...more });
    body.classList.remove("obeya-side-open");
    write(mode);
  }
  /** @param {string} cid @param {number | null} [seq] @param {Mode} [mode] */
  async function openChat(cid, seq = null, mode = "push") {
    const c = S().chats.find((x) => x.cid === cid);
    show({ cid, n: c && c.kind !== "wizard" ? c.ticket : null, chat: c || null, loading: true, found: seq }, mode);
    if (!CHAT_ID.test(cid)) return missing({ cid });
    const a = await call("GET", api + "/chats/" + cid);
    if (S().cur.cid !== cid) return;
    if (a.status === 404) return missing({ cid });
    if (a.status !== 200) { setCur({ loading: false }); return toast(why(a)); }
    takeChat(a.body, seq);
    const n = S().cur.n;
    if (n) { write("replace"); loadView(n); }
  }
  /** @param {number} n @param {number | null} [seq] @param {Mode} [mode] */
  async function openTicket(n, seq = null, mode = "push") {
    const s = S(), c = s.chats.find((x) => x.kind !== "wizard" && x.ticket === n);
    show({ cid: c ? c.cid : null, n, chat: c || null, loading: true, found: seq }, mode,
      { view: s.view && s.view.issue === n ? s.view : null, recent: [{ n, at: Date.now() + s.skew }].concat(s.recent.filter((r) => r.n !== n)).slice(0, 50) });
    loadView(n);
    const a = await call("GET", api + "/t/" + n);
    if (S().cur.n !== n) return;
    if (a.status === 404) return missing({ n });
    if (a.status !== 200) { setCur({ loading: false }); return toast(why(a)); }
    takeChat(a.body, seq);
  }
  /** @param {import("./obeya-route.js").ChatRef} ref */
  function missing(ref) { setCur({ missing: true, loading: false, chat: null, cid: null, n: null, lines: [], ref }); write("replace"); }
  /** @param {Mode} [mode] */
  const newChat = (mode = "push") => show({}, mode);
  async function reloadChat() {
    const cid = S().cur.cid;
    if (!cid) return;
    const a = await call("GET", api + "/chats/" + cid);
    if (a.status === 200 && S().cur.cid === cid) takeChat(a.body, S().cur.found);
  }
  /** @param {string} cid */
  function gone(cid) {
    set({ chats: S().chats.filter((c) => c.cid !== cid), pins: S().pins.filter((p) => p !== cid), needs: S().needs.filter((x) => x.cid !== cid) });
    if (S().q) query(S().q, true);
    if (S().cur.cid === cid) newChat("replace");
  }
  // ---- Views over the chat ----
  /** @param {string} kind @param {any} [plan] */
  function openSheet(kind, plan = null) {
    set({ sheet: { kind, plan: null, want: plan === true, save: "idle" }, mega: null });
    write("push");
    if (kind === "ticket") { const n = sheetTicket(); set({ down: false }); if (n) loadView(n); }
    if (kind === "milestones") { loadReleases(); if (plan === true) acts().then((x) => x.propose(P)); }
    if (kind === "commands") loadState();
  }
  const sheetTicket = () => { const c = S().cur.chat; return c ? (c.kind === "wizard" ? c.filed : c.ticket) : S().cur.n; };
  function closeSheet() { if (!S().sheet) return; set({ sheet: null }); write("replace"); }
  /** @param {import("./obeya-route.js").ListRoute} l @param {string} [q] @param {Mode} [mode] */
  function openList(l, q = "", mode = "push") {
    if (l.kind === "search") { set({ listQ: q, listHits: null }); searchFor(q).then((h) => set({ listHits: h })); }
    const [sort, dir] = order(l);
    set({ list: { ...l, sort: l.sort || sort, dir: l.dir || dir }, mega: null });
    if (!S().releases) loadReleases();
    write(mode);
  }
  function closeList() { if (!S().list) return; set({ list: null }); write("replace"); }

  // ---- Search ----
  /** @param {string} q */
  async function searchFor(q) {
    const a = await call("GET", api + "/search?q=" + encodeURIComponent(q));
    return a.status === 200 ? { tickets: a.body.tickets || [], messages: a.body.messages || [] } : { tickets: [], messages: [] };
  }
  /** @param {string} q @param {boolean} [now] */
  function query(q, now) {
    const t = q.trim();
    set({ q: t, folded: false, hits: null, searching: !!t });
    w.clearTimeout(searchTimer);
    write("replace");
    if (!t) return;
    searchTimer = w.setTimeout(async () => {
      const h = await searchFor(t);
      if (S().q === t) set({ hits: h, searching: false });
    }, now ? 0 : 250);
  }
  const clearSearch = () => { w.clearTimeout(searchTimer); set({ q: "", hits: null, searching: false }); };

  // ---- Signing in and out ----
  /** @param {string} text */
  function signedOut(text) {
    if (S().phase === "signin") return;
    endLive();
    set({ phase: "signin" });
    import("./obeya-signin.js").then((x) => x.card(P, text));
  }

  // ---- The live stream ----
  /** @param {any} e */
  async function live(e) {
    const s = S(), open = s.cur.n || sheetTicket();
    if (e.kind === "hello" && typeof e.at === "number") set({ skew: e.at - Date.now() });
    else if (e.kind === "chat") upsertChat(e.chat);
    else if (e.kind === "line" && e.cid === s.cur.cid) {
      const l = e.line, lines = s.cur.lines, i = lines.findIndex((x) => x.seq === l.seq);
      const pend = l.who === "person" ? lines.findIndex((x) => !x.seq && x.text === l.text) : -1;
      setCur({ lines: i >= 0 ? lines.map((x, k) => (k === i ? l : x)) : pend >= 0 ? lines.map((x, k) => (k === pend ? l : x)) : lines.concat([l]) });
    } else if (e.kind === "gone") gone(e.cid);
    else if (e.kind === "done" && e.cid !== s.cur.cid) {
      const c = s.chats.find((x) => x.cid === e.cid);
      if (c) toast((e.decision ? "A decision is waiting in " : "Reply in ") + chatTitle(c), { label: "Open", fn: () => openChat(c.cid) });
      if (e.decision) try { w.navigator.vibrate && w.navigator.vibrate([60, 40, 60]); } catch (_) { /* no vibration here */ }
    } else if (e.kind === "needs") set({ needs: e.needs || [] });
    else if (e.kind === "tickets") {
      set({ tickets: e.tickets || [], readable: true, down: false });
      const was = ticketOf(s, open), now = ticketOf(S(), open);
      if (open) (await acts()).told(P, open, was, now, "row");
    } else if (e.kind === "releases") {
      await loadReleases();
      if (S().sheet?.kind === "milestones") (await acts()).told(P, 0, null, null, "releases");
    } else if (e.kind === "ticket" && e.n === open) {
      const was = s.view && s.view.issue === e.n ? s.view : null;
      await loadView(e.n);
      (await acts()).told(P, e.n, was, S().view, "view");
    } else if (e.kind === "signed_out") signedOut(e.error || "");
  }
  function startLive() {
    endLive();
    endLive = follow({ fetch, url: api + "/live", each: live, alive: () => alive && !!d.defaultView, wait,
      stop: (text, status) => { if (status === 401) signedOut(text); else if (text) toast(text); } });
  }

  // ---- Showing what an address names ----
  /** @param {Route} r */
  async function apply(r) {
    applying = true;
    try {
      const s = S(), c = s.cur, rc = r.chat;
      const same = rc ? (rc.n ? c.n === rc.n && !c.missing : c.cid === rc.cid && !c.missing) : !c.cid && !c.n && !c.missing;
      if (!same) {
        if (rc && rc.n) openTicket(rc.n, r.m, "replace");
        else if (rc) openChat(rc.cid || "", r.m, "replace");
        else newChat("replace");
      } else if (r.m !== c.found) setCur({ found: r.m });
      if (r.q !== (s.folded ? "" : s.q) && !(r.list && r.list.kind === "search")) { if (r.q) query(r.q, true); else clearSearch(); }
      const view = r.view, sh = S().sheet;
      if (!view) set({ sheet: null });
      else if (!sh || sh.kind !== view || (view === "milestones" && !!(sh.plan || sh.want) !== r.plan)) {
        if (view === "milestones" && sh && sh.kind === "milestones" && !r.plan) set({ sheet: { kind: "milestones", plan: null, save: "idle" } });
        else openSheet(view, view === "milestones" && r.plan ? true : null);
      }
      if (!r.list) set({ list: null });
      else openList(r.list, r.q, "replace");
    } finally { applying = false; }
    write("replace");
  }

  // ---- What the islands say ----
  /** @param {(m: typeof import("./obeya-acts.js"), x: any) => any} fn @returns {(x: any) => Promise<any>} */
  const later = (fn) => async (x) => fn(await acts(), x);
  /**
   * What the first view's islands say, by event: "<islands>:<verb>", the
   * islands that say it separated by spaces. The islands loaded later are
   * heard by obeya-acts.js, which loads with them.
   * @type {Record<string, (x: any) => void>}
   */
  const on = {
    "topbar:menu": (x) => {
      const open = S().mega !== x.which;
      set({ mega: open ? x.which : null });
      if (open && x.key) need("mega").then(() => w.setTimeout(() => { const b = /** @type {HTMLElement | null} */ (d.querySelector("#obeya-mega button")); if (b) b.focus(); }, 0));
    },
    "side:open-ticket": (x) => openTicket(x.n),
    "side:open-chat": (x) => openChat(x.cid),
    "side:list": (x) => openList(x),
    "side chat:pin": later((m, x) => m.pin(P, x.cid, x.on)),
    "side chat:remove": later((m, x) => m.askRemove(P, x.cid)),
    "side chat:new-chat": () => newChat(),
    "side:tab": (x) => set({ tab: x.tab }),
    "chat:start": later((m, x) => m.say(P, x.text)),
    "composer:send": later((m, x) => m.say(P, x.text)),
    "composer:wait": () => toast("A file is still uploading. It is sent as soon as it is done."),
    "composer:too-big": (x) => toast(x.name + " is larger than 10 MB, so it was not added."),
    "composer:detach": (x) => set({ uploads: S().uploads.filter((u) => u.key !== x.key) }),
    "composer:attach": later((m, x) => m.attach(P, x)),
    "chat:choose": later((m, x) => m.choose(P, x)),
    "chat:press": later((m, x) => m.press(P, x.seq)),
    "chat:draft": later((m, x) => m.draft(P, x)),
    "chat:file": later((m) => m.file(P)),
    "chat:keep": later((m) => m.keep(P)),
    "chat:change": later((m) => m.change(P)),
    "chat:view-ticket": () => openSheet("ticket"),
    "chat:copied": (x) => toast(x.ok ? "Copied " + x.ref + ". Mention it in another chat to bring this one in." : "Copy this to mention the chat: " + x.ref),
    "chat:answer": later((m, x) => m.answer(P, x.n, x.text)),
  };
  /** @type {(() => void)[]} */
  const handlers = [];
  /** @template T @param {Record<string, (x: any) => T>} map */
  function listen(map) {
    for (const [key, fn] of Object.entries(map)) {
      const [names, verb] = key.split(":");
      for (const n of names.split(" ")) {
        const name = "obeya-" + n + ":" + verb;
        /** @param {Event} e */
        const h = (e) => fn(/** @type {CustomEvent} */ (e).detail || {});
        d.addEventListener(name, h);
        handlers.push(() => d.removeEventListener(name, h));
      }
    }
  }
  listen(on);
  let heard = false;
  const hear = () => acts().then((m) => { if (!heard && alive) { heard = true; listen(m.events(P)); } });

  /** What the parts loaded later work with. @type {any} */
  const P = { w, d, body, f, S, set, setCur, store, call, api, landing, toast, write, modal, planning: null, peers: null, here: new Map(), there: new Map(), endLive: () => endLive(), boot: () => boot(),
    signedOut, loadState, loadTickets, loadReleases, loadView, upsertChat, openChat, openTicket, openSheet, openList, closeList, newChat, closeSheet, reloadChat,
    gone, query, clearSearch };

  // Links to a view inside the page open in place; a click that asks for a
  // new tab or window is the browser's.
  /** @param {MouseEvent} e */
  const inPage = (e) => {
    const a = /** @type {HTMLElement} */ (e.target).closest && /** @type {HTMLAnchorElement | null} */ (/** @type {HTMLElement} */ (e.target).closest("a[href]"));
    if (!a || e.button || e.ctrlKey || e.metaKey || e.shiftKey || e.altKey || a.target) return;
    const u = new URL(a.href, w.location.href);
    if (u.origin !== w.location.origin || !u.pathname.startsWith(base + "/")) return;
    e.preventDefault();
    const r = at(u, base);
    clearSearch();
    if (r.chat && r.chat.n) openTicket(r.chat.n); else if (r.chat && r.chat.cid) openChat(r.chat.cid); else newChat();
  };
  /** @param {MouseEvent} e */
  const outside = (e) => {
    const t = /** @type {HTMLElement} */ (e.target);
    if (S().mega && t.closest && !t.closest("#obeya-mega, .obeya-nav, .obeya-dock, dialog")) set({ mega: null });
  };
  // Escape closes a menu and gives focus back to its button; "/" outside a
  // field goes to search.
  /** @param {KeyboardEvent} e */
  const keys = (e) => {
    const t = /** @type {HTMLElement} */ (e.target);
    if (e.key === "/" && !e.ctrlKey && !e.metaKey && !e.altKey && !(t.closest && t.closest("input, textarea, select, dialog"))) { e.preventDefault(); body.classList.add("obeya-search-open"); q.focus(); return; }
    if (e.key !== "Escape") return;
    const m = S().mega;
    if (m && !d.querySelector("dialog[open]")) { set({ mega: null }); const b = $(m === "tasks" ? "obeya-tasks-btn" : m === "pins" ? "obeya-pins-btn" : "obeya-milestones"); if (b) b.focus(); }
    if (body.classList.contains("obeya-side-open")) { body.classList.remove("obeya-side-open"); if (sideToggle) sideToggle.focus(); }
  };
  const pop = () => apply(at(w.location, base));
  d.addEventListener("click", inPage);
  d.addEventListener("click", outside);
  d.addEventListener("keydown", keys);
  w.addEventListener("popstate", pop);

  // Search loads when the person reaches for it. The box is read here, so
  // words typed before its results have loaded count.
  const q = /** @type {HTMLInputElement} */ ($("obeya-q"));
  q.addEventListener("input", () => query(q.value));
  q.addEventListener("focus", () => { need("search"); if (S().folded) { set({ folded: false }); write("replace"); } });
  q.addEventListener("keydown", (e) => { if (e.key === "Escape") { q.value = ""; query(""); q.blur(); } });
  // On a narrow screen the box opens over the bar; it folds away once left
  // empty, not when search's island drawing took focus for a moment.
  q.addEventListener("blur", () => queueMicrotask(() => { if (!q.value && d.activeElement !== q) body.classList.remove("obeya-search-open"); }));
  const user = $("obeya-user");

  // The dialogs follow the store; closing one by Escape takes its view out
  // of the address, and focus goes back to where it was.
  for (const [dlg, key] of /** @type {[HTMLDialogElement, "sheet" | "list"][]} */ ([[sheetDlg, "sheet"], [listDlg, "list"]])) {
    dlg.addEventListener("close", () => { if (S()[key]) { set({ [key]: null }); write("replace"); } });
    dlg.addEventListener("click", (e) => { if (e.target === dlg) { set({ [key]: null }); write("replace"); } });
  }
  /** @type {Map<HTMLDialogElement, HTMLElement>} */
  const back = new Map();
  /** Opens a dialog, keeping where focus was to give it back on close. @param {HTMLDialogElement} dlg */
  function modal(dlg) {
    const a = /** @type {HTMLElement | null} */ (d.activeElement);
    if (a && a !== body && !dlg.contains(a)) back.set(dlg, a);
    dlg.showModal();
  }
  for (const dlg of d.querySelectorAll("dialog")) {
    dlg.addEventListener("close", () => {
      const b = back.get(dlg), a = d.activeElement;
      back.delete(dlg);
      if (b && b.isConnected && (!a || a === body || dlg.contains(a))) b.focus();
    });
  }
  const sideToggle = $("obeya-side-toggle"), sideN = $("obeya-side-n");
  if (sideToggle) sideToggle.addEventListener("click", () => { const open = !body.classList.contains("obeya-side-open"); body.classList.toggle("obeya-side-open", open); sideToggle.setAttribute("aria-expanded", String(open)); });
  const scrim = $("obeya-side-scrim");
  if (scrim) scrim.addEventListener("click", () => body.classList.remove("obeya-side-open"));
  const searchToggle = $("obeya-search-toggle");
  if (searchToggle) searchToggle.addEventListener("click", (e) => { e.stopPropagation(); body.classList.add("obeya-search-open"); q.focus(); });
  let login = "";
  // What follows the state outside the islands: the parts to load, the
  // dialogs, the side's button and the body's marks. Run once after each
  // round of writes has landed.
  function landed() {
    const s = S(), sh = s.sheet;
    // The account menu, and with it the calls the later parts make, load
    // once the first view is drawn: a press there must answer at once.
    if (s.login) need("account");
    if (s.mega) need("mega");
    if (s.anchors.tasks || s.anchors.milestones) need("dock");
    if (s.q || s.folded) need("search");
    if (sh) need(/** @type {keyof typeof LATER} */ (sh.kind));
    if (s.list) need("list");
    busyMarks();
    if (sh && !sheetDlg.open) modal(sheetDlg);
    if (!sh && sheetDlg.open) sheetDlg.close();
    sheetDlg.classList.toggle("obeya-wide", sh?.kind === "milestones");
    if (s.list && !listDlg.open) modal(listDlg);
    if (!s.list && listDlg.open) listDlg.close();
    const needs = s.needs.filter((x) => !x.cid || x.cid !== s.cur.cid), waiting = needs.filter((x) => x.cid).length;
    if (sideN) { sideN.hidden = !needs.length; sideN.textContent = String(needs.length); }
    if (sideToggle) {
      sideToggle.classList.toggle("obeya-nudge", waiting > 0);
      // The shake is not the only sign: the button says it too.
      sideToggle.setAttribute("aria-label", "Needs you, chats and tickets" + (needs.length ? ": " + needs.length + " need you" + (waiting ? ", " + waiting + " waiting in your chats" : "") : ""));
    }
    if (s.login !== login) {
      login = s.login;
      user.replaceChildren(el("i", null, login.slice(0, 1).toUpperCase()), el("span", "obeya-login", login), el("span", "obeya-caret", "▾"));
      user.setAttribute("aria-label", "Signed in as " + login + ". Account menu");
    }
    body.dataset.obeyaLogin = s.login;
    body.setAttribute("aria-busy", String(s.phase === "loading"));
  }

  defineToast(w);

  async function boot() {
    const first = at(w.location, base);
    // A plan named by the address is asked for at once: it takes the longest.
    if (first.view === "milestones" && first.plan) P.planning = call("POST", api + "/releases/plan", {});
    const ok = await Promise.all([loadState(), loadTickets(), loadReleases()]).then(([x]) => x);
    if (!ok || !alive) return;
    await apply(at(w.location, base));
    startLive();
  }
  if (w.self !== w.top) {
    const card = el("div", "obeya-signed-out"), inner = el("div"), a = el("a", "obeya-btn obeya-primary", "Open in a full page");
    a.href = w.location.href;
    a.target = "_blank";
    a.rel = "noopener";
    inner.append(face("obeya-hello-face"), el("h1", null, "Obeya opens in a page of its own."), a);
    card.append(inner);
    body.append(card);
  } else boot();

  return {
    stop() {
      alive = false;
      endLive();
      if (P.peers) P.peers.close();
      for (const off of handlers) off();
      d.removeEventListener("click", inPage);
      d.removeEventListener("click", outside);
      d.removeEventListener("keydown", keys);
      w.removeEventListener("popstate", pop);
    },
  };
}

/** The toast: one line at the foot, with one press at most. @param {Window & typeof globalThis} w */
function defineToast(w) {
  if (w.customElements.get("obeya-toast")) return;
  w.customElements.define("obeya-toast", class extends w.HTMLElement {
    /** @param {string} text @param {{ label: string, fn: () => void }} [act] */
    say(text, act) {
      const t = /** @type {any} */ (this);
      this.replaceChildren(text);
      this.hidden = false;
      if (act) this.append(button("obeya-toast-act", act.label, () => { this.hidden = true; act.fn(); }));
      w.clearTimeout(t.timer);
      t.timer = w.setTimeout(() => { this.hidden = true; }, act ? 6000 : 3500);
    }
  });
}

export const ObeyaPage = { start };
