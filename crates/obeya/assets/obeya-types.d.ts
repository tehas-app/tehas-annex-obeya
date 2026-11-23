// The types the pages name, for tsc only. Never served (build.rs serves no
// .d.ts), so the bytes a type takes reach no browser; a module names them
// with `@import { ... } from "./obeya-types"`.

import type { model, pressOf } from "./obeya-board.model.js";

// A chat as the page lists it (obeya-store.js names it Chat for the models).
export type Chat = {
  cid: string; helper: string; title: string | null; kind: string; ticket: number | null;
  draft: string; filed: number | null; joined?: boolean; pinned: boolean; unread: string | null; busy: boolean;
  waiting: boolean; at: number; version: number;
};

// The releases, as the server passes them on once it has read them
// (src/answers.rs, `Releases` and `plain_presses`). The release presses are
// null when they do not read; each kind is left as it came, for the board's
// model to read again (soundOffer), as a press is never taken as on.
export type Pin = { issue?: number | null; epic?: number | null };
export type Unit = {
  pin: Pin; title: string; fixed: boolean; frozen: boolean; urgent: boolean; pinned: boolean;
  tickets: { issue: number; title: string; stage: string; urgent: boolean; chosen: boolean }[];
};
export type Slot = {
  slot: string; number: number | null; title: string | null; version: string | null;
  open: number; cap: number | null; units: Unit[];
};
export type Offers = { minor: unknown; patch: unknown } | null;
export type Releases = { slots: Slot[]; basis: string; release: Offers };

// An Auto release plan (src/answers.rs, `Planned`): the board it makes and
// how much moves.
export type PlanUnit = { pin: Pin; tickets: { issue: number; stage: string; urgent: boolean }[] };
export type Planned = {
  plan: { board: Record<string, PlanUnit[]>; moves: unknown[]; basis: string };
  moved: number; urgent: number;
};

// The board's model. A unit as the board or a plan gives it: a plan's has
// no title or marks.
export type Source = {
  pin: Pin; title?: string; frozen?: boolean; pinned?: boolean;
  tickets: { issue: number; title?: string; stage: string; urgent: boolean }[];
};
// A ticket's card. One not finished has its place in the factory's order.
export type Card = {
  n: number; title: string; stage: string; words: string; urgent: boolean; frozen: boolean;
  from: string | null; rank?: number;
};
// Closed, waiting for the releases or unable to read them, or shown.
export type Board = ReturnType<typeof model>;
export type Press = ReturnType<typeof pressOf>;
// The board shown. Its presses are on the heads of current and next only.
export type Shown = Omit<Extract<Board, { cols: unknown[] }>, "presses"> & { presses: Partial<Record<string, Press>> };
export type Col = Shown["cols"][number];
// A ticket on its own or an epic, as the board draws it.
export type BoardUnit = Col["units"][number];

// A release kind as industry offers it, once it reads whole (soundOffer),
// and its release roll (soundRoll, D13).
export type Can = { can: boolean; why: string | null };
export type Roll = {
  mode: "off" | "prepare"; state: "off" | "waiting" | "due" | "prepared";
  at: string | null; why: string | null; auto: boolean;
};
type OfferBase = {
  prepare: Can; release: Can; version: string | null; notes: string | null;
  changes: { issue: number; title: string; kind: string }[];
  uat: { state: string; url?: unknown } | null; roll?: unknown;
};
type Pull = { number: number; url: string };
export type Offer = (OfferBase & { state: "none"; pull: Pull | null }) | (OfferBase & { state: "prepared"; pull: Pull });
