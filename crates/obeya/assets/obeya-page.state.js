// The person's state as the page knows it, one tehas kit page store
// (kit/state.js): what /state and the live stream said, what is open, and
// which presses are on their way. Islands read it reactively; only the
// page's controller writes it, through `patch`. Writes land together on the
// next microtask, so a press can show it is busy on the very button pressed
// before anything is drawn again.
import { pageStore } from "./kit/state.js";

/** @typedef {import("./obeya-store.js").State} State */

/** The state before /state is read. @returns {State} */
export const blank = () => ({
  login: "", factory: "", base: "", version: "", attachments: false, canFile: true,
  phase: "loading", error: "", skew: 0, chats: [], pins: [], anchors: { tasks: false, milestones: false }, recent: [], needs: [], commands: [],
  tickets: null, readable: true, down: false, releases: null, releasesError: "",
  cur: { cid: null, n: null, chat: null, lines: [], missing: false, loading: false, found: null },
  view: null, mega: null, tab: "chats", sheet: null, list: null, listQ: "", listHits: null, q: "", hits: null, searching: false, folded: false,
  busy: {}, uploads: [], prefill: null,
});

export const usePage = pageStore("obeya-page", {
  state: blank,
  actions: (set) => ({
    /** Replaces the named top-level parts of the state. @param {Partial<State>} p */
    patch(p) { set((d) => { Object.assign(d, p); }); },
  }),
});
