// The preview of a ticket's pull request, in a dialog: the app drawn at a
// desktop size and scaled down to fit, so it always shows whole, with a way
// to open it in a window of its own. Loaded on first use.

/** The size the preview is drawn at before it is scaled to the dialog. */
const W = 1440, H = 900;

/** @type {HTMLDialogElement | null} */
let dlg = null;
/** @type {ResizeObserver | null} */
let watch = null;

/** @param {string} tag @param {string} [cls] @param {string} [text] */
const el = (tag, cls, text) => {
  const e = document.createElement(tag);
  if (cls) e.className = cls;
  if (text) e.textContent = text;
  return e;
};

/**
 * Opens the preview at `url` for ticket `n`.
 * @param {string} url @param {number} [n]
 */
export function openPreview(url, n) {
  let host = url;
  try { host = new URL(url).host; } catch { return; }
  if (!dlg) {
    dlg = /** @type {HTMLDialogElement} */ (el("dialog", "obeya-sheet obeya-wide obeya-preview"));
    dlg.setAttribute("aria-labelledby", "obeya-preview-title");
    dlg.addEventListener("close", () => { if (watch) watch.disconnect(); dlg?.replaceChildren(); });
    dlg.addEventListener("click", (e) => { if (e.target === dlg) dlg?.close(); });
    document.body.append(dlg);
  }
  const head = el("div", "obeya-sheet-head"), hd = el("div");
  const h2 = el("h2", undefined, n ? "Preview of #" + n : "Preview"); h2.id = "obeya-preview-title";
  hd.append(h2, el("div", "obeya-sheet-meta", host));
  const full = /** @type {HTMLAnchorElement} */ (el("a", "obeya-btn obeya-primary", "Open in a full window"));
  full.href = url; full.target = "_blank"; full.rel = "noopener noreferrer";
  full.addEventListener("click", () => dlg?.close());
  const close = el("button", "obeya-close", "×");
  close.setAttribute("type", "button"); close.setAttribute("aria-label", "Close");
  close.addEventListener("click", () => dlg?.close());
  head.append(hd, full, close);
  const stage = el("div", "obeya-pv-stage");
  const note = el("p", "obeya-pv-note", "If the preview stays blank, it does not allow being shown here: open it in a full window.");
  dlg.replaceChildren(head, stage, note);
  if (watch) watch.disconnect();
  watch = scaled(stage, url, host);
  if (!dlg.open) dlg.showModal();
}

/**
 * The app at `url` drawn into `stage` at a desktop size, its picture scaled
 * to fit the stage whole: the app keeps its desktop layout. `locked` makes
 * it a picture: nothing in it takes a press, a key or the focus (D42).
 * @param {HTMLElement} stage @param {string} url @param {string} host @param {boolean} [locked]
 * @returns {ResizeObserver} what keeps it fitted; disconnect it when done
 */
export function scaled(stage, url, host, locked) {
  const frame = /** @type {HTMLIFrameElement} */ (el("iframe", "obeya-pv-frame"));
  frame.title = "Preview of " + host;
  frame.src = url;
  frame.width = String(W); frame.height = String(H);
  frame.setAttribute("sandbox", "allow-scripts allow-same-origin allow-forms allow-popups");
  frame.setAttribute("referrerpolicy", "no-referrer");
  frame.setAttribute("loading", "lazy");
  if (locked) { frame.setAttribute("inert", ""); frame.tabIndex = -1; frame.setAttribute("aria-hidden", "true"); }
  stage.replaceChildren(frame);
  const fit = () => {
    const s = Math.min(stage.clientWidth / W, stage.clientHeight / H, 1);
    frame.style.transform = "scale(" + s + ")";
    frame.style.left = Math.max(0, (stage.clientWidth - W * s) / 2) + "px";
    frame.style.top = Math.max(0, (stage.clientHeight - H * s) / 2) + "px";
  };
  const watch = new ResizeObserver(fit);
  watch.observe(stage);
  fit();
  return watch;
}
