// The Milestones board, in the wide sheet: current, next and the backlog.
import { island } from "./obeya-kit.js";
import { model } from "./obeya-board.model.js";
import { mount } from "./obeya-board.render.js";

/** @param {Window & typeof globalThis} w @param {import("./obeya-kit.js").Store} store */
export const define = (w, store) => island(w, store, "obeya-board", model, mount, true);
