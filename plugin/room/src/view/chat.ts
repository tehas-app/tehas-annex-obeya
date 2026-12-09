// The chat (U6): its messages, the hello, the choices and the copy. U0
// lays down the one part the first view must show, the hello with the
// greeting by login, on a new chat; the messages, the bot, the notes and
// the rest of the hello are U6's to fill. The hello is a Solid root (the
// kit's html template, AGENTS.md), and its words are the page's own, made
// from what /state last answered (hard rule 4: nothing guessed, no sample
// sentence written into the built page).
import type { RoomState, ViewCtx } from "./types.js";
import { createRoot, createSignal, html, insert } from "./solid.js";
import { hour, NOTHING_NEEDS } from "./text.js";
import { baseOf, followRoute, routeFromLocation } from "./route.js";

/** What the hello says of the needs, in the page's own words. @param {RoomState} s */
function needsSaid(s: RoomState): string {
  const n = s.needs.length;
  if (n === 0) return NOTHING_NEEDS;
  return n + (n === 1 ? " thing needs you." : " things need you.");
}

/** The hello of a new chat: the helper, the hour's greeting, its words. */
export function mountChat(ctx: ViewCtx): void {
  const d = ctx.document;
  const w = d.defaultView;
  const stream = d.getElementById("obeya-stream");
  if (!stream || !w) return;
  const read = (): ReturnType<typeof routeFromLocation> => routeFromLocation(w.location, baseOf(d));
  const [route, setRoute] = createSignal(read());
  followRoute(w, setRoute); // every step and every write of the view's own, read under the base as read does
  createRoot(() => {
    insert(stream, () => {
      if (route().chat) return null; // a chat of its own is U6's to draw
      const s = ctx.store.state;
      return html`<div class="obeya-hello">
        <svg class="obeya-hello-face" viewBox="0 0 40 40" aria-hidden="true"><use href="#obeya-face"></use></svg>
        <h1>${hour(new Date())}, ${s.login ? html`<span class="obeya-mention">@${s.login}</span><span class="obeya-period">.</span>` : null}</h1>
        ${s.phase === "ready" ? html`<p>${needsSaid(s)}</p>` : null}
      </div>`;
    });
  });
}
