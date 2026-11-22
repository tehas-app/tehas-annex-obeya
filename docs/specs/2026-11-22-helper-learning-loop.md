# The helper's learning loop

Status: draft, 2026-11-22. Nothing here is built. It goes with
`2026-11-22-helper-assistant.md`; the evidence is in
`docs/research/2026-11-22-helper-assistant/notes.md`.

## Why

The helper does not get better by being used. Obeya's log on koala holds
starts and stops and nothing else, so no one can say which buttons were
pressed, which were ignored, or which answers a person corrected. What a
person settles in a chat stays in that chat: the owner's own review found
chat decisions in "seven places, not reconciled", with no reader.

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
| day | the date, no time of day |
| factory | the factory |
| chat kind | wizard, ticket, epic |
| situation | the ticket's state and, for a stop, its kind |
| skills | the ids of the skills that loaded, with their versions |
| acts offered | the acts, by their fixed names |
| replies offered | how many, and whether "Something else" was among them |
| learnings served | the ids, no text |
| refused | a proposal the state did not allow, by act |

And when the person does something with it, the row is completed:

| Field | Holds |
| --- | --- |
| act pressed | which, or none |
| declined | "Not now" pressed |
| reply pressed | its position, or typed past |
| press refused | by the server, with the reason's code |
| followed by | what the ticket did next, once known: ran, stopped the same way, stopped another way, merged, closed |

No login, no chat id, no ticket number, no words. A row cannot be joined
back to a person or a chat. Rows are kept 365 days, as the factory keeps
its analytics.

"Followed by" comes from the factory's history, joined inside the turn's
own process while the ticket number is still known, and then the number
is dropped.

### 2. Notice: three kinds of candidate

**a. From the counts.** A weekly pass over the rows, with no model,
lists what stands out, each with the count behind it:

- a skill whose recommended act is declined or left more than half the
  time, over at least 20 turns;
- an act that is refused on the press;
- a reply set the person types past more than half the time;
- a situation with no skill, by how often it occurs;
- a recommended act followed by the same stop again.

**b. From the person, in the chat.** Two presses, both the person's.

*Share with the team.* When the person settles something that would hold
beyond this ticket, the helper may offer to share it. The skill for this
names what counts: a convention ("we hold a ticket when the base is
red"), a typical adjustment to tickets, a decision with its reason, a
pattern of failure and what worked. Not a preference of one person, and
not anything about a named person.

The offer shows the exact statement that would leave: one sentence, at
most 300 characters, generic, with no names, accounts, links or ticket
text, written by the helper from what this person said and passed
through Obeya's mask. The person can edit it. Beside it: its kind, and
the line "Shared with the team's knowledge. It stays there if this chat
is removed." The button reads **Share with the team**. Nothing leaves
without the press.

The helper offers this at most once a chat, and not again in a chat
where it was declined.

*This was wrong.* Under any answer, a quiet control lets the person mark
it wrong. That adds one to a count for the skill and the situation. It
sends no words. If the person wants to say why, a second step shows what
would be sent to the maintainers (their own sentence, masked) and sends
it on a press.

**c. From what happened next.** When a learning was served into a turn
and the person pressed the recommended act, the "followed by" outcome is
sent to yokoten as that learning's outcome. This is how yokoten already
weights a learning by what followed; it carries ids and an outcome, no
words.

### 3. Review: a person, at a gate that fits

| Candidate | Reviewed by | Where |
| --- | --- | --- |
| A statement shared from a chat | a person, by yokoten's press (yes, no, not sure); it is a candidate until then | yokoten's own pages |
| A weak skill, a missing skill | the maintainers, weekly, from the list of step 2a | a pull request here |
| A remembered preference | the person, at once | their own chat and account page |
| Something wrong in the factory's own words or behaviour | the maintainers | an issue in that repository |

The weekly skill review is small on purpose. tehas-docs records that an
earlier improvement loop filed six skill reviews and folded none. So:
one skill a round, the one with the worst counts and enough turns to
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
3. **The scenarios, scored.** The oracle's scenarios run against the
   built helper with the real model, and a second model scores each
   answer against a short rubric. As cycle scoring does, the scorer and
   the one that checks the scorer are different models, and the rubric
   is a file under review.

The rubric, each line a yes or a no:

- says where the ticket stands, with a fact from the record;
- recommends, with a reason, when the record supports one;
- offers only acts the state allows, with the right act first;
- cites only what it read, and every citation opens;
- says it does not know when the record does not say;
- one to three sentences, no praise, no apology, none of the listed
  words;
- names no tool, route or timing.

A skill's change merges only when its scenarios pass and no other
skill's score falls. The scenarios accumulate, so a fault fixed once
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
3. **The weekly list** (step 2a) and the first skill round by hand.
4. **Reading learnings** (step 4), once industry has its yokoten client
   and the millwright's bridge has put pressed learnings there.
5. **Share with the team** (step 2b), with the decision changes above.
6. **Outcomes to yokoten** (step 2c).
7. **"This was wrong".**

Steps 1 to 3 need nothing from another repository.

## Left open

1. **Who does the weekly skill review.** An agent session can draft it;
   someone has to own it, or it will go the way of the six unfolded
   reviews.
2. **Which model scores,** and what a round costs.
3. **Whether the helper may offer to share,** or only the person may ask
   to. Recommended: the helper offers, at most once a chat.
4. **The millwright's asks.** Each holds a note of how it ended, written
   by the millwright, and few hold a person's words (finding 13 of the
   notes). How they ended is a measure the loop can use as it is: asked
   again, overtaken, acted on, declined. Whether the notes are scrubbed
   into learnings is industry's question.
