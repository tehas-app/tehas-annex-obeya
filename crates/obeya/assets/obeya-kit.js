// What every part of the page draws with: elements, the busy signs, the
// placeholders, copying, the few icons, the island element, and the
// stylesheets of the parts loaded later. Follows tehas-industry's workshop
// kit (kit.js) and chat.js's copying. Text from the tracker, a model or a
// person is only ever set as text here, or as Markdown the one renderer
// has escaped.

/** @type {Document} */
let D;
/** The document the page draws in; set once by the page's start. @param {Document} doc */
export function use(doc) { D = doc; }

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

/**
 * Markdown the one renderer made, escaped there, in an element.
 * @param {string} html @param {string} cls
 */
export function md(html, cls) {
  const e = el("div", cls);
  e.innerHTML = html;
  return e;
}

/** A button that says it is one. @param {string | null} cls @param {string | null} [text] @param {() => void} [fn] */
export function button(cls, text, fn) {
  const b = el("button", cls, text);
  b.type = "button";
  if (fn) b.addEventListener("click", (e) => { e.stopPropagation(); fn(); });
  return b;
}

/** An element with a trusted icon first. @template {HTMLElement} E @param {E} e @param {string} icon @returns {E} */
export function icon(e, icon) { e.insertAdjacentHTML("afterbegin", icon); return e; }

/** A press on its way: greyed, turning, and a second press does nothing. @param {HTMLElement} b @param {boolean} on */
export function busy(b, on) {
  if (on) b.setAttribute("aria-busy", "true"); else b.removeAttribute("aria-busy");
  if (b instanceof /** @type {Window & typeof globalThis} */ (D.defaultView).HTMLButtonElement) b.disabled = on;
}

/** Placeholder rows while something loads. @param {number} rows @param {string} [cls] */
export function skeleton(rows, cls) {
  const w = el("div", "obeya-skel-wrap" + (cls ? " " + cls : ""));
  w.setAttribute("aria-busy", "true");
  w.setAttribute("aria-label", "Loading");
  for (let i = 0; i < rows; i++) w.append(el("div", "obeya-skel"));
  return w;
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

/** A stage-coloured bar of counts. @param {[string, number][]} segs class and count */
export function mini(segs) {
  const m = el("span", "obeya-mini");
  m.setAttribute("aria-hidden", "true");
  for (const [cls, n] of segs) if (n) { const i = el("i", cls); i.style.flex = String(n); m.append(i); }
  return m;
}

/**
 * @typedef {{ s: any, subscribe: (fn: () => void) => () => void }} Store
 * @typedef {{ emit: (verb: string, detail?: any) => void, host: HTMLElement }} Ctx
 * @typedef {{ update: (model: any) => void, unmount?: () => void }} View
 */

/**
 * Defines an island (tehas host/docs/frontend.md): a light-DOM element
 * whose model is a pure function of the store, drawn by its adapter, and
 * which says what happened only by bubbling `<name>:<verb>` events. A model
 * the same as the last one is not drawn again.
 * @param {Window & typeof globalThis} w
 * @param {Store} store
 * @param {string} name
 * @param {(s: any, props: DOMStringMap, now: number) => any} model
 * @param {(host: HTMLElement, ctx: Ctx) => View} mount
 * @param {boolean} [styled] it has its own stylesheet, `<name>.css`
 */
export function island(w, store, name, model, mount, styled) {
  if (w.customElements.get(name)) return;
  if (styled) css(name);
  w.customElements.define(name, class extends w.HTMLElement {
    connectedCallback() {
      /** @type {Ctx} */
      const ctx = { host: this, emit: (verb, detail) => this.dispatchEvent(new w.CustomEvent(name + ":" + verb, { bubbles: true, detail: detail ?? {} })) };
      const view = mount(this, ctx);
      let last = "";
      const draw = () => {
        const m = model(store.s, this.dataset, Date.now() + (store.s.skew || 0));
        const key = JSON.stringify(m);
        if (key !== last) { last = key; view.update(m); }
      };
      const off = store.subscribe(draw);
      draw();
      /** @type {any} */ (this).off = () => { off(); if (view.unmount) view.unmount(); };
    }
    disconnectedCallback() { const t = /** @type {any} */ (this); if (t.off) t.off(); }
  });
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
  l.href = new URL(JSON.parse(D.body.dataset.obeyaCss || "{}")[name] || name + ".css", import.meta.url).href;
  l.dataset.obeyaCss = name;
  D.head.append(l);
}

/** Icons, drawn with currentColor; trusted constants. */
export const ICON = {
  tasks: '<svg class="obeya-tasks-ico" viewBox="0 0 16 16" aria-hidden="true"><path d="M3 4h10M3 8h10M3 12h6" stroke="currentColor" stroke-width="1.8" stroke-linecap="round"/></svg>',
  pin: '<svg viewBox="0 0 16 16" aria-hidden="true"><path d="M6 2h4l-.6 4.2L12 8.5v1H8.6V14L8 14.6 7.4 14V9.5H4v-1l2.6-2.3z" fill="currentColor"/></svg>',
  bin: '<svg viewBox="0 0 16 16" aria-hidden="true"><path d="M3 4.5h10M6.5 4.5V3h3v1.5M4.5 4.5l.6 8.5h5.8l.6-8.5M7 7v4M9 7v4" stroke="currentColor" stroke-width="1.4" fill="none" stroke-linecap="round" stroke-linejoin="round"/></svg>',
  snow: '<svg viewBox="0 0 16 16" aria-hidden="true"><path d="M8 1.5v13M2.4 4.75l11.2 6.5M2.4 11.25l11.2-6.5M6 2.8 8 4.5l2-1.7M6 13.2l2-1.7 2 1.7" stroke="currentColor" stroke-width="1.4" fill="none" stroke-linecap="round" stroke-linejoin="round"/></svg>',
  stack: '<svg viewBox="0 0 16 16" aria-hidden="true"><path d="M8 2 14 5 8 8 2 5z" fill="currentColor"/><path d="M2.5 8 8 11l5.5-3M2.5 11 8 14l5.5-3" stroke="currentColor" stroke-width="1.4" fill="none" stroke-linecap="round" stroke-linejoin="round"/></svg>',
  bell: '<svg class="obeya-bell" viewBox="0 0 20 20" aria-hidden="true"><path d="M5 14V9a5 5 0 0 1 10 0v5l1.5 1.5h-13zM8.5 17.5h3" stroke="currentColor" stroke-width="1.8" fill="none" stroke-linejoin="round" stroke-linecap="round"/></svg>',
};

/** An epic's number wears a stack, so a group never reads as one ticket. @param {number} n @param {string} [cls] */
export function epicId(n, cls) {
  const s = icon(el("span", (cls || "obeya-id") + " obeya-epic-id"), ICON.stack);
  s.append("#" + n);
  s.title = "Epic #" + n + ", a group of tickets";
  return s;
}

/** A press inside a row that is itself a button: a span with the button's role and keys. @param {string} cls @param {string} label @param {() => void} fn */
export function inner(cls, label, fn) {
  const s = el("span", cls);
  s.setAttribute("role", "button");
  s.setAttribute("aria-label", label);
  s.tabIndex = 0;
  /** @param {Event} e */
  const go = (e) => { e.stopPropagation(); e.preventDefault(); fn(); };
  s.addEventListener("click", go);
  s.addEventListener("keydown", (e) => { if (e.key === "Enter" || e.key === " ") go(e); });
  return s;
}
