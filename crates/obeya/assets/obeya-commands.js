// The Commands view, in the sheet: built in, the person's own, and shared ones.
import { island } from "./kit/island.js";
import { css } from "./obeya-kit.js";

css("obeya-commands");
island("obeya-commands", { load: () => import("./obeya-commands.render.js") });
