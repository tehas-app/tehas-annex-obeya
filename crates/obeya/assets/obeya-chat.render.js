// Draws the chat. Each line is kept for what it shows and drawn again only
// when it changes, so a press in one line never redraws the others.
// Markdown arrives rendered and escaped. A new line from the helper or the
// factory in the chat in view is also said in a polite live region. The
// draft card loads the first time one is drawn. The message box, an island
// of its own, stays where the page put it.
import { Errored, For, Loading, createEffect, createSignal, html, latest, untrack } from "./kit/vendor/solid.js";
import { ICON, attachment, debugPress, epicId, face, frozen, icon, input, line, md, num, part, press, pressing, skeleton, useModel, viewOn } from "./obeya-parts.render.js";
import { usePage } from "./obeya-page.state.js";
import { busy, copier, copy } from "./obeya-kit.js";
import { isEpic, isWizard } from "./obeya-chat-words.js";
import { DOWN, NOT_HERE, NOT_HERE_HEADING, asks, closing } from "./obeya-text.js";
import { model, presses as pressesOf, progress as progressOf } from "./obeya-chat.model.js";
import { view } from "./obeya-data.render.js";
import { viewOf } from "./obeya-answers.js";
import { FIRST, fitRow, ofKinds, rest } from "./obeya-fit.js";
// The box is defined once the chat is drawn, so it is drawn once, where the
// chat keeps it.
import "./obeya-composer.js";
/** @import { Act, Hello, Item, LineView, Progress, Row, Topic } from "./obeya-types" */

const STARTS = [["obeya-s-plan", '<svg viewBox="0 0 20 20" aria-hidden="true"><path d="M10 4v12M4 10h12" stroke="currentColor" stroke-width="2.2" stroke-linecap="round"/></svg>', "Start a new ticket", "Describe an idea or a problem; it is written up with you."],
  ["obeya-s-stop", ICON.bell, "What needs me?", "Decisions and approvals waiting for you."],
  ["obeya-s-build", '<svg viewBox="0 0 20 20" aria-hidden="true"><path d="M5 17V3.5M5 4h9l-2 3.5 2 3.5H5" stroke="currentColor" stroke-width="1.8" fill="none" stroke-linejoin="round" stroke-linecap="round"/></svg>', "", "How far the next release has come."]];


export const mount = viewOn((props, ctx, host) => {
  const { emit } = ctx;
  const m = useModel(model, props);
  const composer = ctx.first.filter((n) => n.nodeName === "OBEYA-COMPOSER");
  const [drafts, setDrafts] = createSignal(/** @type {typeof import("./obeya-draft.render.js") | null} */ (null));
  const [edits, setEdits] = createSignal(/** @type {typeof import("./obeya-edit.render.js") | null} */ (null));
  const [said, setSaid] = createSignal("");
  /** @type {HTMLElement | null} */
  let stream = null;
  let near = true;

  /** The greeting of a new chat: the person by login, what needs them, and the ways to start. @param {Hello} h */
  const hello = (h) => html`<div class="obeya-hello">${face("obeya-hello-face")}<h1>${h.greet + ", "}<span class="obeya-mention">${"@" + h.login}</span><span class="obeya-period">.</span></h1><p>${h.says}</p>
    <div class="obeya-starts">${STARTS.filter((x) => x[2] || h.release).map(([cls, ic, title, sub]) => html`<button class=${"obeya-start " + cls} type="button" onClick=${press(() => emit("start", { text: title || h.release }))}><span class="obeya-ic">${icon(ic)}</span><b>${title || h.release}</b><small>${sub}</small></button>`)}</div></div>`;

  /**
   * The header: the title on its own line, the filed ticket's id leading
   * it, and the chat's presses as icons in the window's corner; under it
   * the chat's kind, and the helper's name and id to copy.
   * @param {Topic | undefined} t @param {string} mode
   */
  const topic = (t, mode) => {
    if (!t) {
      return [html`<div class="obeya-topic-top"><h2 class="obeya-topic-title">${mode === "missing" ? NOT_HERE_HEADING : "New chat"}</h2></div>`,
        html`<div class="obeya-topic-what">${mode === "missing" ? null : html`<span class="obeya-tag obeya-k-wizard">New</span>`}</div>`];
    }
    const what = isWizard(t)
      ? [html`<span class="obeya-tag obeya-k-wizard">New</span>`, html`<small>${t.when}</small>`]
      : html`<span class=${"obeya-tag obeya-k-" + t.kind}>${isEpic(t) ? "Epic" : "Ticket"}</span>`;
    const title = [t.n ? [num(t.n, t.epic, "obeya-num"), " "] : null, t.title];
    const ref = t.helper + "#" + t.cid;
    /** A press in the corner, named on hover. @param {string} cls @param {string} label @param {string} svg @param {() => void} fn @param {string} [name] */
    const corner = (cls, label, svg, fn, name = label) => html`<button class=${"obeya-act " + cls} type="button" title=${name} aria-label=${label} onClick=${press(fn)}>${icon(svg)}</button>`;
    return [
      html`<div class="obeya-topic-top"><h2 class="obeya-topic-title">${t.open
        ? html`<button class="obeya-topic-open" type="button" title=${t.opens} onClick=${press(() => emit("view-ticket"))}>${title}</button>` : title}</h2>${t.logShow
        ? corner("obeya-log-show", "Show the logbook", ICON.tracker, () => emit("log-show")) : null}${t.prio
        ? corner("obeya-prio", "Prioritize #" + t.prio, ICON.prio, () => emit("prioritize", { n: t.prio }), "Prioritize #" + t.prio + " in Milestones") : null}${t.own ? [
        html`<button class=${"obeya-act" + (t.pinned ? " obeya-on" : "")} type="button" title=${t.pinned ? "Unpin" : "Pin to top"} aria-label=${t.pinned ? "Unpin" : "Pin to top"} aria-pressed=${String(t.pinned)}
          aria-busy=${t.busyPin ? "true" : null} disabled=${t.busyPin} onClick=${press(() => emit("pin", { cid: t.cid, on: !t.pinned }))}>${icon(ICON.pin)}<span class="obeya-al">${t.pinned ? "Unpin" : "Pin to top"}</span></button>`,
        html`<button class="obeya-act obeya-danger" type="button" title="Remove chat" aria-label="Remove chat" onClick=${press(() => emit("remove", { cid: t.cid }))}>${icon(ICON.bin)}<span class="obeya-al">Remove chat</span></button>`,
      ] : null}</div>`,
      html`<div class="obeya-topic-what">${what}</div>`,
      html`<button class="obeya-chat-who" type="button" title="Copy this chat's id, to mention it in another chat" onClick=${press(async () => emit("copied", { ref, ok: await copy(ref) }))}><span class="obeya-cw-bot">${t.helper}</span><span class="obeya-cw-id">${"#" + t.cid}</span></button>`,
    ];
  };

  /** The ticket's progress, with a frozen ticket's band and the millwright's ask. @param {Progress | null} p */
  const progress = (p) => !p ? null : [
    html`<div class="obeya-progress-in obeya-compact">${line(p.stages)}<button class="obeya-progress-more" type="button" onClick=${press(() => emit("view-ticket"))}>Details</button></div>`,
    html`<div class="obeya-t-actions" hidden=${!p.frozen && !p.ask && !p.stale && !p.pulls}>${p.frozen ? frozen(p.n, p.frozen, "here", () => emit("session", { n: p.n })) : null}${[p.stale, p.pulls].map((t) => t ? html`<p class="obeya-pending">${t}</p>` : null)}${p.ask ? [
      html`<p class="obeya-ask">${"The millwright asks: " + p.ask.question}</p>`,
      p.ask.options.map((o) => html`<button class="obeya-btn" type="button" aria-busy=${o.busy ? "true" : null} disabled=${o.busy || o.off} title=${o.off ? DOWN : null}
        onClick=${pressing(() => emit("answer", { n: p.n, text: o.text }))}>${o.text}</button>`),
    ] : null}</div>`,
  ];

  /** @param {string} cls @param {string} text @param {(e: MouseEvent) => void} fn @param {{ disabled?: boolean, busy?: boolean, title?: string | null }} [o] */
  const btn = (cls, text, fn, o = {}) => html`<button class=${cls} type="button" disabled=${!!(o.disabled || o.busy)} aria-busy=${o.busy ? "true" : null} title=${o.title || null} onClick=${fn}>${text}</button>`;
  /** @param {string} href @param {string} cls @param {string} text */
  const out = (href, cls, text) => html`<a class=${cls} href=${href} target="_blank" rel="noopener noreferrer">${text}</a>`;
  /** @param {Row} x @param {string} label */
  const release = (x, label) => html`<label class="obeya-t-rel-l">Release <select class="obeya-t-rel" aria-label=${label} disabled=${x.moving} aria-busy=${x.moving ? "true" : null}
    onChange=${(/** @type {Event} */ e) => emit("move", { n: x.n, epic: !!x.epic, to: /** @type {HTMLSelectElement} */ (e.currentTarget).value, at: -1 })}>${x.releases.map((r) =>
      html`<option value=${r.slot} selected=${r.slot === x.release}>${r.label}</option>`)}</select></label>`;
  /** @param {Row} x */
  const prio = (x) => html`<button class="obeya-btn obeya-prio-btn" type="button" onClick=${press(() => emit("prioritize", { n: x.n, epic: !!x.epic }))}>${icon(ICON.prio)}Prioritize</button>`;
  /**
   * The presses of what the chat is about, under the box: a ticket's as the
   * ticket view had them, or an epic's as its head on Milestones has them.
   * @param {Row | null} x
   */
  const pressRow = (x) => {
    if (!x) return null;
    /** One of industry's presses; Hold, Reply and Close ask in a dialog of their own. @param {Act} a */
    const act = (a) => btn("obeya-btn" + (a.primary ? " obeya-primary" : ""), a.label, (asks(a) ? press : pressing)(() => emit("act", { n: x.n, action: closing(a) ? { kind: a.kind, reasons: a.reasons } : { kind: a.kind } })), { disabled: !a.enabled, busy: a.busy, title: a.why });
    if (x.epic) {
      return [prio(x), x.plan ? btn("obeya-btn", "Ask for a blueprint", pressing(() => emit("plan-epic", { n: x.n })), { disabled: !x.plan.parts.length, busy: x.plan.busy, title: x.plan.why }) : null,
        x.front != null ? btn("obeya-btn", "Move to the front", pressing(() => emit("move", { n: x.n, epic: true, to: x.release, at: x.front })), { busy: x.moving }) : null,
        x.release ? release(x, "Release of epic #" + x.n) : null, x.close ? act(x.close) : null];
    }
    return [
      x.inRelease ? prio(x) : null,
      ofKinds(x.actions, FIRST).map(act),
      // A ticket in an epic says which release it ships in at the foot of
      // the chat's head instead (ships, below), not among the presses.
      x.release && x.ships ? null : x.release ? release(x, "Release of #" + x.n) : null,
      x.tryIt ? html`<button class="obeya-btn obeya-try" type="button" onClick=${press(() => { import("./obeya-preview.js").then((m) => m.openPreview(/** @type {{ url: string }} */ (x.tryIt).url, x.n)); })}>Open preview</button>` : null,
      x.pr ? out(x.pr, "obeya-btn", "Open the pull request") : null,
      (x.question || []).map((q) => btn("obeya-btn obeya-primary", q.label, pressing(() => emit("act", { n: x.n, action: { kind: "answer", choice: q.choice } })), { disabled: q.sent || !!q.why, busy: q.busy, title: q.why })),
      rest(x.actions).map(act),
      x.debug ? debugPress(() => emit("debug", { n: x.n })) : null,
    ];
  };

  /** One line, as it is now. @param {LineView} v */
  function row(v) {
    if (v.who === "note") { const n = md(v.html, "obeya-note"); n.dataset.obeyaSeq = String(v.seq); return n; }
    if (v.who === "person") {
      return html`<div class=${"obeya-msg obeya-me" + (v.queued === "waiting" ? " obeya-queued" : "")} data-obeya-seq=${v.seq || null}>${md(v.html, "obeya-md", true)}${v.files
        ? html`<div class="obeya-att-grid">${v.files.map((f) => html`<div class="obeya-att">${attachment(f.name, f.size)}</div>`)}</div>` : null}${v.queued
        ? html`<span class="obeya-q-mark">${v.queued === "waiting" ? "Answered when the work is done" : "Answered"}</span>` : null}${copyOf(v.text)}</div>`;
    }
    const text = v.text ? md(v.html, "obeya-md", true) : null, tried = v.try, ed = v.edit, ch = v.choices, dr = v.draft;
    if (text && tried) {
      const ps = text.querySelectorAll("p"), at = ps[ps.length - 1] || text;
      at.append(" Try it: ", /** @type {Node} */ (html`<a class="obeya-try" href=${tried.url} target="_blank" rel="noopener noreferrer" onClick=${(/** @type {MouseEvent} */ e) => {
        // A plain press opens the preview here; a modified one opens a tab.
        if (e.button || e.metaKey || e.ctrlKey || e.shiftKey) return;
        e.preventDefault();
        import("./obeya-preview.js").then((m) => m.openPreview(tried.url));
      }}>${tried.host}</a>`));
    }
    return html`<div class="obeya-turn" data-obeya-seq=${v.seq}><div class="obeya-say obeya-bot">${face("obeya-face")}<div class=${"obeya-msg" + (v.failed ? " obeya-failed" : "")}>${v.status
      ? html`<span class=${"obeya-change " + v.status.cls}><span class="obeya-dot"></span><s>${v.status.from}</s>${"→ " + v.status.to}${v.status.says ? html`<small class="obeya-says">${v.status.says}</small>` : null}</span>` : null}${text}${v.adds
      ? html`<div class="obeya-md obeya-adds">${v.adds.shaped ? html`<p class="obeya-shaped">${v.adds.shaped}</p>` : null}<p>${"Adds to #" + v.adds.n + "'s text, under “Agreed in the chat”:"}</p><blockquote>${v.adds.point}</blockquote></div>` : null}${ed ? () => {
        const d = edits();
        if (d) return d.edit(ed, emit);
        import("./obeya-edit.render.js").then(setEdits);
        return skeleton(3);
      } : null}${copyOf(v.status ? "" : v.text)}</div></div>${ch
      ? html`<div class=${"obeya-choices" + (ch.offer ? " obeya-offer" : "")}>${ch.items.map((it) =>
        html`<button class=${"obeya-choice" + (ch.offer ? " obeya-press" : "") + (ch.chosen === it.id ? " obeya-chosen" : "")} type="button" disabled=${!it.enabled || it.busy}
          aria-busy=${it.busy ? "true" : null} title=${it.why} onClick=${press((e) => {
            const b = /** @type {HTMLElement} */ (e.currentTarget);
            for (const x of /** @type {HTMLElement} */ (b.parentElement).querySelectorAll("button")) /** @type {HTMLButtonElement} */ (x).disabled = true;
            busy(b, true);
            emit("choose", { seq: v.seq, choice: it.id });
          })}>${it.label}</button>`)}</div>`
      : v.press ? html`<div class="obeya-choices obeya-offer"><button class="obeya-choice obeya-press" type="button" aria-busy=${v.press.busy ? "true" : null} disabled=${v.press.busy || v.press.off}
          title=${v.press.off ? DOWN : null} onClick=${pressing(() => emit("press", { seq: v.seq }))}>${v.press.label}</button></div>` : null}${dr ? () => {
        const d = drafts();
        if (d) return d.draft(v.seq, dr, emit);
        import("./obeya-draft.render.js").then(setDrafts);
        return skeleton(3);
      } : null}</div>`;
  }
  /** @param {string} text */
  const copyOf = (text) => (text ? copier("obeya-msg-copy", "Copy this message", () => text) : null);

  // Each line once for what it shows; a day's mark before the first line of a day.
  const items = part(() => m().lines.flatMap((v) => /** @type {Item[]} */ (v.day ? [{ k: "d" + v.key, day: v.day }, { k: String(v.key), v }] : [{ k: String(v.key), v }])));
  const lines = html`<${For} each=${items} keyed=${(/** @type {Item} */ x) => JSON.stringify(x)}>${(/** @type {() => Item} */ x) => {
    const it = x();
    return it.v ? row(it.v) : html`<div class="obeya-day">${it.day}</div>`;
  }}<//>`;

  /** @type {Set<string>} */
  let shown = new Set();
  let was = { mode: "", cid: "", found: /** @type {number | null} */ (null) };
  createEffect(() => ({ items: items(), mode: m().mode, cid: m().cid, found: m().found, helper: m().helper }), (now) => {
    const fresh = now.mode !== was.mode || now.mode !== "chat" || now.cid !== was.cid;
    let added = false;
    const keys = new Set(now.items.map((x) => x.k));
    for (const x of now.items) {
      if (shown.has(x.k) || fresh) continue;
      added = true;
      const v = x.v;
      if (v && v.who && v.who !== "person") setSaid((v.who === "note" ? "" : now.helper + ": ") + v.text.replace(/[*_`>]|^#+ /gm, ""));
    }
    if (fresh && now.items.length) added = true;
    shown = keys;
    const s = stream;
    if (s && now.mode === "chat") {
      for (const f of s.querySelectorAll(".obeya-found")) f.classList.remove("obeya-found");
      const f = now.found != null && s.querySelector('[data-obeya-seq="' + now.found + '"]');
      if (f) {
        const target = /** @type {HTMLElement} */ (f.matches(".obeya-msg, .obeya-note") ? f : f.querySelector(".obeya-msg") || f);
        target.classList.add("obeya-found");
        if (was.found !== now.found || fresh) target.scrollIntoView({ block: "center" });
      } else if (added && (near || now.found == null)) s.scrollTop = s.scrollHeight;
    }
    was = { mode: now.mode, cid: now.cid, found: now.found };
  });
  createEffect(() => m().mode === "loading", (loading) => { host.setAttribute("aria-busy", String(loading)); });
  const page = usePage();

  const t = part(() => ({ topic: m().topic, mode: m().mode === "missing" ? "missing" : "" }));
  const p = part(() => m().progress || null);
  const pn = part(() => m().progressOf || null);
  /** @param {number} n */
  const seen = (n) => { const v = view(n); return () => viewOf(latest(() => v.data()), n); };
  /**
   * The progress of ticket `n` with industry's view of it, under a boundary
   * of its own: the chat does not wait for the view, and the stages show
   * from the ticket's row until it is read, or when it could not be.
   * @param {number} n
   */
  const viewed = (n) => {
    const v = seen(n);
    const pv = part(() => progressOf(input(page.state), v().view));
    const row = () => progress(untrack(p));
    return html`<${Errored} fallback=${row}><${Loading} fallback=${row}>${() => progress(pv())}<//><//>`;
  };
  /**
   * What the presses under the box are about: a filed ticket ("t"), read
   * from industry's view of it, or an epic ("e"), from the releases.
   */
  const about = part(() => {
    const s = page.state, c = s.cur.chat, n = c ? (isWizard(c) ? c.filed : c.ticket) : s.cur.n;
    return n ? ((c && (isEpic(c) || c.joined)) ? "e" : "t") + n : null;
  });
  const epicRow = useModel((s) => pressesOf(s), props);
  /**
   * "Ships with epic #n in 0.x", for a ticket in an epic, at the bottom right
   * of the chat's head: read from the same view of the ticket as its presses.
   * @param {number} n
   */
  const shipsOf = (n) => {
    const v = seen(n);
    const pr = part(() => pressesOf({ ...input(page.state), ...v() }));
    return html`<${Errored} fallback=${() => null}><${Loading} fallback=${null}>${() => {
      const x = /** @type {Row | null} */ (pr());
      return x && !x.epic && x.release && x.ships ? html`<span class="obeya-topic-ships">Ships with epic ${epicId(x.ships.epic)}${" in " + x.ships.in}</span>` : null;
    }}<//><//>`;
  };
  const ships = () => { const a = about(); return untrack(() => (a && a[0] === "t" ? shipsOf(+a.slice(1)) : null)); };
  /**
   * The presses of ticket `n`, under a boundary of their own: none until
   * its view is read, or when it could not be.
   * @param {number} n
   */
  const ticketRow = (n) => {
    const v = seen(n);
    const pr = part(() => pressesOf({ ...input(page.state), ...v() }));
    return html`<${Errored} fallback=${() => null}><${Loading} fallback=${null}>${() => pressRow(pr())}<//><//>`;
  };
  /**
   * The presses of epic `n`: its own from the releases at once, and Close
   * once industry's view of it is read (D15).
   * @param {number} n
   */
  const epicRowOf = (n) => {
    const v = seen(n);
    const pr = part(() => pressesOf({ ...input(page.state), ...v() }));
    const plain = () => pressRow(epicRow());
    return html`<${Errored} fallback=${plain}><${Loading} fallback=${plain}>${() => pressRow(pr())}<//><//>`;
  };
  /** @type {HTMLElement | null} */
  let held = null;
  // Shown only when it holds a press.
  const fill = () => { if (held) { held.hidden = !held.querySelector("button:not(.obeya-more-btn), select, a, .obeya-t-rel-l"); if (!held.hidden) fitRow(held); } };
  const mode = part(() => m().mode);
  const greeting = part(() => m().hello || null);
  // The notice of a kept draft that does not read, drawn where the draft
  // box stands (OB-73).
  const draftUnread = part(() => m().draftUnread || null);
  return html`<div class="obeya-topic" id="obeya-topic">${() => topic(t().topic, t().mode)}${ships}</div>
    <div class="obeya-progress" id="obeya-progress" hidden=${() => !pn()}>${() => { const n = pn(); return untrack(() => (n ? viewed(n) : null)); }}</div>
    <div class="obeya-stream" id="obeya-stream" ref=${(/** @type {HTMLElement} */ e) => { stream = e; }}
      onScroll=${(/** @type {Event} */ e) => { const s = /** @type {HTMLElement} */ (e.currentTarget); near = s.scrollHeight - s.scrollTop - s.clientHeight < 80; }}>${() =>
      mode() === "loading" ? skeleton(4, "obeya-tall")
      : html`<div class="obeya-inner">${mode() === "hello" ? () => { const g = greeting(); return g ? hello(g) : null; }
        : mode() === "missing" ? html`<div class="obeya-note">${NOT_HERE} <a href="./" onClick=${(/** @type {Event} */ e) => { e.preventDefault(); emit("new-chat"); }}>Start a new chat</a></div>`
        : html`${() => { const u = draftUnread(); return u ? html`<div class="obeya-draft-unread">${u}</div>` : null; }}${lines}`}</div>`}</div>
    <p class="obeya-sr" id="obeya-said" aria-live="polite">${said}</p>
    <div class="obeya-thinking" id="obeya-thinking" hidden=${() => !m().busy}><span class="obeya-dots"><i></i><i></i><i></i></span>One moment</div>
    ${composer}
    <section class="obeya-acts-panel" aria-labelledby="obeya-acts-h"><h3 class="obeya-acts-h" id="obeya-acts-h">Actions</h3><div class="obeya-t-actions obeya-presses" id="obeya-presses" role="group" aria-label="Actions" hidden ref=${(/** @type {HTMLElement} */ e) => {
      held = e;
      fitRow(e);
      new MutationObserver(fill).observe(e, { childList: true, subtree: true });
      queueMicrotask(fill);
    }}>${() => {
      const a = about();
      return untrack(() => (!a ? null : a[0] === "e" ? epicRowOf(+a.slice(1)) : ticketRow(+a.slice(1))));
    }}</div></section>
    <div class="obeya-below"><p class="obeya-hint">Only you see this chat. Nothing is filed or changed until you press for it. Type / for commands, # for tickets and chats.</p></div>`;
});
