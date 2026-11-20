// The Milestones board, in the wide sheet: current, next and the backlog.
import { island } from "./kit/island.js";
import { css } from "./obeya-kit.js";

css("obeya-board");
island("obeya-board", { load: () => import("./obeya-board.render.js") });
