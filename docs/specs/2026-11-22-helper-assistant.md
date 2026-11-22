# The helper as an assistant: skills, answer buttons and what it knows

Status: draft, 2026-11-22. Nothing here is built. The evidence is in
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
3. **The button,** named in the sentence by its label, with what happens
   after the press.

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

A third thing is not a button of the chat: a link that **opens** a view
(the pull request, the preview, the close dialog, another chat).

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
| take proposals | Take the planner's proposals | fixed words | the proposals, as a list above the button |
| add | Add to the ticket | a point | the point |
| change | Change the ticket | the text | the change, line by line |

"Hold, saying: ..." and "Reply to the planner: ..." become a fixed label
with the words shown above it. "Take the planner's proposals" is new: it
sends fixed words through the reply route, shown to the person before
they press. It changes the rule that a reply carries only the person's
typed words; the press is the person's, and the words are fixed and
shown.

**Try again is never offered where it would destroy work:** when a pull
request is open, when finished work is kept only on the host, or when
the cause still stands. `offers(state)` takes it out; no skill can put
it back.

**Only what the state allows.** A pure function, `offers(state)`, gives
the acts a ticket's state permits, from industry's allowed presses. A
skill narrows that set and never widens it. A proposal outside it is
refused before it is drawn, and the helper is told, as today.

**Not what the row already shows.** The Actions row under the box holds
every allowed press. The helper proposes an act in the chat only as its
recommendation, at most one primary act an answer, with at most one
second. It is told the row exists and what it holds, so it can say "the
other presses are under the box".

**Buttons belong to the latest answer.** When a newer answer arrives, or
the ticket's state changes, earlier replies go, and earlier acts become
inert and show what was pressed, if anything. The press is checked on the
server against the state as read then, as today, and a refusal says why
in plain words.

**A reply set never traps.** At most three replies. Typing is always
open and dismisses them. Where the replies may not cover the case, the
last is the way out, in fixed words: "Something else". Declining a
proposal is a quiet "Not now" that dismisses it and costs no turn.

**One decision is asked once.** The helper does not put the same
question again in new words; it points to the one that stands. A
question whose ticket has closed, or whose change has landed, goes in
the same step. In the millwright's record a third of all asks ended by
being asked again and a fifth by being overtaken (finding 13 of the
notes). "Not now" stands beside the recommended act as plainly as the
act does: where people pressed a choice there, they passed over the
marked pick more often than they took it.

**Ask with replies only when a wrong guess would cost the person.**
Otherwise answer. The answer after a reply restates what will now happen
before it offers an act.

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
may_offer: open-pull-request, retry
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

A wizard skill is picked by the step of the wizard and what the draft
holds. A skill for a question the person asks ("what needs me?") is
picked by the start card pressed, which sends a fixed opener.

**Every skill has scenarios.** At least three in the oracle: two where it
loads and behaves, one near miss where it does not load. The prototype
plays the same samples. A skill without them does not merge.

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
| 2 | stopped: pull request open | a stop during review with a pull request | the work exists and waits to be read; trying again discards it; the review's open notes by name, since merging lands them too | opens the pull request; Try again (second) |
| 3 | stopped: waiting for a merge | finished, a person merges | nothing is wrong | opens the pull request |
| 4 | stopped: out of time | a time or size limit while building. A reviewer's time limit is skill 2: the work is usually there | a second try rarely helps; smaller does | Ask for a blueprint; opens the wizard to split; Try again (second) |
| 5 | stopped: the ticket and the code disagree | the factory's reason: already done, vague, too large, premise wrong, contradicted | the one line of evidence, in plain words; that a new go-ahead on the same text is refused. Most often the ticket cites something that has moved or is wrong. The factory can be the one that is wrong, so the person is shown the line and may say the ticket is right | by reason: Change the ticket (a wrong citation), Refine, Ask for a blueprint, opens the close dialog |
| 6 | stopped: not this ticket's fault | the base was already red, the line's own fault, a start refused before any step | that the ticket is fine, what it waits on, and that trying again now fails the same way and may discard work that was kept | Hold, waiting for the fix. Try again only once the base is green or the fault is cleared |
| 7 | stopped again the same way | the same stop twice or more in a row, or the same stop on several other tickets today | how many times, or on how many tickets, and that another try is unlikely to differ; several tickets at once is a fault of the line | Hold; Change the ticket |
| 8 | the planner has open points | a planning question waits | each point in one plain sentence, with the planner's proposal | Take the planner's proposals; a reply for one point; the question's own options |
| 9 | the planning turn did not finish | a failed turn | nothing was lost; why, when a reason is given | Send to the planner (run it again); Add to the ticket (a "Done when") |
| 10 | the planner says duplicate | the duplicate question | what it matched, and whether that is this ticket itself | the question's options |
| 11 | the press did nothing, or waits | a refusal on record, or a pending press | why, in one sentence, and what works instead | the press that works |
| 12 | waits for another ticket | a hold naming a ticket | which, and whether it has closed | Lift the hold when it has |
| 13 | ready for a go-ahead | waits for approval, and nothing would refuse it: no hold covers it, its epic is not frozen, the line can start, and its text has changed since any stop | what will be built, its size, what a blueprint adds | Approve; Ask for a blueprint |
| 14 | a finding to sort | filed by the millwright, unsorted | the finding in one sentence, how such findings were sorted before | the presses that exist for it |
| 15 | how an epic stands | the ticket is an epic | its parts by state, worked out from the parts | opens a part; opens the close dialog when all are closed |
| 16 | work is going on | frozen | as the prompt says today | Keep for later |
| 17 | wizard: already there | the draft matches open or shipped work | the match, with its ticket | replies: "It is covered by #N", "File it anyway" |
| 18 | wizard: a problem report | the draft is a problem | asks, one at a time, for what happens, what was expected, where | the draft |
| 19 | wizard: one ticket or an epic | the draft is large | that larger tickets stop more, and the split it proposes | replies: "One ticket", "An epic of N parts" |
| 20 | what needs me | the start card | tickets waiting on this person, most urgent first, one line each. Finished changes waiting to be read come first: they are the largest kind | opens each |
| 22 | a finished change conflicts | a pull request that no longer merges cleanly | the work is done and another change landed first; it needs bringing up to date, not building again | opens the pull request; the refresh press, where industry offers one |
| 23 | finished, never reviewed | a pull request on which no review ran, whose check never started, or for which no person was asked to read it | it is not judged yet, neither good nor bad; who could read it | opens the pull request |
| 24 | a person is already on it | a change for this ticket opened by a person | that two changes would exist | Hold, built by hand; opens that change |
| 25 | nothing starts now | the line is drained, held or at its limit, or the ticket sits behind a frozen epic | that no ticket starts until it lifts, why, and what would lift it, when industry says | none acts |
| 26 | the work is only on the host | a stop whose finished work was kept and not published | that trying again overwrites it | Hold; never Try again |
| 28 | the text has not changed since the stop | a stopped ticket whose text is as it was | that Approve and Try again are both refused until the text changes, and the smallest change that answers the stop | Change the ticket; Add to the ticket |
| 29 | approved, then edited | a go-ahead older than the text | that the go-ahead no longer covers the text | Approve |
| 30 | someone else's ticket | the person in the chat is not the one the question waits on | who it waits on, by role, and that pressing again will not move it | none acts |
| 27 | not something a run may do | the ticket asks for a protected file, a credential or an outside service | what a person has to do by hand | Change the ticket; Hold, built by hand |
| 21 | the course | the person asked to be taught | section 9 | none acts |

Skill 21 is the course. Skills 22 to 30 come from the two millwrights'
records, which showed situations the tickets did not. Skills 1 to 7 and
22 to 30 need the stop's facts from industry (below). Skills 8 to 10
need the planner's question as data. The rest can be built on what Obeya
reads today.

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
- **Base rates for this factory,** as counts with their size: "of 37
  stops of this kind, 20 were tried again and 1 ended in a merge". Given
  only when at least 20 cases stand behind it; below that the helper says
  there is too little to go by.
- **The waiting question** as data: its words, its options, who may
  answer.
- **Learnings** (the loop's specification): generic statements the team
  pressed, scoped to this repository and ticket, each with an id the
  person can open.

Rules for using them:

- A fact is cited in the product's words and opens in one press: "the
  second run stopped at review", "learning L-204".
- The helper cites only what it read this turn.
- A base rate is said as a count, never as a promise: "1 of 19 second
  tries ended well", not "it will fail".
- When a read fails, the helper says it cannot read it, and the skill
  falls back to what the ticket itself says.

### 6. The person's own memory

- The helper may propose to remember a preference: "Remember that you
  hold payment tickets for a second review?" It is kept only on a press.
- The person sees the list on their account page, edits or removes any
  item, and removal takes effect in the same step (rule 3).
- When a memory shapes an answer, the answer says so.
- It stays in the person's own store. It never goes to yokoten.

### 7. Answers without boxes

Once tehas-app/tehas#2782 lands, an answer press calls industry, which
calls the factory's answer verb. `system-ticket.md` loses "an answer
ticks one". Until then answer presses stay as they are.

### 8. Measures

Counts only, per factory and per skill, with no login, no chat id and no
words (the loop's specification):

- acts offered, pressed, declined, left;
- replies offered, pressed, typed past;
- presses refused, and why;
- turns where the person typed a correction right after an answer;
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
  course teaches how the factory decides. The helper offers the course
  at most once, when a person has asked what a word means twice, and not
  again once passed over.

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
- **tehas-industry:**
  - the stop's facts, the attempts and the waiting question in the
    ticket's view on `/obeya/f/<f>/ticket/<n>`;
  - `stop_kind(cap, reason)` as a pure function in `queue`, with its
    tests, so industry's own assistant and Obeya say the same thing;
  - base rates for a factory from its analytics copy, with the count
    behind each;
  - the learnings route (the loop's specification);
  - the answer verb in place of the tick.
- **tehas and tehas-industry:** what the factory does with a ticket and
  the kinds of stop, written for a person, for the guide (section 10).
- **tehas-docs:** the tone decision and the tick box decision recorded;
  the Obeya page of the wiki, which still says nothing is built.

## Order of work

After the refactoring branch merges. Each step is one pull request with
its scenarios.

1. **Decisions and the prototype:** the voice, the two kinds of button,
   the table of acts, buttons belonging to the latest answer, "Something
   else" and "Not now". No new data needed.
2. **The skill mechanism** and the skills that need no new data: 11 to
   13, 15 to 20.
3. **Counts** (the loop, step 1), so the next steps can be measured.
4. **Industry's stop facts,** then skills 1 to 7 and 22 to 30.
5. **The question as data and the answer verb,** then skills 8 to 10 and
   "Take the planner's proposals".
6. **Attempts and base rates** in the answers.
7. **Learnings read from yokoten,** then the rest of the loop.
8. **The person's remembered preferences.**
9. **The guide** (section 10), its check, and the helper's read of it.
10. **The course,** on the guide.

## Left open

1. **"Take the planner's proposals"** sends fixed words the person did
   not type. Recommended, since it was half of all written answers.
2. **Closing from the chat.** About 60 stops were best answered by
   closing. D15 has the close dialog; the recommendation is that the
   helper opens it and never closes by a press of its own.
3. **A "land it" press** for a pull request that waits. Not recommended:
   merging stays with the person on the tracker.
4. **Where `stop_kind` lives.** Recommended in industry's `queue`, so
   every surface agrees.
5. **Skills from plugins against Obeya's own.** Three homes exist in the
   family's plans (plugins v2, kata, this repository). Recommended:
   Obeya's own skills here, since they are tied to its acts and its
   oracle; a plugin's skill stays additive and shaped.
6. **The course.** How long it should be, whether it is offered or only
   found in the menu, and whether a factory's people may add parts of
   their own (their conventions) to the syllabus.
7. **Whether counts need a decision under rule 3.** They hold no words
   and no person. Recommended: a decision that says so.
