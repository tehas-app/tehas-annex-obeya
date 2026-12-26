// The shapes the view's parts share: what the host's relay carries between
// the view and its annex, what the server's answers hold, the store, the
// route, and the context every part mounts with. Types only, no code: the
// seams are typed (std4 R4), and nothing here crosses them untyped.

// The port the host handed this load: the one thing the view speaks on.
export interface HostPort {
  postMessage(message: unknown): void;
  onmessage?: ((event: { data: unknown }) => void) | null;
}

// The frame's listener source, kept structural so the tests can hand the
// view a window of their own. `parent` is the host's window: the view
// takes the handshake port from it and from no other sender.
export interface MessageSource {
  readonly parent?: unknown;
  addEventListener(
    type: "message",
    listener: (event: { data: unknown; ports?: readonly HostPort[]; source?: unknown }) => void,
  ): void;
}

// What the view sends its host to ask its annex, and the host's answer.
// `id` pairs the two; `path` is relative to the annex's API root, under
// the factory's scope ("f/acme/state"), and the host relays it to the
// annex. `body` is any JSON value, absent when nothing is sent. A call
// the host has no response for is ended instead (`end {id, why}`).
export interface RelayRequest {
  type: "request";
  v: 1;
  id: string;
  method: string;
  path: string;
  body?: unknown;
}

export interface RelayResponse {
  type: "response";
  v: 1;
  id: string;
  status: number;
  body: unknown;
}

// Where the host shows the view, as its context says on each ready: the
// factory (`part`, null when the host names none or one outside its
// grammar), the view's id, the theme and the locale, and the version the
// frame was loaded as. Nothing of the person.
export interface HostContext {
  part: string | null;
  view: string | null;
  theme: string | null;
  locale: string | null;
  framed: string | null;
}

// One answer from the annex, read: 2xx is ok, the body parsed as JSON or
// null when it is none.
export interface Answer {
  ok: boolean;
  status: number;
  body: unknown;
}

// What the view asks its annex with, the only way it reaches the world
// (the frame has no network of its own).
export interface Source {
  request(method: string, path: string, body?: string): Promise<Answer>;
  get(path: string): Promise<Answer>;
}

// One thing that needs the person, as /state last said it.
export interface NeedRow {
  kind: string;
  n?: number;
  cid?: string;
  text: string;
  at?: number;
}

// What /state says: the person, their chats' news, what needs them. The
// fields the room's first view reads; the rest of the state comes with the
// parts that read them.
export interface StateBody {
  login: string;
  factory: string;
  attachments?: boolean;
  canFile?: boolean;
  experimental?: boolean;
  readable?: boolean;
  needs?: NeedRow[];
  toured?: boolean;
}

// One ticket, as /tickets last said it. The room reads the whole row;
// the first view needs the address, which names the repository.
export interface Ticket {
  n: number;
  title: string;
  url?: string;
  stage?: string;
}

export interface TicketsBody {
  tickets?: Ticket[];
  left_out?: unknown[];
  places_unread?: boolean;
}

// The person's own state, what the store holds: the answers as the server
// last gave them, and what is open. The first view's part; each later part
// keeps its own fields beside these.
export interface RoomState {
  phase: "loading" | "ready" | "failed";
  login: string;
  factory: string;
  needs: NeedRow[];
  repo: string;
  error: string;
  // What /state says of the person beyond who they are: whether the debug
  // output is on, whether the tour was offered (null until read), and
  // whether they may file.
  experimental: boolean;
  toured: boolean | null;
  canFile: boolean;
}

// The room's kit page store (store.ts): the reactive state its islands
// read, and the actions that are the only way to write it.
export interface PageActions {
  patch(p: Partial<RoomState>): void;
}

export interface PageStore {
  readonly state: RoomState;
  readonly actions: PageActions;
}

// A route: the chat on screen (null for a new one, {cid} or {n}), the view
// over it, the list, the search's words and one line of the chat.
export interface ChatRef {
  cid?: string;
  n?: number;
  rid?: string;
}

export interface ListRoute {
  kind: string;
  stage?: string | null;
  release?: string;
  in?: string;
  sort?: string;
  dir?: string;
  filter?: string;
}

export interface Route {
  chat: ChatRef | null;
  view: string | null;
  plan: boolean;
  list: ListRoute | null;
  q: string;
  m: number | null;
}

// A confirm the view asks the page to draw in its own dialog host.
export interface ConfirmAsk {
  title: string;
  what?: string;
  note?: string;
  why?: string;
  yes?: string;
  no?: string;
  danger?: boolean;
}

/** A note's one action. */
export interface ToastAction {
  label: string;
  fn: () => void;
}

// What every part mounts with: the document to draw in, the person's
// state, the way to the annex, and the page's own notes and questions.
export interface ViewCtx {
  document: Document;
  store: PageStore;
  source: Source;
  /**
   * Says `text` for a moment, with an action a little longer; "stays" until
   * the person closes it; null for as long as it holds, "" taking it away.
   */
  toast(text: string, how?: ToastAction | "stays" | null): void;
  confirm(ask: ConfirmAsk): Promise<boolean>;
}
