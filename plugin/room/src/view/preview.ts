// The preview of a change being served (U4): the app a pull request serves,
// drawn at a desktop's size and scaled to fit, in a dialog with a way to
// open it in a window of its own (the prototype's openPreview and scaled,
// 3096 to 3144). The frame is sandboxed and sends no referrer. Its sandbox
// lets the app keep its own origin. In the host the room's own frame allows
// scripts alone, so its origin is opaque and the preview inherits that
// sandbox: that is what guards the room there. Where the room has an origin
// of its own, an address on it is never framed, since there it could reach
// the page and lift its sandbox. The logbook draws the same picture,
// locked, at its foot.
// openPreview is the seam the presses (U5) and the chat's links (U6) call.
import type { ViewCtx } from "./types.js";
import { createRoot, html } from "./solid.js";

/** The desktop size the app is drawn at before it is scaled. */
export const PV_W = 1440;
export const PV_H = 900;

/** What the dialog says under the picture, equal to the prototype's words. */
export const PV_BLANK = "If the preview stays blank, it does not allow being shown here: open it in a full window.";

/** A served preview: its address and the host that names it. */
export interface Served {
  url: string;
  host: string;
}

/**
 * The preview an address names, or null when it names none a frame may
 * show: http and https only, never a guess, and never on `home`, the
 * room's own origin. Pure.
 * @param {unknown} url @param {string} home
 */
export function servedAt(url: unknown, home = ""): Served | null {
  if (typeof url !== "string" || !url) return null;
  try {
    const u = new URL(url);
    if (u.protocol !== "https:" && u.protocol !== "http:") return null;
    if (home && u.origin === home) return null;
    return { url, host: u.host };
  } catch {
    return null;
  }
}

/**
 * The preview a ticket offers: its own while it serves, and none once it
 * has shipped. Pure.
 * @param {unknown} tryIt what the answer says it serves @param {string} stage @param {string} home the room's own origin
 */
export function previewOf(tryIt: unknown, stage: string, home = ""): Served | null {
  if (stage === "ship" || !tryIt || typeof tryIt !== "object") return null;
  return servedAt((tryIt as { url?: unknown }).url, home);
}

/** The origin of the page a document is, or "" where it has none. @param {Document} d */
export function homeOf(d: Document): string {
  try {
    const o = d.defaultView?.location.origin ?? "";
    return o === "null" ? "" : o;
  } catch {
    return "";
  }
}

/** How far the picture is scaled to fit a stage of this size, and where it sits. Pure. */
export function fitOf(w: number, h: number): { k: number; left: number; top: number } {
  const k = Math.max(0, Math.min(w / PV_W, h / PV_H, 1));
  return { k, left: Math.max(0, (w - PV_W * k) / 2), top: Math.max(0, (h - PV_H * k) / 2) };
}

/**
 * The app at `p` drawn into `stage` at a desktop's size, scaled to fit it
 * whole. A locked one is a picture: nothing in it takes a press, a key or
 * the focus. Gives the way to stop keeping it fitted.
 * @param {HTMLElement} stage @param {Served} p @param {boolean} locked
 */
export function scaled(stage: HTMLElement, p: Served, locked: boolean): () => void {
  const frame = stage.ownerDocument.createElement("iframe");
  frame.className = "obeya-pv-frame";
  frame.title = "Preview of " + p.host;
  frame.setAttribute("src", p.url);
  frame.setAttribute("width", String(PV_W));
  frame.setAttribute("height", String(PV_H));
  frame.setAttribute("sandbox", "allow-scripts allow-same-origin allow-forms allow-popups");
  frame.setAttribute("referrerpolicy", "no-referrer");
  frame.setAttribute("loading", "lazy");
  if (locked) {
    frame.setAttribute("inert", "");
    frame.tabIndex = -1;
    frame.setAttribute("aria-hidden", "true");
  }
  stage.replaceChildren(frame);
  const fit = (): void => {
    const f = fitOf(stage.clientWidth, stage.clientHeight);
    frame.style.transform = "scale(" + f.k + ")";
    frame.style.left = f.left + "px";
    frame.style.top = f.top + "px";
  };
  const w = stage.ownerDocument.defaultView as (Window & { ResizeObserver?: typeof ResizeObserver }) | null;
  const watch = w && w.ResizeObserver ? new w.ResizeObserver(fit) : null;
  watch?.observe(stage);
  fit();
  return () => watch?.disconnect();
}

/** Closes a dialog that is open; a closed one is left as it is. @param {HTMLDialogElement} dlg */
export function shut(dlg: HTMLDialogElement): void {
  if (dlg.open) dlg.close();
}

/** The one preview dialog of a document, and what keeps its picture fitted. */
interface Kept {
  dlg: HTMLDialogElement;
  stop: (() => void) | null;
}
const dialogs = new WeakMap<Document, Kept>();

/** The document's preview dialog, made on first use and appended to the body, as the prototype's. */
function dialogOf(d: Document): Kept {
  const had = dialogs.get(d);
  if (had && had.dlg.isConnected) return had;
  const dlg = d.createElement("dialog");
  dlg.className = "obeya-sheet obeya-wide obeya-preview";
  dlg.setAttribute("aria-labelledby", "obeya-preview-title");
  const kept: Kept = { dlg, stop: null };
  dlg.addEventListener("close", () => {
    kept.stop?.();
    kept.stop = null;
    dlg.replaceChildren();
  });
  dlg.addEventListener("click", (e) => {
    if (e.target === dlg) shut(dlg);
  });
  d.body.append(dlg);
  dialogs.set(d, kept);
  return kept;
}

/**
 * Opens the preview at `url` in its dialog, titled by ticket `n` (0 for
 * none). An address that names no preview opens nothing.
 * @param {ViewCtx} ctx @param {string} url @param {number} n
 */
export function openPreview(ctx: ViewCtx, url: string, n: number): void {
  const p = servedAt(url, homeOf(ctx.document));
  if (!p) return;
  const kept = dialogOf(ctx.document);
  const dlg = kept.dlg;
  createRoot(() => {
    const head = html`<div class="obeya-sheet-head"><div><h2 id="obeya-preview-title">${n ? "Preview of #" + n : "Preview"}</h2><div class="obeya-sheet-meta">${p.host}</div></div><a class="obeya-btn obeya-primary" target="_blank" rel="noopener noreferrer">Open in a full window</a><button class="obeya-close" type="button" aria-label="Close">×</button></div>` as HTMLElement;
    const full = head.querySelector("a") as HTMLAnchorElement;
    full.setAttribute("href", p.url);
    full.addEventListener("click", () => shut(dlg));
    head.querySelector(".obeya-close")?.addEventListener("click", () => shut(dlg));
    const stage = html`<div class="obeya-pv-stage"></div>` as HTMLElement;
    dlg.replaceChildren(head, stage, html`<p class="obeya-pv-note">${PV_BLANK}</p>` as HTMLElement);
    kept.stop?.();
    kept.stop = scaled(stage, p, false);
  });
  if (!dlg.open) dlg.showModal();
}

/**
 * The preview has no landmark of its own: its dialog is made when it is
 * first opened, as the prototype's is. The mount stays so the page loads
 * every part the same way.
 */
export function mountPreview(ctx: ViewCtx): void {
  void ctx;
}
