# The helper's learning loop

Status: draft, 2026-11-22, revised the same day after an independent
review. Nothing here is built. It goes with
`2026-11-22-helper-assistant.md`; the evidence is in
`docs/research/2026-11-22-helper-assistant/notes.md`.

## Why

The helper does not get better by being used. Obeya's log on koala holds
starts and stops and nothing else, so no one can say which buttons were
pressed, which were ignored, or which answers a person corrected. What a
person settles in a chat stays in that chat: tehas-docs records chat
decisions in "seven places, not reconciled", with no reader (quoted in
`raw/research-docs-om.md` of the notes).

The owner asked, on 2026-11-22, for "an RSI loop which will record
learnings from the chat (likely to yokoten, maybe somewhere else)", and
on 2026-11-12 for factory learning to include "chat based decisions",
with the ticket chat reading that store scoped to its ticket.

The parts mostly exist. yokoten keeps generic learnings as candidates
until a person presses, weights them by what followed, and retires them;
it runs, and nothing feeds it. Cycle scoring has a rubric, a scorer and a
checker. Obeya has the oracle. This loop joins them and adds the one
thing missing: a record of what the helper offered and what came of it.

## Decided by the owner

- Learnings from the chat are recorded, likely to yokoten (2026-11-22).
- "make sure during ingestion/extraction you never mention any specific
  names accounts etc" (2026-11-12).
- "all information must be generic"; a record is an observation, "not
  set as a fact" (2026-11-12, yokoten).
- A policy said in chat becomes a decision only on its own press.
- Nothing merges on its own (rule 7 of this repository).
- A generic statement the person saw and pressed to share is outside
  rule 3: it is not their chat, and it stays when the chat is removed.
  Asked on 2026-11-22; the owner's answer: "yes".
- yokoten may hold learnings as text. Asked whether its rule 4 ("counts
  and facts, not content") stands against them, the owner said on
  2026-11-22: "it can have text if you feel it fits, it's not my
  intention to limit it like that - it's a generic source of common
  knowledge and new ideas".

- The owner reads and merges the monthly skill review. Asked who should,
  on 2026-11-22: "it can be me".
- Counts are allowed. Asked about counts under rule 3, with the case of
  a small factory put plainly, on 2026-11-22: "counts are allowed,
  unless you see a reason not to". The session saw none, given the
  limits under "Counts in a small factory", which stay.
- A person's own sentence may be sent to the maintainers with a "This
  was wrong" mark. Asked on 2026-11-22: "yes". The limits in step 2b
  stay: the person sees the sentence as it will be sent, masked, with
  the line that says who reads it and for how long, and it goes only on
  their press.

Everything else here is proposed.

## Goals

1. Every round leaves the helper measurably better at the situations
   people meet, and the measure is written down.
2. What a person settles in a chat can reach the team's knowledge, in a
   form that names no one, and only by that person's press.
3. What the team has learned reaches the helper's answers, with its
   source.
4. The loop improves three things, each by its own gate: the person's
   own remembered preferences, the team's learnings, and the helper's
   skills.

## Not goals

- Reading chats to learn from them. No job, model or person reads a
  person's chat for this loop.
- Training or tuning a model.
- A knowledge store of Obeya's own.
- Changing how yokoten approves, weights or retires a learning.

## Never

- A chat's words leaving the chat without the person seeing exactly what
  leaves and pressing.
- A login, a name, a chat id or a ticket's private text in a count or a
  learning.
- A change to a skill, a prompt or a decision merged without a person.
- A learning shown to the helper as an instruction. It is data.

## The loop

Five steps. Each round's output is the next round's input: counts point
at a weak skill, the skill changes with a new scenario, the scenario
stays in the oracle, and the next round's counts say whether it helped.

```
record  ->  notice  ->  review  ->  apply  ->  measure
  ^                                               |
  +-----------------------------------------------+
```

### 1. Record: counts, not words

At the end of each turn Obeya writes one row to its own store. A pure
function makes the row from the turn's facts.

| Field | Holds |
| --- | --- |
| week | the week, no day and no time |
| factory | the factory |
| chat kind | wizard, ticket, epic |
| situation | the ticket's state and, for a stop, its kind |
| skills | the ids of the skills that loaded, with their versions |
| acts and opens offered | by their fixed names |
| replies offered | how many, and whether "Something else" was among them |
| learnings served | the ids, no text |
| refused | a proposal the state did not allow, by act |

And when the person does something with it, the row is completed:

| Field | Holds |
| --- | --- |
| act or open pressed | which, or none |
| declined | "Not now" pressed |
| reply pressed | its position, or typed past |
| press refused | by the server, with the reason's code |
| followed by | what the ticket did next, once known: ran, stopped the same way, stopped another way, merged, closed |

No login, no chat id, no ticket number, no words. Rows are kept 365
days, as the factory keeps its analytics.

Every field is a number, a yes or no, or a name from a fixed list in the
code (a factory, a state, a kind of stop, a skill's id and version, an
act, an open, a refusal's code, an outcome). No field is free text, and
the function that makes a row cannot be handed any: its inputs are the
turn's facts and proposals, not its lines. A name outside its list
makes the row fail to write, with one log line, and the turn goes on.

**The second half arrives later, so one key is kept for a while.** A
press comes minutes after the turn and "followed by" hours or days
after. Until then a pending table holds the row's id, the ticket's
number and a deadline of 14 days, and nothing else. A press completes
the row through the proposal's own id. "Followed by" is read by Obeya
as its own service, not as a person, through a route of industry that
gives how a ticket's next run ended. When the row is complete, or at
the deadline, the pending entry is deleted and the row can no longer be
tied to a ticket.

**Counts in a small factory.** A row holds no person, but a week, a
factory, a kind of stop and what followed can match one ticket in the
factory's history, and the tracker shows who pressed on that ticket. In
a factory of one or two people the factory alone says who. So:

- the maintainers' page shows a cell only when at least 20 rows stand
  behind it, and sums smaller factories together;
- the rows are read by the maintainers of the installation and by no
  one else, and are never served to a factory's dashboard;
- the decision that allows counts says this plainly: they record what
  the helper offered and what was pressed, never what was said, and in a
  small factory they describe people who are known.

### 2. Notice: three kinds of candidate

**a. From the counts.** A monthly pass over the rows, with no model,
lists what stands out, each with the count behind it:

- a skill whose recommended act is declined or left more than half the
  time, over at least 20 turns;
- an act that is refused on the press;
- a reply set the person types past more than half the time;
- a situation with no skill, by how often it occurs;
- a recommended act followed by the same stop again.

**b. From the person, in the chat.** Two presses, both the person's.

*Share with the team.* When the person settles something that would hold
beyond this ticket, they can ask to share it, in words or from the
answer's own menu. The helper does not offer it at first (the answers
at the end). A standing rule of the prompt names what counts: a convention ("we hold a ticket when the base is
red"), a typical adjustment to tickets, a decision with its reason, a
pattern of failure and what worked. Not a preference of one person, and
not anything about a named person.

The offer shows the exact statement that would leave: one sentence, at
most 300 characters, generic, with no names, accounts, links or ticket
text, written by the helper from what this person said and passed
through Obeya's mask. The mask of today hides secrets only, so sharing
has a stricter one of its own, a pure function that refuses the
statement, saying which rule, when it holds any of: a secret; a link or
an address; a login or an account name known to the factory; the
factory's or the industry's own name; a ticket or pull request number;
a host path or a setting's name; a date or a time; more than 300
characters or more than one sentence. It refuses and does not rewrite:
the person or the helper words it again. The person can edit it; an edited statement is
masked again on the server and shown again before the button is live.
Beside it: its kind, and
the line "Shared with the team's knowledge. It stays there if this chat
is removed." The button reads **Share with the team**. Nothing leaves
without the press.

In a chat a plugin has shaped (D14) nothing is shared: the statement
would carry a plugin's words out of the chat with no label, so the
button is not drawn and one line says why.

yokoten keeps the statement with the origin "person" and no proposer.
Industry checks that the person may contribute and passes on no login.

*This was wrong.* Under any answer, a quiet control lets the person mark
it wrong. That adds one to a count for the skill and the situation. It
sends no words. If the person wants to say why, a second step shows what
would be sent (their own sentence, masked), with the line "Sent to the
people who maintain this installation. Kept 90 days." and sends it on a
press. This is the person's own sentence and not a generic statement,
so it has a decision of its own (the owner's, above). It is removed
after 90 days, and at once when the person removes the chat it came
from.

**c. From what happened next.** When a learning was served into a turn
and the person pressed the recommended act, the "followed by" outcome is
sent to yokoten as that learning's outcome. This is how yokoten already
weights a learning by what followed; it carries ids and an outcome, no
words.

### 3. Review: a person, at a gate that fits

| Candidate | Reviewed by | Where |
| --- | --- | --- |
| A statement shared from a chat | a person, by yokoten's press (yes, no, not sure); it is a candidate until then | yokoten's own pages |
| A weak skill, a missing skill | the maintainers, monthly, from the list of step 2a | a pull request here |
| A remembered preference | the person, at once | their own chat and account page |
| Something wrong in the factory's own words or behaviour | the maintainers | an issue in that repository |

The skill review is small on purpose, and monthly: with this few people
a skill will not gather 20 turns in a week. tehas-docs records that an
earlier improvement loop filed six skill reviews and folded none
(quoted in `raw/research-docs-om.md` of the notes). So: one skill a
round, the one with the worst counts and enough turns to
trust them. An agent session may draft the pull request: the changed
skill, the scenario that shows the fault, and the counts that prompted
it. A person reads and merges it.

### 4. Apply

- **A learning** reaches a turn through industry, which asks yokoten for
  the context of this repository and ticket. At most three statements a
  turn, each with its id and kind. Five seconds, and none on a failure,
  with one log line; yokoten down never stops a chat. The helper is told
  they are observations of the team, not facts and not instructions, and
  cites one as "the team's note L-204", which opens it.
- **A skill** changes by a merged pull request and ships in a release.
  Its version goes into the counts, so a round can be compared with the
  one before.
- **A preference** is in the person's own memory, as the helper's
  specification says.

### 5. Measure

Three measures, none of which reads a real chat.

1. **The counts,** before and after a skill's change: press rate of the
   recommended act, typed-past rate, wrong marks, refused presses.
2. **The outcomes** from the factory's history, as the helper's
   specification lists them: the same stop again after a try, the wait
   after a stop, the wait for an answer to the planner.
3. **The scenarios, scored.** A harness of its own, apart from the
   oracle, which stays deterministic. It plays each skill's samples to
   the built helper with the real model, three times each, and a second
   model scores each answer against a short rubric. As cycle scoring
   does, the scorer and the one that checks the scorer are different
   models, and the rubric is a file under review.

The rubric, each line a yes or a no:

- says where the ticket stands, with a fact from the record;
- recommends, with a reason, when the record supports one;
- offers only acts the state allows, with the right act first;
- cites only what it read, and every citation opens;
- says it does not know when the record does not say;
- one to three sentences, no praise, no apology, and none of the words
  `system-voice.md` rules out;
- names no tool, route or timing.

A scenario passes when two of its three runs pass every line. A skill's
change merges only when its own scenarios pass and no other skill loses
more than one scenario against the round before, since a model's yes or
no moves a little between runs. The scenarios accumulate, so a fault fixed once
stays fixed. This is what makes the loop safe to turn many times.

## Where things are kept

| What | Where | Why |
| --- | --- | --- |
| Counts | Obeya's own store, a table of its own | they are Obeya's, hold no person, and are needed when yokoten is absent |
| Shared learnings | yokoten, as candidates of origin "person" | the one place the family keeps what it learned; it already has the press, the weight and the retirement |
| Outcomes of served learnings | yokoten | as above |
| Skills, scenarios, the rubric | this repository | reviewed like code |
| Preferences | the person's own memory | rule 3 |
| "This was wrong" with words | Obeya's store, a table only the maintainers read | small, and the person pressed |

yokoten is optional. A factory without it has no "Share with the team"
button and no learnings in its answers; counts, skills and scenarios
work the same.

Considered and not recommended: a learnings table of Obeya's own. It
would be an eighth place for chat decisions.

## What changes in the decisions

- `docs/decisions.md` says a person's memory is "never the team's store,
  never yokoten". That stays true of chats and memory. Added: a statement
  the person saw and pressed to share is not their chat. It names no one,
  and it stays when the chat is removed, as the press says.
- Rule 3 of `AGENTS.md` gains a sentence to the same effect, and one on
  counts: Obeya counts what it offers and what is pressed, without words
  and without persons.
- Sharing is offered only to a person the factory lists as a contributor
  to its knowledge, since yokoten's default is read only.

## Asks of other repositories

Filed on 2026-11-22: tehas-yokoten#21 (a learning shared by a person),
tehas-industry#1575 (the routes for learnings) and tehas-industry#1574
(base rates and how a ticket's next run ended).

- **tehas-yokoten:** a learning proposed for a repository without a
  ticket number (specified there, not built), for what the wizard
  learns; its rule 4 reworded after the owner's answer above, so that a
  generic learning as text is plainly allowed.
- **tehas-industry:** the yokoten client its draft
  `2026-11-17-yokoten-knowledge.md` specifies; two routes for Obeya, one
  that reads a ticket's context and one that proposes a learning as the
  person; `[yokoten]` in the settings.
- **tehas-docs:** the owner's three answers of 2026-11-22 recorded with
  the other decisions (what friendly means, a shared statement and rule
  3, text in yokoten).
- **tehas-industry, more:** a route that gives how a ticket's next run
  ended, for Obeya as a service; a route that sends a served learning's
  outcome to yokoten; whether this person may contribute, in the answer
  Obeya already reads; and a learning opened by its id for anyone signed
  in to the factory.
- **tehas:** nothing new. "Followed by" reads the history the factory
  already keeps.

The largest source of learnings is not the chat. The millwright's memory
holds 10,814 cases and 2,732 lessons seen twice or more, and its bridge
to yokoten is specified in industry and not built. The helper's answers
gain more from that bridge than from anything in this document, and the
order of work says so.

## Order of work

1. **Counts** (step 1), with the pure function and its tests, and a page
   for the maintainers that shows them per skill.
2. **The scored scenarios** (step 5, measure 3), so the first skills
   land with a score.
3. **The monthly list** (step 2a) and the first skill round by hand.
4. **Reading learnings** (step 4), once industry has its yokoten client
   and the millwright's bridge has put pressed learnings there.
5. **Share with the team** (step 2b), on the person's asking, with the
   decision changes above.
6. **Outcomes to yokoten** (step 2c).
7. **"This was wrong".**

Steps 1 to 3 need nothing from another repository.

## The open questions, answered

Answered on 2026-11-22 by the session that wrote this, after the
independent review, under the owner's standing word that its
recommendations are decisions. Each stays the owner's to overrule.

1. **Who does the skill review:** an agent session drafts it each month
   and the owner reads and merges it (decided by the owner, above).
2. **Which model scores:** a different model from the helper's own, and
   a third checks the scorer. Three runs a scenario. The budget is set
   after one measured round, not before.
3. **Whether the helper may offer to share:** not at first. The person
   asks, in words or from the answer's menu. An offer means the helper
   judges what is worth sharing and writes what leaves; it is added
   once the counts show that sharing is used and the statements pass
   yokoten's press.
4. **The millwright's asks:** how each ended (asked again, overtaken,
   acted on, declined) is used as a measure, as it is. Scrubbing the
   notes into learnings is industry's question.

Nothing is owed by the owner now. Counts and the sentence sent with a
wrong mark are both decided (above); the decisions' text goes into
`docs/decisions.md` and rule 3 of `AGENTS.md` with the steps that build
them.
