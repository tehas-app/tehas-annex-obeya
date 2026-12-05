// The top bar's model: counts per stage, the current release and the one
// worked toward, and the pins. Pure.
import { STAGES, shipped } from "./obeya-stage-words.js";
import { isNext, minor, releasesSaid, segs } from "./obeya-text.js";
import { placeOf } from "./obeya-store.js";

/** @param {import("./obeya-types").State} s */
export function model(s) {
  const ts = s.tickets || [];
  const counts = STAGES.map(([k]) => ts.filter((t) => t.stage === k).length);
  const r = s.releases, no = r ? "" : releasesSaid(s.releasesError), said = r ? "" : s.noReleases || no;
  const cur = placeOf(s, "current"), next = placeOf(s, "next"), current = cur?.title || null, toward = next?.title || null;
  const work = segs(ts.filter((t) => isNext(t.release))).map(([, n, w]) => n + " " + w).join(", ");
  const pins = s.chats.filter((c) => s.pins.includes(c.cid));
  return {
    counts, open: ts.filter((t) => !shipped(t.stage)).length, read: !!s.tickets,
    current, toward, tag: current ? minor(current) : no ? "Unreadable" : "–", word: no ? "" : "Current ",
    title: said || (r ? (current ? "Current release: " + current + ". " : "No release yet. ") : "") + (toward ? "Working on " + toward + ": " + work : ""),
    label: "Milestones. " + (said || (!r ? "Releases not read yet" : current ? "Current release: " + current : "No release yet")),
    pins: pins.length, news: pins.some((c) => c.unread), mega: s.mega,
  };
}
