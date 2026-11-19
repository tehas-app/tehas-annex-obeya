// The message box, with autocomplete for commands, tickets and chats, and files.
import { island } from "./kit/island.js";

island("obeya-composer", { load: () => import("./obeya-composer.render.js") });
