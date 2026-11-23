// Draws the logbook column: its head with the tracker's mark, the way to
// the issue and the press that hides the column; then the issue's state and
// who opened it, its text as a document and its comments on a timeline.
// With comments below, a long text is held to half the column, with a
// press to read it all, so the comments stay in sight.
import { Errored, Loading, html, latest, onCleanup, untrack } from "./kit/vendor/solid.js";
import { usePage } from "./obeya-page.state.js";
import { view } from "./obeya-data.render.js";
import { viewOf } from "./obeya-answers.js";
import { ICON, icon, md, part, press, skeleton, useModel, viewOn } from "./obeya-parts.render.js";
import { DOWN } from "./obeya-text.js";
import { logOf, model } from "./obeya-log.model.js";

/** Where this browser keeps the preview folded away (D42). */
const FOLDED = "obeya-preview-folded";
const OUT = '<svg viewBox="0 0 16 16" aria-hidden="true"><path d="M9 2.5h4.5V7M13.5 2.5 7.5 8.5M12 9.5v3.5a.5.5 0 0 1-.5.5h-8a.5.5 0 0 1-.5-.5v-8a.5.5 0 0 1 .5-.5H7" stroke="currentColor" stroke-width="1.5" fill="none" stroke-linecap="round" stroke-linejoin="round"/></svg>';
const MORE = "Show the whole ticket";

export const mount = viewOn((props, ctx) => {
  const { emit } = ctx;
  const page = usePage();
  /** The ticket whose logbook shows, or null when there is none or it is hidden. */
  const which = part(() => (page.state.logHidden ? null : logOf(page.state)));

  /** @param {any} x */
  const head = (x) => html`<div class="obeya-log-head"><h2>${icon(ICON.tracker)}Logbook</h2>${x.url
    ? html`<a class="obeya-gh" href=${x.url} target="_blank" rel="noopener noreferrer">${icon(OUT)}${"Open issue #" + x.n}</a>` : null}<button class="obeya-act obeya-log-hide" type="button"
      title="Hide the logbook" aria-label="Hide the logbook" onClick=${press(() => emit("hide"))}>×</button></div>`;

  /**
   * The issue's text, held to half the column when comments follow, unless
   * it fits there anyway.
   * @param {string} h @param {boolean} held
   */
  const text = (h, held) => {
    const t = md(h, "obeya-log-text obeya-sheet-text obeya-md" + (held ? " obeya-held" : ""));
    if (!held) return t;
    const more = /** @type {HTMLElement} */ (html`<button class="obeya-log-more" type="button" aria-expanded="false" onClick=${press((e) => {
      const b = /** @type {HTMLElement} */ (e.currentTarget), on = t.classList.toggle("obeya-held");
      b.textContent = on ? MORE : "Show less";
      b.setAttribute("aria-expanded", String(!on));
    })}>${MORE}</button>`);
    requestAnimationFrame(() => { if (t.scrollHeight <= t.clientHeight + 1) { t.classList.remove("obeya-held"); more.remove(); } });
    return [t, more];
  };

  /** @param {any} c */
  const comment = (c) => c.closed ? html`<li class="obeya-log-ev obeya-log-closed"><span class=${"obeya-av" + (c.bot ? " obeya-factory" : "")}>${c.who.slice(0, 1).toUpperCase()}</span><div class="obeya-log-ev-head"><b>${c.who}</b>${" closed this" + (c.as ? " as " + c.as : "") + " " + c.at}</div>${c.dup
    ? html`<div class="obeya-log-ev-text obeya-log-dup">Duplicate of <a class="obeya-ref-chip obeya-ticket" href=${c.dup.href}>${"#" + c.dup.n}</a></div>` : null}</li>` : html`<li class="obeya-log-ev"><span class=${"obeya-av" + (c.bot ? " obeya-factory" : "")}>${c.who.slice(0, 1).toUpperCase()}</span><div class="obeya-log-ev-head"><b>${c.who}</b>${" " + (c.bot ? "the factory, " : "") + "commented " + c.at}</div>${md(c.html, "obeya-log-ev-text obeya-md")}</li>`;

  /**
   * The preview of the ticket's pull request, scaled to the column: a
   * picture to look at, locked, with its address under it. A press on it
   * or on Enlarge opens the dialog, where the app can be used (D42).
   * @param {number} n @param {{ url: string, host: string }} p
   */
  const preview = (n, p) => {
    const big = press(() => { import("./obeya-preview.js").then((m) => m.openPreview(p.url, n)); });
    // The heading folds the picture up and unfolds it down; this browser
    // keeps the choice, one for every ticket (D42).
    let folded = false;
    try { folded = window.localStorage.getItem(FOLDED) === "1"; } catch (_) { /* open */ }
    const fold = (/** @type {Event} */ e) => {
      const b = /** @type {HTMLElement} */ (e.currentTarget), pv = /** @type {HTMLElement} */ (b.closest(".obeya-log-pv"));
      folded = !folded;
      pv.classList.toggle("obeya-folded", folded);
      b.setAttribute("aria-expanded", String(!folded));
      /** @type {HTMLElement} */ (pv.querySelector(".obeya-log-pv-body")).toggleAttribute("inert", folded);
      try { if (folded) window.localStorage.setItem(FOLDED, "1"); else window.localStorage.removeItem(FOLDED); } catch (_) { /* kept for this page only */ }
    };
    return html`<section class=${"obeya-log-pv" + (folded ? " obeya-folded" : "")} aria-label=${"Preview of #" + n}><div class="obeya-log-pv-head"><h3><button class="obeya-log-pv-fold" type="button" aria-expanded=${String(!folded)} aria-controls="obeya-log-pv-body" onClick=${fold}>Preview</button></h3><button class="obeya-log-pv-big" type="button"
    onClick=${big}>Enlarge</button></div><div class="obeya-log-pv-body" id="obeya-log-pv-body" inert=${folded}><div><div class="obeya-log-pv-wrap"><div class="obeya-pv-stage obeya-log-pv-stage" ref=${(/** @type {HTMLElement} */ st) => {
      /** @type {ResizeObserver | null} */
      let w = null, gone = false;
      onCleanup(() => { gone = true; if (w) w.disconnect(); });
      import("./obeya-preview.js").then((m) => { if (!gone) w = m.scaled(st, p.url, p.host, true); });
    }}></div><button class="obeya-log-pv-over" type="button" aria-label=${"Enlarge the preview of #" + n} onClick=${big}></button></div><p class="obeya-log-pv-url">${p.url}</p></div></div></section>`;
  };
  /**
   * Ticket `n`'s logbook, from industry's view of it, under a boundary of
   * its own: placeholders until the view is read, and a view that could
   * not be read says so.
   * @param {number} n
   */
  const one = (n) => {
    const v = view(n);
    const mv = useModel((s, p, now) => model({ ...s, ...viewOf(latest(() => v.data()), n) }, p, now), props);
    // The parts drawn again only when they change, so the clock moving the
    // comments' ages leaves the text, and whether it is held, as it is.
    const top = part(() => { const x = mv(); return { n: x.n, url: x.url }; });
    const meta = part(() => { const x = mv(); return x.loading ? (x.down ? { down: true } : null) : { pill: x.pill, says: x.says, by: x.by, at: x.at, labels: x.labels }; });
    const body = part(() => { const x = mv(); return x.loading ? null : { html: x.html, held: x.comments.length > 0 }; });
    const said = part(() => { const x = mv(); return x.loading ? null : x.comments; });
    const pv = part(() => { const x = mv(); return x.loading || !x.preview ? null : { url: x.preview.url, host: x.preview.host }; });
    /** @param {boolean} down */
    const waiting = (down) => {
      const m = useModel((s, p, now) => model({ ...s, view: null, down }, p, now), props);
      return html`${() => head(m())}<div class="obeya-log-body">${down ? html`<p class="obeya-no-comments">${DOWN}</p>` : skeleton(5)}</div>`;
    };
    return html`<${Errored} fallback=${() => waiting(true)}><${Loading} fallback=${() => waiting(false)}>${() => head(top())}<div class="obeya-log-body">${() => {
      const x = /** @type {any} */ (meta());
      if (x && x.down) return html`<p class="obeya-no-comments">${DOWN}</p>`;
      return x ? html`<div class="obeya-log-meta"><span class="obeya-pill" data-obeya-state=${x.pill}>${x.says}</span><span>${x.by ? html`<b>${x.by}</b>` : null}${" opened this" + (x.at ? " " + x.at : "")}</span></div>${x.labels.length
        ? html`<ul class="obeya-log-labels" aria-label="Labels">${x.labels.map((/** @type {string} */ l) => html`<li class="obeya-log-label">${l}</li>`)}</ul>` : null}` : skeleton(5);
    }}${() => { const b = body(); return b ? text(b.html, b.held) : null; }}${() => {
      const c = said();
      return !c ? null : c.length ? html`<ol class="obeya-log-tl">${c.map(comment)}</ol>` : html`<p class="obeya-no-comments">No comments yet.</p>`;
    }}</div>${() => { const p = /** @type {any} */ (pv()); return p ? preview(n, p) : null; }}<//><//>`;
  };
  return html`${() => { const n = which(); return untrack(() => (n ? one(n) : null)); }}`;
});
