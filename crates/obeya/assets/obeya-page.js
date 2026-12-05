// The page's controller: it turns what the islands say into requests to
// Obeya's server and into addresses, and keeps the dialogs and the address
// in step with what is on screen (the spec, sections 3 and 12). What the
// page reads comes from the tehas kit's feeds and the live stream
// (obeya-data.render.js), into the page store; the islands read both. A
// press is a Solid action (obeya-acts.render.js): it is drawn from the
// server's answer, never from a guess, but for the person's own message,
// which shows at once. What the first view does not need, the views over
// the chat, the menus, the dialogs and their presses, loads on first use.
import { button, el, face, use } from "./obeya-kit.js";
import { again, each, follow, land, live, peek, person, releases, tickets, view, when } from "./obeya-data.render.js";
import { factory, pinOf, viewOf } from "./obeya-answers.js";
import { ask, onPage, onSignIn } from "./obeya-routes.js";
import { CHAT_ID, at, baseOf, href, order } from "./obeya-route.js";
import { chatTitle, isWizard } from "./obeya-chat-words.js";
import { repoName } from "./obeya-text.js";
import { KEPT, usePage } from "./obeya-page.state.js";
import { LIVE, islandEvent } from "./obeya-events.js";
import "./obeya-topbar.js";
import "./obeya-side.js";
import "./obeya-chat.js";

/** @typedef {import("./obeya-store.js").Person} State */
/** @typedef {import("./obeya-route.js").Route} Route */
/** @typedef {"push" | "replace"} Mode @import { Chat, FirstHeard, Hits, Later, LaterHeard, LiveEvent, Note, Open, Opened, RowNews } from "./obeya-types" */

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
  log: () => import("./obeya-log.js"),
};
const acts = () => import("./obeya-acts.render.js");
const cols = () => import("./obeya-columns.js");

/** A ticket as /tickets last said it. @param {number | null | undefined} n */
const ticketNow = (n) => ((peek(tickets()) || {}).tickets || []).find((t) => t.n === n) || null;
/** @type {RowNews} */
export async function rowNews(n, lands, tell) {
  const lost = () => !!peek(tickets())?.places_unread, was = ticketNow(n), wasLost = lost();
  await lands();
  if (n) await tell(n, was, ticketNow(n), "row", wasLost, lost());
}

/**
 * @param {{ window: Window & typeof globalThis, document: Document }} deps
 * @returns {{ stop: () => void }}
 */
function start({ window: w, document: d }) {
  const sh = onPage(d), body = d.body, f = sh.factory, base = baseOf(f), landing = sh.landing;
  use(d, sh.css);
  // The page store holds the person's state. Each write lands at once, so
  // the next read is what was written; a press's action holds them to its end.
  const page = usePage();
  /** @returns {State} */
  const S = () => page.state;
  /** @param {Partial<State>} p */
  const set = (p) => { if (alive) { page.actions.patch(p); land(); } };
  /** @param {Partial<Open>} p */
  const setCur = (p) => { if (alive) { page.actions.cur(p); land(); } };
  let alive = true, endLive = () => {}, applying = false, searchTimer = 0;
  /** @type {(() => void) | null} */
  let stopCols = null;
  set({ factory: f, base, version: sh.version, attachments: sh.attachments });
  // Read before the first view draws, so the logbook put away never shows.
  try { set({ logHidden: w.localStorage.getItem(KEPT.logHidden) === "1" }); } catch (_) { /* shown */ }
  onSignIn(() => signedOut(""));
  const toastEl = /** @type {import("./obeya-types").Toast | null} */ (d.querySelector("obeya-toast"));
  /** @param {string} text @param {Note} [act] */
  const toast = (text, act) => toastEl?.say(text, act);
  /** @param {string} id */
  const $ = (id) => /** @type {HTMLElement} */ (d.getElementById(id));
  const sheetDlg = /** @type {HTMLDialogElement} */ ($("obeya-sheet")), listDlg = /** @type {HTMLDialogElement} */ ($("obeya-list"));
  /** What the page follows outside the islands, disposed when it stops. @type {(() => void)[]} */
  const roots = [];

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

  // ---- Asking again ----
  // After a press or a live change the feeds are asked again; a view read
  // the first time, by making its feed.
  const loadState = () => person().refresh();
  const loadTickets = () => tickets().refresh();
  const loadReleases = () => releases().refresh();
  /** @type {Set<number>} */
  const viewed = new Set();
  /** @param {number} n */
  const loadView = (n) => { if (viewed.has(n)) view(n).refresh(); else { viewed.add(n); view(n); } };

  // ---- Chats ----
  /** A chat's answer from the server, into the chat in view. @param {unknown} a @param {number | null} found */
  function takeChat(a, found) {
    const b = /** @type {Opened} */ (a), c = b.chat;
    page.actions.chat(c);
    setCur({ cid: c.cid, n: !isWizard(c) ? c.ticket : null, chat: c, lines: b.lines || [], loading: false, missing: false, found });
    if (c.unread) markRead(c.cid);
  }
  /** @param {Chat} c */
  function upsertChat(c) {
    page.actions.chat(c);
    land();
    // News in the chat in view is read as it arrives.
    if (S().cur.cid === c.cid && c.unread) markRead(c.cid);
  }
  /** @param {string} cid */
  function markRead(cid) {
    const c = S().chats.find((x) => x.cid === cid);
    if (c && c.unread) { page.actions.chat({ ...c, unread: null }); land(); }
    ask.markRead(cid);
  }
  /** What is open, and how the address follows it. @param {Partial<Open>} cur @param {Mode} mode @param {Partial<State>} [more] */
  function show(cur, mode, more) {
    set({ cur: { cid: null, n: null, chat: null, lines: [], missing: false, loading: false, found: null, ...cur }, mega: null, sheet: null, list: null, ...more });
    body.classList.remove("obeya-side-open");
    write(mode);
  }
  /** @param {string} cid @param {number | null} [seq] @param {Mode} [mode] */
  async function openChat(cid, seq = null, mode = "push") {
    const c = S().chats.find((x) => x.cid === cid);
    show({ cid, n: c && !isWizard(c) ? c.ticket : null, chat: c || null, loading: true, found: seq }, mode);
    if (!CHAT_ID.test(cid)) return missing({ cid });
    const a = await ask.chat(cid);
    if (S().cur.cid !== cid) return;
    if (!a.ok && a.why === "missing") return missing({ cid });
    if (!a.ok) { setCur({ loading: false }); return toast(a.said); }
    takeChat(a.body, seq);
    const n = S().cur.n;
    if (n) { write("replace"); loadView(n); }
  }
  /** @param {number} n @param {number | null} [seq] @param {Mode} [mode] */
  async function openTicket(n, seq = null, mode = "push") {
    const s = S(), c = s.chats.find((x) => !isWizard(x) && x.ticket === n);
    show({ cid: c ? c.cid : null, n, chat: c || null, loading: true, found: seq }, mode,
      { recent: [{ n, at: Date.now() + s.skew }].concat(s.recent.filter((r) => r.n !== n)).slice(0, 50) });
    loadView(n);
    const a = await ask.ticketChat(n);
    if (S().cur.n !== n) return;
    if (!a.ok && a.why === "missing") return missing({ n });
    if (!a.ok) { setCur({ loading: false }); return toast(a.said); }
    takeChat(a.body, seq);
  }
  /** @param {import("./obeya-route.js").ChatRef} ref */
  function missing(ref) { setCur({ missing: true, loading: false, chat: null, cid: null, n: null, lines: [], ref }); write("replace"); }
  /** @param {Mode} [mode] */
  const newChat = (mode = "push") => show({}, mode);
  async function reloadChat() {
    const cid = S().cur.cid;
    if (!cid) return;
    const a = await ask.chat(cid);
    if (a.ok && S().cur.cid === cid) takeChat(a.body, S().cur.found);
  }
  /** @param {string} cid */
  function gone(cid) {
    page.actions.gone(cid);
    land();
    if (S().q) query(S().q, true);
    if (S().cur.cid === cid) newChat("replace");
  }
  // ---- Views over the chat ----
  /** @param {string} kind @param {true | null} [plan] */
  function openSheet(kind, plan = null) {
    set({ sheet: { kind, plan: null, want: plan === true, save: "idle" }, mega: null });
    write("push");
    if (kind === "ticket") { const n = sheetTicket(); if (n) loadView(n); }
    if (kind === "milestones") { loadReleases(); if (plan === true) acts().then((x) => x.propose(P)); }
    if (kind === "commands") loadState();
  }
  const sheetTicket = () => { const c = S().cur.chat; return c ? (isWizard(c) ? c.filed : c.ticket) : S().cur.n; };
  const logShown = () => !!sheetTicket() && !S().cur.missing && !S().logHidden;
  function closeSheet() { if (!S().sheet) return; set({ sheet: null }); write("replace"); }
  /** @param {import("./obeya-route.js").ListRoute} l @param {string} [q] @param {Mode} [mode] */
  function openList(l, q = "", mode = "push") {
    if (l.kind === "search") { set({ listQ: q, listHits: null }); searchFor(q).then((h) => set({ listHits: h })); }
    const [sort, dir] = order(l);
    set({ list: { ...l, sort: l.sort || sort, dir: l.dir || dir }, mega: null });
    write(mode);
  }
  function closeList() { if (!S().list) return; set({ list: null }); write("replace"); }

  // ---- Search ----
  /** @param {string} q */
  async function searchFor(q) {
    const a = await ask.search(q);
    if (!a.ok) return { tickets: [], messages: [], down: true };
    const b = /** @type {Partial<Hits>} */ (a.body);
    return { tickets: b.tickets || [], messages: b.messages || [] };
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
  // The stream's events land in the page store through its action; what
  // the page does beyond the store is heard here: the views it asks again,
  // the lines that say what changed and who did it.
  /** @param {LiveEvent} event */
  async function news({ data: e }) {
    // The store's own write of this event first.
    land();
    const s = S(), open = s.cur.n || sheetTicket();
    if (e.kind === LIVE.chatChanged && e.chat.cid === s.cur.cid && e.chat.unread) markRead(e.chat.cid);
    else if (e.kind === LIVE.chatRemoved) { if (s.q) query(s.q, true); if (s.cur.cid === e.cid) newChat("replace"); }
    else if (e.kind === LIVE.turnEnded && e.cid !== s.cur.cid) {
      const c = s.chats.find((x) => x.cid === e.cid);
      if (c) toast((e.decision ? "A decision is waiting in " : "Reply in ") + chatTitle(c), { label: "Open", fn: () => openChat(c.cid) });
      if (e.decision) try { w.navigator.vibrate && w.navigator.vibrate([60, 40, 60]); } catch (_) { /* no vibration here */ }
    } else if (e.kind === LIVE.ticketsChanged) {
      // The event carries the list: into the feed, with no second read.
      await rowNews(open, () => { if (!Array.isArray(e.tickets)) return again(tickets()); tickets().put({ tickets: e.tickets, generatedAt: e.generatedAt ?? null, left_out: e.left_out, places_unread: e.places_unread }); land(); }, async (...a) => alive && (await acts()).told(P, ...a));
    } else if (e.kind === LIVE.releasesChanged) {
      await again(releases());
      if (alive && S().sheet?.kind === "milestones") (await acts()).told(P, 0, null, null, "releases");
    } else if (e.kind === LIVE.ticketChanged && e.n === open) {
      const seen = () => viewOf(peek(view(e.n)), e.n).view, was = seen();
      viewed.add(e.n);
      await again(view(e.n));
      if (alive) (await acts()).told(P, e.n, was, seen(), "view");
    } else if (e.kind === LIVE.sessionEnded) signedOut(e.error || "");
    else if (e.kind === LIVE.opened) toast("", null);
    else if (e.kind === LIVE.reach) toast(e.error, null);
  }
  function startLive() {
    endLive();
    endLive = live([page.actions.live, news], (why, text) => { toast("", null); if (why === "sign-in") signedOut(text); else if (text) toast(text); });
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
  /** @template X @param {(m: Later, x: X) => unknown} fn */
  const later = (fn) => async (/** @type {X} */ x) => fn(await acts(), x);
  /**
   * What the first view's islands say, by event: "<islands>:<verb>" (the
   * types' FirstSays). The later ones are heard by obeya-acts.render.js.
   * @type {FirstHeard}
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
    "composer:detach": (x) => { page.actions.upload({ key: x.key }, true); land(); },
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
    // Prioritize opens the board with its address, then finds the card.
    "chat ticket:prioritize": (x) => { import("./obeya-prioritize.js").then((m) => m.prioritize(x.n, !!x.epic, () => openSheet("milestones"))); },
    // View session, on a frozen ticket's band (obeya-session.js).
    "chat ticket:session": (x) => { import("./obeya-session.js").then((m) => m.openSession(P, x.n)); },
    // Debug output, among a ticket's presses where the setting is on (D17).
    "chat ticket:debug": (x) => { import("./obeya-debug.js").then((m) => m.openDebug(P, x.n)); },
    // The presses under the box, on the ticket or the epic the chat is about.
    "chat:act": later((m, x) => m.act(P, x.n, x.action)),
    "chat:plan-epic": later((m, x) => m.planEpic(P, x.n)),
    "chat ticket:move": later((m, x) => m.shift(P, pinOf(x.n, !!x.epic), x.to, x.at)),
    "chat:log-show": () => { cols().then((m) => m.hideLog(P, false)); },
    "log:hide": () => { cols().then((m) => m.hideLog(P, true)); },
  };
  /** @type {(() => void)[]} */
  const handlers = [];
  /** @param {FirstHeard | LaterHeard} map */
  function listen(map) {
    for (const [key, fn] of Object.entries(map)) {
      const [names, verb] = key.split(":");
      for (const n of names.split(" ")) {
        const name = islandEvent(n, verb);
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

  /** @type {import("./obeya-types").Page} */
  const P = { w, d, body, f, S, set, kept: KEPT, setCur, page, ask, landing, toast, write, modal, ticketNow, releasesNow: () => factory(null, peek(releases())).releases, planning: null, peers: null, here: new Map(), there: new Map(), endLive: () => endLive(), boot: () => boot(),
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
  // The page's own box until the box's island draws it: a send pressed on
  // it is held, not sent as a plain form, which would load the page anew
  // and lose the words. The island sends it once it stands.
  /** @param {Event} e */
  const early = (e) => {
    const f = /** @type {HTMLElement} */ (e.target);
    if (f.matches && f.matches("form[data-obeya-shell]")) { e.preventDefault(); f.setAttribute("data-obeya-held", ""); }
  };
  const pop = () => apply(at(w.location, base));
  d.addEventListener("submit", early, true);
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
  // What follows the store outside the islands: the parts to load, the
  // dialogs, the side's button and the body's marks.
  roots.push(follow(() => {
    const s = S(), sh = s.sheet;
    return [s.login ? "account" : "", s.mega ? "mega" : "", s.anchors.tasks || s.anchors.milestones ? "dock" : "", s.q || s.folded ? "search" : "", sh ? sh.kind : "", s.list ? "list" : "",
      logShown() ? "log" : ""].filter(Boolean);
  }, (parts) => {
    // The account menu, and with it the presses the later parts make, load
    // once the first view is drawn: a press there must answer at once.
    for (const p of parts) need(/** @type {keyof typeof LATER} */ (p));
  }));
  // A chat about a filed ticket has its logbook beside it, unless the
  // person put it away; the stylesheet shows the column on a wide screen.
  const pageEl = /** @type {HTMLElement} */ (d.querySelector(".obeya-page"));
  roots.push(follow(logShown, (on) => { pageEl.classList.toggle("obeya-has-log", on); }));
  // Beside the wordmark, the name of the repository the factory's tickets
  // live in, read from a ticket's address; the factory's name until then.
  const repoEl = $("obeya-repo");
  if (repoEl) roots.push(follow(() => repoName((((tickets().data() || {}).tickets) || [])[0]?.url), (name) => { if (name) repoEl.textContent = name; }));
  roots.push(follow(() => [S().sheet?.kind || "", !!S().list], ([kind, list]) => {
    busyMarks();
    if (kind && !sheetDlg.open) modal(sheetDlg);
    if (!kind && sheetDlg.open) sheetDlg.close();
    sheetDlg.classList.toggle("obeya-wide", kind === "milestones");
    if (list && !listDlg.open) modal(listDlg);
    if (!list && listDlg.open) listDlg.close();
  }));
  roots.push(follow(() => { const s = S(), needs = s.needs.filter((x) => !x.cid || x.cid !== s.cur.cid); return [needs.length, needs.filter((x) => x.cid).length]; }, ([n, waiting]) => {
    if (sideN) { sideN.hidden = !n; sideN.textContent = String(n); }
    if (sideToggle) {
      sideToggle.classList.toggle("obeya-nudge", waiting > 0);
      // The shake is not the only sign: the button says it too.
      sideToggle.setAttribute("aria-label", "Needs you, chats and tickets" + (n ? ": " + n + " need you" + (waiting ? ", " + waiting + " waiting in your chats" : "") : ""));
    }
  }));
  roots.push(follow(() => [S().login, S().phase], ([who, phase]) => {
    if (who !== login) {
      login = who;
      user.replaceChildren(el("i", null, login.slice(0, 1).toUpperCase()), el("span", "obeya-login", login), el("span", "obeya-caret", "▾"));
      user.setAttribute("aria-label", "Signed in as " + login + ". Account menu");
    }
    body.dataset.obeyaLogin = who;
    body.setAttribute("aria-busy", String(phase === "loading"));
  }));

  defineToast(w);

  let booted = false;
  async function boot() {
    const first = at(w.location, base);
    // A plan named by the address is asked for at once: it takes the longest.
    if (first.view === "milestones" && first.plan) P.planning = ask.plan();
    // The first answers; after a sign-in, asked again.
    for (const f of [person(), tickets(), releases()]) if (booted) f.refresh();
    booted = true;
    const ok = await when(() => (S().phase === "loading" ? null : { ready: S().phase === "ready" }));
    if (!ok || !ok.ready || !alive) return;
    await apply(at(w.location, base));
    startLive();
    // A person's first sign-in offers the tour, once. A page that opens on
    // a dialog leaves it for the next visit.
    if (!S().toured && !d.querySelector("dialog[open]")) import("./obeya-tour.js").then((m) => { if (alive && !d.querySelector("dialog[open]")) m.tour(P, true); });
    if (!stopCols) cols().then((m) => { if (alive && !stopCols) stopCols = m.columns(P); });
  }
  roots.push(each((b) => page.actions.took(b), (why) => set({ phase: "down", error: why })));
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
      if (stopCols) stopCols();
      for (const off of roots) off();
      if (P.peers) P.peers.close();
      for (const off of handlers) off();
      d.removeEventListener("submit", early, true);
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
    timer = 0; rest = "";
    /** @param {string} text @param {Note} [act] */
    say(text, act) {
      if (act === null && (this.rest = text, this.timer)) return;
      this.replaceChildren(text);
      this.hidden = !text;
      if (act) this.append(button("obeya-toast-act", act.label, () => { this.end(); act.fn(); }));
      w.clearTimeout(this.timer);
      this.timer = act === null ? 0 : w.setTimeout(() => this.end(), act ? 6000 : 3500);
    }
    end() { w.clearTimeout(this.timer); this.timer = 0; this.say(this.rest, null); }
  });
}

export const ObeyaPage = { start };
