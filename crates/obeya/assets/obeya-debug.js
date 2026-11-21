// A ticket's debug output (D17), where the installation turns it on: the
// ticket's flow and the person's own chats about it, as plain text in a
// dialog, to copy or download, and to file as an issue in Obeya's own
// repository for someone who may. The server builds the text; the page
// only shows it, and never as markup. Loaded on first use.
import { busy, button, copy, css, el } from "./obeya-kit.js";
import { DOWN } from "./obeya-text.js";

/** A link that saves `text` as a file named `name`. @param {string} cls @param {string} label @param {string} name @param {string} type */
function download(cls, label, name, type) {
  const a = el("a", "obeya-btn " + cls, label);
  a.download = name;
  a.dataset.type = type;
  a.setAttribute("aria-disabled", "true");
  return a;
}

/** A field with its label above it. @param {string} label @param {HTMLElement} field */
function labelled(label, field) {
  const l = el("label", "obeya-debug-field");
  l.append(el("span", null, label), field);
  return l;
}

/**
 * Opens the debug output of ticket `n`.
 * @param {any} P the page's context: call, api, f, d @param {number} n
 */
export function openDebug(P, n) {
  css("obeya-debug");
  const d = /** @type {Document} */ (P.d);
  const dlg = el("dialog", "obeya-sheet obeya-wide obeya-debug");
  dlg.setAttribute("aria-labelledby", "obeya-debug-title");
  const head = el("div", "obeya-sheet-head"), hd = el("div");
  const h2 = el("h2", null, "Debug output of #" + n);
  h2.id = "obeya-debug-title";
  const state = el("div", "obeya-sheet-meta", "Reading the record…");
  state.setAttribute("role", "status");
  hd.append(h2, state);
  const close = button("obeya-close", "×", () => dlg.close());
  close.setAttribute("aria-label", "Close");
  head.append(hd, close);

  const text = el("textarea", "obeya-debug-text");
  text.readOnly = true;
  text.setAttribute("aria-label", "Debug output of #" + n);
  text.setAttribute("aria-busy", "true");
  const cp = button("obeya-btn obeya-primary obeya-debug-copy", "Copy", async () => {
    const ok = await copy(text.value);
    cp.textContent = ok ? "Copied" : "Copy failed";
    P.w.setTimeout(() => { cp.textContent = "Copy"; }, 1500);
  });
  cp.disabled = true;
  const md = download("obeya-debug-md", "Download Markdown", P.f + "-" + n + "-debug.md", "text/markdown");
  const jl = download("obeya-debug-jsonl", "Download JSON Lines", P.f + "-" + n + "-debug.jsonl", "application/jsonl");
  const fileBtn = button("obeya-btn obeya-debug-file", "File as a GitHub ticket", () => openForm());
  // Shown only to someone the tracker says may file there: hidden, not off.
  fileBtn.hidden = true;
  const acts = el("div", "obeya-debug-acts");
  acts.append(cp, md, jl, fileBtn);

  const form = el("form", "obeya-debug-form");
  form.hidden = true;
  const where = el("p", "obeya-debug-where");
  const title = el("input", "obeya-hold-why");
  Object.assign(title, { name: "title", required: true, maxLength: 200 });
  const expected = el("textarea", "obeya-hold-why");
  Object.assign(expected, { name: "expected", required: true, maxLength: 4000, rows: 3 });
  const instead = el("textarea", "obeya-hold-why");
  Object.assign(instead, { name: "instead", maxLength: 4000, rows: 3 });
  const chat = el("input");
  Object.assign(chat, { type: "checkbox", name: "chat", checked: true });
  const check = el("label", "obeya-debug-check");
  check.append(chat, " Include my chat log");
  const formFoot = el("div", "obeya-confirm-foot");
  formFoot.append(button("obeya-btn", "Keep it", () => { form.hidden = true; acts.hidden = false; }));
  const next = el("button", "obeya-btn obeya-primary", "Go on");
  next.type = "submit";
  formFoot.append(next);
  form.append(el("h3", null, "File as a GitHub ticket"), where, labelled("Title", title),
    labelled("What did you expect to happen?", expected), labelled("What happened instead?", instead), check, formFoot);

  const confirm = el("section", "obeya-debug-confirm");
  confirm.hidden = true;
  confirm.setAttribute("aria-label", "Before it is filed");
  const shown = el("p", "obeya-debug-public"), withChat = el("p", "obeya-debug-chat");
  const body = el("textarea", "obeya-debug-body");
  body.readOnly = true;
  body.setAttribute("aria-label", "The output that is filed");
  const go = button("obeya-btn obeya-primary obeya-debug-go", "File it", () => file());
  const confirmFoot = el("div", "obeya-confirm-foot");
  confirmFoot.append(button("obeya-btn", "Go back", () => { confirm.hidden = true; form.hidden = false; }), go);
  confirm.append(shown, withChat, body, confirmFoot);

  const said = el("p", "obeya-debug-said");
  said.setAttribute("role", "status");
  dlg.append(head, text, acts, form, confirm, said);
  d.body.append(dlg);
  dlg.addEventListener("click", (e) => { if (e.target === dlg) dlg.close(); });
  dlg.addEventListener("close", () => dlg.remove());

  /** @type {any} */
  let out = null;
  const repo = () => (out && out.report && out.report.repo) || "";

  function openForm() {
    acts.hidden = true; said.textContent = ""; form.hidden = false;
    title.focus();
  }
  form.addEventListener("submit", (e) => {
    e.preventDefault();
    if (!title.value.trim() || !expected.value.trim()) return;
    shown.textContent = repo() + (out.report.private ? " is private: only people with access to it can read the issue." : " is public: anyone can read the issue.");
    withChat.textContent = chat.checked ? "Your chat log goes in with the ticket's flow." : "Your chat log is left out: only the ticket's flow goes in.";
    body.value = chat.checked ? out.text : out.flow;
    form.hidden = true; confirm.hidden = false;
    go.focus();
  });

  async function file() {
    busy(go, true);
    said.setAttribute("role", "status"); said.textContent = "Filing…";
    const a = await P.call("POST", P.api + "/t/" + n + "/report", { title: title.value.trim(), expected: expected.value.trim(), instead: instead.value.trim(), body: body.value });
    busy(go, false);
    if (a.status !== 200) {
      said.setAttribute("role", "alert");
      said.textContent = (a.body && a.body.error) || DOWN;
      return;
    }
    const b = a.body || {};
    confirm.hidden = true; acts.hidden = false; fileBtn.hidden = true;
    const link = el("a", "obeya-debug-link", "Open issue #" + b.number);
    link.href = b.url; link.target = "_blank"; link.rel = "noopener noreferrer";
    said.replaceChildren("Filed in " + b.repo + ". ", link);
  }

  dlg.showModal();
  (async () => {
    const a = await P.call("GET", P.api + "/t/" + n + "/debug");
    text.removeAttribute("aria-busy");
    if (a.status !== 200) { state.textContent = a.status === 404 ? "This ticket is not here." : DOWN; return; }
    out = a.body || {};
    text.value = out.text || "";
    state.textContent = "As it was read, oldest first. Only your own chats are in it.";
    cp.disabled = false;
    for (const [link, data] of /** @type {[HTMLAnchorElement, string][]} */ ([[md, out.markdown], [jl, out.jsonl]])) {
      link.href = "data:" + link.dataset.type + ";charset=utf-8," + encodeURIComponent(data || "");
      link.removeAttribute("aria-disabled");
    }
    if (out.report && out.report.can) {
      title.value = out.title || "";
      where.textContent = "It is filed in " + out.report.repo + " as you, with what you say first and the output below it.";
      fileBtn.hidden = false;
    }
  })();
}
