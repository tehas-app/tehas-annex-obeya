// A ticket's debug output (D17) (U8): the "Debug output" press, the dialog
// with the output as read-only text, Copy, the two downloads, and filing
// it as an issue for someone who may (the prototype's openDebug). The
// annex builds the output, masked, from industry's flow of the ticket and
// the person's own chats about it (GET /t/<n>/debug, one form an
// answer); the page only shows it, and never as markup. With the setting off the route is not there
// and the press is not drawn. The ticket's action rows are U5's: they
// append the press last, where the setting is on, asking for it by the
// document event PRESS_ASK (or by debugPress), and draw again on
// PRESS_READY. Nothing built from the annex's text runs script: the
// issue's link is http or https or no link at all, and the downloads are
// data addresses of a fixed text type.
import type { Answer, ViewCtx } from "./types.js";
import { createRoot } from "./solid.js";
import { whyOf } from "./account.js";
import { onSubmit } from "./forms.js";

/**
 * The document event a ticket's action row sends to ask for the press:
 * a CustomEvent whose detail is `{ n, press: null }`; the press is in
 * `detail.press` when the event returns, or it stays null while the
 * setting is off or this part is not mounted yet.
 */
export const PRESS_ASK = "room:debug-press";
/** The document event this part sends once mounted: rows drawn before it ask again. */
export const PRESS_READY = "room:debug-ready";

/**
 * The address a link may carry from the annex's text: http or https
 * alone, so that it can never run script. Null otherwise. @param {unknown} url
 */
export function safeLink(url: unknown): string | null {
  if (typeof url !== "string") return null;
  try {
    const u = new URL(url);
    return u.protocol === "https:" || u.protocol === "http:" ? u.href : null;
  } catch {
    return null;
  }
}

/**
 * A download's data address: the type is the part's own, never the
 * annex's, and the text is encoded whole (a lone surrogate the address
 * cannot carry becomes the replacement character). @param {string} type @param {string} text
 */
export function dataHref(type: string, text: string): string {
  let body: string;
  try {
    body = encodeURIComponent(text);
  } catch {
    body = encodeURIComponent(text.replace(/[\uD800-\uDBFF](?![\uDC00-\uDFFF])|(?<![\uD800-\uDBFF])[\uDC00-\uDFFF]/g, "\uFFFD"));
  }
  return "data:" + type + ";charset=utf-8," + body;
}

/** The forms of the output, each read on its own: one answer holds one. */
type Form = "text" | "flow" | "markdown" | "jsonl";

/**
 * What GET /t/<n>/debug?form=<form> answers: the output in that one form,
 * cut to fit one answer when it is longer (`capped`), so it always
 * reaches the room through the host's relay.
 */
interface DebugOut {
  title: string;
  output: string;
  capped: boolean;
  report: { can: boolean; repo?: string; private?: boolean };
}

/** What POST /t/<n>/report answers. */
interface Filed {
  number: number;
  url: string;
  repo?: string;
}

/** The output in `form`, when the answer holds it. @param {Answer} a @param {Form} form */
function outOf(a: Answer, form: Form): DebugOut | null {
  const b = a.body as (Partial<Omit<DebugOut, "output">> & Partial<Record<Form, unknown>>) | null;
  if (!a.ok || !b || typeof b !== "object") return null;
  const output = b[form];
  if (typeof output !== "string") return null;
  return {
    title: typeof b.title === "string" ? b.title : "",
    output,
    capped: b.capped === true,
    report: b.report && typeof b.report === "object" && b.report.can === true ? b.report : { can: false },
  };
}

/** The path of ticket `n`'s output in `form`. @param {number} n @param {Form} form */
const formPath = (n: number, form: Form): string => "/t/" + n + "/debug?form=" + form;

/**
 * Copies `text` the way a page served over plain http can: a read-only
 * field, selected, and the browser's copy command. True only when it
 * copied. @param {Document} d @param {string} text
 */
export function copyText(d: Document, text: string): boolean {
  const field = d.createElement("textarea");
  field.value = text;
  field.className = "obeya-copy-field";
  field.setAttribute("readonly", "");
  field.style.position = "fixed";
  field.style.opacity = "0";
  field.style.top = "0";
  d.body.append(field);
  field.select();
  let done = false;
  try {
    done = d.execCommand("copy");
  } catch {
    done = false;
  }
  field.remove();
  return done;
}

/** Whether the debug output is on here, as the page store has it from /state. @param {ViewCtx} ctx */
export async function debugOn(ctx: ViewCtx): Promise<boolean> {
  return ctx.store.state.experimental === true;
}

/**
 * The ticket's "Debug output" press, for the end of its action rows; null
 * while the setting is off. The setting is the page store's, set from
 * /state before any part mounts, so a row drawn at once has it; a row
 * that reads it inside its effect draws again when it changes.
 * @param {ViewCtx} ctx @param {number} n
 */
export function debugPress(ctx: ViewCtx, n: number): HTMLButtonElement | null {
  if (ctx.store.state.experimental !== true) return null;
  const b = ctx.document.createElement("button");
  b.className = "obeya-btn obeya-debug-btn";
  b.type = "button";
  b.textContent = "Debug output";
  b.addEventListener("click", () => openDebug(ctx, n));
  return b;
}

/**
 * Opens ticket `n`'s debug output in a dialog of its own, over the page;
 * closing it removes it. Writes no address. @param {ViewCtx} ctx @param {number} n
 */
export function openDebug(ctx: ViewCtx, n: number): void {
  const d = ctx.document;
  const el = <K extends keyof HTMLElementTagNameMap>(tag: K, cls?: string | null, text?: string): HTMLElementTagNameMap[K] => {
    const e = d.createElement(tag);
    if (cls) e.className = cls;
    if (text !== undefined) e.textContent = text;
    return e;
  };
  const button = (cls: string, text: string, type: "button" | "submit" = "button"): HTMLButtonElement => {
    const b = el("button", cls, text);
    b.type = type;
    return b;
  };
  const labelled = (label: string, field: HTMLElement): HTMLLabelElement => {
    const l = el("label", "obeya-debug-field");
    l.append(el("span", null, label), field);
    return l;
  };
  const download = (cls: string, label: string, name: string, type: string): HTMLAnchorElement => {
    const a = el("a", "obeya-btn " + cls, label);
    a.download = name;
    a.dataset.type = type;
    a.setAttribute("aria-disabled", "true");
    return a;
  };
  const factory = ctx.store.state.factory || "obeya";

  const dlg = el("dialog", "obeya-sheet obeya-wide obeya-debug");
  dlg.setAttribute("aria-labelledby", "obeya-debug-title");
  const head = el("div", "obeya-sheet-head");
  const hd = el("div");
  const h2 = el("h2", null, "Debug output of #" + n);
  h2.id = "obeya-debug-title";
  const state = el("div", "obeya-sheet-meta", "Reading the record…");
  state.setAttribute("role", "status");
  hd.append(h2, state);
  const close = button("obeya-close", "×");
  close.setAttribute("aria-label", "Close");
  close.addEventListener("click", () => dlg.close());
  head.append(hd, close);

  // The output is text: it goes in as the field's value, never as markup.
  const text = el("textarea", "obeya-debug-text");
  text.readOnly = true;
  text.setAttribute("aria-label", "Debug output of #" + n);
  text.setAttribute("aria-busy", "true");
  const cp = button("obeya-btn obeya-primary obeya-debug-copy", "Copy");
  cp.disabled = true;
  cp.addEventListener("click", () => {
    cp.textContent = copyText(d, text.value) ? "Copied" : "Copy failed";
    setTimeout(() => {
      cp.textContent = "Copy";
    }, 1500);
  });
  const md = download("obeya-debug-md", "Download Markdown", factory + "-" + n + "-debug.md", "text/markdown");
  const jl = download("obeya-debug-jsonl", "Download JSON Lines", factory + "-" + n + "-debug.jsonl", "application/jsonl");
  const fileBtn = button("obeya-btn obeya-debug-file", "File as a GitHub ticket");
  fileBtn.hidden = true;
  const acts = el("div", "obeya-debug-acts");
  acts.append(cp, md, jl, fileBtn);

  const form = el("form", "obeya-debug-form");
  form.hidden = true;
  const where = el("p", "obeya-debug-where");
  const title = el("input", "obeya-hold-why");
  Object.assign(title, { name: "title", required: true, maxLength: 200 });
  const expected = el("textarea", "obeya-hold-why");
  Object.assign(expected, { name: "expected", required: true, maxLength: 4000, rows: 3 });
  const instead = el("textarea", "obeya-hold-why");
  Object.assign(instead, { name: "instead", maxLength: 4000, rows: 3 });
  const chat = el("input");
  Object.assign(chat, { type: "checkbox", name: "chat", checked: true });
  const check = el("label", "obeya-debug-check");
  check.append(chat, " Include my chat log");
  const formFoot = el("div", "obeya-confirm-foot");
  const keep = button("obeya-btn", "Keep it");
  keep.addEventListener("click", () => {
    form.hidden = true;
    acts.hidden = false;
  });
  formFoot.append(keep, button("obeya-btn obeya-primary", "Go on", "submit"));
  form.append(
    el("h3", null, "File as a GitHub ticket"),
    where,
    labelled("Title", title),
    labelled("What did you expect to happen?", expected),
    labelled("What happened instead?", instead),
    check,
    formFoot,
  );

  const confirm = el("section", "obeya-debug-confirm");
  confirm.hidden = true;
  confirm.setAttribute("aria-label", "Before it is filed");
  const shown = el("p", "obeya-debug-public");
  const withChat = el("p", "obeya-debug-chat");
  const body = el("textarea", "obeya-debug-body");
  body.readOnly = true;
  body.setAttribute("aria-label", "The output that is filed");
  const back = button("obeya-btn", "Go back");
  back.addEventListener("click", () => {
    confirm.hidden = true;
    form.hidden = false;
  });
  const go = button("obeya-btn obeya-primary obeya-debug-go", "File it");
  const confirmFoot = el("div", "obeya-confirm-foot");
  confirmFoot.append(back, go);
  confirm.append(shown, withChat, body, confirmFoot);
  const said = el("p", "obeya-debug-said");
  said.setAttribute("role", "status");
  dlg.append(head, text, acts, form, confirm, said);
  d.body.append(dlg);

  let out: DebugOut | null = null;
  // Each form is read once, when first needed: the text at once, the
  // downloads after it, and the output without the chat log only for a
  // filing that leaves the log out.
  const reads = new Map<Form, Promise<DebugOut | Answer>>();
  const read = (form: Form): Promise<DebugOut | Answer> => {
    let r = reads.get(form);
    if (!r) {
      r = ctx.source.get(formPath(n, form)).then((a) => outOf(a, form) ?? a);
      reads.set(form, r);
    }
    return r;
  };
  const isOut = (r: DebugOut | Answer): r is DebugOut => "output" in r;
  // When the question came, on the clock of the page's events.
  let asked = 0;
  createRoot((dispose) => {
    dlg.addEventListener("click", (e) => {
      if (e.target === dlg) dlg.close();
    });
    dlg.addEventListener("close", () => {
      dlg.remove();
      dispose();
    });
    fileBtn.addEventListener("click", () => {
      acts.hidden = true;
      said.textContent = "";
      form.hidden = false;
      title.focus();
    });
    onSubmit(form, () => {
      if (!out || form.getAttribute("aria-busy") === "true") return;
      // Spaces alone pass the field's own check: they are asked for again.
      const blank = !title.value.trim() ? title : !expected.value.trim() ? expected : null;
      if (blank) {
        said.setAttribute("role", "alert");
        said.textContent = blank === title ? "Give the issue a title." : "Say what you expected to happen.";
        blank.focus();
        return;
      }
      said.textContent = "";
      const repo = out.report.repo ?? "";
      const withLog = chat.checked;
      form.setAttribute("aria-busy", "true");
      void read(withLog ? "text" : "flow").then((got) => {
        form.removeAttribute("aria-busy");
        if (!isOut(got)) {
          said.setAttribute("role", "alert");
          said.textContent = whyOf(got);
          return;
        }
        shown.textContent = repo + (out?.report.private ? " is private: only people with access to it can read the issue." : " is public: anyone can read the issue.");
        withChat.textContent = withLog ? "Your chat log goes in with the ticket's flow." : "Your chat log is left out: only the ticket's flow goes in.";
        body.value = got.output;
        form.hidden = true;
        confirm.hidden = false;
        // Its press stands where the form's stood: a second Enter goes back
        // rather than files, as in the question of a close.
        asked = performance.now();
        back.focus();
      });
    });
    go.addEventListener("click", (e) => {
      // The second half of a double press on the form, by mouse or finger, is no answer.
      if (e.detail > 1 || (e.detail === 1 && e.timeStamp - asked < 500)) return;
      if (!out || go.getAttribute("aria-busy") === "true") return;
      const repo = out.report.repo ?? "";
      go.disabled = true;
      go.setAttribute("aria-busy", "true");
      said.setAttribute("role", "status");
      said.textContent = "Filing…";
      const ask = { title: title.value.trim(), expected: expected.value.trim(), instead: instead.value.trim(), body: body.value };
      void ctx.source.request("POST", "/t/" + n + "/report", JSON.stringify(ask)).then((a) => {
        go.disabled = false;
        go.removeAttribute("aria-busy");
        const f = a.body as Partial<Filed> | null;
        if (!a.ok || !f || typeof f.url !== "string" || typeof f.number !== "number") {
          said.setAttribute("role", "alert");
          said.textContent = whyOf(a);
          return;
        }
        confirm.hidden = true;
        acts.hidden = false;
        fileBtn.hidden = true;
        said.setAttribute("role", "status");
        const where = "Filed in " + (typeof f.repo === "string" && f.repo ? f.repo : repo) + ".";
        // The address is the tracker's, passed on by the annex: only an
        // http or https one becomes a link, else the words stand alone.
        const href = safeLink(f.url);
        if (!href) {
          said.textContent = where;
          return;
        }
        const link = el("a", "obeya-debug-link", "Open issue #" + f.number);
        link.href = href;
        link.target = "_blank";
        link.rel = "noopener noreferrer";
        said.replaceChildren(where + " ", link);
      });
    });
  });

  dlg.showModal();
  void read("text").then((got) => {
    text.removeAttribute("aria-busy");
    if (!isOut(got)) {
      state.textContent = whyOf(got);
      return;
    }
    out = got;
    text.value = got.output;
    state.textContent =
      "As it was read, oldest first. Only your own chats are in it." +
      (got.capped ? " It is longer than the room can show: the rest is left out." : "");
    cp.disabled = false;
    // Each download is its own read, after the text: a link is offered
    // once its form has come.
    for (const [link, f] of [[md, "markdown"], [jl, "jsonl"]] as const) {
      void read(f).then((data) => {
        if (!isOut(data)) return;
        link.href = dataHref(link.dataset.type ?? "text/plain", data.output);
        link.removeAttribute("aria-disabled");
      });
    }
    if (got.report.can) {
      title.value = got.title;
      where.textContent = "It is filed in " + (got.report.repo ?? "") + " as you, with what you say first and the output below it.";
      fileBtn.hidden = false;
    }
  });
}

/** The debug output's part of the room: it answers the rows that ask for the press. */
export function mountDebug(ctx: ViewCtx): void {
  const d = ctx.document;
  // A Solid root of its own (AGENTS.md); the press is drawn by the ticket's
  // action rows, which ask for it here, and the dialog by openDebug.
  createRoot(() => {
    d.addEventListener(PRESS_ASK, (e) => {
      const detail = (e as CustomEvent<{ n?: unknown; press?: HTMLButtonElement | null }>).detail;
      if (!detail || typeof detail !== "object" || typeof detail.n !== "number") return;
      detail.press = debugPress(ctx, detail.n);
    });
  });
  // Rows drawn before this part was mounted had no answer: they ask again.
  const W = d.defaultView as (Window & typeof globalThis) | null;
  if (W?.CustomEvent) d.dispatchEvent(new W.CustomEvent(PRESS_READY));
}
