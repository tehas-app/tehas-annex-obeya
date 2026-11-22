# Research: tehas-docs and tehas-om, for the Obeya helper spec

Read 2026-11-22. Read only.

Refs. `D:` = tehas-docs `origin/main` @ a2dfb9d. `OM:` = tehas-app/tehas-om
`origin/main` @ cd83d63 (v0.3.0). Plugins: diagnose @ 68b4ca6, sentry @
dcb22a7, testmap @ f75924c (each `origin/main`). `FL` =
`D:wiki/interactions/factory-learning.md`. "Says" = the document. "Inference"
= mine.

Coverage. Read in full: every raw decision named in the brief, the Obeya, O&M
and Yokoten pages, the system map, tehas-om's README, AGENTS, changelog, both
specs, the example config and the three plugin READMEs. Read in part (heads
and grepped sections): the other component pages, factory-learning (2258
lines; sections on what exists, the record, collection, the store, MCP, the
secretary, confidentiality, break room, the build, formalization, hand work,
measuring, order of work), cycle scoring, Kaizen, plugins, host bridge,
outputs. Not read: tehas-obeya's own docs, tehas-industry, tehas-yokoten code.

---

## 1. Component map

| Component | What it is | State | Relation to Obeya's helper | Source |
| --- | --- | --- | --- | --- |
| tehas (factory) | One install per repository; issue in, pull request out | Built | Obeya never touches it; reads through industry | D:wiki/components/factory.md:7-17; D:wiki/components/obeya.md:134-138 |
| pi-rukas | The work cycle (explore, plan, develop, review) inside a factory | Built, public | No direct link. Its vipune memory is per cycle and thrown away | D:wiki/components/pi-rukas.md:7-20; FL:65-70 |
| tehas-industry | Runs several factories; gateway, queue, workshop | Built | Obeya's only way in; models through its gateway | D:wiki/components/industry.md:7-12; D:wiki/components/obeya.md:123-130 |
| Workshop | Industry's container: millwright sessions, ticket pages, ticket chat, wizard, managed tickets, milestones | Built | Obeya calls its routes; the ticket chat's assistant and the wizard are what Obeya's chat is | D:wiki/components/workshop.md:6-35; D:wiki/components/obeya.md:33-38 |
| Millwright | Keeps a factory's work moving; ten skills; `memory.db` | Built | "not the millwright": Obeya's chat is the wizard and the assistant | D:wiki/components/millwright.md:7-8,156-173; D:wiki/components/obeya.md:33-35 |
| Ticket wizard | Service that writes a ticket with a person and files it as them | Built | Obeya "grows no second wizard": it calls this | D:wiki/components/workshop.md:32; D:wiki/components/obeya.md:35-37 |
| Concierge | Bot for anonymous visitors on public dashboards | Built, set up nowhere | Precedent for a public chat | D:wiki/overview/glossary.md:52 |
| Industrial engineer | Observer across factories; `industry-engineer` scores merged cycles | Scoring built, nothing scored; observer an idea | Proposed extractor of chat decisions "at shift handover" | D:wiki/components/industrial-engineer.md:7-17; FL:475 |
| Night guard | Dependency vulnerability patrol | Built, run | None direct | D:wiki/components/night-guard.md:7-21 |
| Remanufacturing | Rework of old code as ordinary cycles | Industry half built, never run | None direct | D:wiki/components/remanufacturing.md:7-22 |
| Yokoten Library | Store of learnings and numbers, served over MCP | Built and tested; demo runs; no industry posts to it | The intended home of learnings; the wiki says Obeya's memory is "never tehas-yokoten" | D:wiki/components/yokoten.md:7-36,55-62; D:wiki/components/obeya.md:154-161 |
| Warehouse, knowledger, ledger | Earlier names of the same store (all 2026-11-12) | Renamed away | Names only | D:raw/decisions/2026-11-12-knowledger.md:7-12; 2026-11-12-tehas-ledger.md:6-14; 2026-11-12-tehas-yokoten.md:6-8 |
| Secretary | A read-only `ask(question)` in Yokoten: records plus a cited recommendation | Idea; step 21 of 24 | A knowledge lookup the ticket chat would call. Not a personal assistant | D:raw/decisions/2026-11-12-secretary.md:6-14; FL:650-713,2108 |
| Break room | Freeform chat channels in Yokoten, analyzed when a chat ends | Idea; schema in the design output | The one precedent for "chat ends, learnings drafted". Explicitly not Obeya's bot | D:raw/decisions/2026-11-12-break-room.md:6-12; FL:1021-1043; D:wiki/components/obeya.md:82-86 |
| Crystals | Citable Yokoten fragments with a time-sortable id | Built in the prototype | A way for the helper to cite instead of copying | D:raw/decisions/2026-11-12-yokoten-crystals.md:6-12; FL:109-130,1140 |
| noni | Outside project: decisions and order as files in git | Idea, not adopted | Its rule "a policy said in chat becomes a decision only on its own press" is the owner's choice | D:wiki/components/noni.md:7-17; D:raw/decisions/2026-11-10-noni.md:23-24 |
| Billet | Reference patterns for new projects (decision not read closely) | Idea | None direct | FL:406 |
| Proving grounds, Protolab | Work outside factories as a source of learnings | Idea | Precedent: a session reports its learnings at its end | D:raw/decisions/2026-11-12-proving-grounds.md:6-7; FL:1637-1648 |
| Monozukuri Lab | Idea to prototype to spec | Built | Feeds tickets; none direct | D:wiki/components/monozukuri.md:17-20 |
| Parts bin | Design system components as a quality gate | Idea | None direct | D:wiki/components/parts-bin.md:7-13 |
| Kata Skills | Repository of proven skills for pi-rukas | README only; all draft | The named home for skills that proved themselves; vetting by a person, pinned | D:wiki/components/kata.md:15-27,64-69 |
| Kaizen Board | Improves the system; proposals, trials, standards, rollouts | Design only; needs industry | The intended measure and rollout path for any improvement | D:wiki/components/kaizen.md:7-16,129-138; D:raw/decisions/2026-11-07-kaizen-requires-industry.md:6 |
| Backlog, improvement loop | Machines file `tehas:improvement` findings into a private backlog | Built | Where a helper finding about the product itself would go | D:wiki/components/kaizen.md:172-192; D:wiki/overview/glossary.md:35,70 |
| Benchmarks, tehas-e2e | Model and version benchmarks; released parts tested together | Built (owner's tools) | Neither page mentions chats. Obeya in e2e is planned | D:wiki/components/benchmarks.md:7-13; D:wiki/components/obeya.md:132 |
| Host bridge | A host adds menu items, notes, stats to a factory dashboard | Built | Obeya's menu item and notes; public, nothing personal | D:wiki/interactions/host-bridge.md:7-20; D:wiki/components/obeya.md:140-143 |
| Plugins (tehas) | Pinned, sandboxed, granted programs | v1 specified, not built | "a skill and tools for the factory's chats" is plugins v2 | D:wiki/interactions/plugins.md:7-41,90-102; D:outputs/2026-11-21-tehas-app-start/start.md:170-175 |
| Events | Symfony-style dispatcher | Planned for 2.0.0, unspecified | A possible trigger surface | D:wiki/interactions/plugins.md:104-110 |
| MCP server (factory) | Read-only, sixteen tools, 30 days of sessions | Built | A read path, through industry | D:wiki/components/factory.md:202-227 |
| Factory Engineers | People who set up an industry for a customer | Role, decided | The helper's users may include them | D:wiki/components/factory-engineers.md:7-12 |
| Hand work, working on the line | A developer works a ticket by hand; learnings ingested | Decided; ingestion not built | Precedent: human input reaches learning without filing tickets | D:raw/decisions/2026-11-19-hand-work.md:8-10; 2026-11-19-working-on-the-line.md:7-12; FL:1588-1627 |
| After sales / O&M (tehas-om) | Field feedback after the gate | Built v0.3.0, deployed nowhere | Section 4 | D:wiki/components/om.md:14-19 |
| Obeya Room | Chat page per factory | Wiki page marked Outdated; v0.6.1 released 2026-11-21 | Itself | D:wiki/components/obeya.md:19-27 |
| Polyfill, EGM, outside parts | Stand-in pi extensions; an outside plan-review plugin; suppliers | Built / idea / decided | None direct | D:wiki/components/polyfill.md:7-10; egm.md:7-18; outside-parts.md:17-22 |

---

## 2. Data collection inventory

| Data | Recorded | By | Where | Retention | Who reads | Privacy rule | Read API for a chat |
| --- | --- | --- | --- | --- | --- | --- | --- |
| Factory state store | Approvals, cycles, parks and questions, planning sessions, action journal, poll costs | tehas `store` | `~/tehas/state/tehas.db` | Not stated | The factory | Host only | Via factory API and MCP, through industry (D:wiki/components/factory.md:18-22) |
| Factory analytics | Runs, steps, roles, issue events, poll samples; tool calls and failed tool calls since schema 4 | tehas | `state/analytics.db` | 365 days | Dashboard (ten-day report); `tehas analytics export` | Counts | `factory_outcomes` MCP tool, a year back (D:wiki/components/factory.md:41-52,205-206) |
| Sessions and logs | Cycle sessions, masked | tehas | Factory host | 30 days | MCP key holders | A key holder "sees its code and issue text as the agents saw them" | Factory MCP, sixteen tools (D:wiki/components/factory.md:202-220) |
| Cycle scores | One score per rubric per merged cycle, reason, models, cost | `industry-engineer` | `engineer.db` on the industry host | Meant to outlive the 30-day traces | `industry status`; millwright via `industry-mcp failing-scores` | Not stated | `industry-mcp failing-scores`. Nothing scored yet (D:wiki/interactions/cycle-scoring.md:11-16,158-160,223-225; D:wiki/components/millwright.md:186-189) |
| Millwright memory | Cases, actions, lessons, observations, triage rows, asks | Millwright | `memory.db`, local SQLite, never committed | Not stated | The millwright only; "local and never shown" | Host only; two millwrights, two memories | None (D:wiki/components/millwright.md:162; FL:45; D:wiki/interactions/cycle-scoring.md:220-221) |
| Millwright skills and trait files | Lessons that held | `millwright-improve`, by reviewed pull request | tehas-industry `skills/` | git | Anyone with the repository | No installation's names | git (D:wiki/components/millwright.md:163-173) |
| Agents' vipune memory (cycle) | Plan revisions, lens findings, developer brief | pi-rukas | Per-cycle store | Deleted with the workspace | Nobody after the cycle | n/a | None: "every read is empty and every write is lost" (FL:53,65-70; D:wiki/components/factory.md:379-381) |
| Workshop ticket chat and logbook | A person's chat about a ticket; pressed decisions | Workshop | Workshop store | Not stated | That person | A person's own | Workshop routes. Chat decisions sit in "Seven places, not reconciled. The transcripts have no reader" (FL:49; D:wiki/components/workshop.md:29-30) |
| Managed ticket state | One state per ticket with a history | Workshop | Workshop database | Not stated | Workshop pages | n/a | Workshop routes (D:wiki/components/workshop.md:33) |
| Gateway usage | Token counts per factory, pool, model; cache hits; speed | Industry gateway | JSON lines file, `live.json`, `usage.db` | Records rotate at 64 MiB, never deleted | `industry status`, workshop pages, bridge `tokens` | "counts, not content: no prompts, no answers" | Workshop pages; bridge (D:wiki/interactions/model-traffic.md:48-65) |
| Gate journal | Every request the workshop makes through the millwright gate | Industry host | Host journal | Not stated | Operator | n/a | None (D:wiki/components/workshop.md:54-55) |
| Industry archive | Cycle history and analytics copies | `industry factory archive` | `[archive] dir`; posted to Yokoten if set | Kept | Operator | n/a | None; neither industry posts to Yokoten (D:wiki/components/industry.md:22; D:wiki/components/yokoten.md:61) |
| Yokoten numbers | Analytics copies, schemas 1 and 4 | Industry posts | PostgreSQL, partitioned | "keeps it for good" (first design) | Through security-barrier views | Access enforced in the store | `numbers_query` MCP, `GET /v1/views` (D:wiki/components/yokoten.md:25-33,90-92) |
| Yokoten learnings, candidates, evidence, verdicts | A statement of 300 characters at most, scope, status, evidence pointers, yes/no/not sure | `share`, `signal_send`, `change_send`, people's presses | PostgreSQL | Retired, kept as history; proposed after 90 days unseen | Per key; default role reads everything | Generic only; contributors whitelisted; scrubbed | MCP: built per the wiki are `share`, `signal_send`, `change_send`, crystals by link; `learning_query`, `context_get`, `ask` are listed as ideas (FL:84-96,593-604,1135-1173,1732-1738) |
| Yokoten signals | A raw chat line formalized by a connected model | `signal_send` | Queue payload only | "cleared on settle" | The analyzer | Raw text "used in memory and not stored" | Write only (FL:1100-1110; D:raw/decisions/2026-11-12-yokoten-analyzer.md:6-10) |
| Secretary questions | The concern asked and whether a record answered | Secretary | Counts | n/a | Digest | "Question text is not kept: it may hold names" | Idea (FL:690-692) |
| Backlog findings | `tehas:improvement` and millwright findings | Improvement loop, millwright, engineer | tehas-backlog, private | git host | Owner | Never a public tracker | Tracker (D:wiki/overview/glossary.md:70; D:wiki/overview/system-map.md:123-126) |
| Night guard record | Patrol results | `industry-patrol` | `record.db` | Not stated | Operator | n/a | None (D:wiki/components/night-guard.md:17-18) |
| Host bridge | Menu, ticket notes, token use | Workshop answers | Not stored; answered per request | n/a | Every dashboard visitor | Public: "nothing personal goes into it" | It is the output (D:wiki/components/obeya.md:140-143) |
| Obeya chats and per-person memory | Chats, pins, anchors, recent tickets | Obeya | A store per login behind `Memory`; vipune proposed | Open | That person and their helpers only | "never the team's store and never tehas-yokoten"; removal removes from store and index in one step | Obeya's own. Wiki page is outdated; retention and location listed as open (D:wiki/components/obeya.md:39-43,154-161,189-196) |
| MCP keys | Keys, owner, grants | tehas | SQLite in tehas | Revocable | Issuer | Read only for now; grants scoped to a feature or one tool | Planned, tehas #2690 (D:raw/decisions/2026-11-21-mcp-keys.md:6-14; 2026-11-21-mcp-key-permissions.md:6-10) |
| tehas-om known failures | Fingerprints reported, alerted | tehas-om | `known.json` state file | Not stated | tehas-om | Kinds and counts only | None (OM:om.example.toml:3; OM:docs/specs/2026-11-21-om.md:155-157) |
| tehas-om drafts | Title, body, signal, analysis, priority, fingerprint | tehas-om | Outbox, one JSON file each | "never pruned" | `industry om intake` | No client data; no message, log line, user or request | File read by industry only; then the ticket itself (OM:docs/specs/2026-11-21-om.md:130-157,174-175) |
| tehas-om plugin runs | Log (1 MiB, newest 20 runs), model token counts | Runner | `<dir>/<name>/runs/` | 20 runs | Operator | "Counts, not bodies" | None (OM:docs/specs/2026-11-21-plugins.md:203-204,268-269) |

Not found in the wiki under these names: a "GitHub writes log", a "test map"
store, a built "code index". The code index appears as an idea that "stays with
the project" (FL:884-891) and as parked plugin work for 2.1, "the MCP code
index, #2754" (D:wiki/decisions/architecture-method.md:553-556). "testmap" is a
tehas-om analyzer plugin, not a store (section 4). If a GitHub writes log
exists it is in tehas-industry, which I did not read.

---

## 3. Owner decisions that constrain or direct the helper

**Role and personality.** tehas-docs holds no owner decision on the helper's
personality, friendliness or tone. The only Obeya decision in `raw/` is the
chat bot: "obeya can be accessed via a bot that joins a chat like Teams, Slack"
(D:raw/decisions/2026-11-19-obeya-chat-bot.md:7-8). The wiki's role statement
is from Obeya's own decisions: "The chat is the ticket wizard and the ticket
assistant in one place, not the millwright" and "Obeya grows no second wizard
and no second assistant" (D:wiki/components/obeya.md:33-37). The tone rule
that conflicts with "friendly" is in tehas-obeya's AGENTS.md, not tehas-docs:
"polite and professional, short and plain. No exclamation marks, no 'glad to
help', no apologies or praise". Inference: "friendly, like a software
consultant" is a new direction that needs an entry in Obeya's
`docs/decisions.md` and a prototype change first (AGENTS rule 1), and a raw
decision in tehas-docs.

**The secretary is not the personal assistant.** "the ledger can also host a
secretary to search information and suggest answers so the consumers don't
need to know exactly - they could ask "i want to add a modal" secretary would
return the records and recommendation"
(D:raw/decisions/2026-11-12-secretary.md:6-9). Undecided: "whether the ledger
runs a model at all, which model, its cost, whether pi-rukas agents may call
it, and whether questions are kept" (same, :13-14). The wiki's proposal: one
MCP tool `ask`, read only, stateless, "Its answer is not a learning and is not
stored" (FL:657,688-689). The ticket chat is listed as its first consumer
(FL:708). Inference: the secretary is a knowledge service the helper would
call; the helper is the assistant.

**What a chat may feed into learning.**
- "this should include things like the codebase conventions, typical ticket
  adjustments, chat based decisions and more"
  (D:raw/decisions/2026-11-12-factory-learning.md:16-17). This asks for it.
- "queries should be able to be scoped to a repo / ticket / pr - so that we
  could, for example make sure our own ticket chat would use this data storage
  for accessing information scoped to that ticket, but also having read access
  to a wider view of the repository" (same, :27-30). This asks for the read
  side.
- "yokoten should have an llm that summarizes and analyzes the input - e.g.
  message from a chat in tehas "man this sucks, it takes forever to load" and
  formalize that to something in the context of that ticket, the parts the pr
  touched, etc." and "it should connect one, not have one internally"
  (D:raw/decisions/2026-11-12-yokoten-analyzer.md:6-10). This asks for chat
  lines as signals. Built as `signal_send` (FL:1163-1165).
- "can we have the skill loaded and then at the end of the session the
  decisions and learnings are sent to yokoten"
  (D:raw/decisions/2026-11-12-yokoten-pr-feed-and-trends.md:9). Said of
  vibecoding sessions; the closest precedent for a chat that reports itself.
- "A policy said in chat becomes a decision only on its own press, never by
  itself" (D:raw/decisions/2026-11-10-noni.md:23-24).

**Names and generic-only.**
- "make sure during ingestion/extraction you never mention any specific names
  accounts etc" (D:raw/decisions/2026-11-12-factory-learning.md:18-19).
- "all information must be generic and not contain exact product/repo terms so
  no secrets or deep insight from clients/projects leak"
  (D:raw/decisions/2026-11-12-yokoten-generic-only.md:6-8). Undecided: "Where a
  project's own specific anchors (paths, names) live, if anywhere" (:12-13).
  The wiki proposes the project's own repository (FL:517-522).

**Confidential.** "this would be for a confidential project where we want to
be 100% sure nothing goes there"; "we should explicitly whitelist projects
that can contribute - default is read only"; "project as in specific factory
(repo)" (D:raw/decisions/2026-11-12-yokoten-confidential.md:6-12). Also "a
specific industry/factory can be enforced not to be able to share information,
but can consume" (2026-11-12-yokoten-consume-only.md:6-7).

**Observations, not facts.** "that information should always be questioned and
not set as a fact, it's more like "this here project did it like this in March
2026"" (D:raw/decisions/2026-11-12-yokoten-observations-not-facts.md:6-7).

**Citations.** "users can cite individual yokoten fragments to pass
information around without copy-pasting"
(D:raw/decisions/2026-11-12-yokoten-citations.md:6-7); "the UUID used should
be sortable by time" (2026-11-12-yokoten-crystals.md:8).

**Approval, in the order given.**
1. "a person should be able to click yes good idea, no not a good idea or not
   sure" (2026-11-12-yokoten-three-way-press.md:6-7).
2. "we can start with manual learning and change that later"
   (2026-11-12-yokoten-manual-first.md:6).
3. "you can activate automatically, but ideas can be weighted like this
   initially" (2026-11-12-yokoten-auto-weighted.md:6-7).
4. "and presented in the dashboard for approval"
   (2026-11-12-yokoten-approval-list.md:6).
5. "selecting by hand does not scale - it should be decided based on the
   activity following it"; "we can weigh the decisiosns"
   (2026-11-12-yokoten-outcome-weighted.md:8-9).
Built in the prototype: "an agent's verdict refused without a person's press"
(FL:1141).

**Who reads.** "mcp access management can be designed to be granular, but by
default we have a role that has access to everything"; "make sure there are
easy-to-access agent interfaces so there is a low barrier to start sharing
information" (2026-11-12-yokoten-access-and-agents.md:6-10). MCP keys: "keep
read for now, but build for options - also that you can scope them to features
/ functions" (2026-11-21-mcp-key-permissions.md:6).

**Other.** "it is key to keep retiring knowledge that is outdated"
(2026-11-12-yokoten-retire-and-remanufacture.md:6). "make sure all input is
async and queued so yokoten input/output never blocks even at high loads"
(2026-11-12-yokoten-async.md:6-7). "tehas and tehas-industry can run on just
sqlite, but also can be configured to yokoten"
(2026-11-12-yokoten-models-and-optional.md:9-10). Inference: Obeya's loop must
also work with no Yokoten configured.

**Conflicts with "record learnings from the chat".**
- Obeya's privacy (AGENTS rule 3; D:wiki/components/obeya.md:154-161): a
  person's memory is "never the team's store and never tehas-yokoten". The
  wiki marks its conclusion, that this keeps chats out of factory learning, as
  [INFERENCE], not an owner decision. Recording learnings needs a new
  decision: what leaves a private chat, in what form, on whose press.
- Removing a chat "removes it from the store and its index in the same step".
  A learning drafted from a removed chat has no rule yet.
- Yokoten rule 4, "Counts and facts, not content: no prompts, answers,
  credentials or secrets in any kind", is Disputed against learnings as text;
  three options, owner has not chosen (FL:568-584;
  D:raw/decisions/2026-11-12-factory-learning.md:34-36).
- Generic-only means project-specific helper knowledge cannot live in Yokoten.
- Break room text: "the transcript is dropped" after analysis (FL:1037-1040),
  a proposal; keeping any text is undecided.

---

## 4. tehas-om in detail

**What it is.** "tehas Operation and Maintenance (O&M) is a new (closed
source) repository"; "it should be able to track a live system, connect to
datadog and other similar tools and get signals of failures"; "these failures
will be analyzed against the tehas source code and can report tickets"; "it
can alert and elevate items"; "we don't want to create an uptime monitor";
"it should be it's own product"; "tehas-om plugins can extend monitoring and
debugging tools" (D:raw/decisions/2026-11-21-om.md:6-29). It follows the
2026-11-19 direction that after the gate "the next step is not up to us" but
"there can be a feedback loop from tracking the production system (live
instance) to feed back into the feed queue"
(D:raw/decisions/2026-11-19-after-the-gate.md:8-15).

**Guarantees and non-goals** (OM:AGENTS.md:15-33;
OM:docs/specs/2026-11-21-om.md:30-51): integrate, never monitor; "Kinds and
counts, never the client's data. A signal has no field for a message, log
line, user, request or value"; nothing starts a cycle (no `tehas:` label);
triage is a pure function; fail closed; the product never depends on it.

**Flow.** Sources, one output check, triage (ignore, file, elevate, alert),
analysis against a git checkout at the running release, a draft ticket with
"done when" (OM:README.md:32-46; spec :95-145). A failure's fingerprint is
service, kind and innermost frame, so it "keeps one ticket across releases"
(spec :75-77). Priority `p1` with an alert, `p2` elevated, `p3` filed (:107).

**Sinks.** Outbox files for `industry om intake`, which files as the
industry's App with labels `om` and `om:p1` to `om:p3`; or GitHub issues
directly; a Slack-compatible webhook for alerts, "Never the body" (spec
:149-153; D:wiki/components/om.md:74-94).

**Plugins** (OM:docs/specs/2026-11-21-plugins.md). Two kinds: `source` writes
signals, `analyzer` writes findings (:19-22). Grants: `net:<host>`,
`secret:<NAME>`, `product`, `model:<tokens>` (:83-88). Reserved, refused by
name: `sink:`, `alert:`, `view`, `action:`, `hook:` (:113-114). Findings: a
summary up to 140 characters, at most 20 findings of up to 300 characters;
"There is no verdict: an analyzer informs a ticket, it does not gate one"
(:285-288).

| Plugin | Kind | Collects | Exposes |
| --- | --- | --- | --- |
| sentry | source | Unresolved issues in the window, the latest event's stack, release, link. "Dropped: every message, value, variable and user" | Signals (sentry README:3-7) |
| testmap | analyzer | The product's source at the running release | "which of the product's tests touch the code where it surfaces", or "the note that the first test is still to be written", under "From testmap" in the ticket (testmap README:3-7) |
| diagnose | analyzer | Kind, count, stack and source around the product's own frames (at most four, 25 lines each side, 20000 characters), sent to a model through tehas-om's socket | Three findings: "the likely cause, a suggested fix and how to confirm it, each with the model's confidence" (diagnose README:3-8) |

Note: testmap maps tests to one field failure's frame; it is not a general
"which tests cover this area" service. Diagnose reads field failures; it does
not diagnose a factory stop (that is `millwright-diagnose`).

**Built this week versus planned.** All on 2026-11-21: v0.1.0 (sources, check,
triage, analysis, draft, sinks), v0.2.0 (runner, egress, sentry, testmap),
v0.3.0 (model socket, diagnose) (OM:CHANGELOG.md:3-36). Four pull requests,
all merged; no open pull requests, no issues, one branch. Industry's intake is
merged, in no release (D:wiki/components/om.md:80-82). Deployed nowhere; "no
real model has read a failure yet" (plugins spec :300); Sentry reached only
with a dummy token (D:wiki/components/om.md:162-164). Open: outbox pruning,
who the client is for our own products, consent, Jira and PagerDuty sinks,
private-address tools, "Commonly found issues across products could become
learnings in tehas-yokoten: an idea" (spec :170-185).

**Data and APIs.** No HTTP API, no MCP, no store beyond `known.json`, the
outbox and run logs. What others can read is the ticket.

**How it could feed the helper** (inference):
- A ticket labelled `om` and `om:pN` with the marker `<!-- tehas-om
  fingerprint=… -->` is recognisable. The helper can explain it: what the live
  product shows, where it surfaces, what "From testmap" and "From diagnose"
  say, and that it waits for a person's approval. A natural skill: "field
  report triage".
- "This ticket's change broke in production" is not available directly. A
  draft carries the release and the frame, not the change that caused it.
  Joining a field failure to the ticket whose change touched that file is new
  work, in industry.
- Elevations arrive as comments on the same issue, so the helper can say a
  failure got worse.
- The helper's "done when" answers can reuse tehas-om's three criteria.

**How the helper's loop could feed it** (inference): little today. tehas-om
has no input but sources and config. What a person tells the helper about a
field report (a false alarm, the real cause) could become a Yokoten candidate
under the spec's own idea, or a proposal to change `[rules]`.

**Overlap.** tehas-om plans no chat or assistant surface. Its only
person-facing output is the webhook alert and the ticket. `view` is reserved.
No overlap with Obeya.

---

## 5. Self-improvement precedents

What exists, to plug into rather than invent:

1. **`millwright-improve`**: `memory.db` lessons with scope and evidence;
   "Lessons that held, in prose" reach the skill by "A reviewed pull request"
   (D:wiki/components/millwright.md:158-173). In the workshop it "never
   pushes: each change worth making goes to the backlog as a 'Skill review:
   <factory>' item" (:63). Warning from the review: "65 adopted lessons, of
   which only 16 were seen twice"; "six 'Skill review' items were filed with
   nothing folded" (FL:59-63). A loop that only files review items stalls.
2. **skills-evolve draft**: skills change at the end of a shift and merge by
   themselves, each shift's skills commit recorded. "It conflicts with the
   industry's rule that nothing merges on its own"
   (D:wiki/components/millwright.md:175-180). Only the recording is built.
3. **Cycle scoring** (owner: "let's adopt these 5 ideas",
   D:raw/decisions/2026-11-08-adopt-cycle-scoring.md:7): rubric files in
   markdown (criterion, bands, pass line), a scorer and a checker of different
   models, pass line 0.5, "Score trend with change markers" so "a change can
   be shown to have moved a score" (:29-34;
   D:raw/decisions/2026-11-09-cycle-scoring-answers.md:5-9). It scores merged
   cycles, not chats. Inference: the same machinery (rubric files in
   `skills/industrial-engineer/rubrics/`, `industry-engineer`, two models) is
   the natural way to score chats; a chat rubric would be new.
4. **Skill Doctor**, run once by hand over 8 sessions. Both failures traced to
   "operator steps that live in no skill" (cycle-scoring-answers :10-21). A
   precedent for "a recurring situation with no skill becomes a skill".
5. **Improvement loop** and `tehas:improvement` into the private backlog; a
   person decides (D:wiki/components/kaizen.md:172-192).
6. **Kaizen's cycle**: "observe, analyse, propose, try, validate, standardise,
   roll out, measure"; decisions as files in git; autonomy levels 0 to 3;
   rollout as a pull request (D:wiki/components/kaizen.md:72-79,129-138).
   Design only. What is built instead is the backlog, `millwright-triage` and
   `millwright-improve` (D:wiki/interactions/findings-and-backlog.md:118-125).
7. **Yokoten's loop**: candidate, activation by a second sighting, yes / no /
   not sure, weight from what follows, retirement, the approval list (FL:1135-
   1143,1506-1562). Built and tested, fed by nothing in production.
8. **The trial design**: an A/B on even and odd issue numbers with a
   `knowledge` field naming which records were served and applied
   (FL:2071-2079). A model for measuring whether a learning helped.
9. **Kata**: where a proven skill would be standardised; a skill is added
   "only after a person vets it, pinned to a commit, with a prompt-injection
   review recorded" (D:wiki/components/kata.md:64-69). Draft.
10. **Plugins v2**: "skills and tools for Obeya's and industry's chats", owned
    by another session, not before v1 has run on a host
    (D:wiki/interactions/plugins.md:90-102).
11. **"Usage improves parts"** (D:raw/decisions/2026-10-19-usage-improves-parts.md:5-8)
    and the flywheel's "improvements, judged inside, rolled out"
    (D:wiki/overview/flywheel.md:11-16).
12. **Benchmarks and e2e**: no evaluation of chats exists. tehas-benchmark and
    tehas-metaproject measure cycles (D:wiki/components/benchmarks.md:7-13).

Inference, the shape that fits: the chat drafts a candidate; the person in the
chat presses (keep, edit, drop, as the break room proposes); generic
candidates go to Yokoten through `share` or `signal_send` for a whitelisted
factory; project-specific ones stay in the project or in Obeya; changes to the
helper's prompts and skills are pull requests a person merges; a chat rubric
scored by `industry-engineer`, with change markers, shows whether a change
helped.

---

## 6. Gaps and contradictions

1. The wiki's Obeya page is marked Outdated: it says "Nothing is built" while
   v0.6.1 is released (D:wiki/components/obeya.md:15-27). The glossary still
   says "not built" (D:wiki/overview/glossary.md:54).
2. Obeya's memory "never tehas-yokoten" against the owner's "chat based
   decisions" in learning and the chat line example for the analyzer. No
   decision reconciles them.
3. Yokoten rule 4 against learnings as text: Disputed, unchosen.
4. Manual first, then automatic, then outcome-weighted: three directions in
   one day. The wiki reads them as a sequence; the press is now the exception
   list, not a gate (FL:1561-1562). Whether a person must confirm is "not yet
   answered" (2026-11-12-yokoten-retire-and-remanufacture.md:10-11).
5. "A default role with access to everything" against whitelisted
   contributors and a ticket-bound token; the wiki resolves it as read
   everything, write opt-in (FL:991-993), an idea.
6. The system map says "six parts"; Obeya and tehas-om are in neither count
   (D:wiki/overview/system-map.md:7-18; obeya.md:199-201; om.md:18-19).
7. The lean factory output calls O&M "the client's" with field feedback an
   "idea" (D:outputs/2026-11-19-tehas-lean-software-factory.md:122-123,186);
   tehas-om is built two days later.
8. The secretary's sample answer names file paths, which the later
   generic-only rule forbids; the wiki notes it (FL:524-527).
9. Skills for chats have three possible homes: plugins v2, Kata, and Obeya's
   own repository. No decision picks one.
10. The friendliness direction contradicts tehas-obeya AGENTS.md's product
    words. tehas-docs is silent on tone.
11. Dark mode: Obeya light only against the front-end rules (obeya.md:175-179).
12. Yokoten is fed by no industry (`[warehouse]` unset in both), so a loop
    that depends on it has nothing running underneath
    (D:wiki/components/yokoten.md:61).
