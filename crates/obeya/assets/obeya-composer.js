// The message box, with autocomplete for commands, tickets and chats, and files.
import { island } from "./kit/island.js";
import { keepFocus } from "./obeya-kit.js";

island("obeya-composer", { load: keepFocus("obeya-composer", () => import("./obeya-composer.render.js")) });
