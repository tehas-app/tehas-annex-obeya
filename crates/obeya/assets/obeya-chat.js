// The chat in view: its header, the ticket's progress and the lines.
import { island } from "./kit/island.js";

island("obeya-chat", { load: () => import("./obeya-chat.render.js") });
