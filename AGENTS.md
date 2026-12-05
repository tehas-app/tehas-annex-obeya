# AGENTS.md

This repository follows tehas-standard v3 (`.tehas/tehas.toml`):
https://github.com/tehas-app/tehas-standard/tree/v3/v3
It follows the v3 line: each run of the architecture test resolves the
line's latest stamp. Following it is not conformance, which the standard's
references grant in a clean round.

Rules for agents working in this repository.

## What this is

Tehas obeya: a factory's big room. A person sits in, asks how the work
stands, talks it through, and decides where it goes. It is a pluggable piece
of tehas (the factory, `tehas-app/tehas-factory`) and tehas-industry (which runs
several factories, `tehas-app/tehas-industry`). Start a session with
`docs/handover.md`.

## Hard rules

1. **The prototype is the oracle.** `prototype/index.html` is the reference
   for how Obeya behaves and looks. `prototype/oracle/scenarios.js` holds its
   behaviour as named scenarios with checks. The built Obeya replays the
   same scenarios against its own pages. Where the two disagree, the built
   one is wrong, unless a decision in `docs/decisions.md` changes the
   prototype first, and then both change in the same pull request.
2. **Pluggable, through industry only.** Obeya never touches a factory's
   files or runs `tehas`. It asks industry, and industry reaches factories
   only through the factory API. Industry owns the queue, the releases and
   every press on a ticket; Obeya shows them and asks for changes as the
   person. It pushes views to a factory's dashboard only through industry's
   host bridge. If something is needed from tehas or industry, propose it
   in that repository. See `docs/architecture.md`.
3. **Private by default.** Chats are one-to-one, each person's own; rooms
   are the one shared kind, and draw on no one's own chats or memory. Search
   and the helpers draw only on the person's own chats and memory and the
   factory's tickets, and never quote or hint at another person's. Nothing
   personal goes into the host bridge, which is public. Removing a chat or
   clearing one's history removes it from search and memory in the same
   step.
4. **Fail closed.** A missing or malformed setting stops Obeya before it
   serves a page. What cannot be read is shown as unreadable, never guessed.
5. **Pure decisions are pure functions** with their own tests: no network,
   clock or files inside them. The release rules (Auto release, the refill,
   epics as one, the cap of ten) belong in industry's `queue` crate.
6. **No secrets in the repository,** and no tokens in command lines, logs or
   pages.
7. **Nothing merges on its own.** Open a pull request and stop. Tags,
   releases and deploys are the owner's.

## Style

Plain and direct prose, short sentences, no em dashes, no hype. Comments
explain why, and only when the code does not say it.

In the product's words: polite and professional, short and plain. No
exclamation marks, no "glad to help", no apologies or praise, no code
names, routes or timings. Tracker-agnostic: "File 4 tickets", "Open the
issue", never "on GitHub".

The architecture is the browser's own, whatever library draws the page:
islands, each a custom element (a web component) that loads its render
module when it is needed, on a page of native features first: `<dialog>`,
`<details>`, `<select>`, form validation, `inert`, the History API, the Web
Animations API. Pages are JavaScript modules with JSDoc types, as in
tehas-industry's workshop, with no build step.

Solid (Solid 2, from the tehas kit) is the chosen front-end library. It
draws inside the islands with the `html` template, keeps interface state
in the kit's page store, and reads the server through the kit's feeds,
stream and presses (tehas `host/docs/frontend.md`). It was chosen because
it supports this architecture: no virtual DOM, no shadow DOM, no router or
build of its own, and nothing that replaces a native element. Use no other
framework, and nothing of Solid's that would take over what the browser or
the islands already do.

Everything shows it is busy: a press greys out and turns, lists show
placeholders while they load, and work goes on in the background when the
person moves to another chat.

## How UI work goes

The owner's method for changing the interface, in three steps:

1. **Bring the prototype up to the code first, if it is behind.** Where the
   built Obeya has moved on, make `prototype/index.html` show it as built,
   so the design starts from what people see.
2. **Design in the prototype, fast.** Make the interface change there and
   show it to the owner over the LAN, round after round. Do not stop for
   deep checks between rounds: the aim is velocity while the design moves.
3. **Then build it in the codebase, with every check.** Once the design is
   settled, build the change in the built Obeya, with its scenarios in
   the oracle, and the full checks below before the pull request opens.
   The prototype and the built Obeya agree again when it merges (hard
   rule 1).

## Coding standard

`.tehas/tehas.toml`, its `[standard]` table's `version`, says which
standard this repository follows. It said `v1` until the refactoring on
`refactor/coding-standard-v2` was done
(`docs/plans/2026-11-21-coding-standard-v2.md`); it said `v2`, the
architecture method (tehas-docs, `wiki/decisions/architecture-method.md`).
It says `v3` now, which keeps R1 to R10 and adds R11 to R16 for the pages
(the kit, typed sources, pure models): their checks are the v3 section of
`.tehas/architecture.toml`. The standard is about where knowledge lives,
not the code style, which stays as "Style" says. The rules in short:

- R1 one owner for each piece of knowledge: industry's routes, headers,
  statuses and sentences, the gateway's wire, a store's layout, a set of
  state words, the page API's routes;
- R2 outside systems behind ports in Obeya's terms (industry, the model
  gateway, memory), the adapter alone knowing the supplier;
- R3 a pure core (the decisions in `decide`, `plain`, `bridge`,
  `related`), effects at the edge;
- R4 typed seams: no `serde_json::Value` across one, and no JavaScript
  object of unknown shape past the page's data module;
- R5 deep modules, grouped by what they know, no pass-throughs;
- R6 failures, retries and time limits in the adapter, a few named
  outcomes out of it;
- R7 tests at the interface: the fixture and the tests' fakes answer the
  ports, and only the adapters' contract tests name a supplier's paths,
  on recorded samples;
- R8 dependencies point inward;
- R9 expand, then contract;
- R10 small steps that keep behaviour, the oracle unchanged.

The architecture test, `python3 -I scripts/architecture.py`, holds the
counts in `.tehas/architecture.toml`, with its own tests in
`scripts/architecture_test.py`. The script is the same file in every
tehas repository: a change to it is made in all of them together, never in
this copy alone. So is its test file. Obeya's own tests of its patterns
are in `scripts/page_models_pure_test.py`. A count may not rise, the pull request that lowers one
lowers its `max`, a `max` above 0 says `why`, and a changed scope says a
new `why`. At `v1` it is skipped; on a pull request into the branch it
runs with `--force --base origin/refactor/coding-standard-v2`, in CI and
by hand. The knowledge map, the contract, the departures and the grades
are in `docs/architecture.md`, and the rubric graders read is
`docs/architecture-rubric.md`. Review every pull request into the
branch, and every one from `v2` on, against the questions in
`docs/architecture-review.md`, and answer them in the pull request.

## Running things

- The prototype: open `prototype/index.html`, or serve it. Dev servers bind
  to `0.0.0.0`, so the owner can open them over the LAN:
  `python3 -m http.server 8765 --bind 0.0.0.0 --directory prototype`.
- The oracle on the prototype: `cd prototype/oracle && npm install && npm
  test`. One scenario waits about 40 seconds for the sample news; the
  whole run takes about two minutes.
- The oracle on the built Obeya: `cd prototype/oracle && npm run
  test:built`. It builds `tehas-obeya` with cargo, starts it in fixture
  mode on a free port, runs the same scenarios against the built pages,
  then checks signing in end to end against a stand-in for industry.
  `node run.js --built board` runs only the scenarios named "board";
  `OBEYA_BASE_URL=http://127.0.0.1:8766 npm test` uses a fixture already
  serving there.
- The built Obeya in a real browser: `cd prototype/oracle && npm run
  test:browser`. It opens every view's address in headless Chromium at
  390 px and 1280 px and checks for errors, CSP violations, a sideways
  scroll, focus through the top bar, reload, back and forward. Without a
  browser it says SKIPPED; install one for yourself with
  `npx playwright@1.49.1 install chromium`, or name one in `OBEYA_BROWSER`.
- The program: `cargo fmt --all --check`, `cargo clippy --locked
  --all-targets -- -D warnings` and `cargo test --locked`. The pages:
  `node --test test/*.test.mjs` in `crates/obeya/assets`, and the tsc
  check in the README.
- The architecture test: `python3 -I scripts/architecture.py`
  (`--base origin/main` as CI runs it on a pull request into main, and
  `--force --base origin/refactor/coding-standard-v2` into the branch),
  and its own tests, `python3 -I scripts/architecture_test.py` and
  `python3 -I scripts/page_models_pure_test.py`. What it
  holds is under "Coding standard".
- All of these pass, the oracle on both, before a pull request opens.
- A change to the prototype adds or updates the scenario that shows it.
- The tour is Obeya's documentation (decision D4). A change that adds,
  moves or renames a part of the page updates its part of the tour, `TOUR`
  in the prototype and in `crates/obeya/assets/obeya-tour.js`, in the same
  pull request. The tour scenario fails while a step points at nothing.
