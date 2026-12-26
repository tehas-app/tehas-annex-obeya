// The person's commands (U6): the Commands view, and the line that says
// where a command comes from. A command is built in, the person's own, or
// shared by someone else; a shared one names who made it, never the chat
// it was made in (D21). The view draws in the sheet only while the
// address names it (view=commands), and clears only what it drew: the
// sheet is shared with the ticket view and Milestones, so it takes out
// its own nodes alone, never another part's class, and closes the sheet
// only when it opened it and nothing else is drawn there. Every write goes
// to the annex, and the list is read again after it (hard rule 4).
import type { Route, ViewCtx } from "./types.js";
import { createRoot, createSignal, flush, html, insert } from "./solid.js";
import { baseOf, followRoute, routeFromLocation, writeRoute } from "./route.js";
import { readWorld, refusal, world } from "./chat.js";
import type { Command } from "./chat.js";
import { drawnIn } from "./note.js";
import { doneOf, staysOf } from "./text.js";
import { onSubmit } from "./forms.js";

/**
 * Where a command comes from, as its row and the box's suggestion say it:
 * "built in", "yours", "yours, shared", or "from @name". Never the chat.
 * @param {Command} c @param {string} login
 */
export function sourceOf(c: Command, login: string): string {
  if (c.builtin) return "built in";
  if (!c.by || c.by === login) return c.shared ? "yours, shared" : "yours";
  return "from @" + c.by;
}

/** The name rule, as the annex keeps it: a lowercase letter first, at most 32 in all. */
export const NAME_RULE = /^[a-z][a-z0-9-]{0,31}$/;

/**
 * The same rule as the form's pattern, written so a browser compiles it
 * with the v flag: a dash alone outside a class, never a bare one inside.
 */
export const NAME_PATTERN = "[a-z](?:[a-z0-9]|-){0,31}";

/** Whether a name may be a new command's: the rule, and no built-in name. @param {string} name @param {readonly Command[]} all */
export function nameOk(name: string, all: readonly Command[]): boolean {
  return NAME_RULE.test(name) && !all.some((c) => c.builtin && c.name === name);
}

/** Opens the Commands view over the chat on screen, as a step in history. @param {Document} d */
export function openCommands(d: Document): void {
  const w = d.defaultView;
  if (!w) return;
  const r = routeFromLocation(w.location, baseOf(d));
  writeRoute(w.history, w.location, { ...r, view: "commands" }, "push", baseOf(d));
}

/** Closes it: the address names the chat alone again. */
function closeCommands(d: Document): void {
  const w = d.defaultView;
  if (!w) return;
  const r = routeFromLocation(w.location, baseOf(d));
  if (r.view === "commands") writeRoute(w.history, w.location, { ...r, view: null }, "replace", baseOf(d));
}

/** A press that shows it is on its way until the annex has answered. */
function busyThen(b: HTMLButtonElement, fn: () => Promise<unknown>): void {
  b.disabled = true;
  b.setAttribute("aria-busy", "true");
  void fn().finally(() => {
    b.disabled = false;
    b.removeAttribute("aria-busy");
  });
}

/** The Commands view, in the sheet while the address names it. */
export function mountCommands(ctx: ViewCtx): void {
  const d = ctx.document;
  const w = d.defaultView;
  const sheet = d.getElementById("obeya-sheet") as HTMLDialogElement | null;
  if (!sheet || !w) return;
  const toast = (t: string, how?: "stays"): void => {
    if (typeof ctx.toast === "function") ctx.toast(t, how);
  };
  const [rev, setRev] = createSignal(0);
  const again = async (): Promise<void> => {
    await readWorld();
    setRev((x) => x + 1);
  };
  let drawn = false;
  let disposeList: (() => void) | null = null;
  /** The nodes this view put in the sheet, the only ones it ever takes out. */
  let own: Node[] = [];
  /** Whether this view opened the sheet, so it closes only a sheet it opened. */
  let opened = false;

  /** Takes this view's own nodes out of the sheet and closes it if it opened it and nothing else is drawn there. */
  const takeOwn = (): void => {
    if (disposeList) disposeList();
    disposeList = null;
    for (const n of own) if (n.parentNode === sheet) sheet.removeChild(n);
    own = [];
    const mayClose = opened && !drawnIn(sheet).length;
    opened = false;
    if (mayClose && sheet.open) {
      if (typeof sheet.close === "function") sheet.close();
      else sheet.removeAttribute("open");
    }
  };

  /** A write to the annex, then the list read again; a refusal says why. */
  const write = async (method: string, path: string, body: string | undefined, said: string): Promise<boolean> => {
    if (!ctx.source) {
      toast(refusal({ ok: false, status: 0, body: null }));
      return false;
    }
    const a = await ctx.source.request(method, path, body);
    if (!a.ok) toast(refusal(a));
    else toast(doneOf(a, said), staysOf(a));
    await again();
    return a.ok;
  };

  /** A press on a command's row; the list is drawn anew after it, and the keyboard goes to the same row, or to the sheet's close when the row is gone. */
  const pressRow = (b: HTMLButtonElement, name: string, fn: () => Promise<boolean>): void =>
    busyThen(b, async () => {
      await fn();
      flush();
      if (d.activeElement && d.activeElement !== d.body) return;
      const at = [...sheet.querySelectorAll<HTMLElement>(".obeya-cmd-row")].find((x) => x.dataset.obeyaCmd === name);
      (at?.querySelector<HTMLElement>("button") ?? sheet.querySelector<HTMLElement>(".obeya-close"))?.focus();
    });

  const row = (c: Command, login: string): Node => {
    const mine = !c.builtin && (!c.by || c.by === login);
    const r = html`<div class="obeya-cmd-row">
      <div class="obeya-cr-main"><b>${"/" + c.name}</b><p>${c.text}</p></div>
      <span class=${"obeya-cr-src" + (!c.builtin && !mine ? " obeya-other" : "")}>${sourceOf(c, login)}</span>
    </div>` as HTMLElement;
    r.dataset.obeyaCmd = c.name;
    if (mine) {
      const sh = html`<button class="obeya-btn" type="button">${c.shared ? "Stop sharing" : "Share"}</button>` as HTMLButtonElement;
      sh.addEventListener("click", () =>
        pressRow(sh, c.name, () => write("PATCH", "/commands/" + encodeURIComponent(c.name), JSON.stringify({ shared: !c.shared }), c.shared ? "/" + c.name + " is yours only." : "/" + c.name + " is shared with the team.")),
      );
      const del = html`<button class="obeya-btn" type="button">Delete</button>` as HTMLButtonElement;
      del.addEventListener("click", () => pressRow(del, c.name, () => write("DELETE", "/commands/" + encodeURIComponent(c.name), undefined, "/" + c.name + " is deleted.")));
      r.append(sh, del);
    }
    return r;
  };

  const form = (): Node => {
    const f = html`<form class="obeya-cmd-form">
      <h3>New command</h3>
      <input placeholder="name, like weekly" aria-label="Command name" required maxlength="32" />
      <textarea placeholder="What it does, as you would ask it in a chat" aria-label="What the command does" required rows="2"></textarea>
      <label class="obeya-cmd-share"><input type="checkbox" /> Share with the team</label>
      <button class="obeya-btn obeya-primary" type="submit">Save command</button>
    </form>` as HTMLFormElement;
    const nm = f.querySelector("input:not([type])") as HTMLInputElement;
    nm.setAttribute("pattern", NAME_PATTERN);
    const tx = f.querySelector("textarea") as HTMLTextAreaElement;
    const cb = f.querySelector('input[type="checkbox"]') as HTMLInputElement;
    const save = f.querySelector('button[type="submit"]') as HTMLButtonElement;
    onSubmit(f, () => {
      const name = nm.value.trim().toLowerCase();
      if (!nameOk(name, world().commands)) {
        toast("Use lowercase letters, digits and dashes, and a name not built in.");
        return;
      }
      busyThen(save, async () => {
        const ok = await write("POST", "/commands", JSON.stringify({ name, text: tx.value.trim(), shared: cb.checked }), "Saved /" + name + ".");
        if (ok) {
          nm.value = "";
          tx.value = "";
          cb.checked = false;
        }
      });
    });
    return f;
  };

  const draw = (): void => {
    drawn = true;
    const close = html`<button class="obeya-close" type="button" aria-label="Close">×</button>` as HTMLButtonElement;
    close.addEventListener("click", () => closeCommands(d));
    const head = html`<div class="obeya-sheet-head"><div><h2 id="obeya-sheet-title">Commands</h2><div class="obeya-sheet-meta">Type / in any chat to use one. Shared commands show who made them.</div></div></div>` as HTMLElement;
    head.append(close);
    const list = html`<div class="obeya-cmd-list"></div>` as HTMLElement;
    const body = html`<div class="obeya-sheet-body"></div>` as HTMLElement;
    body.append(list, form());
    const done = html`<button class="obeya-btn" type="button">Done</button>` as HTMLButtonElement;
    done.addEventListener("click", () => closeCommands(d));
    const foot = html`<div class="obeya-sheet-foot"><span class="obeya-off">A shared command can be used by everyone in this factory.</span></div>` as HTMLElement;
    foot.append(done);
    own = [head, body, foot];
    sheet.append(head, body, foot);
    createRoot((dispose) => {
      disposeList = dispose;
      insert(list, () => {
        void rev();
        const { login, commands } = world();
        return commands.map((c) => row(c, login));
      });
    });
    if (!sheet.open) {
      opened = true;
      try {
        if (typeof sheet.showModal === "function") sheet.showModal();
        else sheet.setAttribute("open", "");
      } catch {
        sheet.setAttribute("open", "");
      }
    }
    void again();
  };

  const clear = (): void => {
    if (!drawn) return;
    drawn = false;
    takeOwn();
  };

  // A close by Escape leaves the address naming the chat alone.
  sheet.addEventListener("close", () => {
    if (drawn) {
      drawn = false;
      opened = false;
      takeOwn();
      closeCommands(d);
    }
  });

  const follow = (r: Route): void => {
    if (r.view === "commands") {
      if (!drawn) draw();
    } else clear();
  };
  followRoute(w, follow);
  follow(routeFromLocation(w.location, baseOf(d)));
}
