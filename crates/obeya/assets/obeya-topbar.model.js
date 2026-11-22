// The top bar's model: counts per stage, the current release and the one
// worked toward, and the pins. Pure.
import { STAGES, minor, segs } from "./obeya-text.js";

/** @param {import("./obeya-store.js").State} s */
export function model(s) {
  const ts = s.tickets || [];
  const counts = STAGES.map(([k]) => ts.filter((t) => t.stage === k).length);
  const r = s.releases || {};
  const slot = (/** @type {string} */ w) => (r.slots || []).find((/** @type {any} */ x) => x.slot === w);
  const cur = slot("current"), next = slot("next"), current = cur ? cur.title || null : null, toward = next ? next.title || null : null;
  const work = segs(ts.filter((t) => t.release === "next")).map(([, n, w]) => n + " " + w).join(", ");
  const pins = s.chats.filter((c) => s.pins.includes(c.cid));
  return {
    counts, open: counts.slice(0, 6).reduce((a, b) => a + b, 0), read: !!s.tickets,
    current, toward, tag: current ? minor(current) : "–",
    title: (r.slots ? (current ? "Current release: " + current + ". " : "No release yet. ") : "") + (toward ? "Working on " + toward + ": " + work : ""),
    label: "Milestones. " + (!r.slots ? "Releases not read yet" : current ? "Current release: " + current : "No release yet"),
    pins: pins.length, news: pins.some((c) => c.unread), mega: s.mega,
  };
}
