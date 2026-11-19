// Draws the chat. Lines are kept by their number and drawn again only when
// they change, so a press in one line never redraws the others. Markdown
// arrives rendered and escaped; copy buttons are added by walking it. A new
// line from the helper or the factory in the chat in view is also said in
// a polite live region. The draft card loads the first time one is drawn.
import { button, busy, copier, el, face, md, skeleton } from "./obeya-kit.js";
import { DOWN, sizeOf } from "./obeya-text.js";
import { frozen, line } from "./obeya-progress.js";
import { hello } from "./obeya-hello.js";
import { topic } from "./obeya-topic.js";

/** @param {HTMLElement} host @param {import("./obeya-kit.js").Ctx} ctx */
export function mount(host, { emit }) {
  /** @param {string} id */
  const $ = (id) => /** @type {HTMLElement} */ (host.querySelector("#" + id));
  const head = $("obeya-topic"), progress = $("obeya-progress"), stream = $("obeya-stream"), thinking = $("obeya-thinking"), said = $("obeya-said");
  const inner = el("div", "obeya-inner");
  /** @type {Map<string, { json: string, node: HTMLElement }>} */
  const kept = new Map();
  let mode = "", found = /** @type {number | null} */ (null), cid = "", last = /** @type {any} */ (null);
  /** @type {typeof import("./obeya-draft.js") | null} */
  let drafts = null;

  /** @param {HTMLElement} m @param {string} text */
  const copies = (m, text) => {
    for (const pre of m.querySelectorAll("pre")) pre.append(copier("obeya-code-copy", "Copy this code", () => (pre.querySelector("code") || pre).textContent || ""));
    if (text) m.append(copier("obeya-msg-copy", "Copy this message", () => text));
  };
  /** @param {any} v */
  function row(v) {
    if (v.who === "note") { const n = md(v.html, "obeya-note"); n.dataset.obeyaSeq = v.seq; return n; }
    if (v.who === "person") {
      const m = el("div", "obeya-msg obeya-me" + (v.queued === "waiting" ? " obeya-queued" : ""));
      m.append(md(v.html, "obeya-md"));
      if (v.files) {
        const g = el("div", "obeya-att-grid");
        for (const f of v.files) { const a = el("div", "obeya-att"), cap = el("span", "obeya-att-cap"); cap.append(el("b", null, f.name), el("small", null, sizeOf(f.size))); a.append(el("span", "obeya-att-ic", (f.name.split(".").pop() || "file").slice(0, 4).toUpperCase()), cap); g.append(a); }
        m.append(g);
      }
      if (v.queued) m.append(el("span", "obeya-q-mark", v.queued === "waiting" ? "Answered when the work is done" : "Answered"));
      copies(m, v.text);
      if (v.seq) m.dataset.obeyaSeq = v.seq;
      return m;
    }
    const wrap = el("div", "obeya-turn");
    wrap.dataset.obeyaSeq = v.seq;
    const row = el("div", "obeya-say obeya-bot"), m = el("div", "obeya-msg" + (v.failed ? " obeya-failed" : ""));
    if (v.status) {
      const ch = el("span", "obeya-change " + v.status.cls);
      ch.append(el("span", "obeya-dot"), el("s", null, v.status.from), "→ " + v.status.to);
      m.append(ch);
    }
    if (v.text) m.append(md(v.html, "obeya-md"));
    if (v.try) {
      const ps = m.querySelectorAll(".obeya-md p"), a = el("a", "obeya-try", v.try.host);
      a.href = v.try.url; a.target = "_blank"; a.rel = "noopener noreferrer";
      (ps[ps.length - 1] || m).append(" Try it: ", a);
    }
    if (v.adds) { const a = el("div", "obeya-md obeya-adds"); a.append(el("p", null, "Adds to #" + v.adds.n + "'s text, under “Agreed in the chat”:"), el("blockquote", null, v.adds.point)); m.append(a); }
    copies(m, v.status ? "" : v.text);
    row.append(face("obeya-face"), m);
    wrap.append(row);
    if (v.choices) {
      const c = el("div", "obeya-choices" + (v.choices.offer ? " obeya-offer" : ""));
      for (const it of v.choices.items) {
        const b = button("obeya-choice" + (v.choices.offer ? " obeya-press" : "") + (v.choices.chosen === it.id ? " obeya-chosen" : ""), it.label, () => {
          for (const x of c.querySelectorAll("button")) /** @type {HTMLButtonElement} */ (x).disabled = true;
          busy(b, true);
          emit("choose", { seq: v.seq, choice: it.id });
        });
        b.disabled = !it.enabled || it.busy;
        if (it.busy) busy(b, true);
        if (it.why) b.title = it.why;
        c.append(b);
      }
      wrap.append(c);
    } else if (v.press) {
      const c = el("div", "obeya-choices obeya-offer"), b = button("obeya-choice obeya-press", v.press.label, () => { busy(b, true); emit("press", { seq: v.seq }); });
      if (v.press.busy) busy(b, true);
      if (v.press.off) { b.disabled = true; b.title = DOWN; }
      c.append(b);
      wrap.append(c);
    }
    if (v.draft && drafts) wrap.append(drafts.draft(v.seq, v.draft, emit));
    else if (v.draft) {
      wrap.append(skeleton(3));
      import("./obeya-draft.js").then((x) => { drafts = x; kept.clear(); inner.replaceChildren(); if (last) view.update(last); });
    }
    return wrap;
  }
  /** @param {any} p */
  function drawProgress(p) {
    progress.hidden = !p;
    progress.replaceChildren();
    if (!p) return;
    const inn = el("div", "obeya-progress-in obeya-compact"), acts = el("div", "obeya-t-actions");
    inn.append(line(p.stages), button("obeya-progress-more", "Details", () => emit("view-ticket")));
    if (p.frozen) acts.append(frozen(p.n, p.frozen, "here"));
    if (p.ask) {
      acts.append(el("p", "obeya-ask", "The millwright asks: " + p.ask.question));
      for (const o of p.ask.options) {
        const b = button("obeya-btn", o.text, () => { busy(b, true); emit("answer", { n: p.n, text: o.text }); });
        if (o.busy) busy(b, true);
        if (o.off) { b.disabled = true; b.title = DOWN; }
        acts.append(b);
      }
    }
    acts.hidden = !p.frozen && !p.ask;
    progress.append(inn, acts);
  }
  const view = {
    /** @param {any} m */
    update(m) {
      last = m;
      topic(head, m, emit);
      drawProgress(m.progress);
      thinking.hidden = !m.busy;
      host.setAttribute("aria-busy", String(m.mode === "loading"));
      const fresh = m.mode !== mode || m.mode !== "chat" || m.cid !== cid;
      if (fresh) { kept.clear(); inner.replaceChildren(); }
      mode = m.mode;
      cid = m.cid;
      if (m.mode === "hello") { inner.replaceChildren(hello(m.hello, emit)); return stream.replaceChildren(inner); }
      if (m.mode === "loading") return stream.replaceChildren(skeleton(4, "obeya-tall"));
      if (m.mode === "missing") {
        const n = el("div", "obeya-note", "This chat is not here. "), a = el("a", null, "Start a new chat");
        a.href = "./";
        a.addEventListener("click", (e) => { e.preventDefault(); emit("new-chat"); });
        n.append(a);
        inner.replaceChildren(n);
        return stream.replaceChildren(inner);
      }
      if (inner.parentNode !== stream) stream.replaceChildren(inner);
      const near = stream.scrollHeight - stream.scrollTop - stream.clientHeight < 80;
      let added = false;
      /** @type {Set<string>} */
      const now = new Set();
      /** @type {HTMLElement | null} */
      let at = null;
      for (const v of m.lines) {
        const parts = v.day ? [["d" + v.key, { day: v.day }], [String(v.key), v]] : [[String(v.key), v]];
        for (const [key, x] of /** @type {[string, any][]} */ (parts)) {
          now.add(key);
          const json = JSON.stringify(x);
          let k = kept.get(key);
          if (!k || k.json !== json) {
            const node = x.day && !x.who ? el("div", "obeya-day", x.day) : row(x);
            if (k) k.node.replaceWith(node);
            else {
              added = true;
              if (!fresh && x.who && x.who !== "person" && said) said.textContent = (x.who === "note" ? "" : m.helper + ": ") + x.text.replace(/[*_`>]|^#+ /gm, "");
            }
            k = { json, node };
            kept.set(key, k);
          }
          /** @type {ChildNode | null} */
          const want = at ? at.nextSibling : inner.firstChild;
          if (want !== k.node) inner.insertBefore(k.node, want);
          at = k.node;
        }
      }
      for (const [key, k] of kept) if (!now.has(key)) { k.node.remove(); kept.delete(key); }
      for (const x of inner.querySelectorAll(".obeya-found")) x.classList.remove("obeya-found");
      const f = m.found != null && inner.querySelector('[data-obeya-seq="' + m.found + '"]');
      if (f) {
        const target = /** @type {HTMLElement} */ (f.matches(".obeya-msg, .obeya-note") ? f : f.querySelector(".obeya-msg") || f);
        target.classList.add("obeya-found");
        if (found !== m.found) target.scrollIntoView({ block: "center" });
      } else if (added && (near || m.found == null)) stream.scrollTop = stream.scrollHeight;
      found = m.found;
    },
  };
  return view;
}
