// Closing a ticket (D15) (U5): Close asks how, and a note, in a dialog of
// its own (#obeya-closing), then asks first in the page's question
// (#obeya-confirm). Only the ways industry lists are offered. A duplicate
// names its ticket, suggested from the open tickets as the person types,
// and never itself. The note is posted on the ticket; a refusal shows its
// sentence in the dialog, which stays. While the close is on its way the
// question's press, the dialog's and the row's are busy, and Escape does
// not close either dialog. The dialogs are native ones with native
// listeners, drawn here: the page's own question settles its yes at once,
// and the close keeps it busy until industry has answered.
import type { Answer, ViewCtx } from "./types.js";
import { createRoot } from "./solid.js";

/** The ways to close a ticket (D15): industry's word, the dialog's label, and how it reads after "closed as". */
export const CLOSE_AS: readonly [string, string, string][] = [
  ["completed", "Done", "done"],
  ["not_planned", "Not planned", "not planned"],
  ["duplicate", "Duplicate", "a duplicate"],
];

/** The most characters a closing's note has, as industry takes it. */
export const NOTE_MAX = 2000;

/** What the field says when Duplicate names no ticket. */
export const NEEDS_DUPLICATE = "Name the ticket it duplicates.";

/**
 * The ways industry lists a close as taking, or null when the list does
 * not read: a close is never offered on a guess.
 */
export function closeReasons(a: { reasons?: unknown } | null | undefined): string[] | null {
  const r = a && Array.isArray(a.reasons) ? (a.reasons as unknown[]) : null;
  if (!r || !r.length || new Set(r).size !== r.length) return null;
  return r.every((x) => typeof x === "string" && CLOSE_AS.some(([k]) => k === x)) ? (r as string[]) : null;
}

/** How a closing reads after "closed as". */
export const closeWords = (reason: string, of: number | null): string =>
  reason === "duplicate" ? "a duplicate of #" + of : (CLOSE_AS.find(([k]) => k === reason)?.[2] ?? "closed");

/** The ticket a "Duplicate of" names: "#123", "123" or a suggestion, which starts with its number. */
export const dupOf = (v: string): number | null => {
  const m = /^\s*#?(\d{1,9})\b/.exec(v);
  return m ? Number(m[1]) : null;
};

/** A ticket a duplicate may name, as /tickets says it. */
export interface DupRow {
  n: number;
  title: string;
  stage?: string;
  isEpic?: boolean;
}

/**
 * The open tickets a duplicate of `n` may name, matching what is typed: its
 * number or words of its title, at most eight. Never `n` itself, an epic
 * or a ticket that has shipped.
 */
export function dupMatches(rows: DupRow[], n: number, typed: string): DupRow[] {
  const w = typed.trim().toLowerCase().replace(/^#/, "");
  return rows
    .filter((t) => t.n !== n && !t.isEpic && t.stage !== "ship")
    .filter((t) => !w || String(t.n).startsWith(w) || w.split(/\s+/).every((x) => t.title.toLowerCase().includes(x)))
    .slice(0, 8);
}

/** What the question says is posted: the duplicate's line and the note first, then who closed it and how. */
export function postedSaid(reason: string, of: number | null, note: string): string {
  const first = [reason === "duplicate" ? "“Duplicate of #" + of + "”" : "", note ? "the note" : ""].filter(Boolean);
  return "One comment is posted on the ticket: " + (first.length ? first.join(", ") + ", then " : "") + "who closed it and how.";
}

/** Why a "Duplicate of" does not do, or "" when it does. */
export function dupWhy(reason: string, n: number, of: number | null): string {
  if (reason !== "duplicate") return "";
  return of === null ? NEEDS_DUPLICATE : of === n ? "#" + n + " cannot duplicate itself." : "";
}

/** What the close needs of the row that opened it. */
export interface CloseHooks {
  /** The tickets as last read, for the suggestions. */
  tickets: () => DupRow[];
  /** Once closed: the views close and every part reads again. */
  closed: () => Promise<void>;
  /** The words of an answer that refused. */
  said: (a: Answer) => string;
}

function el<K extends keyof HTMLElementTagNameMap>(d: Document, tag: K, cls?: string | null, text?: string): HTMLElementTagNameMap[K] {
  const e = d.createElement(tag);
  if (cls) e.className = cls;
  if (text !== undefined) e.textContent = text;
  return e;
}

function setBusy(b: HTMLButtonElement, on: boolean): void {
  b.disabled = on;
  if (on) b.setAttribute("aria-busy", "true");
  else b.removeAttribute("aria-busy");
}

/**
 * Close asks how, and a note, then asks first. `from` is the press that
 * opened it, busy with the close.
 */
export function askClose(ctx: ViewCtx, n: number, reasons: string[], from: HTMLButtonElement | null, hooks: CloseHooks): void {
  const d = ctx.document;
  const dlg = d.getElementById("obeya-closing") as HTMLDialogElement | null;
  const ask = d.getElementById("obeya-confirm") as HTMLDialogElement | null;
  if (!dlg || !ask) return;
  const f = el(d, "form", "obeya-close-form");
  const h = el(d, "h2", null, "Close #" + n);
  h.id = "obeya-closing-title";
  const set = el(d, "fieldset");
  set.append(el(d, "legend", null, "Close it as"));
  for (const [k, label] of CLOSE_AS.filter(([k]) => reasons.includes(k))) {
    const l = el(d, "label", "obeya-close-kind");
    const r = el(d, "input");
    r.type = "radio";
    r.name = "obeya-close-as";
    r.value = k;
    r.required = true;
    l.append(r, label);
    set.append(l);
  }
  const dupL = el(d, "label", "obeya-close-field obeya-close-dup", "Duplicate of");
  dupL.hidden = true;
  const dup = el(d, "input");
  const list = el(d, "datalist");
  // Off until Duplicate is chosen: a hidden field is still validated, a
  // disabled one is not.
  dup.disabled = true;
  list.id = "obeya-close-dups";
  dup.type = "text";
  dup.placeholder = "#123 or a few words of its title";
  dup.autocomplete = "off";
  dup.setAttribute("list", list.id);
  dupL.append(dup, list);
  const fill = (): void =>
    list.replaceChildren(
      ...dupMatches(hooks.tickets(), n, dup.value).map((t) => {
        const o = el(d, "option");
        o.value = "#" + t.n + " " + t.title;
        return o;
      }),
    );
  dup.addEventListener("input", () => {
    dup.setCustomValidity("");
    fill();
  });
  const noteL = el(d, "label", "obeya-close-field", "Note (optional)");
  const noteBox = el(d, "textarea");
  noteBox.maxLength = NOTE_MAX;
  noteBox.rows = 3;
  noteBox.placeholder = "Posted on the ticket as a comment";
  noteL.append(noteBox);
  const err = el(d, "p", "obeya-close-error");
  err.setAttribute("role", "alert");
  err.hidden = true;
  const ft = el(d, "div", "obeya-confirm-foot");
  const keep = el(d, "button", "obeya-btn", "Keep it open");
  keep.type = "button";
  keep.addEventListener("click", () => dlg.close());
  const go = el(d, "button", "obeya-btn obeya-danger", "Close #" + n);
  go.type = "submit";
  ft.append(keep, go);
  f.append(h, el(d, "p", null, "Closed, it leaves the factory's line and its release."), set, dupL, noteL, err, ft);
  /** The way chosen, or "". */
  const chosen = (): string => (f.querySelector("input[name=obeya-close-as]:checked") as HTMLInputElement | null)?.value ?? "";
  set.addEventListener("change", () => {
    const isDup = chosen() === "duplicate";
    dupL.hidden = !isDup;
    dup.required = isDup;
    dup.disabled = !isDup;
    // Focus stays on the radio: arrowing through the ways must not leave
    // them. An empty field takes focus when the form asks for it.
    dup.setCustomValidity("");
    if (isDup) fill();
  });
  f.addEventListener("submit", (e) => {
    e.preventDefault();
    if (go.getAttribute("aria-busy") === "true") return;
    err.hidden = true;
    const reason = chosen();
    const of = dupOf(dup.value);
    dup.setCustomValidity(dupWhy(reason, n, of));
    if (!f.reportValidity() || !reason || dup.validationMessage) return;
    const note = noteBox.value.trim();
    question(reason, reason === "duplicate" ? of : null, note);
  });

  /** The question that asks first, drawn in the page's question with presses of its own. */
  const question = (reason: string, of: number | null, note: string): void => {
    const ch = el(d, "h2", null, "Close #" + n + " as " + closeWords(reason, of) + "?");
    ch.id = "obeya-confirm-title";
    const cf = el(d, "div", "obeya-confirm-foot");
    const no = el(d, "button", "obeya-btn", "Keep it open");
    no.type = "button";
    no.addEventListener("click", () => ask.close());
    const yes = el(d, "button", "obeya-btn obeya-danger", "Close #" + n);
    yes.type = "button";
    yes.addEventListener("click", () => {
      if (yes.getAttribute("aria-busy") === "true") return;
      // Busy while it goes: the question's press, the dialog's, and the
      // one in the row that opened them.
      no.disabled = true;
      keep.disabled = true;
      setBusy(go, true);
      setBusy(yes, true);
      yes.textContent = "Closing…";
      if (from && from.isConnected) setBusy(from, true);
      const body = { kind: "close", reason, of, note: note || null };
      void ctx.source.request("POST", "/t/" + n + "/act", JSON.stringify(body)).then(async (a) => {
        no.disabled = false;
        keep.disabled = false;
        setBusy(go, false);
        setBusy(yes, false);
        ask.close();
        if (!a.ok) {
          if (from && from.isConnected) setBusy(from, false);
          err.textContent = hooks.said(a);
          err.hidden = false;
          return;
        }
        dlg.close();
        const said = (a.body as { said?: unknown } | null)?.said;
        ctx.toast(typeof said === "string" ? said : "#" + n + " is closed as " + closeWords(reason, of) + ".");
        // The press that opened the dialog goes with the close, so focus
        // goes to the chat's box rather than to the page.
        d.defaultView?.setTimeout(() => (d.getElementById("obeya-box") as HTMLElement | null)?.focus(), 0);
        // The row's press stays busy until the row has read the close: a
        // ticket just closed offers no Close.
        try {
          await hooks.closed();
        } finally {
          if (from && from.isConnected) setBusy(from, false);
        }
      });
    });
    cf.append(no, yes);
    ask.oncancel = (e) => {
      if (yes.getAttribute("aria-busy") === "true") e.preventDefault();
    };
    ask.replaceChildren(ch, el(d, "p", null, "It leaves the factory's line and its release. " + postedSaid(reason, of, note)), cf);
    if (!ask.open) ask.showModal();
    no.focus();
  };

  dlg.replaceChildren(f);
  if (!dlg.open) dlg.showModal();
  (f.querySelector("input[type=radio]") as HTMLInputElement | null)?.focus();
}

/** The Close dialog's host: while a close is on its way, Escape does not close it. */
export function mountClose(ctx: ViewCtx): void {
  createRoot(() => {
    const dlg = ctx.document.getElementById("obeya-closing");
    dlg?.addEventListener("cancel", (e) => {
      if (dlg.querySelector('button[aria-busy="true"]')) e.preventDefault();
    });
  });
}
