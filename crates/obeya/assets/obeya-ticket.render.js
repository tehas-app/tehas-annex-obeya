// Draws the ticket view: placeholders first, then its sections.
import { Errored, Loading, createEffect, html, isPending, latest, untrack } from "./kit/vendor/solid.js";
import { usePage } from "./obeya-page.state.js";
import { view } from "./obeya-data.render.js";
import { viewOf } from "./obeya-answers.js";
import { debugPress, epicId, foot, frozen, head, icon, line, md, num, part as memo, press, pressing, skeleton, useModel, viewOn } from "./obeya-parts.render.js";
import { PRIO } from "./obeya-prioritize.js";
import { isWizard } from "./obeya-chat-words.js";
import { DOWN, asks, closing } from "./obeya-text.js";
import { model } from "./obeya-ticket.model.js";
import { FIRST, fitRow, ofKinds, rest } from "./obeya-fit.js";
/** @import { ProgressPart, TicketAct, TicketModel, TicketShown } from "./obeya-types" */

const OUT = '<svg viewBox="0 0 16 16" aria-hidden="true"><path d="M9 2.5h4.5V7M13.5 2.5 7.5 8.5M12 9.5v3.5a.5.5 0 0 1-.5.5h-8a.5.5 0 0 1-.5-.5v-8a.5.5 0 0 1 .5-.5H7" stroke="currentColor" stroke-width="1.5" fill="none" stroke-linecap="round" stroke-linejoin="round"/></svg>';

/** One part of a progress row, as industry's progress gives it. @param {ProgressPart} p */
function part(p) {
  const inside = p.kind === "what" ? html`<span class="obeya-what">${p.text}</span>`
    : p.kind === "value" ? [p.pre || "", html`<b>${String(p.value)}</b>`, p.post || ""]
    : p.kind === "link" ? [p.pre || "", html`<a href=${p.href} target="_blank" rel="noopener noreferrer">${p.text}</a>`, p.post || ""]
    : p.kind === "issues" ? [p.pre || "", (p.issues || []).map((n) => "#" + n).join(", ") + (p.more ? " and " + p.more + " more" : "")]
    : p.kind === "tokens" ? [html`<b>${String(p.count)}</b>`, " tokens"]
    : p.kind === "round" ? ["round ", html`<b>${p.at + " of " + p.limit}</b>`]
    : p.kind === "took" ? [p.pre || "", html`<b>${Math.max(1, Math.round(Number(p.seconds) / 60)) + " min"}</b>`]
    : p.kind === "since" ? [p.pre || "", html`<b>${p.minutes + " min"}</b>`]
    : (p.pre || "") + (p.text || "");
  return html`<span>${inside}</span>`;
}

/** The box under the stages: what is happening now, in industry's parts. @param {NonNullable<TicketShown["detail"]>} d */
const detail = (d) => html`<div class=${"obeya-detail obeya-" + d.tone}>${d.rows.map((row) => html`<div class="obeya-dl">${row.map(part)}</div>`)}${d.ticks
  ? html`<div class="obeya-ticks">${Array.from({ length: d.ticks.total }, (_, k) => { const i = k + 1, at = /** @type {{ at: number }} */ (d.ticks).at; return html`<i class=${i < at ? "obeya-d" : i === at ? "obeya-n" : ""}></i>`; })}</div>` : null}</div>`;

/** @param {string} href @param {string} cls @param {unknown} body */
const out = (href, cls, body) => html`<a class=${cls} href=${href} target="_blank" rel="noopener noreferrer">${body}</a>`;

export const mount = viewOn((props, ctx, host) => {
  const { emit } = ctx;
  const m = useModel(model, props);
  const page = usePage();
  /** The filed ticket the view shows, or null for a draft or no view. */
  const which = memo(() => {
    const s = page.state, c = s.cur.chat;
    return s.sheet && s.sheet.kind === "ticket" ? (c ? (isWizard(c) ? c.filed : c.ticket) : s.cur.n) || null : null;
  });
  const close = () => emit("close");
  /** @param {string} cls @param {string} text @param {(e: MouseEvent) => void} fn @param {{ disabled?: boolean, busy?: boolean, title?: string | null }} [o] */
  const btn = (cls, text, fn, o = {}) => html`<button class=${cls} type="button" disabled=${!!(o.disabled || o.busy)} aria-busy=${o.busy ? "true" : null} title=${o.title || null} onClick=${fn}>${text}</button>`;
  /** @param {string} title @param {unknown} node */
  const sec = (title, node, cls = "") => html`<section class=${"obeya-sheet-sec" + (cls ? " " + cls : "")}><h3>${title}</h3>${node}</section>`;
  /** @param {TicketModel} x */
  const draw = (x) => {
    if (!x.open) return null;
    const title = html`<span>${x.n ? num(x.n, x.epic, "obeya-num") : null}${x.title}</span>`;
    if (x.loading) {
      return [head(title, x.down ? null : "Reading the ticket…", close),
        html`<div class="obeya-sheet-body">${x.down ? html`<p class="obeya-no-comments">${DOWN}</p>` : skeleton(3)}${skeleton(5)}</div>`];
    }
    const meta = html`<span><span class=${"obeya-tag " + (x.draft ? x.kind[1] : x.epic ? "obeya-k-epic" : "obeya-k-ticket")}>${x.draft ? x.kind[0] : x.epic ? "Epic" : "Ticket"}</span>${" "}<span class="obeya-pill"
      data-obeya-state=${x.draft ? "wait" : x.pill}>${x.draft ? "draft, not filed yet" : x.says}</span>${x.draft || x.author
      ? html`<span>${x.draft ? " written by " : " opened by "}<span class="obeya-mention">${"@" + (x.draft ? x.login : x.author)}</span></span>` : null}</span>`;
    const text = sec("Ticket", md(x.html, "obeya-sheet-text obeya-md"));
    if (x.draft) {
      return [head(title, meta, close), html`<div class="obeya-sheet-body">${text}${x.subs ? sec("Sub-tickets, filed with it", html`<div class="obeya-parts-list">${x.subs.map((s, i) =>
          html`<div class="obeya-row obeya-k-wizard"><span class="obeya-dot"></span><span class="obeya-num">${String(i + 1)}</span><span class="obeya-t">${s.title}</span><span class="obeya-m">${s.on ? "draft" : "left out"}</span></div>`)}</div>`) : null}${sec("Comments",
          html`<p class="obeya-no-comments">No comments yet. People can comment once it is filed.</p>`)}</div>`,
        foot(html`<span class="obeya-off">${"Not filed yet. Only @" + x.login + " sees this draft." + (x.shaped ? " " + x.shaped + ", so it is filed from its card in the chat." : "")}</span>`, btn("obeya-btn", "Change it in the chat", press(() => emit("change"))),
          x.file ? btn("obeya-btn obeya-primary", x.file, pressing(() => emit("file", { seq: x.seq })), { busy: x.busy, disabled: !x.can }) : null)];
    }
    // The presses, as one compact row under the progress (no heading).
    const actions = !x.actions ? null : (() => {
      const url = x.tryIt && x.tryIt.url;
      /** @param {TicketAct} a */
      const act = (a) => btn("obeya-btn" + (a.primary ? " obeya-primary" : ""), a.label, (asks(a) ? press : pressing)(() => emit("act", { n: x.n, action: closing(a) ? { kind: a.kind, reasons: a.reasons } : { kind: a.kind } })), { disabled: !a.enabled, busy: a.busy, title: a.why });
      const row = [
        x.inRelease ? html`<button class="obeya-btn obeya-prio-btn" type="button" onClick=${press(() => emit("prioritize", { n: x.n, epic: !!x.epic }))}>${icon(PRIO)}Prioritize</button>` : null,
        ofKinds(x.actions, FIRST).map(act),
        x.release && x.ships ? html`<span class="obeya-t-rel-l">Ships with epic ${epicId(x.ships.epic)}${" in " + x.ships.in}</span>` : x.release ? html`<label class="obeya-t-rel-l">Release <select class="obeya-t-rel" aria-label=${"Release of #" + x.n} disabled=${x.moving} aria-busy=${x.moving ? "true" : null}
          onChange=${(/** @type {Event} */ e) => emit("move", { n: x.n, epic: !!x.epic, to: /** @type {HTMLSelectElement} */ (e.currentTarget).value, at: -1 })}>${x.releases.map((r) =>
            html`<option value=${r.slot} selected=${r.slot === x.release}>${r.label}</option>`)}</select></label>` : null,
        url ? html`<button class="obeya-btn obeya-try" type="button" onClick=${press(() => { import("./obeya-preview.js").then((m) => m.openPreview(url, x.n)); })}>Open preview</button>` : null,
        x.pr ? out(x.pr, "obeya-btn", "Open the pull request") : null,
        (x.question || []).map((q) => btn("obeya-btn obeya-primary", q.label, pressing(() => emit("act", { n: x.n, action: { kind: "answer", choice: q.choice } })), { disabled: q.sent || !!q.why, busy: q.busy, title: q.why })),
        rest(x.actions).map(act),
        x.debug ? debugPress(() => emit("debug", { n: x.n })) : null,
      ];
      const empty = !x.actions.length && !(x.question || []).length && !x.pr && !x.tryIt && !x.inRelease && !x.release && !x.debug;
      return [x.frozen ? frozen(x.n, x.frozen, "in its chat", () => emit("session", { n: x.n })) : null, x.stale ? html`<p class="obeya-pending">${x.stale}</p>` : null,
        x.pulls ? html`<p class="obeya-pending">${x.pulls}</p>` : null, empty ? null : html`<div class="obeya-t-actions obeya-in-sheet" role="group" aria-label="Actions" ref=${fitRow}>${row}</div>`];
    })();
    const gh = out(x.url, "obeya-gh", [icon(OUT), "Open issue #" + x.n]);
    // The progress and the presses belong to the view's head, which never
    // scrolls: only the text and the comments below them do.
    const pin = x.stages || actions ? html`<section class="obeya-sheet-pin" aria-label="Progress and actions">${x.stages
      ? html`<div class="obeya-progress"><div class="obeya-progress-in obeya-compact">${line(x.stages)}</div>${x.detail && x.detail.rows.length
        ? html`<details class="obeya-pin-more"><summary>Details</summary>${detail(x.detail)}</details>` : null}</div>` : null}${actions}</section>` : null;
    return [head(title, meta, close), pin, html`<div class="obeya-sheet-body">${text}${x.ask
      ? sec("A question from the millwright", html`<div class="obeya-t-actions obeya-in-sheet"><p class="obeya-ask">${"The millwright asks: " + x.ask.question}</p>${x.ask.options.map((o) =>
          btn("obeya-btn", o, press(() => emit("answer", { n: x.n, text: o }))))}</div>`) : null}${x.parts.length
      ? sec(x.epic ? "Pieces" : "Sub-tickets", html`<div class="obeya-parts-list">${x.parts.map((p) => html`<button class=${"obeya-row obeya-s-" + p.stage} type="button" onClick=${press(() => emit("open-ticket", { n: p.n }))}><span class="obeya-dot"></span><span class="obeya-num">${"#" + p.n}</span><span class="obeya-t">${p.title}</span><span class="obeya-m">${p.words}</span></button>`)}</div>`) : null}${x.acts.length
      ? sec("The millwright", html`<ul class="obeya-acts">${x.acts.map((a) => html`<li>${a}</li>`)}</ul>`) : null}${sec("Comments" + (x.comments.length ? " (" + x.comments.length + ")" : ""),
        html`<div class="obeya-comments">${x.comments.length ? null : html`<p class="obeya-no-comments">No comments yet.</p>`}${x.comments.map((c) =>
          html`<div class="obeya-comment"><span class=${"obeya-av" + (c.bot ? " obeya-factory" : "")}>${c.who.slice(0, 1).toUpperCase()}</span><div class="obeya-comment-box"><div class="obeya-comment-head"><b>${c.who}</b><span>${c.at}</span></div>${md(c.html, "obeya-comment-text obeya-md")}</div></div>`)}</div>`)}</div>`,
      foot(gh, btn("obeya-btn", "Close", press(close)))];
  };
  /**
   * Ticket `n` with industry's view of it, under a boundary of its own for
   * each ticket: placeholders until its view is read, and a view that
   * could not be asked at all is one that cannot be read now.
   * @param {number} n
   */
  const one = (n) => {
    const v = view(n);
    // Asked again after a press or a change: the view says it is busy.
    createEffect(() => isPending(() => v.data()), (busy) => { host.setAttribute("aria-busy", String(busy)); });
    const mv = useModel((s, p, now) => model({ ...s, ...viewOf(latest(() => v.data()), n) }, p, now), props);
    const title = () => { const c = page.state.cur.chat; return (c && c.title) || "#" + n; };
    return html`<${Errored} fallback=${() => { const dm = useModel((s, p, now) => model({ ...s, view: null, down: true }, p, now), props); return () => draw(dm()); }}><${Loading} fallback=${() => draw({ open: true, n, epic: false, title: title(), loading: true, down: false })}>${() => draw(mv())}<//><//>`;
  };
  return html`${() => { const n = which(); return untrack(() => (n ? one(n) : html`${() => draw(m())}`)); }}`;
});
