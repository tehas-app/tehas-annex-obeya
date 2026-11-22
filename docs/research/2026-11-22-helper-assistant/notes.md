# Notes: what the helper needs to become a good assistant

Date: 2026-11-22. Research only. Nothing here is built, and nothing here
is decided except where it quotes the owner. The specifications that
follow from it are `docs/specs/2026-11-22-helper-assistant.md` and
`docs/specs/2026-11-22-helper-learning-loop.md`.

## What was asked

The owner, in one session on 2026-11-22, in the order given:

- "the chat and buttons are still not optimal, sometimes the buttons
  offered are confusing and not ideal - it should be a friendly chat that
  is helpful - i think we need to add some skills to make sure it can be
  more helpful and offer the answer buttons to common issues"
- "review the current toolkit obeya has and mine the ticket history to
  find patterns where it would be genuinely useful to users"
- "don't jump into implementation, just do research and documentation"
- "the tehas-tehas and other factories on koala might have useful logs"
- "your task is to form a friendly and incredibly helpful and competent
  personal assistant to work on a software consultant - you can also look
  at what data we have in kaizen, yokoten that we could help elevate the
  experience"
- "make notes and a specification and an RSI loop which will record
  learnings from the chat (likely to yokoten, maybe somewhere else)"
- "study the tehas-docs to understand all of the components and data
  collection we have in place - also look into the new tehas-om O&M
  iniative"
- "we have already decided to decommission the github checkbox interface",
  then: "interface as in clicking the checkbox changes the status - it can
  record open questions but that checkbox has been very unreliable and
  confusing to users"
- "create a ticket to enforce the removal of the github questions
  checkbox - replace just with worded questions if there is a reason for
  a pause" (filed as tehas-app/tehas#2782)
- "one idea - could we help the users to use the platform by taking a
  course - using this skill", naming the Socratic tutor skill of
  `janestreet/agent_skills`
- "we could combine a corpus of the functionality of the tool and help a
  user understand what obeya does and how different parts fit together"

## What was read

| Source | Size | Read how |
| --- | --- | --- |
| Tickets with comments, 14 repositories | 2,716 issues, 4,653 comments | downloaded once; three readers, scripts and samples |
| Cycle history of the factories on koala (`tehas history --json`) | 1,146 ended runs, 2026-10-17 to 2026-11-21, six factories with runs, five with none | tallied here |
| Obeya's code on `main` at 9a97ae6, industry's and tehas's chat, skill and plugin code | | one reader, with paths and lines |
| tehas-docs wiki and raw decisions, tehas-om at v0.3.0 and its three plugins | | one reader |
| yokoten, kaizen, the millwright's memory, a factory's analytics, the agents' memory, on koala | | one reader, read-only |
| Outside research on answer buttons, clarifying questions, skills, tone and consultative assistants | 22 rules with sources | one reader, web |

The readers' own reports are in `raw/` beside this file. They are a
reader's work, with their own counts and citations, and they were not
checked line by line. What these notes state as checked was checked in
this session: the cycle history tally, the tick box code, Obeya's prompts
and tools, the tone and memory decisions, and the log on koala.

Limits that shape every number:

- **One voice.** Nearly every human comment in the tehas-app repositories
  comes from the owner's two accounts, often written through agent
  sessions. There is no non-technical voice in the data, no status
  question and no written complaint from a newcomer. The patterns below
  are what the work needed, not what a new user said.
- **pi-rukas is a different animal.** It drives tickets to pull requests
  itself and posts its own stop reports. Its outside people are
  developers. 60% of its ticket bodies are written by an agent, with a
  median of 26,000 characters.
- **Label events and edits are not in the data,** so presses are inferred
  from the factory's "authorized by" comments, and waits are approximate.
- **The product changed while the data was written.** The history spans
  six weeks of a factory that was being rebuilt as it ran. A count over
  the whole period mixes faults since mended with faults still there.
  Finding 11 splits the cycle history, the ticket comments and the
  millwright's memory by period. The counts in findings 1 to 4 and 10
  are for the whole period unless they say otherwise.
- **No one's chats were read.** Obeya's store on koala, the wizard's
  store and the gateway's records were not opened (rule 3). Obeya's own
  service log holds starts and stops only: 124 lines, nothing about what
  the helper offered or what was pressed. So there is no measurement of
  the buttons today. The first thing the learning loop adds is that
  measurement, as counts.

## Findings

### 1. Most of what a person meets is a stop

From the cycle history (checked here): 915 work runs on 502 tickets. The
first run of a ticket ended in a hand-over to a person 352 times, in an
abort 60 times, and in a merge 33 times. How the runs ended, largest
first:

| How it ended | Runs | Ran again | Stopped the same way again | Median hours to the next start |
| --- | --- | --- | --- | --- |
| The change failed its own checks (`verify-failed:develop`) | 149 | 92 | 23 | 0.8 |
| No cause recorded (`unknown`) | 76 | 57 | 9 | 6.8 |
| Waiting for a person to merge (`awaiting-human-merge`) | 70 | 2 | 0 | 7.5 |
| The checks were red before the change (`verify-baseline-red:develop`) | 51 | 34 | 10 | 7.5 |
| Review asked for a rework it could not place (`lens-fix-reposition`) | 50 | 13 | 0 | 1.1 |
| Review did not finish (`review-incomplete`) | 40 | 6 | 0 | 7.3 |
| Out of time while building (`child-timeout:develop`) | 37 | 20 | 1 | 0.3 |
| The ticket contradicts the code (`intent-park:contradicted-by-code`) | 29 | 17 | 3 | 0.4 |
| Review rounds used up (`round-cap`) | 25 | 5 | 0 | 0.4 |
| The plan and the ticket disagree (`plan-spec-mismatch`, both kinds) | 34 | 32 | 7 | 15.3 and 0.1 |
| The ticket is too vague (`intent-park:underspecified`) | 20 | 17 | 0 | 5.1 |

Planning turns: 231 on 127 sessions, 62 of them failed, a median of two
turns a session.

The tehas reader's count from the comments agrees: 85% of cycles (719 of
845) ended in a stop, and the factory asked the same question 740 times
on 370 tickets, "Retry / Retry with the issue text only / Leave it
parked", whatever the cause. A plain second try reached a pull request
about one time in five (87 of 388). In 57 of 740 stops the person wrote
anything first. The wait after a stop had a median of 3.2 hours and a
ninetieth percentile of 39 hours.

What a person needed at a stop was to know which kind it was. The reader
sorted them into eight, each with a different right move:

| Kind of stop | Events | The right move, from what happened next |
| --- | --- | --- |
| The change failed its checks | 192 | Try again once; after two of the same, a person looks |
| No cause given | 181 | Usually the line's fault. Longest waits (7.8 h). The reader said try again; the millwright's memory says not while the fault stands (finding 10) |
| A pull request is open, the review did not finish | 100 | Open it and read it. 75 of 100 closed as shipped next. Trying again throws the work away |
| Out of time | 96 | Make it smaller. A second try ended well 1 time in 19 |
| The factory disagrees with the ticket | 65 | By reason: already done, vague, too big, wrong. A new go-ahead with the text unchanged is refused (14 times) |
| The base was already broken | 41 | Not this ticket's fault. Wait, or hold for the ticket that fixes it |
| The factory's own planner drifted | 34 | Try again |
| Finished, waiting for a merge | 79 | Nothing is wrong. Open the pull request |

The industry reader adds: 64 of 141 stops there name the environment or
the driver, not the ticket; after a stop people approved again 150 times
and ticked Retry 15 times; "Leave it parked" was offered 153 times and
never ticked.

In pi-rukas a stop report runs 3,000 to 15,000 characters, though each
newer one carries a cause class and a one-line remedy. One ticket
collected 100 identical reports and another 32, minutes apart, with no
one stepping in.

### 2. The planner's questions come second

- 67 of 80 blueprint drafts in tehas, and 39 of 42 in industry, had open
  points, usually one or two. Each point in industry ran about 2,300
  characters of file names and line numbers.
- Of 28 written answers in tehas, 14 were "adopt the proposals as
  written". The median wait for an answer was 6.5 hours in tehas and 13.7
  in industry.
- In 102 of about 145 planner questions the only box was "End this
  planning session".
- 37 planning turns in tehas did not finish; 27 gave no reason, 9 lacked
  a checkable outcome in the ticket. 14 got no visible answer.
- The planner called a duplicate 20 times on 14 tickets, mostly a false
  alarm; in 3 of 7 answered cases the match was the ticket itself.

### 3. Smaller patterns with evidence

- **Waits for another ticket:** 113 hold markers on 93 tickets in tehas,
  47 for "changes the same files".
- **"I approved and nothing happened":** 62 refusals in six kinds (an
  open pull request already closes it 18, text unchanged since the last
  stop 14, a stale running mark 8, an account that may not approve 7).
- **Closing is often the answer:** 26% of tehas tickets closed unshipped;
  about 60 stops were best answered by closing. Of 117 unshipped closes in
  pi-rukas since October, 52 gave no reason.
- **Size:** tickets over 4,000 characters stopped 2.8 times on average
  against 1.2 for those of 800 to 2,000.
- **The millwright's findings:** 269 tickets in industry, 194 open. The
  owner's verdicts are a fixed set: lowered 66, required for the release
  51, fixed 20, stale 12, duplicate 10, not a bug 7.
- **Frozen, in pi-rukas:** 122 tickets, 103 still open, 73 with no
  comment. The condition for lifting it is written only inside one epic.
- **Hand-written problem reports** (95 in pi-rukas): 15% give steps, 27%
  a version, 34% the expected result.
- **Epics:** in pi-rukas 19 of 35 list parts as placeholders never filled
  in, and boxes are almost never ticked, so an epic's state has to be
  worked out from its parts.
- **Stale labels:** `needs-human-attention` was stale on 7 of 9 pi-rukas
  tickets. A press must come from the ticket's state as read now, never
  from a label alone.
- **Words:** "handoff" means both success and failure; "hold" has four
  meanings; the owner filed 52 tickets about wording.

Not found anywhere: status questions, requests to prioritise, people
asking what a word means. The absence says who wrote the data, not that
the needs are absent.

### 4. Tickets about the chat and its buttons

These are the direct evidence for the owner's complaint.

- **tehas-obeya #33.** "End this planning session" was pressed four
  times, and each press started a new planner turn. Its seven points: no
  pending state, no way to send a typed answer, the chat not knowing the
  draft sits in the comments, "Add to the ticket" offered mid-session,
  blaming "the factory's maintainer", mixed words (plan and blueprint,
  paused and frozen), stale state.
- **tehas-industry #398:** "Decisions should be buttons ... Language
  should be simple".
- **tehas-industry #765:** the wizard's "Go to issue #N instead" sent
  text instead of opening the issue.
- **tehas-industry #1334:** presses that matched no ask "settled
  nothing".
- **tehas-industry #1270, #1282, #1262, #1287:** asks with no buttons, or
  buttons for work already closed.
- **tehas-industry #1275, #1318:** presses that half failed.
- **tehas #1829, #1916, #2207:** ticked boxes that did not do what the
  person meant.
- **buzzword-buster #2:** a ticket shaped by the wizard ("looks right to
  the person checking it") drew three planner questions its author could
  not answer.

### 5. The toolkit today, and where it confuses

Checked in this session: the helper has three prompt files
(`system-voice.md`, `system-ticket.md`, `system-wizard.md`) and fourteen
tools (`tools.rs`): four that read (`read_ticket`, `list_tickets`,
`search_memory`, `read_chat`), `read_progress`, `keep_for_later`, five
that propose a press (`propose_press`, `propose_move`, `propose_text`,
`propose_change`, `propose_plan`), `draft_ticket`, `offer_choices` and
`point_to_chat`. A turn has three tool rounds, three proposals, and 2,000
characters.

From the code map (the reader's findings, with paths in
`raw/research-toolkit.md`):

1. **No guidance per situation.** The ticket prompt covers a blueprint
   session and frozen work. It has nothing for stopped, held, waiting on
   another ticket, ready for a go-ahead, in review, or done. The most
   common situation in the data has no instruction.
2. **The helper cannot see why a run stopped.** It gets the last five
   comments. The stop's cause, the failed check, the review's findings
   and the cost are on no route Obeya calls.
3. **Two vocabularies.** The model is given industry's press names
   ("Start", "To the top", "Retry", "Blueprint", "Release") beside
   Obeya's ("Approve", "Move to the front", "Try again", "Ask for a
   blueprint", "Lift the hold").
4. **Proposals repeat the Actions row.** The opening turn is told to
   "offer what fits", and the prompt never mentions the row under the
   box, so the same press shows twice in two places.
5. **A reply and an act look alike.** When choices and proposals come in
   one turn they are drawn the same. "Not now" posts its label as the
   person's message and runs another turn.
6. **Old buttons stay live.** A proposal's allowed state is fixed when it
   is made. Earlier unpressed proposals stay pressable in the scrollback.
7. **No way out.** `offer_choices` has no "something else". The ticket
   prompt never mentions `offer_choices` or `point_to_chat` at all.
8. **Free text on labels:** "Hold, saying: ..." up to 300 characters,
   "Reply to the planner: ..." up to 4,000, and the planner's own choice
   text.
9. **"Refine"** is always drawn enabled as a proposal and never appears
   in the row.
10. **Start cards.** "What needs me?" and "How is 0.x going?" are sent as
    plain text to the wizard's model, where the prototype has fixed
    answers.
11. **Skills are for plugins only.** Every skill granted to a factory
    goes into every turn of every chat, up to 8,192 bytes; nothing picks
    by situation, and the skill's `about` line is not shown to the model.
    The four skills that exist (the "specs" plugin) all shape tickets.
    Obeya has no skills of its own.

### 6. The tick box is still wired

The owner's decision is that ticking a box no longer changes anything. No
document or ticket recorded it before 2026-11-22. Checked on `main` and
on `refactor/coding-standard-v2` of each repository, with the same counts
on both:

- tehas writes the boxes (`console/core/src/question.rs:210`, `:225`,
  `:287`) and reads a tick as an approval or an answer
  (`console/dispatch/src/decide.rs:742`, `:2721`, `:2771`;
  `console/dispatch/src/questions.rs`).
- tehas-industry ticks the box for the person
  (`crates/queue/src/question.rs:84`).
- Obeya's helper is told "the planner's question offers boxes: an answer
  ticks one" (`crates/obeya/src/system-ticket.md`), and every answer
  press ends as a tick.

Filed as tehas-app/tehas#2782. Obeya's answer buttons depend on the
replacement: an answer the factory takes through its API.

### 7. What data exists that the helper does not use

| Store | What it holds | State on koala | Can the helper read it |
| --- | --- | --- | --- |
| A factory's analytics (`state/analytics.db`) | runs, steps, durations, stop cause, park reason, failed step, lead times; 365 days | tehas-tehas 504 runs on 251 tickets; two factories thin; six empty. Cost is 0 or empty. No code area or similarity key | no route; the factory's MCP server has `factory_outcomes` |
| Cycle history (`tehas history`) | how every cycle and planning turn ended | 1,146 runs | no route |
| The millwright's memory | 10,814 cases (signal, cause, action, outcome) on 1,005 tickets; 4,037 lessons, 63 adopted; 1,871 asks, each with a note of how it ended (finding 13) | 45 MB, six factories | no; host only, text unscrubbed |
| yokoten | generic learnings of at most 300 characters in ten kinds, candidates until a person presses; number copies of analytics; read by `context_get` scoped to a repository and a ticket | runs, but nothing posts to it; industry has no client | the contract fits; data and client are missing |
| Agents' memory in the factories (`vipune`) | | empty | no |
| Cycle scoring | rubric, scorer, checker, trend | built, "nothing has scored yet" | no |
| kaizen | | a README and a draft; nothing built | no |
| tehas-om | field failures from monitoring tools, read against the source, filed as tickets labelled `om` | released 2026-11-21, deployed nowhere; no API or store | only as tickets |
| The factory's MCP server | sixteen read-only tools, 30 days of masked sessions, outcomes for a year | built | not wired to Obeya |
| A person's own chats (Obeya) | lines, drafts, pins | per person | yes, the person's own only |

What this supports, honestly:

- **Today, with a route:** earlier attempts on this ticket and how each
  ended; where runs on this factory usually stop; how long a step usually
  takes; whether a stop is a known fault of the line.
- **Partly:** "this stop usually means X", for about six kinds of stop
  with 25 to 87 comparable cases each.
- **Weakly:** "what worked before". The millwright's recorded actions
  mostly say it left the ticket parked and asked the owner.
- **Not at all:** "tickets like this one", "this part of the code fails
  often", cost, and "this change broke in production". No similarity key
  or code area is recorded, and joining a field failure to the change
  that caused it would be new work.

### 8. Owner decisions that bear on this

From tehas-docs `raw/decisions/` (paths in `raw/research-docs-om.md`):

- **For learning from chats:** factory learning "should include things
  like the codebase conventions, typical ticket adjustments, chat based
  decisions and more"; queries "scoped to a repo / ticket / pr - so that
  we could, for example make sure our own ticket chat would use this data
  storage"; a session can send "decisions and learnings" at its end.
- **Constraining it:** "make sure during ingestion/extraction you never
  mention any specific names accounts etc"; "all information must be
  generic"; records are observations, "not set as a fact"; contributors
  are whitelisted per factory, "default is read only"; a policy said in
  chat becomes a decision only on its own press.
- **The secretary** is a read-only lookup into the knowledge store that
  "would return the records and recommendation". The ticket chat is its
  first listed consumer. It is not the personal assistant; it is one of
  the things the assistant would read.
- **Obeya from a chat bot** in Teams or Slack is noted as a way in.

Two conflicts, both answered by the owner on 2026-11-22 after these
notes were first written (the answers are quoted in the specifications):
friendly means a good customer service agent, calm, not joking, set on
solving the matter and highly competent; a pressed, generic statement is
outside rule 3; and yokoten may hold text. As they stood:

1. **Tone.** This repository says "polite and professional, short and
   plain. No exclamation marks, no 'glad to help', no apologies or
   praise" (`docs/decisions.md`, "Tone"), the spec says "no character, no
   small talk, no moods", and the handover lists "no friendliness for its
   own sake". The owner now asks for friendly. See the outside research
   below: the two can be one thing.
2. **Memory and yokoten.** `docs/decisions.md` says a person's memory is
   "never the team's store, never yokoten". Reading learnings from
   yokoten agrees with that. Writing a learning from a chat does not,
   unless what is written is not the chat: a generic statement the person
   pressed to share. yokoten's own rule 4 ("counts and facts, not
   content") is also unsettled against learnings kept as text.

### 9. What others do, and what studies say

The full list, with a source for every rule and a mark for study, vendor
guidance or inference, is in `raw/research-external.md`. The points that
change the design:

- **Three choices is a fine number.** Platforms settle on three or four.
  The reported problems are relevance, labels and predictability
  (NN/g, prompt suggestions and chatbots studies).
- **Two kinds of button.** Teams, Material, Google's conversation design
  and Linear keep "says something" and "does something" as different
  kinds. No study tests it; it is convention.
- **Labels:** verb first, name the object, two to four words, never "OK"
  (NN/g, Google, Apple). One primary button a set (Slack).
- **Stale buttons:** reply choices go after use; an act is checked on the
  server as well as greyed (Bot Framework, Copilot Studio).
- **A person approves a change of state** in Linear, GitHub, Rovo and
  Devin: the tool suggests with a reason, the press is the person's.
  Intercom: confirm once, and only before what is hard to undo.
- **Predictable buttons are taken out of generation.** Zendesk, Decagon
  and Intercom's procedures fix the labels and the permitted actions per
  procedure and leave the wording to the model.
- **A skill's description is its trigger:** what it does, "use when",
  and what it is not for (Anthropic's Agent Skills guidance; Intercom
  adds negative examples and replayable simulations).
- **Good clarifying questions help, weak ones harm** (Zou et al. 2023),
  and a 2026 preprint found that a clarifying exchange makes people check
  the next answer less. So the answer after a choice restates what will
  happen.
- **A stated default moves choices strongly** (a meta-analysis of default
  effects, d = 0.68). Recommend only with a reason.
- **Reasons and citations persuade even when wrong** (Bansal et al.
  2021 and later work). Cite only what was read this turn, and link to
  it.
- **Tone:** in NN/g's tone study trust explained about 52% of
  willingness to recommend and friendliness about 8% more; tuning models
  for warmth raised error rates by 10 to 30 points in a 2026 study whose
  cause is disputed. People read warmth as the intent to help, not as
  chattiness (McKee, Bai and Fiske).
- **Doubt in the first person** ("I'm not sure") reduced over-reliance;
  impersonal hedges did not (Kim et al., FAccT 2024).
- **Memory:** the common pattern is to propose, show, allow edits, and
  say when a memory shaped an answer. Rule 3 here is stricter than
  ChatGPT's behaviour and should stay.

Gaps in that research: two papers (Horvitz 1999, Zou 2023) were read from
abstracts only; nothing was found that measures consultative behaviours
as a set, so the answer shape in the specification is a design choice.

### 10. What the millwright's memory adds

Mined after the first draft, at the owner's word. A reader read the
millwright's memory on koala in place and read-only
(`raw/mining-millwright.md`): 10,830 cases, 4,037 lessons, 1,871 asks,
three weeks old (1 to 22 November). The answers on its asks were not
read by that reader: the read was refused by the session's permission
settings. They were read later, as counts, and are finding 13.

What bounds it:

- The millwright almost never acts on a stop. It left the ticket parked
  or asked the owner in all but 2 of 603 stop cases, so "which action
  led to which outcome" cannot be built from it.
- 5,703 cases are about the factory and not about a ticket. 603 cases on
  250 tickets carry a recognisable stop.
- Of 63 adopted lessons, 10 are about a stop, 2 about planning and 7
  about go-aheads and holds. The other 44 are the millwright's own
  habits. 11 carry a review stamp.
- Half the causes carry ticket numbers, commit ids, paths or times, and
  765 cases name an account. It is usable as a small curated table per
  factory and kind of stop, not as a feed. There is no key for "tickets
  like this one".

What it changes:

- **It contradicts "try again" for a red base and for a refused start.**
  Two adopted lessons and every case say that trying again fails the
  same way and discards the work that was kept. Hold, and give a fresh
  go-ahead once the base is green. The table in finding 1 gives "try
  again" for a stop with no cause; the millwright did not conclude that.
- **Failed checks are seldom the change's fault:** about 5 of 81 cases.
  The rest were the host, a test shared with other work, or the run
  stepping outside the files the ticket names. The right press differs
  by which.
- **Out of time is two things.** 13 of 22 tickets hit the reviewer's
  limit, with the work usually published; only the build's limit fits
  "make it smaller".
- **The ticket and the code disagree** mostly over a citation that moved
  or is wrong (34 of 47 tickets), mended by a small change to the text.
  The refusal itself was wrong about 6 times.
- **Review unfinished with a pull request:** 109 tickets, 65 shipped,
  mostly by a person merging. Waiting for a merge: 15 of 15 shipped.
- **What it asks people most** is to read and land a finished change:
  883 of 1,871 asks. 95% were closed (see finding 13 for how; fewer
  than one in five by a person's act), with a median of 1.2 hours and a
  ninetieth percentile of 76. 174 tickets were asked about three times
  or more.

Situations it shows that the tickets did not, by tickets (keyword
counts, so upper bounds): a finished change that now conflicts with the
default branch 177; finished and never reviewed 123; a person opened
their own change for the ticket 123; a start refused in seconds 84; the
line drained or held 72; the only copy of finished work kept on the host
50, where trying again destroys it; a ticket asking for what a run may
never do 40.

### 11. What is still true lately

The owner, 2026-11-22: "the product has been evolving over time so some
discussions from the early times might not be relevant any longer - as
in they may have been improved already".

The cycle history split into four periods (checked here; share of the
work runs that ended in each period):

| How runs ended | 17 to 27 Oct | 28 Oct to 7 Nov | 8 to 14 Nov | 15 to 21 Nov | Reading |
| --- | --- | --- | --- | --- | --- |
| Runs | 329 | 291 | 178 | 107 | fewer lately; tehas-tehas recorded none after 17 Nov |
| The change failed its checks | 26% | 23% | 15% | 21% | still the largest |
| No cause, or another | 14% | 9% | 23% | 22% | still there, and larger |
| Waiting for a person to merge | 2% | 3% | 26% | 18% | new since 8 Nov: the factory stopped merging by itself (10% and 6% of runs merged before, none since) |
| The base was already red | 5% | 1% | 13% | 17% | growing |
| The ticket and the code disagree | 9% | 10% | 8% | 9% | steady |
| Review unfinished, a pull request open | 16% | 30% | 6% | 7% | much less than it was |
| Out of time | 9% | 17% | 7% | 4% | fading |
| The factory's own planner drifted | 8% | 1% | 2% | 2% | nearly gone |
| Planning turns that failed | 11 of 42 | 38 of 120 | 7 of 48 | 6 of 21 | still about one in four |

What this changes:

- **Review unfinished** was the third largest need over the whole period
  and is a small one now. Its skill stays, lower in the order.
- **Waiting for a merge** is now among the largest. It needs no fix, only
  a plain "it is done, read it and merge", which is what the millwright
  asks people most (finding 10).
- **A red base** is growing, which makes the correction in finding 10
  (hold, do not try again) matter more.
- **Planner drift** needs no skill of its own.
- **Out of time** is small; its skill can wait.

Faults named in finding 4 that are already mended: tehas-obeya #33
(answers tick since 0.6.2, and replies and pending presses were added),
tehas #1829, #1916 and #2207 (closed). They stay in the notes as
evidence of why the tick box is being retired, not as open needs.

The same split for the ticket comments, all 14 repositories (counted
here by the comment's opening words, so a floor; comments, then tickets):

| What the factory wrote | Before 17 Oct | 17 to 27 Oct | 28 Oct to 7 Nov | 8 to 14 Nov | 15 to 22 Nov |
| --- | --- | --- | --- | --- | --- |
| A run started | 97 on 56 | 363 on 160 | 280 on 211 | 171 on 85 | 104 on 79 |
| A hand-over report after a run | 7 on 7 | 307 on 155 | 344 on 187 | 158 on 77 | 107 on 80 |
| Stopped without a pull request | 77 on 42 | 49 on 39 | 24 on 22 | 32 on 25 | 10 on 10 |
| The older "cap hit" report | 54 on 43 | 4 on 4 | 0 | 0 | 0 |
| Open points with the planner's proposals | 0 | 0 | 47 on 42 | 30 on 17 | 11 on 8 |
| A planning turn that did not finish | 1 | 16 on 11 | 38 on 26 | 7 on 4 | 6 on 5 |
| A comment from the factory with an open box | 79 | 354 | 361 | 181 | 107 |
| The same, with a box ticked | 8 | 27 | 43 | 16 | 8 |

Reading: a run still ends in a hand-over to a person about as often as
it starts, in every period, so finding 1 holds. The "cap hit" report is
gone. The planner's open points began on 28 October and are fewer each
week, as planning sessions are (88, 27, 13 started). Boxes are still
written on about every stop, and about one in ten is ever ticked, in
every period: the tick box was never much used, early or late.

The first millwright's memory, which covers 1 to 22 November only, by
week (tickets with at least one case of the kind, as a share of the
tickets seen that week; keyword counts, and six in ten cases match no
kind):

| Kind | 1 to 7 Nov | 8 to 14 Nov | 15 to 22 Nov | Reading |
| --- | --- | --- | --- | --- |
| Tickets seen | 419 | 430 | 286 | |
| Review unfinished or never run | 19% | 15% | 19% | steady |
| Held, or waiting on another ticket | 11% | 16% | 17% | growing |
| A start refused | 9% | 14% | 12% | steady |
| A planning turn | 16% | 8% | 7% | halved |
| A finished change that conflicts | 12% | 9% | 9% | steady |
| The change failed its checks | 8% | 5% | 8% | steady |
| The ticket and the code disagree | 6% | 5% | 7% | steady |
| Out of time | 7% | 2% | 2% | fading |
| The base was already red | 0% | 6% | 4% | new since 8 Nov |
| Waiting for a merge | 0% | 4% | 2% | new since 8 Nov |

Its asks by week: 684, 691 and 498. Answered: all, 98% and 84% (the
last week is still open). Median wait: 0.8, 1.5 and 1.6 hours. Asks
that carried options: 38%, 84% and 74%, so one ask in four still offers
no choice to press.

The two splits agree with the cycle history: out of time and planner
trouble are fading, a red base and a wait for a merge are new since 8
November, and a hold or a wait on another ticket is growing. No skill
changes place because of them. The second industry's log (finding 12)
was split as it was read.

### 12. A second industry's millwright

The owner gave an export of another industry's millwright logs on
2026-11-22: 966 shift handovers for three factories, 1 to 22 November.
One reader mined it (`raw/mining-millwright-second-industry.md`), with
factories and people named by role only. It is the one source with
several people in it: an owner, two team members, a second maintainer
and an outside contributor.

What bounds it: the source is handover prose, each cut at about 8,000
characters, so counts are keyword upper bounds. One factory has 902 of
the shifts; the other two have one day each.

- **People answer far more slowly there.** The largest factory's 414
  asks stood a median of 18.7 hours, 117 of them past 72 hours, against
  a median of 1.2 hours in the first industry. The open count rose from
  26 to 64. Every ask goes to the owner.
- **What stands longest** is a stopped ticket whose fix is an edit to
  its text that only a person may make. Finished changes nobody has read
  come second by count and hold the line most; seven were unread at the
  end. The outside contributor's finished change waited nearly three
  days with no one asked to read it.
- **The asking is itself faulty:** asks with no options in 121 shifts,
  several asks for one decision, asks linked to the wrong ticket. All
  still seen at the end.
- **It agrees that trying again while the cause stands is wrong,** more
  strongly: people pressed restart or approved again on unchanged
  tickets, and each run was refused in seconds or stopped the same way.
- **It agrees that failed checks are seldom the change's fault,** on
  thinner evidence: one clear case of the change's own code.
- **A plain offer of Approve is often wrong.** In one factory 283
  tickets wait behind one frozen epic; in another the five tickets shown
  as ready were each under a hold.
- **Still seen, with no skill in the first draft:** a ticket held
  because its text has not changed since the stop (17 tickets); a
  backlog frozen behind an epic; a finished change with no reader asked;
  merging a change that carries open review notes; a go-ahead followed
  by an edit (13 tickets); someone else's ticket.
- **Already mended, by the log's own account:** rework after review that
  could not be placed (last seen 4 November, the same date as in the
  first industry); a tool missing from the run image (11 November); two
  broken reads (16 and 20 November). The largest factory went from
  platform 0.20.0 to 1.3.0 in at least seven upgrades during the log.
- **Confusion shows in what people do, not in what they write.** No
  complaint is quoted anywhere.

For the learning loop: the reader wrote ten candidate learnings in the
generic 300-character form, and listed what a scrub must remove: account
names, factory and industry names, links, host paths, setting names,
numbers and ids, product content, and quoted replies.

### 13. How the millwright's asks ended

Read on 2026-11-22 after the owner said to handle it. Counts only; no
answer was copied out. The memory holds 1,874 asks by now.

The "answer" on an ask is, in nearly every case, the millwright's own
note of how the ask ended. It is not what a person typed. So "95% were
answered" in finding 10 means "95% were closed", and the median of 1.2
hours is the time to a close of any kind. Sorted by the words of that
note (keywords, so approximate; one in eight could not be sorted):

| How the ask ended | Asks | Share | Median hours |
| --- | --- | --- | --- |
| Restated, or folded into another ask | 645 | 34% | 0.6 |
| Overtaken: the ticket closed or the change landed before anyone answered | 392 | 21% | 3.7 |
| Not sorted | 232 | 12% | 1.3 |
| A person landed or merged the change | 167 | 9% | 1.0 |
| A person did another thing that was asked | 141 | 8% | 1.3 |
| A faulty ask, withdrawn | 119 | 6% | 0.1 |
| Still open | 94 | 5% | |
| A person declined: "Leave it" | 51 | 3% | 17.6 |
| The millwright answered for the person, or noted it still open | 33 | 2% | |

What this shows:

- **About one ask in five ended by a person's act** (359 of 1,874).
  More than half ended because the ask was put again or the matter
  settled itself.
- **Restating is less than it was,** 47% of the asks of 1 to 7 November
  and 27% in each week since. It is still the most common ending.
- **A press on an offered choice is rare and new:** 23 asks, none before
  8 November. In 14 of the 23 the person took a choice other than the
  one marked as the millwright's pick, and 8 of those were the last
  choice of three. The number is small.
- **"Leave it" is a real answer and a growing one:** none in the first
  week, 2% in the second, 6% in the third, and it comes slowly (a median
  of 17.6 hours).
- **By what was asked:** of 473 asks to read and land a finished change,
  a person landed 101, 188 were restated and 86 were overtaken. Of 645
  about a stopped ticket, a person acted on 76 and declined 17; 210 were
  restated and 143 overtaken.

What it means for the helper:

- One decision is asked once. A question that is put again, in new
  words, is the largest waste in this record.
- A question whose ticket has closed or whose change has landed is
  withdrawn in the same step, not left to be answered.
- "Not now" and "Leave it" are answers, and are offered as plainly as
  the recommended one.
- A recommendation is given with its reason and is easy to pass over.
  People passed over the marked pick more often than they took it.

## Candidate skills, ranked across all sources

Frequency is from the readers' counts. "Acts" is a press on the ticket;
"replies" only sends words; "opens" goes somewhere.

| # | Situation | How it is known | Frequency | Buttons that fit |
| --- | --- | --- | --- | --- |
| 1 | It stopped: what now, by kind of stop | the stop's cause and reason | 740 stops on 370 tickets in tehas; 85% of cycles | by kind, see finding 1 |
| 2 | The planner has open points | a planning question waits | 67 of 80 and 39 of 42 drafts | Take the planner's proposals (acts); answer one point (replies); End the session (acts) |
| 3 | The work is in a pull request | a pull request is open on a stopped or finished ticket | about 180 events in tehas, 55 in industry | Open the pull request (opens); Try again from scratch (acts, second) |
| 4 | The ticket cannot be built as written | the stop's reason | 65 in tehas, 33 in industry | by reason: Change the ticket, Refine, Ask for a blueprint, Close |
| 5 | The planning turn did not finish | the turn's outcome | 37 and 31 turns | Run the turn again (acts); Add "Done when" (acts) |
| 6 | The press did nothing, or is pending | a refusal on record; a pending press | 62 refusals | the press that does work, by cause |
| 7 | It waits for another ticket | a hold with a ticket in its reason | 113 holds on 93 tickets | Hold, waiting for #N (acts); Lift the hold (acts) when #N closed |
| 8 | The same stop, again | the stop's repeat count | 30 tickets in pi-rukas; 23 and 10 repeats in the history | Hold (acts) over Try again |
| 9 | Sorting a finding from the millwright | the ticket came from the millwright and is unsorted | 269 tickets, 194 open | the verdict set (acts where a press exists) |
| 10 | Already done, or a duplicate, before filing | the wizard's match | 26% closed unshipped; 20 planner duplicate calls | Don't file, it is covered by #N (replies); File it anyway (acts) |
| 11 | One ticket or an epic | the draft's size | 44 epics; larger tickets stop twice as often | One ticket; An epic of N parts (replies) |
| 12 | A problem report lacks the essentials | the draft is a problem | 15% to 36% carry each essential | one question at a time |
| 13 | How an epic stands | the ticket is an epic | 35 epics in pi-rukas, 26 in industry with all parts closed | Close the epic (opens the close dialog) |
| 14 | Ready for a go-ahead | the ticket waits for approval | 772 starts by approval | Approve (acts); Ask for a blueprint (acts) |
| 15 | Frozen work | work is running | covered by the prompt today | none acts; Keep for later |
| 16 | A ticket filed by O&M | the `om` labels | none yet | explain; the usual presses |
| 17 | What needs me | the start card | every visit | open each ticket (opens) |
