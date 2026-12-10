// The person's state in the page, in the kit's page store (the tehas
// kit's host/fun/kit/state.js, vendored at the tag its MANIFEST names):
// one store per page, which the islands and parts read reactively and
// write only through its actions, the kit's page-state rule (host/docs/
// frontend.md, "Page state"). This holds the room's fields alone, with no
// network, clock or files inside (std4 R3, R13); each later part keeps
// its own state beside these.

import { pageStore } from "./state.js";
import type { PageStore, RoomState } from "./types.js";

/** The state before /state is read. @returns {RoomState} */
export const blank = (): RoomState => ({
  phase: "loading",
  login: "",
  factory: "",
  needs: [],
  repo: "",
  error: "",
  experimental: false,
  toured: null,
  canFile: false,
});

/**
 * The room's page store: the first use on the page makes it, and every
 * later one gets the same object (state.js); `patch` writes, one write,
 * and a reactive read sees it on the next microtask.
 */
export const useRoom: () => PageStore = pageStore("room", {
  state: () => blank(),
  actions: (set) => ({
    /** Replaces the named parts of the person's state. @param {Partial<RoomState>} p */
    patch(p: Partial<RoomState>): void {
      set((d) => {
        Object.assign(d, p);
      });
    },
  }),
});
