// The live stream (U10, P6): the room's one subscribe on its annex's
// stream ("live", relative to the factory scope the view was opened for),
// held open for the page and fanned out to the parts that follow it. The
// annex's events are its own kinds (crates/obeya/src/live.rs, News): each
// part hears the kinds it asks for through `onLive`, and the chat its own
// through `onChatEvent`, so a busy chat follows its lines as they come
// rather than reading itself again. What the stream says of itself is this
// file's: industry's reach as the standing note, the needs into the store,
// and the stream's end. A refused read ends it for good and the page says
// so; an annex out of reach says the room is, and asks again with the
// prototype's wait, doubling as the 1.x page's did to its ceiling; a
// stream the annex closed after it said something is asked for again
// soon, damped when such ends come in a row (RETRY.soon); one the host
// closed is the load's end; an end with a word this release does not
// know is a refusal. Nothing here builds a URL: the stream rides the
// host's port (source.ts).

import type { NeedRow, ViewCtx } from "./types.js";
import type { EndWhy, LiveSource, StreamEvent } from "./source.js";

/** What the page says while its stream is refused: it is not live, and will not be by itself. */
export const LIVE_REFUSED = "Live updates were refused; this page is not live.";
/** What the page says while its annex is out of reach, and it asks again. */
export const ROOM_DOWN = "The room is out of reach; trying again.";

/** The stream's address, relative to the factory scope. */
export const LIVE_PATH = "live";
/**
 * The first wait before the stream is asked again (the prototype's
 * REACH.backoff), and the longest: each failed ask doubles it, as the 1.x
 * page's stream did. `soon` is the wait after a stream that spoke was lost:
 * never at once, so a stream lost as soon as it opens is not asked in a
 * loop (the vendored kit's stream.js waits too after a clean end, and backs
 * off when ends come in a row); each such end that comes within `first`
 * of its stream's opening, in a row, doubles it, which keeps the
 * subscribes far under the host's 20 messages a second; a slower one
 * starts the count again.
 */
export const RETRY = { first: 1000, most: 30000, soon: 250 };

/** One event of the annex's stream, read: its kind, and its fields as the annex wrote them. */
export interface LiveNews {
  kind: string;
  [field: string]: unknown;
}

/** The chat's kinds of the stream: a chat changed, a line came, a chat went, a turn ended. */
export const CHAT_KINDS: readonly string[] = ["chat", "line", "gone", "done"];

/** A chat's news, as `onChatEvent` hands it: the kind and the chat it names. */
export interface ChatNews extends LiveNews {
  /** The chat named, read from `cid` or from `chat.cid`; "" when none. */
  cid: string;
}

const heard = new Map<string, Set<(e: LiveNews) => void>>();

/**
 * Hears the stream's events of `kind` ("tickets", "releases", "ticket",
 * "needs", the chat's kinds), each as the annex wrote it; the returned call
 * stops hearing. Kinds the annex names its factory events by come the same
 * way, with the envelope as `data`.
 * @param {string} kind @param {(e: LiveNews) => void} fn
 */
export function onLive(kind: string, fn: (e: LiveNews) => void): () => void {
  let set = heard.get(kind);
  if (set === undefined) heard.set(kind, (set = new Set()));
  set.add(fn);
  return (): void => {
    set.delete(fn);
  };
}

/**
 * The chat's seam (U6): `fn` hears every chat kind of the stream, with
 * the chat it names, so the chat in view follows its lines and its end
 * of turn as they come. The returned call stops hearing.
 * @param {(e: ChatNews) => void} fn
 */
export function onChatEvent(fn: (e: ChatNews) => void): () => void {
  const each = (e: LiveNews): void => {
    const chat = e.chat as { cid?: unknown } | undefined;
    const cid = typeof e.cid === "string" ? e.cid : chat && typeof chat.cid === "string" ? chat.cid : "";
    fn({ ...e, cid });
  };
  const stops = CHAT_KINDS.map((k) => onLive(k, each));
  return (): void => {
    for (const stop of stops) stop();
  };
}

/**
 * An event of the stream as its kind's hearers take it: the data read as
 * JSON with its kind; data that is not an object of the annex's own (a
 * factory envelope, or text) comes as `data` under the event's name.
 * @param {StreamEvent} e
 * @returns {LiveNews}
 */
export function readNews(e: StreamEvent): LiveNews {
  let data: unknown = e.data;
  try {
    data = JSON.parse(e.data);
  } catch {
    // Text as it came.
  }
  if (data !== null && typeof data === "object" && !Array.isArray(data) && (data as { kind?: unknown }).kind === e.name) {
    return data as LiveNews;
  }
  return { kind: e.name, data };
}

/** Hands one event to its kind's hearers; one that throws does not stop the rest. @param {LiveNews} n */
function tell(n: LiveNews): void {
  for (const fn of [...(heard.get(n.kind) ?? [])]) {
    try {
      fn(n);
    } catch (e) {
      console.error("a part would not take the live " + n.kind, e);
    }
  }
}

/**
 * What the stream does next after an end: stop for good, or ask again after
 * a wait. `rush` counts the streams before this one that spoke and were
 * lost before they had lived the first wait.
 */
export function afterEnd(why: EndWhy, said: boolean, wait: number, rush = 0): { again: boolean; wait: number; note: string | null } {
  if (why === "refused") return { again: false, wait, note: LIVE_REFUSED };
  if (why === "down") return { again: true, wait, note: ROOM_DOWN };
  // The annex closed a stream that spoke: asked again soon, the wait
  // doubling while such ends come in a row; one that closed with nothing
  // said waits as a failure.
  if (why === "lost") return { again: true, wait: said ? Math.min(RETRY.soon * 2 ** rush, RETRY.most) : wait, note: null };
  // Closed by the host (a new load): an end, and nothing is asked again.
  if (why === "closed") return { again: false, wait, note: null };
  // The annex does not serve the version this page was loaded as: asking
  // again would be refused the same, and the room's own note says a newer
  // version is ready (app.ts), so nothing here speaks over it.
  if (why === "reload") return { again: false, wait, note: null };
  // A word this release does not name is read as a refusal, as the host's
  // error codes are (api/plugin-view-error.schema.json): not asked again,
  // and the page says it is not live.
  return { again: false, wait, note: LIVE_REFUSED };
}

/**
 * Opens the room's stream and keeps it: mounted with the parts. The page's
 * standing note says why it is not live while it is not, and goes when
 * the stream opens again.
 * @param {ViewCtx} ctx
 * @returns {() => void} stops the stream for this page
 */
export function mountLive(ctx: ViewCtx): () => void {
  const w = ctx.document.defaultView;
  const source = ctx.source as Partial<LiveSource>;
  if (!w || typeof source.subscribe !== "function") return () => {};
  const subscribe = source.subscribe.bind(source);
  // The shell's toast takes a standing note as its second word (app.ts);
  // the context types it with the text alone (types.ts), so the second
  // word is declared here, not cast.
  const stand: (text: string, action?: null) => void = ctx.toast;
  let wait = RETRY.first;
  let rush = 0;
  let noted = "";
  let stopped = false;
  let timer: ReturnType<typeof setTimeout> | null = null;
  let stop: () => void = () => {};
  const note = (text: string): void => {
    if (text === noted) return;
    noted = text;
    stand(text, null);
  };
  const open = (): void => {
    timer = null;
    if (stopped) return;
    let said = false;
    const born = Date.now();
    stop = subscribe(
      LIVE_PATH,
      (e) => {
        const n = readNews(e);
        if (!said) {
          // The stream is open again: what said it was not goes, and the
          // next failure waits from the first wait again.
          said = true;
          wait = RETRY.first;
          if (noted === ROOM_DOWN) note("");
        }
        if (n.kind === "reach") note(typeof n.error === "string" ? n.error : "");
        else if (n.kind === "hello" && noted !== LIVE_REFUSED) note("");
        else if (n.kind === "needs" && Array.isArray(n.needs)) ctx.store.actions.patch({ needs: n.needs as NeedRow[] });
        tell(n);
      },
      (why) => {
        if (stopped) return;
        const quick = said && why === "lost" && Date.now() - born < RETRY.first;
        const next = afterEnd(why, said, wait, quick ? rush : 0);
        rush = quick ? rush + 1 : 0;
        if (next.note !== null) note(next.note);
        if (!next.again) return;
        // A spoken stream's loss waits its own short wait; any other
        // failure doubles the next.
        if (!(said && why === "lost")) wait = Math.min(next.wait * 2, RETRY.most);
        timer = w.setTimeout(open, next.wait);
      },
    );
  };
  open();
  return (): void => {
    stopped = true;
    if (timer !== null) w.clearTimeout(timer);
    stop();
  };
}
