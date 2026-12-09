// The side (U3): its chats, its attention and its pins. U0 lays down the
// one part the first view must show, the "Needs you" list, from the
// person's own state; the chats, the pins and the panes are U3's to fill.
// The list is a Solid root (the kit's html template, AGENTS.md), reading
// the kit's page store: it shows placeholders while the first answer is
// out, and the needs as the server last said them, never guessed.
import type { NeedRow, Route, ViewCtx } from "./types.js";
import { createEffect, createRoot, html, insert } from "./solid.js";
import { baseOf, writeRoute } from "./route.js";
import { NOTHING_NEEDS } from "./text.js";

/** How many rows a column shows before its "all" button (the prototype's SHOWN). */
const SHOWN = 7;

/**
 * One thing that needs the person, as the side says it. A row of a chat
 * opens it: the press writes the address of the chat it names, as the
 * prototype's rows do, and the chat itself is U6's to draw. The press is
 * a native listener: the kit's Solid delegates a click only for a tree
 * it renders as a whole (its render), and a row sits in a mount of its
 * own until the islands come.
 * @param {NeedRow} x @param {(r: Route) => void} open
 */
function row(x: NeedRow, open: (r: Route) => void): Element {
  const go = (): void => {
    if (x.n !== undefined) open({ chat: { n: x.n }, view: null, plan: false, list: null, q: "", m: null });
    else if (x.cid !== undefined) open({ chat: { cid: x.cid }, view: null, plan: false, list: null, q: "", m: null });
  };
  if (x.kind === "left") {
    const el = html`<button type="button" class="obeya-row obeya-remind obeya-k-left obeya-nudge"><svg class="obeya-bell" viewBox="0 0 20 20" aria-hidden="true"><path d="M5 14V9a5 5 0 0 1 10 0v5l1.5 1.5h-13zM8.5 17.5h3" stroke="currentColor" stroke-width="1.8" fill="none" stroke-linejoin="round" stroke-linecap="round"/></svg><span class="obeya-t">${x.text}</span></button>`;
    el.addEventListener("click", go);
    return el;
  }
  const el = html`<button type="button" class=${"obeya-row obeya-k-" + x.kind + " obeya-listed"} aria-current="false" title=${x.text}>${x.n === undefined ? null : html`<span class="obeya-id">#${x.n}</span>`}<span class="obeya-t">${x.text}</span></button>`;
  el.addEventListener("click", go);
  return el;
}

/** The needs, as the server last said them: one soft card, a short line each. */
export function mountSide(ctx: ViewCtx): void {
  const d = ctx.document;
  const a = d.getElementById("obeya-attn");
  if (!a) return;
  const w = d.defaultView;
  const open = (r: Route): void => {
    if (w) writeRoute(w.history, w.location, r, "push", baseOf(d));
  };
  const count = (): string => String(ctx.store.state.needs.length);
  createRoot(() => {
    insert(a, () => {
      const s = ctx.store.state;
      if (s.needs.length === 0) {
        return s.phase === "loading"
          ? html`<div class="obeya-skel-wrap">${Array.from({ length: 3 }, () => html`<div class="obeya-skel"></div>`)}</div>`
          : html`<p class="obeya-empty">${NOTHING_NEEDS}</p>`;
      }
      return s.needs.slice(0, SHOWN).map((x) => row(x, open));
    });
    const n = d.getElementById("obeya-attn-n");
    if (n) {
      insert(n, () => count());
      createEffect(
        () => ctx.store.state.needs.length,
        () => {
          n.dataset.obeyaN = count();
        },
      );
    }
    const card = d.getElementById("obeya-needs");
    if (card) {
      createEffect(
        () => ctx.store.state.needs.length,
        (len: number) => {
          card.classList.toggle("obeya-clear", len === 0);
        },
      );
    }
  });
}
