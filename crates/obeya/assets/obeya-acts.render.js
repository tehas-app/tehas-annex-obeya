// What the page does when the person presses: sending, choosing, filing,
// the presses under the chat's box and on the board, the Auto release plan,
// anchors, commands, files, and the dialogs that ask first. Loaded once the
// first view is drawn. Each press is a Solid action around the tehas kit's
// press (obeya-routes.js, ask): its busy mark is an optimistic write,
// shown at once and gone when the action ends, and what the server answers
// is written in the same action, with the feeds it changed asked again.
// Only the person's own message shows before the server has it. A refused
// or stale press reads its view again and says why in industry's words.
import { action } from "./kit/vendor/solid.js";
import { button, css, el } from "./obeya-kit.js";
import { again, follow, land, peek, presses, releases, shown, tickets, view } from "./obeya-data.render.js";
import { pinNumber, plannedOf, why as saidIn } from "./obeya-answers.js";
import { usePage } from "./obeya-page.state.js";
import { shipped, stageNameOf } from "./obeya-stage-words.js";
import { CLOSE_AS } from "./obeya-close-words.js";
import { aboutTicket, chatTitle, isEpic, isWizard } from "./obeya-chat-words.js";
import { DOWN, NAME_RULE, NEEDS_DUPLICATE, closing, holding, planOf, planSaid, replying } from "./obeya-text.js";
import { render as markdown } from "./obeya-markdown.js";
import { note } from "./obeya-change.js";
import { windows } from "./obeya-events.js";

/** @import { Acts, Approve, Chat, LaterHeard, LineChoice, NewChat, Offered, Page, Pin, Marked, Planned, Ticket, TicketPress, Told } from "./obeya-types" */

/** @param {Page} P @returns {LaterHeard} */
export function events(P) {
  const { S, set } = P;
  // Presses made in the person's other windows, to say who changed a view.
  P.peers = windows(P.w, P.f, (k) => P.there.set(k, Date.now()));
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
    "board:propose": () => proposing(P),
    "board:cancel": () => { set({ sheet: { kind: "milestones", plan: null, save: "idle" } }); P.write("replace"); },
    "board:apply": () => apply(P),
    "board:move": (x) => move(P, x.pin, x.to, x.at),
    "board:prepare": (x) => askPrepare(P, x),
    "board:approve": (x) => openRelease(P, x),
    "list:close": () => P.closeList(),
    "list:sort": (x) => { const l = S().list; if (l) { set({ list: { ...l, sort: x.sort, dir: x.dir } }); P.write("replace"); } },
    "list:filter": (x) => { const l = S().list; if (l) { set({ list: { ...l, filter: x.filter.trim() || undefined } }); P.write("replace"); } },
    // Leaving a list by a row keeps its address in the history, for back.
    "list:open": (x) => { set({ list: null }); if (x.n == null) P.openChat(x.cid, x.seq || null); else P.openTicket(x.n); },
    "search:fold": () => { if (!S().folded) { set({ folded: true }); P.write("replace"); } },
    "search:open-at": (x) => { P.clearSearch(); P.openChat(x.cid, x.seq); },
    "search:list": (x) => { const q = S().q; P.clearSearch(); P.openList({ kind: "search", in: x.in }, q); },
    "dock mega:anchor": (x) => anchor(P, x.which, x.on),
    "commands:save": (x) => saveCommand(P, x),
    "commands:share": (x) => command(P, x.name, () => P.ask.shareCommand(x.name, x.shared), x.shared ? "/" + x.name + " is shared with the team." : "/" + x.name + " is yours only."),
    "commands:delete": (x) => command(P, x.name, () => P.ask.removeCommand(x.name), "/" + x.name + " is deleted."),
    "account:commands": () => P.openSheet("commands"),
    "account:tour": () => { import("./obeya-tour.js").then((m) => m.tour(P)); },
    "account:clear": () => askClear(P),
    "account:signout": async () => { await sent(() => P.ask.signOut()); P.signedOut("You are signed out."); },
  };
}

/** A press this long ago is still the one a change on the live stream answers. */
const RECENT = 15000;

/** A press on its way, on a ticket ("t:431") or on the releases. @param {Page} P @param {string[]} keys */
function pressed(P, ...keys) {
  for (const k of keys) { P.here.set(k, Date.now()); if (P.peers) P.peers.tell(k); }
}
/** @param {Map<string, number>} m @param {string[]} keys */
const recent = (m, keys) => keys.some((k) => Date.now() - (m.get(k) || 0) < RECENT);

/**
 * A press with nothing to show before the server answers: what it says
 * and what follows are the caller's.
 */
const sent = action(function* (/** @type {() => Promise<unknown>} */ go) {
  return yield go();
});

/** Marks `key` busy while the action that calls it runs. @param {string} key */
const mark = (key) => presses()[1]((d) => { d[key] = true; });
const page = () => usePage();

/** @type {Told} */
export const told = (P, n, ...[was, now, from, wasUnread, unread]) => {
  const keys = from === "releases" ? ["releases"] : ["t:" + n, "releases"], who = { here: recent(P.here, keys), there: recent(P.there, keys) };
  /** @param {Ticket} t */
  const row = (t) => ({ stage: stageNameOf(t), release: t.release || null, hold: !!t.hold });
  /** @param {Acts} v */
  const acts = (v) => ({ acts: v.acts.length });
  const text = from === "releases" ? note({ releases: true, ...who }) : was && now ? note({ n, ...(from === "row" ? { was: row(was), now: row(now), unread, wasUnread } : { was: acts(was), now: acts(now) }), ...who }) : null;
  if (text) P.toast(text);
};

// ---- Presses in the chat ----

/** The chat in view, made on the server if it is new. @param {Page} P @returns {Generator<unknown, Chat | null>} */
function* ensureChat(P) {
  const c = P.S().cur.chat;
  if (c) return c;
  const a = /** @type {NewChat} */ (yield P.ask.newChat());
  if (!a.ok) { P.toast(a.said); return null; }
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
  const files = s.uploads.flatMap((u) => (u.id ? [u.id] : []));
  page().actions.patch({ uploads: [] });
  const c = yield* ensureChat(P);
  if (!c) throw new Refused("");
  page().actions.chat({ ...c, busy: true, at: Date.now() + s.skew });
  let version = c.version;
  for (let i = 0; i < 2; i++) {
    const a = yield P.ask.say(c.cid, text, files, version);
    if (a.ok) {
      if (a.body.line) page().actions.line(c.cid, a.body.line);
      if (a.body.version) page().actions.version(c.cid, a.body.version);
      return;
    }
    if (a.why === "stale" && a.body.stale) { version = a.body.version; page().actions.version(c.cid, version); if (!i) continue; }
    page().actions.chat({ ...c, busy: false });
    // A server that failed may have kept the line, and a chat stale twice
    // has moved on: either way the chat is read again.
    if (a.why === "down" || a.why === "stale") P.reloadChat();
    throw new Refused(a.said);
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
const chatCall = action(function* (/** @type {Page} */ P, /** @type {(cid: string, version: number) => Promise<unknown>} */ go, /** @type {string} */ key) {
  const c = P.S().cur.chat;
  if (!c) return null;
  if (c.ticket) pressed(P, "t:" + c.ticket);
  mark(key);
  const a = yield go(c.cid, c.version);
  if (a.body && a.body.version) page().actions.version(c.cid, a.body.version);
  // A request that could not be made is taken as answered, as before the
  // asks were named (docs/architecture.md, "Found on the way").
  if (!a.ok && a.why !== "unanswered") { P.toast(a.said); P.reloadChat(); return null; }
  return a.body;
});

/** @param {Page} P @param {number} seq */
export async function press(P, seq) {
  if (await chatCall(P, (cid, version) => P.ask.pressLine(cid, seq, version), "press:" + seq)) P.loadTickets();
}

/** The draft split, or kept as one. @param {Page} P @param {{ seq: number, split: boolean, subs: boolean[] }} x */
export async function draft(P, x) {
  const b = await chatCall(P, (cid, version) => P.ask.draft(cid, x.split, x.subs, version), "draft");
  if (b && b.draft) P.setCur({ lines: P.S().cur.lines.map((l) => (l.seq === x.seq ? { ...l, draft: b.draft } : l)) });
}

/** @param {Page} P */
export async function file(P) {
  P.closeSheet();
  const c = P.S().cur.chat;
  if (c && await chatCall(P, P.ask.fileDraft, "file:" + c.cid)) { P.loadTickets(); P.reloadChat(); }
}

/** @param {Page} P */
export async function keep(P) {
  if (await chatCall(P, P.ask.keepDraft, "keep:" + P.S().cur.cid)) P.reloadChat();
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
  const a = yield P.ask.comment(n, text);
  P.toast(a.ok ? "Your answer is posted on #" + n + "." : a.said);
  view(n).refresh();
});

/** Pins a chat, or unpins it. */
export const pin = action(function* (/** @type {Page} */ P, /** @type {string} */ cid, /** @type {boolean} */ on) {
  mark("pin:" + cid);
  const a = yield P.ask.pin(cid, on);
  if (!a.ok) { P.toast(a.said); P.loadState(); return; }
  const pins = a.body.pins || [];
  page().actions.patch({ pins });
  for (const c of P.S().chats) if (c.pinned !== pins.includes(c.cid)) page().actions.chat({ ...c, pinned: pins.includes(c.cid) });
});

// ---- The views over the chat ----

/** Asks industry for an Auto release plan of the board. */
export const propose = action(function* (/** @type {Page} */ P) {
  mark("plan");
  const a = yield (P.planning || P.ask.plan());
  P.planning = null;
  const sh = P.S().sheet;
  if (!a.ok || !a.body.plan) {
    if (sh?.want) page().actions.patch({ sheet: { kind: "milestones", plan: null, save: "idle" } });
    P.toast(saidIn(a.body));
  } else if (sh?.kind === "milestones") page().actions.patch({ sheet: { kind: "milestones", plan: plannedOf(a.body), save: "idle" } });
});

/** @param {Page} P */
const proposing = async (P) => { await propose(P); P.write("replace"); };

/** Written into the view as it is now: it may have changed or closed. @param {string | undefined} kind @param {string} saved */
const saving = (kind, saved) => { if (kind) { page().actions.save(kind, saved); land(); } };

/** The plan, applied on the board it was made from; stale when that board changed. */
const applying = action(function* (/** @type {Page} */ P, /** @type {Planned} */ plan) {
  pressed(P, "releases");
  mark("apply");
  return yield P.ask.apply(plan.asOf);
});

/** @param {Page} P */
export async function apply(P) {
  const sh = P.S().sheet;
  if (!sh || !sh.plan) return;
  const a = await applying(P, sh.plan);
  if (a.why === "stale") { P.toast(a.said); await again(releases()); return proposing(P); }
  if (!a.ok) { P.toast(a.said); return P.loadReleases(); }
  P.set({ sheet: { kind: "milestones", plan: null, save: "saving" } });
  P.write("replace");
  P.toast(a.body.said);
  await Promise.all([again(releases()), again(tickets())]);
  saving("milestones", "saved");
}

/**
 * A move on the board it was made on: one landing after another's is
 * refused, and the board read again.
 * @param {Page} P @param {Pin} pin @param {string} to @param {number} at
 */
export async function move(P, pin, to, at) {
  const slots = () => P.releasesNow()?.places || [];
  const slot = slots().find((x) => x.slot === to), n = pinNumber(pin), kind = P.S().sheet?.kind;
  pressed(P, "releases", "t:" + n);
  saving(kind, "saving");
  const a = await sent(() => P.ask.moveUnit(pin, to, at < 0 ? (slot ? slot.work.length : 0) : at, P.releasesNow()?.asOf));
  if (!a.ok) { saving(kind, "idle"); P.toast(a.said); await P.loadReleases(); return false; }
  await Promise.all([again(releases()), again(tickets())]);
  saving(kind, "saved");
  P.toast(a.body.said);
  return true;
}

/**
 * A move pressed under the chat's box or in the ticket view: the release
 * there shows it busy until the move ends. Once it is saved, which can be
 * after its action returns, its view closes if the person is still on it.
 * @type {typeof move}
 */
export const shift = async (P, pin, to, at) => {
  const { sheet, cur } = P.S();
  const ok = await action(function* () { mark("move:" + pinNumber(pin)); return yield move(P, pin, to, at); })();
  if (ok && sheet?.kind === "ticket") {
    // It waits while the view is not saved yet, and ends with the view. The
    // close is out of the effect, where reads and writes are in step.
    const stop = follow(() => { const s = P.S().sheet; return s ? s.kind + " " + s.save : ""; }, (v) => (v === "ticket saved" || !v.startsWith("ticket")) && queueMicrotask(() => {
      stop();
      const c = P.S().cur;
      if (v === "ticket saved" && c.cid === cur.cid && c.n === cur.n) P.closeSheet();
    }));
  }
  return ok;
};

/** A press on a ticket, as industry's ticket page makes it. */
const acting = action(function* (/** @type {Page} */ P, /** @type {number} */ n, /** @type {TicketPress} */ p) {
  /** @type {Marked} */
  const act = p.kind === "offered" ? p.act : p;
  pressed(P, "t:" + n);
  mark("act:" + n + ":" + act.kind + (act.choice ? ":" + act.choice : ""));
  const a = yield P.ask.act(n, p);
  // The truth, with the action: the view the press answered, with no
  // second read, and the row as it is now. A refused press reads the view.
  if (a.ok && a.body.view) view(n).put(a.body.view);
  else view(n).refresh();
  tickets().refresh();
  return a;
});

/** @param {Page} P @param {number} n @param {Offered} action */
export async function act(P, n, action) {
  if (holding(action) && !action.reason) return askHold(P, n);
  if (replying(action) && !action.text) return askReply(P, n);
  if (closing(action)) return askClose(P, n, /** @type {string[]} */ (action.reasons || []));
  const a = await acting(P, n, { kind: "offered", act: action });
  if (!a.ok) return P.toast(a.said);
  P.closeSheet();
  // The chat's own ticket: a filed draft's presses are on the one it filed.
  const { cur } = P.S(), c = cur.chat;
  if ((c ? (isWizard(c) ? c.filed : c.ticket) : cur.n) !== n) P.openTicket(n);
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
    const a = yield P.ask.act(k, { kind: "plan" });
    if (a.ok) asked++;
    else refused.push({ n: k, why: a.said });
  }
  tickets().refresh();
  return { asked, refused };
});

/** An epic's Ask for a blueprint: says how many were asked, and why the others were not. @param {Page} P @param {number} n */
export async function planEpic(P, n) {
  const t = P.ticketNow(n);
  if (!t) return;
  const plan = planOf(t, (k) => P.ticketNow(k));
  if (!plan.parts.length) return P.toast(plan.why || "");
  const r = await planning(P, n, plan.parts);
  P.toast(planSaid(n, r.asked, plan.left, r.refused));
}

// ---- The release presses (D10) ----

/** A release's step, as the person: neither merges on its own. */
const releasing = action(function* (/** @type {Page} */ P, /** @type {"prepare" | "release"} */ step, /** @type {string} */ kind) {
  pressed(P, "releases");
  mark("release:" + kind);
  const a = yield P.ask[step](kind);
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
  P.toast(a.ok && typeof a.body.said === "string" ? a.body.said : saidIn(a.body));
  return a.ok;
}

/** Prepare asks first: it opens a version bump. @param {Page} P @param {{ kind: string, name: string, version: string }} x */
function askPrepare(P, x) {
  ask(P, "Prepare " + x.name + "?", [el("p", null, "This opens a version bump for " + x.version + ". Nothing is released until you approve it.")],
    "Not yet", [["Prepare " + x.name, "Preparing…", async () => { await releaseStep(P, "prepare", x.kind); }]], "obeya-primary");
}

/**
 * Approve: a prepared release's version bump, changelog and UAT preview,
 * with the press that releases it, which asks first.
 * @param {Page} P @param {Approve} x what the board's model shows of it (approveOf)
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
  const u = x.uat;
  if (u) {
    const full = /** @type {HTMLAnchorElement} */ (el("a", "obeya-btn", "Open in a full window"));
    Object.assign(full, { href: u, target: "_blank", rel: "noopener noreferrer" });
    uat.append(button("obeya-btn", "Open UAT", () => { import("./obeya-preview.js").then((m) => m.openPreview(u)); }), full);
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
 * @param {Page} P @param {Approve} x @param {HTMLButtonElement} go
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

/** A choice in a line; where it leads opens. @param {Page} P @param {LineChoice} x */
export async function choose(P, x) {
  const b = await chatCall(P, (cid, version) => P.ask.choose(cid, x.seq, x.choice, version), "choose:" + x.seq + ":" + x.choice);
  const go = b && b.go;
  if (!go) return;
  if (go.cid) P.openChat(go.cid);
  else if (go.ticket) P.openTicket(go.ticket);
  else if (go.view === "milestones") P.openSheet("milestones", go.plan === "auto" ? true : null);
}

/** Anchors a menu under the bar, or lets it go. */
export const anchor = action(function* (/** @type {Page} */ P, /** @type {string} */ which, /** @type {boolean} */ v) {
  const to = { ...P.S().anchors, [which]: v };
  const a = yield P.ask.anchors(to.tasks, to.milestones);
  if (!a.ok) { P.toast(a.said); P.loadState(); return; }
  page().actions.patch({ anchors: { tasks: !!a.body.tasks, milestones: !!a.body.milestones } });
  P.toast(v ? (which === "tasks" ? "Tasks" : "Milestones") + " stays open under the bar for you." : "Unanchored.");
});

/** A new command of the person's. */
export const saveCommand = action(function* (/** @type {Page} */ P, /** @type {{ name: string, text: string, shared?: boolean }} */ x) {
  mark("cmd:new");
  if (!/^[a-z][a-z0-9-]{0,31}$/.test(x.name) || P.S().commands.some((c) => c.builtin && c.name === x.name)) {
    // Long enough to draw the form busy, then as it was.
    yield Promise.resolve();
    P.toast(NAME_RULE);
    return;
  }
  const a = yield P.ask.addCommand(x.name, x.text, x.shared);
  if (!a.ok) P.toast(a.said);
  else P.toast("Saved /" + x.name + ".");
  P.loadState();
});

/** A command shared, kept to oneself, or deleted. */
export const command = action(function* (/** @type {Page} */ P, /** @type {string} */ name, /** @type {() => Promise<unknown>} */ go, /** @type {string} */ done) {
  mark("cmd:" + name);
  const a = yield go();
  P.toast(a.ok ? done : a.said);
  P.loadState();
});

/** A file for the chat in view, uploaded at once. @param {Page} P @param {{ key: string, name: string, size: number, data: string }} x */
export async function attach(P, x) {
  page().actions.upload({ key: x.key, name: x.name, size: x.size, id: null });
  P.write("replace");
  const a = await uploading(P, x);
  P.write("replace");
  if (!a.ok) { P.toast(a.said); page().actions.upload({ key: x.key }, true); return; }
  page().actions.upload({ key: x.key, id: a.body.file.id });
}

const uploading = action(function* (/** @type {Page} */ P, /** @type {{ name: string, data: string }} */ x) {
  const c = yield* ensureChat(P);
  return c ? yield P.ask.upload(c.cid, x.name, x.data) : { ok: false, why: "down", said: DOWN, body: {} };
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
    if (!a.ok) {
      go.disabled = false;
      go.removeAttribute("aria-busy");
      go.textContent = "Send the reply";
      why.textContent = a.said;
      return;
    }
    dlg.close();
    P.closeSheet();
    const { cur } = P.S(), c = cur.chat;
    if ((c ? (isWizard(c) ? c.filed : c.ticket) : cur.n) !== n) P.openTicket(n);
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
  /** @type {Ticket[]} */
  const open = peek(tickets())?.tickets || [];
  return open.filter((t) => t.n !== n && !t.isEpic && !shipped(t.stage))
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
    dup.setCustomValidity(reason !== "duplicate" ? "" : of == null ? NEEDS_DUPLICATE : of === n ? "#" + n + " cannot duplicate itself." : "");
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
      if (!a.ok) { err.textContent = a.said; err.hidden = false; return; }
      releases().refresh();
      /** @type {HTMLDialogElement} */ (P.d.getElementById("obeya-confirm")).close();
      dlg.close();
      P.closeSheet();
      P.toast(a.body.said);
      const { cur } = P.S(), c = cur.chat;
      if ((c ? (isWizard(c) ? c.filed : c.ticket) : cur.n) !== n) P.openTicket(n);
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
  const n = aboutTicket(c) ? c.ticket : c.joined ? null : c.filed, draft = !c.filed && (c.draft === "open" || c.draft === "kept");
  /** @param {boolean} log @param {boolean} [answers] */
  const remove = async (log, answers = false) => {
    const a = await sent(() => P.ask.removeChat(cid, log, answers));
    // The millwright asks on this ticket: the logbook entry would be the
    // answer, so the person chooses (A15). Opened once this dialog closes.
    if (a.why === "refused" && a.body && a.body.ask && n) { P.w.setTimeout(() => askAnswer(P, n, a, () => remove(true, true)), 0); return; }
    if (!a.ok) return P.toast(a.said);
    P.gone(cid);
    P.toast(log && a.body.logged ? "Added to the logbook of #" + n + ", and the chat is removed." : "The chat is removed.");
  };
  /** @type {[string, string, () => Promise<void>][]} */
  const presses = n ? [["Add to logbook, then remove", "Adding to the logbook…", () => remove(true)]] : [];
  presses.push(["Remove chat", "Removing…", () => remove(false)]);
  ask(P, "Remove this chat?", [el("p", "obeya-confirm-what", chatTitle(c)),
    el("p", null, "This conversation is kept only here. It is not part of " + (n ? "#" + n + " or its logbook" : "any ticket or logbook") + ", so once it is removed it cannot be brought back."),
    el("p", "obeya-confirm-note", n ? "#" + n + " and its comments stay just as they are." : draft ? "The draft in it has not been filed, so it goes too." : isEpic(c) || c.joined ? "The epic and its tickets stay just as they are." : "No ticket changes.")],
  "Keep it", presses);
}

/**
 * A comment would answer the millwright's open ask: its options, or the
 * comment itself as the answer.
 * @param {Page} P @param {number} n @param {{ body: { ask: { question?: string, options?: string[] } }, said: string }} a @param {() => Promise<void>} asAnswer
 */
function askAnswer(P, n, a, asAnswer) {
  const k = a.body.ask;
  /** @type {[string, string, () => Promise<void>][]} */
  const presses = (k.options || []).map((/** @type {string} */ o) => [o, "Posting…", () => answer(P, n, o)]);
  presses.push(["Post it as my answer", "Posting…", asAnswer]);
  ask(P, "The millwright asks on #" + n, [el("p", "obeya-confirm-what", k.question || ""), el("p", null, a.said)], "Keep it", presses);
}

/** @param {Page} P */
export function askClear(P) {
  const s = P.S(), n = s.chats.filter((c) => c.title || !isWizard(c)).length, drafts = s.chats.filter((c) => !c.filed && c.draft === "open").length;
  const ul = el("ul", "obeya-purge-list");
  for (const t of [n + " chats, with everything said in them", drafts ? drafts + " unfiled draft" + (drafts === 1 ? "" : "s") : "", s.pins.length + " pinned chats", s.recent.length + " recently opened tickets"]) if (t) ul.append(el("li", null, t));
  ask(P, "Clear all your history?", [el("p", "obeya-confirm-what", "This removes, for @" + s.login + " only:"), ul,
    el("p", null, "None of this is part of any ticket or logbook, so once it is cleared it cannot be brought back."),
    el("p", "obeya-confirm-note", "Tickets, comments and logbooks stay just as they are. Your anchored menus stay too.")],
  "Keep my history", [["Clear all my history", "Clearing…", async () => {
    const a = await sent(() => P.ask.clearHistory());
    if (!a.ok) return P.toast(a.said);
    P.set({ chats: [], pins: [], recent: [], needs: P.S().needs.filter((x) => !x.cid) });
    P.clearSearch();
    P.newChat("replace");
    P.toast("Your history is cleared. No ticket changed.");
  }]]);
}
