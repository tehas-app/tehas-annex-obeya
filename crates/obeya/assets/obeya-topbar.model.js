// The top bar's model: counts per stage, the live release and the pins. Pure.
import { STAGES, segs } from "./obeya-text.js";

/** @param {import("./obeya-store.js").State} s */
export function model(s) {
  const ts = s.tickets || [];
  const counts = STAGES.map(([k]) => ts.filter((t) => t.stage === k).length);
  const r = s.releases || {};
  const cur = (r.slots || []).find((/** @type {any} */ x) => x.slot === "current");
  const pins = s.chats.filter((c) => s.pins.includes(c.cid));
  return {
    counts, open: counts.slice(0, 5).reduce((a, b) => a + b, 0), read: !!s.tickets,
    live: r.live ? r.live.title : null, current: cur ? cur.title : null,
    segs: segs(ts.filter((t) => t.release === "current")).map(([, n, w]) => n + " " + w).join(", "),
    pins: pins.length, news: pins.some((c) => c.unread), mega: s.mega,
  };
}
