// Anchored menus: Tasks or Milestones kept open as a slim band under the bar.
import { island } from "./kit/island.js";
import { css } from "./obeya-kit.js";

css("obeya-dock");
island("obeya-dock", { load: () => import("./obeya-dock.render.js") });
