// Draws the box's autocomplete and tray, and sends. The unsent words are
// kept in this browser only, per chat, so a reload does not lose them.
import { button, el } from "./obeya-kit.js";
import { sizeOf } from "./obeya-text.js";
import { suggest } from "./obeya-composer.model.js";

/** @param {HTMLElement} host @param {import("./obeya-kit.js").Ctx} ctx */
export function mount(host, { emit }) {
  const w = /** @type {Window} */ (host.ownerDocument.defaultView);
  /** @param {string} id */
  const $ = (id) => /** @type {HTMLElement} */ (host.querySelector("#" + id));
  const form = /** @type {HTMLFormElement} */ ($("obeya-compose")), box = /** @type {HTMLTextAreaElement} */ ($("obeya-box"));
  const ac = $("obeya-ac"), tray = $("obeya-tray"), clip = $("obeya-clip"), file = /** @type {HTMLInputElement} */ ($("obeya-file"));
  /** @type {any} */
  let m = null, items = /** @type {any[]} */ ([]), start = 0, index = 0, prefill = 0, key = "";
  const store = () => { try { return w.localStorage; } catch (_) { return null; } };
  const save = () => { try { const st = store(); if (st) { if (box.value) st.setItem("obeya-draft:" + key, box.value); else st.removeItem("obeya-draft:" + key); } } catch (_) { /* this page only */ } };
  const fit = () => { box.style.height = "auto"; box.style.height = box.scrollHeight + "px"; };
  const close = () => { ac.hidden = true; ac.replaceChildren(); items = []; box.setAttribute("aria-expanded", "false"); };
  const draw = () => {
    ac.replaceChildren();
    ac.hidden = false;
    box.setAttribute("aria-expanded", "true");
    items.forEach((x, i) => {
      const r = el("button", "obeya-ac-row"), main = el("span", "obeya-ac-main");
      r.type = "button";
      r.setAttribute("role", "option");
      r.setAttribute("aria-selected", String(i === index));
      main.append(el("b", null, x.label), el("span", null, x.sub));
      r.append(main, el("span", "obeya-ac-src", x.src));
      r.addEventListener("mousedown", (e) => { e.preventDefault(); pick(i); });
      ac.append(r);
    });
  };
  const update = () => {
    const s = m && suggest(box.value.slice(0, box.selectionStart || 0), m);
    if (!s || !s.items.length) return close();
    items = s.items;
    start = s.start;
    index = Math.min(index, items.length - 1);
    draw();
  };
  /** @param {number} i */
  const pick = (i) => {
    const x = items[i], end = box.selectionStart || 0;
    if (!x) return;
    box.value = box.value.slice(0, start) + x.insert + box.value.slice(end);
    box.setSelectionRange(start + x.insert.length, start + x.insert.length);
    close();
    fit();
    box.focus();
  };
  box.addEventListener("input", () => { index = 0; update(); fit(); save(); });
  box.addEventListener("click", update);
  box.addEventListener("blur", () => w.setTimeout(close, 120));
  box.addEventListener("keydown", (e) => {
    if (!ac.hidden && items.length) {
      if (e.key === "ArrowDown" || e.key === "ArrowUp") { e.preventDefault(); index = (index + (e.key === "ArrowDown" ? 1 : items.length - 1)) % items.length; return draw(); }
      if (e.key === "Enter" || e.key === "Tab") { e.preventDefault(); return pick(index); }
      if (e.key === "Escape") { e.preventDefault(); return close(); }
    }
    if (e.key === "Enter" && !e.shiftKey && !e.isComposing) { e.preventDefault(); form.requestSubmit(); }
  });
  form.addEventListener("submit", (e) => {
    e.preventDefault();
    close();
    const text = box.value.trim(), ups = m ? m.uploads : [];
    if (ups.some((/** @type {any} */ u) => !u.done)) return emit("wait");
    if (!text && !ups.length) return;
    box.value = "";
    fit();
    save();
    emit("send", { text });
  });
  /** @param {File[]} list */
  const add = (list) => {
    for (const f of list) {
      if (f.size > 10 * 1024 * 1024) { emit("too-big", { name: f.name }); continue; }
      const r = new (/** @type {any} */ (w).FileReader)(), k = Math.random().toString(36).slice(2);
      r.onload = () => emit("attach", { key: k, name: f.name, size: f.size, data: String(r.result).split(",")[1] || "" });
      r.readAsDataURL(f);
    }
  };
  clip.addEventListener("click", () => file.click());
  file.addEventListener("change", () => { add([...(file.files || [])]); file.value = ""; });
  box.addEventListener("paste", (e) => { const fs = [...(e.clipboardData ? e.clipboardData.files : [])]; if (fs.length && m && m.attachments) { e.preventDefault(); add(fs); } });
  return {
    /** @param {any} next */
    update(next) {
      m = next;
      box.placeholder = m.placeholder;
      clip.hidden = !m.attachments;
      if (m.key !== key) {
        key = m.key;
        let kept = "";
        try { const st = store(); kept = (st && st.getItem("obeya-draft:" + key)) || ""; } catch (_) { kept = ""; }
        box.value = kept;
        fit();
      }
      if (m.prefill && m.prefill.k !== prefill) { prefill = m.prefill.k; box.value = m.prefill.text; box.focus(); fit(); }
      tray.hidden = !m.uploads.length;
      tray.replaceChildren(...m.uploads.map((/** @type {any} */ u) => {
        const a = el("div", "obeya-att" + (u.done ? "" : " obeya-uploading")), cap = el("span", "obeya-att-cap");
        cap.append(el("b", null, u.name), el("small", null, u.done ? sizeOf(u.size) : "Uploading…"));
        const rm = button("obeya-att-rm", "×", () => emit("detach", { key: u.key }));
        rm.setAttribute("aria-label", "Remove " + u.name);
        a.append(el("span", "obeya-att-ic", (u.name.split(".").pop() || "file").slice(0, 4).toUpperCase()), cap, rm);
        return a;
      }));
    },
  };
}
