// What the page does when the person presses: sending, choosing, filing,
// the presses under the chat's box and on the board, the Auto release plan,
// anchors, commands, files, and the dialogs that ask first. Loaded once the
// first view is drawn. Each press is a Solid action around the tehas kit's
// press (obeya-data.render.js, call): its busy mark is an optimistic write,
// shown at once and gone when the action ends, and what the server answers
// is written in the same action, with the feeds it changed asked again.
// Only the person's own message shows before the server has it. A refused
// or stale press reads its view again and says why in industry's words.
import { action } from "./kit/vendor/solid.js";
import { button, css, el } from "./obeya-kit.js";
import { again, peek, presses, releases, said, shown, tickets, view } from "./obeya-data.render.js";
import { usePage } from "./obeya-page.state.js";
import { CLOSE_AS, chatTitle, minor, ordinal, planOf, planSaid, stageName } from "./obeya-text.js";
import { render as markdown } from "./obeya-markdown.js";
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
    "ticket:answer": (x) => answer(P, x.n, x.text),
    // The ticket view keeps its presses too, beside the ones under the box.
    "ticket:act": (x) => act(P, x.n, x.action),
    "ticket:move": (x) => move(P, { issue: x.n }, x.to, -1),
    "board:propose": () => proposing(P),
    "board:cancel": () => { set({ sheet: { kind: "milestones", plan: null, save: "idle" } }); P.write("replace"); },
    "board:apply": () => apply(P),
    "board:move": (x) => move(P, x.pin, x.to, x.at),
    "board:prepare": (x) => askPrepare(P, x),
    "board:approve": (x) => openRelease(P, x),
    "list:close": () => P.closeList(),
    "list:sort": (x) => { const l = S().list; if (l) { set({ list: { ...l, sort: x.sort, dir: x.dir } }); P.write("replace"); } },
    "list:filter": (x) => { const l = S().list; if (l) { set({ list: { ...l, filter: x.filter.trim() || undefined } }); P.write("replace"); } },
    // Leaving a list by a row keeps the list's address in the history, for back.
    "list:open": (x) => { set({ list: null }); if (x.cid) P.openChat(x.cid, x.seq || null); else P.openTicket(x.n); },
    "search:fold": () => { if (!S().folded) { set({ folded: true }); P.write("replace"); } },
    "search:open-at": (x) => { P.clearSearch(); P.openChat(x.cid, x.seq); },
    "search:list": (x) => { const q = S().q; P.clearSearch(); P.openList({ kind: "search", in: x.in }, q); },
    "dock mega:anchor": (x) => anchor(P, x.which, x.on),
    "commands:save": (x) => saveCommand(P, x),
    "commands:share": (x) => command(P, "PATCH", x.name, { shared: x.shared }, x.shared ? "/" + x.name + " is shared with the team." : "/" + x.name + " is yours only."),
    "commands:delete": (x) => command(P, "DELETE", x.name, undefined, "/" + x.name + " is deleted."),
    "account:commands": () => P.openSheet("commands"),
    "account:tour": () => { import("./obeya-tour.js").then((m) => m.tour(P)); },
    "account:clear": () => askClear(P),
    "account:signout": async () => { await sent(P, "POST", "/api/signout", {}); P.signedOut("You are signed out."); },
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
 * A press with nothing to show before the server answers: what it says
 * and what follows are the caller's.
 */
const sent = action(function* (/** @type {Page} */ P, /** @type {string} */ method, /** @type {string} */ path, /** @type {any} */ b) {
  return yield P.call(method, path, b);
});

/** Marks `key` busy while the action that calls it runs. @param {string} key */
const mark = (key) => presses()[1]((d) => { d[key] = true; });
const page = () => usePage();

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

/** The chat in view, made on the server if it is new. @param {Page} P @returns {Generator<any, any, any>} */
function* ensureChat(P) {
  const c = P.S().cur.chat;
  if (c) return c;
  const a = yield P.call("POST", P.api + "/chats", {});
  if (a.status !== 201 && a.status !== 200) { P.toast(said(a)); return null; }
  page().actions.chat(a.body.chat);
  page().actions.cur({ cid: a.body.chat.cid, chat: a.body.chat });
  return a.body.chat;
}

/** A message the server refused: the box gets it back. */
class Refused extends Error {}

/**
 * The person's message: shown at once, then sent, a stale version sent once
 * more; the server's line takes its place.
 */
const sending = action(function* (/** @type {Page} */ P, /** @type {string} */ text) {
  const s = P.S(), last = Math.max(0, ...s.cur.lines.map((l) => l.seq));
  shown()[1]((d) => { d.lines.push({ seq: 0, at: Date.now() + s.skew, who: "person", text, queued: null, after: last }); });
  mark("say");
  const files = s.uploads.filter((u) => u.id).map((u) => u.id);
  page().actions.patch({ uploads: [] });
  const c = yield* ensureChat(P);
  if (!c) throw new Refused("");
  page().actions.chat({ ...c, busy: true, at: Date.now() + s.skew });
  let version = c.version;
  for (let i = 0; i < 2; i++) {
    const a = yield P.call("POST", P.api + "/chats/" + c.cid + "/say", { text, files, version });
    if (a.status === 202 || a.status === 200) {
      if (a.body.line) page().actions.line(c.cid, a.body.line);
      if (a.body.version) page().actions.version(c.cid, a.body.version);
      return;
    }
    if (a.status === 409 && a.body.stale) { version = a.body.version; page().actions.version(c.cid, version); continue; }
    page().actions.chat({ ...c, busy: false });
    throw new Refused(said(a));
  }
});

/** @param {Page} P @param {string} text */
export async function say(P, text) {
  const s = P.S();
  if (text === "/commands" || text.startsWith("/commands ")) return P.openSheet("commands");
  const find = text.match(/^\/find\s*(.*)$/s);
  if (find) return P.query(find[1], true);
  if (s.cur.missing) P.newChat("replace");
  try {
    await sending(P, text);
    P.write("replace");
  } catch (e) {
    P.write("replace");
    const why = e instanceof Refused ? e.message : "";
    if (!why) return;
    P.set({ prefill: { text, k: Date.now() } });
    P.toast(why);
  }
}

/**
 * A press about the chat in view that carries its version; a refused one
 * reads the chat again. Resolves with the server's answer, or null.
 */
const chatCall = action(function* (/** @type {Page} */ P, /** @type {string} */ path, /** @type {any} */ b, /** @type {string} */ key) {
  const c = P.S().cur.chat;
  if (!c) return null;
  if (c.ticket) pressed(P, "t:" + c.ticket);
  mark(key);
  const a = yield P.call(path === "draft" ? "PATCH" : "POST", P.api + "/chats/" + c.cid + "/" + path, { ...b, version: c.version });
  if (a.body && a.body.version) page().actions.version(c.cid, a.body.version);
  if (a.status >= 300) { P.toast(said(a)); P.reloadChat(); return null; }
  return a.body;
});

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

/** An answer to the millwright's open ask. */
export const answer = action(function* (/** @type {Page} */ P, /** @type {number} */ n, /** @type {string} */ text) {
  pressed(P, "t:" + n);
  mark("answer:" + n);
  const a = yield P.call("POST", P.api + "/t/" + n + "/comment", { text, answers_ask: true });
  P.toast(a.status === 200 ? "Your answer is posted on #" + n + "." : said(a));
  view(n).refresh();
});

/** Pins a chat, or unpins it. */
export const pin = action(function* (/** @type {Page} */ P, /** @type {string} */ cid, /** @type {boolean} */ on) {
  mark("pin:" + cid);
  const a = yield P.call("POST", P.api + "/chats/" + cid + "/pin", { on });
  if (a.status !== 200) { P.toast(said(a)); P.loadState(); return; }
  const pins = a.body.pins || [];
  page().actions.patch({ pins });
  for (const c of P.S().chats) if (c.pinned !== pins.includes(c.cid)) page().actions.chat({ ...c, pinned: pins.includes(c.cid) });
});

// ---- The views over the chat ----

/** Asks industry for an Auto release plan of the board. */
export const propose = action(function* (/** @type {Page} */ P) {
  mark("plan");
  const a = yield (P.planning || P.call("POST", P.api + "/releases/plan", {}));
  P.planning = null;
  const sh = P.S().sheet;
  if (a.status !== 200 || !a.body.plan) {
    if (sh?.want) page().actions.patch({ sheet: { kind: "milestones", plan: null, save: "idle" } });
    P.toast(said(a));
  } else if (sh?.kind === "milestones") page().actions.patch({ sheet: { kind: "milestones", plan: a.body, save: "idle" } });
});

/** @param {Page} P */
const proposing = async (P) => { await propose(P); P.write("replace"); };

/** @param {Page} P @param {string} saved */
const saving = (P, saved) => { const sh = P.S().sheet; P.set({ sheet: sh ? { ...sh, save: saved } : null }); };

/** The plan, applied on the board it was made from; 409 when that board changed. */
const applying = action(function* (/** @type {Page} */ P, /** @type {any} */ plan) {
  pressed(P, "releases");
  mark("apply");
  return yield P.call("POST", P.api + "/releases/apply", { basis: plan.plan.basis });
});

/** @param {Page} P */
export async function apply(P) {
  const sh = P.S().sheet;
  if (!sh || !sh.plan) return;
  const a = await applying(P, sh.plan);
  if (a.status === 409) { P.toast(said(a)); await again(releases()); return proposing(P); }
  if (a.status !== 200) { P.toast(said(a)); return P.loadReleases(); }
  P.set({ sheet: { kind: "milestones", plan: null, save: "saving" } });
  P.write("replace");
  P.toast(a.body.said || "The plan is applied: " + (a.body.moved || 0) + " tickets moved. The factory takes them in this order.");
  await Promise.all([again(releases()), again(tickets())]);
  saving(P, "saved");
}

/**
 * A move on the board it was made on: one landing after another's is
 * refused, and the board read again.
 * @param {Page} P @param {any} pin @param {string} to @param {number} at
 */
export async function move(P, pin, to, at) {
  /** @returns {any[]} */
  const slots = () => (P.releasesNow() || {}).slots || [];
  const slot = slots().find((x) => x.slot === to), n = pin.issue || pin.epic;
  pressed(P, "releases", "t:" + n);
  saving(P, "saving");
  const a = await sent(P, "POST", P.api + "/releases/move", { pin, to, at: at < 0 ? (slot ? slot.units.length : 0) : at, basis: (P.releasesNow() || {}).basis });
  if (a.status !== 200) { saving(P, "idle"); P.toast(said(a)); return P.loadReleases(); }
  await Promise.all([again(releases()), again(tickets())]);
  saving(P, "saved");
  const s2 = slots().find((x) => x.slot === to);
  const place = s2 ? s2.units.findIndex((/** @type {any} */ u) => (u.pin.issue || u.pin.epic) === n) + 1 : 0;
  P.toast(a.body.said || (pin.epic ? "Epic #" + n + " moved with its tickets, since an epic ships as one." : "#" + n + " is in " + minor(s2 ? s2.title : to) + " now" + (place ? ", " + ordinal(place) + " in line." : ".")));
}

/**
 * A move pressed under the chat's box: the ticket's or the epic's presses
 * there show it busy until the move ends.
 */
export const shift = action(function* (/** @type {Page} */ P, /** @type {any} */ pin, /** @type {string} */ to, /** @type {number} */ at) {
  mark("move:" + (pin.issue || pin.epic));
  yield move(P, pin, to, at);
});

/** A press on a ticket, as industry's ticket page makes it. */
const acting = action(function* (/** @type {Page} */ P, /** @type {number} */ n, /** @type {any} */ act) {
  pressed(P, "t:" + n);
  mark("act:" + n + ":" + act.kind + (act.choice ? ":" + act.choice : ""));
  const a = yield P.call("POST", P.api + "/t/" + n + "/act", act);
  // The truth, with the action: the view the press answered, with no
  // second read, and the row as it is now. A refused press reads the view.
  if (a.status === 200 && a.body.view) view(n).put(a.body.view);
  else view(n).refresh();
  tickets().refresh();
  return a;
});

/** @param {Page} P @param {number} n @param {any} action */
export async function act(P, n, action) {
  if (action.kind === "hold" && !action.reason) return askHold(P, n);
  if (action.kind === "reply" && !action.text) return askReply(P, n);
  if (action.kind === "close") return askClose(P, n, action.reasons || []);
  const a = await acting(P, n, action);
  if (a.status !== 200) return P.toast(said(a));
  P.closeSheet();
  if (P.S().cur.n !== n) P.openTicket(n);
}

/**
 * Industry's plan for each ticket of epic `n` not started, one at a time in
 * the epic's order (D9). Its press is busy until the last answer.
 */
const planning = action(function* (/** @type {Page} */ P, /** @type {number} */ n, /** @type {number[]} */ parts) {
  mark("epicplan:" + n);
  /** @type {{ n: number, why: string }[]} */
  const refused = [];
  let asked = 0;
  for (const k of parts) {
    pressed(P, "t:" + k);
    const a = yield P.call("POST", P.api + "/t/" + k + "/act", { kind: "plan" });
    if (a.status === 200) asked++;
    else refused.push({ n: k, why: said(a) });
  }
  tickets().refresh();
  return { asked, refused };
});

/** An epic's Ask for a blueprint: says how many were asked, and why the others were not. @param {Page} P @param {number} n */
export async function planEpic(P, n) {
  const t = P.ticketNow(n);
  if (!t) return;
  const plan = planOf(t, (k) => P.ticketNow(k));
  if (!plan.parts.length) return P.toast(plan.why);
  const r = await planning(P, n, plan.parts);
  P.toast(planSaid(n, r.asked, plan.left, r.refused));
}

// ---- The release presses (D10) ----

/** A release's step, as the person: neither merges on its own. */
const releasing = action(function* (/** @type {Page} */ P, /** @type {"prepare" | "release"} */ step, /** @type {string} */ kind) {
  pressed(P, "releases");
  mark("release:" + kind);
  const a = yield P.call("POST", P.api + "/releases/" + step, { kind });
  // The board as it is now, with the press's busy mark until it is read.
  yield Promise.all([again(releases()), again(tickets())]);
  return a;
});

/**
 * A release press made: what industry said, or why it refused.
 * @param {Page} P @param {"prepare" | "release"} step @param {string} kind @returns {Promise<boolean>}
 */
async function releaseStep(P, step, kind) {
  const a = await releasing(P, step, kind);
  P.toast(a.status === 200 && typeof a.body.said === "string" ? a.body.said : said(a));
  return a.status === 200;
}

/** Prepare asks first: it opens a version bump. @param {Page} P @param {{ kind: string, name: string, version: string }} x */
function askPrepare(P, x) {
  ask(P, "Prepare " + x.name + "?", [el("p", null, "This opens a version bump for " + x.version + ". Nothing is released until you approve it.")],
    "Not yet", [["Prepare " + x.name, "Preparing…", async () => { await releaseStep(P, "prepare", x.kind); }]], "obeya-primary");
}

/**
 * Approve: a prepared release's version bump, changelog and UAT preview,
 * with the press that releases it, which asks first.
 * @param {Page} P @param {any} x what the board's model shows of it (approveOf)
 */
function openRelease(P, x) {
  const dlg = /** @type {HTMLDialogElement} */ (P.d.getElementById("obeya-release"));
  const h = el("h2", null, x.title);
  h.id = "obeya-release-title";
  const what = el("p", "obeya-confirm-what", "Version " + x.version);
  if (x.pull.url) {
    const a = /** @type {HTMLAnchorElement} */ (el("a", "obeya-rel-pull", "Open the version bump #" + x.pull.number));
    Object.assign(a, { href: x.pull.url, target: "_blank", rel: "noopener noreferrer" });
    what.append(" · ", a);
  }
  const log = el("section", "obeya-rel-log");
  log.setAttribute("aria-label", "Changelog");
  log.append(el("h3", null, "Changelog"));
  if (!x.groups.length) log.append(el("p", "obeya-off", "No change is listed for it."));
  for (const g of x.groups) {
    const ul = el("ul");
    for (const c of g.lines) {
      const b = button("obeya-rel-line", "", () => { dlg.close(); P.openTicket(c.n); });
      b.append(el("span", "obeya-id", "#" + c.n), " " + c.title);
      const li = el("li");
      li.append(b);
      ul.append(li);
    }
    log.append(el("h4", null, g.label), ul);
  }
  if (x.notes) {
    const notes = el("div", "obeya-rel-notes obeya-md");
    notes.innerHTML = markdown(x.notes);
    log.append(notes);
  }
  const uat = el("div", "obeya-rel-uat");
  if (x.uat) {
    const full = /** @type {HTMLAnchorElement} */ (el("a", "obeya-btn", "Open in a full window"));
    Object.assign(full, { href: x.uat, target: "_blank", rel: "noopener noreferrer" });
    uat.append(button("obeya-btn", "Open UAT", () => { import("./obeya-preview.js").then((m) => m.openPreview(x.uat)); }), full);
  } else uat.append(el("p", "obeya-off", x.uatSays));
  const ft = el("div", "obeya-confirm-foot"), go = button("obeya-btn obeya-primary", "Approve", () => askApprove(P, x, go));
  go.disabled = !x.can;
  if (x.why) go.title = x.why;
  ft.append(button("obeya-btn", "Close", () => dlg.close()), go);
  dlg.replaceChildren(h, what, ...(x.auto ? [el("p", "obeya-rel-auto", x.auto)] : []), log, uat, ...(x.why ? [el("p", "obeya-rel-why", x.why)] : []), ft);
  P.modal(dlg);
}

/**
 * Approve asks first: it merges the version bump as the person. Approve
 * under the question is busy too while it runs, so it is not pressed twice.
 * @param {Page} P @param {any} x @param {HTMLButtonElement} go
 */
function askApprove(P, x, go) {
  ask(P, "Release " + x.version + "?", [el("p", null, "This merges the version bump as you. " + (x.rolls ? "The release is tagged and the milestones roll." : "The release is tagged."))],
    "Not yet", [["Release " + x.version, "Releasing…", async () => {
      Object.assign(go, { disabled: true, textContent: "Releasing…" });
      go.setAttribute("aria-busy", "true");
      if (await releaseStep(P, "release", x.kind)) /** @type {HTMLDialogElement} */ (P.d.getElementById("obeya-release")).close();
      else { Object.assign(go, { disabled: false, textContent: "Approve" }); go.removeAttribute("aria-busy"); }
    }]], "obeya-primary");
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

/** Anchors a menu under the bar, or lets it go. */
export const anchor = action(function* (/** @type {Page} */ P, /** @type {string} */ which, /** @type {boolean} */ v) {
  const a = yield P.call("PUT", P.api + "/anchors", { ...P.S().anchors, [which]: v });
  if (a.status !== 200) { P.toast(said(a)); P.loadState(); return; }
  page().actions.patch({ anchors: { tasks: !!a.body.tasks, milestones: !!a.body.milestones } });
  P.toast(v ? (which === "tasks" ? "Tasks" : "Milestones") + " stays open under the bar for you." : "Unanchored.");
});

/** A new command of the person's. */
export const saveCommand = action(function* (/** @type {Page} */ P, /** @type {{ name: string, text: string, shared?: boolean }} */ x) {
  mark("cmd:new");
  if (!/^[a-z][a-z0-9-]*$/.test(x.name) || P.S().commands.some((c) => c.builtin && c.name === x.name)) {
    // Long enough for the form to be drawn busy, then as it was.
    yield Promise.resolve();
    P.toast("Use lowercase letters, digits and dashes, and a name not built in.");
    return;
  }
  const a = yield P.call("POST", P.api + "/commands", x);
  if (a.status !== 201 && a.status !== 200) P.toast(said(a));
  else P.toast("Saved /" + x.name + ".");
  P.loadState();
});

/** A command shared, kept to oneself, or deleted. */
export const command = action(function* (/** @type {Page} */ P, /** @type {string} */ method, /** @type {string} */ name, /** @type {any} */ b, /** @type {string} */ said_) {
  mark("cmd:" + name);
  const a = yield P.call(method, P.api + "/commands/" + encodeURIComponent(name), b);
  P.toast(a.status === 200 ? said_ : said(a));
  P.loadState();
});

/** A file for the chat in view, uploaded at once. @param {Page} P @param {{ key: string, name: string, size: number, data: string }} x */
export async function attach(P, x) {
  page().actions.upload({ key: x.key, name: x.name, size: x.size, id: null });
  P.write("replace");
  const a = await uploading(P, x);
  P.write("replace");
  if (a.status !== 201) { P.toast(said(a)); page().actions.upload({ key: x.key }, true); return; }
  page().actions.upload({ key: x.key, id: a.body.file.id });
}

const uploading = action(function* (/** @type {Page} */ P, /** @type {{ name: string, data: string }} */ x) {
  const c = yield* ensureChat(P);
  return c ? yield P.call("POST", P.api + "/chats/" + c.cid + "/files", { name: x.name, data: x.data }) : { status: 0, body: {} };
});

// ---- Asking first ----

/**
 * @param {Page} P @param {string} title @param {(string | Node)[]} parts @param {string} keepLabel
 * @param {[string, string, () => Promise<void>][]} presses label, busy label, what it does; the last is the one to think twice about
 * @param {string} [last] the last press's look
 */
function ask(P, title, parts, keepLabel, presses, last = "obeya-danger") {
  const dlg = /** @type {HTMLDialogElement} */ (P.d.getElementById("obeya-confirm"));
  const h = el("h2", null, title), ft = el("div", "obeya-confirm-foot"), keep = button("obeya-btn", keepLabel, () => dlg.close());
  h.id = "obeya-confirm-title";
  ft.append(keep);
  // While a press runs, the question stays: nothing else in it is pressed,
  // and Escape does not close it.
  dlg.oncancel = (e) => { if (dlg.querySelector('button[aria-busy="true"]')) e.preventDefault(); };
  presses.forEach(([label, busyLabel, fn], i) => {
    const b = button("obeya-btn" + (i === presses.length - 1 ? " " + last : ""), label, async () => {
      for (const o of ft.querySelectorAll("button")) /** @type {HTMLButtonElement} */ (o).disabled = true;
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

/** Hold asks why first: the reason goes on the ticket. @param {Page} P @param {number} n */
function askHold(P, n) {
  const dlg = /** @type {HTMLDialogElement} */ (P.d.getElementById("obeya-confirm"));
  const f = /** @type {HTMLFormElement} */ (el("form", "obeya-hold-form")), h = el("h2", null, "Hold #" + n);
  const why = /** @type {HTMLInputElement} */ (el("input", "obeya-hold-why"));
  h.id = "obeya-confirm-title";
  Object.assign(why, { placeholder: "Why hold it?", required: true, maxLength: 300 });
  why.setAttribute("aria-label", "Why hold #" + n);
  const ft = el("div", "obeya-confirm-foot"), go = /** @type {HTMLButtonElement} */ (el("button", "obeya-btn obeya-primary", "Hold"));
  go.type = "submit";
  ft.append(button("obeya-btn", "Keep it going", () => dlg.close()), go);
  f.append(h, el("p", null, "The factory leaves it until the hold is lifted. The reason is posted on the ticket."), why, ft);
  f.addEventListener("submit", async (e) => {
    e.preventDefault();
    go.disabled = true;
    go.setAttribute("aria-busy", "true");
    go.textContent = "Holding…";
    await act(P, n, { kind: "hold", reason: why.value.trim() });
    dlg.close();
  });
  dlg.replaceChildren(f);
  P.modal(dlg);
  why.focus();
}

/**
 * Reply to the planner asks for the person's words first (D16): they go to
 * the ticket as theirs, and the planner reads them on its next turn.
 * Nothing is sent until they press Send.
 * @param {Page} P @param {number} n
 */
function askReply(P, n) {
  const dlg = /** @type {HTMLDialogElement} */ (P.d.getElementById("obeya-confirm"));
  const f = /** @type {HTMLFormElement} */ (el("form", "obeya-hold-form obeya-reply-form")), h = el("h2", null, "Reply to the planner on #" + n);
  const words = /** @type {HTMLTextAreaElement} */ (el("textarea", "obeya-hold-why obeya-reply-text"));
  h.id = "obeya-confirm-title";
  Object.assign(words, { placeholder: "Your answer to its open points", required: true, minLength: 1, maxLength: 4000, rows: 4 });
  words.setAttribute("aria-label", "Your reply to the planner on #" + n);
  const ft = el("div", "obeya-confirm-foot"), go = /** @type {HTMLButtonElement} */ (el("button", "obeya-btn obeya-primary", "Send the reply"));
  go.type = "submit";
  // A refusal shows here, and the words stay, so nothing is typed again.
  const why = el("p", "obeya-reply-said");
  why.setAttribute("role", "alert");
  ft.append(button("obeya-btn", "Keep it", () => dlg.close()), go);
  f.append(h, el("p", null, "Your words are posted on the ticket as yours. The planner reads them on its next turn."), words, why, ft);
  f.addEventListener("submit", async (e) => {
    e.preventDefault();
    if (!words.value.trim()) return;
    why.textContent = "";
    go.disabled = true;
    go.setAttribute("aria-busy", "true");
    go.textContent = "Sending…";
    const a = await acting(P, n, { kind: "reply", text: words.value.trim() });
    if (a.status !== 200) {
      go.disabled = false;
      go.removeAttribute("aria-busy");
      go.textContent = "Send the reply";
      why.textContent = said(a);
      return;
    }
    dlg.close();
    P.closeSheet();
    if (P.S().cur.n !== n) P.openTicket(n);
  });
  dlg.replaceChildren(f);
  P.modal(dlg);
  words.focus();
}

// ---- Closing a ticket (D15) ----

/** The most characters a closing's note has, as industry takes it. */
const NOTE_MAX = 2000;
/** How a closing reads after "closed as". @param {string} reason @param {number | null} of */
const closeWords = (reason, of) => (reason === "duplicate" ? "a duplicate of #" + of : (CLOSE_AS.find(([k]) => k === reason) || ["", "", "closed"])[2]);
/** The ticket a "Duplicate of" names: "#123", "123" or a suggestion, which starts with its number. @param {string} v */
const dupOf = (v) => { const m = /^\s*#?(\d{1,9})\b/.exec(v); return m ? +m[1] : null; };

/**
 * The open tickets a duplicate of `n` may name, matching what is typed: its
 * number or words of its title, at most eight.
 * @param {Page} P @param {number} n @param {string} typed
 */
function dupMatches(P, n, typed) {
  const w = typed.trim().toLowerCase().replace(/^#/, "");
  /** @type {any[]} */
  const open = (peek(tickets()) || {}).tickets || [];
  return open.filter((t) => t.n !== n && !t.isEpic && t.stage !== "ship")
    .filter((t) => !w || String(t.n).startsWith(w) || w.split(/\s+/).every((x) => t.title.toLowerCase().includes(x))).slice(0, 8);
}

/**
 * Close asks how, and a note, in a dialog of its own, then asks first. The
 * note is posted on the ticket; a refusal shows in the dialog, which stays.
 * Only the ways industry lists are offered.
 * @param {Page} P @param {number} n @param {string[]} reasons
 */
function askClose(P, n, reasons) {
  css("obeya-acts");
  const dlg = /** @type {HTMLDialogElement} */ (P.d.getElementById("obeya-closing"));
  const f = /** @type {HTMLFormElement} */ (el("form", "obeya-close-form")), h = el("h2", null, "Close #" + n);
  h.id = "obeya-closing-title";
  const set = el("fieldset");
  set.append(el("legend", null, "Close it as"));
  for (const [k, label] of CLOSE_AS.filter(([k]) => reasons.includes(k))) {
    const l = el("label", "obeya-close-kind"), r = /** @type {HTMLInputElement} */ (el("input"));
    Object.assign(r, { type: "radio", name: "obeya-close-as", value: k, required: true });
    l.append(r, label);
    set.append(l);
  }
  const dupL = el("label", "obeya-close-field obeya-close-dup", "Duplicate of"), dup = /** @type {HTMLInputElement} */ (el("input")), list = el("datalist");
  dupL.hidden = true;
  // Off until Duplicate is chosen: a hidden field is still validated, a
  // disabled one is not.
  dup.disabled = true;
  list.id = "obeya-close-dups";
  Object.assign(dup, { type: "text", placeholder: "#123 or a few words of its title", autocomplete: "off" });
  dup.setAttribute("list", list.id);
  dupL.append(dup, list);
  const fill = () => list.replaceChildren(...dupMatches(P, n, dup.value).map((t) => { const o = /** @type {HTMLOptionElement} */ (el("option")); o.value = "#" + t.n + " " + t.title; return o; }));
  dup.addEventListener("input", () => { dup.setCustomValidity(""); fill(); });
  const noteL = el("label", "obeya-close-field", "Note (optional)"), noteBox = /** @type {HTMLTextAreaElement} */ (el("textarea"));
  Object.assign(noteBox, { maxLength: NOTE_MAX, rows: 3, placeholder: "Posted on the ticket as a comment" });
  noteL.append(noteBox);
  const err = el("p", "obeya-close-error");
  err.setAttribute("role", "alert");
  err.hidden = true;
  const ft = el("div", "obeya-confirm-foot"), go = /** @type {HTMLButtonElement} */ (el("button", "obeya-btn obeya-danger", "Close #" + n));
  go.type = "submit";
  ft.append(button("obeya-btn", "Keep it open", () => dlg.close()), go);
  f.append(h, el("p", null, "Closed, it leaves the factory's line and its release."), set, dupL, noteL, err, ft);
  /** The way chosen, or "". */
  const chosen = () => { const r = /** @type {HTMLInputElement | null} */ (f.querySelector("input[name=obeya-close-as]:checked")); return r ? r.value : ""; };
  set.addEventListener("change", () => {
    const d = chosen() === "duplicate";
    dupL.hidden = !d;
    dup.required = d;
    dup.disabled = !d;
    // Focus stays on the radio: arrowing through the ways must not leave
    // them. An empty field takes focus when the form asks for it.
    dup.setCustomValidity("");
    if (d) fill();
  });
  // While the close is on its way, Escape does not close the dialog.
  dlg.oncancel = (e) => { if (go.getAttribute("aria-busy") === "true") e.preventDefault(); };
  f.addEventListener("submit", (e) => {
    e.preventDefault();
    err.hidden = true;
    const reason = chosen(), of = dupOf(dup.value);
    dup.setCustomValidity(reason !== "duplicate" ? "" : of == null ? "Name the ticket it duplicates." : of === n ? "#" + n + " cannot duplicate itself." : "");
    if (!f.reportValidity()) return;
    const text = noteBox.value.trim(), as = closeWords(reason, of);
    // Industry posts one comment as the person: the duplicate's line and
    // the note first, then who closed it and how.
    const first = [reason === "duplicate" ? "“Duplicate of #" + of + "”" : "", text ? "the note" : ""].filter(Boolean);
    const posted = "One comment is posted on the ticket: " + (first.length ? first.join(", ") + ", then " : "") + "who closed it and how.";
    ask(P, "Close #" + n + " as " + as + "?", [el("p", null, "It leaves the factory's line and its release. " + posted)], "Keep it open", [["Close #" + n, "Closing…", async () => {
      go.disabled = true;
      go.setAttribute("aria-busy", "true");
      const a = await acting(P, n, { kind: "close", reason, of: reason === "duplicate" ? of : null, note: text || null });
      go.disabled = false;
      go.removeAttribute("aria-busy");
      if (a.status !== 200) { err.textContent = said(a); err.hidden = false; return; }
      releases().refresh();
      /** @type {HTMLDialogElement} */ (P.d.getElementById("obeya-confirm")).close();
      dlg.close();
      P.closeSheet();
      P.toast(a.body.said || "#" + n + " is closed as " + as + ".");
      if (P.S().cur.n !== n) P.openTicket(n);
      // The press that opened the dialog goes with the close, so focus goes
      // to the chat's box rather than to the page.
      P.w.setTimeout(() => /** @type {HTMLElement | null} */ (P.d.getElementById("obeya-box"))?.focus(), 0);
    }]]);
  });
  dlg.replaceChildren(f);
  P.modal(dlg);
  /** @type {HTMLInputElement} */ (f.querySelector("input[type=radio]") || go).focus();
}

/** @param {Page} P @param {string} cid */
export function askRemove(P, cid) {
  const c = P.S().chats.find((x) => x.cid === cid);
  if (!c) return;
  const n = c.kind === "ticket" ? c.ticket : c.joined ? null : c.filed, draft = !c.filed && (c.draft === "open" || c.draft === "kept");
  /** @param {boolean} log @param {boolean} [answers] */
  const remove = async (log, answers = false) => {
    const a = await sent(P, "DELETE", P.api + "/chats/" + cid, { log, answers_ask: answers });
    // The millwright asks on this ticket: the logbook entry would be the
    // answer, so the person chooses (A15). Opened once this dialog closes.
    if (a.status === 409 && a.body && a.body.ask && n) { P.w.setTimeout(() => askAnswer(P, n, a, () => remove(true, true)), 0); return; }
    if (a.status !== 200) return P.toast(said(a));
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
 * @param {Page} P @param {number} n @param {import("./obeya-data.render.js").Answer} a @param {() => Promise<void>} asAnswer
 */
function askAnswer(P, n, a, asAnswer) {
  const k = a.body.ask;
  /** @type {[string, string, () => Promise<void>][]} */
  const presses = (k.options || []).map((/** @type {string} */ o) => [o, "Posting…", () => answer(P, n, o)]);
  presses.push(["Post it as my answer", "Posting…", asAnswer]);
  ask(P, "The millwright asks on #" + n, [el("p", "obeya-confirm-what", k.question || ""), el("p", null, said(a))], "Keep it", presses);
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
    const a = await sent(P, "POST", "/api/history/clear", { confirm: "clear" });
    if (a.status !== 200) return P.toast(said(a));
    P.set({ chats: [], pins: [], recent: [], needs: P.S().needs.filter((x) => !x.cid) });
    P.clearSearch();
    P.newChat("replace");
    P.toast("Your history is cleared. No ticket changed.");
  }]]);
}
