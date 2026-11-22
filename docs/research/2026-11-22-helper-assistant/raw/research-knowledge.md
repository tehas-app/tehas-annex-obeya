# What kaizen and yokoten hold, and what a ticket helper could do with it

Read-only research, 2026-11-22. Nothing was written to GitHub or to any host.
Marks: **[SAW]** read or queried directly; **[INFER]** my conclusion; **[NOT SEEN]** could not be read.

Refs: tehas-yokoten @ 47ea4be (main, 2026-11-19), tehas-kaizen @ 1c5a051 (main, 2026-11-03),
tehas-industry @ 033fd78a (origin/main), tehas @ a0aa16a5 (origin/main), tehas-docs @ a2dfb9d (origin/main).
Clones: `/tmp/claude-1000/-mnt-bulk-work-tehas-obeya/dd899e63-7564-4042-8127-ba9ca2279ffe/scratchpad/clones/{tehas-yokoten,tehas-kaizen}`.

## The short answer

| Source | Built | Has data on koala | Reachable by Obeya today |
| --- | --- | --- | --- |
| kaizen | No. A draft spec and a README, no code | None | No |
| yokoten: learnings | Yes (service, 16 tools, pages) | Service runs in a VM; contents not read. No real feed reaches it | No. Industry has no client, settings or keys for it |
| yokoten: numbers (analytics copies) | Yes | Almost certainly empty of real factories: industry never posts | No |
| vipune bridge, mw-mem bridge to yokoten | No. Epic open, spec not merged | Nothing sent | No |
| Factory `analytics.db` | Yes | Yes: 504 runs on tehas-tehas, small elsewhere, six factories empty | Not directly (rule 2). Through industry's factory API only |
| Factory agents' `~/.vipune` | Store exists | **Empty: 0 memories** | No |
| Millwright memory (mw-mem) | Yes | **Yes, large: 10,814 cases, 4,037 lessons, 1,871 asks** | No. One SQLite file in the workshop container; no read API for others |
| Improvement loop findings | Yes | 48 `tehas:improvement` issues in the private backlog | Only as GitHub issues |
| Cycle scores (industrial engineer) | Built | "Nothing has scored yet" | No |

The richest store that exists is the millwright's memory, not kaizen or yokoten. The cleanest contract is yokoten's `context_get`, but nothing real flows into yokoten yet.

---

## 1. kaizen

**What it is [SAW].** `tehas-app/tehas-kaizen`, last pushed 2026-11-03. Eight files: AGENTS.md, CLAUDE.md, README.md, LICENSE, one workflow, one script, and `docs/specs/2026-10-19-kaizen.md` (253 lines). README: "Nothing is built yet." The spec's line 3: "Status: draft, 2026-10-19. Nothing here is built."

**What it was meant to do [SAW, spec sections 1 to 7].** Follow every item from prototype to shipped feature (a "trace"), collect improvements from every part in one place, and give people an interface for quality. It reads what each part publishes; it proposes, a person decides.

**Where it stands now [SAW, tehas-docs `wiki/components/kaizen.md` @ a2dfb9d].**
- Named "Kaizen Board" on 2026-11-20 (`raw/decisions/2026-11-20-english-names.md`). A pinboard where people post tips is an idea, not decided; its split with the Yokoten Library is open.
- "Kaizen is an idea open for discussion", with "a draft design that is a proposal and no code".
- Owner, 2026-11-12: Kaizen reads tehas-yokoten instead of keeping a store of its own. Not built.
- Owner, 2026-11-07: "industry is a requirement for kaizen" (`raw/decisions/2026-11-07-kaizen-requires-industry.md`).
- It is not retired or renamed into tehas-om or tehas-monozukuri. Three of its jobs were built in industry instead, by the millwright: one private intake for findings (tehas-app/tehas-backlog), a daily triage, and a loop that folds lessons into skills (wiki, "Built in industry since the design").
- tehas reserves the word: `console/core/src/parts.rs:21` @ a0aa16a5, `FAMILY = ["industry","kaizen","kata","monozukuri","yokoten"]`; `docs/specs/2026-11-21-part-commands.md:15` (`tehas kaizen ...` would run a `tehas-kaizen` program). No such program exists.

**On the host [SAW].** `find` across koala and the workshop and wizard containers for `*kaizen*`: nothing. No service, no file, no store.

**Where "kaizen data" actually is today.**
- **The factory's improvement loop.** Files `tehas:improvement` issues; state `~/tehas/state/improve.cap` (value `5` on tehas-tehas) and `improve.lock`. Since tehas v0.14.2 they land in the private `tehas-app/tehas-backlog`. [SAW] 48 issues carry the label there (27 open, 21 closed), filed 2026-10-27 to 2026-11-16. Nothing newer than 16 Nov.
- **The millwright's triage of those findings.** mw-mem `triage`: 503 rows (verdicts: factory 220, batch 141, duplicate 48, owner 27, other-team 23, security 16...). Section 3.
- **Cycle scoring** (`tehas-industry docs/specs/2026-11-09-cycle-scoring.md` @ 033fd78a). Scores merged cycles against rubrics; "The chart. Kaizen draws it" (line 52). Line 18: "Nothing has scored yet: the scoring model is offline". [SAW] No engineer service or store found on koala.

**So what for the helper.** Nothing from kaizen itself. An empty store, and an honest answer to the owner: kaizen is a name for work that is partly done elsewhere (millwright, backlog) and partly not done (traces, the quality interface, the board).

---

## 2. yokoten

### 2.1 What it is and what is built [SAW]

`tehas-app/tehas-yokoten` (was tehas-warehouse until 2026-11-16). One Rust crate, `crates/yokoten`, PostgreSQL only. AGENTS.md hard rules: only yokoten opens its stores; yokoten never touches a factory; work never waits on it; **counts and facts, not content**; access is enforced in the store by security-barrier views.

Two slots:

**Learnings (schema `yk`, `migrations/0001_yokoten.sql:43-71`).** `yk.record`: `tenant`, `kind`, `factory` (opaque `f_` id), `repo` (opaque `r_` id), `scope` (ticket, pr, repo, factory, trait, industry), `status` (candidate, active, retired), `origin` (observed, reference, person), `source` (share, propose, seed), `body` jsonb, `seen`, `contradicts`, `yes`/`no`/`unsure`, `weight`, `served`, `successor`. `yk.evidence` (`:89-99`) holds sightings as pointers (cycle, issue, pr), never quoted text. `yk.press` (`:74-87`) is the proof a person pressed.

A learning (`kinds/learning/3.toml`): `learning_kind` one of convention, proven-pattern, bottleneck, ticket-adjustment, decision, failure-pattern, review-feedback, environment, experiment, went-well; **`statement`, the only free text, 1 to 300 characters after the scrub**; optional `concern`, `component` (`role:name`), `anchor` (opaque), `outcome` (helped, no-change, hurt, unknown), `tried` (adopted, parked, dropped; experiments only). Other record kinds: `incident` (class, statement, began, minutes, lost counts, detected_by; `kinds/incident/1.toml`), `stack`, `trend`.

A record is a candidate until a person presses yes or it is sighted twice. Only served records are returned by default.

**Numbers (schema `yn`, `migrations/0004_numbers.sql:86-160`).** Column-for-column copies of the factory's analytics: `yn.run`, `yn.run_step`, `yn.run_role`, `yn.run_gate_run` (`command` not copied), `yn.issue_event`, `yn.sample`, plus `yn.copy` (the receipt). Monthly partitions. Text cells may be cleared on ingest.

### 2.2 The read contract [SAW]

- Two framings of every tool: MCP at `/mcp`, plain `POST /v1/tools/<name>` (`src/tools/mod.rs:1-6`). Sixteen tools.
- `POST /v1/analytics/<project>`: a producer key posts an analytics copy (`src/http.rs:22`).
- `GET /v1/views`, `/v1/views/<name>`: four views, `copies@1`, `daily@1` (day, shipped, runs, failed, minutes, tokens), `lead@1` (issue, merged, ready, lead_seconds, runs), `versions@2` (`src/numbers/types.rs:138-195`). Also the `numbers_query` tool.
- **`context_get`** (`docs/specs/2026-11-15-yokoten-dev-loop.md:358-396`, built: `src/tools/context_get.rs`, `tests/context.rs`). Arguments: `contract: 1`, `scope` (a repository id `r_...`), one of `issue` or `pr` (required), `step`, `kinds`, `limit` 1 to 40, optional `q` up to 200 characters, never stored. Answer: `{"contract":1,"records":[{"id","kind","statement"}]}`. Order: learnings sighted at this issue or PR; guards of the project's active incidents; then the repository's and project's served learnings by weight, `q` matches first. Never a soft note. "The answer never holds a project name, a repository name, a link or a person."
- `learning_query` (`src/tools/learning_query.rs:1-24`): richer filters (component, concern, status, order), returns guards for a named component or concern.
- **Auth and scoping** (`src/access.rs:1-62`). Keys with a role: `reader` (whoami, kinds_list, learning_query, crystal_get, receipt_get, trend_query, numbers_query, context_get), `contributor` (adds share, learning_propose, signal_send, served_note, outcome_send, change_send), `producer` (posts copies, reads nothing), `cycle` (context_get, crystal_get, whoami, for exactly one project, 90 days), `metrics`. Rows are filtered by the key's `factories`. A learning never crosses projects today; the share press that would (horizontal expansion spec, step S5, `docs/specs/2026-11-16-yokoten-horizontal-expansion.md`) is specified only.
- People sign in through a GitHub App on yokoten's own pages (overview, atlas, radar, incidents, findings, queries).

### 2.3 Specified, not built [SAW]

- **The vipune bridge.** Issue tehas-yokoten#16 "Epic: learn from what the agents remember in vipune", OPEN, every task unticked. Its spec `2026-11-17-yokoten-vipune-bridge.md` is on no remote branch ("not yet merged; PR to follow"). The epic counts 3,165 vipune memories on the **owner's workstation** (1,789 guards, 1,116 observations, 248 facts, 10 procedures), not on a factory. It waits on tehas#2362 and #2375 (`tehas memory export`); [SAW] `tehas memory` is "unknown command" on tehas-tehas.
- **The millwright's memory into yokoten.** `tehas-industry docs/specs/2026-11-17-yokoten-knowledge.md` @ 033fd78a, "Status: draft". A daily `industry-millwright mem export --jsonl`, scrubbed twice (rules, then an agent that keeps only `generic`), sent as candidates (lines 127-217). [SAW] `mem export` exists as a verb (`crates/millwright/src/mem/mod.rs:612`); the bridge, the timer and the ledger do not.
- **The chats read yokoten** (same spec, lines 89-125). One client crate `yokoten`, `context_get` contract 1, 5 s timeout, empty on any failure, statements marked as data. [SAW] `git grep -i yokoten origin/main -- crates deploy example` in tehas-industry returns nothing: not one part of this spec is built, not even part 0 (the code still says `[warehouse]`, `crates/industry/src/analytics.rs:4-12`).
- **A gap the spec names itself** (lines 119-125): `context_get` needs an issue or a PR. A ticket being drafted has neither, so the wizard's tool "answers empty for a new ticket" until yokoten serves a read by scope and search words alone. Asked of yokoten, not built.
- "Parts 1 to 3 ... serve little until people press the candidates yokoten holds" (lines 305-307).

### 2.4 On the host [SAW unless marked]

- yokoten runs as a **libvirt VM**, `tehas-yokoten` (`/etc/libvirt/qemu/tehas-yokoten.xml`, disk `/var/lib/libvirt/images/tehas-yokoten.qcow2`, 5.1 GB, 4 CPUs, 8 GiB, autostart), at 192.168.122.99. `GET /v1/health` answers `ok`; `/` answers 401 with basic auth from Caddy. The wiki says a demo runs at `yokoten.tehas.app` (owner, 2026-11-16).
- **[NOT SEEN] Its contents.** I have no key and no login, and I did not try to get in. Row counts and examples of real learnings are not in this report. The repository's seeds are 24 invented learnings, 24 invented outcomes and 5 real incidents (`crates/yokoten/seeds/`); a demo would hold about that. [INFER]
- **Nothing on koala feeds it.** `/var/lib/industry/settings/industry/industry.toml` has sections github, backend, pool, size, models, gateway, workshop, wizard, obeya, developer, patrol: **no `[yokoten]`, no `[warehouse]`**. The only mentions of yokoten in the settings are a patrol repository list and two comments ("onboarded 2026-11-16 so yokoten learns across stacks"). Timers on the host: `industry-disk`, `industry-pull` only; no `industry-archive@`. So no analytics copy is posted, and no chat reads it. The wiki agrees: "Neither industry sets `[warehouse]` ... so nothing is posted."
- [INFER] Whatever real learnings yokoten holds came from owner and lab sessions sharing by hand through MCP, not from the factories or the millwright.

---

## 3. What is actually on koala

Host layout [SAW]: Incus containers buzzword-buster, cypress-realworld-app, five factories outside the tehas-app organisation, staged-runner, tehas-industry, tehas-lab, tehas-polyfill, tehas-tehas (factories), plus obeya, wizard, workshop. libvirt VMs: tehas-yokoten, tehas-tehas, tehas-runner, one other.

### 3.1 The millwright's memory (mw-mem)

**Where.** Container `workshop`, `/home/millwright/.local/share/millwright/memory.db`, 45 MB, written every few minutes. One file for all factories. Schema in `tehas-industry crates/millwright/src/mem/db.rs:19-160`. (Also there: an older 53 KB `~/.config/millwright/memory.db`, four empty `.db` files, a backup from 14 Nov.)

**Row counts.**

| Table | Rows | What a row is |
| --- | --- | --- |
| `cases` | 10,814 | `factory, issue, signal, cause, action, evidence, outcome, pr, note, traits, skills` |
| `lessons` | 4,037 | `scope, factory, topic, rule, why, seen, status, trait` |
| `lesson_cases` | 15,396 | lesson to case links |
| `actions` | 37,950 | `factory, issue, verb, detail` (a log: note 6,639, head 5,062, observe 3,867, check 3,771...) |
| `observations` | 15,737 | `factory, key, value` (disk 2,333, idle-hours 2,168, sweep 1,699, skill-gap 761...) |
| `asks` | 1,871 (1,779 answered) | `factory, issue, question, options, answer`. **The answer is what a person typed** |
| `triage` | 503 | verdict per backlog finding, 36 with an outcome |
| `audits` | 1,750 | lens reviews |
| `holds` | 19 | state, not knowledge |

**Per factory (cases / distinct issues / lessons / asks).** tehas-industry 4,767 / 433 / 1,230 / 572. tehas-tehas 2,780 / 408 / 1,301 / 745. tehas-lab 2,150 / 110 / 806 / 387. tehas-polyfill 784 / 15 / 358 / 77. cypress-realworld-app 290 / 32 / 117 / 70. buzzword-buster 42 / 6 / 32 / 20. None for five factories outside the tehas-app organisation, staged-runner. Dates 2026-11-01 to today.

**Case outcomes.** moot 5,705; parked-again 3,547; shipped 1,232; abandoned 285; pending 39.

**Lessons by status.** adopted 63 (factory 53, global 6, industry 2, trait 2); candidate 3,767; retired 207. Of the candidates, 2,732 were seen twice or more.

**Quality, honestly.**
- `signal` is nearly free text: **7,719 distinct signals in 10,814 cases**. Only 169 signals occur 5 times or more, covering 2,315 cases. The millwright wrote a lesson about this itself (`cruft-case-signal-vocabulary`, seen 103).
- Where the signal is the factory's own stop reason it works: `lens-fix-reposition` 87 cases (47 parked-again, 20 shipped, 18 moot); `verify-baseline-red:develop` 38 (29 parked-again, 4 shipped); `verify-failed:develop` 25 (15 parked-again, 5 shipped, 5 moot); `child-timeout:adversarial` 29; `review-incomplete` 25; `intent-park` 17. `LIKE '%verify-failed%'` finds 74.
- Most `action` text says what the millwright did not do ("left parked, nothing written, one ask put to the owner"). The cause is the valuable field; "what worked" is thin, because the millwright rarely fixes.
- Many lessons are about the millwright's own tooling, not about the product or the ticket.
- Text is full of issue numbers, commit ids, paths, host times and the owner's name. It is internal, per factory, and not scrubbed.

**Examples, trimmed [SAW].**

Cases (signal, cause, action, outcome):
1. tehas-industry, `verify-failed:develop`, shipped. Cause: "the eighth ticket stopped by the one shared test file crates/foreman/tests/ask.rs ..." Action: "Left parked, nothing written, no retry ..."
2. cypress-realworld-app, `verify-failed:develop`, shipped. Cause: "the two failing browser tests are the change's own new ones - both call a test helper the suite has never had ..." Action: "left parked ... one ask put to the owner".
3. tehas-industry, `verify-baseline-red:develop`, parked-again. Cause: "the line's own gate is red on a clean checkout of its base ...: 3 failed of 1317".
4. tehas-tehas, shipped. Cause: "green, clean, but reviews list empty so no review round ever ran". Action: "owner merged it by hand after ask 1846 named it unreviewed".

Adopted lessons (scope, seen, topic, rule):
5. tehas-tehas, 38, `baseline-red-at-an-untouched-case-is-one-owner-task`: "When several cycles stop in one shift on verify-baseline-red naming the same single case that no ticket declares, and the base commit's own checks all say success, it is one environment fault ..."
6. tehas-lab, 208, `idle-slot-one-reason-verify-labels`: "When one reason is repeated for many hours, re-check it from the labels themselves ... the scheduler's reason tells which gate stopped a ticket, not wh..."
7. tehas-lab, 139, `platform-behind-zero-is-not-current`: "behind=0 does not mean the factory runs the newest release ..."
8. tehas-polyfill, 137, `factory-down-no-settings-file`: "a 502 from every path on the factory URL ... is the factory itself down, not a broken read path."
9. industry, 29, `sibling-health-pages-differ-between-passes`: "Before quoting a comparison between sibling factories' health pages, probe them in the same pass ..."
10. tehas-tehas, 19, `poll-budget-warn-under-load`: "'An idle poll is over its budget on cpu' read while cycles are running is the host being busy, not a new fault ..."

**Privacy.** `asks.answer` holds what a person typed (average 199 characters). I read no answer text. Industry's own spec gives it "the strictest scrub" before it may leave (yokoten-knowledge, line 161).

**Access.** No API. Only `industry-millwright mem recall | stats | export` inside the workshop (`crates/millwright/src/mem/mod.rs:611-618`). The millwright chat reads it; Obeya cannot.

### 3.2 A factory's `analytics.db`

**Where.** Each factory container, `/home/boss/tehas/state/analytics.db`, schema 4, 365 days kept. Schema source: tehas `console/analytics/src/db.rs`, docs `host/docs/analytics.md` @ a0aa16a5.

**Tables [SAW on tehas-tehas, 827 KB].**
- `runs` (504 rows, 251 issues, 2026-10-28 to 2026-11-17): `kind` (work, plan), `issue`, `attempt`, `how` (label 401, answer 30, refine 29, retry-tick 20, refresh 18, fixer 6), `started`, `ended`, `seconds`, `queue_wait`, `outcome` (pr, merged, handoff, parked, failed, refused, stopped), `last_step`, `failed_step`, **`cap`**, **`park_reason`**, `review_held`, `failure_kind`, `failure_cause`, `provider_outage`, `pr`, tehas and pi-rukas versions, `image`, tokens (input, output, cache), `turns`, `dispatches`, `cost`, `oom_kills`, gate counts, `tool_calls`, `tool_errors`, `driver`.
- `run_steps` (2,632): `step, round, started, ended, seconds`.
- `run_roles` (1,408): `role, model, provider, dispatches, turns, tokens, cost, ms, tool_calls, tool_errors`.
- `run_gate_runs` (443): `command, tier, step, ok, ms`. All 443 are step `develop`; 183 failed.
- `issue_events` (1,403): ready, started, ended, awaiting, merged (413), closed, stopped (212).
- `samples` (563): queue depth over time.
- Views `v_lead`, `v_daily`, `v_versions`.

**What the numbers say on tehas-tehas [SAW].**
- Work runs: handoff 257 (avg 92 min), failed 49 (146 min), pr 39 (93 min), refused 34, merged 13, parked 10, stopped 6. Plan runs: handoff 75, failed 19.
- `cap` (the stop reason): verify-failed:develop 66, awaiting-human-merge 59, intent-park 28, verify-baseline-red:develop 25, lens-fix-reposition 24, child-timeout:develop 23, review-incomplete 16, round-cap 13, consolidated-verify-conflict 11, child-timeout:adversarial 9, verify-timeout:develop 7.
- `park_reason`: contradicted-by-code 12, underspecified 7, uncovered-deliverables 6, premise-unsound 4, already-implemented 3, too-large 1.
- `failed_step`: develop 69, ci 62, explore 16, lens-review 14.
- Step durations: develop 61.6 min avg (up to 3 rounds), lens-fix 20.4, lens-review 13.6, adversarial 12.1, ci 9.3, explore 5.5, plan 3.0.
- Lead time (ready to merged): 177 issues, mean 26.7 h, 1.81 runs each. Runs per issue: 145 with one, 70 with two or three, 22 with four or more.
- `tehas analytics report` (last 10 days): handoff rate 64.4%, first-pass yield 59.4%, lead median 5h23m, cycle median 58m55s; "Steps passed": develop 35 of 66 (53%).

**Gaps [SAW].**
- **Cost is useless**: 0.0 or NULL on every run and role (one flat-rate model, `qwen3.8-flash-next`, in every role). Tokens are present on 187 of 504 runs.
- **Nothing about the code**: no file, path, crate, label, title, ticket type or area. The only content-like field is `run_gate_runs.command`, and yokoten does not copy it. `~/tehas/state/sizes.jsonl` adds per-issue `files, tests, deliverables, done_when` counts (500 rows), still no names.
- **No runs recorded on tehas-tehas since 2026-11-17** while it shipped 33 issues from 17 to 21 Nov (report's day table: runs 0). [INFER] Work moved off the recorded path (hand work, decision 2026-11-19, or the other tehas-tehas VM). `tehas.db` `cycle_history` also ends 2026-11-16.
- **Other factories are small** (last 10 days): tehas-industry 26 runs (verify 19 of 26 stops; handoff rate 88.5%), cypress-realworld-app 23, tehas-lab 8, buzzword-buster 3, tehas-polyfill 1. **five factories outside the tehas-app organisation, staged-runner: 0 runs, 0 history.** (`sqlite3` is only installed in tehas-tehas, so the others were read through `tehas analytics report` and `tehas history`: 141, 76, 31, 5, 4 history lines.)

**Also in `~/tehas/state/tehas.db` (11.7 MB) [SAW, schema and counts only].** `cycle_history` 750 (status, step, cap, park_reason, failure_kind), `parks` 526 (reason: verify-failed:develop 92, intent-park 46, lens-fix-reposition 33, verify-baseline-red 31, child-timeout:develop 31, review-incomplete 25, round-cap 20...), `plan_history` 139, `cycle_results` 271 (payload JSON, not opened), `questions` 317 (not opened), `journal` 6,849. This is what `tehas history` and the factory API serve.

### 3.3 The agents' `vipune` in a factory

`/home/boss/.vipune/memories.db` exists in tehas-tehas, tehas-industry, tehas-lab and tehas-polyfill, 53,248 bytes each, **never written since the day it was made** (31 Oct to 7 Nov). Schema: `memories(id, project_id, content, embedding, metadata, type, status, superseded_by, retrieval_count, importance, ...)` with FTS. **[SAW] `SELECT count(*) FROM memories` on tehas-tehas: 0.** The other six newer factories have no `~/.vipune` at all. The 3,165 memories the yokoten epic counts are on the owner's workstation, a different machine and a personal store.

### 3.4 Private stores, not opened

- Container `obeya`: not entered.
- `/var/lib/industry/obeya/` on the host: 15 version directories (v0.1.0 to v0.6.3), root-only. Not opened.
- Container `wizard`, `/var/lib/industry-wizard/wizard.db`: 4 KB with a 58 KB WAL. Likely holds people's ticket drafts. Not opened.
- `/var/lib/industry/state/gateway/`: model call records, four 64 MB files and `usage.db` (2.5 MB). Not opened; they may hold prompts.

---

## 4. So what: questions the helper could then answer

Verdict per question: **Yes**, **Partly**, **No**, with what is missing.

### From a factory's analytics (through industry's factory API, never the file)

| A person asks | Supported today? |
| --- | --- |
| "How long does a ticket here usually take, and how many tries?" | **Yes on tehas-tehas** (177 lead times, 504 runs), **partly** on tehas-industry and cypress-realworld-app (tens of runs), **no** on six factories (zero). Say the n with every number. |
| "It stopped with *verify-failed:develop*. How common is that, and where do runs usually stop?" | **Yes.** `cap`, `failed_step`, `last_step` are there and populated. On tehas-tehas: 66 of 332 capped runs; develop passes 53% of the time. |
| "Has this ticket been tried before, and how did each try end?" | **Yes.** `runs` by issue, with step, cap and duration per attempt. This is the strongest single addition: today the helper sees only the last comments. |
| "How long does review take? Is this run slow?" | **Yes.** `run_steps` gives per-step durations and rounds; the helper can say "develop usually takes about an hour here; this one is at two". |
| "Tickets **like this one** usually take N hours" | **No.** Nothing marks what a ticket is like: no label, type, area or title. Only `sizes.jsonl` buckets (files and deliverables counted from the body), which the report already uses: "5+ files: 52 runs, 30 shipped, lead 5h23m". Missing: a similarity key (labels, component, touched paths). |
| "This area of the code has failed its checks N times this month" | **No.** No path, crate or test name is recorded. `run_gate_runs` says a gate failed, not what failed. Missing: failing test or path per gate run (tehas), or touched paths per PR (yokoten's `change_send` feed, built, not running). |
| "What did this ticket cost?" | **No.** Cost is 0 or NULL everywhere. Tokens on about a third of runs. |
| "Which factory is healthiest?" | **Not for Obeya as scoped.** Cross-factory comparison is yokoten's numbers slot, which holds nothing. |

Scoping and privacy: per project by construction (one file per factory). Counts only, no personal data. Reaching it needs an industry route; Obeya may not read the file (AGENTS.md rule 2).

### From the millwright's memory

| A person asks | Supported today? |
| --- | --- |
| "What does the millwright know about **this ticket**?" | **Yes, and it is the best fit.** `cases` and `asks` are keyed by `(factory, issue)`: 1,005 issues have cases, 532 have asks. Cause, action and outcome per pass. Missing: a read route. |
| "This stop usually means X" | **Partly.** For the six or so stop kinds where the signal is the factory's `cap` (25 to 87 cases each) the causes are specific and good. For the rest the signal is a one-off phrase; a text search over `cause` would be needed. |
| "... and what worked before was Y" | **Weakly.** Outcomes exist (shipped 1,232, parked-again 3,547), but the recorded action is mostly "left parked, asked the owner". It tells what happened next, rarely a fix. |
| "Is this a known fault of the line, not of my ticket?" | **Yes, often.** Adopted lessons such as `baseline-red-at-an-untouched-case-is-one-owner-task` say exactly this. 63 adopted, 2,732 candidates seen twice or more. |
| "We tried this in #N and dropped it because..." | **Partly.** `triage` has 36 outcomes (dropped, merged); `cases` has 285 abandoned and 5,705 moot with a cause. The reason is in free text. |
| "What did the owner decide when this came up before?" | **In the data, but private.** `asks.answer` is a person's typed text. It must not be quoted to another person without a rule for it. |

Scoping: every row carries `factory`; global, industry and trait lessons carry none (192). Privacy: internal names, numbers and one person's answers throughout; nothing scrubbed. It may be shown to the factory's own people; it must never reach the host bridge. Missing: a read API in industry (for example a recall by factory and issue, and lessons by factory and stop reason), and a rule on answers.

### From yokoten

| A person asks | Supported today? |
| --- | --- |
| "What has the team learned that bears on this ticket?" | **Contract yes, data no.** `context_get` fits a ticket helper exactly (scope, issue, `q`, generic 300-character statements, per-project keys, safe to show). But no factory or millwright data flows in, the bridges are unbuilt, industry has no client or keys, and I could not see what the store holds. |
| "Is there a guard against a known incident here?" | Same. Built (`learning_query` guards, incidents), unfed. |
| "What did other projects learn about this stack?" | **No.** A learning never crosses projects; the share press is specified only. |
| While **drafting** a ticket (the wizard) | **No.** `context_get` needs an issue or PR; the read by search words alone is an open ask of yokoten. |
| Numbers across factories | **No.** Nothing is posted. |

### From vipune in a factory, kaizen, cycle scores

**No.** Empty, unbuilt, and not yet scored, in that order.

---

## 5. What would have to exist [INFER]

In order of value for effort:

1. **An industry read for one ticket's history**: attempts, steps, durations, stop reasons, from the factory API's history. Data exists, is clean, per project, no privacy cost.
2. **An industry read of the millwright's cases and lessons for one ticket and one stop reason.** Largest store, already per factory and per issue. Needs a rule for `asks.answer` and a trim of the text. Proposed in tehas-industry, not built in Obeya.
3. **Base rates per factory** (lead time, first-pass yield, stop-reason shares, step durations) from `tehas analytics report`'s numbers, always with n, silent when n is small.
4. **yokoten through industry's planned `yokoten` client**, once the mw-mem bridge runs and a person has pressed candidates. Obeya then gets it for free, with the fail-quiet behaviour the spec already sets (5 s, empty on failure, statements as data).
5. **A similarity key and a code area** on runs. Without them, "tickets like this" and "this area fails" stay out of reach.

One rule to keep in view: Obeya's own decisions say a person's chat memory is "never yokoten" (`docs/decisions.md:50-52`, `docs/architecture.md:219-220` @ origin/main). Reading team knowledge from yokoten into a chat does not break that; sending anything from a chat to yokoten would.
