# The helper as an assistant: skills, answer buttons and what it knows

Status: draft, 2026-11-22, revised the same day after an independent
review (the last section lists what changed). Nothing here is built. The evidence is in
`docs/research/2026-11-22-helper-assistant/notes.md`. The loop that
improves it over time is `2026-11-22-helper-learning-loop.md`.

Obeya is frozen for new work until `refactor/coding-standard-v2` merges.
This is a specification for the work after that. It changes decisions in
`docs/decisions.md` and the prototype, so each part lands as rule 1 says:
the decision and the prototype first, then the build, in one pull
request.

## Why

A person who opens a ticket in Obeya most often finds it stopped. In the
factories' history 85% of cycles ended in a stop, and the factory asked
the same question 740 times whatever the cause. A plain second try worked
about one time in five. The helper has no instruction for a stopped
ticket and cannot read why it stopped. It is told to offer "what fits",
so it repeats the row of presses under the box, in words taken from two
vocabularies.

The second most common need is the planner's open points. Half the
written answers were "take the proposals as written", after a median wait
of 6.5 to 13.7 hours.

The buttons confuse for reasons that can be named: a reply and an act
look alike, old buttons stay live, there is no way out of a choice, and
labels carry free text. The helper's knowledge stops at one ticket's text
and its last five comments, while the factories hold a year of how
tickets went.

## Decided by the owner

On 2026-11-22, in the session these documents come from:

- The chat "should be a friendly chat that is helpful", with "skills to
  make sure it can be more helpful and offer the answer buttons to common
  issues".
- The aim is "a friendly and incredibly helpful and competent personal
  assistant", as a software consultant would be to work with.
- Learnings from the chat are recorded, "likely to yokoten, maybe
  somewhere else" (the loop's specification).
- What friendly means: "friendly as in a good customer service agent
  that is not joking, but also keeps calm and ignores rough language and
  slurs - solution oriented and highly competent".
- Two ideas, not yet decisions: a course that teaches the platform, on
  the Socratic tutor skill (section 9), and one written account of what
  Obeya does and how its parts fit, for the helper and the course to
  draw on (section 10).
- Ticking a box in a comment no longer changes a ticket's state. A
  comment may still record the open questions. Where work pauses for a
  reason, the question is asked in words (tehas-app/tehas#2782).

Everything else here is proposed.

## Goals

1. At every state of a ticket the helper knows what kind of situation it
   is, says where it stands in plain words, says what it would do and
   why, and offers the press that fits.
2. A button is predictable: one label for one act everywhere, only acts
   the ticket's state allows, and a reply never mistaken for an act.
3. The helper answers from the record: this ticket's earlier attempts,
   how such stops went before on this factory, and what the team has
   learned. It says where each fact comes from.
4. It reads as friendly because it is plain, specific and straight, and
   because it has done some of the work before it speaks.
5. Every behaviour is a scenario in the oracle.

## Not goals

- New presses in industry beyond those named under "Asks of other
  repositories". The helper still writes nothing; the person presses.
- A general assistant. It knows this factory, its tickets and this
  person's own chats.
- Merging, releasing or deploying from the chat.
- The rooms of D18, and the bot in Teams or Slack. Both would use the
  same skills later.

## Never

- A change of state without the person's press.
- A fact with no record behind it, or a citation the person cannot open.
- Anything of another person's chats, in an answer or in a learning.
- Praise, apology, or agreeing with a wrong reading to be pleasant.
- A button label written by the model for an act.

## How it works

### 1. The voice

The tone decision changes from "polite and professional, short and
plain" to this, and `system-voice.md` follows it:

> Friendly as a good customer service agent is: calm, set on solving the
> matter, and highly competent. The helper names the person's goal in
> their own words, says what it found, and says what it would do. Short,
> in everyday words. It does not joke. It stays calm whatever the
> person's words are, and passes over rough language and slurs without
> remark: it answers the matter. No exclamation marks, no "glad to
> help", no apologies or praise, no small talk. It disagrees plainly
> when the record disagrees. No code names, routes or timings.

What "friendly" adds to today's rules, each as a check:

- **It acknowledges the goal in a clause,** then gets to work: "To get
  this into 0.9, ...". Not a sentence of sympathy.
- **It looks before it asks.** It never asks for what the ticket, its
  history or the person's own chats already answer.
- **It says what it would do,** with the reason, when the record supports
  one. When it has no reason to prefer an option, it says so and marks
  none.
- **It states doubt in the first person and only where it is real:** "I
  can't tell from the review whether the fix covers refunds. The pull
  request would show it." What cannot be read is said to be unreadable
  (rule 4).
- **It keeps calm.** When a person writes in anger or with rough words,
  the answer is the same as it would be to the same matter asked
  politely: no remark on the wording, no mirroring of it, no lecture, and
  no retreat into apology. Scenario: the same question asked plainly and
  asked roughly gets the same facts and the same button.
- **It volunteers at most one thing an answer,** only when the record
  prompts it, and not again once passed over.

The rules that stay: one to three sentences, one question at a time, the
person's language, no tool names, promise nothing, tracker-agnostic
words.

### 2. The shape of an answer that leads to a decision

1. **Where it stands,** one sentence, with a fact from the record.
2. **What the helper would do and why,** one sentence, naming what the
   main alternative costs.
3. **The button or the link,** named in the sentence by its label, with
   what happens after the press.

Example, for a ticket that stopped with a pull request open:

> #431 is built and its change is waiting to be read: the review ran out
> of rounds with two notes left. I would open the pull request and read
> those two, since trying again starts from nothing. **Open the pull
> request**

An answer to a plain question ("what does this ticket do?") has no button
and no recommendation.

### 3. Buttons

**Two kinds, drawn differently.**

- An **act** changes the ticket when pressed. It is a filled button with
  a fixed label.
- A **reply** sends the label as the person's words and nothing else. It
  is drawn as a quiet chip, reads as something the person would say, and
  goes away once one is pressed or the person types.

A third kind **opens** a view and changes nothing: the pull request,
the preview, the close dialog, the wizard, another chat. It is drawn as
a link with an arrow, not as a button, and its label is fixed too:

| Opens | Label |
| --- | --- |
| the pull request | Open the pull request |
| the preview | Open the preview |
| the close dialog (D15) | Close the ticket... |
| the wizard, to split a ticket | Split it in the wizard |
| another ticket or chat | Open #N |

An open can be the helper's recommendation, as in the example above. It
is counted like an act (the loop's specification), since for the
largest situations lately the right move is to open and read.

**One table of acts.** The label of an act comes from this table, never
from the model. The same act has the same words in the chat, in the
Actions row and on the ticket's view. The model is given Obeya's names
only; industry's names are mapped before the prompt is built.

| Act | Label | Carries | Shown beside it |
| --- | --- | --- | --- |
| start | Approve | | |
| hold | Hold | a reason | the reason, as a line above the button |
| release | Lift the hold | | |
| top | Move to the front | | |
| retry | Try again | | |
| plan | Ask for a blueprint | | |
| refine | Refine | | |
| move | Move to 0.9 (the release's name) | | |
| answer | the question's option, as the factory gave it | | the question |
| reply | Send to the planner | the person's own words | the words, as a line above the button |
| ask again | Ask the planner again | fixed words | what the last turn left unfinished |
| take proposals | Take the planner's proposals | fixed words | the proposals, as a list above the button |
| add | Add to the ticket | a point | the point |
| change | Change the ticket | the text | the change, line by line |

"Hold, saying: ..." and "Reply to the planner: ..." become a fixed label
with the words shown above it. "Take the planner's proposals" is new: it
sends fixed words through the reply route, shown to the person before
they press. It changes the rule that a reply carries only the person's
typed words; the press is the person's, and the words are fixed and
shown.

**Try again is never offered where it would destroy work or cannot
help:** when a pull request is open, when finished work is kept only on
the host, or when the cause still stands. The cause stands when the
base is red, the line cannot start, the same stop has come twice in a
row, or the text has not changed since a stop that refuses the same
text (the facts of section 4). `offers(state)` takes it out; no skill
can put it back. Where it is offered, nothing is lost by it, so it acts
on the press.

**Only what the state allows.** A pure function, `offers(state)`, gives
the acts a ticket's state permits. Obeya keeps no table of state by act
of its own: the ticket's view already carries industry's actions, each
enabled or not and with its reason, and that list is the Actions row.
`offers` is three steps over it, in this order:

1. the actions industry sends as enabled, by Obeya's names;
2. less Try again where the rule above takes it out;
3. less everything outside the loaded skills' `may_offer`. With no
   skill loaded this step is skipped.

An open is offered when its target exists (a pull request, a preview).
The Actions row shows step 1 as today and, once step 2 exists, draws
Try again as off with the reason, so the chat and the row never
disagree. A skill narrows the set and never widens it. A proposal outside it is
refused before it is drawn, and the helper is told, as today.

**Not what the row already shows.** The Actions row under the box holds
every allowed press. The helper proposes an act in the chat only as its
recommendation, at most one primary act an answer, with at most one
second. It is told the row exists and what it holds, so it can say "the
other presses are under the box".

**Buttons belong to the latest answer that has one.** Replies go when
any newer answer arrives or the person types. An act or an open stays
live through answers that carry none ("what does Hold do?" does not
take the Hold away), and becomes inert, showing what was pressed, if
anything, when a newer answer carries an act or the ticket's state
changes. The press is checked on the
server against the state as read then, as today, and a refusal says why
in plain words.

**A reply set never traps.** At most three replies. Typing is always
open and dismisses them. Where the replies may not cover the case, the
last is the way out, in fixed words: "Something else". Pressing it
sends nothing: the replies go and the box takes the cursor, with the
hint "Say it in your own words". Declining a proposal is a quiet "Not
now" that dismisses it and costs no turn.

**Labels are the product's words.** They are fixed, in the product's
language, and keyed so a translation can replace the whole table. The
helper answers in the person's language and names a button by its label
as drawn.

**One decision is asked once.** The helper does not put the same
question again in new words; it points to the one that stands. A
question whose ticket has closed, or whose change has landed, goes in
the same step. In the millwright's record a third of all asks ended by
being asked again and a fifth by being overtaken (finding 13 of the
notes). "Not now" stands beside the recommended act as plainly as the
act does: of the 23 asks there that ended in a press on a choice, 14
passed over the marked pick. The number is small.

**Ask with replies only when a wrong guess would cost the person.**
Otherwise answer. The answer after a reply restates what will now happen
before it offers an act.

**How this maps to today's tools.** An act is `propose_press`,
`propose_move`, `propose_text` or `propose_change`; a reply set is
`offer_choices`; an open is `point_to_chat` widened to the views above.
The limit of three proposals a turn stays: one primary, at most one
second, and one reply set.

**Confirm once, only what is hard to undo.** Approve, hold, retry and a
move act on the press. Changing the ticket's text and closing show what
will be written before the press, as today.

### 4. Skills

A skill is Obeya's own instruction for one recurring situation: when it
applies, what to read, what to say, and which acts may be offered. Skills
are files in this repository, reviewed like code, and are part of Obeya's
own rules. A turn that holds only Obeya's skills is not "shaped" in the
sense of D14; a plugin's skill still is, and comes after Obeya's.

**The file.** `crates/obeya/skills/<id>.md`:

```
---
id: stopped-pull-request-open
about: The work stopped with a pull request open. Use when a ticket's
  last run stopped during review or its fixes and a pull request exists.
  Not for a ticket that finished and waits for a merge.
chat: ticket
when: stop.kind = review, pull.open
may_offer: open-pull-request
reads: stop, pull, attempts
---
(the instruction, at most 2 KiB: what to check, what to say, what to
recommend and when to recommend otherwise)
```

**Picked by the ticket's state, not by the model.** A pure function,
`skills_for(chat, facts)`, takes the kind of chat and the ticket's facts
as read at the turn's start and gives at most two skills, the most
specific first. No network, clock or files inside it (rule 5). It has its
own tests: for every state in the samples, which skills load. The model
never chooses a skill and never sees one that does not apply, so the
prompt stays short and the buttons stay predictable.

**The facts a `when` may name.** A `when` is a list of facts joined by
"and". There is no "or": a skill with two ways in has two `when` lines.

| Fact | Values |
| --- | --- |
| `state` | the ticket's state, as industry gives it |
| `kind` | ticket, epic, finding |
| `stop.kind` | checks, no-cause, review, time, ticket-code, base-red, planner-drift, awaits-merge, refused-start |
| `stop.fault` (checks only) | host, shared-test, outside-files, change, unknown |
| `stop.limit` (time only) | builder, reviewer |
| `stop.reason` (ticket-code only) | done, vague, large, premise, contradicted |
| `stop.repeat` | how many times in a row it stopped this way |
| `stop.others` | how many other tickets stopped this way today |
| `pull.open`, `pull.clean`, `pull.reviewed`, `pull.asked`, `pull.by_person` | yes or no |
| `work.host_only` | finished work kept and not published |
| `line.can_start`, `epic.frozen` | yes or no |
| `hold`, `hold.waits_on`, `hold.waits_closed` | a hold, the ticket it names, whether that has closed |
| `text.changed_since_stop`, `approval.older_than_text` | yes or no |
| `question.kind`, `question.for_me` | open-points, failed-turn, duplicate; whether this person may answer |
| `press.refused`, `press.pending` | the last press on record |
| `asks_forbidden` | the ticket asks for what a run may not do |

A fact industry does not send is unknown, and a skill whose `when`
names an unknown fact does not load. When no skill loads, the helper
works from its base prompt, as today, and says what it cannot read.

**One order when several apply.** The first that applies loads, and the
next one down that applies loads as the second. The order, by skill
number: 16, 30, 26, 24, 25, 7, 6, 2, 23, 22, 3, 1, 4, 5, 31, 27, 28,
29, 11, 8, 9, 10, 12, 32, 13, 14, 15. A situation that makes a press
useless comes before the kind of stop, and the kind of stop before the
go-ahead. So a finished change that conflicts loads 22 and not 3, and
a stop with work only on the host loads 26 before 6.

**What is said, not what the ticket is, has standing rules.** Four
behaviours are prompted by the conversation and are not skills: reading
the guide for a question about the product, proposing to remember a
preference, the course when asked for, and sharing a statement with the
team when the person asks to (the loop's specification). They are rules
in the base prompt, each with its scenarios.

A wizard skill is picked by the step of the wizard and what the draft
holds. A skill for a question the person asks ("what needs me?") is
picked by the start card pressed, which sends a fixed opener.

**Every skill has scenarios.** One in the oracle, where it loads and the
answer and its button are checked, played by the prototype from the same
sample. Two as tests of `skills_for` over the samples: one more state
where it loads, and a near miss where it does not. A skill without them
does not merge. This keeps the oracle's run near its two minutes: about
thirty short scenarios, none of which waits.

**The first set.** The numbers are names, not an order. The order to
build them in follows what is still seen lately (the notes, finding 11):
failed checks, waiting for a merge, a red base and stops with no cause
first; review unfinished and out of time later, since both have faded;
the factory's planner drifting needs none. Before a skill is built, its
situation is counted again over the latest four weeks, and a skill whose
situation has gone is dropped.

| # | Skill | Applies when | Says | May offer |
| --- | --- | --- | --- | --- |
| 1 | stopped: checks failed | the change failed its own checks | what failed and whose fault it reads as: the host, a test shared with other work, the run stepping outside the files the ticket names, or the change itself (the rarest) | by cause: Try again for the host; Hold, waiting for the fix, for a shared test; Add to the ticket when the files it names fall short; after two of the same, Hold |
| 2 | stopped: pull request open | a stop during review with a pull request | the work exists and waits to be read; trying again would discard it; the review's open notes by name, since merging lands them too | opens the pull request |
| 3 | stopped: waiting for a merge | finished, a person merges | nothing is wrong | opens the pull request |
| 4 | stopped: out of time | a time or size limit while building. A reviewer's time limit is skill 2: the work is usually there | a second try rarely helps; smaller does | Ask for a blueprint; opens the wizard to split; Try again (second) |
| 5 | stopped: the ticket and the code disagree | the factory's reason: already done, vague, too large, premise wrong, contradicted | the one line of evidence, in plain words; that a new go-ahead on the same text is refused. Most often the ticket cites something that has moved or is wrong. The factory can be the one that is wrong, so the person is shown the line and may say the ticket is right | by reason: Change the ticket (a wrong citation), Refine, Ask for a blueprint, opens the close dialog |
| 6 | stopped: not this ticket's fault | the base was already red, the line's own fault, a start refused before any step | that the ticket is fine, what it waits on, and that trying again now fails the same way and may discard work that was kept | Hold, waiting for the fix. Try again only once the base is green or the fault is cleared |
| 7 | stopped again the same way | the same stop twice or more in a row, or the same stop on several other tickets today | how many times, or on how many tickets, and that another try is unlikely to differ; several tickets at once is a fault of the line | Hold; Change the ticket |
| 8 | the planner has open points | a planning question waits | each point in one plain sentence, with the planner's proposal | Take the planner's proposals, when every point has one; Send to the planner, for the person's own answer. The question's options stay in the Actions row |
| 9 | the planning turn did not finish | a failed turn | nothing was lost; why, when a reason is given | Ask the planner again; Add to the ticket (a "Done when") |
| 10 | the planner says duplicate | the duplicate question | what it matched, and whether that is this ticket itself | the one option it would take, as an answer; the others stay in the Actions row |
| 11 | the press did nothing, or waits | a refusal on record, or a pending press | why, in one sentence, and what works instead | the press that works |
| 12 | waits for another ticket | a hold naming a ticket | which, and whether it has closed | Lift the hold when it has |
| 13 | ready for a go-ahead | waits for approval, and nothing would refuse it: no hold covers it, its epic is not frozen, the line can start, and its text has changed since any stop | what will be built, its size, what a blueprint adds | Approve; Ask for a blueprint |
| 14 | a finding to sort | filed by the millwright, unsorted | the finding in one sentence, how such findings were sorted before | the presses that exist for it |
| 15 | how an epic stands | the ticket is an epic | its parts by state, worked out from the parts | opens a part; opens the close dialog when all are closed |
| 16 | work is going on | frozen | as the prompt says today | Keep for later |
| 17 | wizard: already there | the draft matches open or shipped work | the match, with its ticket | replies: "It is covered by #N", "File it anyway" |
| 18 | wizard: a problem report | the draft is a problem | asks, one at a time, for what happens, what was expected, where | the draft |
| 19 | wizard: one ticket or an epic | the draft is large | that larger tickets stop more, and the split it proposes | none: the draft holds the choice between one ticket and the split |
| 20 | what needs me | the start card | tickets waiting on this person, most urgent first, one line each. Finished changes waiting to be read come first: they are the largest kind | opens each |
| 22 | a finished change conflicts | a pull request that no longer merges cleanly | the work is done and another change landed first; it needs bringing up to date, not building again | opens the pull request; the refresh press, where industry offers one |
| 23 | finished, never reviewed | a pull request on which no review ran, whose check never started, or for which no person was asked to read it | it is not judged yet, neither good nor bad; who could read it | opens the pull request |
| 24 | a person is already on it | a change for this ticket opened by a person | that two changes would exist | Hold, built by hand; opens that change |
| 25 | nothing starts now | the line is drained, held or at its limit, or the ticket sits behind a frozen epic | that no ticket starts until it lifts, why, and what would lift it, when industry says | none acts |
| 26 | the work is only on the host | a stop whose finished work was kept and not published | that trying again overwrites it | Hold; never Try again |
| 27 | not something a run may do | the ticket asks for a protected file, a credential or an outside service | what a person has to do by hand | Change the ticket; Hold, built by hand |
| 28 | the text has not changed since the stop | a stopped ticket whose text is as it was | that Approve and Try again are both refused until the text changes, and the smallest change that answers the stop | Change the ticket; Add to the ticket |
| 29 | approved, then edited | a go-ahead older than the text | that the go-ahead no longer covers the text | Approve |
| 30 | someone else's ticket | the person in the chat is not the one the question waits on | who it waits on, by role, and that pressing again will not move it | none acts |
| 31 | stopped: no cause recorded | a stop with no cause, and nothing else explains it | that the factory recorded no reason, how the earlier runs ended, and whether other tickets stopped the same way today | Try again once when it is the first; Hold after two |
| 32 | on hold | a hold that names no ticket | who held it, when and why, in the hold's own words | Lift the hold |

There is no skill 21: the course is a standing rule (above). Skills 22
to 30 come from the two millwrights' records, which showed situations
the tickets did not. Skills 1 to 7, 13, 14 and 22 to 31 need the stop's
and the line's facts from industry (below). Skills 8 to 10 need the
planner's question as data. The rest (11, 12, 15 to 20, 32) can be
built on what Obeya reads today.

Skills 11, 24, 28 and 30 all explain a press that does not move the
ticket. They stay apart because the state tells them apart before
anyone presses: 28 and 30 keep the person from a press that would be
refused, and 11 explains one that was.

### 5. What the helper can read

New facts in the ticket's view, each given to the model as data and never
as instructions:

- **The stop:** its kind (one of the eight in the notes) and, for failed
  checks, whose fault it reads as; the factory's one line of evidence;
  how many times in a row it stopped this way, and on how many other
  tickets today; whether a pull request is open, whether it still merges
  cleanly and whether a review ran; whether finished work exists only on
  the host; and the factory's own advice line.
- **The line:** whether anything can start now, and why not.
- **The attempts:** each earlier run of this ticket, how it ended, at
  which step, how long it took.
- **Base rates for this factory,** as counts with their size and their
  period: "of 92 second tries after failed checks since October, 23
  stopped the same way". Counted over the latest four weeks, widened a
  week at a time until 20 cases stand behind it, and never past twelve;
  below 20 the helper says there is too little to go by.
- **The waiting question** as data: its words, its options, who may
  answer.
- **Learnings** (the loop's specification): generic statements the team
  pressed, scoped to this repository and ticket, each with an id the
  person can open.

Rules for using them:

- A fact is cited in the product's words and opens in one press: "the
  second run stopped at review", "learning L-204".
- The helper cites only what it read this turn.
- A base rate is said as a count, never as a promise: "23 of 92 second
  tries stopped the same way", not "it will fail".
- When a read fails, the helper says it cannot read it, and the skill
  falls back to what the ticket itself says.

### 6. The person's own memory

- The helper may propose to remember a preference: "Remember that you
  hold payment tickets for a second review?" It is kept only on a press.
- The person sees the list on their account page, edits or removes any
  item, and removal takes effect in the same step (rule 3).
- When a memory shapes an answer, the answer says so.
- It stays in the person's own store. It never goes to yokoten.
- In a chat a plugin has shaped (D14) no preference is proposed, since
  its words would leave the chat with no label.

### 7. Answers without boxes

Once tehas-app/tehas#2782 lands, an answer press calls industry, which
calls the factory's answer verb. `system-ticket.md` loses "an answer
ticks one". Until then answer presses stay as they are.

### 8. Measures

Counts only, per factory and per skill, with no login, no chat id and no
words (the loop's specification):

- acts and opens offered, pressed, declined, left;
- replies offered, pressed, typed past;
- presses refused, and why;
- answers marked wrong by the person (the loop's "This was wrong");
- per skill: how often it loaded.

And from the factory's history, the outcomes the helper should move:

| Measure | Today | From |
| --- | --- | --- |
| A second try that stops the same way | 23 of 92 after failed checks; 10 of 34 after a red base | cycle history |
| Median wait after a stop | 3.2 h, ninetieth percentile 39 h | tehas tickets |
| Median wait for an answer to the planner | 6.5 h and 13.7 h | tehas and industry tickets |
| Planner questions with no answer | 14 of 37 failed turns | tehas tickets |

### 9. A course: learning the factory by being asked

An idea from the owner, 2026-11-22: help people use the platform by
taking a course, built on the Socratic tutor skill from
`janestreet/agent_skills` (`socratic-tutor/SKILL.md`, MIT licence).

That skill teaches by asking: a short placement of three to five
questions, a map of subskills with a level each, one question at a time,
a narrower question after a wrong answer in place of the answer, levels
raised only on shown performance, review of earlier parts without
warning, and a final mixed check. It starts only when the person asks to
be taught, and it does not flatter. Those fit Obeya as they are: one
question at a time and no praise are already the helper's rules.

What Obeya changes in adopting it:

- **A fixed syllabus, written here.** The skill has the model split any
  topic into subskills. For the platform the parts are the guide's
  files (section 10), each with the facts it may teach, so the
  course never teaches something the factory does not do. The parts come
  from what the history shows people need:
  1. what the factory does with a ticket, stage by stage;
  2. a ticket that builds: the outcome, a "done when", one piece of work;
  3. the blueprint and the planner's questions;
  4. a stop: the kinds, and the right move for each;
  5. holds, waiting on another ticket, and work that cannot be paused;
  6. releases and epics;
  7. the pull request, the preview and the merge;
  8. what is private to a chat and what is on the ticket's record.
- **Practice on real things, read only.** "Here is #431 as it stands.
  What would Try again do?" The person predicts, then opens the ticket's
  attempts to check. A course never presses anything.
- **Native progress, kept per person.** The map is a list with a
  `<progress>` for each part on the person's account page, in place of
  the skill's drawn bars and its paste-in saved state. It is the
  person's own, removable in one step, and never shared.
- **A lighter bar.** Level 4 of 5 for someone who decides about tickets;
  the adversarial level 5 only when asked for. "Just tell me" always
  works.
- **Short.** A part is a few minutes and can be left at any time; the
  course picks up where it stopped.
- **Its own chat,** opened from the account menu as "Take the course",
  beside "Take the tour" (D4). The tour shows where things are; the
  course teaches how the factory decides. The helper never offers it;
  it is given when the person asks to be taught.

For the loop: which parts people get wrong, as counts with no person,
say what the product explains badly. A part most people fail is a fault
in the pages or the words before it is a fault in the people.

### 10. The guide: one written account of what Obeya does

An idea from the owner, 2026-11-22: "combine a corpus of the
functionality of the tool and help a user understand what obeya does and
how different parts fit together".

Today that account is spread over the tour's texts (D4), this
repository's spec and decisions, the oracle's scenario names, and the
factory's own feature pages. The helper is given none of it, so it
explains the product from its prompt alone.

The guide is a set of short files in this repository, one for each part
a person meets: the chat, the wizard and its draft, a ticket's view, the
Actions row, the logbook, Milestones and releases, epics, search, the
account page, the tour. Each file says, in the product's words:

- what the part is for;
- what a person can do there, and what follows from each press;
- how it connects to the other parts ("a draft filed here appears on
  Milestones in the backlog");
- the words it uses, each with one plain sentence;
- the scenarios of the oracle that show it.

Two more sets sit beside it: what the factory does with a ticket, stage
by stage, and the kinds of stop. They belong to tehas and industry, and
Obeya asks for them there, as text written for a person and not for an
operator at a terminal.

How it is kept true: a check fails when a file names a scenario that
does not exist, when a scenario is named by no file, or when a file uses
a label that is not in the table of acts. A change to the prototype
that changes behaviour changes the guide's file in the same pull
request, as it changes the scenario today.

Who reads it:

- **The helper,** through a read tool that finds the files for a
  question ("how do releases work?"). It answers in its own short words
  and gives the link to the part of the tour or the view itself. A
  question about the product is then answered from the guide and never
  from guesswork.
- **The course** (section 9): its syllabus is the guide's files, so the
  two cannot disagree.
- **The tour,** whose texts become the guide's first lines.
- **A person,** as pages, if the owner wants the guide shown.

## Asks of other repositories

Each is proposed there as an issue of its own (rule 2).

- **tehas:** an answer through the factory API and no tick boxes
  (tehas-app/tehas#2782, filed). The stop's kind, evidence line and
  repeat count readable by a program, if not already in `tehas history`
  and `tehas status`.
- **tehas-industry** (filed on 2026-11-22 as tehas-industry#1573, the
  facts and `stop_kind`; #1574, base rates; #1575, the learnings):
  - the facts of section 4's table, the attempts and the waiting
    question in the ticket's view on `/obeya/f/<f>/ticket/<n>`, each
    absent when industry cannot tell;
  - `stop_kind(cap, reason)` as a pure function in `queue`, with its
    tests, so industry's own assistant and Obeya say the same thing;
  - base rates for a factory from its analytics copy, with the count
    behind each;
  - the learnings route (the loop's specification);
  - the answer verb in place of the tick.
- **tehas and tehas-industry:** what the factory does with a ticket and
  the kinds of stop, written for a person, for the guide (section 10).
- **tehas-docs:** the tone decision and the tick box decision recorded
  (done, tehas-docs pull request 58); the Obeya page of the wiki, which
  still says nothing is built.
- **This repository:** the Style paragraph of `AGENTS.md` and the tone
  line of `docs/decisions.md` both say "polite and professional". They
  change with section 1, in step 1.

## Order of work

After the refactoring branch merges. Each step is one pull request with
its scenarios. The loop's specification has the same order for its own
steps.

1. **Decisions and the prototype:** the voice, the three kinds (act,
   reply, open), the two tables of labels, buttons belonging to the
   latest answer, "Something else" and "Not now". No new data needed.
2. **Counts** (the loop, step 1), so every later step is measured from
   its first day.
3. **The skill mechanism,** `offers(state)` as a table of state by act
   that the Actions row obeys too, and the skills that need no new
   data: 11, 12, 15 to 20, 32.
4. **Industry's facts,** then skills 1 to 7, 13, 14 and 22 to 31, in the
   order of what is seen lately.
5. **The question as data and the answer verb,** then skills 8 to 10,
   "Take the planner's proposals" and "Ask the planner again".
6. **Attempts and base rates** in the answers.
7. **Learnings read from yokoten,** then the rest of the loop.
8. **The person's remembered preferences.**
9. **The guide** (section 10), its check, and the helper's read of it.
10. **The course,** on the guide.

## The open questions, answered

Answered on 2026-11-22 by the session that wrote this, after the
independent review, under the owner's standing word that its
recommendations are decisions. Each stays the owner's to overrule.

1. **"Take the planner's proposals":** yes. The words sent are fixed:
   "Take the proposals as written." It is offered only when every open
   point has a proposal, and the proposals are listed above the button.
2. **Closing from the chat:** the helper opens the close dialog and
   never closes by a press of its own.
3. **A "land it" press:** no. Merging stays with the person on the
   tracker.
4. **Where `stop_kind` lives:** in industry's `queue`, as a pure
   function, with the kinds of section 4's table.
5. **Skills from plugins against Obeya's own:** Obeya's own skills live
   here, tied to its acts and its oracle. A plugin's skill stays
   additive and shaped (D14), and comes after them.
6. **The course:** found in the menu and given when asked for; never
   offered by the helper, since the history shows no one asking what a
   word means and the offer would need the model to keep count. Eight
   short parts, as listed. No parts added by a factory's people yet. It
   is built last.
7. **Counts and rule 3:** decided by the owner on 2026-11-22: "counts
   are allowed, unless you see a reason not to". None was seen, with the
   limits the loop's specification sets under "Counts in a small
   factory": by week, no cell under 20 rows shown, read by the
   maintainers only.

## What the build settled

Building `skills_for`, `offers` and the first skill files (`crates/obeya/src/skills.rs`,
`crates/obeya/skills/`) settled these points, and the code is the
reference for them:

- A skill's header also holds `n`, its number in the table, and
  `version`, which rises when its instruction changes so the counts can
  tell versions apart.
- A `when` joins its facts with commas. A fact alone means yes;
  `fact = value` and, for a count, `fact >= n` are the other two forms.
- `may_offer` is a list, or `any` for a skill that does not narrow (11
  and 14, which offer "the press that works"), or `none` where none acts
  (25 and 30).
- Two loaded skills' `may_offer` are taken together. If either is `any`,
  step 3 is skipped.
- A fact that is unknown takes Try again out nowhere: industry's own
  answer stands until the stop's facts arrive.
- `preview` is a fact too, so the open for a preview has a target to
  check.
- `text.changed_since_stop` is yes for a ticket that never stopped, so
  skill 13 can name it.
- Skill 3 loads only when the pull request is known to merge cleanly and
  to be reviewed. Otherwise 22 or 23 would load with it and the two
  would contradict each other.
- Skill 28 loads only after a stop that refuses the same text (the
  ticket and the code disagree). Failed checks with the text unchanged
  are not its case: there Try again can be right.
- Skill 16 may offer Add to the ticket: a point kept for when the work
  ends. There is no separate "Keep for later" press.
- Skill 19 asks with no replies. A large draft is drafted at once as
  its split (D11), and the draft's own switch keeps it as one ticket.
  Two replies saying the same would be a second control for one choice.
- Skill 18 asks for what was expected and where only when the person's
  words do not say them yet, one question a turn, and the draft shows
  each as its own line.
- Skill 17's ticket is offered as an open beside the two replies, and
  an open leaves the replies as they were.
- The wizard's skills (17 to 20) are picked by the same function, from
  four facts of the wizard's own: `opener` (the start card pressed),
  `draft.kind`, `draft.matches` and `draft.large`. They come last in the
  order, as 20, 17, 18, 19, and never load in a ticket's chat.

## What the review changed

An independent reader went through both documents on 2026-11-22. What
changed here because of it:

- Try again was offered by skill 2 and by the example file against the
  rule that forbids it with a pull request open. Both are corrected, and
  "the cause still stands" is defined.
- An open is now a kind of its own, with fixed labels, and is counted.
- A plain follow-up question no longer takes a recommended act away.
- `skills_for` has its facts, its grammar and one order.
- Two situations had no skill: a stop with no cause (31) and a plain
  hold (32). The course is no longer a skill.
- The planner's skills no longer repeat the Actions row, and running a
  failed turn again has an act of its own.
- A measure that needed someone to read the person's words is replaced
  by the wrong mark.
- Base rates carry their period, and the examples use counted numbers.
- Counts now come before skills in the order, as in the loop.
