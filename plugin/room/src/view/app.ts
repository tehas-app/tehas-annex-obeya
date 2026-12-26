// The room's shell: what every view shares and no island owns. It mounts
// the parts (each unit's file, loaded when the room starts, as the 1.x
// pages loaded theirs), reads the person's world once through the source,
// and keeps the chrome beside it: the top bar's wordmark beside the
// repository a ticket's address names, the account button named by login,
// the notes (toast) and the page's own question (the confirm dialog host).
// The chrome draws with Solid 2 from the vendored kit (the html template,
// AGENTS.md), reading the kit's page store (store.ts); the person's name
// comes from the answers, never from a guess written here (hard rule 4).
// The foot is the serving side's own work: industry's shell names the
// release it runs there, and in the oracle the fixture's server does; the
// view reads no release and never writes the foot, which stays unread
// until the serving side names it. The entry page says it is busy until
// the first answers are in, and the oracle reads that as busy.
// Where the room shows is the host's word: its context names the factory,
// the theme and the locale (readContext), read before anything is asked.
// When the annex says it does not serve the version this page was loaded
// as, the room says plainly that a newer version is ready, in its own note
// that stays until the page loads again. The reload is the host's: the
// element draws its own note and press outside the frame.

import type { ConfirmAsk, HostPort, PageStore, StateBody, TicketsBody, ToastAction, ViewCtx } from "./types.js";
import { createEffect, createRoot, createSignal, html, insert } from "./solid.js";
import { NOTE, raise, standNote } from "./note.js";
import { DOWN, repoName } from "./text.js";
import { takeForms } from "./forms.js";
import { createSource, readContext } from "./source.js";
import { useRoom } from "./store.js";

/**
 * The parts of the room, each loaded when the room starts, as the 1.x
 * pages loaded theirs. Each unit's file holds its mount, a Solid root
 * the unit fills; the names are the units', the files are theirs. The
 * loads stay dynamic from the entry: what a part imports (Solid among
 * them) must not be on the path of a Node test that only reads the
 * handshake. U9 needs no stub of its own: the split gives it route.ts
 * and the fix-ups of other files, no mount of its own to lay down.
 */
const PARTS: { name: string; load: () => Promise<(ctx: ViewCtx) => void> }[] = [
  { name: "side", load: () => import("./side.js").then((m) => m.mountSide) },
  { name: "list", load: () => import("./list.js").then((m) => m.mountList) },
  { name: "search", load: () => import("./search.js").then((m) => m.mountSearch) },
  { name: "mega", load: () => import("./mega.js").then((m) => m.mountMega) },
  { name: "board", load: () => import("./board.js").then((m) => m.mountBoard) },
  { name: "drag", load: () => import("./drag.js").then((m) => m.mountDrag) },
  { name: "releases", load: () => import("./releases.js").then((m) => m.mountReleases) },
  { name: "milestones", load: () => import("./milestones.js").then((m) => m.mountMilestones) },
  { name: "ticket", load: () => import("./ticket.js").then((m) => m.mountTicket) },
  { name: "topic", load: () => import("./topic.js").then((m) => m.mountTopic) },
  { name: "log", load: () => import("./log.js").then((m) => m.mountLog) },
  { name: "progress", load: () => import("./progress.js").then((m) => m.mountProgress) },
  { name: "preview", load: () => import("./preview.js").then((m) => m.mountPreview) },
  { name: "acts", load: () => import("./acts.js").then((m) => m.mountActs) },
  { name: "close", load: () => import("./close.js").then((m) => m.mountClose) },
  { name: "chat", load: () => import("./chat.js").then((m) => m.mountChat) },
  { name: "composer", load: () => import("./composer.js").then((m) => m.mountComposer) },
  { name: "commands", load: () => import("./commands.js").then((m) => m.mountCommands) },
  { name: "draft", load: () => import("./draft.js").then((m) => m.mountDraft) },
  { name: "edit", load: () => import("./edit.js").then((m) => m.mountEdit) },
  { name: "blueprint", load: () => import("./blueprint.js").then((m) => m.mountBlueprint) },
  { name: "debug", load: () => import("./debug.js").then((m) => m.mountDebug) },
  { name: "tour", load: () => import("./tour.js").then((m) => m.mountTour) },
  { name: "account", load: () => import("./account.js").then((m) => m.mountAccount) },
];

/**
 * Starts the room in its frame: the source on the port the host handed,
 * the page's store, the shell's chrome, and every part mounted. The first
 * reads are the annex's answers, never a guess: while they are out, the
 * lists show they are loading and the page says so.
 * @param {Window & typeof globalThis} w @param {Document} d @param {HostPort} port
 */
export function boot(w: Window & typeof globalThis, d: Document, port: HostPort): void {
  void start(d, port).catch((e: unknown) => {
    // A page that would not start says so as the window's own error, so
    // the oracle fails the run that saw it rather than draw a half room.
    if (typeof w.ErrorEvent === "function") {
      w.dispatchEvent(new w.ErrorEvent("error", { message: "the room would not start: " + String(e) }));
    }
  });
}

/** What the page says now: the words, the one press beside them, and whether they stay until it. */
interface Said {
  text: string;
  act: ToastAction | null;
  stays: boolean;
}

/**
 * One note at a time (the prototype's toast). A passing one lies over those
 * that stay until they are closed, the last said on top, and those over the
 * standing note, so each shows again once what lay over it is gone. And its
 * hush: once a newer version is ready the room's own note says so, and no
 * passing or standing note is said. What stays is said once by the server,
 * so it is still shown, and shut by the person alone.
 */
export function makeToast(d: Document): { toast: (text: string, how?: ToastAction | "stays" | null) => void; hush: () => void } {
  const t = d.getElementById(NOTE);
  const stand = t ? standNote(t) : null;
  let timer: ReturnType<typeof setTimeout> | null = null;
  let rest = "";
  let kept: string[] = [];
  let hushed = false;
  const [now, setNow] = createSignal<Said>({ text: "", act: null, stays: false });
  const say = (said: Said): void => {
    // The button on screen goes: the keyboard is not left on it.
    stand?.leave();
    setNow(said);
    stand?.show(said.text !== "");
  };
  /** The passing note ends, and what it lay over shows. */
  const under = (): void => {
    if (timer) clearTimeout(timer);
    timer = null;
    const text = kept.at(-1);
    if (text === undefined) say({ text: rest, act: null, stays: false });
    else say({ text, act: { label: "Close", fn: () => close(text) }, stays: true });
  };
  const close = (text: string): void => {
    kept = kept.filter((x) => x !== text);
    under();
  };
  const toast = (text: string, how?: ToastAction | "stays" | null): void => {
    if (hushed && how !== "stays") return;
    if (how === null) {
      rest = text;
      if (!timer && !kept.length) under();
    } else if (how === "stays") {
      // The same words said again are one note.
      kept = [...kept.filter((x) => x !== text), text];
      under();
    } else {
      if (timer) clearTimeout(timer);
      timer = setTimeout(under, how ? 6000 : 3500);
      say({ text, act: how ? { label: how.label, fn: () => (under(), how.fn()) } : null, stays: false });
    }
  };
  if (t) {
    createRoot(() => {
      insert(t, () => {
        const { text, act } = now();
        if (!act) return text;
        // Its click is attached, as in makeConfirm below: one drawn through
        // the html template is not heard.
        const b = d.createElement("button");
        b.type = "button";
        b.className = "obeya-toast-act";
        b.textContent = act.label;
        b.addEventListener("click", act.fn);
        return [text, b];
      });
      createEffect(now, (said: Said) => {
        t.hidden = said.text === "";
        t.classList.toggle("obeya-stays", said.stays);
      });
    });
  }
  const hush = (): void => {
    rest = "";
    if (timer || !kept.length) under();
    hushed = true;
  };
  return { toast, hush };
}

/** The page's own question, drawn in the dialog host the entry carries. */
function makeConfirm(d: Document): (ask: ConfirmAsk) => Promise<boolean> {
  const dlg = d.getElementById("obeya-confirm") as HTMLDialogElement | null;
  return (ask: ConfirmAsk): Promise<boolean> => {
    if (!dlg) return Promise.resolve(false);
    dlg.replaceChildren();
    return new Promise<boolean>((done) => {
      let settled = false;
      const settle = (yes: boolean): void => {
        if (settled) return;
        settled = true;
        dlg.close();
        done(yes);
      };
      const title = html`<h2>${ask.title}</h2>`;
      title.id = "obeya-confirm-title";
      dlg.append(title);
      if (ask.what !== undefined) dlg.append(html`<p class="obeya-confirm-what">${ask.what}</p>`);
      if (ask.why !== undefined) dlg.append(html`<p>${ask.why}</p>`);
      if (ask.note !== undefined) dlg.append(html`<p class="obeya-confirm-note">${ask.note}</p>`);
      // The presses are elements with their clicks attached, as releases.ts
      // draws its askFirst: the vendored Solid on the built page does not
      // delegate an onClick drawn through the html template, so a press
      // made that way is never heard and the question never settles.
      const foot = html`<div class="obeya-confirm-foot"></div>` as HTMLElement;
      const no = html`<button class="obeya-btn" type="button">${ask.no ?? "Cancel"}</button>` as HTMLButtonElement;
      no.addEventListener("click", () => settle(false));
      const yes = html`<button class=${"obeya-btn" + (ask.danger ? " obeya-danger" : " obeya-primary")} type="button">${ask.yes ?? "Yes"}</button>` as HTMLButtonElement;
      yes.addEventListener("click", () => settle(true));
      foot.append(no, yes);
      dlg.append(foot);
      dlg.addEventListener("close", () => settle(false), { once: true });
      dlg.showModal();
    });
  };
}

/** The chrome beside the parts: what the answers say, read as the store says it. */
function drawChrome(d: Document, store: PageStore): void {
  const repo = d.getElementById("obeya-repo");
  if (repo) {
    createRoot(() => {
      insert(repo, () => store.state.repo);
      createEffect(
        () => store.state.repo,
        (name: string) => {
          if (name) repo.setAttribute("title", name);
          else repo.removeAttribute("title");
        },
      );
    });
  }
  const user = d.getElementById("obeya-user");
  if (user) {
    createRoot(() => {
      insert(user, () => {
        const login = store.state.login;
        return login
          ? html`<i>${login.slice(0, 1).toUpperCase()}</i><span class="obeya-login">${login}</span><span class="obeya-caret">▾</span>`
          : null;
      });
      createEffect(
        () => store.state.login,
        (login: string) => {
          user.setAttribute("aria-label", login ? "Signed in as " + login + ". Account menu" : "Account menu");
        },
      );
    });
  }
}

/** What the room says when the host names no factory for it to show. */
export const NO_FACTORY = "This room has no factory to show.";

/** Shows the note that a newer version is ready. The reload is the host's: it draws its own press outside the frame. */
export function readyNote(d: Document): () => void {
  const note = d.getElementById("obeya-reload");
  return (): void => {
    if (note) note.hidden = false;
    raise(note);
  };
}

/** The host's context, then the first answers read: the person, what needs them; then the parts. */
async function start(d: Document, port: HostPort): Promise<void> {
  const context = await readContext(port);
  d.documentElement.lang = context.locale ?? "en";
  if (context.theme !== null) d.documentElement.dataset.theme = context.theme;
  takeForms(d);
  const store = useRoom();
  if (context.part === null) {
    // Fail closed: a room with no factory shows none, and says so.
    store.actions.patch({ phase: "failed", error: NO_FACTORY });
    makeToast(d).toast(NO_FACTORY, null);
    d.body.removeAttribute("aria-busy");
    return;
  }
  const source = createSource(port, context.part);
  const { toast, hush } = makeToast(d);
  const note = readyNote(d);
  source.onReload(() => {
    hush();
    note();
  });
  const ctx: ViewCtx = { document: d, store, source, toast, confirm: makeConfirm(d) };
  drawChrome(d, store);

  const state = await source.get("/state");
  if (state.ok && state.body !== null && typeof state.body === "object") {
    const b = state.body as StateBody;
    store.actions.patch({
      phase: "ready",
      login: b.login ?? "",
      factory: b.factory ?? "",
      needs: b.needs ?? [],
      error: "",
      experimental: b.experimental === true,
      toured: b.toured ?? null,
      canFile: b.canFile === true,
    });
    // The person, as /state named them: the page carries it for the shell.
    if (b.login) d.body.dataset.obeyaLogin = b.login;
  } else {
    // Fail closed: what cannot be read is shown as unreadable, never guessed.
    store.actions.patch({ phase: "failed", error: DOWN });
    ctx.toast(DOWN);
  }
  const tickets = await source.get("/tickets");
  const rows = tickets.ok && tickets.body !== null ? ((tickets.body as TicketsBody).tickets ?? []) : [];
  const named = rows.map((t) => repoName(t.url)).find((x): x is string => !!x);
  store.actions.patch({ repo: named ?? "" });

  // The parts, each on its own, as the 1.x pages loaded theirs. A part
  // that wants the world again on every write reads the store reactively.
  for (const part of PARTS) {
    try {
      (await part.load())(ctx);
    } catch (e) {
      // A part that would not load says so plainly and the room keeps
      // serving the rest; the why is for the console, not the note.
      ctx.toast("A part of the room would not load.");
      console.error(part.name + " would not load", e);
    }
  }
  // The page says it is busy until the answers are in and the parts
  // have drawn: that flag is what the oracle waits on (poll.js), so it
  // lifts last, not between the answers and the mounts.
  d.body.removeAttribute("aria-busy");
}
