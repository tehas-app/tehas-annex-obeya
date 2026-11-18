// The page's controller: it reads the person's state and the live stream
// into the store, turns what the islands say into calls to Obeya's server
// and into addresses, and keeps the dialogs and the address in step with
// what is on screen (the spec, sections 3 and 12). A press is drawn from
// the server's answer, never from a guess; only the person's own message
// shows at once.
import { button, el, face, use } from "./obeya-kit.js";
import { client, why } from "./obeya-api.js";
import { follow } from "./obeya-live.js";
import { CHAT_ID, at, href } from "./obeya-route.js";
import { chatTitle, minor, ordinal } from "./obeya-text.js";
import { createStore, ticketOf } from "./obeya-store.js";
import { spec } from "./obeya-list.model.js";
import { signIn } from "./obeya-signin.js";
import { define as topbar } from "./obeya-topbar.js";
import { define as mega } from "./obeya-mega.js";
import { define as dock } from "./obeya-dock.js";
import { define as side } from "./obeya-side.js";
import { define as chat } from "./obeya-chat.js";
import { define as composer } from "./obeya-composer.js";
import { define as search } from "./obeya-search.js";
import { define as ticket } from "./obeya-ticket.js";
import { define as board } from "./obeya-board.js";
import { define as list } from "./obeya-list.js";
import { define as commands } from "./obeya-commands.js";
import { define as account } from "./obeya-account.js";

/** @typedef {import("./obeya-store.js").State} State */
/** @typedef {import("./obeya-route.js").Route} Route */

/**
 * @param {{ window: Window & typeof globalThis, document: Document, fetch: import("./obeya-api.js").Fetch }} deps
 * @returns {{ stop: () => void, store: ReturnType<typeof createStore> }}
 */
function start({ window: w, document: d, fetch }) {
  use(d);
  const body = d.body, f = body.dataset.obeyaFactory || "", base = "/f/" + f, landing = body.dataset.obeyaLanding || "";
  const api = "/api/f/" + f;
  /** @type {State} */
  const init = {
    login: "", factory: f, base, version: body.dataset.obeyaVersion || "", attachments: body.dataset.obeyaAttachments === "true", canFile: true,
    phase: "loading", error: "", skew: 0, chats: [], pins: [], anchors: { tasks: false, milestones: false }, recent: [], needs: [], commands: [],
    tickets: null, down: false, releases: null, cur: { cid: null, n: null, chat: null, lines: [], missing: false, loading: false, found: null },
    view: null, mega: null, tab: "chats", sheet: null, list: null, listQ: "", listHits: null, q: "", hits: null, searching: false, folded: false,
    busy: {}, uploads: [],
  };
  const store = createStore(init);
  const S = () => store.s;
  /** @param {Partial<State>} p */
  const set = (p) => store.set(p);
  /** @param {Partial<import("./obeya-store.js").Open>} p */
  const setCur = (p) => set({ cur: { ...S().cur, ...p } });
  let alive = true, endLive = () => {}, applying = false, searchTimer = 0;
  /** @type {Promise<import("./obeya-api.js").Answer> | null} */
  let planning = null;
  const call = client(fetch, () => signedOut(""));
  /** @param {number} ms */
  const wait = (ms) => new Promise((r) => { w.setTimeout(r, ms); });
  const toastEl = /** @type {any} */ (d.querySelector("obeya-toast"));
  /** @param {string} text @param {{ label: string, fn: () => void }} [act] */
  const toast = (text, act) => toastEl && toastEl.say(text, act);
  const sheetDlg = /** @type {HTMLDialogElement} */ (d.getElementById("obeya-sheet")), listDlg = /** @type {HTMLDialogElement} */ (d.getElementById("obeya-list"));
  const confirmDlg = /** @type {HTMLDialogElement} */ (d.getElementById("obeya-confirm"));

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
  /** @param {"push" | "replace"} mode */
  function write(mode) {
    if (applying || !alive) return;
    const to = base + href(routeNow()), now = w.location.pathname + w.location.search + w.location.hash;
    if (to === now) return;
    try { w.history[mode === "push" ? "pushState" : "replaceState"](null, "", to); } catch (_) { /* no history here */ }
  }

  // ---- Loading ----
  /** @param {any} b */
  function takeState(b) {
    set({ login: b.login, canFile: b.canFile !== false, attachments: !!b.attachments, chats: sortChats(b.chats || []), pins: b.pins || [], anchors: b.anchors || init.anchors,
      recent: b.recent || [], needs: b.needs || [], commands: b.commands || [], phase: "ready" });
  }
  /** @param {any[]} cs */
  const sortChats = (cs) => [...cs].sort((a, b) => b.at - a.at);
  async function loadState() {
    const a = await call("GET", api + "/state");
    if (a.status === 200) takeState(a.body);
    else if (a.status !== 401) set({ phase: "down", error: why(a) });
    return a.status === 200;
  }
  async function loadTickets() {
    const a = await call("GET", api + "/tickets");
    if (a.status === 200) set({ tickets: a.body.tickets || [], down: false });
    else set({ down: true });
  }
  async function loadReleases() {
    const a = await call("GET", api + "/releases");
    if (a.status === 200 && a.body.slots) set({ releases: a.body, releasesError: "" });
    else set({ releasesError: a.status === 200 ? a.body.error || "The releases are not made yet." : "Cannot read the factory now." });
  }
  /** @param {number} n */
  async function loadView(n) {
    const a = await call("GET", api + "/t/" + n + "/view");
    if (a.status === 200) set({ view: { ...a.body, issue: a.body.issue || n } });
    else if (S().sheet && S().sheet?.kind === "ticket") set({ view: null, down: true });
  }

  // ---- Chats ----
  /** A chat's answer from the server, into the chat in view. @param {any} b @param {number | null} found */
  function takeChat(b, found) {
    const c = b.chat, s = S();
    upsertChat(c);
    const pending = s.cur.lines.filter((l) => !l.seq);
    setCur({ cid: c.cid, n: c.kind !== "wizard" ? c.ticket : null, chat: c, lines: mergeLines(b.lines || [], pending), loading: false, missing: false, found });
    if (c.unread) markRead(c.cid);
  }
  /** @param {any[]} lines @param {any[]} pending */
  const mergeLines = (lines, pending) => lines.concat(pending.filter((p) => !lines.some((l) => l.who === "person" && l.text === p.text && l.seq > (p.after || 0))));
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
  /** @param {string} cid @param {number | null} [seq] @param {"push" | "replace"} [mode] */
  async function openChat(cid, seq = null, mode = "push") {
    const s = S(), c = s.chats.find((x) => x.cid === cid);
    set({ cur: { cid, n: c && c.kind !== "wizard" ? c.ticket : null, chat: c || null, lines: [], missing: false, loading: true, found: seq }, view: null, mega: null, sheet: null, list: null });
    body.classList.remove("obeya-side-open");
    write(mode);
    if (!CHAT_ID.test(cid)) return missing({ cid });
    const a = await call("GET", api + "/chats/" + cid);
    if (S().cur.cid !== cid) return;
    if (a.status === 404) return missing({ cid });
    if (a.status !== 200) { setCur({ loading: false }); return toast(why(a)); }
    takeChat(a.body, seq);
    if (S().cur.n) { write("replace"); loadView(/** @type {number} */ (S().cur.n)); }
  }
  /** @param {number} n @param {number | null} [seq] @param {"push" | "replace"} [mode] */
  async function openTicket(n, seq = null, mode = "push") {
    const s = S(), c = s.chats.find((x) => x.kind !== "wizard" && x.ticket === n);
    set({ cur: { cid: c ? c.cid : null, n, chat: c || null, lines: [], missing: false, loading: true, found: seq }, view: s.view && s.view.issue === n ? s.view : null, mega: null, sheet: null, list: null,
      recent: [{ n, at: Date.now() + s.skew }].concat(s.recent.filter((r) => r.n !== n)).slice(0, 50) });
    body.classList.remove("obeya-side-open");
    write(mode);
    loadView(n);
    const a = await call("GET", api + "/t/" + n);
    if (S().cur.n !== n) return;
    if (a.status === 404) return missing({ n });
    if (a.status !== 200) { setCur({ loading: false }); return toast(why(a)); }
    takeChat(a.body, seq);
  }
  /** @param {import("./obeya-route.js").ChatRef} ref */
  function missing(ref) { setCur({ missing: true, loading: false, chat: null, cid: null, n: null, lines: [], ref }); write("replace"); }
  /** @param {"push" | "replace"} [mode] */
  function newChat(mode = "push") {
    set({ cur: { cid: null, n: null, chat: null, lines: [], missing: false, loading: false, found: null }, view: null, sheet: null, list: null, mega: null });
    body.classList.remove("obeya-side-open");
    write(mode);
  }
  /** The chat in view, made on the server if it is new. @returns {Promise<any>} */
  async function ensureChat() {
    const c = S().cur;
    if (c.chat) return c.chat;
    const a = await call("POST", api + "/chats", {});
    if (a.status !== 201 && a.status !== 200) { toast(why(a)); return null; }
    upsertChat(a.body.chat);
    setCur({ cid: a.body.chat.cid, chat: a.body.chat });
    write("replace");
    return a.body.chat;
  }
  /** @param {string} text */
  async function say(text) {
    const s = S();
    if (text === "/commands" || text.startsWith("/commands ")) return openSheet("commands");
    const find = text.match(/^\/find\s*(.*)$/s);
    if (find) return query(find[1], true);
    if (s.cur.missing) newChat("replace");
    const t = ticketOf(s, s.cur.n), frozen = !!(t && t.frozen && (!s.cur.chat || s.cur.chat.kind === "ticket"));
    const last = Math.max(0, ...S().cur.lines.map((l) => l.seq));
    setCur({ lines: S().cur.lines.concat([{ seq: 0, at: Date.now() + s.skew, who: "person", text, queued: frozen ? "waiting" : null, after: last }]) });
    store.busy("say", !frozen);
    const files = S().uploads.filter((u) => u.id).map((u) => u.id);
    set({ uploads: [] });
    const c = await ensureChat();
    if (!c) return store.busy("say", false);
    if (!frozen) upsertChat({ ...c, busy: true, at: Date.now() + S().skew });
    for (let i = 0; i < 2; i++) {
      const ch = S().chats.find((x) => x.cid === c.cid) || c;
      const a = await call("POST", api + "/chats/" + c.cid + "/say", { text, files, version: ch.version });
      if (a.status === 202 || a.status === 200) {
        store.busy("say", false);
        const lines = S().cur.lines;
        if (S().cur.cid === c.cid && a.body.line && !lines.some((l) => l.seq === a.body.line.seq)) {
          const i2 = lines.findIndex((l) => !l.seq && l.text === text);
          setCur({ lines: i2 < 0 ? lines.concat([a.body.line]) : lines.map((l, k) => (k === i2 ? a.body.line : l)) });
        }
        if (a.body.version) upsertChat({ ...(S().chats.find((x) => x.cid === c.cid) || c), version: a.body.version });
        return;
      }
      if (a.status === 409 && a.body.stale) { upsertChat({ ...ch, version: a.body.version }); continue; }
      store.busy("say", false);
      upsertChat({ ...ch, busy: false });
      setCur({ lines: S().cur.lines.filter((l) => l.seq || l.text !== text) });
      set({ prefill: { text, k: Date.now() } });
      return toast(why(a));
    }
  }
  /** A call about the chat in view that carries its version. @param {string} path @param {any} b @param {string} key */
  async function chatCall(path, b, key) {
    const c = S().cur.chat;
    if (!c) return null;
    store.busy(key, true);
    const a = await call(path === "draft" ? "PATCH" : "POST", api + "/chats/" + c.cid + "/" + path, { ...b, version: c.version });
    store.busy(key, false);
    if (a.body && a.body.version) { const now = S().chats.find((x) => x.cid === c.cid); if (now) upsertChat({ ...now, version: a.body.version }); }
    if (a.status >= 300) { toast(why(a)); reloadChat(); return null; }
    return a.body;
  }
  async function reloadChat() {
    const cid = S().cur.cid;
    if (!cid) return;
    const a = await call("GET", api + "/chats/" + cid);
    if (a.status === 200 && S().cur.cid === cid) takeChat(a.body, S().cur.found);
  }

  // ---- Views over the chat ----
  /** @param {string} kind @param {any} [plan] */
  function openSheet(kind, plan = null) {
    set({ sheet: { kind, plan: null, want: plan === true, save: "idle" }, mega: null });
    write("push");
    if (kind === "ticket") { const n = sheetTicket(); set({ down: false }); if (n) loadView(n); }
    if (kind === "milestones") { loadReleases(); if (plan === true) propose(); }
    if (kind === "commands") loadState();
  }
  const sheetTicket = () => { const c = S().cur.chat; return c ? (c.kind === "wizard" ? c.filed : c.ticket) : S().cur.n; };
  function closeSheet() { if (!S().sheet) return; set({ sheet: null }); write("replace"); }
  async function propose() {
    store.busy("plan", true);
    const a = await (planning || call("POST", api + "/releases/plan", {}));
    planning = null;
    store.busy("plan", false);
    if (a.status !== 200 || !a.body.plan) {
      if (S().sheet && S().sheet?.want) set({ sheet: { kind: "milestones", plan: null, save: "idle" } });
      write("replace");
      return toast(why(a));
    }
    if (S().sheet && S().sheet?.kind === "milestones") { set({ sheet: { kind: "milestones", plan: a.body, save: "idle" } }); write("replace"); }
  }
  /** @param {string} saved */
  const saving = (saved) => set({ sheet: S().sheet ? { .../** @type {any} */ (S().sheet), save: saved } : null });
  async function apply() {
    const sh = S().sheet;
    if (!sh || !sh.plan) return;
    store.busy("apply", true);
    const a = await call("POST", api + "/releases/apply", { basis: sh.plan.plan.basis });
    store.busy("apply", false);
    if (a.status === 409) { toast(why(a)); await loadReleases(); return propose(); }
    if (a.status !== 200) return toast(why(a));
    set({ sheet: { kind: "milestones", plan: null, save: "saving" } });
    write("replace");
    toast(a.body.said || "The plan is applied: " + (a.body.moved || 0) + " tickets moved. The factory takes them in this order.");
    await Promise.all([loadReleases(), loadTickets()]);
    saving("saved");
  }
  /** @param {any} pin @param {string} to @param {number} atIndex */
  async function move(pin, to, atIndex) {
    const slot = ((S().releases || {}).slots || []).find((/** @type {any} */ x) => x.slot === to);
    const end = slot ? slot.units.length : 0;
    saving("saving");
    const a = await call("POST", api + "/releases/move", { pin, to, at: atIndex < 0 ? end : atIndex });
    if (a.status !== 200) { saving("idle"); toast(why(a)); return loadReleases(); }
    await Promise.all([loadReleases(), loadTickets()]);
    saving("saved");
    const n = pin.issue || pin.epic, s2 = ((S().releases || {}).slots || []).find((/** @type {any} */ x) => x.slot === to);
    const place = s2 ? s2.units.findIndex((/** @type {any} */ u) => (u.pin.issue || u.pin.epic) === n) + 1 : 0;
    toast(a.body.said || (pin.epic ? "Epic #" + n + " moved with its tickets, since an epic ships as one." : "#" + n + " is in " + minor(s2 ? s2.title : to) + " now" + (place ? ", " + ordinal(place) + " in line." : ".")));
  }
  /** @param {number} n @param {any} action */
  async function act(n, action) {
    const key = "act:" + n + ":" + action.kind + (action.choice ? ":" + action.choice : "");
    store.busy(key, true);
    const a = await call("POST", api + "/t/" + n + "/act", action);
    store.busy(key, false);
    if (a.status !== 200) { toast(why(a)); return loadView(n); }
    if (a.body.view) set({ view: { ...a.body.view, issue: a.body.view.issue || n } });
    closeSheet();
    if (S().cur.n !== n) openTicket(n);
    loadTickets();
  }

  // ---- Lists ----
  /** @param {import("./obeya-route.js").ListRoute} l @param {string} [q] @param {"push" | "replace"} [mode] */
  function openList(l, q = "", mode = "push") {
    if (l.kind === "search") { set({ listQ: q, listHits: null }); searchFor(q).then((h) => set({ listHits: h })); }
    const sp = spec({ ...S(), list: l }, Date.now() + S().skew);
    set({ list: { ...l, sort: l.sort || sp.sort, dir: l.dir || sp.dir }, mega: null });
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

  // ---- Confirms ----
  /** @param {string} title @param {(string | Node)[]} parts @param {string} keepLabel @param {[string, string, () => Promise<void>][]} presses label, busy label, what it does */
  function ask(title, parts, keepLabel, presses) {
    const h = el("h2", null, title), ft = el("div", "obeya-confirm-foot"), keep = button("obeya-btn", keepLabel, () => confirmDlg.close());
    h.id = "obeya-confirm-title";
    ft.append(keep);
    for (const [label, busyLabel, fn] of presses) {
      const b = button("obeya-btn", label, async () => {
        b.disabled = true;
        b.setAttribute("aria-busy", "true");
        b.textContent = busyLabel;
        await fn();
        confirmDlg.close();
      });
      if (label === presses[presses.length - 1][0]) b.classList.add("obeya-danger");
      ft.append(b);
    }
    confirmDlg.replaceChildren(h, ...parts, ft);
    confirmDlg.showModal();
    keep.focus();
  }
  /** @param {string} cid */
  function askRemove(cid) {
    const c = S().chats.find((x) => x.cid === cid);
    if (!c) return;
    const n = c.kind === "ticket" ? c.ticket : c.filed, draft = !c.filed && (c.draft === "open" || c.draft === "kept");
    /** @param {boolean} log @param {boolean} [answers] */
    const remove = async (log, answers = false) => {
      const a = await call("DELETE", api + "/chats/" + cid, { log, answers_ask: answers });
      // The millwright asks on this ticket: the logbook entry would be the
      // answer, so the person chooses (A15). Opened once this dialog closes.
      if (a.status === 409 && a.body && a.body.ask && n) { w.setTimeout(() => askAnswer(n, a, () => remove(true, true)), 0); return; }
      if (a.status !== 200) return toast(why(a));
      gone(cid);
      toast(log && a.body.logged ? "Added to the logbook of #" + n + ", and the chat is removed." : "The chat is removed.");
    };
    /** @type {[string, string, () => Promise<void>][]} */
    const presses = n ? [["Add to logbook, then remove", "Adding to the logbook…", () => remove(true)]] : [];
    presses.push(["Remove chat", "Removing…", () => remove(false)]);
    ask("Remove this chat?", [el("p", "obeya-confirm-what", chatTitle(c)),
      el("p", null, "This conversation is kept only here. It is not part of " + (n ? "#" + n + " or its logbook" : "any ticket or logbook") + ", so once it is removed it cannot be brought back."),
      el("p", "obeya-confirm-note", n ? "#" + n + " and its comments stay just as they are." : draft ? "The draft in it has not been filed, so it goes too." : c.kind === "epic" ? "The epic and its tickets stay just as they are." : "No ticket changes.")],
    "Keep it", presses);
  }
  /**
   * A comment would answer the millwright's open ask: its options, or the
   * comment itself as the answer.
   * @param {number} n @param {import("./obeya-api.js").Answer} a @param {() => Promise<void>} asAnswer
   */
  function askAnswer(n, a, asAnswer) {
    const k = a.body.ask;
    /** @type {[string, string, () => Promise<void>][]} */
    const presses = (k.options || []).map((/** @type {string} */ o) => [o, "Posting…", () => answer(n, o)]);
    presses.push(["Post it as my answer", "Posting…", asAnswer]);
    ask("The millwright asks on #" + n, [el("p", "obeya-confirm-what", k.question || ""), el("p", null, why(a))], "Keep it", presses);
  }
  /** @param {number} n @param {string} text */
  async function answer(n, text) {
    store.busy("answer:" + n, true);
    const a = await call("POST", api + "/t/" + n + "/comment", { text, answers_ask: true });
    store.busy("answer:" + n, false);
    toast(a.status === 200 ? "Your answer is posted on #" + n + "." : why(a));
    loadView(n);
  }
  function askClear() {
    const s = S(), n = s.chats.filter((c) => c.title || c.kind !== "wizard").length, drafts = s.chats.filter((c) => !c.filed && c.draft === "open").length;
    const ul = el("ul", "obeya-purge-list");
    for (const t of [n + " chats, with everything said in them", drafts ? drafts + " unfiled draft" + (drafts === 1 ? "" : "s") : "", s.pins.length + " pinned chats", s.recent.length + " recently opened tickets"]) if (t) ul.append(el("li", null, t));
    ask("Clear all your history?", [el("p", "obeya-confirm-what", "This removes, for @" + s.login + " only:"), ul,
      el("p", null, "None of this is part of any ticket or logbook, so once it is cleared it cannot be brought back."),
      el("p", "obeya-confirm-note", "Tickets, comments and logbooks stay just as they are. Your anchored menus stay too.")],
    "Keep my history", [["Clear all my history", "Clearing…", async () => {
      const a = await call("POST", "/api/history/clear", { confirm: "clear" });
      if (a.status !== 200) return toast(why(a));
      set({ chats: [], pins: [], recent: [], needs: S().needs.filter((x) => !x.cid) });
      clearSearch();
      newChat("replace");
      toast("Your history is cleared. No ticket changed.");
    }]]);
  }
  /** @param {string} cid */
  function gone(cid) {
    set({ chats: S().chats.filter((c) => c.cid !== cid), pins: S().pins.filter((p) => p !== cid), needs: S().needs.filter((x) => x.cid !== cid) });
    if (S().q) query(S().q, true);
    if (S().cur.cid === cid) newChat("replace");
  }
  /** @param {string} cid @param {boolean} on */
  async function pin(cid, on) {
    store.busy("pin:" + cid, true);
    const a = await call("POST", api + "/chats/" + cid + "/pin", { on });
    store.busy("pin:" + cid, false);
    if (a.status !== 200) return toast(why(a));
    const pins = a.body.pins || [];
    set({ pins, chats: S().chats.map((c) => ({ ...c, pinned: pins.includes(c.cid) })) });
    const c = S().cur.chat;
    if (c) setCur({ chat: { ...c, pinned: pins.includes(c.cid) } });
  }

  // ---- Signing in and out ----
  /** @param {string} text */
  function signedOut(text) {
    if (S().phase === "signin") return;
    endLive();
    set({ phase: "signin" });
    const card = el("div", "obeya-signed-out"), inner = el("div"), msg = el("p");
    const go = button("obeya-btn obeya-primary", "Sign in", async () => {
      go.disabled = true;
      go.setAttribute("aria-busy", "true");
      const ok = await signIn(w, landing, async (code, verifier) => (await call("POST", "/api/session", { code, verifier })).status === 200);
      go.disabled = false;
      go.removeAttribute("aria-busy");
      if (!ok) { msg.textContent = "The sign-in did not finish. Allow pop-ups for this page, then press Sign in again."; return; }
      card.remove();
      set({ phase: "loading" });
      boot();
    });
    // The server's sentence may already say the chats are kept.
    const head = (text || "Sign in to carry on.").replace(/\s*Your chats are kept\.\s*$/, "") || "Sign in to carry on.";
    inner.append(face("obeya-hello-face"), el("h1", null, head), el("p", null, "Your chats are kept."), go, msg);
    card.append(inner);
    body.append(card);
  }

  // ---- The live stream ----
  /** @param {any} e */
  function live(e) {
    const s = S();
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
    else if (e.kind === "tickets") set({ tickets: e.tickets || [], down: false });
    else if (e.kind === "releases") loadReleases();
    else if (e.kind === "ticket" && (e.n === s.cur.n || e.n === sheetTicket())) loadView(e.n);
    else if (e.kind === "signed_out") signedOut(e.error || "");
  }
  function startLive() {
    endLive();
    endLive = follow({ fetch, url: api + "/live", each: live, alive: () => alive && !!d.defaultView, wait,
      stop: (text, status) => { if (status === 401) signedOut(text); else if (text) toast(text); } });
  }

  // ---- Showing what an address names ----
  /** @param {Route} r */
  async function apply2(r) {
    applying = true;
    try {
      const s = S(), c = s.cur, rc = r.chat;
      const same = rc ? (rc.n ? c.n === rc.n && !c.missing : c.cid === rc.cid && !c.missing) : !c.cid && !c.n && !c.missing;
      if (!same) {
        if (rc && rc.n) openTicket(rc.n, r.m, "replace");
        else if (rc) openChat(rc.cid || "", r.m, "replace");
        else newChat("replace");
      } else if (r.m !== c.found) setCur({ found: r.m });
      if (r.q !== (s.folded ? "" : s.q) && !(r.list && r.list.kind === "search")) { if (r.q) query(r.q, true); else { clearSearch(); } }
      const view = r.view;
      if (!view) set({ sheet: null });
      else if (!S().sheet || S().sheet?.kind !== view || (view === "milestones" && !!(S().sheet?.plan || S().sheet?.want) !== r.plan)) {
        if (view === "milestones" && S().sheet && S().sheet?.kind === "milestones" && !r.plan) set({ sheet: { kind: "milestones", plan: null, save: "idle" } });
        else openSheet(view, view === "milestones" && r.plan ? true : null);
      }
      if (!r.list) set({ list: null });
      else openList(r.list, r.q, "replace");
    } finally { applying = false; }
    write("replace");
  }

  // ---- What the islands say ----
  /** @type {Record<string, (d: any) => void>} */
  const on = {
    "obeya-topbar:menu": (x) => set({ mega: S().mega === x.which ? null : x.which }),
    "obeya-dock:menu": (x) => set({ mega: x.which }),
    "obeya-mega:close": () => set({ mega: null }),
    "obeya-mega:open-ticket": (x) => openTicket(x.n),
    "obeya-mega:open-chat": (x) => openChat(x.cid),
    "obeya-mega:list": (x) => openList(x),
    "obeya-dock:list": (x) => openList(x),
    "obeya-side:list": (x) => openList(x),
    "obeya-mega:board": () => openSheet("milestones"),
    "obeya-mega:pin": (x) => pin(x.cid, x.on),
    "obeya-side:pin": (x) => pin(x.cid, x.on),
    "obeya-chat:pin": (x) => pin(x.cid, x.on),
    "obeya-side:remove": (x) => askRemove(x.cid),
    "obeya-chat:remove": (x) => askRemove(x.cid),
    "obeya-side:new-chat": () => newChat(),
    "obeya-chat:new-chat": () => newChat(),
    "obeya-side:open-chat": (x) => openChat(x.cid),
    "obeya-side:open-ticket": (x) => openTicket(x.n),
    "obeya-side:tab": (x) => set({ tab: x.tab }),
    "obeya-chat:start": (x) => say(x.text),
    "obeya-composer:send": (x) => say(x.text),
    "obeya-composer:wait": () => toast("A file is still uploading. It is sent as soon as it is done."),
    "obeya-composer:too-big": (x) => toast(x.name + " is larger than 10 MB, so it was not added."),
    "obeya-composer:detach": (x) => set({ uploads: S().uploads.filter((u) => u.key !== x.key) }),
    "obeya-composer:attach": async (x) => {
      set({ uploads: S().uploads.concat([{ key: x.key, name: x.name, size: x.size, id: null }]) });
      const c = await ensureChat();
      const a = c ? await call("POST", api + "/chats/" + c.cid + "/files", { name: x.name, data: x.data }) : { status: 0, body: {} };
      if (a.status !== 201) { toast(why(a)); return set({ uploads: S().uploads.filter((u) => u.key !== x.key) }); }
      set({ uploads: S().uploads.map((u) => (u.key === x.key ? { ...u, id: a.body.file.id } : u)) });
    },
    "obeya-chat:choose": async (x) => {
      const b = await chatCall("choose", { seq: x.seq, choice: x.choice }, "choose:" + x.seq + ":" + x.choice);
      const go = b && b.go;
      if (!go) return;
      if (go.cid) openChat(go.cid);
      else if (go.ticket) openTicket(go.ticket);
      else if (go.view === "milestones") openSheet("milestones", go.plan === "auto" ? true : null);
    },
    "obeya-chat:press": (x) => chatCall("press", { seq: x.seq }, "press:" + x.seq).then((b) => { if (b) loadTickets(); }),
    "obeya-chat:draft": async (x) => {
      const b = await chatCall("draft", { split: x.split, subs: x.subs }, "draft");
      if (b && b.draft) setCur({ lines: S().cur.lines.map((l) => (l.seq === x.seq ? { ...l, draft: b.draft } : l)) });
    },
    "obeya-chat:file": (x) => file(x.seq),
    "obeya-ticket:file": (x) => { closeSheet(); file(x.seq); },
    "obeya-chat:keep": async () => { if (await chatCall("draft/keep", {}, "keep:" + S().cur.cid)) reloadChat(); },
    "obeya-chat:change": () => { closeSheet(); set({ prefill: { text: "Change the ticket: ", k: Date.now() } }); },
    "obeya-ticket:change": () => { closeSheet(); set({ prefill: { text: "Change the ticket: ", k: Date.now() } }); },
    "obeya-chat:view-ticket": () => openSheet("ticket"),
    "obeya-chat:copied": (x) => toast(x.ok ? "Copied " + x.ref + ". Mention it in another chat to bring this one in." : "Copy this to mention the chat: " + x.ref),
    "obeya-ticket:close": closeSheet, "obeya-board:close": closeSheet, "obeya-commands:close": closeSheet,
    "obeya-ticket:act": (x) => act(x.n, x.action),
    "obeya-ticket:move": (x) => move({ issue: x.n }, x.to, -1),
    "obeya-ticket:open-ticket": (x) => openTicket(x.n),
    "obeya-ticket:answer": (x) => answer(x.n, x.text),
    "obeya-chat:answer": (x) => answer(x.n, x.text),
    "obeya-board:open-ticket": (x) => openTicket(x.n),
    "obeya-board:propose": () => propose(),
    "obeya-board:cancel": () => { set({ sheet: { kind: "milestones", plan: null, save: "idle" } }); write("replace"); },
    "obeya-board:apply": () => apply(),
    "obeya-board:move": (x) => move(x.pin, x.to, x.at),
    "obeya-list:close": closeList,
    "obeya-list:sort": (x) => { const l = S().list; if (l) { set({ list: { ...l, sort: x.sort, dir: x.dir } }); write("replace"); } },
    "obeya-list:filter": (x) => { const l = S().list; if (l) { set({ list: { ...l, filter: x.filter.trim() || undefined } }); write("replace"); } },
    "obeya-list:open": (x) => { set({ list: null }); if (x.cid) openChat(x.cid, x.seq || null, "replace"); else openTicket(x.n, null, "replace"); write("replace"); },
    "obeya-search:query": (x) => query(x.q),
    "obeya-search:fold": () => { if (!S().folded) { set({ folded: true }); write("replace"); } },
    "obeya-search:unfold": () => { if (S().folded) { set({ folded: false }); write("replace"); } },
    "obeya-search:open-ticket": (x) => { clearSearch(); openTicket(x.n); },
    "obeya-search:open-at": (x) => { clearSearch(); openChat(x.cid, x.seq); },
    "obeya-search:list": (x) => { const q = S().q; clearSearch(); openList({ kind: "search", in: x.in }, q); },
    "obeya-dock:anchor": (x) => anchor(x.which, x.on),
    "obeya-mega:anchor": (x) => anchor(x.which, x.on),
    "obeya-commands:save": async (x) => {
      if (!/^[a-z][a-z0-9-]*$/.test(x.name) || S().commands.some((c) => c.builtin && c.name === x.name)) { store.busy("cmd:new", false); set({ commands: [...S().commands] }); return toast("Use lowercase letters, digits and dashes, and a name not built in."); }
      store.busy("cmd:new", true);
      const a = await call("POST", api + "/commands", x);
      store.busy("cmd:new", false);
      if (a.status !== 201 && a.status !== 200) { set({ commands: [...S().commands] }); return toast(why(a)); }
      toast("Saved /" + x.name + ".");
      loadState();
    },
    "obeya-commands:share": (x) => cmd("PATCH", x.name, { shared: x.shared }, x.shared ? "/" + x.name + " is shared with the team." : "/" + x.name + " is yours only."),
    "obeya-commands:delete": (x) => cmd("DELETE", x.name, undefined, "/" + x.name + " is deleted."),
    "obeya-account:commands": () => openSheet("commands"),
    "obeya-account:clear": askClear,
    "obeya-account:signout": async () => {
      await call("POST", "/api/signout", {});
      signedOut("You are signed out.");
    },
  };
  /** @param {number} seq */
  async function file(seq) {
    const c = S().cur.chat;
    if (!c) return;
    const b = await chatCall("draft/file", {}, "file:" + c.cid);
    if (b) { loadTickets(); reloadChat(); }
  }
  /** @param {string} which @param {boolean} v */
  async function anchor(which, v) {
    const want = { ...S().anchors, [which]: v };
    const a = await call("PUT", api + "/anchors", want);
    if (a.status !== 200) return toast(why(a));
    set({ anchors: { tasks: !!a.body.tasks, milestones: !!a.body.milestones } });
    toast(v ? (which === "tasks" ? "Tasks" : "Milestones") + " stays open under the bar for you." : "Unanchored.");
  }
  /** @param {string} method @param {string} name @param {any} b @param {string} said */
  async function cmd(method, name, b, said) {
    store.busy("cmd:" + name, true);
    const a = await call(method, api + "/commands/" + encodeURIComponent(name), b);
    store.busy("cmd:" + name, false);
    if (a.status !== 200) return toast(why(a));
    toast(said);
    loadState();
  }
  const handlers = Object.entries(on).map(([name, fn]) => {
    /** @param {Event} e */
    const h = (e) => fn(/** @type {CustomEvent} */ (e).detail || {});
    d.addEventListener(name, h);
    return () => d.removeEventListener(name, h);
  });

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
  /** @param {KeyboardEvent} e */
  const keys = (e) => {
    if (e.key !== "Escape") return;
    if (S().mega && !d.querySelector("dialog[open]")) set({ mega: null });
    if (body.classList.contains("obeya-side-open")) body.classList.remove("obeya-side-open");
  };
  const pop = () => apply2(at(w.location, base));
  d.addEventListener("click", inPage);
  d.addEventListener("click", outside);
  d.addEventListener("keydown", keys);
  w.addEventListener("popstate", pop);

  // The dialogs follow the store; closing one by Escape takes its view out
  // of the address.
  for (const [dlg, key] of /** @type {[HTMLDialogElement, "sheet" | "list"][]} */ ([[sheetDlg, "sheet"], [listDlg, "list"]])) {
    dlg.addEventListener("close", () => { if (S()[key]) { set({ [key]: null }); write("replace"); } });
    dlg.addEventListener("click", (e) => { if (e.target === dlg) { set({ [key]: null }); write("replace"); } });
  }
  const sideToggle = d.getElementById("obeya-side-toggle"), sideN = d.getElementById("obeya-side-n");
  if (sideToggle) sideToggle.addEventListener("click", () => { const open = !body.classList.contains("obeya-side-open"); body.classList.toggle("obeya-side-open", open); sideToggle.setAttribute("aria-expanded", String(open)); });
  const scrim = d.getElementById("obeya-side-scrim");
  if (scrim) scrim.addEventListener("click", () => body.classList.remove("obeya-side-open"));
  const searchToggle = d.getElementById("obeya-search-toggle");
  if (searchToggle) searchToggle.addEventListener("click", (e) => { e.stopPropagation(); body.classList.add("obeya-search-open"); /** @type {HTMLElement} */ (d.getElementById("obeya-q")).focus(); });
  store.subscribe(() => {
    const s = S();
    if (s.sheet && !sheetDlg.open) sheetDlg.showModal();
    if (!s.sheet && sheetDlg.open) sheetDlg.close();
    sheetDlg.classList.toggle("obeya-wide", !!s.sheet && s.sheet.kind === "milestones");
    if (s.list && !listDlg.open) listDlg.showModal();
    if (!s.list && listDlg.open) listDlg.close();
    const needs = s.needs.filter((x) => !x.cid || x.cid !== s.cur.cid);
    if (sideN) { sideN.hidden = !needs.length; sideN.textContent = String(needs.length); }
    if (sideToggle) sideToggle.classList.toggle("obeya-nudge", needs.some((x) => x.cid));
    body.dataset.obeyaLogin = s.login;
    body.setAttribute("aria-busy", String(s.phase === "loading"));
  });

  for (const def of [topbar, mega, dock, side, chat, composer, search, ticket, board, list, commands, account]) def(w, store);
  defineToast(w);

  async function boot() {
    const first = at(w.location, base);
    // A plan named by the address is asked for at once: it takes the longest.
    if (first.view === "milestones" && first.plan && !planning) planning = call("POST", api + "/releases/plan", {});
    const ok = await Promise.all([loadState(), loadTickets(), loadReleases()]).then(([x]) => x);
    if (!ok || !alive) return;
    await apply2(at(w.location, base));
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
    store,
    stop() {
      alive = false;
      store.close();
      endLive();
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
