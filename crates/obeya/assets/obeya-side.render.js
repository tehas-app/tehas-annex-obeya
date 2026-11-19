// Draws the side: Needs you, then the chats or the recent tickets. Rows are
// kept by what they show, so a row that did not change is not drawn again.
import { For, createRenderEffect, html } from "./kit/vendor/solid.js";
import { ICON, icon, inner, num, press, useModel, viewOn } from "./obeya-parts.render.js";
import { DOWN } from "./obeya-text.js";
import { model } from "./obeya-side.model.js";

/** @typedef {ReturnType<typeof model>} M */

export const mount = viewOn((props, ctx, host) => {
  const { emit } = ctx;
  const m = useModel(model, props);
  /** A list's rows, each drawn once for what it shows. @template T @param {() => T[]} rows @param {(r: T) => unknown} draw */
  const rows = (rows, draw) => html`<${For} each=${rows} keyed=${(/** @type {T} */ r) => JSON.stringify(r)}>${(/** @type {() => T} */ r) => draw(r())}<//>`;
  /** @param {number} n @param {string} kind */
  const all = (n, kind) => (n > 7 ? html`<button class="obeya-all" type="button" onClick=${press(() => emit("list", { kind }))}>${"View all " + n}</button>` : null);
  /** @param {M["needs"][number]} x */
  const need = (x) => x.cid
    ? html`<button class="obeya-row obeya-remind obeya-k-left obeya-nudge" type="button" onClick=${press(() => emit("open-chat", { cid: x.cid }))}>${icon(ICON.bell)}<span class="obeya-t">${x.text}<span class="obeya-sub">${x.sub}</span></span></button>`
    : html`<button class=${"obeya-row obeya-listed obeya-k-" + x.kind} type="button" aria-current=${String(x.current)} title=${x.text} onClick=${press(() => emit("open-ticket", { n: x.n }))}><span class="obeya-id">${"#" + x.n}</span><span class="obeya-t">${x.text}</span></button>`;
  /** @param {M["chats"][number]} c */
  const chat = (c) => html`<button class=${"obeya-row obeya-listed " + c.cls + (c.unread ? " obeya-unread" : "")} type="button" aria-current=${String(c.current)}
      title=${c.busy ? "Working on it" : c.unread ? "New: " + c.unread : c.state} onClick=${press(() => emit("open-chat", { cid: c.cid }))}>${c.n
      ? num(c.n, c.epic) : html`<span class="obeya-id obeya-chip">${c.chip}</span>`}<span class="obeya-t">${c.title}</span>${c.busy
      ? html`<span class="obeya-spin"></span>` : html`<span class="obeya-m">${c.m}</span>`}${c.own ? [
      inner("obeya-pin" + (c.pinned ? " obeya-on" : ""), (c.pinned ? "Unpin " : "Pin ") + c.name, () => emit("pin", { cid: c.cid, on: !c.pinned, from: true }),
        icon(ICON.pin), c.pinned ? "Unpin from the top" : "Pin to the top", String(c.pinned)),
      inner("obeya-x", "Remove " + c.name, () => emit("remove", { cid: c.cid }), "×", "Remove this chat"),
    ] : null}</button>`;
  /** @param {M["recent"][number]} t */
  const recent = (t) => html`<button class=${"obeya-row obeya-listed obeya-s-" + t.stage} type="button" aria-current=${String(t.current)} title=${t.title + ", " + t.words + "."}
      onClick=${press(() => emit("open-ticket", { n: t.n }))}><span class="obeya-id">${"#" + t.n}</span><span class="obeya-t">${t.title}</span><span class="obeya-m">${t.m}</span></button>`;
  /** @param {boolean} tickets */
  const on = (tickets) => () => (m().tab === "tickets") === tickets;
  /** @param {string} id @param {boolean} tickets @param {unknown} body */
  const pane = (id, tickets, body) => html`<div class=${() => "obeya-pane" + (on(tickets)() ? "" : " obeya-off")} id=${id} role="tabpanel"
      aria-hidden=${() => (on(tickets)() ? null : "true")} inert=${() => !on(tickets)()}>${body}</div>`;
  /** @param {string} pane @param {boolean} tickets @param {string} label */
  const tab = (pane, tickets, label) => html`<button type="button" role="tab" data-obeya-pane=${pane} aria-selected=${() => String(on(tickets)())}
      onClick=${press(() => emit("tab", { tab: tickets ? "tickets" : "chats" }))}>${label}</button>`;
  // The side's own marks, which its stylesheet reads.
  createRenderEffect(() => [m().nudge, m().needsN], ([nudge, n]) => { host.dataset.obeyaNudge = String(nudge); host.dataset.obeyaNeeds = String(n); });
  return html`<button class="obeya-newchat" id="obeya-newchat" type="button" onClick=${press(() => emit("new-chat"))}><span>+</span> New chat</button>
    <section class=${() => "obeya-needs" + (m().needsN ? "" : " obeya-clear")} id="obeya-needs" aria-labelledby="obeya-needs-h">
      <h2 class="obeya-needs-head" id="obeya-needs-h">Needs you <span class="obeya-count" id="obeya-attn-n" data-obeya-n=${() => String(m().needsN)}>${() => String(m().needsN)}</span></h2>
      <div id="obeya-attn">${() => (m().needsN ? null : html`<p class="obeya-empty">Nothing needs you right now.</p>`)}${rows(() => m().needs, need)}${() => all(m().needsN, "needs")}</div>
    </section>
    <div class="obeya-seg" role="tablist" aria-label="Show">${tab("obeya-chats", false, "Chats")}${tab("obeya-epics", true, "Tickets")}</div>
    <div class="obeya-panes">${pane("obeya-chats", false, [rows(() => m().chats, chat), () => all(m().chatsN, "chats")])}${pane("obeya-epics", true, [
      () => (m().down ? html`<p class="obeya-empty">${DOWN}</p>` : m().recentN ? null : html`<p class="obeya-empty">Tickets you open show here, so you can get back to them.</p>`),
      rows(() => (m().down ? [] : m().recent), recent), () => (m().down ? null : all(m().recentN, "recent"))])}</div>`;
});
