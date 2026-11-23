# Handover: Obeya to coding standard v2, for v1.0.0

Date: 2026-11-21. Status: forked from v0.6.3 (a38547a3), at O1. Start
a session on this work here, not in `docs/handover.md`.

The owner's direction (2026-11-21): tehas-obeya is the first codebase of
the tehas system to move to **coding standard v2**, the architecture
method, and lands its **v1.0.0** in that structure. tehas and
tehas-industry follow in their v2.0.0; every other codebase over time.

- **v1** is whatever the code is now. There was no formal definition.
- **v2** is the architecture method: the rules R1 to R10 below, enforced
  by the architecture test and reviewed against
  `docs/architecture-review.md`. Its definition is in tehas-docs,
  `wiki/decisions/architecture-method.md`. This file carries what the
  work here needs, so a session can do it without that repository.

The aim is a more resilient architecture, **not a new code style**. The
style in `AGENTS.md` stays as it is. Keep it light: no rules on function
length or naming, no rewrite.

## Before the fork

The owner's call (2026-11-21): the open work lands first, then a
release, and the branch forks from that release.

1. **Merge #38** (answers-debug: answers tick, replies, pending presses,
   the experimental debug output) into main. It fixes #33 and #34.
2. **Merge #24** (rooms: shared chats) into main. Its base is
   `design/round-4`, not main, and it conflicts today: retarget it to
   main, bring it up to date and resolve the conflicts in its own branch,
   and let it pass every check before it merges.
3. **Wait for Obeya v0.6.3.** The release that carries both is the
   owner's to tag (AGENTS rule 7, `docs/releasing.md`). Do not fork
   before the tag `v0.6.3` exists.

## How the work runs

1. **Fork.** Create `refactor/coding-standard-v2` from the commit tagged
   `v0.6.3` and push it. Write the fork commit in the log at the end of
   this file. The counts in `architecture.toml` were taken at f9df0c64:
   run `python3 -I scripts/architecture.py --force` on the fork first
   and, if #38 or #24 moved a count, set the new numbers in the first
   pull request into the branch, each raised `max` with a `why` naming
   the pull request.
2. **Work in pull requests into the branch.** Each step below is one or
   more pull requests whose base is `refactor/coding-standard-v2`, each
   small, behaviour-keeping and green on its own. CI runs on them as on
   any pull request (`check.yml` runs for every base). Merge them into
   the branch as they pass (squash is fine there).
3. **New work stays off Obeya meanwhile** (the owner, 2026-11-21), from
   the fork until the branch merges. Nothing new is started on main.
4. **Port what lands on main.** If anything does reach main (a fix the
   owner lets through, a tehas vendor pull), merge `origin/main` into the
   branch in a pull request of its own, "Port main @ <sha>", as soon as it
   lands. Never rebase or force-push the branch: others' pull requests
   are based on it. Write each port in the log.
5. **Finish.** The last pull request into the branch writes `v2` in
   `.tehas/coding-standard` (below, "Done"). The branch then stays
   unmerged until the trio is tagged (below, "Released as a trio").
   Nothing is tagged from the branch, release candidates included; the
   owner says when anything is tagged (2026-11-22). When the trio is
   tagged, one pull request from `refactor/coding-standard-v2`
   into `main` is merged with **a merge commit**, not squashed, so the
   steps stay in main's history.

### Released as a trio

The owner changed the goal on 2026-11-21 (tehas-docs,
`wiki/decisions/architecture-method.md` §10.1). tehas-obeya 1.0.0,
tehas-industry 2.0.0 and tehas 2.0.0 are tagged together, as one trio.
For Obeya:

- **Main stays the stable line.** It keeps 0.6.x and ships patch
  releases (0.6.4 and on). Each is merged into the branch as a "Port
  main" pull request. The branch stays unmerged until the trio, even
  after it reaches `v2`.
- **Frozen until the trio.** New Obeya work stays off until the trio is
  tagged, so the 1.0.0 that ships is the one tested with the other two.
  Nothing is tagged from the branch, release candidates included
  (the owner, 2026-11-22). The final 1.0.0 waits for the owner's go-ahead together with the other two.
- **The gate.** Every rule at **conformant** in all three, graded by a
  fresh reviewer and confirmed by a person, with no departure or raised
  floor written to make a date. The contracts between the three are
  final: industry's `/obeya/*` routes, the host bridge and the gateway's
  wire as Obeya reads them. tehas-e2e passes the three tagged versions
  together.
- **Late inputs are expected.** A change industry makes to `/obeya/*`,
  the host bridge or the gateway's wire reaches Obeya as an issue before
  industry merges it, and lands on the branch before the trio. Obeya
  takes the kit of the tehas 2.0.0 it ships with, under its new name,
  tehas-factory.

While the branch is open, `.tehas/coding-standard` says `v1`, so CI
skips the architecture test. Run it yourself on every pull request into
the branch:

```
python3 -I scripts/architecture.py --force --base origin/refactor/coding-standard-v2
```

and keep `architecture.toml` honest: the pull request that lowers a
count lowers its `max` (the test says the new number). A `max` is never
raised without a new `why`.

## What must keep passing

Every pull request, as `AGENTS.md` says: `cargo fmt --all --check`,
`cargo clippy --locked --all-targets -- -D warnings`, `cargo test
--locked`, the pages' tsc check and `node --test test/*.test.mjs`, the
oracle on the prototype and on the built Obeya (`npm test`, `npm run
test:built`), and the browser check where a browser is at hand. **The
oracle is the arbiter of behaviour**: a refactoring step that changes a
scenario's outcome is wrong. Nothing a person sees changes in this work.

Hard rules that bind every step (AGENTS.md): Obeya reaches factories only
through industry; private by default; fail closed; pure decisions are
pure functions; no secrets; nothing merges into main on its own.

**Contracts that do not move.** The `/obeya/*` routes Obeya calls are
industry's; this work changes how Obeya calls them inside, never what it
sends or expects. The same for the gateway's wire, `config.json`, the
`tehas-obeya serve` command line and exit codes, the bridge fragment and
the stores' schema. If a step seems to need one of these to change, stop
and ask the owner.

## The rules (coding standard v2)

| Rule | Must hold |
| --- | --- |
| R1 One owner per piece of knowledge | A supplier's paths, fields, headers; a file's layout; a set of state words: each written in one module |
| R2 Ports in our terms | Outside systems behind traits named for what Obeya needs, not `call(method, path, Value)`; the adapter alone knows the supplier |
| R3 Pure core | Decisions are pure functions; effects at the edge |
| R4 Typed seams | No `serde_json::Value` across a seam; parse at the edge, every read field required, refuse what does not parse |
| R5 Deep modules (should) | Small public surface against what a module hides; group by knowledge, not by kind of code; no pass-throughs |
| R6 Failures in the adapter | Time limits, retries, edge cases as normal answers inside the adapter; a few named outcomes out of it |
| R7 Tests at the interface | Tests and the fixture drive the ports, never the supplier's paths; adapters have contract tests on recorded samples |
| R8 Inward dependencies | The core uses nothing of the shell or the adapters; the crate graph holds it once there are crates |
| R9 Expand, then contract | A new form beside the old, callers moved, the old removed |
| R10 Small steps | Behaviour kept; each step its own pull request |

## Where Obeya starts (at f9df0c64, v0.6.1)

The review behind this plan. Counts from grep, approximate.

**Already as v2 asks:** `answers.rs` parses industry's answers into types
with required fields and is tested on industry's own samples; `Memory` is
a port in Obeya's terms with two adapters; `decide`, `plain`, `bridge`,
`related` are pure; `config` fails closed; the web side is tested through
`App::handle`.

**Where it departs:**

- The `Industry` port is a transport: `call(method, path, session,
  Option<Value>) -> Answer { status, body: Value }` (src/industry.rs:81).
  Routes are written in industry.rs, web.rs and web/api.rs; web/api.rs:384
  builds `/obeya/f/{f}/{rest}` from the page's own path.
- `FixtureIndustry` answers by taking paths and query strings apart
  (src/fixture.rs:1380).
- `Model::ask` takes messages and tools as `&[Value]` (src/gateway.rs:56);
  the gateway's fields are built in turn.rs, tools.rs, store.rs and
  web/chat.rs.
- The core reads `Value` in places: `Places::from_releases`
  (decide.rs:216), `told_since_ready` (decide.rs:459).
- A chat line has no single type: the store hands lines, drafts and files
  out as `Value`, read again in web/api.rs, web/chat.rs, turn.rs, decide.
- `decide.rs` has about 140 public items grouped as "pure"; `store.rs`
  about 70.
- One crate; nothing but review holds the dependency direction.
- The fixture (2.7k lines) is in the program, behind `serve --fixture`.

**The architecture test's counts at the start** (`architecture.toml`):

| Check | Rule | Start | Aim |
| --- | --- | --- | --- |
| `industry-routes` | R1 | 2 | 0 |
| `industry-headers` | R1 | 0 | 0 |
| `fixture-routes` | R7 | 22 | 0 |
| `gateway-wire` | R2 | 26 | 0 |
| `untyped-signatures` | R4 | 106 | 0, or a floor written in `docs/architecture.md` |
| `untyped-fields` | R4 | 10 | 0, or a floor written |
| `core-effects` | R3 | 0 | 0 |
| `core-inward` | R8 | 0 | 0 |

A floor above 0 is allowed only where `Value` is the honest type (the
adapter's own parsing, the stored JSON column inside the store) and is
written down with its reason.

## The steps

In this order; O3 to O6 may overlap where a type and its port go
together. Each "Done when" is checked before the next step leans on it.

### O1. Map, contract and rubric

- A section **Knowledge map** in `docs/architecture.md` (the file keeps
  its plug-in design): each piece of knowledge, its owner, where else it
  is known today with counts; each port, its adapters, its fake.
- A section **Contract** in `docs/architecture.md`: what v1.0.0 freezes
  (the list under "Contracts that do not move"), each with the release
  it is frozen from.
- `docs/architecture-rubric.md`: the grading below, copied as is.
- A **Grades** table in `docs/architecture.md`, with the baseline grade
  (below) as its first row.
- More checks in `architecture.toml` where the map finds a name a grep
  can hold (the page API's routes in the JavaScript, for one).

Done when: the map lists every port and every outside name, and the
architecture test holds with the new checks.

### O2. Fakes at the ports

`FixtureIndustry` and `FixtureModel` answer the typed ports of O4 and O5,
not paths and JSON. `FakeIndustry` in the integration tests moves to the
typed industry port with them. Done in the same pull requests as O4 and
O5: a port and its fake change together.

Done when: `fixture-routes` and `tests-industry-paths` are 0.

### O3. The chat line

One `Line` type (and `Draft`, and the attached file) owned by the store,
used by web/chat.rs, web/api.rs, turn.rs and decide. The store keeps its
JSON column as its own business.

Done when: no `Value` for a line, a draft or a file outside store.rs.

### O4. The industry port in Obeya's terms

One method per thing Obeya asks of industry: who the person is, take a
session, sign out, a factory's tickets, its releases, a ticket, a press,
filing, the stream. Each answers the types of `answers.rs` and the
outcomes of `Down`. `HttpIndustry` alone knows routes, headers, time
limits and body limits.

The pass-through at web/api.rs:384 is the design question of this step.
Draft both forms (named methods, or one typed relay inside the adapter),
have a fresh reviewer read both, then choose. Write the choice in
`docs/decisions.md`.

Done when: `industry-routes` and `untyped-signatures` in the port are 0,
and the oracle passes on the built Obeya unchanged.

### O5. The model port in Obeya's terms

A turn's messages and the tools as Obeya's types; the gateway's JSON
written in gateway.rs alone.

Done when: `gateway-wire` is 0 outside gateway.rs (and the fixture, until
O2 moves it).

### O6. decide by knowledge

The pure functions of decide.rs split into modules by what they know:
stages and states, releases, chat references, choices, limits, text.
Each with a small surface. Still pure; the tests in tests/it/decide.rs
follow their functions. The `Value` it reads becomes the types of O3 and
O4.

Done when: no module of the core reads `Value`, and the public-items
report shows no module grouped by kind.

### O7. Crates by dependency

A workspace of a few crates so the compiler holds R8. A starting cut, to
be settled in the step: a pure core (decide, plain, related, bridge),
the ports and their types, the adapters (industry, gateway, memory), the
store, and the program (web, sessions, main). The release still builds
one binary, `tehas-obeya`.

Ask the owner before this step: whether the released binary keeps
`serve --fixture` (the oracle runs it on the built Obeya, and the owner
clicks through it), or the fixture moves behind a cargo feature that the
release leaves out. Until the owner says, keep it in.

Done when: the crate graph holds the direction and `core-inward` is 0
by construction.

### O8. The pages

The same survey for the JavaScript in `crates/obeya/assets`: the page
API's routes known in one module (today in obeya-data.render.js,
obeya-acts.render.js and obeya-signin.js); the `.model.js` modules kept
pure; the kit's feeds the only reader. Light: the islands already split
element, model and render.

The page events move onto the trio's front-end event rule (the owner,
2026-11-22, tehas-docs `raw/decisions/2026-11-22-v2-scope-tickets-events-cs.md`):
pages use `EventTarget` and `CustomEvent` named `tehas:<event>`; server
events reach them over SSE, and plugin iframes would get them by
`postMessage` from an allowed list; the names are the ports' words
(`ticket.acted`, `change.merged`, `change.offered`, as tehas#2878 names them), never a
tracker's. tehas's kit defines the names (tehas 2.0's contract). Server
events industry adds for Obeya come as Obeya issues, as any change to
industry's contract with Obeya does.

Done when: the page API's routes have one owner, held by a check in
`architecture.toml`, and Obeya's own page events follow the event rule.

## Grading

Each rule gets one band. The grade is the ten bands, never a sum.

| Band | Score | Means |
| --- | --- | --- |
| `absent` | 0 | The code breaks the rule widely, and nothing measures it |
| `partial` | 0.25 | Holds in some modules; the breaks are not listed |
| `mostly` | 0.75 | Holds except listed breaks, each counted in the test or written in `docs/architecture.md` |
| `met` | 1 | Holds, or holds to a written floor, and CI checks it where it can |

Pass lines: **adopting**, every rule `partial` or better with the test in
CI and the map written; **conformant**, R1 to R4 and R6 to R10 `met` and
R5 `mostly` or better.

The baseline, the session's reading at f9df0c64, not yet graded by a
fresh reviewer: R1 partial, R2 partial, R3 mostly, R4 partial, R5
partial, R6 partial, R7 partial, R8 partial, R9 absent (no contract
file; O1 writes it), R10 not graded.

Grade at the end of O1, at the end of O4, and before the final pull
request. The reviewer who grades sees only the code at that commit and
the rubric, not this plan or the session that wrote the code. Each band
names its evidence: a count, a file and line, a test. A person confirms.

## Done

All of these, in the last pull request into the branch:

- every count in `architecture.toml` at 0 or at a floor written in
  `docs/architecture.md`;
- a fresh grade at **conformant**, confirmed by the owner;
- `.tehas/coding-standard` says `v2`, and the architecture test passes
  without `--force`, against the base;
- everything under "What must keep passing" passes, the oracle on both
  unchanged.

Then, at the trio and on the owner's go-ahead, the version 1.0.0, the pull request into main (merge commit) and the tag, on the
owner's go-ahead.

## Open, for the owner

- `serve --fixture` in the released binary (before O7).
- The crate cut of O7, once O6 shows the modules.

## Log

Append a line per event: the fork, each step's pull requests, each port
of main, each grade.

| Date | What | Commit or PR |
| --- | --- | --- |
| 2026-11-21 | Plan written; architecture test on main, Obeya at `v1` | #37, 8bc5f6d7 |
| 2026-11-21 | The owner: merge #38 and #24 first, fork from v0.6.3 | |
| 2026-11-21 | #38 merged as v0.6.2; #40 (rooms, D18) replaced #24 and merged; v0.6.3 tagged on tehas v1.2.0's kit | ea386b25, a547a577, a38547a3 |
| 2026-11-21 | The owner: released as a trio; the branch stays unmerged until it, main ships 0.6.x patches | tehas-docs 1f05324 |
| 2026-11-21 | Fork: `refactor/coding-standard-v2` at v0.6.3. The commit ids cited here are unchanged | a38547a3 |
| 2026-11-21 | Counts at the fork: #38 raised `fixture-routes` 22 to 25, `gateway-wire` 26 to 29, `untyped-signatures` 106 to 123, `untyped-fields` 10 to 12; #40 and #41 moved none | |
| 2026-11-21 | O1 written: the knowledge map, the contract and the grades in `docs/architecture.md`, `docs/architecture-rubric.md`, and new checks `industry-rests`, `industry-calls`, `industry-statuses`, `industry-sentences`, `industry-in-pages`, `gateway-tools-wire`, `gateway-route`, `page-api-routes`, `page-addresses`, `chat-kinds`, `live-event-kinds`, `store-sql`, `shell-clock`, `cli-flags`, `exit-codes`, `bridge-fragment` | #44 |
| 2026-11-21 | Grade at the end of O1, three fresh graders: R1 mostly, R2 partial, R3 mostly, R4 partial, R5 partial, R6 partial, R7 partial, R8 mostly, R9 mostly, R10 met (from #42 and #44); below adopting, as CI skipped the test at `v1`. CI now runs it with `--force` into the branch | 3853a8df |
| 2026-11-21 | O4 and O5 decided: three drafts of the industry port and two of the model port read by three fresh judges each; named methods (D19) and typed messages (D20) won 3 of 3, with grafts; the design and its pull requests in `docs/plans/2026-11-21-o4-o5-ports.md`; six malformed-input behaviours kept and listed for the owner; samples asked of tehas-industry | branch obeya-v2-d19 |
| 2026-11-21 | Ratchet tightened: `architecture.py` asks a new why for a changed scope and a why for every max above 0; the fixture counted in six checks (`industry-sentences` 1 to 2, `gateway-wire` 29 to 43, `untyped-signatures` 123 to 151, `live-event-kinds` 24 to 25, `gateway-tools-wire` and `untyped-fields` unchanged); widened `core-inward` (0 to 9, `answers`), `core-effects` (0), `industry-calls` 28 to 30, `tests-industry-paths` 115 to 129; new `pages-untyped` 228, `pages-json-parse` 2, report `page-exports`; `public-items` counts `pub(crate)` | branch obeya-v2-ratchet |
| 2026-11-21 | Port main @ 9a97ae6: #43 (AGENTS.md, how UI work goes), docs only | Port main PR |
| 2026-11-21 | O3: one `Line` (its data `LineData`, its `Speaker`), `Draft`, `File` and `ChatKind`, owned by the store, which reads and writes its JSON column itself; `decide::told_since_ready` takes `Told` facts; a tool's offer carries an `Action`. The schema, the stored JSON and the page's JSON are as before, but for a failed turn's line, now written with `items` before `chosen`. `gateway-wire` 43 to 28, `untyped-signatures` 151 to 137, `untyped-fields` 12 to 6, `chat-kinds` 18 to 0 | branch obeya-v2-o3 |
| 2026-11-21 | O5.1: the gateway samples and the contract tests, tests only. Obeya's requests in seven turns and its tool sets recorded from v0.6.3 into `tests/gateway-samples/` (the branch's code writes the same bytes), and `tests/it/gateway_samples.rs`: the turns over a stand-in gateway, the tools, the route, the key and the busy statuses, and the edges of reading an answer. New checks `gateway-imports` 5, `tests-gateway-wire` 14, `prompt-sentences` 13; `tests-industry-paths` 129 to 133, the new tests' fake industry, which O2.2 and O2.3 move | branch obeya-v2-o5-1 |
| 2026-11-21 | O5.2: the model port's types beside the old. `src/model.rs` (`Message`, `Shown`, `ToolCall`, `Args`, `ToolSpec`, `Fields`, `Param`, a new `Answer`); in gateway.rs the private wire structs, the schema writers and `Gateway::request`, and the temporary `gateway::v1` converters, written through the same structs. Nothing calls the new form yet. Every recorded request and tool set, read back as the port's types, is written again byte for byte (`tests/it/gateway_port.rs`, apart from `gateway_samples.rs`, which `record.sh` builds on v0.6.3; both on the `gateway-imports` and `tests-gateway-wire` allow lists). `untyped-signatures` 137 to 139 (`v1::messages`, `v1::tools`; O5.9 removes them) | branch obeya-v2-o5-2 |
| 2026-11-21 | O4.1, expand: `asks.rs` (the requests), the port's answers in `answers.rs` (`Verbatim`, `Answered`, `Ticket`, `Board`, `Access`, `Closed`, `Comment`, `Console`, `HintKind`), `On`, `Fail`, `Refusal` and `Why` in `industry.rs`, the decoders in `industry/read.rs`, and the 24 named methods as provided methods over `call` and `events`; contract tests on industry's samples (each method, the bytes sent, fields dropped, statuses by name, the limits). No caller moves. `untyped-signatures` 132 to 135 (`Verbatim::as_json`, `AsCame::of`, `AsCame::as_json`); the industry checks allow `src/industry/**` | branch obeya-v2-o4-1 |
| 2026-11-21 | O5.3: tools as `ToolSpec`, and the `Tool` enum. `tools::schemas`, `schemas_for` and `last_schemas` hand out the port's `ToolSpec`, built from `Tool::ALL` in today's order (`draft_ticket.subs` with `max_first`); `Tool`, its names and `Tool::parse`, with `Name::Unknown` for a name Obeya does not know, in tools.rs, and `run`, `fits` and the last round's filter match on it; turn.rs gives the old `ask` `gateway::v1::tools`. `gateway_samples.rs` holds each tool set as `Gateway::request` sends it, and `record.sh` writes v0.6.3's JSON in its place (recorded again on a38547a3: equal). `gateway-tools-wire` 6 to 2, `untyped-signatures` 139 to 132; new check `tool-names` at 20, the fixture's, which O5.7 lowers to 0 | branch obeya-v2-o5-3 |
| 2026-11-22 | The owner: nothing is tagged from the branch, release candidates included; "mostly" needs the rule to hold in most modules and every break listed (widespread breaks are "partial" even when listed), the rubric re-copied from tehas-docs 56e469f; O8 takes the trio's front-end event rule. The history rewrite's window is after the v2 pull request, with no pull request open | tehas-docs 7a281f3, 56e469f |
| 2026-11-22 | O4.6 holds the answer and reply presses for tehas#2782 (the tick boxes retired; `tehas answer`, draft); they get their own PR after the Obeya issue | hold PR |
| 2026-11-22 | Industry's samples refreshed at industry 4d1f330d (#1552, Obeya's answers made public in industry 2.0's contract): 61 samples, 10 new (debug, report.can and report.can.false, report, report.refused, releases.unplanned, skills.missing, act.answer, act.pending.refused, act.reply); five changed for industry's own words ("Blueprint") and `pending` | samples PR |
| 2026-11-22 | The kit pinned to a commit on tehas's `refactor/coding-standard-v2` (df767c12), unsigned, as industry does, since nothing is tagged from the v2 branches before the trio: `scripts/tehas.py pull-branch` and `check --branch`, taken by the gate only on a pull request into this branch; the same files as v1.2.0. Pulled again whenever tehas's kit changes; at the trio it moves to tehas's signed v2.0.0 | kit pin PR |
| 2026-11-22 | Port main @ 840a1b1: #62 (0.6.4: the live stream ends once a person may no longer read the factory; a shared command carries no chat of its maker's, D21; the message limit fails closed) and #57 (the helper as an assistant, research and draft specs, docs only). `say` keeps the store's `LineData`; `tests-industry-paths` 133 to 137, the new stream tests in web.rs | Port main PR |
| 2026-11-22 | O5.4: arguments as `Args`, names as `Name`. `tools::run` takes the call's `Name` and the port's `Args`, and the tool functions read their arguments through `Args` one for one (`number`, `text`, `texts`, `items`), so every refusal stays; turn.rs passes `Tool::parse(&c.name)` and `Args::parse(&c.args.to_string())` from the old call until O5.6. `untyped-signatures` 135 to 134 (`number`) | branch obeya-v2-o5-4 |
| 2026-11-22 | O4.2: `Ending` forwards each of the port's 24 methods, `hints` among them, to the inner industry and watches the outcome on `On` (a lost sign-in ends the sessions; a factory method's lost reader forgets that standing; `take` unwatched; `me`, `sign_out`, `access` the sign-in alone), so no named method goes round a fake's override through `call`. `tests/it/ending.rs` asks each method through `App`. No caller moves; no count changes | branch obeya-v2-o4-2 |
| 2026-11-22 | O4.3: the person's asks on the port. The session route asks `take` and `me`, sign-out asks `sign_out`, and `App::standing` asks `access`, each read as the port's outcomes: a code not taken (`Why::Denied`) signs in again; `Access::NotServed` is `NO_OBEYA`, `Access::Hidden` is `NO_READ` and forgets the standing; `Why::Failed` or an unreachable industry keeps the last standing. The pages' statuses and bodies are as before. `industry-calls` 30 to 26, `industry-statuses` 26 to 22 | branch obeya-v2-o4-3 |
| 2026-11-22 | O5.5: the turn's messages as `Message`. turn.rs builds `Vec<Message>` (`message_of`, the system prompt, the intro as the const `INTRO`, the catch-up, the nudge, the echo of a round's calls, each result as `Shown`), gives the old `ask` `gateway::v1::messages` and reads its answer through `gateway::v1::answer`, so `tools::run` takes the call's own `Args`; the gateway samples hold the bytes. `gateway-wire` 28 to 18, `gateway-tools-wire` 2 to 0, `untyped-signatures` 134 to 133 (`message_of`) | branch obeya-v2-o5-5 |
| 2026-11-22 | O4.4: the reads on the port. `App::refresh` asks `tickets` and `releases`, the status line `releases` (a board read from a refusal's body too, as from any answer); `ticket` at eight sites, strict (`Ticket::read`) in the page's view, the millwright's round, `read_ticket` and `propose_change`, any yes by key in `past_durations`, `propose_press`, `read_progress` and the turn's brief; `console`, `flow`, `may_report` and `skills`, the skills' log line through the refusal's `Display`. `decide::Places::from_releases` takes `ReleasesAnswer`, `tickets_from` takes `Tickets` and no longer fails, `session_piece` takes `Console`. `industry-calls` 26 to 11, `industry-rests` 26 to 15, `industry-statuses` 22 to 17, `untyped-signatures` 133 to 131; `core-inward` 9 to 10, decide's use of `answers::Console`, which O7 lowers | branch obeya-v2-o4-4 |
| 2026-11-22 | O5.6: the trait in Obeya's terms. `Model::ask(&[Message], &[ToolSpec])` and `Failure` in model.rs; `Gateway` asks through `request` and `post` takes its bytes; `read` gives `ToolCall`s with `Args`; the old trait, `Call`, `Answer` and `v1::answer` leave gateway.rs. turn.rs gives the trait its messages and tools as they are. For this step `FixtureModel` and the tests' `Script` turn the messages back with `gateway::v1::messages`, so no test reads differently. The adapter's own contract tests (route, key, busy statuses, an answer's edges) move from `gateway_samples.rs` to `gateway_port.rs`, as they ask through the port, which v0.6.3 has not; `record.sh` still records the samples equal to the `MANIFEST`. `gateway-imports` 5 to 2, `untyped-signatures` 131 to 127 after O4.4 (the plan's 3 in gateway.rs, and `FixtureModel`'s `ask`), `untyped-fields` 6 to 5, `tests-gateway-wire` 14 to 13 (`Script` reads the offered names from `ToolSpec`) | branch obeya-v2-o5-6 |
| 2026-11-22 | Port main @ bc08209: #66 (notes: how the millwright's asks ended), #70 and #74 (the helper's specs revised after an independent review, and the owner's reading of the skill review), docs only | Port main PR |
| 2026-11-22 | O5.7: `FixtureModel` answers the port. It reads the port's `Message` by variant, a result from `Message::Tool`, with no `gateway::v1`; its `call` takes a `Tool`, and a round's results are known again by the `Tool`'s call id; the prompt's sentences it reads back are constants of turn.rs (`INTRO`, `CATCH_UP_ASK`, `ABOUT`, `FROZEN_WHILE`, `TICKET_DATA`, `NOTE_LEAD`, `SESSION_IS_OPEN`, the first sentence of the session's words in the brief, which a cut brief keeps) and decide.rs (`FROM_THE_PLUGIN`), the prompt's bytes as before. `prompt-sentences` 13 to 0, `tool-names` 20 to 0, `gateway-imports` 2 to 1, and, beyond the plan's list, `gateway-wire` 18 to 11 (the fixture's reads of `role` and `tool_call_id`) and `untyped-signatures` 127 to 125 (`content`, `FixtureModel::answer`) | branch obeya-v2-o5-7 |
| 2026-11-22 | O4.5: the pass-through on the port. The page's six release routes ask `releases`, `plan`, `apply` (`ApplyAsk`, the basis as it came), `move_unit` (`MoveAsk`, the pin as it came, the slot checked), `prepare` and `release` (`ReleaseKind`), each answer read through `releases_reply` as `pass` read it; `Board::NotPlanned` is the page's 404 with `industry::read::NO_RELEASES`; `answers::release_presses` and `presses_plain` are `Verbatim::plain_presses`; the chat's move from a stored offer asks `move_unit` with `Place::AsCame`, a yes of any shape moved (owner's call 5). `pass`, `readable` and web/api.rs's `NO_RELEASES` go. `industry-routes` 2 to 1, `industry-rests` 15 to 6, `industry-calls` 11 to 9 (pass's `call` and choose's `industry::post`), `industry-statuses` 17 to 11, `industry-sentences` 2 to 1 (the fixture's own stays for O2.1), `untyped-signatures` 125 to 121 after O5.6 and O5.7 | branch obeya-v2-o4-5 |
| 2026-11-22 | Port main @ 9c29aef: #77 (the helper's learning loop: a person's sentence may be sent with a wrong mark), docs only | Port main PR |
| 2026-11-22 | The kit pulled again at tehas's `refactor/coding-standard-v2` 4b6b28b9 (41 commits on from df767c12): the files Obeya takes are unchanged, only the MANIFEST's commit moves | Port main PR |
| 2026-11-22 | Port main @ b8e0845: #88 (CI on the org's own runner, [self-hosted, tehas], since GitHub's hosted runners stopped starting jobs for this private repository) and #84 (the helper's specs), so the branch's pull requests get CI again | Port main PR |
| 2026-11-22 | The progress line's first stage is Idea, not Prototype (tehas-obeya#80, D22): a ticket in development before it is in line, key `idea`, now until the ticket is in line and done after; the `skip` mark goes; six stages as before, `detail.at` unchanged. A ticket not ready yet (`not_ready`) is at the new `Stage::Idea`, first in Tasks (seven columns), the lists, the top bar and the dock. The prototype's `PSTAGES`, marks, closed line and stage tables, `obeya-progress.js`, `obeya-text.js`, the stage CSS, the fixture's progress lines, the page tests and two oracle checks go with it. No architecture count moves. pages.max: log and ticket lower; page, total, dock and mega raised by the Idea entries in the stage tables and its colour rules. The tool `list_tickets` keeps its six stage words, as the gateway samples pin v0.6.3's tool set. Industry's samples, and the answers inlined in `tests/it/blueprint.rs`, keep the Prototype stage until they are refreshed at tehas-industry#1577's merge commit, which is asked to send `idea` | branch obeya-v2-no-proto |
| 2026-11-22 | Industry's samples refreshed at industry 7c1eadec (#1577, the Protolab dropped and the first stage named Idea): 66 samples, 5 new (act.answer.recorded, act.answer.words, act.answer.not-allowed, act.answer.nothing-waits, act.answer.not-yours: the 2.0 answer press, which its own PR takes up); seven changed: the progress line starts at `idea` in act, act.close, act.reply, ticket, ticket.ready and ticket.running (now on act's ticket not ready yet, with its detail at 0 and tone `idea`; done on the rest), a reply's `question.why` says the factory reads no ticked box, and act.answer is industry's 409 for a ticked box. `industry_samples.rs` checks the line in each view sample; `ACT_REPLY` in `tests/it/blueprint.rs` is the new act.reply; `ACT_ANSWER` stays d1a3dca0's, the old press's answer, until the answer-press PR | branch obeya-v2-no-proto |
| 2026-11-22 | O5.8: the tests' `Script` answers the port. It keeps each round's `Message`s and `ToolSpec`s (the offered names through `Script::offered`), with no `gateway::v1`; the tests read a round by `Message::text`, the new `results(round)` and the variants, and the privacy tests search the bytes `Gateway::request` writes for each round, on a `Gateway` built for the test. `tests-gateway-wire` 13 to 0, `gateway-imports` 1 to 0 | branch obeya-v2-o5-8 |
| 2026-11-22 | Port main @ 632b28d: #83 (the history rewrite cancelled by the owner: the existing history stays), docs only | Port main PR |
| 2026-11-22 | No compatibility, items 13 and 17, docs only: decisions.md, architecture.md and handover.md name the tehas kit as pinned on this branch (tehas's `refactor/coding-standard-v2`, unsigned, until tehas 2.0.0 at the trio), never v1.0.0-beta.7 or v1.1.0; A18 and the bridge section say the Obeya item opens a page of its own (`open: "page"`, tehas 2.0); D7 no longer speaks of an industry without the route; D23 (Obeya 1.0 runs only with industry 2.0 and tehas 2.0). No code; no count changes | docs PR |
| 2026-11-22 | O4.6: the presses and writes on the port. A press asks `press` (`Press::AsCame`, the checked `PressKind`; the answer and the reply as they went, held for tehas#2782), a close `close` (`decide::close_request` returns `asks::Close`; `answers::closed` folded into `Verbatim::closed`, read by `industry::read::close`), a point `add_point`, a change reads the ticket strictly (`ticket`) and asks `change` (`ChangeAsk`), the comment and the logbook entry `comment` (`CommentAsk`, `Comment::AskWaits`), the debug output's filing `report` (`ReportAsk`); one `press_refused` for a press and a close, `comment_refused` on a `Refusal`; the report limits are the adapter's `REPORT_TITLE_MAX`, `REPORT_SAID_MAX`, `REPORT_OUTPUT_MAX` (in `industry.rs` until O4.9 makes `industry/http.rs`). `act_on` goes. `industry-rests` 6 to 0, `industry-calls` 9 to 2 (file's, for O4.7, and `Ending`'s forwarding `call`, for O4.9), `industry-statuses` 11 to 1 (file's), `untyped-signatures` 121 to 119 | branch obeya-v2-o4-6 |
| 2026-11-22 | O5.9: the model port's contract. `gateway::v1` goes; the adapter's unit tests write through the wire structs, and the contract tests compare each recorded tool set with the bytes `Gateway::request` writes. `gateway-wire` narrowed to the gateway's own fields (`role`, `tool_calls`, `tool_call_id`, `finish_reason`, `total_tokens`, an answer's `["choices"][0]`), 11 to 0, the fixture counted; `gateway-tools-wire` widened to `arguments`, `properties`, `minItems`, `maxItems`, still 0; `untyped-signatures` 119 to 117 after O4.6's 121 to 119 (`v1::messages`, `v1::tools`). `docs/architecture.md`: the map's model rows, the Ports row `Model` and the written floor (gateway.rs `call`). The owner (2026-11-22): `list_tickets`'s stage filter offers `idea` first, the one change to the tool set since v0.6.3; `record.sh` makes it in v0.6.3's tools.rs, and the eight gateway samples and their sums are recorded again, each the old with that word and nothing else. O5 is done | branch obeya-v2-o5-9 |
| 2026-11-22 | No backwards compatibility, item 5 (PR B): industry 2.0 always sends the board's `release` or refuses, so an answer without it reads as unreadable, not as an industry before the presses (D24, D10's words). `Verbatim::plain_presses` passes a left-out `release` on as null; the page's `NO_PRESSES` and its undefined branch go, in obeya-board.model.js and the prototype; the prototype's `no-release-press` sample and its scenario become `presses-unread`, a board answer that leaves them out, shown off with "The release presses cannot be read now."; the fixture's `no_presses` and its 404 for prepare and release become `presses_left_out` (`{"presses": "unread"}`); the tests of an older industry go. `fixture-routes` 25 to 24 | branch obeya-v2-nc-b |
| 2026-11-22 | No backwards compatibility, item 6 (PR C): industry 2.0 sends `auto` on every roll, so a roll says "on its own" only when `auto` is true (`r.auto === true`, in obeya-board.model.js and the prototype's `rollSays` and Approve), and a roll without a boolean `auto` does not read: `soundRoll` requires it, and the server's `Roll` has a required `auto`, so `plain_presses` leaves such a roll out (D13's words). The samples and the fixture already send it, so no page reads differently; no count changes | branch obeya-v2-nc-c |
| 2026-11-22 | No-compat PR D (item 8): the sample without Close is a factory kept by labels alone, shown as industry 2.0 shows one (D25; D22 to D24 are taken). Industry lists no `close` only for such a factory, and for it no press on a ticket at all, a 409 for each, and no releases. The prototype's `?sample=labels-only` (was `no-close`) offers no ticket press but the preview and the pull request and plans no releases; the fixture's `Sample::managed` and `labels_only` (was `close`, `no_close`), reset by `{"kept": "labels"}` (was `{"close": "none"}`), sends `managed` false, no actions and no question, refuses each press but a log with industry's sentence, and plans no releases; the scenario "a factory kept by labels alone offers no press on a ticket" (was "an industry without Close offers no press"); tests/it/fixture.rs checks the values and tests/it/industry_samples.rs the shapes; D15's words. No count changes | branch obeya-v2-nc-d |
| 2026-11-22 | O6, O7 and O8 designed by panels (three designs, three judges each) into `docs/plans/2026-11-22-o6-o8.md`, with the owner's answers: moves without re-exports, the turn keeps `App`, the fixture a module kept in the binary, O8 on tehas#2878's names through the kit's `raise`, events from industry's /obeya stream (I11) | O6-O8 plan PR |
| 2026-11-22 | The kit pulled again at tehas's `refactor/coding-standard-v2` fdf278d8: `business.css` loses tehas's energy and token readout rules (`.meter`, `.power*`, `svg .bar.is-alt`, tehas#2864), which Obeya does not use; the kit is unchanged | kit PR |
| 2026-11-22 | AP: the answer press on industry 2.0 (tehas-obeya#61, D26, superseding D16's tick parts). Industry's samples refreshed at industry b82e214a (#1580): a question's answers as `{label, choice}`, `pending.choice` the word, a `stop` in every view, act.answer.json gone and ticket.stopped.json new (66 samples). An answer asks `press` with `Press::Answer`, `{issue, choice, by}`: the page and the helper's offers name it by its label, `press_sent` reads the ticket now and sends the word the question lists beside that label (`answers::Question::choice_of`), and a label not offered is refused in Obeya's words; the page offers only the words `Choice::of` reads. `pending.choice` reads back as its label (`View::waiting`, `decide::Waiting`). The other answer stays on and replaces the one that waits. A 400 is Obeya's own sentence; a 504 (`Why::Late`) or an ask lost after its connection was taken (`Down::Unheard`: the connection cut, the body cut short, or Obeya's own wait run out) says the factory did not say in time and the ticket shows it on its next look, with no note and no waiting line. Every tick goes: the fixture's boxes and `Asked.ticked`, the flow's and the debug output's edit of a ticked box (no compatibility, item 14), the page's kept box, the prototype's `BP.ticked`, and the scenarios that ticked; the reply and a stop's Try again stay. The /obeya/ answer body and what a person sees change as D26 says, nothing else. `core-inward` 10 to 8, `gateway-wire` still 0 (O5.9's pattern counts no bare "choices"); pages.max page and total raised by 363 bytes of script (170, and 193 with the review); a labels-only factory's ticket asks no question, so an answer sent there is refused in Obeya's words | branch obeya-v2-ap |
| 2026-11-22 | The kit pulled again at tehas's `refactor/coding-standard-v2` 6625b5f2, after tehas T14 (the Protolab parked, Idea first on tehas's pages): `business.css`'s `.s-proto` becomes `.s-idea` and the theme drops `--prototype-ground`; Obeya uses neither, and `--stage-proto` stays | kit PR |
| 2026-11-22 | O4.7: the filing of a draft on the port. `file` asks `file` with a `FileAsk` built from the stored `store::Draft` (`web/api.rs` `file_ask`: the sub-tickets left on when it is split, none otherwise; the draft's id at industry as before), the body byte for byte as before; its answer read as the port's outcomes: `Refused(Conflict \| Invalid \| Forbidden)` 409 and any other `Refused` 502, each `{error, version}` with industry's sentence or `DOWN`, `Unreadable` 502 `DOWN`, `Down` as before. `industry-calls` 2 to 1 (`Ending`'s forwarding `call` stays for O4.9; the plan's 1 to 0 counted it gone already), `industry-statuses` 1 to 0 | branch obeya-v2-o4-7 |
| 2026-11-23 | O4.8: industry's stream typed. The live stream asks the port's `hints(on)` through `Ending`, and `hint` matches `HintKind` (a ticket hint that names no ticket still refreshes; a refill that does not read, and `Other`, `chat` among them, are passed over, as before); `refill` takes the `RefillHint`. The fixture's `World::tell` takes a `HintKind`, its broadcast carries it and `FixtureIndustry` answers `hints`; the tests' `FakeIndustry::hint` takes a `HintKind` and the fake answers `hints`, and a new test sends each kind through it. Both fakes' old `events` answer nothing until O4.9 removes it. `industry::Hint` keeps its data as the text it came as, so data that is not JSON names nothing as before. `untyped-fields` 5 to 4 (`Hint.data`), `untyped-signatures` 117 to 115 (`refill`, and the fixture's `tell`, beyond the plan's 1) | branch obeya-v2-o4-8 |
| 2026-11-23 | O2.1: the fixture at the industry port. `FixtureIndustry` overrides the port's 24 methods, `hints` among them; each arm of its old `answer(method, path, body)` is a `World` method named for the port's method, which builds the request's JSON from the port's ask as industry gets it and answers a status and JSON (a private `Said`), read by the adapter's own decoder in `industry::read`. The other factory's 404 is one check before each factory method, the unplanned world's 404 one before each releases method, with `industry::read::NO_RELEASES`; its `call` answers nothing, and the `serves` arm goes, as no method asks it. `the_fixture_answers_in_industrys_shapes` and the labels-alone test ask each method of the fixture and of industry answering the sample: the same outcome through the port's decoders, and the fixture's whole answer as it would go on the wire (`World::last_answer`) in the sample's status and shape. The release presses take `ReleaseKind` and a `Step`. The test's `Answering` wrapper forwards every method. `fixture-routes` 24 to 0, `industry-sentences` 1 to 0, `untyped-signatures` 115 to 114 | branch obeya-v2-o2-1 |
| 2026-11-23 | TOOL: industry's samples refresh in one command. `crates/obeya/tests/industry-samples/refresh.sh --at <tehas-industry commit>` fetches the tehas-industry repository (at /mnt/bulk/work/tehas-industry, or `$TEHAS_INDUSTRY`), adds a detached worktree at that commit in a temporary directory beside this checkout (never /tmp), copies from it, writes the MANIFEST with that commit and removes the worktree, also on failure (a trap on exit). The old form, a checkout's path, stays. Run at b82e214a it gives the same 66 samples and MANIFEST byte for byte. The script has no tests and gains none; no code and no count changes | branch obeya-v2-tool |
| 2026-11-23 | O2.2: the tests' fake at the industry port, the person's asks and the reads. `FakeIndustry` (tests/it/common.rs) overrides `take`, `me`, `sign_out`, `access`, `tickets`, `releases`, `ticket`, `console`, `flow`, `may_report` and `skills`, keyed by a test-only `Ask` on a factory ("acme" unless `set_on` or `fail_on` names another), and keeps each as a typed `Seen` with its `Sent`; an answer is set by outcome: `set` a document, read by the method's own decoder at 200, `fail` a `Down` or a `Refusal`, and `not_planned`, `hidden`, `no_skills` for the routes' own answers. An ask not set falls back to the old path map (`set_path`, `fail_path`, `calls_path`), which still answers the releases' presses and the writes and, unset, industry's 404 as before. The tests that set or count those asks name the `Ask`. `not_served` is not written, as no test sets it (an unset standing is already not served). `tests-industry-paths` 137 to 58 | branch obeya-v2-o2-2 |
| 2026-11-23 | O8.1: the pages' checks at today's counts, at the end of the section of Obeya's own names: `page-statuses` 35 (callers compare raw statuses, dotted or bare: obeya-acts.render.js 24, obeya-page.js 7 with the live stream's end at :293, obeya-debug.js 2, obeya-session.js 1, obeya-signin.js 1), `page-requests` 0, `page-models-pure` 3 (a written floor: obeya-chat.model.js reads the browser's zone and locale), `page-models-inward` 0, `page-events` 6 and `live-kinds-pages` 12, as the O8 design counted them. `docs/architecture.md`: the map's page rows and Ports rows name O8's owners, checks and steps, and the page models' floor. No code moves; no other count changes | branch obeya-v2-o8-1 |
| 2026-11-23 | O2.3: the tests' fake at the industry port, the releases and the writes; the fallback goes. `FakeIndustry` overrides the rest of the port: `plan`, `apply`, `move_unit`, `prepare`, `release`, `press`, `close`, `add_point`, `change`, `comment`, `file` and `report`, each an `Ask` kept with its typed `Sent` (`Apply`, `Move`, `Kind`, `Press`, `Close`, `Point`, `Change`, `Comment`, `File`, `Report`; `Sent::as_came` for a press that goes as it came). A comment's 409 on the millwright's open ask is set with `ask_waits`; every other no is a `Refusal` by kind and sentence. The tests that set or counted those asks by path name the `Ask`, and assert what was sent as its typed `Sent` (a helper's move goes with the stored offer's word as it came, a drag with its checked slot); where a count of a ticket's `act` path covered presses and closes both, the close test asserts that no press went either. The path map (`set_path`, `fail_path`, `calls_path`) and blueprint.rs's `ACT` go: an ask no test set answers industry's 404 "not set" through its own decoder, as before, and the fake's `call` answers nothing it is asked. `tests-industry-paths` 58 to 45 to 0 | branch obeya-v2-o2-3 |
| 2026-11-23 | O8.2: the oracle hears the live stream by its address. prototype/oracle/driver-built.js knows the stream by `pathname.endsWith("/live")` and keeps the accept test as the fallback, so a stream in another framing (O8.8's SSE) is not counted as a call still out and `p.quiet` does not wait on it. The harness only: no page, scenario or server change; no count changes | branch obeya-v2-o8-2 |
| 2026-11-23 | Industry's samples refreshed at industry ae5bea1b (after #1596, #1608 and #1627) with `refresh.sh --at`: 67 samples. New: `events.envelopes.sse` (the /obeya stream's tehas event envelopes, for O8.9). Changed: debug.json without the edit events, the waiting question comment in act.answer.recorded, act.answer.words and act.reply carries its id and the kind `question`. Obeya reads none of the changed fields; every test passes unchanged | samples PR |
| 2026-11-23 | The plan's example event names follow tehas#2878 (`ticket.acted`, `change.offered`); O8's design notes the 1.x rule for plugin frames (tehas's `tehas:event` frame message, only to granted frames; `allow="microphone"` only on a plugin view's frame) | docs PR |
| 2026-11-23 | O8.7: the server's live events typed, the same bytes. `live::News` has one variant a kind (`Opened`, `ChatChanged`, `LineAdded`, `ChatRemoved`, `NeedsChanged`, `TurnEnded`, `TicketsChanged`, `ReleasesChanged`, `TicketChanged`, `SessionEnded`), written with `#[serde(tag = "kind")]` under today's words, kind first and fields in today's order; `News::name` gives the word. `Event` carries it; `Hub::to_person` and `to_factory`, every send and the stream take it, and the stream's two `Value` checks are matches. A test in live.rs pins each variant's bytes to the `json!` object its send wrote. A chat as the pages list it is typed, `store::Summary`, its bytes pinned too, and `LineAdded` boxes its `Line` (clippy's size rule). The page's `refill` event goes (D27; no page read it): the refill is told as the note in the chats about its tickets, which the test now checks. `releases_reply` writes the `Verbatim` by `Serialize`; `json_reply` and `ok` take what serialises. The tests that sent made-up events (`news`, a line without its fields) send real ones. `live-event-kinds` 25 to 2, allowed live.rs: not the plan's 0, as the search hit and the fixture's ticket state (industry's state kind, which O2.1 kept) match the pattern until O8.9 switches it; `untyped-signatures` 114 to 107 (summary, live.rs 4, json_reply and ok); `untyped-fields` 4 to 3 (`Event.value`) | branch obeya-v2-o8-7 |
| 2026-11-23 | Industry's answers read with a field added later in 2.x (industry only adds optional fields within a major; tehas 2.1 adds a skill's tools and a course's `entry`): a test widens every object of every decoder's sample, and the one type that refused an added key, `answers::Pin`, reads exactly one of `issue` or `epic` and leaves other keys unread. Only Obeya's own config refuses unknown keys | extra-fields PR |
| 2026-11-23 | O8.3: the page API named, the expand step. `obeya-routes.js` holds the page's one client (`call`, moved from `obeya-data.render.js` with the sign-in hook, `onSignIn` and `signInNeeded` for a feed's 401), `PATH` for the feeds' and the live stream's paths and the factory's own (`PATH.base()`, which `obeya-page.js` reads for `P.api` in place of the data module's `api`, now gone), and `ask`, one named ask for each route of `src/web/api.rs` but `GET /api/me`, sending today's method, path and body bytes, keys in the same order; each answers `{ok, status, body}` or `{ok: false, status, why, said, body}`. `obeya-answers.js` reads a status's why: `MEANS`, a row per ask (`missing`, `stale`, `too-big` where callers tell them apart today), and `meaning` (401 `sign-in`, another 4xx `refused`, the rest `down`). The data module re-exports `call` and `onSignIn` and builds its feeds and stream from `PATH`. Each ask takes its arguments in Obeya's terms and builds its body itself; a press on a ticket is a typed `Press`, and one the view or the helper offered goes whole (owner's call 2). `test/routes.test.mjs` pins each ask's bytes, reads the router's arms as text both ways, and requires a `MEANS` row per ask. No caller moves, so `page-api-routes` stays 29 with its allowed module now obeya-routes.js (the plan's about 23 counted obeya-page.js's 6 as moved); `pages-json-parse` stays 2, its allowed module obeya-routes.js; `pages-untyped` 228 to 226. pages.max page and total raised by 9034 and 8883 bytes of script, for the owner to confirm | branch obeya-v2-o8-3 |
| 2026-11-23 | Port main @ 24b6183: #114 (0.6.5: a ticket's preview offered at any stage, D40; the tour that stands out more, D41). One conflict, pages.max: the branch's raises for D26 kept, the tour's added (its lazy file by 981 bytes, the total's style by 814 and script by 129), and #115 (0.6.6: the release job on the org's own runner, as 0.6.5 never built on the hosted one) | Port main PR |
| 2026-11-23 | The kit pulled again at tehas's `refactor/coding-standard-v2` 3722c46b (tehas#2904): `host/fun/business.css` is gone and `host/fun/pages.css` holds exactly the 17 rules `assets/pages.rules` (was `business.rules`) names, verbatim and in order; `scripts/tehas.py` takes it in place of business.css and `build.rs` reads it. The served `business.css` keeps its name and its bytes; the theme changes only in a comment; the kit is unchanged | kit PR |
| 2026-11-23 | A ticket in a state Obeya does not know is kept and shown (D28, the owner's call relayed by the trio): in tehas 2.1 a plugin may add phases, sent as a state word of their own. The server already kept such a ticket on every path (`tickets_from`, `/tickets`, search, a ticket's view, `list_tickets`, the turn's brief, the bridge's fragment, which notes it as any ticket neither a question nor a stop) but named it "Unreadable" and "in a state that could not be read"; the pages dropped it from Tasks, the dock and a stage's list, sorted it nowhere, counted it in no open total and told a move to it as "moved to null". Now `decide::other_stage` reads a short word (1 to 40 letters, digits, spaces and `-_:.`); `stage_name` is that word, `state_words` "at <word>", `said` "#457 is now at <word>."; `list_tickets` adds the word as `state` only to a ticket with no stage (a known stage's bytes as before, the schema unchanged, and a stage filter passes it over). The pages list it under Other, shown only while such a ticket is open, after the known stages, named by its word; anything else stays unreadable. The prototype's `?sample=plugin` and the fixture's `{"skills": "plugin"}` put #457 in `spec-review`; the scenario "a ticket in a stage Obeya does not know is kept and shown under Other"; tests/it/other_stage.rs and a page model test. The bridge fragment, the stores and the gateway wire unchanged. No count changes; pages.max raised (the first view by 1014 bytes of script) | branch obeya-v2-other-state |
| 2026-11-23 | Port main @ b834cef: #120 (0.6.7: the logbook's preview a locked thumbnail with a green outline and its address under it, a fold, "Open in a full window" only in the dialog; D42). One conflict, pages.max: the branch's lines kept and only those 0.6.7 grows raised to what they measure (lazy log, lazy preview, island log, the first view's style, the total) | Port main PR |
| 2026-11-23 | O8.8: the live stream over server-sent events, today's words (D29). `live::News::frame` writes each event as `event: <name>` and one `data:` line with today's JSON, `kind` kept, so the page's readers are unchanged; `live::KEEP_OPEN`, the comment `: `, keeps it open; no `id`, no `retry`. web/api.rs `live` answers `text/event-stream`, and obeya-data.render.js opens it with `format: "sse"` and accept `text/event-stream`. live.rs's bytes test pins each event's frame too. One frame reader, `Frames` in tests/it/common.rs, reads the stream for the web.rs tests (hello first, with the content type; the session's end; the stream past its hello; a choice pressed as its line lands); it fails on any field but `event` and `data`. robust.rs's windows test opens streams but reads none, so it needs no reader, unlike the plan's line. Spec section 5, the spec's module list and the map rows say SSE. No check count changes; public items 744 to 746 (`frame`, `KEEP_OPEN`) | branch obeya-v2-o8-8 |
| 2026-11-23 | O8.4: the controller and the lazy parts ask by name. `obeya-page.js` asks `markRead`, `chat`, `ticketChat`, `search` and `plan` (the plan the address names, which the presses take as `P.planning`), and the session, the debug output and its report, the tour and the sign-in card ask `sessionPage`, `debug`, `report`, `toured` and `signIn` through `P.ask`, the asks handed on in the page's context as the client was, so the lazy parts grow by no import. They branch on `ok` and on `why` (`missing` where a chat, a ticket, a session or the debug output is not there) and show the answer's own sentence, as before. The controller's own copy of the factory's path goes; `P.api` and `P.call` stay for the presses until O8.5a and O8.5b (the plan had `P.api` go here, but obeya-acts.render.js still writes 18 paths with it). `page-api-routes` 29 to 18 (the plan's 23 to 18 started from O8.3's about 23), all in obeya-acts.render.js; `page-statuses` 35 to 25 (the plan's 34 to 24 left out the live stream's end, which O8.1 counts), obeya-acts.render.js 24 and the stream's end. pages.max lowered to what it measures: the first view by 103 bytes of script, the total by 353, debug by 102, session by 75, signin by 34, tour by 43 (measured after the ports of main @ 24b6183 and b834cef, D28 and O8.8, which changed the tour, the first view and the total) | branch obeya-v2-o8-4 |
| 2026-11-23 | O8.5a: the chat's presses ask by name. obeya-acts.render.js asks `newChat`, `say`, `pressLine`, `choose`, `draft`, `fileDraft`, `keepDraft`, `comment`, `pin`, `upload`, `removeChat` and `act` (a ticket's presses and an epic's plans) through `P.ask`, and branches on `ok` and on `why` (`stale` for a message sent on an old version, `refused` for a removal the millwright's open ask holds back, A15) with the answer's own sentence. `chatCall` takes the ask in place of a path segment, and `sent` (a press with nothing to show first) a function that asks, so the board's, the commands' and the account's presses keep `P.call` until O8.5b. A press on a ticket goes as the view offered it (`{kind: "offered"}`, owner's call 2), so its bytes are as before, Hold's reason too. `chatCall` took any status under 300 as answered, so a request that could not be made (status 0) showed nothing; it still does, by the answer's status, and a row under Found on the way asks the owner before O8.5b. `page-api-routes` 18 to 9 (the plan's about 9) and `page-statuses` 25 to 11, all left in the board's, the commands' and the account's presses and the stream's end; `pages-untyped` holds at 226. pages.max lowered to what it measures: acts by 177 bytes of script, the board by 137, the total by 175 | branch obeya-v2-o8-5a |
| 2026-11-23 | O8.5b: board, commands, account; the contract. obeya-acts.render.js asks `plan`, `apply`, `moveUnit`, `prepare`, `release`, `anchors`, `addCommand`, `shareCommand`, `removeCommand`, `signOut` and `clearHistory` through `P.ask` and branches on `ok` and on `why` (`stale` for a plan applied on a board that changed); `command` takes the ask in place of a method and a body. Each route answers 200 on success (adding a command 201, which the page took too), so `ok` reads them as before. The live stream's end branches on the why the data module reads from its status (`sign-in` for a 401), not on 401. `P.call`, `P.api`, `PATH.base` (only `P.api` used it), the data module's re-exports of `call` and `onSignIn`, and `said` go; `call` is private to obeya-routes.js, and `status` leaves the `Answer` shape. Not in the plan: a request that could not be made has its own why, `unanswered`, in obeya-answers.js's `meaning`, so `chatCall` keeps taking it as answered (the row under Found on the way) without reading a status; the owner's call on that row stays open. The `page-api-routes` pattern widened (new why) as the plan has it, but with the bare `"/commands"` left out: obeya-acts.render.js reads it as the slash command the person types, the one false hit; `"/commands/"` is counted. `page-api-routes` 9 to 0, `page-statuses` 11 to 0; `pages-untyped` holds at 226; page-exports 207 to 204. pages.max lowered to what it measures: the first view by 361 bytes of script, acts by 305, the total by 666 | branch obeya-v2-o8-5b |
| 2026-11-23 | The kit pulled again at tehas's `refactor/coding-standard-v2` 2f4e8701 (T11.7, tehas#2936, the events' schemas and the kit): the kit gains `events.js` (`names`, the page's `events` target and `raise`, which dispatches a checked envelope as `tehas:<event>`). Nothing else vendored changes, and no Obeya page imports it yet: O8.9 does | kit PR |
| 2026-11-23 | O4.9: the industry port's contract, the end of O4. The trait is the 24 named methods alone: `call`, `events`, `Answer`, the old `industry::Hint`, the helpers `get`, `post`, `take`, `who`, `signout`, `skills`, `not_reader`, `parse_event`, `Ending`'s `call` and `events` and web.rs `factory_of` go, and `HintKind` is `Hint`. The bodies move into `impl Industry for HttpIndustry` in `src/industry/http.rs` (with `On::at`, the headers, the limits and the request bodies, written as text); its private `send` answers the status and the bytes, and `industry::read` reads every status, the stream's refusal among them (`stream_refused`). The same bytes on the wire, the same outcomes. Beyond the plan's row, from the O6-O8 plan's asks of O4.9: the report limits are `ReportAsk::TITLE_MAX`, `SAID_MAX`, `OUTPUT_MAX`, so O7.2c is done. The tests' `Says` (ending.rs) and `Slow` are `HttpIndustry` on the stand-in, and the over-HTTP contract test asks by method. `industry-routes` 1 to 0, `industry-calls` 1 to 0, `untyped-signatures` 107 to 100 (the plan's 6 and the fixture's `call`), `untyped-fields` 3 to 2 (`Answer.body`); the allowed lists narrowed to `src/industry/http.rs` (routes, rests, calls, headers) and `src/industry/read.rs` (statuses, sentences); `industry-port-untyped` added at 0. docs/architecture.md: the map's industry rows, the port's row and its written floor | branch obeya-v2-o4-9 |
| 2026-11-23 | O8.9: the factory's events raised on the page through the kit (D30, after tehas#2878: `tehas:` is only for `api/events.txt`'s names, so Obeya's own live kinds keep their words and are not renamed or dispatched as `tehas:` events). `answers::FACTORY_EVENTS` holds the kit's `names`, and a test reads them from the vendored `events.js`; `read::hint_of` reads an event of industry's stream under one of them as `Hint::Factory` with its envelope as the text it came as, when that is one line of a JSON object, and `Other` otherwise; `hint` sends it to the person's own pages as `News::Factory`, which `frame` writes as `event: <name>` and the envelope as its one `data:` line. What Obeya sends industry does not change. In obeya-data.render.js the live stream's third listener hands an event whose data carries no `kind` to the kit's `raise`, loading `kit/events.js` with the first one; one refused, or named other than its envelope's event, is dropped and counted in `envelopes`, with nothing shown. Tests: the sample `events.envelopes.sse` read through `hint_of`, a refused name and malformed envelopes passed over, the frame's bytes, an envelope from the fake's stream reaching the page once, and a page test with an accepted envelope and three refused. pages.max: the first view and the total by 1249 bytes of script, and `lazy kit/events` 2913, new. No count rises; `live-event-kinds`'s why now says the pattern stays | branch obeya-v2-o8-9 |
| 2026-11-23 | O8.6: page event names in one owner, no wire change. `assets/obeya-events.js` holds `LIVE` (today's words, keyed by `News`'s variants), `islandEvent` (the kit's island form, which `listen` in obeya-page.js now builds its keys with) and `windows` (the channel between the person's own windows, its name and how a press's key is told and heard; the keys `t:<n>` and `releases` stay with the presses in obeya-acts.render.js). obeya-page.js and obeya-page.state.js compare `LIVE.*`. The data module's bridge sets the clock from the opening event through the new `clock` action, first of the stream's listeners, so `Date.now()` leaves the store's live action. The three forged events go (table B): the chat and ticket islands say `session` and `debug` through the callbacks `frozen` and `debugPress` now take, and the ticket island says `prioritize`, which the page hears beside the chat's and hands `prioritize` the opener of the board. events.test.mjs drops its sent-by-name reading and the `PART_OF` case for obeya-prioritize.js, and checks `islandEvent` against the kit's `eventFor` and `windows` against a stand-in channel. The cross-language name check stays O8.9's. `page-events` 6 to 0, `live-kinds-pages` 12 to 0, `pages-untyped` 226 to 225; page-exports 204 to 207. pages.max raised, for the owner to confirm, in a commit of its own: the first view by 2028 bytes of script, the total by 1811, the chat's island by 61 and the ticket's by 64; acts, Prioritize and the ticket's part lowered to what they measure | branch obeya-v2-o8-6 |
| 2026-11-23 | O8.10: page addresses through obeya-route.js. `baseOf(f)` builds the factory's `/f/<f>` base, which obeya-page.js now asks for, and `chatAt(base, ref)` a chat's or a ticket's own address under it, which `href` shares; obeya-markdown.js's chat and ticket links and the logbook's duplicate link (obeya-log.model.js) ask `chatAt`. The same addresses, byte for byte; route.test.mjs checks both. `page-addresses` 4 to 0; page-exports 208 to 210. pages.max raised, for the owner to confirm, in a commit of its own: the first view by 322 bytes of script, the total by 371, the logbook's part and island by 49 each. docs/architecture.md: the map's addresses row | branch obeya-v2-o8-10 |
| 2026-11-23 | A chat line's fallback for 1.x (D31): `text` is a line's full fallback, and a 1.x line may carry `blocks` (2.1's plugin parts, drawn by the host). The page already drew a line of an unknown `who`, or with unknown fields, as its text, and the store kept unknown data keys; but the store refused a line whose `who` it did not know, so the whole chat failed to read. `Speaker` gains `Other(String)`, kept as its word, written back and sent as stored, and given to the helper as a note. The contract is under "A chat line" in `docs/architecture.md`. Tests: tests/it/store.rs (read, written back, sent; a chat of an unknown kind still refused), tests/it/robust.rs (through the API and the next turn), models.test.mjs, and the scenario "a chat line of an unknown kind, with blocks, is drawn as its text" on the sample chat "Can tickets have due dates?", now ending with such a line in the prototype and the fixture. No count rises | branch obeya-v2-chat-fallback |
| 2026-11-23 | O8.11: one reading of a chat's kind, a and b together, as the change is small. obeya-text.js gains `isWizard`, `isEpic` and `aboutTicket` (a chat about one ticket, not an epic); `chatTitle`, `chatKind` and `chatState` read them, and `chatTitle` takes a chat no longer listed as a new one, so obeya-side.model.js's stand-in wizard for a need whose chat is gone goes (the same "New chat"). The models (chat, side, composer, ticket, account, log, mega), obeya-page.js, obeya-acts.render.js, obeya-chat.render.js and obeya-ticket.render.js ask them; `c.joined` stays beside `isEpic` where it was. text.test.mjs checks the three on each kind and an unknown one. `chat-kinds-pages` 36 to 0; `pages-untyped` holds at 225; page-exports 210 to 213. pages.max raised, for the owner to confirm, in a commit of its own: the first view by 208 bytes of script, the total by 264, the parts and islands by 2 to 37 each. docs/architecture.md: the map's kind row | branch obeya-v2-o8-11 |
| 2026-11-23 | A plugin's phase by its name (D32): industry's samples refreshed at industry 832d7fa8 (69 samples; new `ticket.phase.json` and `tickets.phase.json`, nothing else changed). `answers::RowState` and `ViewState` read `state.phase` as optional. `decide::kind_of(kind, phase)` gives Obeya's kind, the label `tehas:p-<name>` for kind "phase" with a readable label, else the kind as it came; `phase_name` drops the prefix, `other_stage` and `stage_name` name the stage "audit-review", and `own_frozen` holds for a phase, so the ticket, its epic and its parts are frozen. A phase with no readable label is the stage "phase", not frozen. `plain` drops the prefix from industry's sentences and the progress facts; the ticket view's `state.kind` is Obeya's kind. `ViewState::stage_name` and `own_frozen` for library callers of `industry::read::ticket` (tehas-e2e). The page's `phaseName` in obeya-text.js names the stage and freezes the board card. The fixture, the prototype (`?sample=plugin`) and the D28 scenario move to `tehas:p-audit-review`; tests/it/other_stage.rs to the real shape. No count changes; pages.max raised (the first view by 368 bytes of script) | branch obeya-v2-phase |
| 2026-11-23 | No backwards compatibility, PR A (NC-A), industry 2.0 only, D33: items 1, 2, 3, 4, 7, 9, 10 and 15 of the sweep. A ticket row's `pulls` and `preview`, an offer's `roll`, a view's `pending` and a console piece's `size` lose their defaults: left out, the answer is unreadable; there and not readable, still none (`lenient` kept, as the owner's call under Found on the way; a `size`, then `next`). A close's `said` is required text, so a bare view is unreadable and Obeya's own sentence for it goes (web/chat.rs, and the page's fallback in obeya-acts.render.js). The skills' 404 is a refusal like any other: `Industry::skills` answers `Skills`, not an `Option`, and the fake's `no_skills` goes. The page's own sentences in place of an apply's and a move's `said` go. The tests that faked an older industry go or now check the field left out is unreadable; the tests' views and rows carry the fields, as industry's do, and so do the rows of the oracle's sign-in stand-in (signin-built.js), which sent none. Kept: the config defaults and `is_version` (configs win), the owner's call 1 lenient ticket readers. `pages-untyped` 226 to 225; pages.max lowered to what it measures: acts by 522 bytes of script, the total by 522. The review: `ordinal` in obeya-text.js, whose only caller was the move's fallback, goes with its test, so `page-exports` falls by 1 and the first view and the total by 210 bytes of script; D13 no longer says an industry before the roll is read, and points to D33 | branch obeya-v2-nc-a |
| 2026-11-23 | An answer by a plugin (D34, the owner's decision via the trio): tehas 2.1's plugin answer, `how` "plugin", `by` the bot's login and `plugin` {name, commit}, reaches Obeya as a logbook entry and a chat item. Obeya types no `how` (no enum to widen): `answers::Entry` reads `who`, `kind` and `text` and passes over the rest, and a view's `chat` is untyped and passed on, so nothing needed changing in the code. New tests hold it: `tests/it/plugin_answer.rs` (the server reads it, the page's view passes it on by its text, it is never the person's press, and the question's presses stay open to a person's answer), page tests in models.test.mjs and text.test.mjs, and the scenario "an answer by a plugin is drawn by its text, and the question stays open to the person" with #418's sample answer in the fixture and the prototype (`?sample=plugin`). The contract is "An answer by a plugin" in docs/architecture.md. No count changes; pages.max unchanged | branch obeya-v2-plugin-answer |
| 2026-11-23 | Grade at the end of O4, three fresh graders: R1 partial, R2 mostly, R3 mostly, R4 partial, R5 partial, R6 partial, R7 mostly, R8 mostly, R9 mostly, R10 not graded; adopting 3 of 3. The gaps feed O6 (R5, R4), O7 (R8) and the store and memory ports (R2, R6, R7) | f8f681a9 |
| 2026-11-23 | Fork values and temporary rises in docs/architecture.md: every check measured at the fork a38547a3 with the tip's script and checks (f50718b), the allowed files that came later read at their fork-era paths (`src/industry/http.rs` and `src/industry/read.rs` as `src/industry.rs`, `assets/obeya-routes.js` as `assets/obeya-data.render.js`), with the steps to measure again. No count and no max is above its fork value, so the rises table says none; the reports grew, `public-items` 580 to 748 and `page-exports` 200 to 214. Docs only, no count changes | branch obeya-v2-fork-values |
| 2026-11-23 | O8.12: the shell read once, JSON at the edge. obeya-routes.js's `shell(d)` reads the shell's `data-obeya-*` attributes once for each document (the factory, the landing, the version, attachments and the CSS map); the routes' paths and obeya-page.js read it, and obeya-kit.js takes the CSS map through `use(d, css)`. The answers' `json()` goes: obeya-routes.js's `bodies` hands the feeds' readers of the statuses that are data the body parsed, null when it is not JSON, as the client already parsed its presses' answers. routes.test.mjs checks both; answers.test.mjs passes bodies. `pages-json-parse` 2 to 0 outside obeya-routes.js; `pages-untyped` 225 to 224 (the feeds' accept maps typed); page-exports 213 to 215. pages.max raised, for the owner to confirm, in a commit of its own. docs/architecture.md: the map's shell row and the feeds' Ports row | branch obeya-v2-o8-12 |
| 2026-11-23 | O6.1: the bytes pinned before decide moves, tests and docs only. The whole progress object `read_progress` hands the helper, as bytes (`tests/it/frozen.rs`, every field set and the nulls); the console reply through the page API, `{"run":null}` and two pieces (a short size, a size that does not read); every close refusal through the page's act, in the order the checks run (reason missing or unknown, a note not text or too long, a duplicate with no `of`, `of` null, 0, a float, negative or a string, a duplicate of itself, an `of` on a non-duplicate), none sent; the fragment's bytes against `fragment.json` read in order. Test count 353 to 356; no count moves. The O6 design stays in `docs/plans/2026-11-22-o6-o8.md` rather than a copy | O6.1 PR |
| 2026-11-23 | O8.13a: types for the board. tsc reads the kit as it is vendored (its modules' JSDoc and `kit/vendor/solid.d.ts`), run where the modules are, so the drifted copies in `test/types/kit/` go; pages.test.mjs now holds the kit's Solid `.d.ts` equal to its library's exports, not the copies to the kit. obeya-parts.render.js's `viewOn` returns the kit's `Handle`. The pages are served as written, so the types with a body are declared in `assets/obeya-types.d.ts`, which tsc reads and nothing serves (build.rs serves no `.ts`; an assets test holds that no `.d.ts` is served), and a module names them with `@import`: the releases (`Pin`, `Unit`, `Slot`, `Releases`, its presses `Offers`, null or the two kinds left `unknown` for the board's guards, as `plain_presses` passes them) and an Auto release plan (`Planned`); the board's `Source`, `Card`, `Offer`, `Roll`; `Board` and `Press` are the model's own return types, and `Shown`, `Col` and `BoardUnit` are read from them, so tsc infers the rest. The store's `Chat` moves there too, which pays for `State` naming the releases and the plan. obeya-answers.js is unchanged; the mega and top bar models read the releases with `?.`, the same reading; `soundOffer` and `soundRoll` are type guards. Two `any` stay in the board, each a floor: `Unread` (industry's offers before the guards read them) and the pointer listeners' list, whose events differ by listener. Not in this PR: `Page` for `P`, the island events' detail map and `Answer<A>` (the acts and chat groups), the rest of `State`, `Tickets` and `View`. `pages-untyped` 223 to 183; page-exports 215 (unchanged); node tests 107 (unchanged). pages.max lowered to what it measures, the raise of the first round gone: the first view 217727 to 217526 bytes of script, the total 411797 to 411539, the board 46452 to 46407 and its island 34851 to 34703, dock 10319 to 10307, mega 15525 to 15513 and its island 9695 to 9683, the top bar's island 3635 to 3611 | branch obeya-v2-o8-13a |
| 2026-11-23 | O6.2: decide's tests by module, and the checks. No source change. tests/it/decide.rs is a module line for each of the 20 modules decide splits into, and each test moved as it is to `tests/it/decide/<m>.rs`; `words` splits in two, each half keeping its name in naming and presses. The pure D16 tests left tests/it/blueprint.rs for decide/presses.rs, blueprint.rs and state.rs; the fixture-only rules' tests (`urgent`, `append_agreed`, `asks`) went to tests/it/fixture.rs. The readings of the view (`took`, `progress_facts`, `others_pressed`) stay with their functions in decide/frozen.rs and decide/blueprint.rs, and go to industry_samples.rs with the bodies in O6.10, so no test splits here but `words`. New checks at today's counts: `core-untyped` 43 (decide 27, plain 11, bridge 5), `decide-root` 175, `state-words` 45 (the design's 39 and 167 were read at 11179cc; the design's pattern missed a match arm with a guard, the three in `needs`, so 45 and not 42), and the `core-surface` report (180). docs/architecture.md: their fork values (49, 163, 43) and the two above them under "Temporary rises". Test count 356 to 357, the split of `words`. No other count moves; pages.max untouched | branch obeya-v2-o6-2 |
| 2026-11-23 | Industry's samples refreshed at industry e305947 (the commit tehas-e2e pins; its public samples are the same as at 800aaac0, after #1646 and #1648) with `refresh.sh --at`, closing #135: 69 samples, one changed. `events.envelopes.sse` has industry 2.0's envelopes: keys `<n>-<cycle>` for `<n>@<time>`, `cycle` on the cycle events, `how` on started and `end` on parked and ended, parked without `started` and with `provider`, `set` or `observed` on the limit events, and the fields in the order api, source, event, data, when, key, at. Obeya reads none of it: the server passes an envelope on as it came (D30), and every test passed unchanged. New tests: assets/test/envelopes.test.mjs hands every envelope of the sample to the kit's `raise` and hears it once, the envelope itself; industry_samples.rs `each_envelope_reaches_the_page_byte_for_byte` plays the sample through the stand-in industry, the real client and the server's live stream, and each envelope's frame is `event: <name>` and the envelope as its one `data:` line, byte for byte. data.test.mjs's accepted envelope takes the new shape, as its comment says it is the sample's. Nothing a person sees changes; no count changes | branch obeya-v2-samples-135 |
| 2026-11-23 | O8.13a2: the honest any count after O8.13a. obeya-board.model.js's `Unread` was `@typedef {any}`, an alias that hid four any-sites (`can`, `soundOffer`, its changes, `soundRoll`) from `pages-untyped`. The guards take `unknown`: `rec`, a type guard, narrows a value to an object of unknown keys (`!!v && typeof v === "object"`, as `can`, `soundOffer`, `soundRoll` and the UAT check read it before), and each key is checked as before; a change is typed `unknown` where it is read (`Array.isArray` would give an element of `any`), and `rec` narrows it before a key is read; one `sn` checks a string or null for the five keys that take one; the two-word lists are compared word by word and `ROLL_STATES` is `unknown[]`. They accept and refuse the same values: the node tests and a differential run of the old and new guards over 300,000 generated offers and rolls agree; a change or a pull is now an object before its keys are read, which differs from the old truthiness only for a function, which JSON cannot carry. One `any` stays in the board, a floor: the pointer listeners' list in obeya-board.render.js, whose DOM events differ by listener. `pages-untyped` 183 to 182; node tests 107 (unchanged); cargo tests unchanged. pages.max lowered to what it measures: the board 46407 to 46344, its island 34703 to 34640, the total 411539 to 411476 | branch obeya-v2-o8-13a2 |
| 2026-11-23 | O8.13b: types for the chat. In `assets/obeya-types.d.ts`, never served: a chat's line as the server keeps it (`Line`, with its `Choices`, `Draft` and `Status`, read from src/store.rs; the store names it there), the chat's reading of a ticket's view (`ChatView`, only what its progress takes; the full `View` is the rest group's), the chat model (`ChatModel`, `Hello`, `Topic`, `LineView`, `DraftCard`; `Progress` is the model's own return type), its presses (`Row`, a ticket's `TicketRow` or an epic's `EpicRow`, read from `presses`, with `Act` for one press) and a stream `Item`. obeya-chat.model.js, obeya-chat.render.js, obeya-draft.render.js and obeya-composer.render.js name them with `@import`, and tsc infers the rest. The same readings: the releases read with `?.`, as the board reads them; a status with no stage (null in the store) is looked up only when it has one; the island's refs are declared, not cast from null; the box's `had` is the `keepFocus` context; an epic's presses carry `epic` as a constant, so the row narrows on it; a line, a day's mark and the greeting are read once into a constant, so the narrowing holds in the closures. `pages-untyped` 182 to 139 (183 to 140 before O8.13a2 merged in); page-exports 215 (unchanged); node tests 108 (unchanged; the tip merged in brings one). pages.max lowered to what it measures: the first view 217526 to 217198 bytes of script, the total 411476 to 411088, the draft card 5813 to 5753, the chat's island 34028 to 33990, the box's 10537 to 10506 | branch obeya-v2-o8-13b |
| 2026-11-23 | O6.3: `decide::state`, the one owner of the state words. The stages' items moved as they are to `src/decide/state.rs`: `Stage`, `stage`, `own_frozen`, `frozen_now`, `stage_name`, `state_words`, `said`, `is_ready`, `blueprint_open`, `frozen_while`, and the unknown states' and phases' items that came since the design (`OTHER_MAX`, `other_stage`, `is_word`, `PHASE_PREFIX`, `kind_of`, `phase_name`, D28, D32). New there: `Stage::WORDS`, which `word` reads; `Stage::name`, which `stage_name` uses; `is_held`; `Wait` with `text`, and `waits_on`. Callers: tools.rs's `STAGE_WORDS` and its unit test went, the stage filter reads `Stage::WORDS` (the test of the words moved to tests/it/decide/state.rs); `needs` and `bridge::note_of` ask `waits_on`; `plain::says` and `plain::view` ask `is_held` (a kind that is not text is not held, as before); web/chat.rs names `Stage::Review` and its name; `own_turn`, `progress_said` and `kept_said` ask `stage(kind) == Some(Stage::Plan)`; `urgent` went to the fixture. Callers gain the `state::` segment; no item is renamed, so the stored `Status` is unchanged. `state-words` 45 to 0, `decide-root` 175 to 156; `core-untyped` 43, `core-inward` 8 and `untyped-signatures` 100 unchanged; `core-surface` 180 to 186 (six new items and the module line, less `urgent`, which went to the fixture), `public-items` 748 to 755. docs/architecture.md: the counts, "Temporary rises" (none left), the stage words' row of the knowledge map. Test count 357 to 359 (the unit test of `STAGE_WORDS` out; the words, `is_held` and `waits_on` in). pages.max untouched | branch obeya-v2-o6-3 |
| 2026-11-23 | O6.4: `decide::tickets` and `decide::releases`. The ticket row's items moved as they are to `src/decide/tickets.rs`: `Ticket`, `Hold`, `tickets_from`, `mark_frozen`, `PREVIEW_UP`, `TryIt`, `try_it`, `web_host`; the releases' to `src/decide/releases.rs`: `minor_of`, `Places` with `from_releases` and `of`, `epic_refused`. `mark_frozen` and `web_host` are private; `web_host`'s test of bad addresses goes through `try_it` with a serving preview, which is None exactly when `web_host` is. New: `releases::where_said`, `pub(super)`, the slot arms of `Filing::place`, which calls it for a ticket in no epic with the same sentences. Each module names industry's answer types on one `use crate::answers` line (Preview, Tickets; Pin, ReleasesAnswer) in place of inline paths. decide.rs names `tickets::Ticket` and `tickets::TryIt` by path, with no `use` line. Callers gain the `tickets::` or `releases::` segment; nothing is renamed, so the stored `Status` (`try_it: Option<TryIt>`) is unchanged. `decide-root` 156 to 144, `core-inward` 8 to 5 (the design said 10 to 7; AP had taken it to 8 before); `core-untyped` 43, `untyped-signatures` 100 and `state-words` 0 unchanged; `core-surface` 186 to 187 and `public-items` 755 to 756 (two module lines and `where_said`, less `mark_frozen` and `web_host`). docs/architecture.md: the counts and "Temporary rises". Test count 360 (unchanged). pages.max untouched | branch obeya-v2-o6-4 |
| 2026-11-23 | O8.13c: types for the acts. In `assets/obeya-types.d.ts`, never served: `Page`, the page's context `P` (the window, the document, the store's reads and writes, `ask` as obeya-routes.js names it, and the controller's own functions), which obeya-page.js now types `P` with, so tsc checks it where it is made; it replaces obeya-acts.render.js's `[k: string]: any`. Beside it `Approve` (the board model's `approveOf`), `Ticket` (the store's), `Offered` (a press as industry offers it) and `Acts` (what a view says of the planner's presses). The presses name the plan (`Planned`), a pin (`Pin`; `moveUnit` takes the releases' pin, null keys and all, as it already sent them), a choice and the asks' answers as `unknown`; the new chat's answer and the row and view `told` reads are cast once where they are read. The same readings: the releases read with `?.`, an epic's plan says its why when nothing is asked, the UAT address is read once into a constant so the closure keeps it. One `any` stays in acts: the island events' detail map (`events`), the rest group's with `islandEvent`. `pages-untyped` 139 to 120; page-exports unchanged; node tests 108 (unchanged). pages.max lowered: the first view 217198 to 217177, the presses 40495 to 40413, the total 411088 to 410985. `told` is typed by its dependent parameters (`Told` in obeya-types.d.ts), so its four casts went; the new chat's answer, a marked press and a line's choice are named there too (`NewChat`, `Marked`, `LineChoice`) | branch obeya-v2-o8-13c |
| 2026-11-23 | O6.6: `decide::refs`, `naming`, `search` and `commands`. The items moved as they are: to `src/decide/refs.rs` `CHAT_ID_CHARS`, `CHAT_ID_LEN`, `chat_id`, `is_chat_id`, `ticket_number`, `chat_refs`, `ticket_refs`, `exact_only`; to `naming.rs` `FLORA`, `helper_name`, `title_from`; to `search.rs` `STOP`, `keywords`, `prefix`, `fit`, `Subject`, `better_chat`, `Found`, `starts_word`, `search_tickets`, `snippet`; to `commands.rs` `BUILTIN`, `is_command_name`, `command_of`, `definition`. `CHAT_ID_CHARS`, `CHAT_ID_LEN` and `keywords` became private. Callers gain the module segment; nothing is renamed and no test changes but its paths. `search_tickets` names `tickets::Ticket` (O6.4) on search's `use` line. `decide-root` 144 to 118 (the 25 items and decide.rs's `use crate::related`; 156 to 130 before O6.4 merged in); `core-untyped` 43, `core-inward` 5 and `untyped-signatures` 100 unchanged; `core-surface` 187 to 188 and `public-items` 756 to 757 (four module lines, less the three made private). docs/architecture.md: the counts, "Temporary rises", the knowledge map's row of the chat id and ticket number forms. Test count 360 to 360. pages.max untouched | branch obeya-v2-o6-6 |
| 2026-11-23 | O6.5: `decide::news`. What a chat is told about its tickets moved as it is to `src/decide/news.rs`: `changes`, `ready_said`, `previews_up`, `Told`, `told_since_ready`, `tell_try`, `millwright_news`. `millwright_news` takes `&[news::Acted]`, the millwright's action in Obeya's words (`what: &str`, `at: Option<i64>`), in place of the ticket view as `Value`; web/chat.rs `tell_millwright` and `tell_millwright_in` take `&[answers::Act]` from the strict view (`a.read.millwright.acts`) and hand them over. The key is the same digits for an integer `at` and empty for none; a string `at` or a `what` that is not text never reaches it, as the view does not read then. Departure from the design: it said `&[Act]` in news with `core-inward` +1, to 8; a core type of its own, as AP did with `decide::Waiting`, keeps `core-inward` at 5, so no count rises. `decide-root` 144 to 137, `untyped-signatures` 100 to 97, `core-untyped` 43 to 40 (the design said 4; decide.rs keeps its `serde_json` use line for the others), `core-inward` 5 and `state-words` 0 unchanged; `core-surface` 187 to 189 and `public-items` 756 to 758 (the module line and `news::Acted`). docs/architecture.md: the counts, the knowledge map's ticket-view row; docs/handover.md names the modules. Test count 360 (unchanged). pages.max untouched | branch obeya-v2-o6-5 |
| 2026-11-23 | O8.13d (part): the callbacks that read what the store already names (a release's slots, its units, a ticket's view of the store) lose their `any` and take the type tsc infers from the store's `State`; where the source is still untyped (a model's output drawn by its render, a ticket's view, the search's hits) the `any` stays and a tsc error would show it; a callback whose parameter tsc already infers from an `any[]` keeps no annotation. `pages-untyped` 120 to 111; page-exports unchanged; node tests 108 (unchanged). pages.max lowered to what it measures: the total 410985 to 410795, and the dock, list, mega, search and ticket parts with their islands, and the side island. Not done in this pull request: the tickets and releases feeds named once at the feed edge (`Tickets`, `ReleasesFed`, `TicketsFeed`, `ReleasesFeed`), which took `pages-untyped` to 107 but put the first view 75 bytes over its line after the comments it touched were tightened; the `View`, `State`'s remaining `any` (view, hits, needs, commands, uploads), the models' outputs and the `Events` map are left for the next step | branch obeya-v2-o8-13d |
