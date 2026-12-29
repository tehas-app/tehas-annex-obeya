// The lists a "View all" opens (U3): one native dialog, #obeya-list, a
// table whose column heads sort it and whose rows open what they name.
// The address says which list is open (?list=...), its sort, its order
// and its filter, so the dialog follows the route: a goto, a back step
// or a write of the page's own opens, redraws or closes it. Rows come
// from the world side.ts reads; a search's list asks the annex's search.
// A list whose reads are out shows placeholders; one that cannot be read
// says so in place of its rows, never an empty list (hard rule 4).
import type { Answer, ListRoute, Route, ViewCtx } from "./types.js";
import { createRoot, createSignal, html, insert } from "./solid.js";
import { baseOf, chatAddress, followRoute, routeFromLocation } from "./route.js";
import { DOWN, PLACES_UNREAD, ago } from "./text.js";
import {
  STAGES, chatKind, chatState, chatTitle, go, here, listed, needReleases, needState, needTickets, onChatsAgain, relCell, releaseTitle,
  skeleton, stageKey, stageName, stageNameOf, ticketOf, words, world, worldTick, type TicketRow,
} from "./side.js";

/** The words the search says when its answer cannot be read (the prototype's). */
export const SEARCH_UNREAD = "Search cannot be read just now.";

/** One of the annex's search hits in one's chats. */
export interface MessageHit {
  cid: string;
  seq: number;
  title: string;
  who?: string;
  snippet: string;
  at: number;
  related?: boolean;
}

/** One of the annex's search hits among the tickets. */
export interface TicketHit {
  n: number;
  title: string;
  stage: string | null;
  release?: string | null;
  related?: boolean;
  pull?: number | null;
}

/** The annex's search answer, read: hits, or `down` when it cannot be read. */
export interface Hits {
  tickets: TicketHit[];
  messages: MessageHit[];
  placesUnread: boolean;
  down: boolean;
}

/** Asks the annex's search; a refused or lost answer is down, never nothing found. */
export async function searchFor(ctx: ViewCtx, q: string): Promise<Hits> {
  const a: Answer = await ctx.source.get("/search?q=" + encodeURIComponent(q));
  const b = a.body as Partial<{ tickets: TicketHit[]; messages: MessageHit[]; places_unread: boolean }> | null;
  if (!a.ok || !b || typeof b !== "object") return { tickets: [], messages: [], placesUnread: false, down: true };
  return { tickets: Array.isArray(b.tickets) ? b.tickets : [], messages: Array.isArray(b.messages) ? b.messages : [], placesUnread: !!b.places_unread, down: false };
}

/** Who said a hit, as the server words it, or unreadable. */
export const whoOf = (x: { who?: unknown }): string => (typeof x.who === "string" && x.who ? x.who : "Unreadable");

/**
 * Where a word stands in a text, case aside, by the text's own places:
 * a letter that grows when lowercased never moves the match.
 */
function findWord(text: string, word: string): number {
  if (!word) return -1;
  const w = word.toLowerCase();
  for (let i = 0; i + word.length <= text.length; i++) {
    if (text.slice(i, i + word.length).toLowerCase() === w) return i;
  }
  return -1;
}

/** The words around a match: before, the match, after. */
export function mark(text: string, word: string): [string, string, string] {
  const at = findWord(text, word);
  if (at < 0) return [text, "", ""];
  const from = Math.max(0, at - 40), to = Math.min(text.length, at + word.length + 70);
  return [(from ? "..." : "") + text.slice(from, at), text.slice(at, at + word.length), text.slice(at + word.length, to) + (to < text.length ? "..." : "")];
}

/** A match drawn with its mark. */
export const marked = (m: [string, string, string]): Element => html`<span>${m[0]}${m[1] ? html`<mark>${m[1]}</mark>` : null}${m[2]}</span>`;

// ---- The list's model: pure, from the world and the route ----

type Cell = string | { tag: string; cls: string } | { mark: [string, string, string] };
interface Col {
  key: string;
  label: string;
  cls?: string;
  dir?: "asc" | "desc";
}
interface Row {
  text: string;
  current?: boolean;
  open: Partial<Route>;
  cells: Record<string, Cell>;
  sort: Record<string, string | number>;
}
export interface Spec {
  title: string;
  sub: string;
  ready: boolean;
  down?: string;
  cols: Col[];
  rows: Row[];
}

const ORDER: Record<string, number> = Object.fromEntries(STAGES.concat([["other", "Other"]]).map(([k], i) => [k, i]));
const RELS = ["current", "next", "backlog"];
const TICKET_COLS: Col[] = [{ key: "n", label: "#", cls: "obeya-num" }, { key: "title", label: "Ticket" }, { key: "stage", label: "Stage" }, { key: "epic", label: "Epic" }, { key: "rel", label: "Release" }];

/** The sort a list opens with, by its kind (the 1.x order). */
export function order(l: ListRoute): [string, "asc" | "desc"] {
  const k = l.kind;
  return k === "chats" ? ["at", "asc"] : k === "recent" ? ["t", "desc"] : k === "needs" ? ["at", "desc"]
    : k === "search" ? (l.in === "chats" ? ["at", "asc"] : ["n", "asc"])
    : k === "release" ? [l.release !== "all" ? "stage" : "rel", "asc"] : [k === "stage" ? "n" : "stage", "asc"];
}

function ticketRows(ts: TicketRow[], extra?: (t: TicketRow) => { cells: Record<string, Cell>; sort: Record<string, string | number> }): Row[] {
  return ts.map((t) => {
    const ep = t.epic ? ticketOf(t.epic) : undefined, rel = relCell(t), name = stageNameOf(t);
    const more = extra ? extra(t) : { cells: {}, sort: {} };
    return {
      text: [t.n, t.title, name, ep ? ep.title : "", rel].join(" "), current: world.cur.n === t.n, open: { chat: { n: t.n } },
      cells: { n: "#" + t.n, title: t.title, stage: { tag: name, cls: "obeya-s-" + stageKey(t) }, epic: ep ? ep.title : "On its own", rel, ...more.cells },
      sort: { n: t.n, title: t.title, stage: ORDER[stageKey(t)] ?? 9, epic: ep ? ep.title : "~", rel: RELS.indexOf(t.release || "") + 1 || 9, ...more.sort },
    };
  });
}

/** What a list holds, by its route (the needs list is needsSpec's); `hits` is a search list's answer. */
export function spec(l: ListRoute, q: string, hits: Hits | null, now: number): Spec {
  const ts = world.list, tickets = world.tickets === "ready";
  if (l.kind === "chats") {
    const cs = listed();
    return {
      title: "All chats", sub: cs.length + " conversations, newest first", ready: world.state === "ready",
      cols: [{ key: "title", label: "Chat" }, { key: "kind", label: "Kind" }, { key: "state", label: "Status" }, { key: "at", label: "Last active", cls: "obeya-n" }],
      rows: cs.map((c) => {
        const [kind, cls] = chatKind(c);
        return { text: chatTitle(c) + " " + kind + " " + chatState(c), current: c.cid === world.cur.cid, open: { chat: { cid: c.cid } },
          cells: { title: chatTitle(c), kind: { tag: kind, cls }, state: chatState(c), at: ago(c.at, now) }, sort: { title: chatTitle(c), kind, state: chatState(c), at: now - c.at } };
      }),
    };
  }
  if (l.kind === "recent") {
    const rs = world.recent.filter((r) => ticketOf(r.n));
    return {
      title: "Tickets you opened", sub: rs.length + " tickets, the latest first", ready: tickets && world.state === "ready",
      cols: TICKET_COLS.filter((c) => c.key !== "epic").concat([{ key: "t", label: "Opened", cls: "obeya-n", dir: "desc" }]),
      rows: ticketRows(rs.flatMap((r) => ticketOf(r.n) ?? []), (t) => {
        const at = rs.find((x) => x.n === t.n)?.at ?? 0;
        return { cells: { t: ago(at, now) }, sort: { t: at } };
      }),
    };
  }
  if (l.kind === "search") {
    const down = hits && hits.down ? SEARCH_UNREAD : "";
    if (l.in === "chats") {
      const ms = hits ? hits.messages.filter((x) => !world.gone.includes(x.cid)) : [];
      return {
        title: "“" + q + "” in your chats", sub: ms.length + " messages, newest first", ready: !!hits, down,
        cols: [{ key: "text", label: "Message" }, { key: "who", label: "From" }, { key: "chat", label: "Chat" }, { key: "at", label: "When", cls: "obeya-n" }],
        rows: ms.map((x) => {
          const who = whoOf(x);
          return { text: x.snippet, open: { chat: { cid: x.cid }, m: x.seq }, cells: { text: { mark: mark(x.snippet, q) }, who, chat: x.title, at: ago(x.at, now) },
            sort: { text: x.snippet, who, chat: x.title, at: now - x.at } };
        }),
      };
    }
    const found = (hits ? hits.tickets : []).flatMap((x) => ticketOf(x.n) ?? []);
    return { title: "“" + q + "” in tickets", sub: found.length + " tickets", ready: !!hits && tickets, down, cols: TICKET_COLS, rows: ticketRows(found) };
  }
  if (l.kind === "release") {
    // Releases that cannot be read place no ticket, and never load forever (OB-109).
    const one = l.release && l.release !== "all" ? l.release : null;
    const down = !world.readable ? "" : world.placesUnread ? PLACES_UNREAD : world.releases === "down" ? world.releasesSaid : "";
    const here = ts.filter((t) => !down && (one ? t.release === one : RELS.includes(t.release || "")));
    const ready = tickets && (world.releases === "ready" || world.releases === "down");
    return {
      title: !one ? "Tickets by release" : down || !ready ? one.charAt(0).toUpperCase() + one.slice(1) : releaseTitle(one),
      sub: down || !ready ? "" : here.length + " tickets" + (one ? "" : ", in release order"),
      ready: ready || (!!down && world.tickets !== "loading"), down, cols: TICKET_COLS, rows: ticketRows(here),
    };
  }
  const st = l.kind === "stage" ? l.stage ?? null : null, here = st ? ts.filter((t) => stageKey(t) === st) : ts;
  return {
    title: st ? stageName(st) : "All tasks", sub: here.length + (st ? " tickets" : " tickets, by stage"), ready: tickets,
    cols: TICKET_COLS.concat([{ key: "words", label: "Status" }]), rows: ticketRows(here, (t) => ({ cells: { words: words(t) }, sort: { words: words(t) } })),
  };
}

/** The needs list: the reminders of chats first, then the tickets. */
function needsSpec(ctx: ViewCtx, now: number): Spec {
  const nd = ctx.store.state.needs;
  const left: Row[] = nd.filter((x) => x.cid !== undefined).map((x) => {
    const c = world.chats.find((k) => k.cid === x.cid), title = c ? chatTitle(c) : "A chat";
    return { text: title + " " + x.text, open: { chat: { cid: x.cid as string } }, cells: { n: "", title, stage: "", epic: "", rel: "", state: x.text, at: x.at ? ago(x.at, now) : "" },
      sort: { n: 0, title, stage: 9, epic: "~", rel: 9, state: x.text, at: x.at ? now - x.at : 0 } };
  });
  const tk = nd.filter((x) => x.cid === undefined && ticketOf(x.n));
  const rows = left.concat(ticketRows(tk.flatMap((x) => ticketOf(x.n) ?? []), (t) => {
    const x = tk.find((y) => y.n === t.n);
    return { cells: { state: x ? x.text : "", at: "" }, sort: { state: x ? x.text : "", at: 0 } };
  }));
  return {
    title: "Needs you", sub: nd.length + " things, waiting longest first", ready: world.tickets === "ready",
    cols: TICKET_COLS.concat([{ key: "state", label: "Status" }, { key: "at", label: "Since", cls: "obeya-n", dir: "desc" }]), rows,
  };
}

/** The order a list with these columns shows for its route: a sort it has no column for gives the one it opens with. */
export function shownOrder(cols: Col[], l: ListRoute): { sort: string; dir: "asc" | "desc" } {
  const [by, to] = order(l);
  const sort = l.sort && cols.some((c) => c.key === l.sort) ? l.sort : by;
  const dir = (l.dir as "asc" | "desc" | undefined) || (l.sort ? cols.find((c) => c.key === sort)?.dir || "asc" : to);
  return { sort, dir };
}

/** The list's rows in the route's order, filtered by its words. */
export function sorted(sp: Spec, l: ListRoute): { rows: Row[]; sort: string; dir: "asc" | "desc" } {
  const { sort, dir } = shownOrder(sp.cols, l);
  const f = (l.filter || "").trim().toLowerCase(), k = dir === "desc" ? -1 : 1;
  const rows = sp.rows.filter((r) => !f || r.text.toLowerCase().includes(f)).sort((a, b) => {
    const x = a.sort[sort], y = b.sort[sort];
    return (typeof x === "number" && typeof y === "number" ? x - y : String(x ?? "").localeCompare(String(y ?? ""))) * k;
  });
  return { rows, sort, dir };
}

// ---- The dialog ----

/** The line over a list of tickets some of which cannot be read (OB-66). */
function leftOutLine(d: Document): Element | null {
  const l = world.leftOut;
  if (!l.length) return null;
  const p = html`<p class="obeya-no-comments">${l.length + " ticket" + (l.length > 1 ? "s" : "") + " cannot be read now: "}</p>` as Element;
  l.forEach((x, i) => {
    if (i) p.append(", ");
    const a = html`<a class="obeya-ref-chip obeya-ticket" href=${chatAddress(d, { n: x.issue })} title=${x.why}>#${x.issue}</a>` as Element;
    a.addEventListener("click", (e: Event) => {
      e.preventDefault();
      go(d, { chat: { n: x.issue } });
    });
    p.append(a);
  });
  return p;
}

function cell(v: Cell | undefined): unknown {
  if (v === undefined) return "";
  if (typeof v === "string") return v;
  if ("tag" in v) return html`<span class=${"obeya-tag " + v.cls}>${v.tag}</span>`;
  return marked(v.mark);
}

export function mountList(ctx: ViewCtx): void {
  const d = ctx.document, w = d.defaultView;
  const dlg = d.getElementById("obeya-list") as HTMLDialogElement | null;
  const title = d.getElementById("obeya-list-title");
  const body = d.getElementById("obeya-list-body");
  const filter = d.getElementById("obeya-list-filter") as HTMLInputElement | null;
  if (!dlg || !title || !body || !w || !ctx.source) return;
  const [shown, setShown] = createSignal<{ l: ListRoute; q: string } | null>(null);
  /**
   * What the dialog shows now, read at once: a signal set in a handler
   * reads its old value until the drawing flushes, so the dialog's own
   * close and the follow of a clearing read this instead.
   */
  let showing: { l: ListRoute; q: string } | null = null;
  const show = (v: { l: ListRoute; q: string } | null): void => {
    showing = v;
    setShown(v);
  };
  const [hits, setHits] = createSignal<Hits | null>(null);
  let asked = "";
  /** Counts the questions sent, so only the latest answer is kept. */
  let turn = 0;
  /** Asks the annex's search for a search list; an older answer is dropped. */
  const ask = (key: string, q: string): void => {
    asked = key;
    setHits(null);
    const mine = ++turn;
    void searchFor(ctx, q).then((h) => {
      if (mine === turn && asked === key) setHits(h);
    });
  };

  /** Opens, redraws or closes the dialog for the route on screen. */
  const take = (r: Route): void => {
    const l = r.list;
    if (!l) {
      show(null);
      if (dlg.open) dlg.close();
      return;
    }
    void needState(ctx);
    void needTickets(ctx);
    if (l.kind === "release") void needReleases(ctx);
    if (l.kind === "search") {
      const key = (l.in ?? "") + "\u0000" + r.q;
      if (key !== asked) ask(key, r.q);
    } else asked = "";
    show({ l, q: r.q });
    if (filter && d.activeElement !== filter) filter.value = l.filter ?? "";
    if (!dlg.open) {
      try {
        dlg.showModal();
      } catch {
        dlg.setAttribute("open", "");
      }
    }
    // The address names the order the list shows, as the prototype's does:
    // a list opened with no order, half of one or a sort it has no column
    // for takes the order it shows, in place.
    const cols = (l.kind === "needs" ? needsSpec(ctx, Date.now()) : spec(l, r.q, null, Date.now())).cols;
    const { sort, dir } = shownOrder(cols, l);
    if (l.sort !== sort || l.dir !== dir) go(d, { ...r, list: { ...l, sort, dir } }, "replace");
  };
  /** Writes the list's own change to the address, which the dialog follows. */
  const change = (l: Partial<ListRoute>): void => {
    const r = here(d);
    if (!r || !r.list) return;
    go(d, { ...r, list: { ...r.list, ...l } }, "replace");
  };
  const close = (): void => {
    const r = here(d);
    if (r && r.list) go(d, { ...r, list: null, q: r.list.kind === "search" ? "" : r.q }, "replace");
    if (dlg.open) dlg.close();
  };

  createRoot(() => {
    insert(title, () => {
      const s = shown();
      worldTick();
      if (!s) return null;
      const sp = s.l.kind === "needs" ? needsSpec(ctx, Date.now()) : spec(s.l, s.q, hits(), Date.now());
      return [sp.title, sp.sub ? html`<small>${sp.sub}</small>` : null];
    });
    insert(body, () => {
      const s = shown();
      worldTick();
      if (!s) return null;
      const l = s.l, now = Date.now();
      const sp = l.kind === "needs" ? needsSpec(ctx, now) : spec(l, s.q, hits(), now);
      const tk = !(l.kind === "chats" || (l.kind === "search" && l.in === "chats"));
      const down = sp.down || (tk && (!world.readable || world.tickets === "down") ? DOWN : "") || (l.kind === "chats" && world.state === "down" ? DOWN : "");
      if (down) return html`<p class="obeya-list-none">${down}</p>`;
      if (!sp.ready) return skeleton(8, "obeya-list-skel");
      const { rows, sort, dir } = sorted(sp, l);
      const lines = [tk ? leftOutLine(d) : null, tk && world.placesUnread ? html`<p class="obeya-no-comments">${PLACES_UNREAD}</p>` : null];
      if (!rows.length) return [lines, html`<p class="obeya-list-none">Nothing matches that filter.</p>`];
      const heads = sp.cols.map((c) => {
        const th = html`<th scope="col"><button type="button">${c.label}</button></th>` as Element;
        if (c.key === sort) th.setAttribute("aria-sort", dir === "desc" ? "descending" : "ascending");
        th.querySelector("button")?.addEventListener("click", () => change({ sort: c.key, dir: c.key === sort ? (dir === "desc" ? "asc" : "desc") : c.dir || "asc" }));
        return th;
      });
      const trs = rows.map((r) => {
        const tr = html`<tr tabindex="0">${sp.cols.map((c) => html`<td class=${c.cls || null}>${cell(r.cells[c.key])}</td>`)}</tr>` as Element;
        if (r.current) tr.setAttribute("aria-current", "true");
        // Leaving by a row keeps the list's address in the history, for back.
        const open = (): void => {
          show(null);
          dlg.close();
          go(d, r.open, "push");
        };
        tr.addEventListener("click", open);
        tr.addEventListener("keydown", (e: Event) => {
          if ((e as KeyboardEvent).key === "Enter") open();
        });
        return tr;
      });
      return [lines, html`<table><thead><tr>${heads}</tr></thead><tbody>${trs}</tbody></table>`];
    });
  });

  d.getElementById("obeya-list-close")?.addEventListener("click", close);
  dlg.addEventListener("click", (e: Event) => {
    if (e.target === dlg) close();
  });
  // Escape closes the dialog natively: the address follows it.
  dlg.addEventListener("close", () => {
    const r = here(d);
    if (showing !== null && r && r.list) close();
  });
  filter?.addEventListener("input", () => change({ filter: filter.value }));

  take(routeFromLocation(w.location, baseOf(d)));
  followRoute(w, take);
  // After a clearing, an open search list asks its words again, so no
  // row names a chat that is gone. A search list not on screen forgets
  // its answer, and an answer still out, so the same words opening it
  // later are asked again too.
  onChatsAgain(() => {
    const s = showing;
    if (s && s.l.kind === "search" && asked) ask(asked, s.q);
    else {
      asked = "";
      turn++;
    }
  });
}
