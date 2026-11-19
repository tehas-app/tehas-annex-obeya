// What the page does when the person presses: sending, choosing, filing,
// the presses of the ticket view and the board, the Auto release plan,
// anchors, commands, files, and the dialogs that ask first. Loaded once the
// first view is drawn. Each takes the page's context, P. A refused or stale
// press reads its view again and says why in industry's words.
import { button, el } from "./obeya-kit.js";
import { why } from "./obeya-api.js";
import { chatTitle, minor, stageName } from "./obeya-text.js";
import { ticketOf } from "./obeya-store.js";
import { note } from "./obeya-change.js";

/**
 * The page's context, from obeya-page.js.
 * @typedef {{ S: () => import("./obeya-store.js").State, set: (p: Partial<import("./obeya-store.js").State>) => void, [k: string]: any }} Page
 */

/**
 * What the islands loaded later say, by event, as the page hears the first
 * view's: "<islands>:<verb>".
 * @param {Page} P @returns {Record<string, (x: any) => any>}
 */
export function events(P) {
  const { S, set } = P;
  // Presses made in the person's other windows, to say who changed a view.
  P.peers = P.w.BroadcastChannel ? new P.w.BroadcastChannel("obeya-presses:" + P.f) : null;
  if (P.peers) P.peers.onmessage = (/** @type {MessageEvent} */ e) => { if (typeof e.data === "string") P.there.set(e.data, Date.now()); };
  return {
    "dock:menu": (x) => set({ mega: x.which }),
    "mega:close": () => set({ mega: null }),
    "mega board ticket:open-ticket": (x) => P.openTicket(x.n),
    "search:open-ticket": (x) => { P.clearSearch(); P.openTicket(x.n); },
    "mega:open-chat": (x) => P.openChat(x.cid),
    "mega dock:list": (x) => P.openList(x),
    "mega:board": () => P.openSheet("milestones"),
    "mega:pin": (x) => pin(P, x.cid, x.on),
    "ticket:file": () => file(P),
    "ticket:change": () => change(P),
    "ticket board commands:close": () => P.closeSheet(),
    "ticket:act": (x) => act(P, x.n, x.action),
    "ticket:move": (x) => move(P, { issue: x.n }, x.to, -1),
    "ticket:answer": (x) => answer(P, x.n, x.text),
    "board:propose": () => propose(P),
    "board:cancel": () => { set({ sheet: { kind: "milestones", plan: null, save: "idle" } }); P.write("replace"); },
    "board:apply": () => apply(P),
    "board:move": (x) => move(P, x.pin, x.to, x.at),
    "list:close": () => P.closeList(),
    "list:sort": (x) => { const l = S().list; if (l) { set({ list: { ...l, sort: x.sort, dir: x.dir } }); P.write("replace"); } },
    "list:filter": (x) => { const l = S().list; if (l) { set({ list: { ...l, filter: x.filter.trim() || undefined } }); P.write("replace"); } },
    "list:open": (x) => { set({ list: null }); if (x.cid) P.openChat(x.cid, x.seq || null, "replace"); else P.openTicket(x.n, null, "replace"); P.write("replace"); },
    "search:fold": () => { if (!S().folded) { set({ folded: true }); P.write("replace"); } },
    "search:open-at": (x) => { P.clearSearch(); P.openChat(x.cid, x.seq); },
    "search:list": (x) => { const q = S().q; P.clearSearch(); P.openList({ kind: "search", in: x.in }, q); },
    "dock mega:anchor": (x) => anchor(P, x.which, x.on),
    "commands:save": (x) => saveCommand(P, x),
    "commands:share": (x) => command(P, "PATCH", x.name, { shared: x.shared }, x.shared ? "/" + x.name + " is shared with the team." : "/" + x.name + " is yours only."),
    "commands:delete": (x) => command(P, "DELETE", x.name, undefined, "/" + x.name + " is deleted."),
    "account:commands": () => P.openSheet("commands"),
    "account:clear": () => askClear(P),
    "account:signout": async () => { await P.call("POST", "/api/signout", {}); P.signedOut("You are signed out."); },
  };
}

/** A press this long ago is still the one a change on the live stream answers. */
const RECENT = 15000;

/** A press on its way, on a ticket ("t:431") or on the releases. @param {Page} P @param {string[]} keys */
function pressed(P, ...keys) {
  for (const k of keys) { P.here.set(k, Date.now()); if (P.peers) P.peers.postMessage(k); }
}
/** @param {Map<string, number>} m @param {string[]} keys */
const recent = (m, keys) => keys.some((k) => Date.now() - (m.get(k) || 0) < RECENT);

/**
 * The open view changed under the person: a quiet note says what and who.
 * From the ticket's row ("row"), its view ("view"), or the board.
 * @param {Page} P @param {number} n @param {any} was @param {any} now @param {"row" | "view" | "releases"} from
 */
export function told(P, n, was, now, from) {
  const keys = from === "releases" ? ["releases"] : ["t:" + n, "releases"], who = { here: recent(P.here, keys), there: recent(P.there, keys) };
  /** @param {any} t */
  const row = (t) => ({ stage: stageName(t.stage), release: t.release || null, hold: !!t.hold });
  /** @param {any} v */
  const acts = (v) => ({ acts: ((v.millwright && v.millwright.acts) || []).length });
  const text = from === "releases" ? note({ releases: true, ...who }) : was && now ? note({ n, ...(from === "row" ? { was: row(was), now: row(now) } : { was: acts(was), now: acts(now) }), ...who }) : null;
  if (text) P.toast(text);
}

// ---- Presses in the chat ----

/** The chat in view, made on the server if it is new. @param {Page} P @returns {Promise<any>} */
async function ensureChat(P) {
  const c = P.S().cur;
  if (c.chat) return c.chat;
  const a = await P.call("POST", P.api + "/chats", {});
  if (a.status !== 201 && a.status !== 200) { P.toast(why(a)); return null; }
  P.upsertChat(a.body.chat);
  P.setCur({ cid: a.body.chat.cid, chat: a.body.chat });
  P.write("replace");
  return a.body.chat;
}

/** The person's message: shown at once, then sent; a stale version is sent once more. @param {Page} P @param {string} text */
export async function say(P, text) {
  const { S, set, setCur, store } = P, s = S();
  if (text === "/commands" || text.startsWith("/commands ")) return P.openSheet("commands");
  const find = text.match(/^\/find\s*(.*)$/s);
  if (find) return P.query(find[1], true);
  if (s.cur.missing) P.newChat("replace");
  const t = ticketOf(s, s.cur.n), frozen = !!(t && t.frozen && (!s.cur.chat || s.cur.chat.kind === "ticket"));
  const last = Math.max(0, ...S().cur.lines.map((l) => l.seq));
  setCur({ lines: S().cur.lines.concat([{ seq: 0, at: Date.now() + s.skew, who: "person", text, queued: frozen ? "waiting" : null, after: last }]) });
  store.busy("say", !frozen);
  const files = S().uploads.filter((u) => u.id).map((u) => u.id);
  set({ uploads: [] });
  const c = await ensureChat(P);
  if (!c) return store.busy("say", false);
  if (!frozen) P.upsertChat({ ...c, busy: true, at: Date.now() + S().skew });
  for (let i = 0; i < 2; i++) {
    const ch = S().chats.find((x) => x.cid === c.cid) || c;
    const a = await P.call("POST", P.api + "/chats/" + c.cid + "/say", { text, files, version: ch.version });
    if (a.status === 202 || a.status === 200) {
      store.busy("say", false);
      const lines = S().cur.lines;
      if (S().cur.cid === c.cid && a.body.line && !lines.some((l) => l.seq === a.body.line.seq)) {
        const i2 = lines.findIndex((l) => !l.seq && l.text === text);
        setCur({ lines: i2 < 0 ? lines.concat([a.body.line]) : lines.map((l, k) => (k === i2 ? a.body.line : l)) });
      }
      if (a.body.version) P.upsertChat({ ...(S().chats.find((x) => x.cid === c.cid) || c), version: a.body.version });
      return;
    }
    if (a.status === 409 && a.body.stale) { P.upsertChat({ ...ch, version: a.body.version }); continue; }
    store.busy("say", false);
    P.upsertChat({ ...ch, busy: false });
    setCur({ lines: S().cur.lines.filter((l) => l.seq || l.text !== text) });
    set({ prefill: { text, k: Date.now() } });
    return P.toast(why(a));
  }
}

/**
 * A call about the chat in view that carries its version; a refused one
 * reads the chat again.
 * @param {Page} P @param {string} path @param {any} b @param {string} key
 */
async function chatCall(P, path, b, key) {
  const c = P.S().cur.chat;
  if (!c) return null;
  if (c.ticket) pressed(P, "t:" + c.ticket);
  P.store.busy(key, true);
  const a = await P.call(path === "draft" ? "PATCH" : "POST", P.api + "/chats/" + c.cid + "/" + path, { ...b, version: c.version });
  P.store.busy(key, false);
  if (a.body && a.body.version) { const now = P.S().chats.find((x) => x.cid === c.cid); if (now) P.upsertChat({ ...now, version: a.body.version }); }
  if (a.status >= 300) { P.toast(why(a)); P.reloadChat(); return null; }
  return a.body;
}

/** @param {Page} P @param {number} seq */
export async function press(P, seq) {
  if (await chatCall(P, "press", { seq }, "press:" + seq)) P.loadTickets();
}

/** The draft split, or kept as one. @param {Page} P @param {{ seq: number, split: boolean, subs: boolean[] }} x */
export async function draft(P, x) {
  const b = await chatCall(P, "draft", { split: x.split, subs: x.subs }, "draft");
  if (b && b.draft) P.setCur({ lines: P.S().cur.lines.map((l) => (l.seq === x.seq ? { ...l, draft: b.draft } : l)) });
}

/** @param {Page} P */
export async function file(P) {
  P.closeSheet();
  const c = P.S().cur.chat;
  if (c && await chatCall(P, "draft/file", {}, "file:" + c.cid)) { P.loadTickets(); P.reloadChat(); }
}

/** @param {Page} P */
export async function keep(P) {
  if (await chatCall(P, "draft/keep", {}, "keep:" + P.S().cur.cid)) P.reloadChat();
}

/** @param {Page} P */
export function change(P) {
  P.closeSheet();
  P.set({ prefill: { text: "Change the ticket: ", k: Date.now() } });
}

/** An answer to the millwright's open ask. @param {Page} P @param {number} n @param {string} text */
export async function answer(P, n, text) {
  pressed(P, "t:" + n);
  P.store.busy("answer:" + n, true);
  const a = await P.call("POST", P.api + "/t/" + n + "/comment", { text, answers_ask: true });
  P.store.busy("answer:" + n, false);
  P.toast(a.status === 200 ? "Your answer is posted on #" + n + "." : why(a));
  P.loadView(n);
}

/** @param {Page} P @param {string} cid @param {boolean} on */
export async function pin(P, cid, on) {
  const { S, set } = P;
  P.store.busy("pin:" + cid, true);
  const a = await P.call("POST", P.api + "/chats/" + cid + "/pin", { on });
  P.store.busy("pin:" + cid, false);
  if (a.status !== 200) { P.toast(why(a)); return P.loadState(); }
  const pins = a.body.pins || [], c = S().cur.chat;
  set({ pins, chats: S().chats.map((x) => ({ ...x, pinned: pins.includes(x.cid) })) });
  if (c) P.setCur({ chat: { ...c, pinned: pins.includes(c.cid) } });
}

// ---- The views over the chat ----

/** "1st", "2nd", "11th". @param {number} k */
export const ordinal = (k) => k + (k % 10 === 1 && k % 100 !== 11 ? "st" : k % 10 === 2 && k % 100 !== 12 ? "nd" : k % 10 === 3 && k % 100 !== 13 ? "rd" : "th");

/** @param {Page} P */
export async function propose(P) {
  const { S, set, store } = P;
  store.busy("plan", true);
  const a = await (P.planning || P.call("POST", P.api + "/releases/plan", {}));
  P.planning = null;
  store.busy("plan", false);
  if (a.status !== 200 || !a.body.plan) {
    if (S().sheet?.want) set({ sheet: { kind: "milestones", plan: null, save: "idle" } });
    P.write("replace");
    return P.toast(why(a));
  }
  if (S().sheet?.kind === "milestones") { set({ sheet: { kind: "milestones", plan: a.body, save: "idle" } }); P.write("replace"); }
}

/** @param {Page} P @param {string} saved */
const saving = (P, saved) => { const sh = P.S().sheet; P.set({ sheet: sh ? { ...sh, save: saved } : null }); };

/** The plan, applied on the board it was made from; 409 when that board changed. @param {Page} P */
export async function apply(P) {
  const sh = P.S().sheet;
  if (!sh || !sh.plan) return;
  pressed(P, "releases");
  P.store.busy("apply", true);
  const a = await P.call("POST", P.api + "/releases/apply", { basis: sh.plan.plan.basis });
  P.store.busy("apply", false);
  if (a.status === 409) { P.toast(why(a)); await P.loadReleases(); return propose(P); }
  if (a.status !== 200) { P.toast(why(a)); return P.loadReleases(); }
  P.set({ sheet: { kind: "milestones", plan: null, save: "saving" } });
  P.write("replace");
  P.toast(a.body.said || "The plan is applied: " + (a.body.moved || 0) + " tickets moved. The factory takes them in this order.");
  await Promise.all([P.loadReleases(), P.loadTickets()]);
  saving(P, "saved");
}

/**
 * A move on the board it was made on: one landing after another's is
 * refused, and the board read again.
 * @param {Page} P @param {any} pin @param {string} to @param {number} at
 */
export async function move(P, pin, to, at) {
  /** @returns {any[]} */
  const slots = () => (P.S().releases || {}).slots || [];
  const slot = slots().find((x) => x.slot === to), n = pin.issue || pin.epic;
  pressed(P, "releases", "t:" + n);
  saving(P, "saving");
  const a = await P.call("POST", P.api + "/releases/move", { pin, to, at: at < 0 ? (slot ? slot.units.length : 0) : at, basis: P.S().releases?.basis });
  if (a.status !== 200) { saving(P, "idle"); P.toast(why(a)); return P.loadReleases(); }
  await Promise.all([P.loadReleases(), P.loadTickets()]);
  saving(P, "saved");
  const s2 = slots().find((x) => x.slot === to);
  const place = s2 ? s2.units.findIndex((/** @type {any} */ u) => (u.pin.issue || u.pin.epic) === n) + 1 : 0;
  P.toast(a.body.said || (pin.epic ? "Epic #" + n + " moved with its tickets, since an epic ships as one." : "#" + n + " is in " + minor(s2 ? s2.title : to) + " now" + (place ? ", " + ordinal(place) + " in line." : ".")));
}

/** A press on a ticket, as industry's ticket page makes it. @param {Page} P @param {number} n @param {any} action */
export async function act(P, n, action) {
  const key = "act:" + n + ":" + action.kind + (action.choice ? ":" + action.choice : "");
  pressed(P, "t:" + n);
  P.store.busy(key, true);
  const a = await P.call("POST", P.api + "/t/" + n + "/act", action);
  P.store.busy(key, false);
  if (a.status !== 200) { P.toast(why(a)); return Promise.all([P.loadView(n), P.loadTickets()]); }
  if (a.body.view) P.set({ view: { ...a.body.view, issue: a.body.view.issue || n } });
  P.closeSheet();
  if (P.S().cur.n !== n) P.openTicket(n);
  P.loadTickets();
}

/** A choice in a line; where it leads opens. @param {Page} P @param {any} x */
export async function choose(P, x) {
  const b = await chatCall(P, "choose", { seq: x.seq, choice: x.choice }, "choose:" + x.seq + ":" + x.choice);
  const go = b && b.go;
  if (!go) return;
  if (go.cid) P.openChat(go.cid);
  else if (go.ticket) P.openTicket(go.ticket);
  else if (go.view === "milestones") P.openSheet("milestones", go.plan === "auto" ? true : null);
}

/** @param {Page} P @param {string} which @param {boolean} v */
export async function anchor(P, which, v) {
  const a = await P.call("PUT", P.api + "/anchors", { ...P.S().anchors, [which]: v });
  if (a.status !== 200) { P.toast(why(a)); return P.loadState(); }
  P.set({ anchors: { tasks: !!a.body.tasks, milestones: !!a.body.milestones } });
  P.toast(v ? (which === "tasks" ? "Tasks" : "Milestones") + " stays open under the bar for you." : "Unanchored.");
}

/** @param {Page} P @param {{ name: string, text: string, shared?: boolean }} x */
export async function saveCommand(P, x) {
  const { S, set, store } = P;
  if (!/^[a-z][a-z0-9-]*$/.test(x.name) || S().commands.some((c) => c.builtin && c.name === x.name)) {
    store.busy("cmd:new", false);
    set({ commands: [...S().commands] });
    return P.toast("Use lowercase letters, digits and dashes, and a name not built in.");
  }
  store.busy("cmd:new", true);
  const a = await P.call("POST", P.api + "/commands", x);
  store.busy("cmd:new", false);
  if (a.status !== 201 && a.status !== 200) { set({ commands: [...S().commands] }); P.toast(why(a)); return P.loadState(); }
  P.toast("Saved /" + x.name + ".");
  P.loadState();
}

/** @param {Page} P @param {string} method @param {string} name @param {any} b @param {string} said */
export async function command(P, method, name, b, said) {
  P.store.busy("cmd:" + name, true);
  const a = await P.call(method, P.api + "/commands/" + encodeURIComponent(name), b);
  P.store.busy("cmd:" + name, false);
  P.toast(a.status === 200 ? said : why(a));
  P.loadState();
}

/** A file for the chat in view, uploaded at once. @param {Page} P @param {{ key: string, name: string, size: number, data: string }} x */
export async function attach(P, x) {
  const { S, set } = P;
  set({ uploads: S().uploads.concat([{ key: x.key, name: x.name, size: x.size, id: null }]) });
  const c = await ensureChat(P);
  const a = c ? await P.call("POST", P.api + "/chats/" + c.cid + "/files", { name: x.name, data: x.data }) : { status: 0, body: {} };
  if (a.status !== 201) { P.toast(why(a)); return set({ uploads: S().uploads.filter((u) => u.key !== x.key) }); }
  set({ uploads: S().uploads.map((u) => (u.key === x.key ? { ...u, id: a.body.file.id } : u)) });
}

// ---- Asking first ----

/**
 * @param {Page} P @param {string} title @param {(string | Node)[]} parts @param {string} keepLabel
 * @param {[string, string, () => Promise<void>][]} presses label, busy label, what it does; the last is the one to think twice about
 */
function ask(P, title, parts, keepLabel, presses) {
  const dlg = /** @type {HTMLDialogElement} */ (P.d.getElementById("obeya-confirm"));
  const h = el("h2", null, title), ft = el("div", "obeya-confirm-foot"), keep = button("obeya-btn", keepLabel, () => dlg.close());
  h.id = "obeya-confirm-title";
  ft.append(keep);
  presses.forEach(([label, busyLabel, fn], i) => {
    const b = button("obeya-btn" + (i === presses.length - 1 ? " obeya-danger" : ""), label, async () => {
      b.disabled = true;
      b.setAttribute("aria-busy", "true");
      b.textContent = busyLabel;
      await fn();
      dlg.close();
    });
    ft.append(b);
  });
  dlg.replaceChildren(h, ...parts, ft);
  P.modal(dlg);
  keep.focus();
}

/** @param {Page} P @param {string} cid */
export function askRemove(P, cid) {
  const c = P.S().chats.find((x) => x.cid === cid);
  if (!c) return;
  const n = c.kind === "ticket" ? c.ticket : c.joined ? null : c.filed, draft = !c.filed && (c.draft === "open" || c.draft === "kept");
  /** @param {boolean} log @param {boolean} [answers] */
  const remove = async (log, answers = false) => {
    const a = await P.call("DELETE", P.api + "/chats/" + cid, { log, answers_ask: answers });
    // The millwright asks on this ticket: the logbook entry would be the
    // answer, so the person chooses (A15). Opened once this dialog closes.
    if (a.status === 409 && a.body && a.body.ask && n) { P.w.setTimeout(() => askAnswer(P, n, a, () => remove(true, true)), 0); return; }
    if (a.status !== 200) return P.toast(why(a));
    P.gone(cid);
    P.toast(log && a.body.logged ? "Added to the logbook of #" + n + ", and the chat is removed." : "The chat is removed.");
  };
  /** @type {[string, string, () => Promise<void>][]} */
  const presses = n ? [["Add to logbook, then remove", "Adding to the logbook…", () => remove(true)]] : [];
  presses.push(["Remove chat", "Removing…", () => remove(false)]);
  ask(P, "Remove this chat?", [el("p", "obeya-confirm-what", chatTitle(c)),
    el("p", null, "This conversation is kept only here. It is not part of " + (n ? "#" + n + " or its logbook" : "any ticket or logbook") + ", so once it is removed it cannot be brought back."),
    el("p", "obeya-confirm-note", n ? "#" + n + " and its comments stay just as they are." : draft ? "The draft in it has not been filed, so it goes too." : c.kind === "epic" || c.joined ? "The epic and its tickets stay just as they are." : "No ticket changes.")],
  "Keep it", presses);
}

/**
 * A comment would answer the millwright's open ask: its options, or the
 * comment itself as the answer.
 * @param {Page} P @param {number} n @param {import("./obeya-api.js").Answer} a @param {() => Promise<void>} asAnswer
 */
function askAnswer(P, n, a, asAnswer) {
  const k = a.body.ask;
  /** @type {[string, string, () => Promise<void>][]} */
  const presses = (k.options || []).map((/** @type {string} */ o) => [o, "Posting…", () => answer(P, n, o)]);
  presses.push(["Post it as my answer", "Posting…", asAnswer]);
  ask(P, "The millwright asks on #" + n, [el("p", "obeya-confirm-what", k.question || ""), el("p", null, why(a))], "Keep it", presses);
}

/** @param {Page} P */
export function askClear(P) {
  const s = P.S(), n = s.chats.filter((c) => c.title || c.kind !== "wizard").length, drafts = s.chats.filter((c) => !c.filed && c.draft === "open").length;
  const ul = el("ul", "obeya-purge-list");
  for (const t of [n + " chats, with everything said in them", drafts ? drafts + " unfiled draft" + (drafts === 1 ? "" : "s") : "", s.pins.length + " pinned chats", s.recent.length + " recently opened tickets"]) if (t) ul.append(el("li", null, t));
  ask(P, "Clear all your history?", [el("p", "obeya-confirm-what", "This removes, for @" + s.login + " only:"), ul,
    el("p", null, "None of this is part of any ticket or logbook, so once it is cleared it cannot be brought back."),
    el("p", "obeya-confirm-note", "Tickets, comments and logbooks stay just as they are. Your anchored menus stay too.")],
  "Keep my history", [["Clear all my history", "Clearing…", async () => {
    const a = await P.call("POST", "/api/history/clear", { confirm: "clear" });
    if (a.status !== 200) return P.toast(why(a));
    P.set({ chats: [], pins: [], recent: [], needs: P.S().needs.filter((x) => !x.cid) });
    P.clearSearch();
    P.newChat("replace");
    P.toast("Your history is cleared. No ticket changed.");
  }]]);
}
