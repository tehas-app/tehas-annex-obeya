// Draws the box with its autocomplete and tray, and sends. The unsent words
// are kept in this browser only, per chat, so a reload does not lose them.
// What is typed stays the box's own; the page store gives what the box asks
// for and what autocomplete offers.
import { createEffect, createSignal, flush, html } from "./kit/vendor/solid.js";
import { attachment, icon, press, useModel, viewOn } from "./obeya-parts.render.js";
import { model, suggest } from "./obeya-composer.model.js";

const CLIP = '<svg viewBox="0 0 20 20" aria-hidden="true"><path d="M14.5 9.5 9.6 14.4a3.2 3.2 0 0 1-4.5-4.5l5.6-5.6a2.1 2.1 0 0 1 3 3L8.1 12.9a1.1 1.1 0 0 1-1.5-1.5l4.9-4.9" stroke="currentColor" stroke-width="1.6" fill="none" stroke-linecap="round" stroke-linejoin="round"/></svg>';
const SEND = '<svg viewBox="0 0 20 20" aria-hidden="true"><path d="M10 16V4M4.5 9.5 10 4l5.5 5.5" stroke="currentColor" stroke-width="2.2" fill="none" stroke-linecap="round" stroke-linejoin="round"/></svg>';

export const mount = viewOn((props, ctx) => {
  const { emit } = ctx;
  const m = useModel(model, props);
  // Words typed into the page's box before this drew its own carry over.
  const typed = /** @type {HTMLTextAreaElement | undefined} */ (ctx.first.flatMap((n) => (n instanceof Element ? [...n.querySelectorAll("textarea")] : []))[0]);
  // A send pressed then was held (obeya-page.js): it is made once the words are here.
  let carried = typed && typed.value ? { text: typed.value, at: typed.selectionStart || typed.value.length, focus: /** @type {any} */ (ctx).had === typed, send: !!typed.form?.hasAttribute("data-obeya-held") } : null;
  /** @type {{ insert: string, label: string, sub: string, src: string }[]} */
  const none = [];
  const [items, setItems] = createSignal(none);
  const [index, setIndex] = createSignal(0);
  let start = 0, prefill = 0, key = "";
  /** @type {HTMLTextAreaElement} */
  let box = /** @type {any} */ (null);
  /** @type {HTMLInputElement} */
  let file = /** @type {any} */ (null);
  /** @type {HTMLFormElement} */
  let form = /** @type {any} */ (null);
  const store = () => { try { return window.localStorage; } catch (_) { return null; } };
  const save = () => { try { const st = store(); if (st) { if (box.value) st.setItem("obeya-draft:" + key, box.value); else st.removeItem("obeya-draft:" + key); } } catch (_) { /* this page only */ } };
  // The box grows with what is in it, through a custom property (no style attribute).
  const fit = () => { box.style.setProperty("--obeya-box-h", "auto"); box.style.setProperty("--obeya-box-h", box.scrollHeight + "px"); };
  const close = () => setItems(none);
  const update = () => {
    const s = suggest(box.value.slice(0, box.selectionStart || 0), m());
    if (!s || !s.items.length) return close();
    start = s.start;
    setIndex((i) => Math.min(i, s.items.length - 1));
    setItems(s.items);
  };
  /** @param {number} i */
  const pick = (i) => {
    const x = items()[i], end = box.selectionStart || 0;
    if (!x) return;
    box.value = box.value.slice(0, start) + x.insert + box.value.slice(end);
    box.setSelectionRange(start + x.insert.length, start + x.insert.length);
    close();
    fit();
    box.focus();
  };
  /** @param {KeyboardEvent} e */
  const keys = (e) => {
    const n = items().length;
    if (n) {
      if (e.key === "ArrowDown" || e.key === "ArrowUp") { e.preventDefault(); setIndex((i) => (i + (e.key === "ArrowDown" ? 1 : n - 1)) % n); return; }
      if (e.key === "Enter" || e.key === "Tab") { e.preventDefault(); return pick(index()); }
      if (e.key === "Escape") { e.preventDefault(); return close(); }
    }
    if (e.key === "Enter" && !e.shiftKey && !e.isComposing) { e.preventDefault(); form.requestSubmit(); }
  };
  /** @param {SubmitEvent} e */
  const send = (e) => { e.preventDefault(); go(); };
  const go = () => {
    close();
    const text = box.value.trim(), ups = m().uploads;
    if (ups.some((u) => !u.done)) return emit("wait");
    if (!text && !ups.length) return;
    box.value = "";
    fit();
    save();
    emit("send", { text });
  };
  /** @param {File[]} list */
  const add = (list) => {
    for (const f of list) {
      if (f.size > 10 * 1024 * 1024) { emit("too-big", { name: f.name }); continue; }
      const r = new FileReader(), k = Math.random().toString(36).slice(2);
      r.onload = () => emit("attach", { key: k, name: f.name, size: f.size, data: String(r.result).split(",")[1] || "" });
      r.readAsDataURL(f);
    }
  };
  // A new chat in view takes its own unsent words; a prefill replaces them.
  createEffect(() => [m().key, m().prefill], ([k, pre]) => {
    const p = /** @type {{ text: string, k: number } | null} */ (pre);
    if (k !== key) {
      key = /** @type {string} */ (k);
      let kept = "";
      try { const st = store(); kept = (st && st.getItem("obeya-draft:" + key)) || ""; } catch (_) { kept = ""; }
      box.value = carried ? carried.text : kept;
      const held = !!carried && carried.send;
      if (carried) {
        box.setSelectionRange(carried.at, carried.at);
        if (carried.focus) box.focus();
        carried = null;
        save();
        update();
      }
      fit();
      if (held) go();
    }
    if (p && p.k !== prefill) { prefill = p.k; box.value = p.text; box.focus(); fit(); }
  });
  return html`<form class="obeya-composer" id="obeya-compose" ref=${(/** @type {HTMLFormElement} */ f) => { form = f; }} onSubmit=${send}>
    <div class="obeya-ac" id="obeya-ac" role="listbox" hidden=${() => !items().length}>${() => items().map((x, i) =>
      html`<button class="obeya-ac-row" type="button" role="option" aria-selected=${() => String(i === index())} onMouseDown=${(/** @type {MouseEvent} */ e) => { e.preventDefault(); pick(i); }}><span class="obeya-ac-main"><b>${x.label}</b><span>${x.sub}</span></span><span class="obeya-ac-src">${x.src}</span></button>`)}</div>
    <div class="obeya-tray" id="obeya-tray" hidden=${() => !m().uploads.length}>${() => m().uploads.map((u) =>
      html`<div class=${"obeya-att" + (u.done ? "" : " obeya-uploading")}>${attachment(u.name, u.size, u.done)}<button class="obeya-att-rm" type="button" aria-label=${"Remove " + u.name} onClick=${press(() => emit("detach", { key: u.key }))}>×</button></div>`)}</div>
    <div class="obeya-box">
      <button class="obeya-clip" id="obeya-clip" type="button" aria-label="Attach images or files" title="Attach images or files" hidden=${() => !m().attachments} onClick=${() => file.click()}>${icon(CLIP)}</button>
      <input id="obeya-file" type="file" multiple hidden accept="image/*,.pdf,.txt,.log,.md,.csv,.json,.zip" ref=${(/** @type {HTMLInputElement} */ f) => { file = f; }}
        onChange=${() => { add([...(file.files || [])]); file.value = ""; }} />
      <textarea id="obeya-box" rows="2" aria-label="Message" aria-autocomplete="list" aria-controls="obeya-ac" maxlength="4000" ref=${(/** @type {HTMLTextAreaElement} */ b) => {
          box = b;
          // Its own listener: an input event need not bubble to the island.
          // What autocomplete offers follows each key at once.
          b.addEventListener("input", () => { setIndex(0); update(); fit(); save(); flush(); });
        }} placeholder=${() => m().placeholder} aria-expanded=${() => String(items().length > 0)} onClick=${update} onBlur=${() => setTimeout(close, 120)} onKeyDown=${keys}
        onPaste=${(/** @type {ClipboardEvent} */ e) => { const fs = [...(e.clipboardData ? e.clipboardData.files : [])]; if (fs.length && m().attachments) { e.preventDefault(); add(fs); } }}></textarea>
      <button class="obeya-send" type="submit" aria-label="Send">${icon(SEND)}</button>
    </div>
  </form>`;
});
