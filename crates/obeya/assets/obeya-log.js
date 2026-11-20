// The logbook column: the issue of the chat's filed ticket as the tracker
// has it, beside the chat on a wide screen. Loaded once such a chat opens.
import { island } from "./kit/island.js";
import { css } from "./obeya-kit.js";

css("obeya-log");
island("obeya-log", { load: () => import("./obeya-log.render.js") });
