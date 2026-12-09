// The Milestones menu and the no-board state (U2): the stub U0 lays down so the shared files never wait on a
// later unit. The page wires this mount in (app.ts); the drawing is the
// unit's own to fill.
import type { ViewCtx } from "./types.js";
import { createRoot } from "./solid.js";

export function mountMilestones(ctx: ViewCtx): void {
  // A Solid root of its own: what the unit draws in when it fills
  // this mount (AGENTS.md).
  createRoot(() => {
    void ctx;
  });
}
