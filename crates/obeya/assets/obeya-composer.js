// The message box, with autocomplete for commands, tickets and chats, and files.
import { island } from "./obeya-kit.js";
import { model } from "./obeya-composer.model.js";
import { mount } from "./obeya-composer.render.js";

/** @param {Window & typeof globalThis} w @param {import("./obeya-kit.js").Store} store */
export const define = (w, store) => island(w, store, "obeya-composer", model, mount);
