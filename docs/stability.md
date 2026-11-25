# Stability statement for 1.0 (part one)

Date: 2026-11-25. Lane OB-24a of the beta plan. Read at main dbdb3d3.
Each item below says whether it holds for 1.0 as it stands, or what
changes and in which lane. What each frozen term is stays written once,
in `docs/architecture.md` "Contract" (line 1430), and this page does
not restate it. Part two (OB-24b) adds the tenth term, the library paths
tehas-e2e reads, and the beta's statement in the readiness report.

Line numbers are at this page's pull request. Lines in other
repositories name their commit. The sources outside this repository:

- industry: tehas-industry's `refactor/coding-standard-v2` at f35cbf07,
  `api/surface-2.0.txt` (last changed at 132cfca7; the surface landed
  with industry #1740, dcf95fb2) and `docs/contract.md`.
- SPEC: the plugin specification 2.0.0, revision 4, 2026-11-24 (sha256
  d1dc4f6187e1...). It names Obeya nowhere (0 matches).
- The 1.8 to 1.10 survival note beside SPEC,
  `2026-11-24-plugins-1.8-1.10-survival.md`.
- The beta plan, `beta-final-tehas-obeya.md`: OB-24a at lines 572-586,
  its addition at 1071-1075, the owner's answers in section 6a.

## 1. Nine of the ten frozen terms

| Term | Statement |
| --- | --- |
| Industry's `/obeya/*` routes, as Obeya calls them | Stable. Every route Obeya calls (`crates/adapters/src/industry/http.rs:170-489`) is a public line of industry's surface (item 4). The three sentences Obeya matches (`crates/adapters/src/industry/read.rs:17-22`) are industry's `obeya-sentence` lines 1149-1151, word for word. One change is decided and additive: a ticket row's `unread`, OB-66 (item 6). |
| The gateway's wire | Stable. The address and key (`crates/adapters/src/gateway.rs:65`, `:92`) are industry's `gateway-route ANY /<pool>/v1/<path>` and `gateway-header authorization` (surface lines 724, 726). Obeya reads 429 and 503 as busy (`gateway.rs:106`). The surface's `gateway-status` lines (728-733) list 503 but not 429, though industry's gateway answers 429 when it has no free slot (`crates/obeya/tests/gateway-answers/gateway.429.json`, recorded at industry f96d45dd). Nothing changes in Obeya. Asked of industry: list 429 or say it is internal. |
| `config.json` | Stable, with the owner's answer on OB-20: unknown keys stay refused (decided by the owner, 2026-11-25; plan 6a A3, line 734). Each table denies unknown keys (`crates/obeya/src/config.rs:16`, `:27`, `:47`, `:77`, `:86`). One change is decided and additive: OB-45, an industry `-alpha.N` in `industry_version` (the owner accepted it; plan 6a A7, line 738). It has not landed: `is_version` takes `beta` and `rc` only (`config.rs:170-188`), a test still refuses `1.0.0-alpha.1` (`crates/obeya/tests/it/config.rs:160`), and no pull request names OB-45. |
| The `tehas-obeya serve` command line and exit codes | Stable, with one additive change that has landed. The command line is unchanged (`crates/obeya/src/main.rs:46`), and 1, 64 and 78 stand (`main.rs:210`, `:217`, `:267`, `:410`). OB-21: the owner said yes to exit 0 on a graceful SIGTERM stop (plan line 985). PR #243 adds it, merged at dbdb3d3: `served` returns `ExitCode::SUCCESS` after the stop (`main.rs:244-253`), held by `a_serve_runs_until_it_is_stopped_and_a_stop_by_sigterm_is_0` (`crates/obeya/tests/it/serve.rs:419`). The Contract's exit-codes row says so (`docs/architecture.md:1565`). It is additive: 0 was in the Contract and is now reached. |
| The bridge fragment | Stable. The route and handler are `crates/obeya/src/web.rs:767` and `:826-858`; the limits, 200 notes of 60 characters, `crates/core/src/bridge.rs:12-13`; `Fragment` and `fragment` at `:61` and `:88`. Industry lists `fragment.json` as public (industry `docs/contract.md:287`). |
| The stores' schema, with the stored JSON | Stable. The shared file is at version 1 and a person's at 3 (`crates/store/src/lib.rs:60-61`, the steps at `:66-88`). A newer file is refused (`:257-266`) with 78 (`crates/obeya/src/main.rs:210`). No beta lane changes the schema or the stored JSON: the rules forbid it. |
| `GET /health` | Stable. `crates/obeya/src/web.rs:746`: 200, `text/plain; charset=utf-8`, `ok`. |
| Industry's sign-in hand-off | Stable on Obeya's side: `signIn` at `crates/obeya/assets/obeya-signin.js:61-81` opens `<landing>/auth/frame` with `origin` and `challenge` (`:65`). On industry's side the route is not promised: `/auth/frame` is no line of `api/surface-2.0.txt`, and industry's contract makes every page internal (industry `docs/contract.md:135`). Nothing changes in Obeya. Asked of industry: list the hand-off in its surface, or say how 2.x keeps it. |
| The page addresses | Stable. `crates/obeya/src/web.rs:747-765`: `/f/<f>` (a 308), `/f/<f>/`, `/f/<f>/c/<cid>`, `/f/<f>/t/<n>`. |

## 2. D31 to D34, against SPEC revision 4

The readiness draft says the plugin-facing parts D31 to D34 "stay open
to change after the alpha" (`readiness-draft.md:380-381`). SPEC
revision 4 asks for no change to any of them: it says "No design change
from revision 3" (SPEC line 32) and names neither Obeya nor chat blocks.

| Decision | Statement |
| --- | --- |
| D31, a chat line (`docs/decisions.md:1584`) | Stable. SPEC defines no chat parts (0 matches for `blocks`). The rule that 1.x draws a line by its text and keeps `blocks` stands. |
| D32, a plugin's phase (`docs/decisions.md:1603`) | Stable. 1.8's phases are kept whole (survival note line 27). The label `tehas:p-<name>` is read at `crates/core/src/decide/state.rs:174` and `crates/obeya/assets/obeya-text.js:66`. |
| D33, industry 2.0's answers only (`docs/decisions.md:1628`) | Stable. It is about industry's answers, not plugins, and SPEC does not touch it. |
| D34, an answer by a plugin (`docs/decisions.md:1651`) | Stable. 1.8's answers and "the answer's `plugin` tied to `how`" are kept, the latter with no edit (survival note lines 28-29). Obeya reads a logbook entry for `who`, `kind` and `text` only (`crates/core/src/answers.rs:604-609`). |

The brief's list also names the `tehas:event` names through the kit's
`events.js`: that is D30 (`docs/decisions.md:1564`), covered in item 3.

## 3. The kit's event names, and N6

Stable.

- The names. N1 is settled in 2.0. Obeya pins the kit at tehas
  422328ba (`vendor/tehas/MANIFEST:6`). Its nine names
  (`vendor/tehas/host/fun/kit/events.js:23-33`) equal
  `FACTORY_EVENTS` (`crates/core/src/answers.rs:719-729`), and
  `the_factory_events_are_the_kits_names`
  (`crates/obeya/tests/it/industry_samples.rs:447`) holds them equal, so
  a renamed name fails at the next kit pull (OB-22).
- A name 2.x adds is passed over until Obeya lists it: `hint_of` reads
  any other kind as `Hint::Other`
  (`crates/adapters/src/industry/read.rs:302-305`). Adding it is
  additive.
- The reserved subjects (tehas#3294, open). tehas raises no
  `plugin-<name>` or `annex-<name>` event in 2.x. Obeya treats neither
  prefix as a name it knows: `hint_of` takes a factory event only when
  its name is in `FACTORY_EVENTS`, and the kit's `raise` throws on a name
  outside `names` (`events.js:51`, `:65-67`). The test
  `the_reserved_plugin_and_annex_subjects_are_passed_over`
  (`crates/obeya/tests/it/industry_samples.rs:515`) holds that
  `plugin-x` and `annex-x` read as `Hint::Other`, even with an envelope
  that reads.
- The ports `events` module and the posted status, left open for plugin
  tuning, do not reach Obeya. No crate of Obeya's depends on a tehas
  crate (every `Cargo.toml`), and the page only raises envelopes
  (`crates/obeya/assets/obeya-data.render.js:89-100`).
- N6, what `change.offered` means when a phase holds a draft: settled
  by tehas #3166 (merged 2026-11-24). It means "a cycle left a change,
  draft or not"; a gate-held draft still ends offered; a "ready for
  review" moment in 2.x is a new name, never a later `change.offered`.
  Obeya passes the envelope on as it came and listens to no `tehas:`
  event itself, so no meaning of it is read in Obeya.

## 4. Industry's `api/surface-2.0.txt` against Obeya's routes

Stable. Each row of the routes table (`docs/architecture.md:1474`) is a
`route` line of the surface:

| Obeya calls | Surface line |
| --- | --- |
| POST `/obeya/take`, `/obeya/signout` | 1189, 1188 |
| GET `/obeya/who` (with or without `?factory=`) | 1171 |
| GET `/obeya/f/<f>/events`, `/tickets`, `/releases` | 1160, 1169, 1162 |
| POST `/releases/plan`, `/apply`, `/move`, `/prepare`, `/release` | 1179, 1177, 1178, 1180, 1181 |
| GET `/ticket/<n>`, `/ticket/<n>/session`, `/ticket/<n>/debug` | 1165, 1168, 1166 |
| POST `/ticket/<n>/act`, `/text`, `/change`, `/comment` | 1183, 1186, 1184, 1185 |
| POST `/file` | 1175 |
| GET and POST `/report`; GET `/skills` | 1163, 1182; 1164 |

The headers Obeya sends, `x-industry-obeya` and `x-industry-session`,
are surface lines 734-735. The surface also lists routes Obeya does not
call: `/activity`, `/queue` (GET and POST), `/ticket/<n>/entry/<id>`,
`/ticket/<n>/withdraw` and `/obeya/serves` (lines 1159, 1161, 1176,
1167, 1187, 1170). They are not Obeya's to freeze. The gaps on the
gateway's 429 and the sign-in hand-off are in item 1.

## 5. SPEC part 4's grants against Obeya's plugin-answer rules

Stable. Part 4 makes `phase:<id>`, with a policy of `pass` or `hold`,
and `answer:<kind>` grants the admin gives by hand, never with the
turn-on click (SPEC lines 552-557, decision 39 at line 89). They say
who may hold or answer on a person's path. They change nothing Obeya
reads:

- An answer that a grant allows still reaches Obeya as D34's answer
  record (survival note lines 28-29), read and drawn by its text and
  never the person's press (`crates/core/src/decide/blueprint.rs:106`;
  `crates/obeya/tests/it/plugin_answer.rs:58`, `:87`, `:139`).
- A held phase keeps the ticket in it. SPEC holds a phase with no answer
  (lines 292-301), and Obeya shows a ticket in a phase as frozen (D32).
  A person's lift is `tehas phase lift` at the factory (SPEC line 301),
  not a press of Obeya's.

## 6. The facts OB-66 needs

The owner accepted option (a): Obeya 1.0 reads `unread` on a ticket row
and shows the ticket unreadable (plan 6a A11, line 742). Decided by the
owner, 2026-11-25. OB-66 builds it.

- Today a row whose read failed is left out of industry's lists (industry
  #1736, f96d45dd9; industry `docs/contract.md:1575`), and 2.1 keeps it
  with `"unread": true` and its last known fields
  (`docs/architecture.md:1092`).
- Obeya's `Row` (`crates/core/src/answers.rs:97-129`) has no `unread`,
  and an answer's unknown keys are left out (`answers.rs:4-5`). So,
  until OB-66 lands, such a row reads and its last known fields show as
  current. That is the fail-open case OB-66 ends.
- Industry's `tickets.unread.json` is a list that did not read whole
  (`generatedAt` null, no rows; industry `docs/contract.md:323`). It is
  not a row's flag, so OB-66 needs a new sample from industry.
- Labels: the gap has ended. Since industry #1746 (95f5c685) a row lists
  every label, and tehas #3231 (merged 2026-11-25) gives a label's raw
  name for display. Obeya reads `labels` as any strings
  (`answers.rs:118`). No reservation is needed for labels.
- One more, for OB-66 to ask: industry 2.0's ticket view carries
  `changes_unread` when a ticket's pull requests could not be read whole
  (industry #1715, industry `docs/contract.md:1544`; in every ticket
  sample, `ticket.json:92`). Obeya's `View` does not read it
  (`answers.rs:475-495`) and its pull requests come from the row's
  `pulls` (`answers.rs:120`). Not verified: whether a row's `pulls` is
  then empty with no flag.
