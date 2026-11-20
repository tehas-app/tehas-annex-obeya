// Draws the chat. Each line is kept for what it shows and drawn again only
// when it changes, so a press in one line never redraws the others.
// Markdown arrives rendered and escaped. A new line from the helper or the
// factory in the chat in view is also said in a polite live region. The
// draft card loads the first time one is drawn. The message box, an island
// of its own, stays where the page put it.
import { Errored, For, Loading, createEffect, createSignal, html, latest, untrack } from "./kit/vendor/solid.js";
import { ICON, attachment, face, frozen, icon, input, line, md, num, part, press, pressing, skeleton, useModel, viewOn } from "./obeya-parts.render.js";
import { usePage } from "./obeya-page.state.js";
import { busy, copier, copy } from "./obeya-kit.js";
import { DOWN } from "./obeya-text.js";
import { model, progress as progressOf } from "./obeya-chat.model.js";
import { view } from "./obeya-data.render.js";
import { viewOf } from "./obeya-answers.js";
// The box is defined once the chat is drawn, so it is drawn once, where the
// chat keeps it.
import "./obeya-composer.js";

const STARTS = [["obeya-s-plan", '<svg viewBox="0 0 20 20" aria-hidden="true"><path d="M10 4v12M4 10h12" stroke="currentColor" stroke-width="2.2" stroke-linecap="round"/></svg>', "Start a new ticket", "Describe an idea or a problem; it is written up with you."],
  ["obeya-s-stop", ICON.bell, "What needs me?", "Decisions and approvals waiting for you."],
  ["obeya-s-build", '<svg viewBox="0 0 20 20" aria-hidden="true"><path d="M5 17V3.5M5 4h9l-2 3.5 2 3.5H5" stroke="currentColor" stroke-width="1.8" fill="none" stroke-linejoin="round" stroke-linecap="round"/></svg>', "", "How far the next release has come."]];


export const mount = viewOn((props, ctx, host) => {
  const { emit } = ctx;
  const m = useModel(model, props);
  const composer = ctx.first.filter((n) => n.nodeName === "OBEYA-COMPOSER");
  /** @type {[() => typeof import("./obeya-draft.render.js") | null, (v: any) => any]} */
  const [drafts, setDrafts] = createSignal(/** @type {typeof import("./obeya-draft.render.js") | null} */ (null));
  const [said, setSaid] = createSignal("");
  /** @type {HTMLElement | null} */
  let stream = null;
  let near = true;

  /** The greeting of a new chat: the person by login, what needs them, and three ways to start. @param {any} h */
  const hello = (h) => html`<div class="obeya-hello">${face("obeya-hello-face")}<h1>${h.greet + ", "}<span class="obeya-mention">${"@" + h.login}</span><span class="obeya-period">.</span></h1><p>${h.says}</p>
    <div class="obeya-starts">${STARTS.map(([cls, ic, title, sub]) => html`<button class=${"obeya-start " + cls} type="button" onClick=${press(() => emit("start", { text: title || h.release }))}><span class="obeya-ic">${icon(ic)}</span><b>${title || h.release}</b><small>${sub}</small></button>`)}</div></div>`;

  /**
   * The header: the title on its own line, the filed ticket's id leading
   * it, and the chat's presses as icons in the window's corner; under it
   * the chat's kind, and the helper's name and id to copy.
   * @param {any} t @param {string} mode
   */
  const topic = (t, mode) => {
    if (!t) {
      return [html`<div class="obeya-topic-top"><h2 class="obeya-topic-title">${mode === "missing" ? "This chat is not here" : "New chat"}</h2></div>`,
        html`<div class="obeya-topic-what">${mode === "missing" ? null : html`<span class="obeya-tag obeya-k-wizard">New</span>`}</div>`];
    }
    const what = t.kind === "wizard"
      ? [html`<span class="obeya-tag obeya-k-wizard">New</span>`, html`<small>${t.when}</small>`]
      : html`<span class=${"obeya-tag obeya-k-" + t.kind}>${t.kind === "epic" ? "Epic" : "Ticket"}</span>`;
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

  /** The ticket's progress, with a frozen ticket's band and the millwright's ask. @param {any} p */
  const progress = (p) => !p ? null : [
    html`<div class="obeya-progress-in obeya-compact">${line(p.stages)}<button class="obeya-progress-more" type="button" onClick=${press(() => emit("view-ticket"))}>Details</button></div>`,
    html`<div class="obeya-t-actions" hidden=${!p.frozen && !p.ask}>${p.frozen ? frozen(p.n, p.frozen, "here") : null}${p.ask ? [
      html`<p class="obeya-ask">${"The millwright asks: " + p.ask.question}</p>`,
      p.ask.options.map((/** @type {any} */ o) => html`<button class="obeya-btn" type="button" aria-busy=${o.busy ? "true" : null} disabled=${o.busy || o.off} title=${o.off ? DOWN : null}
        onClick=${pressing(() => emit("answer", { n: p.n, text: o.text }))}>${o.text}</button>`),
    ] : null}</div>`,
  ];

  /** One line, as it is now. @param {any} v */
  function row(v) {
    if (v.who === "note") { const n = md(v.html, "obeya-note"); n.dataset.obeyaSeq = v.seq; return n; }
    if (v.who === "person") {
      return html`<div class=${"obeya-msg obeya-me" + (v.queued === "waiting" ? " obeya-queued" : "")} data-obeya-seq=${v.seq || null}>${md(v.html, "obeya-md", true)}${v.files
        ? html`<div class="obeya-att-grid">${v.files.map((/** @type {any} */ f) => html`<div class="obeya-att">${attachment(f.name, f.size)}</div>`)}</div>` : null}${v.queued
        ? html`<span class="obeya-q-mark">${v.queued === "waiting" ? "Answered when the work is done" : "Answered"}</span>` : null}${copyOf(v.text)}</div>`;
    }
    const text = v.text ? md(v.html, "obeya-md", true) : null;
    if (text && v.try) {
      const ps = text.querySelectorAll("p"), at = ps[ps.length - 1] || text;
      at.append(" Try it: ", /** @type {Node} */ (html`<a class="obeya-try" href=${v.try.url} target="_blank" rel="noopener noreferrer">${v.try.host}</a>`));
    }
    return html`<div class="obeya-turn" data-obeya-seq=${v.seq}><div class="obeya-say obeya-bot">${face("obeya-face")}<div class=${"obeya-msg" + (v.failed ? " obeya-failed" : "")}>${v.status
      ? html`<span class=${"obeya-change " + v.status.cls}><span class="obeya-dot"></span><s>${v.status.from}</s>${"→ " + v.status.to}</span>` : null}${text}${v.adds
      ? html`<div class="obeya-md obeya-adds"><p>${"Adds to #" + v.adds.n + "'s text, under “Agreed in the chat”:"}</p><blockquote>${v.adds.point}</blockquote></div>` : null}${copyOf(v.status ? "" : v.text)}</div></div>${v.choices
      ? html`<div class=${"obeya-choices" + (v.choices.offer ? " obeya-offer" : "")}>${v.choices.items.map((/** @type {any} */ it) =>
        html`<button class=${"obeya-choice" + (v.choices.offer ? " obeya-press" : "") + (v.choices.chosen === it.id ? " obeya-chosen" : "")} type="button" disabled=${!it.enabled || it.busy}
          aria-busy=${it.busy ? "true" : null} title=${it.why} onClick=${press((e) => {
            const b = /** @type {HTMLElement} */ (e.currentTarget);
            for (const x of /** @type {HTMLElement} */ (b.parentElement).querySelectorAll("button")) /** @type {HTMLButtonElement} */ (x).disabled = true;
            busy(b, true);
            emit("choose", { seq: v.seq, choice: it.id });
          })}>${it.label}</button>`)}</div>`
      : v.press ? html`<div class="obeya-choices obeya-offer"><button class="obeya-choice obeya-press" type="button" aria-busy=${v.press.busy ? "true" : null} disabled=${v.press.busy || v.press.off}
          title=${v.press.off ? DOWN : null} onClick=${pressing(() => emit("press", { seq: v.seq }))}>${v.press.label}</button></div>` : null}${v.draft ? () => {
        const d = drafts();
        if (d) return d.draft(v.seq, v.draft, emit);
        import("./obeya-draft.render.js").then(setDrafts);
        return skeleton(3);
      } : null}</div>`;
  }
  /** @param {string} text */
  const copyOf = (text) => (text ? copier("obeya-msg-copy", "Copy this message", () => text) : null);

  // Each line once for what it shows; a day's mark before the first line of a day.
  const items = part(() => m().lines.flatMap((/** @type {any} */ v) => (v.day ? [{ k: "d" + v.key, day: v.day }, { k: String(v.key), v }] : [{ k: String(v.key), v }])));
  const lines = html`<${For} each=${items} keyed=${(/** @type {any} */ x) => JSON.stringify(x)}>${(/** @type {() => any} */ x) => {
    const it = x();
    return it.day ? html`<div class="obeya-day">${it.day}</div>` : row(it.v);
  }}<//>`;

  /** @type {Set<string>} */
  let shown = new Set();
  let was = { mode: "", cid: "", found: /** @type {number | null} */ (null) };
  createEffect(() => ({ items: items(), mode: m().mode, cid: m().cid, found: m().found, helper: m().helper }), (now) => {
    const fresh = now.mode !== was.mode || now.mode !== "chat" || now.cid !== was.cid;
    let added = false;
    const keys = new Set(now.items.map((/** @type {any} */ x) => x.k));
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

  const t = part(() => ({ topic: m().topic, mode: m().mode === "missing" ? "missing" : "" }));
  const p = part(() => m().progress || null);
  const pn = part(() => m().progress?.n || null);
  /**
   * The progress of ticket `n` with industry's view of it, under a boundary
   * of its own: the chat does not wait for the view, and the stages show
   * from the ticket's row until it is read, or when it could not be.
   * @param {number} n
   */
  const viewed = (n) => {
    const v = view(n), page = usePage();
    const pv = part(() => progressOf(input(page.state), viewOf(latest(() => v.data()), n).view));
    const row = () => progress(untrack(p));
    return html`<${Errored} fallback=${row}><${Loading} fallback=${row}>${() => progress(pv())}<//><//>`;
  };
  const mode = part(() => m().mode);
  const greeting = part(() => m().hello || null);
  return html`<div class="obeya-topic" id="obeya-topic">${() => topic(t().topic, t().mode)}</div>
    <div class="obeya-progress" id="obeya-progress" hidden=${() => !p()}>${() => { const n = pn(); return untrack(() => (n ? viewed(n) : null)); }}</div>
    <div class="obeya-stream" id="obeya-stream" ref=${(/** @type {HTMLElement} */ e) => { stream = e; }}
      onScroll=${(/** @type {Event} */ e) => { const s = /** @type {HTMLElement} */ (e.currentTarget); near = s.scrollHeight - s.scrollTop - s.clientHeight < 80; }}>${() =>
      mode() === "loading" ? skeleton(4, "obeya-tall")
      : html`<div class="obeya-inner">${mode() === "hello" ? () => (greeting() ? hello(greeting()) : null)
        : mode() === "missing" ? html`<div class="obeya-note">This chat is not here. <a href="./" onClick=${(/** @type {Event} */ e) => { e.preventDefault(); emit("new-chat"); }}>Start a new chat</a></div>`
        : lines}</div>`}</div>
    <p class="obeya-sr" id="obeya-said" aria-live="polite">${said}</p>
    <div class="obeya-thinking" id="obeya-thinking" hidden=${() => !m().busy}><span class="obeya-dots"><i></i><i></i><i></i></span>One moment</div>
    ${composer}`;
});
