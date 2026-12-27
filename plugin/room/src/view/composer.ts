// The message box and its autocomplete (U6). Enter sends, Shift+Enter
// starts a new line. What is sent goes to the chat (chat.ts), which shows
// it at once; a refusal gives the box its words back and says why. Two
// commands are the page's own and never sent: /commands opens the
// Commands view and /find searches. The autocomplete offers the commands
// after a "/" at the start, and after a "#" the person's own chats and the
// tickets. Another person's chat is never offered: only the person's own
// are listed (/state), and a shared command names who made it, never its
// chat.
import type { ViewCtx } from "./types.js";
import { createEffect, createRoot, createSignal, html, insert } from "./solid.js";
import { say, useChat, world } from "./chat.js";
import type { ChatSummary, Command, TicketRow } from "./chat.js";
import { openCommands, sourceOf } from "./commands.js";
import { onSubmit, sendForm } from "./forms.js";

/** One row the autocomplete offers. */
export interface Suggestion {
  insert: string;
  label: string;
  sub: string;
  src: string;
}

/** What the autocomplete reads: the person's world as /state and /tickets last said it. */
export interface SuggestFrom {
  login: string;
  here: string;
  commands: readonly Command[];
  chats: readonly ChatSummary[];
  tickets: readonly TicketRow[];
}

/**
 * What the autocomplete offers for the text before the caret: the
 * commands after a "/" at the very start, the person's own chats and the
 * tickets after a "#". Null when it offers nothing there. Pure.
 * @param {string} upto @param {SuggestFrom} from
 */
export function suggest(upto: string, from: SuggestFrom): { start: number; end: number; items: Suggestion[] } | null {
  const slash = upto.match(/^\/([a-z0-9-]*)$/i);
  const hash = upto.match(/(^|\s)#([a-z0-9]*)$/i);
  if (slash) {
    const w = (slash[1] ?? "").toLowerCase();
    const items = from.commands
      .filter((c) => c.name.startsWith(w))
      .map((c) => ({ insert: "/" + c.name + " ", label: "/" + c.name, sub: c.text, src: sourceOf(c, from.login) }));
    return items.length ? { start: 0, end: upto.length, items } : null;
  }
  if (!hash) return null;
  const w = (hash[2] ?? "").toLowerCase();
  const chats = from.chats
    .filter((c) => c.cid !== from.here && (c.title || c.kind !== "wizard"))
    .filter((c) => c.cid.startsWith(w) || (c.title || "").toLowerCase().includes(w) || c.helper.toLowerCase().startsWith(w))
    .slice(0, 4)
    .map((c) => ({ insert: c.helper + "#" + c.cid + " ", label: c.helper + "#" + c.cid, sub: c.title || "New chat", src: "your chat" }));
  const tickets = from.tickets
    .filter((t) => String(t.n).startsWith(w) || t.title.toLowerCase().includes(w))
    .slice(0, 5)
    .map((t) => ({ insert: "#" + t.n + " ", label: "#" + t.n, sub: t.title, src: "ticket" + (t.says ? " · " + t.says : "") }));
  const items = chats.concat(tickets);
  return items.length ? { start: upto.length - w.length - 1, end: upto.length, items } : null;
}

/**
 * What the box asks for: anything about the ticket of a ticket's chat, how
 * the work goes while it is frozen, and in its own words otherwise. Pure.
 * @param {number | null} n @param {readonly TicketRow[]} tickets
 */
export function placeholderOf(n: number | null, tickets: readonly TicketRow[]): string {
  if (!n) return "Tell me what you need, in your own words";
  const t = tickets.find((x) => x.n === n);
  return t && t.frozen ? "Ask how the work on #" + n + " is going" : "Ask anything about #" + n;
}

/** The box: sending, the page's own commands, and the autocomplete. */
export function mountComposer(ctx: ViewCtx): void {
  const d = ctx.document;
  const form = d.getElementById("obeya-compose") as HTMLFormElement | null;
  const box = d.getElementById("obeya-box") as HTMLTextAreaElement | null;
  const ac = d.getElementById("obeya-ac");
  if (!form || !box || !ac) return;
  const toast = (t: string): void => {
    if (typeof ctx.toast === "function") ctx.toast(t);
  };
  const chat = useChat();
  const [items, setItems] = createSignal<Suggestion[]>([]);
  const [at, setAt] = createSignal(0);
  let token: { start: number; end: number } | null = null;

  const fit = (): void => {
    // Measured with its row held as high as it is: else the lines above come
    // down for that moment, and the newest is no longer in sight.
    form.style.minHeight = form.offsetHeight + "px";
    box.style.height = "auto";
    if (box.scrollHeight) box.style.height = box.scrollHeight + "px";
    form.style.minHeight = "";
  };
  const acClose = (): void => {
    token = null;
    setItems([]);
    box.setAttribute("aria-expanded", "false");
  };
  const acUpdate = (): void => {
    const upto = box.value.slice(0, box.selectionStart ?? box.value.length);
    const w = world();
    const s = suggest(upto, { login: w.login, here: chat.state.cid, commands: w.commands, chats: w.chats, tickets: w.tickets });
    if (!s) return acClose();
    token = { start: s.start, end: s.end };
    setAt(Math.min(at(), s.items.length - 1));
    setItems(s.items);
    box.setAttribute("aria-expanded", "true");
  };
  const acPick = (i: number): void => {
    const x = items()[i];
    if (!x || !token) return;
    box.value = box.value.slice(0, token.start) + x.insert + box.value.slice(token.end);
    const to = token.start + x.insert.length;
    box.setSelectionRange(to, to);
    acClose();
    fit();
    box.focus();
  };

  createRoot(() => {
    insert(ac, () => {
      const list = items();
      const sel = at();
      return list.map((x, i) => {
        const r = html`<button class="obeya-ac-row" type="button" role="option" aria-selected=${String(i === sel)}><span class="obeya-ac-main"><b>${x.label}</b><span>${x.sub}</span></span><span class="obeya-ac-src">${x.src}</span></button>` as HTMLButtonElement;
        r.addEventListener("mousedown", (e) => {
          e.preventDefault();
          acPick(i);
        });
        return r;
      });
    });
    createEffect(
      () => items().length,
      (n: number) => {
        ac.hidden = n === 0;
      },
    );
    // The box asks for what the chat on screen is about.
    createEffect(
      () => [chat.state.rev, chat.state.ticket] as const,
      ([, n]) => {
        box.placeholder = placeholderOf(n, world().tickets);
      },
    );
  });

  box.addEventListener("input", () => {
    setAt(0);
    acUpdate();
    fit();
  });
  box.addEventListener("click", acUpdate);
  box.addEventListener("blur", () => setTimeout(acClose, 120));
  box.addEventListener(
    "keydown",
    (e) => {
      const n = items().length;
      if (n && !ac.hidden) {
        if (e.key === "ArrowDown") {
          e.preventDefault();
          setAt((at() + 1) % n);
          return;
        }
        if (e.key === "ArrowUp") {
          e.preventDefault();
          setAt((at() - 1 + n) % n);
          return;
        }
        if (e.key === "Enter" || e.key === "Tab") {
          e.preventDefault();
          e.stopImmediatePropagation();
          acPick(at());
          return;
        }
        if (e.key === "Escape") {
          e.preventDefault();
          acClose();
          return;
        }
      }
      if (e.key === "Enter" && !e.shiftKey && !e.isComposing) {
        e.preventDefault();
        sendForm(form);
      }
    },
    true,
  );

  onSubmit(form, () => {
    acClose();
    const text = box.value.trim();
    if (!text) return;
    const find = text.match(/^\/find\s*(.*)$/s);
    // The search field is the side's; without it the words stay in the box.
    const q = find ? (d.getElementById("obeya-q") as HTMLInputElement | null) : null;
    if (find && !q) return toast("Search is not on this page.");
    box.value = "";
    fit();
    if (text === "/commands" || text.startsWith("/commands ")) return openCommands(d);
    if (find && q) {
      // The words go to the search as if typed there.
      q.value = (find[1] ?? "").trim();
      d.body.classList.add("obeya-search-open");
      q.focus();
      q.dispatchEvent(new (d.defaultView as Window & typeof globalThis).Event("input"));
      return;
    }
    void say(text).then((r) => {
      if (r.ok) return;
      // The words come back to the box unless the person has typed anew.
      if (!box.value) {
        box.value = text;
        fit();
      }
      if (r.said) toast(r.said);
    });
  });
}
