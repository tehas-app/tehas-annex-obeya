// The types the pages name, for tsc only. Never served (build.rs serves no
// .d.ts), so the bytes a type takes reach no browser; a module names them
// with `@import { ... } from "./obeya-types"`.

import type { approveOf, model, pressOf } from "./obeya-board.model.js";
import type { presses, progress } from "./obeya-chat.model.js";
import type { KEPT, usePage } from "./obeya-page.state.js";
import type { ask } from "./obeya-routes.js";
import type { LIVE, windows } from "./obeya-events.js";
import type { Feed } from "./kit/feed.js";
import type { Props } from "./kit/island.js";
import type { model as commands } from "./obeya-commands.model.js";
import type { model as dock } from "./obeya-dock.model.js";
import type { model as search, mark } from "./obeya-search.model.js";
import type { ticketPresses } from "./obeya-text.js";

// A chat as the page lists it (obeya-store.js names it Chat for the models).
export type Chat = {
  cid: string; helper: string; title: string | null; kind: string; ticket: number | null;
  draft: string; filed: number | null; joined?: boolean; pinned: boolean; unread: string | null; busy: boolean;
  waiting: boolean; at: number; version: number;
};

// The releases, as the server passes them on once it has read them
// (src/answers.rs, `Releases` and `plain_presses`). The release presses are
// null when they do not read; each kind is left as it came, for the board's
// model to read again (soundOffer), as a press is never taken as on.
// Industry's fields are read in obeya-answers.js alone (releasesOf).
export type Pin = { issue?: number | null; epic?: number | null };
export type WorkAnswer = {
  pin: Pin; title: string; fixed: boolean; frozen: boolean; urgent: boolean; pinned: boolean;
  tickets: { issue: number; title: string; stage: string; urgent: boolean; chosen: boolean; unread?: boolean }[];
};
export type SlotAnswer = {
  slot: string; number: number | null; title: string | null; version: string | null;
  open: number; cap: number | null; units: WorkAnswer[];
};
export type Offers = { minor: unknown; patch: unknown } | null;
// A ticket industry left out as it could not read it (src/answers.rs,
// `LeftOut`), in the answer's top-level `left_out`: absent when none was,
// in issue order, each `why` in Obeya's plain words. The server refuses
// an answer whose list does not read (OB-66). A row's own `unread` is
// another thing: that row's read failed (Ticket, WorkAnswer).
export type LeftOut = { issue: number; why: string };
// The line for them on the board and in every list of tickets
// (obeya-store.js, leftOutOf, which owns its words), never left
// out silently: the words before the numbers, then each number in the order
// sent, linked to its ticket, with industry's why as its title, drawn as
// text. Null for none.
export type LeftOutLine = { says: string; links: { n: number; href: string; why: string }[] } | null;
export type ReleasesAnswer = { slots: SlotAnswer[]; basis: string; release: Offers; left_out?: LeftOut[] };

// The releases as the page reads them (obeya-answers.js, releasesOf): each
// release's place with its work, a ticket on its own or an epic, in the
// factory's order; `asOf` is the board they were read from, which a move
// or an apply names. A unit's pin goes back as it came; `key` names it
// ("e<n>" for an epic, "t<n>" for a ticket), and `epic` is its epic's
// number, else null.
export type Work = { pin: Pin; key: string; epic: number | null };
export type Unit = Omit<WorkAnswer, "pin"> & Work;
export type Slot = Omit<SlotAnswer, "units"> & { work: Unit[] };
export type Releases = { places: Slot[]; asOf: string; release: Offers; leftOut?: LeftOut[] };

// An Auto release plan (src/answers.rs, `Planned`): the board it makes and
// how much moves, as industry answers it and as the page reads it
// (obeya-answers.js, plannedOf).
export type PlanUnit = { pin: Pin; tickets: { issue: number; stage: string; urgent: boolean }[] };
export type PlannedAnswer = {
  plan: { board: Record<string, PlanUnit[]>; moves: unknown[]; basis: string };
  moved: number; urgent: number;
};
export type Planned = { board: Record<string, (Omit<PlanUnit, "pin"> & Work)[]>; asOf: string; moved: number; urgent: number };

// The board's model. A unit as the board or a plan gives it: a plan's has
// no title or marks.
export type Source = Work & {
  title?: string; frozen?: boolean; pinned?: boolean;
  tickets: { issue: number; title?: string; stage: string; urgent: boolean; unread?: boolean }[];
};
// A ticket's card. One not finished has its place in the factory's order.
export type Card = {
  n: number; title: string; stage: string; words: string; urgent: boolean; frozen: boolean;
  from: string | null; rank?: number;
};
// Closed, waiting for the releases or unable to read them, or shown.
export type Board = ReturnType<typeof model>;
export type Press = ReturnType<typeof pressOf>;
// A prepared release as the Approve dialog shows it.
export type Approve = ReturnType<typeof approveOf>;
// The board shown. Its presses are on the heads of current and next only.
export type Shown = Omit<Extract<Board, { cols: unknown[] }>, "presses"> & { presses: Partial<Record<string, Press>> };
export type Col = Shown["cols"][number];
// A ticket on its own or an epic, as the board draws it.
//
// Where a unit let go lands (obeya-board.model.js, landing): its place in
// the column it was dropped on, or null when that is where it already was.
// `before` is the unit it was let go above, or the column's length for its
// end. Whether the column `slot` refuses the unit of pin key `key`
// (refuses): an epic never goes into the current release, which takes
// patches only, unless it is there already and moves within it (D8). What
// letting go of a lifted unit asks for (dropOf), read from the board as it
// is at the drop: the move, or null when the unit is let go where it is, is
// gone, a plan is shown, or the column refuses it. Frozen work moves too
// (D5). The unit is found by its pin's key; `aim` is the column it was let
// go on and the unit it went before.
//
// Hold to drag (obeya-board.render.js, holdToDrag), by pointer, the same
// for a mouse, a pen and a touch: a press held for a second wiggles the
// ticket or the epic and then lifts it, and only then does it follow the
// pointer. A press let go or moved more than SLOP before that is a press or
// a scroll, never a move. Letting go drops it where the board shows;
// Escape, a cancelled or lost pointer, a mouse let go outside the window or
// a new drawing of the board puts it back. HTML5 drag and drop is not used:
// a browser starts its own drag after a few pixels, before the hold is done.
export type BoardUnit = Col["work"][number];

// A release kind as industry offers it, once it reads whole (soundOffer),
// and its release roll (soundRoll, D13).
export type Can = { can: boolean; why: string | null };
export type Roll = {
  mode: "off" | "prepare"; state: "off" | "waiting" | "due" | "prepared";
  at: string | null; why: string | null; auto: boolean;
};
type OfferBase = {
  prepare: Can; release: Can; version: string | null; notes: string | null;
  changes: { issue: number; title: string; kind: string }[];
  uat: { state: string; url?: unknown } | null; roll?: unknown;
};
type Pull = { number: number; url: string };
export type Offer = (OfferBase & { state: "none"; pull: Pull | null }) | (OfferBase & { state: "prepared"; pull: Pull });

// A chat's line as the server keeps it (src/store.rs, the stored line): the
// files sent with it, the helper's choices or press, a status change, and
// the wizard's draft.
export type Choices = {
  offer: boolean; chosen: string | null;
  items: { id: string; label: string; enabled: boolean; why: string | null }[];
};
export type Draft = {
  kind: string; title: string; body: string; epic: number | null; split: boolean; filed: unknown;
  subs: { title: string; on: boolean; body: string }[]; shaped?: { labels?: unknown } | null;
};
export type Status = { from: string | null; to: string | null; fromName?: string; toName?: string; says?: string | null; try?: Tried };
export type Line = {
  seq: number; at: number; who: string; text: string; files?: { name: string; size: number; kind: string }[];
  choices?: Choices | null; press?: { label: string; n: number } | null; adds?: { n: number; point: string };
  edit?: { n: number; titleWas: string; title: string; was: string; body: string; base: string; state: string };
  draft?: Draft | null; shaped?: string[]; status?: Status | null; queued?: string | null; after?: number; failed?: boolean;
};

// The chat's model (obeya-chat.model.js), as its island draws it. A change
// card (obeya-edit.render.js) shows an edit.
export type EditCard = { n: number; titleWas: string; title: string; was: string; body: string; state: string; shaped?: string | null };
// The person's own zone, day and hour, which the page hands every model
// (obeya-parts.render.js, useModel), so the models read no clock or locale:
// the zone's offset in minutes at an instant, as getTimezoneOffset gives it,
// an instant's date in words, the hour on the page's clock, a stamp
// industry wrote (RFC 3339, which it always ends with Z) in milliseconds,
// or null when it is missing, names no zone, is in another form, or names a
// date or time that does not exist, so a stamp is never read in the
// browser's own zone or rolled over (hard rule 4), and the order of two
// words in the person's locale, as an Intl.Collator's compare gives it.
export type Local = { zone: (t: number) => number; date: (t: number) => string; hour: number; stamp: (at: string | null) => number | null; compare: (a: string, b: string) => number };
// An island's model, as useModel hands it what it reads.
export type Model<M> = (s: State, props: Props, now: number, z: Local) => M;
// The greeting of a new chat. release asks how the next release is going,
// by its minor, only once the releases are read and it has a title (OB-123):
// never while they load, cannot be read, or none is planned (hard rule 4).
export type Hello = { greet: string; login: string; says: string; release: string | null };
export type Topic = {
  kind: string; n: number | null; epic: boolean; title: string; cid: string; helper: string; pinned: boolean;
  open: boolean; opens: string; when: string; own: boolean; busyPin: boolean; prio: number | null; logShow: boolean;
};
export type Progress = NonNullable<ReturnType<typeof progress>>;
export type DraftCard = {
  bug: boolean; title: string; html: string; epic: number | null; split: boolean;
  subs: { title: string; on: boolean; html: string }[]; shaped: string | null;
  file: string; login: string; busy: boolean; keeping: boolean; can: boolean; down: boolean;
};
export type LineView = {
  seq: number; who: string; key: number | string; day?: string; try?: { url: string; host: string } | null;
  html: string; text: string; files?: { name: string; size: number; kind: string }[]; queued?: string;
  adds?: { n: number; point: string; shaped: string | null };
  edit?: EditCard;
  status?: { cls: string; from: string | null; to: string | null; says: string | null }; failed?: boolean;
  choices?: { offer: boolean; chosen: string | null; items: { id: string; label: string; enabled: boolean; why: string | null; busy: boolean }[] };
  press?: { label: string; busy: boolean; off: boolean }; draft?: DraftCard;
};
export type ChatModel = {
  mode: "missing" | "loading" | "hello" | "chat"; busy: boolean; found: number | null; cid: string; helper: string;
  hello?: Hello; topic?: Topic; progress: Progress | null; progressOf: number | null; lines: LineView[];
  // The plain words the chat says when its kept draft does not read
  // (OB-73). The text of the draft is never among them.
  draftUnread?: string | null;
};
// The presses of what the chat is about, drawn under the box
// (obeya-chat.model.js, presses): a ticket's, or an epic's (`epic: true`).
// For a filed ticket: industry's, its place on Milestones and its release,
// from industry's view of it (`s.view`) once that is read. For an epic: its
// own, from the releases. None for a draft or a factory that cannot be
// read. The frozen band is never among the presses (D5): it is a note over
// the stream in a ticket's chat, and over the presses in the ticket view.
type Pressed = NonNullable<ReturnType<typeof presses>>;
// An epic's own presses (epicPresses), as its head on Milestones has them:
// its release, the front of that release, and Prioritize; and Ask for a
// blueprint, for each of its tickets not started (D9). An epic being worked
// on moves where it is. Its release is never current, which takes patches
// only, unless it is there already (D8). None for an epic in no release.
export type EpicRow = Extract<Pressed, { epic: true }>;
export type TicketRow = Omit<Exclude<Pressed, { epic: true }>, "actions"> & { actions: Act[]; epic?: undefined };
export type Row = EpicRow | TicketRow;
// One of industry's presses in that row, or an epic's Close.
export type Act = {
  kind: string; label: string; primary?: boolean; enabled: boolean; busy: boolean; why: string | null; reasons: string[] | null;
};
// A line of the chat, or the mark of a day before the first line of one.
export type Item = { k: string; day: string; v?: undefined } | { k: string; v: LineView; day?: undefined };

// A ticket as /tickets lists it, and a press on it as offered.
export type Ticket = {
  n: number; title: string; url: string; author: string; stage: string; kind: string; says: string; urgent: boolean;
  frozen: boolean; pinned: boolean; epic: number | null; isEpic: boolean; parts: number[];
  release: string | null; hold: unknown; asked: boolean; tryIt?: { url: string; host: string } | null; labels?: string[];
  // Industry's reserved row flags (OB-66): its read failed, so it shows
  // unreadable; its pull requests read in part.
  unread?: boolean; changesUnread?: boolean;
};
export type Offered = { kind: string } & Record<string, unknown>;

// What a ticket's view says of the planner's presses, to count them.
export type Acts = { acts: string[] };

// The open view changed under the person (obeya-acts.render.js, told): a
// quiet note says what and who. From the ticket's row ("row"), its view
// ("view"), or the board, each with its own before and after. A row's
// last two: whether the releases were unreadable before the news and after
// it (obeya-page.js, rowNews; OB-115).
export type Told = (P: Page, n: number, ...a: [Ticket | null, Ticket | null, "row", boolean, boolean] | [Acts | null, Acts | null, "view"] | [null, null, "releases"]) => void;
// The tickets news in its order (obeya-page.js, rowNews): the open ticket's
// row and whether the releases could be read, then the news lands, then
// both again, told to the note when a ticket is open.
export type RowNews = (n: number | null | undefined, lands: () => unknown, tell: (n: number, ...a: [Ticket | null, Ticket | null, "row", boolean, boolean]) => unknown) => Promise<void>;

// The new chat's answer, a press as it is marked, and a choice in a line.
export type NewChat = import("./obeya-routes.js").Answer<{ chat: Chat }>;
export type Marked = { kind: string; choice?: unknown };
export type LineChoice = { seq: number; choice: string };

// The page's context (obeya-page.js, `P`): what the parts loaded later
// (the presses, the tour, the dialogs) read and ask through.
type Mode = "push" | "replace";
export type Page = {
  w: Window & typeof globalThis; d: Document; body: HTMLElement; f: string; landing: string;
  S: () => Person; set: (p: Partial<Person>) => void; setCur: (p: Partial<Open>) => void;
  page: ReturnType<typeof usePage>; ask: typeof ask; kept: typeof KEPT;
  toast: (text: string, act?: Note) => void; write: (mode: Mode) => void;
  modal: (dlg: HTMLDialogElement) => void;
  ticketNow: (n: number | null | undefined) => Ticket | null;
  releasesNow: () => Releases | null;
  planning: ReturnType<typeof ask.plan> | null; peers: ReturnType<typeof windows>;
  here: Map<string, number>; there: Map<string, number>;
  endLive: () => void; boot: () => Promise<void>; signedOut: (text: string) => void;
  loadState: () => unknown; loadTickets: () => unknown; loadReleases: () => unknown; loadView: (n: number) => void;
  upsertChat: (c: Chat) => void;
  openChat: (cid: string, seq?: number | null, mode?: Mode) => Promise<void>;
  openTicket: (n: number, seq?: number | null, mode?: Mode) => Promise<void>;
  openSheet: (kind: string, plan?: true | null) => void; closeSheet: () => void;
  openList: (l: import("./obeya-route.js").ListRoute, q?: string, mode?: Mode) => void; closeList: () => void;
  newChat: (mode?: Mode) => void; reloadChat: () => Promise<void>; gone: (cid: string) => void;
  query: (q: string, now?: boolean) => void; clearSearch: () => void;
};

// What the models take (obeya-store.js): the chat in view, the person's
// state with the factory's tickets and releases put in, and the person's
// part alone.
export type Open = {
  cid: string | null; n: number | null; chat: Chat | null; lines: Line[]; missing: boolean;
  loading: boolean; found: number | null; ref?: import("./obeya-route.js").ChatRef;
};
// What the models take (obeya-store.js names it State): the person's state
// is a page store (obeya-page.state.js), the factory's tickets and releases
// are feeds (obeya-data.render.js), and the islands put them together
// (obeya-parts.render.js, input). From /tickets and /releases (obeya-answers.js,
// factory): `tickets` null, and `readable` false, until a list is read;
// `releases` once their slots are, else `releasesError`, the sentence for
// why not; and `noReleases`, industry's sentence when the factory plans
// none (its 404 with `planned: false`; any other 404 is unreadable). A
// ticket's `view` is null with `down` when it cannot be read now. A 401 of
// a feed asks for a sign-in all the same (the feed's meta).
export type State = {
  login: string; factory: string; base: string; version: string; attachments: boolean; canFile: boolean; experimental?: boolean;
  phase: string; error: string; skew: number;
  chats: Chat[]; pins: string[]; anchors: { tasks: boolean; milestones: boolean }; toured: boolean;
  recent: { n: number; at: number }[]; needs: Need[]; commands: Command[];
  tickets: Ticket[] | null; leftOut?: LeftOut[]; placesUnread?: boolean; readable: boolean; releases: Releases | null; releasesError?: string; noReleases?: string; view?: TicketView | null; down?: boolean;
  cur: Open; mega: string | null; tab: string;
  sheet: { kind: string; plan?: Planned | null; want?: boolean; save?: string } | null;
  list: import("./obeya-route.js").ListRoute | null; listQ: string; listHits: Hits | null;
  q: string; hits: Hits | null; searching: boolean; folded: boolean;
  busy: Record<string, boolean>; uploads: Upload[]; prefill?: { text: string; k: number } | null;
  logHidden: boolean;
};
export type Person = Omit<State, "busy" | "tickets" | "readable" | "releases" | "releasesError" | "noReleases" | "view" | "down">;

// What the feeds of /tickets and /releases hold (obeya-data.render.js, typed
// once where each feed is made), as obeya-answers.js reads the statuses: a
// body that cannot be read now is `down` with the server's sentence, and
// the releases of a factory that plans none are `none`, its sentence, and
// releases not read yet are industry's 2xx `error` alone
// (tests/industry-samples/releases.unread.json).
export type Body = { error?: unknown; planned?: unknown } | null;
// What a status that is not 2xx means (obeya-answers.js, MEANS and
// meaning). Past what MEANS says for an ask of the page API
// (obeya-routes.js): 401 a sign-in, any other 4xx refused, a request that
// could not be made (status 0) unanswered, the rest down.
export type Why = "missing" | "stale" | "refused" | "too-big" | "down" | "unanswered" | "sign-in";
// What a route of the page API answered (obeya-routes.js, call).
export type Reply = { status: number; body: unknown };
// What the live stream's refusal holds (kit/stream.js, error()).
export type Refused = { data?: Body } | null;
type Unreadable = { down: true; error: string; tickets?: undefined; left_out?: undefined; places_unread?: undefined; slots?: undefined; basis?: undefined; none?: undefined };
export type TicketsFed = { tickets?: Ticket[]; generatedAt?: string | null; left_out?: LeftOut[]; places_unread?: boolean; down?: undefined; error?: undefined } | Unreadable;
export type ReleasesFed = (ReleasesAnswer & { down?: undefined; none?: undefined; error?: undefined })
  | { slots?: undefined; basis?: undefined; none: string; down?: undefined; error?: undefined }
  | { error: string; slots?: undefined; basis?: undefined; none?: undefined; down?: undefined } | Unreadable;
// An optimistic store and its writer (obeya-data.render.js, presses and shown).
export type Optimistic<T> = [T, (fn: (d: T) => void) => void];
export type Fed<D> = Omit<Feed, "data" | "put"> & { readonly data: () => D | undefined; readonly put: (value: D) => void };
export type TicketsFeed = Fed<TicketsFed>;
export type ReleasesFeed = Fed<ReleasesFed>;

// What needs the person, a ticket's or a chat's reminder, as
// src/decide/needs.rs sends it; a slash command, a file of the box's tray,
// and what a search found (src/store.rs and the page API's /state and
// /search).
export type TicketNeed = { kind: string; n: number; text: string; cid?: undefined; at?: undefined };
export type ChatNeed = { kind: string; cid: string; text: string; at: number; n?: undefined };
export type Need = TicketNeed | ChatNeed;
export type Command = { name: string; text: string; builtin?: boolean; by?: string | null; cid?: string | null; shared?: boolean };
export type Upload = { key: string; name: string; size: number; id: string | null };
// `who` as the server words it: "@login", the helper's name, or "a note".
export type MessageHit = { cid: string; seq: number; who: string; title: string; at: number; snippet: string; related?: boolean };
export type TicketHit = { n: number; title: string; stage: string; release: string | null; pull?: number | null; related?: boolean };
export type Related = { related: boolean };
// `down`: the search could not be read, never nothing found.
export type Hits = { tickets: TicketHit[]; messages: MessageHit[]; down?: boolean };

// Industry's view of a ticket as the server passes it on (src/answers.rs,
// `View`, with the stage, frozen and the preview the server adds). Each
// part is read as it may come: a part that does not read draws nothing.
// Industry's fields are read in obeya-answers.js alone (viewOf).
export type ProgressPart = {
  kind: string; text?: string; pre?: string; post?: string; value?: unknown; href?: string;
  issues?: number[]; more?: number; count?: number; at?: number; limit?: number; seconds?: number; minutes?: number;
};
export type ViewStage = { key: string; name: string; mark: string; fact?: { text: string } | null };
export type Detail = { at?: number | null; tone: string; rows?: ProgressPart[][]; ticks?: { at: number; total: number } | null };
export type ViewProgress = { stages?: ViewStage[]; detail?: Detail | null };
export type AnswerWord = { label: string; choice: string };
export type ViewAction = { kind: string; text?: string; enabled?: boolean; why?: string | null; reasons?: unknown };
export type Entry = { at: number; kind: string; who?: string; text?: string; reason?: unknown; of?: unknown };
export type Sent = { kind: string; stale?: boolean; choice?: unknown };
// `changes_unread`: industry could not read the ticket's pull requests, so
// it sends none (crates/core/src/answers.rs, `View`).
type ViewBase = {
  issue: number; title?: string; url?: string; stage?: string; frozen?: boolean; text?: string;
  state?: { kind: string; says: string } | null; actions?: ViewAction[]; tryIt?: Tried; changes_unread?: boolean;
};
export type ViewAnswer = Omit<ViewBase, "issue"> & {
  issue?: number; logbook?: Entry[];
  question?: { answers?: unknown[]; why?: string | null } | null;
  pending?: { kind?: unknown; stale?: boolean; choice?: unknown } | null;
  progress?: ViewProgress | null;
  millwright?: { ask?: { question: string; options?: string[]; answers?: boolean } | null; acts?: { what: string }[] } | null;
};
// The view as the page reads it (obeya-answers.js, viewOf): its logbook;
// the millwright's open ask, with options only where a comment would
// answer it, and what it did; the press the factory has not acted on; its
// progress's stages and detail; and the answers it asks for (null when it
// asks for none), with why they are off.
export type TicketView = ViewBase & {
  log: Entry[]; ask: { question: string; options: string[] } | null; acts: string[]; sent: Sent | null;
  stages: ViewStage[] | null; detail: Detail | null; answers: unknown[] | null; answersWhy: string | null;
};

// What the renders draw, as their models give it (each *.model.js): a
// closed view is `Shut`.
export type Shut = { open: false };
export type Dock = ReturnType<typeof dock>;
export type Search = ReturnType<typeof search>;
export type Group = Search["groups"][number];
export type Hit = Group["hits"][number];
export type Commands = ReturnType<typeof commands>;
export type ListCol = { key: string; label: string; cls?: string; dir?: string };
export type Cell = string | number | { tag: string; cls: string } | { mark: ReturnType<typeof mark> };
export type Opens = { n: number; cid?: undefined; seq?: undefined } | { cid: string; seq?: number; n?: undefined };
export type ListRow = { cells: Record<string, Cell>; sort: Record<string, string | number>; text: string; current?: boolean; open: Opens };
// What a list shows before it is filtered and sorted (obeya-list.model.js,
// spec); `down` is the line in place of the rows. Times sort by age:
// ascending is newest first.
export type ListSpec = { title: string; sub: string; ready: boolean; down?: string; cols: ListCol[]; rows: ListRow[] };
export type Extra = (t: Ticket) => Pick<ListRow, "cells" | "sort">;
// The list drawn (obeya-list.render.js). Closed, it keeps what it last
// showed, as the dialog closes over it.
export type ListModel = (Shut & { title?: undefined; sub?: undefined; filter?: undefined }) | ListShown;
export type ListShown = {
  open: true; down: string; leftOut: LeftOutLine; places: string; ready: boolean; title: string; sub: string; filter: string; sort: string; dir: string;
  cols: ListCol[]; rows: { cells: Cell[]; current: boolean; open: Opens }[];
};
type MegaHead = { anchors: State["anchors"]; down: boolean };
type MegaRow = { n: number; title: string };
export type PinCard = {
  cid: string; kind: string; cls: string; n: number | null | undefined; epic: boolean; chip: string; title: string; name: string;
  state: string; when: string; unread: boolean; current: boolean;
};
export type Mega = (MegaHead & { which: string | null; ready: false })
  | (MegaHead & { which: "tasks"; ready: true; open: number; toward: string; cols: { k: string; name: string; about: string; n: number; rows: (MegaRow & { w: string })[] }[] })
  | (MegaHead & { which: "milestones"; ready: true; lead: string; none?: string;
    cols: { slot: string; title: string; segs: (string | number)[][]; done: number; total: number; rows: (MegaRow & { stage: string; words: string })[] }[] })
  | (MegaHead & { which: "pins"; ready: true; cards: PinCard[] });

// The toast element obeya-page.js defines. A note's one press, or null for
// a standing note, as the live stream's reason while industry is out of
// reach; an empty one takes it away. A passing note shows over it, and
// when it ends (`end`, its time or its press) the standing note shows again.
export type Note = { label: string; fn: () => void } | null;
export type Toast = HTMLElement & { say: (text: string, act?: Note) => void };

// A piece of a ticket's session, its debug output and the issue filed from
// it, as the page API's /session, /debug and /report answer.
export type SessionPiece = { run?: string; text?: string; next?: unknown; live?: boolean };
export type DebugOut = {
  text: string; flow: string; markdown?: string; jsonl?: string; title?: string;
  report?: { can?: boolean; repo?: string; private?: boolean } | null;
};
export type Filed = { number?: number; url: string; repo?: string };

// A step of the tour (obeya-tour.js): its title and words; `at`, the places
// it points at, the first one on the page and drawn (none: the card sits in
// the middle); `show`, what to open first. A part with `side` opens the side
// on a narrow screen.
export type TourStep = { title: string; text: string; at?: string[]; show?: { mega?: string; board?: boolean; menu?: boolean } };
export type TourPart = { key: string; name: string; side?: boolean; steps: TourStep[] };

// The ticket view's model (obeya-ticket.model.js): closed, waiting for the
// view, a draft not filed yet, or the ticket shown.
type Presses = ReturnType<typeof ticketPresses>;
export type Stage = { key: string; name: string; mark: string; small: string };
export type TicketLoading = { open: true; loading: true; draft?: undefined; title: string } & ({ n?: undefined; epic?: undefined; down?: undefined } | { n: number; epic: boolean; down: boolean });
export type TicketDraft = {
  open: true; draft: true; loading?: undefined; n?: undefined; epic?: undefined; seq: number; title: string; kind: string[]; login: string;
  html: string; subs: { title: string; on: boolean }[] | null; file: string | null; shaped: string | null; busy: boolean; can: boolean;
};
export type TicketShown = {
  open: true; loading: false; draft?: undefined; n: number; epic: boolean; title: string; down: boolean;
  url: string; pill: string; says: string; author: string; html: string; stages: Stage[] | null;
  detail: { tone: string; rows: ProgressPart[][]; ticks: { at: number; total: number } | null } | null;
  frozen: string | null; actions: Presses["actions"] | null; question: Presses["question"]; stale: string | null; pulls: string | null;
  ask: { question: string; options: string[] } | null; acts: string[]; pr: string | null | undefined;
  tryIt: { url: string; host: string } | null; release: string | null; inRelease: boolean; debug: boolean;
  ships: { epic: number; in: string } | null; releases: { slot: string; label: string }[]; moving: boolean;
  parts: { n: number; title: string; stage: string; words: string }[]; comments: { who: string; at: string; html: string; bot: boolean }[];
};
export type TicketAct = Presses["actions"][number];
export type TicketModel = Shut | TicketLoading | TicketDraft | TicketShown;

// What the islands say, by event ("<islands>:<verb>"), as the page hears
// it: the first view's (obeya-page.js) and the islands' loaded later
// (obeya-acts.render.js, events). A verb that says nothing has `Nil`.
type Nil = Record<never, never>;
type N = { n: number };
type Cid = { cid: string };
type Text = { text: string };
type Pinned = { cid: string; on: boolean };
type Said = N & Text;
type Acted = N & { action: Offered };
export type Heard<M> = { [K in keyof M]: (x: M[K]) => unknown };
export type FirstSays = {
  "topbar:menu": { which: string | null; key?: boolean };
  "side:open-ticket": N; "side:open-chat": Cid; "side:list": import("./obeya-route.js").ListRoute;
  "side chat:pin": Pinned; "side chat:remove": Cid; "side chat:new-chat": Nil; "side:tab": { tab: string };
  "chat:start": Text; "composer:send": Text; "composer:wait": Nil; "composer:too-big": { name: string };
  "composer:detach": { key: string }; "composer:attach": { key: string; name: string; size: number; data: string };
  "chat:choose": LineChoice; "chat:press": { seq: number }; "chat:draft": { seq: number; split: boolean; subs: boolean[] };
  "chat:file": Nil; "chat:keep": Nil; "chat:change": Nil; "chat:view-ticket": Nil;
  "chat:copied": { ok: boolean; ref: string }; "chat:answer": Said;
  "chat ticket:prioritize": N & { epic?: boolean }; "chat ticket:session": N; "chat ticket:debug": N;
  "chat:act": Acted; "chat:plan-epic": N; "chat ticket:move": N & { epic?: boolean; to: string; at: number };
  "chat:log-show": Nil; "log:hide": Nil;
};
export type LaterSays = {
  "dock:menu": { which: string | null }; "mega:close": Nil; "mega board ticket:open-ticket": N; "search:open-ticket": N;
  "mega:open-chat": Cid; "mega dock:list": import("./obeya-route.js").ListRoute; "mega:board": Nil; "mega:pin": Pinned;
  "ticket:file": Nil; "ticket:change": Nil; "ticket board commands:close": Nil; "ticket:answer": Said;
  "ticket:act": Acted;
  "board:propose": Nil; "board:cancel": Nil; "board:apply": Nil; "board:move": { pin: Pin; to: string; at: number };
  "board:prepare": { kind: string; name: string; version: string }; "board:approve": Approve;
  "list:close": Nil; "list:sort": { sort: string; dir: string }; "list:filter": { filter: string }; "list:open": Opens;
  "search:fold": Nil; "search:open-at": { cid: string; seq: number }; "search:list": { in: string };
  "dock mega:anchor": { which: string; on: boolean }; "commands:save": { name: string; text: string; shared?: boolean };
  "commands:share": { name: string; shared: boolean }; "commands:delete": { name: string };
  "account:commands": Nil; "account:tour": Nil; "account:clear": Nil; "account:signout": Nil;
};
export type FirstHeard = Heard<FirstSays>;
export type Later = typeof import("./obeya-acts.render.js");
// What the islands loaded later say, by event, as the page hears the first
// view's: "<islands>:<verb>" (obeya-acts.render.js, events).
export type LaterHeard = Heard<LaterSays>;

// The live stream's events as the server writes them (src/live.rs, News),
// by kind, and /state's body (obeya-page.state.js, took). A factory's event
// is written as its envelope, with no kind, and reaches every listener of
// the stream too (obeya-data.render.js, live); only factory() raises it.
type L = typeof LIVE;
export type Live =
  | { kind: L["opened"]; at?: unknown } | { kind: L["chatChanged"]; chat: Chat } | { kind: L["lineAdded"]; cid: string; line: Line }
  | { kind: L["chatRemoved"]; cid: string } | { kind: L["needsChanged"]; needs?: Need[] | null }
  | { kind: L["turnEnded"]; cid: string; decision?: boolean } | { kind: L["ticketsChanged"]; tickets?: Ticket[] | null; generatedAt?: string | null; left_out?: LeftOut[]; places_unread?: boolean }
  | { kind: L["releasesChanged"] } | { kind: L["ticketChanged"]; n: number } | { kind: L["sessionEnded"]; error?: string }
  | { kind: L["reach"]; error: string }
  | (import("./kit/events.js").Envelope & { kind?: undefined });
export type LiveEvent = { data: Live };
export type StateBody = Partial<Pick<Person, "login" | "canFile" | "attachments" | "experimental" | "chats" | "pins" | "anchors" | "toured" | "recent" | "needs" | "commands">>;
// The chat a route of the page API opened, with its lines.
export type Opened = { chat: Chat; lines?: Line[] };
// A ticket's view as its feed holds it (obeya-answers.js, viewOf).
export type ViewFed = (ViewAnswer & { down?: undefined }) | Unreadable;
// Where to try a change, as the server gives it, each part checked by
// obeya-text.js's tryIt before it is a link.
export type Tried = { url?: unknown; host?: unknown } | null | undefined;
export type TryAt = { url: string; host: string };
// The node that had focus as an island mounts (obeya-kit.js, keepFocus): a
// field keeps its caret.
export type Focused = (HTMLElement & Partial<Pick<HTMLInputElement, "selectionStart" | "selectionEnd" | "setSelectionRange">>) | null;
export type KeptCtx = import("./kit/island.js").Ctx & { had?: Focused };
export type Kept = { mount: (host: HTMLElement, ctx: KeptCtx) => import("./kit/island.js").Handle };

// The logbook's model (obeya-log.model.js): closed, waiting for the view,
// or the issue shown with its comments; a closing names who and as what.
export type LogComment = { closed: true; who: string; bot: boolean; at: string; as: string | null; dup: { n: number; href: string } | null; html?: undefined }
  | { closed?: undefined; who: string; bot: boolean; at: string; html: string; as?: undefined; dup?: undefined };
export type LogHead = { open: true; n: number; url: string; loading: boolean; down: boolean };
export type LogShown = LogHead & { loading: false; pill: string; says: string; by: string; at: string; labels: string[]; preview: TryAt | null; html: string; comments: LogComment[] };
export type LogOpen = (LogHead & { loading: true }) | LogShown;
export type LogModel = Shut | LogOpen;
export type LogTop = { n: number; url: string };
export type LogMeta = { down: true; pill?: undefined } | Pick<LogShown, "pill" | "says" | "by" | "at" | "labels"> & { down?: undefined } | null;
/** A word's test, made by obeya-text.js, which alone compares the stage, slot and press words. */
export type Is = (w: string) => (s?: string | null) => boolean;
export type IsKind = (k: string) => (a: { kind: string }) => boolean;
/**
 * A press on a ticket, in Obeya's terms (obeya-routes.js writes its body).
 * `offered` is a press the ticket's view or the helper offered: it goes
 * whole, with any other keys, as the server sends it on (owner's call 2,
 * docs/architecture.md "Found on the way").
 */
export type TicketPress = { kind: "hold"; reason: string } | { kind: "reply"; text: string } | { kind: "answer"; choice: string }
  | { kind: "close"; reason: string; of: number | null; note: string | null } | { kind: "plan" }
  | { kind: "offered"; act: Offered };
/** A chat as obeya-text.js names it. */
export type ChatLike = { cid: string; helper: string; title: string | null; kind: string; ticket: number | null; draft: string; filed: number | null; joined?: boolean };
