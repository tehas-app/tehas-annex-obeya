// What Obeya's islands draw with, in Solid (tehas kit): an island's model
// from the page store and the page's feeds, the boundary every island
// draws in, the icons, the placeholders, the helper's face, Markdown the
// one renderer made, a stage bar, an epic's number, the presses, a
// ticket's stages and the head and foot of the sheet's views. Text from
// the tracker, a model or a person is only ever bound as an expression, so
// it lands as text, or is Markdown the one renderer has escaped.
import { Errored, Loading, createMemo, html, latest, untrack } from "./kit/vendor/solid.js";
import { now, view } from "./kit/parts.js";
import { usePage } from "./obeya-page.state.js";
import { presses, releases, shown, tickets } from "./obeya-data.render.js";
import { factory } from "./obeya-answers.js";
import { busy, copier } from "./obeya-kit.js";
import { DOWN, sizeOf } from "./obeya-text.js";

/** @import { Local, Model, Person, State } from "./obeya-types" @import { Ctx, Handle, Props } from "./kit/island.js" */

/**
 * What the models take: the page store, the presses on their way and the
 * person's message before the server has it (obeya-data.render.js), and
 * the factory's tickets and releases, read from their feeds only when a
 * model asks for them, so an island waits for no feed it does not show.
 * Read through `latest`, so a feed asked again holds back no store write.
 * @param {Person} st @returns {State}
 */
export function input(st) {
  const s = /** @type {State} */ ({ ...st, busy: presses()[0], cur: { ...st.cur, lines: shown()[0].lines } });
  const t = () => factory(latest(() => tickets().data()), null), r = () => factory(null, latest(() => releases().data()));
  Object.defineProperties(s, {
    tickets: { get: () => t().tickets, enumerable: true },
    readable: { get: () => t().readable, enumerable: true },
    leftOut: { get: () => t().leftOut, enumerable: true },
    placesUnread: { get: () => t().placesUnread, enumerable: true },
    releases: { get: () => r().releases, enumerable: true },
    releasesError: { get: () => r().releasesError, enumerable: true },
    noReleases: { get: () => r().noReleases, enumerable: true },
  });
  return s;
}

/**
 * An island's model, a pure function of what the page knows, the island's
 * props, the page's clock (with the server's skew) and the person's zone
 * (Local), drawn again only when it changes.
 * @template M @param {Model<M>} model @param {Props} props @returns {() => M}
 */
export function useModel(model, props) {
  const page = usePage();
  return part(() => { const t = now(); return model(input(page.state), props, t + (page.state.skew || 0),
    { zone: (x) => new Date(x).getTimezoneOffset(), date: (x) => new Date(x).toLocaleDateString("en-GB", { day: "numeric", month: "long" }), hour: new Date(t).getHours(), stamp, compare }); });
}

/** @type {Local["compare"]} Two words in the order of the person's own locale. */
const compare = new Intl.Collator().compare;

/** @type {Local["stamp"]} An RFC 3339 stamp whose date and time exist, else null. */
export const stamp = (at) => {
  const m = /^(\d{4}-\d\d-\d\d)[Tt ](\d\d:\d\d:\d\d)(\.\d+)?([Zz]|([+-])(\d\d):(\d\d))$/.exec(at || "");
  if (!m || +m[6] > 23 || +m[7] > 59) return null;
  const t = Date.parse(m[1] + "T" + m[2] + (m[3] || "") + "Z");
  return Number.isNaN(t) || new Date(t).toISOString().slice(0, 19) !== m[1] + "T" + m[2] ? null : m[5] ? t - (m[5] === "-" ? -1 : 1) * (+m[6] * 60 + +m[7]) * 60000 : t;
};

/** A part of a model, changed only when what it holds changes. @template T @param {(prev: T | undefined) => T} fn @returns {() => T} */
export const part = (fn) => createMemo(fn, { equals: (a, b) => JSON.stringify(a) === JSON.stringify(b) });

/**
 * The kit's view(), whose component is also handed the island's element,
 * for the marks the page's stylesheet reads on it. It draws inside
 * <Loading>, which shows `fallback` (the server's HTML, unless another is
 * given) until the feeds it reads have answered, inside <Errored>, which
 * says the factory cannot be read now, with a press to ask again.
 * @param {(props: Props, ctx: Ctx, host: HTMLElement) => unknown} component
 * @param {(ctx: Ctx) => unknown} [fallback]
 * @returns {(host: HTMLElement, ctx: Ctx) => Handle}
 */
export const viewOn = (component, fallback = (ctx) => ctx.first) => (host, ctx) => view((props, c) =>
  html`<${Errored} fallback=${(/** @type {unknown} */ _e, /** @type {() => void} */ reset) => html`<div class="obeya-failed" role="alert"><p class="obeya-empty">${DOWN}</p><button class="obeya-btn" type="button"
    onClick=${press(() => { tickets().refresh(); releases().refresh(); reset(); })}>Try again</button></div>`}><${Loading} fallback=${() => fallback(c)}>${() => untrack(() => component(props, c, host))}<//><//>`)(host, ctx);

/**
 * A press: the event goes no further than its island, as a button of the
 * page never closes a menu or folds search by bubbling.
 * @param {(e: MouseEvent) => void} fn @returns {(e: MouseEvent) => void}
 */
export const press = (fn) => (e) => { e.stopPropagation(); fn(e); };

/** A press that greys out and turns at once, then `fn`. @param {(e: MouseEvent) => void} fn */
export const pressing = (fn) => press((e) => { busy(/** @type {HTMLElement} */ (e.currentTarget), true); fn(e); });

/** Icons, drawn with currentColor; trusted constants. */
export const ICON = {
  tasks: '<svg class="obeya-tasks-ico" viewBox="0 0 16 16" aria-hidden="true"><path d="M3 4h10M3 8h10M3 12h6" stroke="currentColor" stroke-width="1.8" stroke-linecap="round"/></svg>',
  pin: '<svg viewBox="0 0 16 16" aria-hidden="true"><path d="M6 2h4l-.6 4.2L12 8.5v1H8.6V14L8 14.6 7.4 14V9.5H4v-1l2.6-2.3z" fill="currentColor"/></svg>',
  bin: '<svg viewBox="0 0 16 16" aria-hidden="true"><path d="M3 4.5h10M6.5 4.5V3h3v1.5M4.5 4.5l.6 8.5h5.8l.6-8.5M7 7v4M9 7v4" stroke="currentColor" stroke-width="1.4" fill="none" stroke-linecap="round" stroke-linejoin="round"/></svg>',
  snow: '<svg viewBox="0 0 16 16" aria-hidden="true"><path d="M8 1.5v13M2.4 4.75l11.2 6.5M2.4 11.25l11.2-6.5M6 2.8 8 4.5l2-1.7M6 13.2l2-1.7 2 1.7" stroke="currentColor" stroke-width="1.4" fill="none" stroke-linecap="round" stroke-linejoin="round"/></svg>',
  stack: '<svg viewBox="0 0 16 16" aria-hidden="true"><path d="M8 2 14 5 8 8 2 5z" fill="currentColor"/><path d="M2.5 8 8 11l5.5-3M2.5 11 8 14l5.5-3" stroke="currentColor" stroke-width="1.4" fill="none" stroke-linecap="round" stroke-linejoin="round"/></svg>',
  bell: '<svg class="obeya-bell" viewBox="0 0 20 20" aria-hidden="true"><path d="M5 14V9a5 5 0 0 1 10 0v5l1.5 1.5h-13zM8.5 17.5h3" stroke="currentColor" stroke-width="1.8" fill="none" stroke-linejoin="round" stroke-linecap="round"/></svg>',
  anchor: '<svg viewBox="0 0 16 16" aria-hidden="true"><circle cx="8" cy="3.5" r="1.6" stroke="currentColor" stroke-width="1.4" fill="none"/><path d="M8 5.1V14M5 8h6M2.8 10.2c.6 2.2 2.7 3.8 5.2 3.8s4.6-1.6 5.2-3.8" stroke="currentColor" stroke-width="1.4" fill="none" stroke-linecap="round"/></svg>',
  // Prioritize: a ticket's place on Milestones.
  prio: '<svg viewBox="0 0 16 16" aria-hidden="true"><path d="M5 13V3M5 3 2.5 5.5M5 3l2.5 2.5M11 3v10M11 13l-2.5-2.5M11 13l2.5-2.5" stroke="currentColor" stroke-width="1.5" fill="none" stroke-linecap="round" stroke-linejoin="round"/></svg>',
  // The tracker's mark beside the logbook, so it is clear where the
  // logbook comes from (decision D1). The factories' issues are on GitHub;
  // a factory on another tracker would show that tracker's mark.
  tracker: '<svg class="obeya-log-mark" viewBox="0 0 16 16" aria-hidden="true"><path fill="currentColor" d="M8 0C3.58 0 0 3.58 0 8c0 3.54 2.29 6.53 5.47 7.59.4.07.55-.17.55-.38 0-.19-.01-.82-.01-1.49-2.01.37-2.53-.49-2.69-.94-.09-.23-.48-.94-.82-1.13-.28-.15-.68-.52-.01-.53.63-.01 1.08.58 1.23.82.72 1.21 1.87.87 2.33.66.07-.52.28-.87.51-1.07-1.78-.2-3.64-.89-3.64-3.95 0-.87.31-1.59.82-2.15-.08-.2-.36-1.02.08-2.12 0 0 .67-.21 2.2.82.64-.18 1.32-.27 2-.27.68 0 1.36.09 2 .27 1.53-1.04 2.2-.82 2.2-.82.44 1.1.16 1.92.08 2.12.51.56.82 1.27.82 2.15 0 3.07-1.87 3.75-3.65 3.95.29.25.54.73.54 1.48 0 1.07-.01 1.93-.01 2.2 0 .21.15.46.55.38A8.013 8.013 0 0 0 16 8c0-4.42-3.58-8-8-8z"/></svg>',
};

/** A fresh node of a trusted icon. @param {string} svg @returns {Node} */
export function icon(svg) {
  const t = document.createElement("template");
  t.innerHTML = svg;
  return /** @type {Node} */ (t.content.firstChild);
}

/** OB-66's line, why as each number's title, text (LeftOutLine). @param {import("./obeya-types").LeftOutLine} l */
export const leftOutLine = (l) => l && html`<p class="obeya-no-comments">${l.says}${l.links.map((k, i) => [i ? ", " : "", html`<a class="obeya-ref-chip obeya-ticket" href=${k.href} title=${k.why}>${"#" + k.n}</a>`])}</p>`;
/** Placeholder rows while something loads. @param {number} rows @param {string} [cls] */
export const skeleton = (rows, cls) =>
  html`<div class=${"obeya-skel-wrap" + (cls ? " " + cls : "")} aria-busy="true" aria-label="Loading">${Array.from({ length: rows }, () => html`<div class="obeya-skel"></div>`)}</div>`;

/** The helper's face, from the shell's symbol. @param {string} cls */
export const face = (cls) => html`<svg class=${cls} viewBox="0 0 40 40" aria-hidden="true"><use href="#obeya-face"></use></svg>`;

/**
 * Markdown the one renderer made, escaped there, in an element; in a chat's
 * line, with a copy button on each code block.
 * @param {string} h @param {string} cls @param {boolean} [copies]
 */
export function md(h, cls, copies) {
  const e = document.createElement("div");
  e.className = cls;
  e.innerHTML = h;
  if (copies) for (const pre of e.querySelectorAll("pre")) pre.append(copier("obeya-code-copy", "Copy this code", () => (pre.querySelector("code") || pre).textContent || ""));
  return e;
}

/** A stage-coloured bar of counts. @param {{ segs: [string, number][], cls?: string }} p */
export const Mini = (p) => html`<span class=${() => "obeya-mini" + (p.cls ? " " + p.cls : "")} aria-hidden="true">${() =>
  p.segs.filter(([, n]) => n).map(([cls, n]) => html`<i class=${cls} ref=${(/** @type {HTMLElement} */ i) => i.style.setProperty("--obeya-n", String(n))}></i>`)}</span>`;

/** An epic's number wears a stack, so a group never reads as one ticket. @param {number} n @param {string} [cls] */
export const epicId = (n, cls) =>
  html`<span class=${(cls || "obeya-id") + " obeya-epic-id"} title=${"Epic #" + n + ", a group of tickets"}>${icon(ICON.stack)}${"#" + n}</span>`;

/** A ticket's number, or its epic's. @param {number} n @param {boolean} epic @param {string} [cls] */
export const num = (n, epic, cls) => (epic ? epicId(n, cls) : html`<span class=${cls || "obeya-id"}>${"#" + n}</span>`);

/**
 * A press inside a row that is itself a button: a span with the button's
 * role and keys.
 * @param {string} cls @param {string} label @param {() => void} fn @param {unknown} content @param {string} [title] @param {string} [pressed]
 */
export function inner(cls, label, fn, content, title, pressed) {
  /** @param {Event} e */
  const go = (e) => { e.stopPropagation(); e.preventDefault(); fn(); };
  return html`<span class=${cls} role="button" aria-label=${label} aria-pressed=${pressed} title=${title} tabindex="0" onClick=${go}
    onKeyDown=${(/** @type {KeyboardEvent} */ e) => { if (e.key === "Enter" || e.key === " ") go(e); }}>${content}</span>`;
}

/** A ticket's stages in a line, drawn the same in the chat and in the ticket view. @param {{ key: string, name: string, mark: string, small: string }[]} stages */
export const line = (stages) => html`<div class="obeya-line">${stages.map((x) =>
  html`<div class=${"obeya-sn obeya-" + x.key + " obeya-" + x.mark}><span class="obeya-ring">${x.mark === "done" ? "✓" : x.mark === "stop" ? "!" : ""}</span><b>${x.name}</b><small>${x.small || " "}</small></div>`)}</div>`;

/** The band a frozen ticket shows (D6). @param {number} n @param {string} word "planned", "built" or "epic" @param {string} where where to ask @param {() => void} session opens View session */
export const frozen = (n, word, where, session) =>
  html`<div class="obeya-frozen">${icon(ICON.snow)}<p><b>${"#" + n + " is frozen while " + (word === "epic" ? "its epic is being worked on." : word === "planned" ? "its blueprint is drawn." : "it is being " + word + ".")}</b>${" It cannot be paused or held until the work is done. Ask " + where + " how it is going; a change you ask for is kept and answered when the work is done."}</p>${word === "epic" ? null : html`<button class="obeya-btn obeya-session-btn" type="button"
    onClick=${press(session)}>View session</button>`}</div>`;

/** Debug output, the last of a ticket's presses (D17): it opens its dialog. @param {() => void} open */
export const debugPress = (open) => html`<button class="obeya-btn obeya-debug-btn" type="button"
  onClick=${press(open)}>Debug output</button>`;

/**
 * The head every view in the sheet has: a title, a line under it, the
 * close button.
 * @param {unknown} title @param {unknown} meta @param {() => void} close @param {unknown} [extra] put before the close button
 */
export const head = (title, meta, close, extra) =>
  html`<div class="obeya-sheet-head"><div><h2 id="obeya-sheet-title">${title}</h2><div class="obeya-sheet-meta">${meta}</div></div>${extra}<button class="obeya-close" type="button" aria-label="Close" onClick=${press(close)}>×</button></div>`;

/** The foot of a view in the sheet. @param {unknown[]} parts */
export const foot = (...parts) => html`<div class="obeya-sheet-foot">${parts}</div>`;

/** A file's icon and caption. @param {string} name @param {number} size @param {boolean} [done] */
export const attachment = (name, size, done = true) => html`<span class="obeya-att-ic">${(name.split(".").pop() || "file").slice(0, 4).toUpperCase()}</span><span class="obeya-att-cap"><b>${name}</b><small>${done ? sizeOf(size) : "Uploading…"}</small></span>`;
