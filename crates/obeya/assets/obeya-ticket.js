// The ticket view, in the sheet: its text, progress and comments. Its
// presses are under the chat's box.
import { island } from "./kit/island.js";
import { css } from "./obeya-kit.js";

css("obeya-ticket");
island("obeya-ticket", { load: () => import("./obeya-ticket.render.js") });
