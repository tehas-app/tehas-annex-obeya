// The board (U1): its columns, their folds and the auto release view. The
// stub U0 lays down so the shared files never wait on a later unit; the
// drawing is U1's own to fill. The one hook U0 fixes for U2: the head of a
// column, where the release press of that column is drawn.
import type { ViewCtx } from "./types.js";
import { createRoot } from "./solid.js";

/**
 * The head of one board column, made if it is not there yet. U2 draws the
 * column's release press into what this returns, and U1's render must keep
 * handing it the column element.
 * @param {HTMLElement} col
 */
export function columnHead(col: HTMLElement): HTMLElement {
  let head = col.firstElementChild;
  if (!head) {
    head = col.ownerDocument.createElement("div");
    col.append(head);
  }
  return head as HTMLElement;
}

export function mountBoard(ctx: ViewCtx): void {
  // A Solid root of its own: what the unit draws in when it fills
  // this mount (AGENTS.md).
  createRoot(() => {
    void ctx;
  });
}
