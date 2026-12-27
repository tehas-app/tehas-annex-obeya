// Search of one's own chats and the tickets (U3): the box in the top bar
// (#obeya-q) asks the annex's search as the words settle, and the
// results drop down under it (#obeya-results): one's own chats first,
// then the tickets, exact hits before the ones that mean the same
// ("related"). "Searching…" shows while the words settle. A search that
// cannot be read says so in place of the hits, never that nothing was
// found (hard rule 4). A hit opens what it names by writing its address;
// a click outside folds the results, and the address names the words
// only while their results show.
import type { Route, ViewCtx } from "./types.js";
import { createRoot, createSignal, html, insert } from "./solid.js";
import { baseOf, followRoute, routeFromLocation } from "./route.js";
import { short } from "./text.js";
import { SHOWN, allButton, chatKind, go, here, needReleases, needState, onChatsAgain, openList, releaseTitle, stageKey, ticketOf, words, world, worldTick } from "./side.js";
import { SEARCH_UNREAD, type Hits, mark, marked, searchFor, whoOf } from "./list.js";

/** How long the words settle before they are asked (the 1.x wait). */
const SETTLE = 250;

/** One hit as the results draw it. */
interface Hit {
  where: string;
  cls: string;
  n?: number;
  snip: [string, string, string];
  related: boolean;
  open: Partial<Route>;
}

/** The hits, exact ones first, as the results list them, without the chats removed here. Pure but for the world. */
export function hitsOf(h: Hits, q: string, now: number): { chats: Hit[]; tickets: Hit[] } {
  const exactFirst = <T extends { related: boolean }>(xs: T[]): T[] => xs.filter((x) => !x.related).concat(xs.filter((x) => x.related));
  const chats = exactFirst(h.messages.filter((x) => !world.gone.includes(x.cid)).map((x) => {
    const c = world.chats.find((k) => k.cid === x.cid);
    return { where: whoOf(x) + " in " + x.title + " · " + short(x.at, now), cls: c ? chatKind(c)[1] : "obeya-k-wizard", snip: mark(x.snippet, q), related: !!x.related, open: { chat: { cid: x.cid }, m: x.seq } };
  }));
  const tickets = exactFirst(h.tickets.map((t) => {
    const row = ticketOf(t.n) ?? { n: t.n, title: t.title, stage: t.stage };
    const rel = h.placesUnread || world.placesUnread ? "Unreadable" : releaseTitle(t.release);
    return { where: rel + " · " + words(row) + (t.pull ? " · pull request #" + t.pull : ""), cls: "obeya-s-" + stageKey(t), n: t.n, snip: mark(t.title, q), related: !!t.related, open: { chat: { n: t.n } } };
  }));
  return { chats, tickets };
}

export function mountSearch(ctx: ViewCtx): void {
  const d = ctx.document, w = d.defaultView;
  const q = d.getElementById("obeya-q") as HTMLInputElement | null;
  const res = d.getElementById("obeya-results");
  const box = d.getElementById("obeya-search");
  if (!q || !res || !w || !ctx.source) return;
  // The words asked, their answer (null while it is out), and whether the results show.
  const [words_, setWords] = createSignal("");
  const [hits, setHits] = createSignal<Hits | null>(null);
  let timer: ReturnType<typeof setTimeout> | null = null;
  let asking = "";
  /** Counts the questions sent, so only the latest answer is kept. */
  let turn = 0;
  /** Sends the words now; an answer to an older question is dropped. */
  const send = (text: string): void => {
    const mine = ++turn;
    void searchFor(ctx, text).then((h) => {
      if (mine === turn && asking === text) setHits(h);
    });
  };

  const show = (on: boolean): void => {
    res.hidden = !on;
  };
  /** On a phone the box opens over the bar, and folds once it is left empty. */
  const open = (on: boolean): void => {
    d.body.classList.toggle("obeya-search-open", on);
  };
  /** Names the words in the address while their results show. */
  const say = (text: string): void => {
    const r = here(d);
    if (r && !(r.list && r.list.kind === "search") && r.q !== text) go(d, { ...r, q: text }, "replace");
  };
  /** Asks the annex for the words once they settle. */
  const ask = (text: string, now = false): void => {
    if (timer) clearTimeout(timer);
    timer = null;
    asking = text;
    setWords(text);
    setHits(null);
    if (!text) {
      show(false);
      if (d.activeElement !== q) open(false);
      return;
    }
    show(true);
    // The releases and the chats name the hits; they are read alongside,
    // and the hits draw again when they come in, so the search's own
    // answer never waits on them.
    void needReleases(ctx);
    void needState(ctx);
    turn++;
    timer = setTimeout(() => {
      timer = null;
      send(text);
    }, now ? 0 : SETTLE);
  };
  const clear = (): void => {
    q.value = "";
    ask("");
    say("");
  };

  /** One hit's button: it opens what it names and folds the results. */
  const hitRow = (x: Hit): Element => {
    const b = html`<button class=${"obeya-hit " + x.cls} type="button"><span class="obeya-where"><span class="obeya-dot"></span><b>${x.where}</b></span><span class="obeya-snip">${x.n === undefined
      ? null
      : html`<span class="obeya-num">#${x.n}</span>`}${marked(x.snip)}${x.related ? html`<span class="obeya-near-tag">related</span>` : null}</span></button>` as Element;
    b.addEventListener("click", () => {
      q.value = "";
      ask("");
      go(d, { ...x.open, q: "" }, "push");
    });
    return b;
  };
  const group = (title: string, hs: Hit[], where: "chats" | "tickets"): unknown =>
    !hs.length
      ? null
      : [
          html`<div class="obeya-res-head">${title}<span>${String(hs.length)}</span></div>`,
          hs.slice(0, SHOWN).map(hitRow),
          hs.length > SHOWN ? allButton(hs.length, () => openList(d, { kind: "search", in: where }, words_())) : null,
        ];

  createRoot(() => {
    insert(res, () => {
      const text = words_(), h = hits();
      worldTick();
      if (!text) return null;
      if (!h) return html`<p class="obeya-searching">Searching…</p>`;
      if (h.down) return html`<p class="obeya-res-none">${SEARCH_UNREAD}</p>`;
      const { chats, tickets } = hitsOf(h, text, Date.now());
      if (!chats.length && !tickets.length) return html`<p class="obeya-res-none">${"Nothing found for “" + text + "”. Try another word."}</p>`;
      return [group("In your chats", chats, "chats"), group("Tickets", tickets, "tickets")];
    });
  });

  q.addEventListener("input", () => {
    const text = q.value.trim();
    ask(text);
    say(text);
  });
  q.addEventListener("keydown", (e: Event) => {
    if ((e as KeyboardEvent).key === "Escape") {
      clear();
      q.blur();
    }
  });
  // Back in the box, the results come back for the same words.
  q.addEventListener("focus", () => {
    const text = q.value.trim();
    if (text && res.hidden) {
      show(true);
      say(text);
    }
  });
  // A click outside the box and its results folds them.
  d.addEventListener("click", (e: Event) => {
    if (res.hidden || (box ?? res).contains(e.target as Node)) return;
    show(false);
    say("");
  });
  // The "/" key goes to the box, from anywhere but a field or a dialog.
  d.addEventListener("keydown", (e: Event) => {
    const k = e as KeyboardEvent;
    if (k.key !== "/" || k.ctrlKey || k.metaKey || k.altKey) return;
    const t = k.target as Element | null;
    if (t && t.closest && t.closest("input, textarea, dialog")) return;
    e.preventDefault();
    open(true);
    q.focus();
  });
  d.getElementById("obeya-search-toggle")?.addEventListener("click", (e: Event) => {
    e.stopPropagation();
    open(true);
    q.focus();
  });
  q.addEventListener("blur", () => setTimeout(() => {
    if (!q.value && !(box ?? res).contains(d.activeElement)) open(false);
  }, 150));

  // The address's words: searched at once when the page opens on them,
  // and again when a step of history names other words.
  const take = (r: Route): void => {
    if (r.list && r.list.kind === "search") return;
    if (r.q === asking || (r.q === "" && res.hidden)) return;
    if (!r.q) {
      if (d.activeElement !== q) q.value = "";
      ask("");
      return;
    }
    if (q.value.trim() !== r.q) q.value = r.q;
    ask(r.q, true);
  };
  take(routeFromLocation(w.location, baseOf(d)));
  followRoute(w, take);
  // After a clearing the answer held may name chats that are gone: the
  // same words are asked again, shown or folded as they were, so the
  // results never bring a cleared chat back.
  onChatsAgain(() => {
    if (!asking || timer) return;
    setHits(null);
    send(asking);
  });
}
