# Mining the millwright's memory for helper skills

Read 2026-11-22, read-only, from `memory.db` in the `workshop` container on koala.
`sqlite3` is installed there, so every query ran in place with `-readonly`. Query
results were held in the scratchpad while I worked and are deleted. Scripts:
`/tmp/claude-1000/-mnt-bulk-work-tehas-obeya/dd899e63-7564-4042-8127-ba9ca2279ffe/scratchpad/mine-scripts/mw_*.py`.

Marks: **[SAW]** counted or read; **[INFER]** my conclusion. All lesson and case
text below is paraphrased. No person is named.

## 0. Five things to know before using any figure here

1. **The millwright almost never acts on a stop. [SAW]** Of 603 cases that carry one
   of the factory's own stop words, the action was "left parked" (with or without an
   ask to the owner) in 519, "asked the owner" in 88 more, and a retry or go-ahead by
   the millwright in 2. An "action versus outcome" table cannot be built from the
   `action` column. What happened next is in the `note` and in later cases on the
   same ticket, and I used those.
2. **Half the cases are not about a ticket. [SAW]** 5,703 of 10,830 cases have
   `issue = 0` (the factory as a whole: disk, reads that fail, idle slots, audits).
   5,127 cases cover 998 tickets.
3. **`signal` is free text. [SAW]** 7,734 distinct signals. Only 603 ticket cases on
   250 tickets carry a recognisable stop word in the signal, cause or evidence.
   Every "kind of stop" figure below stands on those 603.
4. **Cases repeat. [SAW]** The millwright re-records the same stop each pass: 454
   ticket-day groups hold three or more cases. Count tickets, not cases. Case
   outcome "moot" often means "duplicate row" or "superseded by another row", and
   "parked-again" often means "still parked when I closed the row". The per-ticket
   end state (did any later case on the ticket say shipped) is the more honest
   measure and is given for each kind.
5. **`seen` is not a count of sightings. [SAW]** An adopted lesson says so itself:
   the counter steps when a pass calls the script, not when the thing happens. A
   lesson "seen 789 times" was recited 789 times. Treat `seen` as "how often the
   millwright thought it relevant".

One request could not be met: the coordinator later allowed reading the typed
answer text in `asks`. The permission system on this machine refused that query,
so I did not read it and did not work around it. Section 4 is structural only.

## 1. The 63 adopted lessons

Scope: factory 53, global 6, industry 2, trait 2. Created 1 to 21 Nov (20 of them
on 8 Nov). Only 11 carry a review stamp. 28 of 63 are plainly about the
millwright's own scripts. Ten are about a stop on a ticket; two about planning.
One (id 1569) has an empty rule ("--source"), a data fault.

Format: scope, seen. One sentence each.

### A kind of stop (10)

| Scope | Seen | Lesson |
| --- | --- | --- |
| tehas-tehas | 38 | When several runs stop in one shift because the base fails at one test that none of them touch, and the base's own checks are green, it is one fault of the environment: one question to the owner for the batch, and never a restart, since a restart discards the kept work. |
| tehas-tehas | 15 | The same: the red exists only inside the run's container, which only the owner can open, so it is the owner's hand and not a re-send. |
| tehas-tehas | 13 | When the checks fail only on tests outside the change's files, look for an out-of-memory kill and at the earlier attempts first; with a kill present the verdict is unreadable, not the change's fault. |
| tehas-tehas | 3 | When the checks fail on a test the ticket never lists, see whether a running ticket is editing that module: it is a collision with work in progress, and a retry should wait until that settles. |
| tehas-lab | 23 | A long-parked ticket's cause is in its run history, not its labels: if the reviewer was killed at its time limit, the text was never the problem, and rewriting it wastes work and ends the person's approval. |
| tehas-tehas | 10 | A pull request whose only check has sat queued while the same check completed on the default branch was never picked up: call it unjudged, needing a person to re-run it, not green and not red. |
| tehas-tehas | 2 | The same, after about half an hour: name the run and ask the owner to restart that one run. |
| tehas-tehas | 9 | A fresh change that reads as conflicting only in the generated interface files is two changes adding to the same list: one rebase mends it, it is not a stop. |
| tehas-lab | 7 | Read the review's finding text, not its counts: a test whose name claims one rule while it asserts the opposite is worse than a missing test, and "none critical" hides it. |
| tehas-lab | 62 | A hold that names the limit can lift within minutes: read it again before calling it a standing hold or asking anyone to lift it. |

### Planning (2)

| Scope | Seen | Lesson |
| --- | --- | --- |
| tehas-lab | 11 | When a planning turn leaves its decisions in the gap report and not in the criteria, the next run refuses the ticket as vague: read the gap report and take the planner's proposals into the criteria, do not file a ticket per case. |
| global | 6 | A planning turn that fails outright writes nothing, so the ticket looks stalled and not failed; that is the factory's fault, but before running it again check whether the ticket needs something only a person can supply or names no checkable outcome. |

### Go-ahead, holds and the queue (7)

| Scope | Seen | Lesson |
| --- | --- | --- |
| tehas-polyfill | 11 | Once the millwright has edited a ticket, its own go-ahead starts nothing; the start waits on a person, and another edit would void the approval. |
| tehas-tehas | 7 | When the owner says the factory holds until a named piece of work lands, it is a queue rule: reserve every named ticket at once and start nothing outside what the owner names. |
| tehas-tehas | 3 | Under such a hold do not decide from a diff which tickets are exempt; queue nothing and ask. |
| trait shape=platform | 3 | Read how many runs are allowed before anything else: zero allowed means nothing starts however full the queue looks. |
| trait shape=platform | 7 | The factory's own demand counts are not the tracker's ready label; read the label before treating counts as readiness. |
| tehas-industry | 68 | One form of the queue read has failed for its whole life there; read the order from the other form, report the fault, never set the "next" mark by hand. |
| tehas-lab | 29 | A prefix the factory puts on pull request titles (such as a halt marker) is its own hold on the parked set, not a fault of one pull request and not a block on merging. |

### Reading the line's state correctly (14)

| Scope | Seen | Lesson |
| --- | --- | --- |
| tehas-lab | 209 | When one reason for idleness repeats for hours, re-check it from each ticket's own labels: the scheduler says which gate stopped a ticket, not whether it could pass. |
| tehas-industry | 14 | When reporting why the line is idle, name each ticket waited on and read its own state; a "blocked by" link to a closed ticket is a stale link to hand to the owner. |
| tehas-industry | 6 | Before saying what a ticket waits on, read whether it is still open; a row not read is "unread", never "waiting". |
| tehas-industry | 34 | Never report a file path, version or package from memory of a sibling repository. |
| tehas-polyfill | 11 | The board's health warning swaps one cause for another between readings; quote the line as read in the same pass. |
| tehas-lab | 139 | "Zero releases behind" does not mean current; compare the newest with the running release. |
| tehas-tehas | 19 | The "idle poll over budget" warning while runs are live is a busy host, not a new fault. |
| tehas-lab | 99 | Free disk falling fast while runs write is the runs, not an event; act only if it keeps falling after they end. |
| tehas-polyfill | 89 | A recurring red probe on main there is a paging defect in the probe; report again only when the reason differs. |
| industry | 29 | Sibling factories' health pages differ between passes; compare them only within one pass. |
| tehas-polyfill | 99 | Siblings answering "unavailable" is not evidence that only this factory is unreachable. |
| tehas-lab | 11 | When every tracker read is refused for credentials but the factory still answers, the factory is up and the credential is dead: keep reading, hold every write. |
| tehas-polyfill | 9 | When a tracker read is refused for rate limit, run it alone: the refusal names whose allowance is spent, and it was the factory's, not the reader's. |
| tehas-polyfill | 137 | "Bad gateway" on every path including the health page means the factory is down, not that one read path is broken. |

### The millwright's own settings (9)

All tehas-polyfill unless marked; seen 151, 100, 86 (global), 67, 103, 101, 19,
3 (tehas-industry), 123. In one sentence each: a trait word outside the allowed
vocabulary makes every script refuse; work from tracker reads and do not edit the
settings; treat each refused read as its own broken read path; a workaround must
patch the settings file, not the instance file; a missing local settings file there
is not a defect to re-open each pass; one read is closed while the factory is
reached through the proxy; a refusal names a key file by its setting name, which is
not a secret; before filing a finding confirm the backlog is readable, else abandon;
the overlap check can answer nothing and exit clean, which is not a clean comparison.

### The millwright's own memory and reports (14)

Seen 104, 103, 100, 67, 30 (global), 20 (global), 17 (industry), 18, 10, 3 (global),
13, 44, 9, 43. In one sentence each: read waits from the store, not the list
command; write a case's signal from a small fixed vocabulary; reads filter on the
industry name and silently drop rows written under another; the stale-lesson list
returns rows it cannot retire; long prose arguments trip the merge guard, so write
from files; a case outcome can be set once; pending cases written under another
industry name are invisible; the ask deck does not clean itself, so say when an ask
went moot; an ask with no options draws no buttons and cannot be answered;
never answer your own ask, it removes the owner's choice; the seen counter counts
calls, not occurrences; a figure typed and not measured is a false reading; open
the hourly report with what shipped; (one row with no rule text).

### Audits and idle work (4)

tehas-lab 61: the delegated audit worker loops, run each lens yourself.
tehas-tehas 32: spend an idle slot on one read that gets finished and filed.
global 2: four rules for whether an audit row is worth opening.
tehas-tehas 4: never send a reader of that model at a whole large file.

### Other (3)

tehas-polyfill 60 and 23: how to tell whether a local model is "thinking" (from
the request sent, not from a variable). tehas-lab 42: one read mistakes a hex
colour in a ticket's text for a ticket number.

**So what [INFER].** Twelve of 63 are usable by a helper as they stand (the stop
and planning groups), about seven more with rewording (go-ahead and holds). The
rest are the millwright's working habits.

## 2. Candidates and retired lessons

3,774 candidates: 1,036 seen once, 593 twice, 910 seen ten times or more, 245
seen fifty or more. 3,002 link to cases. About 1,325 read as the millwright's own
tooling by keyword; 608 mention a stop, a retry, an approval or a planning turn.

### Top 60 by `seen`, grouped [SAW]

Almost all are reading habits, not ticket knowledge. Outcomes attached to their
linked cases are mostly "moot" and "parked-again", which says the lesson was
recited on standing rows, not that it worked.

| Group | Count in top 60 | What they say, in short | Seen range |
| --- | --- | --- | --- |
| A read the millwright depends on fails or lies (landed-change count, overlap, queue check, stale and stuck lists, reserved check, check rollup) | 19 | The landed-change read exits with an error, never treat it as zero or success; the overlap check's clean exit can mean nothing was compared; a list that prints nothing is "not read" | 152 to 789 |
| Pull request state is a snapshot (mergeable unknown, clean is not green, a 13-second green check is a cached replay and not a gate pass, a gate that skips the root package) | 11 | Re-read every pass; never call a change clean, green or ready from one field | 162 to 376 |
| Disk readings wobble | 6 | A single reading is noise; act on three | 142 to 341 |
| Release landed is not release published | 4 | Read the release object itself | 174 to 317 |
| The owner working by hand (own branches, own changes for tickets the queue lists as loose, a drained line) | 4 | The "unstarted" list is not unstarted work; match open changes to tickets first | 175 to 206 |
| Own memory and reporting (same-pass closes, case list drains, foreign rows, filing claims) | 9 | As in the adopted set | 173 to 472 |
| Audits and patrol | 5 | A reader that invented one finding voids its run; do not start an audit with nowhere to file | 148 to 254 |
| About a stop on a ticket | 2 | "A run ended with a pull request" is not "it landed" (seen 186; linked cases 16 shipped, 26 parked again). Stop the feed after three identical deaths on unrelated tickets, tick no retry, a start that ran no step repeats the same death (seen 170) | |

### Candidates about stops worth lifting [SAW], from the 608

| Seen | Scope | Paraphrase | Outcomes of linked cases |
| --- | --- | --- | --- |
| 170 | tehas-lab | Three identical start deaths on unrelated tickets is a host fault: stop, do not retry | 2 shipped, 2 parked, 5 moot |
| 128 | tehas-lab | Two starts dying in seconds with no step and no cause is under the host, not in either ticket: no retry, no edit | 1 shipped, 3 parked |
| 136 | tehas-lab | Before advising a retry on a ticket parked at the reviewer's time limit, check its two stop marks: with them still on, the fresh run dies at once | 1 shipped, 1 parked, 4 moot |
| 103 | tehas-tehas | When checks fail in old tests that assert a text the change renamed, it is the change not updating its own tests: its own work, not the host | 2 shipped |
| 89 | tehas-tehas | A change with no reviews is "unreviewed", not a stop; the owner lands such changes within minutes; ask once | 9 shipped, 2 parked, 1 moot |
| 71 | tehas-lab | A clean draft with no reviewer is not to be retried, closed or relabelled while its work is in the pull request | 2 shipped, 7 parked, 3 abandoned |
| 56 | tehas-tehas | If the last comment on a planning ticket is the person's own answer and no turn ran since, the answer was not picked up: a fault of the line, not a new decision | 27 moot, 8 parked |
| 51 | tehas-industry | A ticket that names no files limits the run to what its deliverables name; work that must touch another module then fails its checks for stepping outside | 4 shipped, 5 parked, 6 moot |
| 51 | tehas-industry | Seven runs in a day stopped at "rework could not be placed" with one identical cause in the machinery | 8 shipped, 13 parked |
| 50 | tehas-lab | A run that clears its first review round still publishes its pull request; the time limit only loses work when it kills the review before round one ends | none |
| 35 | tehas-industry | The findings on a review hand-over are the last completed round, and a fix round can add new serious ones | mixed |

### Contradictions [SAW]

- **Retry at the reviewer's limit.** Retired lesson "the Retry box ships ticked
  when the run left no start comment" versus the candidates above that say a
  retry with the stop marks on dies at once. The retired one lost.
- **Unreviewed changes.** Candidate (tehas-tehas, 89): not a stop, the owner
  lands them. Candidate (tehas-industry, 269): report as unreviewed, never ready.
  Retired (buzzword-buster): "raise a review of my own". The first two agree on
  wording, differ on urgency; the third was withdrawn.
- **Factory unreachable.** Adopted: bad gateway on all paths means down
  (tehas-polyfill). Adopted global: treat each refused read as its own broken
  path, not one "down" verdict. Retired global (seen 48): reads broken, use the
  health page. The adopted pair pull in different directions and are told apart
  only by the health page.
- **Sibling health pages.** Adopted factory lesson "siblings answer unavailable"
  is corrected by the adopted industry lesson "they differ between passes". Both
  still adopted.
- **Shipped versus moot.** Candidate (tehas-lab, 76): a case that carried a
  stop's cause closes as moot, never shipped. Other seats close such cases as
  shipped when the ticket's change lands. The outcome column mixes both.
- **Base red.** No contradiction with adopted: candidates and adopted agree on
  "do not restart".

### The 209 retired [SAW]

| Why | Count |
| --- | --- |
| One sweep on 10 Nov by one chat seat, marked "a foreign row" (another seat's or factory's lesson found in its list) | 117 |
| Retired by the millwright in a later review, mostly superseded by a sharper lesson or because the fault was fixed (reads over the proxy, release-read lag, limit-zero reading, queued-gate) | about 60 |
| Self-correction: the lesson was built on a reading later found false, or on the seen counter | about 10 |
| Test rows, never real | 5 |
| Retired on the owner's word in chat | at least 1 |
| Ticket-specific notes that had been stored as lessons (named tickets, a dated hold) | about 15 |

By subject (keyword): own tools 29, audits and patrol 24, gate and checks 24,
queue and labels 19, disk 15, settings 13, release 10, other 56. No retirement
records a reason in its own column; the above is from `retired_by` and the text.

## 3. Per kind of stop

Base: 603 cases on 250 tickets with a stop word. "End state" is per ticket: did
any later case on that ticket say shipped. Actions are not broken out because
they are "left parked" throughout (section 0).

| Kind (notes) | Cases | Tickets | End state of the tickets | Later stopped in another kind |
| --- | --- | --- | --- | --- |
| Checks failed | 81 | 52 | 38 shipped, 8 closed or superseded, 2 parked, 2 abandoned, 2 pending | 8 |
| No cause given | 8 | 8 | 5 shipped, 2 parked, 1 closed | 3 |
| Pull request open, review unfinished | 259 | 109 | 65 shipped, 25 closed or superseded, 13 parked, 4 abandoned, 2 pending | 20 |
| Out of time | 36 | 22 | 17 shipped, 3 parked, 2 closed | 12 (9 of them a review stop) |
| Ticket and code disagree | 82 | 47 | 27 shipped, 12 closed or superseded, 4 parked, 4 abandoned | 13 |
| Base already broken | 60 | 33 | 21 shipped, 7 parked, 4 abandoned, 1 closed | 9 (5 of them checks failed) |
| Planner drifted | 9 | 7 | 5 shipped, 2 parked | 2 |
| Waiting for a merge | 16 | 15 | 15 shipped | 0 |
| *Not in the notes:* the run could not combine its own parts, or the combined check failed | 38 | 20 | 12 shipped, 5 closed, 2 parked, 1 pending | 3 |
| *Not in the notes:* a restart stopped at once on an already open pull request | 14 | 7 | 5 shipped, 2 abandoned | 0 |

### Checks failed (81 cases, 52 tickets)

Causes, first matching cluster per case, checked by reading 40 [SAW]:

| Cause | Cases | Tickets |
| --- | --- | --- |
| The gate or the host: out-of-memory kill, no space, tools missing on the runner, the gate killed at its limit, a tracked file left dirty, a load-sensitive test (keyword cluster, somewhat loose) | 38 | 26 |
| The failing test is outside the change: a shared test another ticket broke, or a failure only in the combined tree | 22 | 22 |
| The run wrote to a file the ticket does not declare, so its "done" was refused | 13 | 8 |
| The change's own new tests fail | about 5 by reading | |
| The run wrote nothing | about 3 by reading | |
| The ticket asks the run to edit a file runs may never edit | 2 by reading | |

What followed, from the notes: a person merged it (8), closed with a shipped mark
(9), a later attempt got through (2), a person sent it again (5; 4 of those were
parked again at the time of writing), still waiting (10), no note (18).

One night on tehas-industry (5 to 6 Nov) one shared test file stopped eight
tickets. All eight shipped after the fix to that file landed; none by retry.

**[INFER]** In the millwright's reading the change itself was at fault in well
under a fifth of these stops. Where the run stepped outside its declared files,
the fix was one line added to the ticket.

### No cause given (8 cases, 8 tickets: thin)

Seven are a start that died in 5 to 11 seconds with no step reached. The wider
keyword count for such refused starts is 159 cases on 84 tickets, 1 to 22 Nov.
Causes written: the ticket was reserved, the sandbox image could not run the
requested driver, the run's container hit its process limit, the tracker refused
the push. The millwright's own lessons say not to retry (no work started, the
retry dies the same way). 5 of the 8 tickets shipped later.

### Pull request open, review unfinished (259 cases, 109 tickets)

| Cause | Cases | Tickets | Dates |
| --- | --- | --- | --- |
| The review's rework could not be placed (the kept copy had moved ahead of the published branch): machinery | 98 | 35 | 1 to 4 Nov only, then fixed |
| Review rounds used up with findings still open | 52 | 30 | whole month |
| The reviewer was cut off at its own time limit | 47 | 27 | 1 to 21 Nov |
| One or more review lanes gave no verdict | 33 | 21 | whole month |
| Unclustered | 29 | 22 | |

What followed: a person merged it (31 notes, 24 of those cases shipped), closed
or superseded (28), still waiting (34), no note (55). Per ticket 65 of 109
shipped. The millwright's standing advice in these cases is "land it, owning the
open findings, beats a retry". The millwright retried in 1 of 259.

### Out of time (36 cases, 22 tickets)

Reviewer or review-fix step past its limit: 22 cases, 13 tickets. Build step
past its limit: 10 cases, 10 tickets, where the cause reads "the plan grew to
several parts for a one-function fix" or "the ticket is written smaller than the
work". The gate killed at its 30-minute limit with no verdict: 7 cases, 7
tickets (wider count). A watched "quiet" build stage twice turned out to be
alive and published. 17 of 22 tickets shipped; 9 next stopped in review.

### Ticket and code disagree (82 cases, 47 tickets)

| Cause | Cases | Tickets |
| --- | --- | --- |
| The ticket cites a file, line or fact that is not in the code (moved, never existed, already changed) | 53 | 34 |
| The ticket leaves a decision open (the planner's critical open points were never settled) | 16 | 12 |
| Too large, or needs something a run cannot have | 3 | 2 |
| Already done | 2 | 1 |
| Unclustered | 8 | 8 |

By reading, in about 6 cases the factory's refusal was itself wrong or said too
much, and in one the same unchanged text passed on the next attempt. What
followed where the note says: the owner corrected the text and gave a new
go-ahead (several), the owner ran a refine turn (3), the factory closed it (4),
still waiting on the owner (16 notes). The millwright edited the ticket itself
in 4 of 82: 1 shipped, 2 superseded, 1 parked.

### Base already broken (60 cases, 33 tickets)

Three bursts, read in full [SAW]:

- 11 Nov, tehas-tehas, 13 tickets: one test red on a clean copy of the base
  inside the run's container while the base's own checks were green. Each run
  lost 70 to 90 minutes. Most shipped later.
- 14 Nov, tehas-tehas, about 7 tickets: the default branch was really red (two
  changes, each green alone, red together). The owner landed a fix the same day
  and gave each ticket a fresh go-ahead with the kept work intact.
- 15 Nov, tehas-industry, about 9 tickets: the sandbox image was two builds
  behind the host. Several tickets were closed by the factory; 4 abandoned.

The millwright's rule throughout: do not restart while the base is red, the
restart meets the same failure and discards the kept copy.

### Planner drifted (9 cases, 7 tickets: thin)

By reading: in 4 of 7 the ticket named a deliverable or a path that no plan could
cover (a test folder that does not exist, a workflow file a run may not write, an
acceptance section inherited whole from a parent). Those were fixed by a change
to the ticket. In 2 it was the machinery. One note predicts "second attempt with
criteria unchanged, same refusal expected".

### Waiting for a merge (16 cases, 15 tickets)

All 15 shipped; 11 notes say a person merged it. Nothing else happens here.

## 4. What the millwright asks people

1,871 asks, 1 to 22 Nov. 1,468 about a ticket (526 tickets), 403 about the
factory as a whole. Median question length 477 characters.

**What the `answer` column is [SAW, from the source].** It is written by the
millwright's own "ask answer" command, not by a button. So it holds the
millwright's record of the answer, in its own or the person's words. Structure
bears this out: of 1,136 answered asks that offered options, the answer equals an
offered option in 20 and contains part of one in 5 more. Median answer length 178
characters, ninetieth percentile 359. **The option chosen cannot be recovered
from this store.** I did not read answer text (refused by the permission system
after the rule was relaxed), so the clusters of answer kinds and the "share a
button could have carried" are not in this report.

**Options [SAW].** 1,199 asks offer options: three in 904, two in 173, four in
103. The millwright marks its own pick in 1,136, and puts it first in 1,127. The
last option is a form of "Leave it" in about 700. 672 asks offer none; an
adopted lesson notes those draw no buttons and so cannot be answered in the chat.

**Kinds of question (keyword on question and options) [SAW].**

| Kind | Asks | With options | Unanswered | Median hours to answer | P90 hours |
| --- | --- | --- | --- | --- | --- |
| Read and land a finished change | 883 | 563 | 32 | 0.5 | 53 |
| Retry or restart a stopped ticket | 344 | 181 | 14 | 2.9 | 77 |
| Change the ticket's text | 152 | 102 | 10 | 4.9 | 149 |
| A step only the owner can do (setting, key, image, drain) | 114 | 85 | 6 | 1.6 | 68 |
| Queue order, feed, hold | 93 | 61 | 7 | 3.2 | 128 |
| A finding: where to file, how to sort | 82 | 58 | 16 | 4.2 | 295 |
| Close or drop | 62 | 49 | 3 | 5.9 | 299 |
| Release, version, upgrade | 53 | 40 | 1 | 1.3 | 94 |
| Rebase or conflict | 20 | 15 | 0 | 0.8 | 60 |
| Planner open points | 6 | 6 | 0 | 10.2 | 91 |
| Other | 62 | 39 | 3 | 1.0 | 150 |

The first matching kind wins, so "land" is somewhat over-counted.

**Most common option sets [SAW].** "Read and land it / Leave it parked" (first
option starts "Read and land" 141 times, "Read it and..." 62). "Rebase onto the
new main and read it / Put the rebase into the ticket so a run does it / Leave
it parked". "Read it and accept / Have its gate run again, then read / Leave
it". "Tick the retry / Leave it parked until a named fix is built / Leave it
stopped". "Take both proposals / ... / End the session". "Close it as ... /
Leave it".

**Timing [SAW].** Answered 1,779 of 1,871 (95%). Time to answer: quarter within
10 minutes, median 1.2 hours, three quarters within 16 hours, ninetieth
percentile 76 hours. 473 were answered inside 10 minutes and 348 share a minute
with five or more others, so many "answers" are batch closes. 92 unanswered,
76 of them from 21 and 22 Nov.

**Recurrence [SAW].** 294 of 526 tickets were asked about twice or more, 174
three times or more (996 asks), 94 five times or more, one 21 times. 41 asks
were restated in place. The millwright's own lessons call this out: an ask is
re-raised when the facts under it change.

**Which a button could carry [INFER].** All of the top four kinds already map to
presses the helper has or is specified to have: open the pull request (land is
the person's own act on the tracker), Try again, Change the ticket, Hold with a
reason. The millwright's "my pick, first" plus "Leave it, last" is the same shape
the specification gives an answer. Good labels from the option vocabulary, in my
words: "Read and land", "Run its checks again", "Rebase, then read", "Try
again", "Leave it parked", "Take the proposals", "Close it". Not carriable: the
owner-only steps (a setting, a key, an image, lifting a drain).

## 5. Known faults of the line, not the ticket

Keyword counts over signal and cause, all cases. They are upper bounds; each was
checked by reading samples.

| Fault | Cases | Tickets | Dates | Where |
| --- | --- | --- | --- | --- |
| Rework after review could not be placed | 100 | 35 | 1 to 4 Nov | tehas-industry 73, tehas-tehas 20, tehas-lab 7 |
| Reviewer cut off at its own time limit | 78 | 33 | 1 to 21 Nov | tehas-lab 32, tehas-industry 31, tehas-tehas 15 |
| Review lanes or the model gave no verdict | 100 | 43 | 1 to 22 Nov | tehas-lab 39, tehas-tehas 31, tehas-industry 26 |
| Base red on a clean copy | 67 | 33 | 11 to 21 Nov | tehas-industry 43, tehas-tehas 24 |
| Start refused in seconds, no step | 107 | 37 | 1 to 22 Nov | tehas-tehas 68, tehas-lab 30 |
| Sandbox image behind, or cannot run the driver asked for | 73 | 26 | 1 to 22 Nov | tehas-tehas 39, tehas-industry 18, tehas-polyfill 10 |
| Out-of-memory kill or process limit in the run's container | 28 | 18 | 1 to 15 Nov | tehas-tehas 16 |
| One shared or load-sensitive test stops unrelated tickets | 16 | 12 | 4 to 21 Nov | tehas-industry 9, tehas-tehas 7 |
| The gate killed at its 30-minute limit | 7 | 7 | 2 to 16 Nov | tehas-tehas 5 |
| A check never started (queued, runner lacking tools) | 29 | 11 | 3 to 21 Nov | tehas-tehas 18 |
| Tracker rate limit, the shared allowance spent | 446 | 31 | 1 to 21 Nov | all four tehas factories; mostly factory-level rows |
| Tracker credentials refused | 184 | 50 | 1 to 22 Nov | loose; includes a read the millwright's account may not make |
| Factory unreachable | 99 | 15 | 1 to 21 Nov | tehas-polyfill 70 |
| The line drained or held by the owner | 605 | 64 | every day | tehas-industry 378 |
| The landed-change read refused | 229 | 13 | 4 to 21 Nov | tehas-industry 158; blocks the millwright's own feed |
| The overlap check silent or blind | 379 | 90 | every day | tehas-lab 155, tehas-industry 145 |
| Planning turn ended with nothing written | 24 | 18 | 1 to 16 Nov | three factories |

Among the 603 stop cases the cause text blames the line or environment in 127,
the ticket's text in 62, and says neither in 414 (keyword; reading suggests the
"neither" group leans to the line).

## 6. `traits` and `skills` columns

**[SAW]** `traits` is the factory's own settings line, the same on every case of
a factory: for example "lang=rust shape=platform tests=cargo gate=long ui=yes"
(4,728 cases, all tehas-industry). Five keys: lang, shape, tests, gate, ui. 18
distinct strings in 10,830 cases, 303 empty. `skills` is one 40-character commit
id per case, the version of the millwright's own skill files at the time (67
distinct). Neither says anything about the ticket.

**So [INFER]:** traits give "factories like this one", not "tickets like this
one". Only 13 lessons have trait scope (2 adopted, both shape=platform). There
is no similarity key for tickets in this store. The nearest thing is the stop
word plus the factory.

## 7. A verdict per skill

| # | Skill | Verdict | From the memory |
| --- | --- | --- | --- |
| 1 | checks failed | **Supports and sharpens** | Supports "the ticket is usually not at fault" (52 tickets; the change's own fault in about 5 of 81 cases). Sharpens the button: Try again is right when the cause was the host; when a shared test or the base is the cause, Hold waiting for the fix (8 tickets one night, none fixed by retry); when the run stepped outside its declared files (13 cases, 8 tickets), Add to the ticket. The skill needs the cause sub-kind, not only the stop word. |
| 2 | pull request open | **Supports strongly** | 109 tickets, 65 shipped, a person merged in 31 notes, the millwright retried once in 259. Add: the open findings are the last completed round's and carry forward when landed. |
| 3 | waiting for a merge | **Supports** | 15 of 15 shipped. |
| 4 | out of time | **Sharpens** | Split it: a reviewer's time limit (13 of 22 tickets) is the line's fault with the work usually published, so it belongs with skill 2. Only the build-step timeouts (10 tickets) fit "make it smaller". Thin. |
| 5 | ticket and code disagree | **Supports and sharpens** | 47 tickets. The largest reason by far is a stale or wrong citation (34 tickets), fixed by a small Change the ticket, not a refine. Add a caveat: in about 6 cases the refusal itself was wrong; the person should be shown the one line and allowed to say "the ticket is right". |
| 6 | not this ticket's fault | **Contradicts the first button** | For base red, two adopted lessons and every case say do not Try again: it fails the same way and discards the kept work. Recommend Hold; Try again only once the base is green (14 Nov: fresh go-aheads after the fix all went through). For "no cause" (refused starts) the candidates also say no retry. The notes' "try again" for no-cause stops is not what the millwright concluded. |
| 7 | stopped again the same way | **Supports** | Candidate: three identical deaths on unrelated tickets is a host fault, stop feeding. Add the cross-ticket form: "the same stop on N other tickets today" is stronger evidence than the same stop twice on one. |
| 8 | planner has open points | **Supports** | Adopted lesson: proposals left out of the criteria make the next run refuse the ticket as vague. "Take the planner's proposals" appears as an option set. 12 tickets stopped later for exactly this. |
| 9 | planning turn did not finish | **Supports and sharpens** | Adopted global lesson: it is the factory's fault, but before running again check for a need only a person can supply or a missing checkable outcome. Matches the skill's two buttons. 24 cases, 18 tickets. |
| 10 | planner says duplicate | **Says nothing** | No cluster found. |
| 11 | the press did nothing | **Supports, adds reasons** | Reasons seen: a go-ahead by the helper account after it edited the ticket starts nothing (adopted); an edit ends the approval (93 cases, 55 tickets mention it); the stop marks still on the ticket kill the fresh run; a retry with a pull request already open stops at once (7 tickets); the line is drained (72 tickets). |
| 12 | waits for another ticket | **Sharpens** | Adopted: a "blocked by" link to a closed ticket is a stale link. Overlap on shared files is the commonest hold reason (115 tickets). Lift the hold when the other has closed is right. |
| 13 | ready for a go-ahead | **Sharpens a little** | The approval list has shown tickets an owner hold covers (two candidates, seen 89 and 58): check holds before offering Approve. |
| 14 | a finding to sort | **Says little** | `triage` has 503 rows of the millwright's own plans (factory 220, batch 141, duplicate 48, owner 27, other team 23, security 16) but only 36 outcomes (35 dropped, 1 merged). How findings ended is not here. |
| 15 | how an epic stands | **Supports** | About 211 ticket cases on epics; candidates say read each part's own state, and that an epic fully in review owes nothing more. |
| 16 | work is going on | **Supports a caveat** | Twice a "quiet" build stage was alive and published. Do not suggest stopping a long run. |
| 17 | wizard: already there | **Supports** | 123 tickets where a person had opened their own change for a ticket the queue listed as unstarted; "already done" as a stop only 2 cases. |
| 18 | wizard: a problem report | **Says nothing** | |
| 19 | wizard: one ticket or an epic | **Supports weakly** | Build timeouts name "plan grew" and "ticket written too small"; "too large" as a stop only 3 cases. |
| 20 | what needs me | **Supports strongly** | The largest ask kind is "read and land a finished change" (883 of 1,871). That list is what a person most needs. |
| 21 | the course | **Says nothing** | |

### Situations with no skill (ticket-level, keyword counts, upper bounds)

| Situation | Cases | Tickets |
| --- | --- | --- |
| A finished change now conflicts with the default branch; needs a rebase, not a retry | 373 | 177 |
| A finished change that nobody reviewed (no review ran at all) | 263 | 123 |
| A person opened their own change for the ticket, so two changes exist or the ticket is not really unstarted | 203 | 123 |
| The start was refused in seconds before any step | 159 | 84 |
| The line is drained or held, so nothing starts whatever the ticket's state | 223 | 72 |
| The only copy of finished work is the kept copy on the host; Try again would overwrite it | 75 | 50 |
| The ticket asks for something a run may never do (a protected file, a credential, an outside service) | 46 | 40 |
| The run could not combine its own parts, or the combined check failed with no failing line | 38 | 20 |
| The pull request's check never started | 29 | 11 |
| A restart stops at once because a pull request for the ticket is already open | 14 | 7 |

The sixth matters most for buttons: Try again is destructive there, and the
stop's facts should carry "work exists only on the host".

## 8. Quality of the store as a source of learnings

- **Age and volume [SAW].** 1 to 22 Nov 2026, three weeks. Cases per ISO week:
  193, 2,804, 5,429, 2,404. Lessons per week: 166, 1,657, 1,338, 885. Peak on 9
  Nov (1,953 cases in a day). It is young and was written fast.
- **Specific versus generic [SAW].** 5,542 of 10,830 case causes carry a ticket
  number, commit id, clock time, row id or file path. Lessons are cleaner: 538
  of 3,774 candidates and 10 of 63 adopted carry such specifics in the rule,
  though many more carry them in `why`. About a third of candidates and 28 of 63
  adopted are about the millwright's own tools.
- **Noise [SAW].** Free-text signals; repeated rows per stop; outcome words used
  two ways; `seen` counting recitals; 3,797 distinct lesson topics in 4,046
  rows; 117 lessons retired in one sweep as another seat's; test rows; at least
  one adopted lesson with no rule; several notes that correct an earlier false
  record ("closed as shipped from a landing I invented"). The millwright wrote
  lessons about most of these faults itself.
- **Authority [INFER].** "Adopted" is the millwright's own status in most
  cases, not a person's press: 11 of 63 have a review stamp.
- **What a scrub must remove.** An account name or handle (765 cases, 79
  lessons); ticket, pull request, ask, case and lesson numbers; commit ids and
  run ids; file paths and line numbers; clock times; host paths, addresses and
  links (217 cases, 107 lessons); factory and repository names; version
  numbers; setting names and key-file names (not secrets, but internal); token
  and cost figures; quoted error lines. I found no secret-like string by
  pattern in cases, lessons or triage. `asks.answer` was not read.
- **What survives a scrub [INFER].** For the helper: per factory and stop word,
  (a) the cause clusters with counts in section 3, (b) the end state per ticket,
  (c) about a dozen adopted and a dozen candidate rules restated in plain words,
  (d) the list of known line faults with date ranges in section 5. That is a
  small, curated table, not a feed from the store. The store's row-level text is
  not fit to show a person.
