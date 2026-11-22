# Parked: the Prototype stage

The progress line's Prototype stage, taken out by D22 (tehas-obeya#80,
2026-11-22) because tehas 2.0 removes the Protolab (tehas step T14) and
industry 2.0 drops the stage from the ticket page (tehas-industry#1577).
The owner means to bring it back later. This page records what Obeya did
with it up to that pull request, so it can return as it was or better.

## What a person saw

Every ticket's progress line had six stages: Prototype, In line,
Blueprint, Production, Review, Shipped. The line was drawn in the chat
(the tracker under a ticket's line), in the ticket view, and folded in the
logbook.

- **Prototype** came first. In every ticket Obeya showed, it was skipped:
  the mark `skip`, the small text "none". A skipped stage drew its ring
  dashed, and its name and small text faint, like a stage still to do.
- **A closed ticket** (D15) kept the skipped stage as skipped, and turned
  every other stage to "to do": closing is not shipping.
- **The stage the ticket is at** was the last stage that was neither
  skipped nor to do; a skipped stage was never "the stage it is at".
- No ticket in the prototype or the fixture ever had the Prototype stage
  done, now or waiting, so Obeya never designed how a live prototype looks.
  That is the first thing to design when it returns: what a prototype
  shows while it runs (its turns, its steps), whether a person can look at
  it, and what moves a ticket from Prototype to In line.

## Where it lived

As of the branch before #81 (`refactor/coding-standard-v2` at b05e1d8 or
earlier; the removal is tehas-obeya#81):

- **Industry's view** (`/obeya/f/<f>/ticket/<n>`): `progress.stages[0]`
  was `{key: "proto", name: "Prototype", mark: "skip", fact: {text: "none"}}`,
  and `progress.detail.at` counted it, so every index was one higher than
  now. Obeya read the stages as industry sent them.
- **Pages** (`crates/obeya/assets`):
  - `obeya-progress.js`: the stages drawn from a ticket's stage alone,
    when the view has no progress:
    `KEYS = ["proto", "line", "plan", "prod", "review", "ship"]`,
    `NAMES = ["Prototype", "In line", "Blueprint", "Production", "Review", "Shipped"]`,
    and each stage's marks starting with `"skip"`, for example
    `queue: ["skip", "now"]`, `build: ["skip", "done", "done", "now"]`,
    `ship: ["skip", "done", "done", "done", "done", "done"]`.
  - `obeya-text.js` `closedStages`: `mark: x.mark === "skip" ? "skip" : "todo"`.
  - `obeya.css`: `.obeya-sn.obeya-skip .obeya-ring { border-style: dashed }`,
    and `.obeya-sn.obeya-skip b, .obeya-sn.obeya-skip small` faint, as
    `.obeya-sn.obeya-todo b`.
  - The stage's colour, `--stage-proto` and `--stage-proto-soft`, is tehas's
    theme token. It stays, and the blueprint and several accents use it.
- **Prototype** (`prototype/index.html`): `PSTAGES` began with
  `["proto", "Prototype"]`; each kind's `marks` began with `"skip"` and its
  `smalls` with `"none"`; a closed ticket mapped `skip` to `skip` and the
  rest to `todo`; the current stage's index skipped `skip`. The same two
  CSS rules as the pages.
- **Fixture** (`crates/obeya/src/fixture.rs`): five progress lines
  (building, planning, shipped, ready to merge, the blueprint's question),
  each with `("proto", "Prototype")` first, marked `skip` with "none", and
  `detail.at` one higher.
- **Oracle** (`prototype/oracle/scenarios.js`): "the tracker in a chat
  keeps the name of the stage the ticket is at" counted six stages.
- **Industry's samples** (`crates/obeya/tests/industry-samples/`): the
  `ticket*.json` samples and the `act*.json` samples with a progress line
  carried the stage until the refresh at #1577's merge commit.

## Bringing it back

1. tehas brings back the Protolab, and industry puts the stage back in the
   ticket view's progress, with what the stage carries while it runs, as an
   Obeya issue under industry's contract (`docs/contract.md`, industry).
2. The prototype first (AGENTS rule 1): the six stages again, the skipped
   look, and the new design for a stage that runs. The oracle scenario for
   it, and a decision that supersedes D22.
3. Then the built Obeya: the places above. Reverting #81's code changes
   (not this page) gives back exactly what was there; the new design goes
   on top of it.
