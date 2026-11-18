// Draws the ticket view: placeholders first, then its sections.
import { button, busy, el, epicId, icon, skeleton, ICON } from "./obeya-kit.js";
import { foot, head } from "./obeya-sheet.js";
import { detail, frozen, line } from "./obeya-progress.js";

/** @param {HTMLElement} host @param {import("./obeya-kit.js").Ctx} ctx */
export function mount(host, { emit }) {
  const close = () => emit("close");
  /** @param {string} html @param {string} cls */
  const md = (html, cls) => { const d = el("div", cls); d.innerHTML = html; return d; };
  return {
    /** @param {any} m */
    update(m) {
      if (!m.open) return host.replaceChildren();
      const body = el("div", "obeya-sheet-body");
      /** @param {string} title @param {Node} node */
      const sec = (title, node) => { const x = el("section", "obeya-sheet-sec"); x.append(el("h3", null, title), node); body.append(x); };
      const title = el("span");
      if (m.n) title.append(m.epic ? epicId(m.n, "obeya-num") : el("span", "obeya-num", "#" + m.n));
      title.append(m.title);
      if (m.loading) {
        body.append(m.down ? el("p", "obeya-no-comments", "Cannot read the factory now.") : skeleton(3), skeleton(5));
        return host.replaceChildren(head(title, m.down ? null : "Reading the ticket…", close), body);
      }
      const meta = el("span"), pill = el("span", "obeya-pill", m.draft ? "draft, not filed yet" : m.says);
      pill.dataset.obeyaState = m.draft ? "wait" : m.pill;
      meta.append(el("span", "obeya-tag " + (m.draft ? m.kind[1] : m.epic ? "obeya-k-epic" : "obeya-k-ticket"), m.draft ? m.kind[0] : m.epic ? "Epic" : "Ticket"), " ", pill);
      if (m.draft || m.author) { const by = el("span"); by.append(m.draft ? " written by " : " opened by ", el("span", "obeya-mention", "@" + (m.draft ? m.login : m.author))); meta.append(by); }
      sec("Ticket", md(m.html, "obeya-sheet-text obeya-md"));
      if (m.draft) {
        if (m.subs) {
          const pl = el("div", "obeya-parts-list");
          m.subs.forEach((/** @type {any} */ x, /** @type {number} */ i) => { const r = el("div", "obeya-row obeya-k-wizard"); r.append(el("span", "obeya-dot"), el("span", "obeya-num", String(i + 1)), el("span", "obeya-t", x.title), el("span", "obeya-m", x.on ? "draft" : "left out")); pl.append(r); });
          sec("Sub-tickets, filed with it", pl);
        }
        sec("Comments", el("p", "obeya-no-comments", "No comments yet. People can comment once it is filed."));
        const file = button("obeya-btn obeya-primary", m.file, () => { busy(file, true); emit("file", { seq: m.seq }); });
        if (m.busy) busy(file, true);
        file.disabled = file.disabled || !m.can;
        return host.replaceChildren(head(title, meta, close), body, foot(el("span", "obeya-off", "Not filed yet. Only @" + m.login + " sees this draft."), button("obeya-btn", "Change it in the chat", () => emit("change")), file));
      }
      if (m.stages) {
        const pw = el("div", "obeya-progress"), inn = el("div", "obeya-progress-in");
        inn.append(line(m.stages));
        if (m.detail && m.detail.rows.length) inn.append(detail(m.detail));
        pw.append(inn);
        sec("Progress", pw);
      }
      if (m.actions) {
        const row = el("div", "obeya-t-actions obeya-in-sheet");
        for (const a of m.actions) {
          if (a.kind === "hold") {
            const f = el("form", "obeya-t-hold"), why = el("input"), b = el("button", "obeya-btn", "Hold");
            why.placeholder = "Why hold it?";
            why.required = true;
            why.maxLength = 300;
            why.setAttribute("aria-label", "Why hold #" + m.n);
            b.type = "submit";
            b.disabled = !a.enabled;
            if (a.busy) busy(b, true);
            f.addEventListener("submit", (e) => { e.preventDefault(); busy(b, true); emit("act", { n: m.n, action: { kind: "hold", reason: why.value.trim() } }); });
            f.append(why, b);
            row.append(f);
            continue;
          }
          const b = button("obeya-btn" + (a.primary ? " obeya-primary" : ""), a.label, () => { busy(b, true); emit("act", { n: m.n, action: { kind: a.kind } }); });
          b.disabled = !a.enabled;
          if (a.why) b.title = a.why;
          if (a.busy) busy(b, true);
          row.append(b);
        }
        for (const q of m.question || []) {
          const b = button("obeya-btn obeya-primary", q.label, () => { busy(b, true); emit("act", { n: m.n, action: { kind: "answer", choice: q.label } }); });
          if (q.why) { b.disabled = true; b.title = q.why; }
          if (q.busy) busy(b, true);
          row.append(b);
        }
        if (m.pr) { const pr = el("a", "obeya-btn obeya-primary", "Open the pull request"); pr.href = m.pr; pr.target = "_blank"; pr.rel = "noopener noreferrer"; row.append(pr); }
        if (m.frozen) row.append(frozen(m.n, m.frozen, "in its chat"));
        else if (m.release) {
          const sel = el("select", "obeya-t-rel"), lab = el("label", "obeya-t-rel-l");
          sel.setAttribute("aria-label", "Release of #" + m.n);
          for (const r of m.releases) { const o = el("option", null, r.label); o.value = r.slot; o.selected = r.slot === m.release; sel.append(o); }
          sel.addEventListener("change", () => emit("move", { n: m.n, to: sel.value }));
          lab.append("Release ", sel);
          row.append(lab);
        }
        if (!row.children.length) row.append(el("p", "obeya-no-comments", "Nothing to do here right now."));
        sec("Actions", row);
      }
      if (m.ask) {
        const box = el("div", "obeya-t-actions obeya-in-sheet");
        box.append(el("p", "obeya-ask", "The millwright asks: " + m.ask.question));
        for (const o of m.ask.options || []) box.append(button("obeya-btn", o, () => emit("answer", { n: m.n, text: o })));
        sec("A question from the millwright", box);
      }
      if (m.parts.length) {
        const pl = el("div", "obeya-parts-list");
        for (const p of m.parts) { const r = button("obeya-row obeya-s-" + p.stage, null, () => emit("open-ticket", { n: p.n })); r.append(el("span", "obeya-dot"), el("span", "obeya-num", "#" + p.n), el("span", "obeya-t", p.title), el("span", "obeya-m", p.words)); pl.append(r); }
        sec(m.epic ? "Pieces" : "Sub-tickets", pl);
      }
      if (m.acts.length) { const ul = el("ul", "obeya-acts"); for (const a of m.acts) ul.append(el("li", null, a)); sec("The millwright", ul); }
      const cm = el("div", "obeya-comments");
      if (!m.comments.length) cm.append(el("p", "obeya-no-comments", "No comments yet."));
      for (const x of m.comments) {
        const row = el("div", "obeya-comment"), box = el("div", "obeya-comment-box"), ch = el("div", "obeya-comment-head");
        ch.append(el("b", null, x.who), el("span", null, x.at));
        box.append(ch, md(x.html, "obeya-comment-text obeya-md"));
        row.append(el("span", "obeya-av" + (x.bot ? " obeya-factory" : ""), x.who.slice(0, 1).toUpperCase()), box);
        cm.append(row);
      }
      sec("Comments" + (m.comments.length ? " (" + m.comments.length + ")" : ""), cm);
      const gh = icon(el("a", "obeya-gh"), ICON.out);
      gh.href = m.url;
      gh.target = "_blank";
      gh.rel = "noopener noreferrer";
      gh.append("Open issue #" + m.n);
      host.replaceChildren(head(title, meta, close), body, foot(gh, button("obeya-btn", "Close", close)));
    },
  };
}
