// What the page's controller and its dialogs draw with, outside the
// islands (which draw in Solid, obeya-parts.render.js): elements, the busy
// sign, the helper's face, copying, and the stylesheets of the parts loaded
// later. Follows tehas-industry's workshop kit (kit.js) and chat.js's
// copying. Text from the tracker or a person is only ever set as text here.
// No library: the islands' element files import this.

/** @type {Document} */
let D;
/** @type {Record<string, string>} */
let CSS;
/** The document the page draws in and the shell's CSS map; set once by the page's start. @param {Document} doc @param {Record<string, string>} css */
export function use(doc, css) { D = doc; CSS = css; }

/**
 * @template {keyof HTMLElementTagNameMap} K
 * @param {K} tag @param {string | null} [cls] @param {string | null} [text]
 * @returns {HTMLElementTagNameMap[K]}
 */
export function el(tag, cls, text) {
  const e = D.createElement(tag);
  if (cls) e.className = cls;
  if (text != null) e.textContent = text;
  return e;
}

/** A button that says it is one. @param {string | null} cls @param {string | null} [text] @param {() => void} [fn] */
export function button(cls, text, fn) {
  const b = el("button", cls, text);
  b.type = "button";
  if (fn) b.addEventListener("click", (e) => { e.stopPropagation(); fn(); });
  return b;
}

/** A press on its way: greyed, turning, and a second press does nothing. @param {HTMLElement} b @param {boolean} on */
export function busy(b, on) {
  if (on) b.setAttribute("aria-busy", "true"); else b.removeAttribute("aria-busy");
  if (b instanceof /** @type {Window & typeof globalThis} */ (D.defaultView).HTMLButtonElement) b.disabled = on;
}

/** The helper's face, from the shell's symbol. @param {string} cls */
export function face(cls) {
  const s = D.createElementNS("http://www.w3.org/2000/svg", "svg");
  s.setAttribute("class", cls);
  s.setAttribute("viewBox", "0 0 40 40");
  s.setAttribute("aria-hidden", "true");
  const u = D.createElementNS("http://www.w3.org/2000/svg", "use");
  u.setAttribute("href", "#obeya-face");
  s.append(u);
  return s;
}

/**
 * Copies text. The clipboard API is there only on https and localhost; the
 * workshop is served over plain http on the tailnet, so a selected field
 * does it there. True only when it copied.
 * @param {string} text
 */
export async function copy(text) {
  const w = /** @type {Window} */ (D.defaultView);
  try {
    if (w.navigator.clipboard && w.isSecureContext) { await w.navigator.clipboard.writeText(text); return true; }
  } catch (_) { /* the field below */ }
  const f = el("textarea", "obeya-copy-field");
  f.value = text;
  f.setAttribute("readonly", "");
  D.body.append(f);
  f.select();
  let done = false;
  try { done = D.execCommand("copy"); } catch (_) { done = false; }
  f.remove();
  return done;
}

/** A copy button: says when it copied. @param {string} cls @param {string} label @param {() => string} text */
export function copier(cls, label, text) {
  const b = button(cls, "Copy", async () => {
    const ok = await copy(text());
    b.textContent = ok ? "Copied" : "Copy failed";
    /** @type {Window} */ (D.defaultView).setTimeout(() => { b.textContent = "Copy"; }, 1500);
  });
  b.setAttribute("aria-label", label);
  return b;
}

/**
 * Links a stylesheet of a part loaded later, once, at the hashed path the
 * shell maps it to. Until it applies, the part stays hidden (obeya.css).
 * @param {string} name
 */
export function css(name) {
  if (D.querySelector('link[data-obeya-css="' + name + '"]')) return;
  const l = el("link");
  l.rel = "stylesheet";
  l.href = new URL(CSS[name] || name + ".css", import.meta.url).href;
  l.dataset.obeyaCss = name;
  D.head.append(l);
}

/**
 * An island's render module, loaded so that focus outlives the mount, which
 * empties the element: the node that had it, or the one drawn with its id,
 * gets it back with its caret. The render sees that node as ctx.had.
 * @param {string} tag @param {() => Promise<any>} load
 */
export const keepFocus = (tag, load) => () => load().then((m) => {
  const a = /** @type {any} */ (D.activeElement), had = a && a.closest(tag) ? a : null;
  const at = had && typeof had.selectionStart === "number" ? [had.selectionStart, had.selectionEnd] : null;
  return { ...m, mount(/** @type {HTMLElement} */ host, /** @type {any} */ ctx) {
    const h = m.mount(host, { ...ctx, had });
    const to = !had || D.activeElement === had ? null : had.isConnected ? had : had.id && host.querySelector("#" + had.id);
    if (to) { to.focus({ preventScroll: true }); try { if (at) to.setSelectionRange(at[0], at[1]); } catch (_) { /* no caret here */ } }
    return h;
  } };
});
