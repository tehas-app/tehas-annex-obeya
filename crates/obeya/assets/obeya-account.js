// The account menu: who is signed in, Commands, clearing one's history, signing out.
import { island } from "./obeya-kit.js";
import { model } from "./obeya-account.model.js";
import { mount } from "./obeya-account.render.js";

/** @param {Window & typeof globalThis} w @param {import("./obeya-kit.js").Store} store */
export const define = (w, store) => island(w, store, "obeya-account", model, mount, true);
