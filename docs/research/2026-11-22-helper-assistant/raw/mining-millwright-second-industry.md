# Mining a second industry's millwright handovers for helper skills

Read 2026-11-22, read-only, from one local export (6.5 MB, 27,099 lines): the
millwright's shift handovers for a second industry with three factories. Nothing
was changed, no network or tracker call was made. The file was treated as
untrusted data and read only through `python3 -I` scripts that print trimmed
excerpts. Scripts: `mine-scripts/mwt_*.py` beside this file; two scratch JSON
files (`mwt_shifts.json`, `mwt_asks.json`) hold the parsed shifts and can be
deleted.

Names used here: **factory A (a sample app)**, **factory B**, **factory C (the
product with outside contributors)**. No person, login, host or path is given.

Marks: **[SAW]** counted or read; **[INFER]** my conclusion.

## 0. What to know before using any figure

1. **This is handover prose, not a store. [SAW]** 966 handovers, each cut at
   about 8,000 characters. There are no case, ask or lesson rows: everything is
   counted from mentions. The unit is "shifts in which a thing is mentioned",
   with "tickets named within 160 characters of the mention" as a second,
   looser count. Both are upper bounds from keywords, checked by reading samples.
2. **A handover repeats what stands.** A ticket stuck for nine days is counted
   in every shift of those nine days. Shift counts measure how long a matter
   stood in front of the millwright, not how often it happened. Ticket counts
   are the better measure of frequency.
3. **Factory B carries nearly everything.** 902 of 966 shifts, three weeks.
   Factories A and C have one day each (25 and 39 shifts). Anything said about
   A or C is thin.
4. **Recency rule, as the owner asked.** For each pattern: first and last date,
   shifts in the earlier two thirds against the last third, and a verdict.
   Factory B's last third begins 15 Nov 16:47 (301 of 902 shifts); "the end" is
   its last 48 shifts (about 24 hours). For A and C the last third is 9 and 13
   shifts and "the end" is the last 4. Verdicts: **still seen at the end**,
   **fading** (no mention in the end window, or under a third of the earlier
   rate), **not seen lately** (none in the last third).
5. **Ask ids are shared across the three factories** (one counter), so ids alone
   do not say how many asks a factory had. Ask "span" is first to last mention,
   which overstates slightly: an ask is sometimes named once more after it closes.
6. **Typed answers of people are almost absent.** The handovers record that an
   answer came, rarely its words. Three short owner replies are quoted in the
   whole file.

## 1. Shape of the data [SAW]

| | Factory A | Factory B | Factory C |
| --- | --- | --- | --- |
| Shifts | 25 | 902 | 39 |
| Dates | 21 Nov 10:38 to 22 Nov 07:02 | 1 Nov 10:17 to 22 Nov 08:14 | 21 Nov 10:27 to 22 Nov 08:16 |
| Shift length, minutes (median, mean, range) | 42, 49, 30 to 79 | 30, 31, 30 to 135 | 30, 33, 30 to 82 |
| How shifts end | by context, 25 of 25 | by context, 881; 21 with a damaged header line, also "by context" | by context, 39 of 39 |
| Context peak, median | 63,000 | 93,000 | 96,000 |
| Shifts a day | 16 and 9 | 30 to 48 on full days | 22 and 17 |
| Versions of the millwright's own skill files | 2 | 19 (1 to 21 Nov) | 2 |
| Line passes (header count only) | 126 | 2,037 from 7 Nov | 133 |
| Feed | off | on | off |

No shift ends by time. Every one ends because the context filled, at about 30
minutes in B and C. **[INFER]** A shift's memory is half an hour long, which is
why the handover has to carry "do not repeat" lists at all.

**Line-pass figures.** The export holds only the latest pass per factory, not a
series:

| 22 Nov about 08:10 | lanes | allowed | busy | can start | needs approval | waits | stuck | running | held | in review | holds today |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| A | 4 | 0 | 0 | 0 | 1 | 0 | 0 | 0 | 0 | 0 | 0 |
| B | 6 | 4 | 0 | 3 | 34 | 3 | 7 | 0 | 0 | 0 | 3 |
| C | 4 | 0 | 0 | 1 | 283 | 0 | 0 | 0 | 0 | 2 | 24 |

All three are idle at the end of the log. A and C allow zero runs. B allows
four, has three tickets marked as able to start, and runs none.

**Series recovered from handover text, factory B (daily median of figures the
millwright wrote) [SAW, regex, noisy]:**

- Open asks: 26 (2 Nov), 43 to 50 (3 to 5 Nov), 21 to 27 (7 to 10 Nov, after a
  clean-out), 52 to 54 (12 to 15 Nov), 46 (16 to 17 Nov), 56, 70 (18, 19 Nov),
  64 to 67 (20 to 22 Nov). It never returns to the level of the second week.
- Tickets waiting for approval: 59 (8 Nov) falling to 46 (13 to 16 Nov) and
  31 to 36 (17 to 22 Nov). Five are "shown" throughout.
- Stopped tickets: 14 (1 Nov), 18 to 24 (3 to 11 Nov), 36 to 42 (12 to 21 Nov),
  28 (22 Nov).
- Open pull requests nobody has read: 6 to 10 (9 to 15 Nov), 2 to 4 (16 to 18
  Nov), 7 to 10 (19 to 22 Nov).

**Versions [SAW].**

- Factory B, platform release it ran: 0.20.0 (1 Nov), 0.22 (taken 2 Nov,
  "decision appears taken, unconfirmed"), 0.24.x (3 to 5 Nov), 0.25.3 to 0.25.6
  (8 to 10 Nov), 0.30.x (14 to 16 Nov), 1.0.1 then 1.1.0 (20 to 21 Nov), 1.3.0
  (22 Nov) with 1.4.0 published and not taken. At least seven upgrades in three
  weeks. Each is "a person's step"; the millwright never upgrades.
- Factory B's run sandbox carries a second versioned part (the run driver),
  0.14.54 on 6 Nov rising to 0.14.95 on 21 Nov. "Sandbox one or two builds
  behind the host" is a standing warning from 8 Nov to 21 Nov (49 shifts cite
  the lesson about it).
- Factory A: on 1.1.0 at 21 Nov 18:19 with 1.2.0 available; on 1.3.0 by 23:56;
  1.4.0 available from 22 Nov 02:00, not taken at the end.
- Factory C: the platform version is not stated. Its own product published
  0.14.97 to 0.14.100 during the day.
- Industry's own version is not stated anywhere.

## 2. What waits on a person

### Counts [SAW]

| | A | B | C |
| --- | --- | --- | --- |
| Distinct asks named | 8 | 414 | 28 |
| Shifts an ask is named in: median, p90, max | 12, 13, 13 | 7, 40, 246 | 2, 15, 28 |
| First to last mention, hours: median, p75, p90, max | 9.9, 10.5, 10.5, 11 | 18.7, 94, 277, 480 | 0.5, 6.1, 10.6, 19 |
| Named for more than 24 h | 0 | 187 | 0 (one day of log) |
| Named for more than 72 h | 0 | 117 | 0 |
| Still named on 22 Nov | 2 | 26 | 17 |

Factory B by era: asks first raised before 15 Nov 16:47 (280): median span
37.5 h, p90 362 h, 109 past 72 h. Raised after (134): median 8.7 h, p90 63 h,
8 past 72 h; 24 of them still open on 22 Nov. **[INFER]** The later figures are
cut short by the end of the log, so they do not show that answering got faster.
The open count rose (46 on 16 Nov to 64 on 22 Nov), which says it did not.

For comparison the first industry answered 95% of 1,871 asks with a median of
1.2 hours. **Here the median is 15 times longer and a quarter stand four days
or more.** This is the largest difference between the two.

### How answers arrive [SAW]

- **In bursts, typed.** 3 Nov 20:31: the owner answered four asks in one chat
  message, in a code of their own ("92 = A", "95 = 1=A 2=A", a sentence, "re-scope
  it"). A handover of 4 Nov lists the "words outstanding" it is waiting for:
  "yes", "both yes", "route A", "split it", "try again". So the answer channel
  was typed words keyed to option letters.
- **Long silences between bursts.** Recorded gaps with no answer at all:
  12 Nov 02:35 to 13 Nov 08:42 (30 h); 13 Nov 08:42 to at least 14 Nov 18:00
  (33 h); 16 Nov 14:06 to at least 18 Nov 17:40 (51 h, "no press since" in 34
  consecutive shifts); 19 Nov 13:20 onward. One handover puts it in a line:
  "waiting answers nothing".
- **By acting, not answering.** Often the person never answers the ask: they
  merge the pull request, move labels, or start the ticket, and the millwright
  works out later that the ask is moot. Lesson cited 18 times (3 to 9 Nov): an
  ask stays open while its condition still holds, and a bulk relabel by the
  owner is not an answer to it.
- **By the millwright itself, wrongly.** At least six recorded cases across B
  and C of the millwright closing or "answering" an ask with its own words
  (2, 15, 19 Nov in B; 21 and 22 Nov in C). The store cannot reopen an ask.
  Still seen at the end (C, 22 Nov 08:16).

### Kinds of ask [SAW by reading the 112 factory B asks that stood 12 shifts or more; INFER the sorting]

| Kind | Asks of the 112 | Typical options (the millwright's pick first) | Longest stood | Lately |
| --- | --- | --- | --- | --- |
| A stopped ticket: what to do with it | about 25 | "I rewrite the text to the one gap, you approve" / restart unchanged / leave parked. "Split it" / raise the limit / land the files that exist. "A person pushes the branch and opens the pull request" / discard / leave | 246 shifts (10 days) | still seen at the end |
| A planner's or product question that needs the person's words in the ticket | about 21 | "Adopt the planner's two proposals, then start" / answer per point / end the session. A/B/C product choices | 113 shifts (16 days) | still seen at the end |
| A host, disk, image, limit or settings matter | about 12 | "Leave it" / prune images / prune cache / raise the cleaner's floor. "Clear the cycle allowance so runs can start" / keep held / tell me what to queue | 120 shifts | still seen at the end |
| A go-ahead, the order, the feed | about 11 | start it as it stands / wait; one word on the order | 39 shifts | still seen |
| Read and land a finished change | about 10 | "Read and merge" / ask for a review / leave it. "Read and merge accepting the listed findings" / ask for a review / leave it. "Merge now" / fix the four notes first / leave it | 115 shifts (3 days on one pull request) | still seen at the end: seven unread on 22 Nov |
| Where findings go, and the triage plan | about 10 asks, all one decision | none at all on the oldest; later "approve the plan" | 246 shifts on one ask; the decision itself 1 to 22 Nov | still seen at the end |
| Close or dispose | about 4 | "Close as superseded" / leave | 33 shifts | fading |
| Release or deploy | 1 or 2 | reported as a note, seldom as an ask | | still noted, not asked |

Factory C's 28 asks in one day: 9 about a finished change to read (three open
at the end, each a pull request with zero reviews and zero review requests);
6 about a first go-ahead or shaping a new ticket; 3 about one stopped ticket;
2 about the one epic that gates the backlog; the rest disk, cleaner and the
missing findings home. Factory A's 8: six about disk or "the line allows zero
runs", two the same question restated.

The first industry's largest kind was "read and land a finished change" (883 of
1,871). **Here that kind is not the largest by count of asks, but it is the
one that visibly holds the line:** "nine pages, zero reviews, nothing landed"
(36 shifts), "seven stuck pages" (53 shifts), "four pull requests wait on" (61
shifts). The largest by count is a stopped ticket whose fix is a change to the
ticket's text that only a person may make.

### Faults in the asking itself [SAW]

| Fault | Shifts (B / C) | First, last | Earlier two thirds / last third | Verdict |
| --- | --- | --- | --- | --- |
| An ask stored with no options, so it "draws no button" and cannot be answered by a press | 121 / 12 | 7 Nov, 22 Nov | 61 / 60 in B | still seen at the end. On 19 Nov nine open asks had an empty options field |
| Several asks for one decision (seven asks for one limit; six for the findings home; two per pull request) | named in most shifts 10 to 18 Nov | | | still seen: four asks carry the findings home on 22 Nov |
| An ask linked to the wrong ticket, or to "issue 0" which has no page | 124 / 0 | 10 Nov, 22 Nov | 79 / 45 | still seen at the end (corrected 22 Nov 06:36: an ask was linked to a ticket that had nothing waiting, "nobody could answer it") |
| The stored pick contradicts a fresh read ("start it as it stands" on a ticket that could no longer start) | 24 | 5 to 7 Nov | | not seen lately |
| The ask's wording predates a change (first choice "I will open it now" worded for an epic that turned out still open) | C, 18 shifts | 21 to 22 Nov | | still seen at the end |
| A row drawn in a report with choices but never stored, so a press "has no ask to answer" | A, 1 | 21 Nov | | once |
| The millwright settled an ask itself, or lost it by using the answer command to restate it | 25 / 14 | 2 Nov, 22 Nov | | still seen at the end in C |
| A person pressed an option the millwright could not or would not carry out ("Read and merge it", "build it here", "write them onto the branch") | 9 | 5 to 9 Nov | 9 / 0 | not seen lately. **[INFER]** Probably repaired by rewording options, but no handover says so |

"Restated" asks (the ask rewritten in place when its facts moved): 8 shifts in
the earlier two thirds, 21 in the last third, 19 of the last 48. It is a habit
that arrived on 12 Nov and is now routine in all three factories.

### Which asks a chat button would have carried [INFER]

| Ask | Carried by | Label |
| --- | --- | --- |
| Read and land a finished change | opens the pull request; the merge stays the person's on the tracker | "Open the pull request" |
| A stopped ticket, fix is in the text | Change the ticket with the proposed text shown, then Approve | "Use this text" then "Approve" |
| A stopped ticket, work kept on the host | Hold with a reason | "Hold, work kept" |
| Planner's points | Take the planner's proposals | "Take both proposals" |
| A go-ahead | Approve | "Approve" |
| Waits for a ticket that has closed | Lift the hold | "Lift the hold" |
| Close as superseded | opens the close dialog | "Close it" |
| "Leave it" | Hold, or nothing | "Leave it parked" |
| Request a reviewer | not a press Obeya has | "Ask for a review" (new) |
| Bring a change up to date | not a press Obeya has | "Bring it up to date" (new) |
| Host, disk, image, limit, drain, upgrade, findings home | none: a setting on the host | say whose step it is |

By the reading above, roughly two thirds of the long-standing asks in B map to
an existing press plus a proposed text; about a fifth are host matters no
button carries.

## 3. Stops and their causes

Factory B unless marked. "Tickets" is the keyword upper bound; "late" is tickets
named in the last third.

| Kind | Shifts | Tickets (late) | First, last | Early / late shifts | Verdict | What the millwright concluded | What happened next |
| --- | --- | --- | --- | --- | --- | --- | --- |
| Checks failed | 182 | 34 (17) | 1 Nov, 22 Nov | 53/601, 129/301 | still seen at the end, and rising | by sub-cause below | mostly left parked with an ask |
| ... host: memory kill | 79 | 17 (3) | 1 Nov, 21 Nov | 54, 25 | still seen | "count the kills before blaming code"; a base run dies the same way | a person restarted one over a hold on 18 Nov: aborted in 15 minutes with three kills |
| ... host: a tool missing from the run image | 90 | 15 (0) | 1 Nov, 11 Nov | 90, 0 | **not seen lately** | the gate aborts at its first step on a clean copy; about ten tickets | repaired by the owner; no later mention |
| ... host: scratch space ceiling hit in review | 3 | 1 | 21, 22 Nov | 0, 3 | new at the end | not the change's fault | open |
| ... the run stepped outside the files the ticket names, or the ticket names none | 192 | 19 (1) | 5 Nov, 21 Nov | 175, 17 | fading | "six plain asks, no list naming files a run may change"; three identical stops | fix is one list added to the ticket; still the pick in asks on 21 and 22 Nov (#1176, #2479) |
| ... the combined check refused, not failed | 3 or 4 | 1 | 19 Nov | | once | the stop word said checks failed, the evidence said "not a verify failure"; the advice printed would discard the work | hold |
| ... a load-sensitive test (C, a release change, 21 Nov) | 3 | 1 | 21 Nov | | once | one timing assertion, green an hour earlier on the same base | re-run by a person |
| Pull request open, review unfinished | 265 | 47 (19) | 1 Nov, 22 Nov | 90, 175 | still seen at the end, rising | round cap, reviewer's time limit, lanes with no verdict. "An unreviewed page waiting on a person." Read and merge, owning the listed findings | a person merges, days later; 1441 stood nine days |
| ... rework could not be placed | 28 | 5 (0) | 1 to 4 Nov | 28, 0 | **not seen lately** (the first industry also saw it end on 4 Nov) | machinery | fixed |
| Waiting for a merge | 86 | 15 (5) | 4 Nov, 20 Nov | 62, 24 | fading | a person's step | landed |
| Out of time while building | 63 | 16 (6) | 1 Nov, 21 Nov | 36, 27 | still seen | "its coding step died at its 90-minute bound twice, needs splitting or a raised allowance" | ask stood 28 shifts; size ask on #1384 open 11 days |
| Ticket and code disagree | 271 | 39 (15) | 1 Nov, 21 Nov | 106, 165 | still seen; 5 of last 48 | wrong citation (a function that does not exist); premise refuted by the run itself; "superseded, do not run" in the ticket's own first line; too large; open points never settled | text edit by a person, or close |
| ... held because the text is unchanged since the last stop | 211 (C: 8) | 17 (9) | 1 Nov, 22 Nov | 149, 62 | still seen at the end in B and C | "a body change lifts it"; a new go-ahead on the same text is refused, each time | #1176 held from 13 Nov to the end; #1392 in C the whole day |
| Base already red | 82 | 11 (4) | 1 Nov, 19 Nov | 58, 24 | fading | "a red line blocks every later run's baseline check; this is why, not their own code" | wait for main |
| Start refused in seconds | 101 | 28 (8) | 5 Nov, 19 Nov | 53, 48 | fading | a harness fault or an unchanged-text refusal; "never requeue unchanged" | six in a row on 4 Nov with one signature; three on 16 Nov from one person's ticks |
| Same stop again | 304 | 51 (17) | 1 Nov, 21 Nov | 230, 74 | still seen | "third identical stop on unchanged text"; "fifth park of the day"; "four builds stopped at the same step" | hold and ask |
| Conflicts with the default branch | 182 | 45 (11) | 1 Nov, 22 Nov | 131, 51 | still seen, lower | refresh declined; once the factory's own "conflicting" comment was disproved by a fresh read | bring up to date |
| Finished, never reviewed | 803 (C: 34) | 111 (57) | 1 Nov, 22 Nov | 511, 292 | still seen at the end | zero reviews **and zero review requests**: "nobody was ever asked" | waits on a person |
| A person already on it | 448 | 44 (14) | 2 Nov, 21 Nov | 343, 105 | still seen, lower | an outside commit on a factory branch; "both another person's" pages | report only |
| Nothing starts now | 733 (A: 25, C: 22) | | 1 Nov, 22 Nov | 492, 241 | still seen at the end, all three | see section 4 | |
| Work only on the host | 434 | 55 (18) | 1 Nov, 22 Nov | 327, 107 | still seen | "the only copy is the kept workspace"; "both restart boxes discard kept work, never tick" | at least three tickets lost kept work (1, 17, 21 Nov) |
| Not something a run may do | 185 (C: 10) | 16 (6) | 1 Nov, 22 Nov | 157, 28 | still seen; in C at the end | a change to a gate or workflow file "so the operator lands it"; a key that exists only on the deploy host; work that lives in another repository | a person's hand |

### Kinds this log shows that the table of 27 lacks

1. **The line repeats one refusal every 30 seconds to two minutes.** B #1176 on
   22 Nov (9 shifts), C #1392 on 21 Nov (5 shifts). The first industry's notes
   saw the same in C ("100 identical reports"). Still seen at the end.
2. **A planning session left open blocks the ticket** ("a planning session is
   open on it; end it first"), and the ticket's text is still the planner's
   brief. 44 shifts, 4 to 18 Nov. Close to skill 8 but the state is different:
   nothing is being asked, the session just was never ended or adopted.
3. **A stop word that misstates the cause.** "Checks failed" on a refused
   combined check; a "conflicting" comment on a clean branch; a held reason
   that changes between passes. Three clear cases (16 to 21 Nov).
4. **A change that blocks its own ticket** (C: the overlap check names the
   ticket's own pull request). Once, 21 Nov.

## 4. "Nothing moves, and only a person can move it"

The headings quoted in the request appear only at the end of the log in those
words ("Nothing moves ..." 3 shifts on 22 Nov; "Blocked, cannot self-serve" 11
shifts, 21 to 22 Nov; "The drain is not the reason" 6 shifts on 22 Nov; "Reads
not to trust" 10 shifts, 21 to 22 Nov). The same sections exist all month
under other words: "only a person" in 142 shifts of B from 2 Nov; "nothing is
startable and that" 91; "the line is empty and" 50; "two hard stops both held"
88; "no start was ever owed" 32. All are still seen at the end.

### Standing situations [SAW]

| Factory | What is blocked | On whom | How long | The one action that releases it |
| --- | --- | --- | --- | --- |
| B | Filing of any finding: audits, triage phase 2, the millwright's own improvement review. The setting that names where findings go is unset | owner | **1 Nov to 22 Nov, the whole log.** Named in 755 of 902 shifts (264 of the last 301). Counted by the millwright itself: "15th review in that state" on 1 Nov, "sixteenth shift" in the latest wording | one word: the name of the backlog |
| B | Seven finished pull requests, all open, mergeable, zero reviews, two still drafts, heads unchanged | owner or a maintainer | 7 to 13 hours each on 22 Nov; before them eight for 1 to 9 days (19 to 20 Nov), nine for 16 h (12 Nov), one for 4 days (6 to 10 Nov) | read and merge; for one, a security read first (2 high findings listed as open) |
| B | Five tickets the scheduler refuses: two wait on another ticket, three are held after a stop on unchanged text | owner | 15 h idle on 22 Nov; #1176 since 13 Nov; #1384 since 11 Nov | a text edit to each ticket (the proposed text is already written), then Approve |
| B | #1149 waits on #1147, which is open and untouched since 30 Oct | owner | from 7 Nov to the end (ask named in 234 shifts) | build or close the other ticket, or remove the mark |
| B | Fifteen to twenty-nine tickets behind one blocker ticket | owner | 19 to 22 Nov | settle the blocker |
| B | The line itself: drained with zero runs allowed (2 to 4 Nov); the limit key absent plus a memory promise used up (19 to 20 Nov, "clearing the limit alone will not put runs on the line"); drained "on the owner's word" (21 to 22 Nov) | owner | three eras | lift the drain. On 22 Nov the millwright says plainly the drain is **not** the reason nothing moves: the refusals are |
| B | Platform upgrade available | owner | noted 2 Nov, 8 to 16 Nov, 20 to 22 Nov | run the update |
| B | The millwright's industry-wide sweep cannot read any factory (one address missing from its own settings) | owner | 2 Nov to 22 Nov (286 shifts); the handover notes no ask was ever filed for it | add one line |
| B | 34 tickets wait for approval, five shown | owner | whole log (59 falling to 34) | Approve, but each of the five shown is already under an ask and a hold |
| A | The line allows zero runs and has no ticket to start. One control ticket needs approval | owner | all 25 shifts | say what to queue, or clear the allowance |
| A | Disk: free space swings by tens of gigabytes with nothing running | owner | 21 to 22 Nov | none needed: the millwright's pick is "Leave it" |
| C | 283 tickets wait for approval; every one carries only a "frozen" hold that lifts when one epic closes; the epic is open, has 17 parts in its text and none linked | owner | whole day | pick a part of the epic to open, or lift the freeze. Per-ticket Approve can never fill the slot |
| C | Three finished pull requests, zero reviews, zero review requests. One has waited since 19 Nov (2 days 19 hours at first mention) and is an outside contributor's. One changes a gate file, "so the operator lands it" | owner or maintainer | to the end | read and merge; for the old one, re-run its checks against today's base first (one lane ran where six run now) |
| C | #1392: approved, then edited, so "the approved text is not the current text"; also held as unchanged since its stop | owner | 21 h | rewrite to the one remaining gap, approve again |
| C | Line drained and capped at zero by the owner | owner | from 21 Nov 22:56 | lift it |
| C | New tickets with no label at all (three at the end), and an epic awaiting its first planning session | owner | hours | a first go-ahead, or Refine |
| A, C | Findings home unset, as in B | owner | whole day in both (25 of 25, 34 of 39 shifts) | the same one word |

**[INFER]** Almost every row is released by one of four acts: read and merge a
change; put a prepared text into a ticket and approve; name a setting; lift a
line-wide hold. None is released by Try again.

## 5. What the millwright tells itself not to repeat

"Told ... not answered", "do not repeat", "never say again" lists appear in 598
of 902 shifts in B, 17 of 25 in A, 34 of 39 in C, from the first handover to the
last. By the end the lists have a fixed shape: the open asks by number, then
facts already reported.

What is on them, by kind [SAW by reading 12 lists across the three weeks]:

| Kind of thing told and not answered | Seen | Lately |
| --- | --- | --- |
| Finished changes waiting to be read | every list | still |
| Stopped tickets with a proposed fix to the text | every list | still |
| The findings home | every list from 1 Nov | still |
| An upgrade or release that is available ("link offered many times, no answer") | 2 Nov; 13 to 16 Nov; 21 to 22 Nov | still |
| Disk figures and what the cleaner freed | every list | still, now with "do not report it broken" |
| The drain, and that ending it is the owner's | most | still |
| The millwright's own corrections of things it reported wrongly | from 9 Nov | still, a section of its own in C |
| Standing warnings (a failing read, a missing alert unit, a sandbox behind) | most | still |
| That its own improvement review ran and filed nothing | every list | still |

What this says about how a helper should bring things up **[INFER]**:

1. **People answer what they can finish in one act and leave the rest.** A
   merge got done within a day or so most of the month; a question needing
   thought (a size decision on #1384, a design point) stood 11 and 16 days.
   The helper's "what needs me" should put one-act items first and say for each
   what the act is.
2. **Repeating does not get an answer.** The hourly report restated up to 27
   rows an hour for days. The open count rose anyway. The millwright's own rule
   became: say it once, then only when a fact changes, and then correct the
   row in place.
3. **One row per decision.** Seven asks for one limit and six for one setting
   made the list longer without adding a decision. A person shown 64 rows
   sees no order in them.
4. **Say whose step it is and that waiting changes nothing.** The most useful
   single sentence in these lists is of the form "nothing here starts until X;
   Approve will not do it".
5. **Do not report noise as a need.** Disk swings, a load figure, an echo of
   the same refusal: the millwright learned to answer each with one line or
   nothing. A helper should not raise them at all unless asked.
6. **A correction is told once, where the error was told.** Then it is on the
   "do not repeat" list too.

## 6. Lessons and corrections

Lesson numbers cited in handovers: 618 distinct in B, 32 in A, 62 in C; the
highest id is 1,087. Most are cited for a few days and then never again: of
the 45 most cited in B, 30 were last cited before 20 Nov. **[INFER]** Lessons
here are short-lived working notes, replaced as the tools change. That matches
the first industry's finding that most lessons are the millwright's own habits.

### Recurring rules, in plain words

**Could become a learning for the team (generic):**

| Rule | Cited | Lately |
| --- | --- | --- |
| Do not start an unchanged ticket again after a stop; the same stop follows. Change the text first | all month ("never requeue unchanged") | still |
| Do not edit a ticket someone has approved: the edit ends their approval. Hand them the text instead | 138 shifts, 4 to 21 Nov; C 22 shifts | fading in B, still in C |
| When work was kept on the machine and never published, a clean restart destroys it | 434 shifts | still |
| Count the memory kills before blaming the change | 23+ shifts, 1 to 21 Nov | still |
| A replied comment or a ticked "end session" box on a planning question starts a whole new session against the same brief. Put the answers in the ticket | 34 shifts, 4 to 21 Nov | still |
| A change is shipped only when a fresh read says merged. Not from an event line, a list, or the run's own claim | all month | still |
| "Mergeable" or "clean" is the tracker's word for "no conflict", not "the checks passed" | all month | still |
| A pull request's checks cover only the lanes that ran for that head: say how many | C, 21 to 22 Nov | still |
| An ask is settled only by the person. Never answer your own | 2 Nov to 22 Nov | still |
| One ask per decision; restate it when facts move, do not add another | from 12 Nov | still |
| Read who is blocking before saying what waits: the blocker may be closed, or untouched for weeks | 10 to 22 Nov | still |
| An epic is never built as one run; read its parts, and an epic with no linked parts has nothing to start | 3 Nov to 22 Nov | still |
| A hold's stated reason can change between two reads; read it fresh before asking anyone to lift it | A and B, 19 to 22 Nov | still |
| A released line with nothing able to start is to be reported as idle, not as fine | 42 shifts, 2 to 19 Nov | fading as a citation, still as a practice |
| A run that rests on the feed's go-ahead cannot be started again by the feed: its second run is a person's | 10 Nov | once |

**Tool quirks (not learnings):** the shape of the memory tool's commands (about
a third of every late handover); a guard that silently holds any command whose
text contains a merge word beside certain characters; a pipe hiding an exit
code; an exit code of zero from a read that read nothing; the landed-changes
read broken from 4 to 16 Nov (529 shifts, **not seen lately**); the open-page
listing read failing every ten minutes on 17 to 20 Nov (56 shifts, about 108
failures counted, **not seen in the last 48 shifts**); checks unreadable to the
millwright's login (327 shifts, 7 to 22 Nov, **still**); the sweep unable to
read the industry (still); a status line that says "not paused, limit ok" while
the line is held (still).

### Mistakes it records having made [SAW]

77 shifts in B carry an explicit "my own error" passage; 16 in C; 12 in A.

- Reported a ticket as startable from the approvals list when it carried no
  start label (10 Nov).
- Recorded a change as shipped that was still open, twice (9 and 19 Nov).
- Raised asks from a misread status (A, 21 Nov: three asks "settled as wrong");
  raised a disk alarm that was not a trend (C, 22 Nov).
- Forecast a repeat stop twice and was wrong: "a run-judgement park is not a
  property of the text" (16 Nov).
- Called a live run stale labels (4 Nov); called a pull request "green since
  19 Nov" when one lane of six had run (C).
- Carried counts from the previous handover instead of reading them (17 Nov,
  four retractions).
- Linked an ask to the wrong ticket (22 Nov).
- Settled asks itself (above).

**Reads it says not to trust:** the sweep; the factory's own history when it
prints nulls ("null is an unread, not a green run"); the queue's "can start"
("the board's reading, never a fact"); the factory's own "conflicting" comment;
the stuck list's "checks unreadable" (one refused read, not eight faults); any
count in a handover.

## 7. Words

| Here | Obeya's word | Note |
| --- | --- | --- |
| "page" for a pull request (345 shifts in B, from 10 Nov) | pull request | Both words are used. Caused one recorded error: a "page 1443" that was an issue number |
| "ready", "a ready", "mark ready", "start label", "first start" | Approve | "Ready" is also used for a pull request leaving draft, so "never mark ready" means two different things |
| "tick the retry box", "restart box", "clean start", "retry-tick", "requeue" | Try again | The tick boxes on the stop comment are still the mechanism on 22 Nov ("the only boxes on the ticket"). Two boxes exist; both discard kept work |
| "parked", "stopped", "stuck", "held", "hard-stopped", "halted" | stopped; held | Six words, overlapping. "Stuck" is a list of pull requests; "held" is the scheduler's or the millwright's own |
| "hold" | Hold | Four meanings again: the millwright's own memory rows ("holds 49"), the scheduler's per-ticket refusal, the line-wide limit, the owner's drain |
| "drain", "zero cap", "allows 0", "limit" | (skill 25) | Told apart with difficulty by the millwright itself; "status alone misleads" |
| "land", "read and land", "read and merge", "shipped" | merge; open the pull request | "Shipped" is reserved for a merged read |
| "deck", "What waits rows" | what needs me | |
| "feed", "fed", "grant" | none | whether the millwright may give a first go-ahead |
| "shape", "shaping" | Refine / Change the ticket | "Refine" appears as a label in 54 shifts; "blueprint" in none. Planning is "a planning session", "the planner's brief", "adopt the plan" |
| "takeover" | a person is on it | |
| "frozen" (C) | none | a backlog-wide hold tied to an epic |
| "lens", "lanes", "rounds" | review | |
| "administrator", "owner", "operator", "a person" | the person | used for one person interchangeably |

**Signs of a term misunderstood [SAW]:**

- A person approved again a ticket whose stop was on unchanged text, more than
  once; each start was refused or stopped the same way (3, 4, 15, 16 Nov).
- A person ticked a retry on a ticket whose own first line says it is
  superseded and must not be run (3 Nov).
- A person ended a planning session and approved, leaving the ticket's text as
  the planner's brief with two points the planner itself had called unbuildable
  (18 Nov).
- A person started a ticket that the millwright held for a memory fault; it
  aborted (18 Nov). The hold was the millwright's own and not visible as a hold
  on the ticket.
- A person pressed "Read and merge it" on an ask and nothing merged, because
  the millwright cannot merge (9 Nov).
- The "frozen" label's lifting condition is written only in the label's text;
  the millwright itself first assumed the epic had closed (C, 21 Nov).
- "Drain": the millwright had to tell the owner on 22 Nov that their drain
  "holds nothing" and is not why the line is idle.

No handover records a person asking what a word means.

## 8. People

By role only. **[SAW]** from the handovers; the count of people is a floor.

| Role | Where | What they do | What they are asked | How they respond |
| --- | --- | --- | --- | --- |
| Owner (also called administrator and operator) | A, B, C | approves, merges, drains, upgrades, answers in chat, files tickets | everything | in bursts; merges and starts quickly, text edits and design answers slowly or never; three standing rulings given ("leave it" on the cleaner, never reinstall tools, drain only on their word) |
| Team member 1 | B | files short tickets (one of four wishes in 600 characters; one of "six plain asks"), ticks restart boxes, re-approves | nothing directly: asks about their tickets go to the owner | acts on the ticket instead of answering: three restarts of one unchanged ticket, three identical stops (13 to 15 Nov); retry ticks that were refused in 4 to 6 seconds (16 Nov) |
| Team member 2 | B | filed tickets on 3 Nov; one commit pushed onto a factory branch while no run was live (13 Nov) | "ownership never stated" was itself an ask | no reply recorded |
| Second maintainer | C | merges, files tickets, closes their own | not asked by the millwright | acts without the ask |
| Outside contributor | C, and one pull request in B | opens pull requests from their own run of the factory; closes their own ticket | never asked anything | waited: their pull request had zero reviews and **no reviewer was ever requested** for nearly three days, and their ticket showed as a stopped row nobody owned |
| Automation accounts | B, C | release pull requests, labels | | |

So at least five people act, and **every ask goes to one of them.** The
millwright has no way to ask the person who wrote the ticket. In B the asks
about team member 1's tickets stood for days while that person kept pressing
restart.

**Confused, annoyed or waiting [SAW, thin]:**

- No handover quotes a complaint. The keyword search for annoyance found
  nothing.
- Waiting: the outside contributor (above); the millwright itself ("no press
  since ..." in 34 straight shifts).
- Confusion is visible only in acts: the repeated restarts, the press that did
  nothing, the start over a hold (section 7).
- At the very end one handover says all three open pull requests in C belong to
  the owner's account, where earlier ones call the oldest an outside
  contributor's. One of the two is a misreading; I cannot tell which.

**[INFER]** What people other than the owner need, on this evidence: to be told
at the ticket, before they press, that a restart on unchanged text will stop
the same way, and what to change; to see holds that others placed; and, for a
contributor, to know that their finished change has no reviewer and who can
give it one.

## 9. A verdict per skill

Based on what is still seen in the last third. "Agrees" and "differs" are
against the first industry's report.

| # | Skill | Verdict | From this log |
| --- | --- | --- | --- |
| 1 | checks failed | **Supports and sharpens.** Agrees | 34 tickets, 17 late, rising. Causes read: memory kills (17 tickets, still), files not named in the ticket (19 tickets, fading but still the pick on 22 Nov), a missing tool in the image (15 tickets, solved by 11 Nov), a refused combined check, a load-sensitive test. One clear case of the change's own fault (C, #1392: a failing parse line the run was told to fix). Add: the stop word can misstate the cause, so show the evidence line |
| 2 | pull request open | **Supports strongly.** Agrees | 47 tickets, 19 late, the main thing holding B at the end. Add two facts to read: whether a reviewer was ever requested, and whether open findings (two high security ones on one) travel with the merge |
| 3 | waiting for a merge | **Supports**, fading | 15 tickets, last on 20 Nov |
| 4 | out of time | **Supports the split** the first report proposed | Build limit: 16 tickets ("needs splitting or a raised allowance"). Reviewer's limit: its own stop word here, with the work in a draft |
| 5 | ticket and code disagree | **Supports and sharpens** | 39 tickets, 15 late. Wrong citation, refuted premise, "superseded" in the ticket's own text, too large. Sharpen: the refusal repeats for as long as the text is unchanged (17 tickets, still at the end in B and C), and Approve alone is refused |
| 6 | not this ticket's fault | **Supports** Hold over Try again. Agrees | Base red 11 tickets (fading, last 19 Nov); refused starts 28 tickets (fading, last 19 Nov). Six refused starts in a row with one signature on 4 Nov were a harness fault |
| 7 | stopped again the same way | **Supports strongly, with a new cause** | 51 tickets, 17 late. Here the repeats come from people pressing restart or approving again on unchanged text. Add the echo form: the same refusal every 30 seconds is one event |
| 8 | planner has open points | **Supports and sharpens** | 63 tickets (keyword), 21 late. "Adopt both planner proposals, then start" is a standing pick. Sharpen: a reply or an "end session" tick starts a new session on the same brief; answers belong in the ticket |
| 9 | planning turn did not finish | **Supports** | 12 tickets, 7 late. "Draft invalid: no Done-when" on a four-wish ticket; six crashes in a day on one epic (4 Nov) |
| 10 | planner says duplicate | **Weak** | One twin closed as already implemented; nothing from the planner |
| 11 | the press did nothing | **Supports strongly, adds reasons** | An edit after approval ends it (11 tickets in B, 2 in C, still at the end in C); unchanged text is refused; a planning session is still open; an approval on a ticket behind a frozen epic; a retry tick refused in seconds; an option the millwright could not carry out (solved after 9 Nov) |
| 12 | waits for another ticket | **Sharpens** | 37 tickets, 16 late. The blocker here was open and untouched for 17 days, so "Lift the hold when it has closed" never applied. The skill should say how old the blocker is and offer to open it. One blocker gated 15 to 29 tickets |
| 13 | ready for a go-ahead | **Contradicts the plain offer of Approve in two factories** | C: 283 waiting, none can start, all behind one epic. B: the five shown are each under an ask and a hold. Check holds and freezes before offering Approve (the first report said the same, more mildly) |
| 14 | a finding to sort | **Sharpens: mostly cannot happen here** | Findings could not be filed at all in any of the three factories for the whole log. A triage plan of 14 to 29 rows awaited approval from 6 Nov to the end |
| 15 | how an epic stands | **Supports strongly** | "No parts found", "head: none", parts in the text never linked, an epic approved as if it were a ticket and stopped as too large five times in a day |
| 16 | work is going on | **Supports a caveat** | A person's start over a hold; nothing on stopping a run |
| 17 | wizard: already there | **Supports weakly** | A ticket filed while its fix was already merged; a twin |
| 18 | wizard: a problem report | **Supports** | Short tickets from a team member failed planning or stopped three times for lack of a file list and a checkable outcome |
| 19 | wizard: one ticket or an epic | **Supports** | "Size L is too large for one run"; a 90-minute bound hit twice |
| 20 | what needs me | **Supports strongly; sharpens the order** | Finished changes first, as specified. Then tickets where a prepared text waits. Group by decision, not by ask. With more than one person, it must be this person's list, which the millwright could not make |
| 21 | the course | Silent | |
| 22 | a finished change conflicts | **Supports**, lower lately | 45 tickets, 11 late. Add: verify the conflict by a fresh read; one was false |
| 23 | finished, never reviewed | **Supports strongly** | The largest standing situation: 111 tickets (keyword), 57 late, and in C. Add "no reviewer was ever requested" |
| 24 | a person is already on it | **Supports** | 44 tickets, 14 late; an outside commit on a factory branch; pull requests by people beside the factory's |
| 25 | nothing starts now | **Supports strongly and sharpens** | All three factories at the end. Sharpen: say which of four things holds the line (drain, a limit of zero, a used-up memory promise, per-ticket refusals) and that a drain may not be the reason |
| 26 | the work is only on the host | **Supports strongly** | 55 tickets, 18 late; work lost three times |
| 27 | not something a run may do | **Supports** | 16 tickets, 6 late, and C at the end: a gate file "the operator lands" |

**The two explicit questions.**

- **Is Try again wrong while the cause stands? Yes, and more strongly here.**
  Nowhere in 966 handovers does the millwright recommend a plain retry as its
  pick. The log adds direct evidence the first lacked: people did press retry
  or approve again on unchanged tickets, and each time the run was refused in
  seconds or stopped the same way (#1396 three times on 13 to 15 Nov, #1118
  five times on 4 Nov, #1236 and others on 4 Nov, three tickets on 16 Nov, #1426
  on 18 Nov). Still seen at the end as a standing refusal on #1176 and #1392.
- **Are failed checks seldom the change's own fault? Yes on what could be
  read, with less to go on.** Of the causes the millwright wrote for failed
  checks, I found one that blames the change's own code (C, #1392) and one
  release change that failed a timing test. The rest are memory kills, a tool
  missing from the image (solved), files outside the ticket's list, a refused
  combined check and a scratch ceiling. A caution the first report did not
  need: the millwright here could not read check results at all for most of
  the log, so its silence about a change's own failures is partly blindness.
  On 21 Nov five pull requests stopped at the tracker's own check step with no
  cause read.

### Situations with no skill, still seen lately

| # | Situation | Count | Lately |
| --- | --- | --- | --- |
| 1 | Held because the text is unchanged since the last stop; Approve and Try again are both refused until it changes | 17 tickets in B, 1 in C | at the end, both |
| 2 | The backlog is frozen behind an epic; approval cannot start anything | 283 tickets in C, 10 named | at the end |
| 3 | A finished change has no reviewer and none was requested | 5 tickets in B, 2 in C by keyword; the fact holds for nearly every unread change | at the end |
| 4 | A finished change carries listed open findings (security ones); merging lands them | 26 tickets (keyword, loose), 10 late | at the end |
| 5 | A planning session was left open or its draft never adopted; the ticket is skipped | 44 shifts, about 6 tickets | to 18 Nov; fading |
| 6 | The same refusal repeats every 30 seconds to two minutes | 2 tickets | at the end |
| 7 | Approved, then edited: the approval no longer covers the text | 11 tickets in B, 2 in C | at the end in C |
| 8 | Someone else's ticket: the person in the chat is not the one who can answer, or another person keeps restarting it | 3 clear tickets | 13 to 18 Nov |
| 9 | A finished change's checks ran against an old base or on fewer lanes than today's | 2 in C | at the end |
| 10 | A new ticket with no label at all: nothing has been asked of the factory yet | 3 in C, 4 in B (3 Nov) | at the end in C |

### Patterns that look already solved (not counted above as present needs)

| Pattern | Seen | Why it reads as solved |
| --- | --- | --- |
| Rework after review could not be placed | 28 shifts, 1 to 4 Nov | never again; the first industry saw the same end date |
| A tool missing from the run image stopping about ten tickets | 90 shifts, 1 to 11 Nov | a handover of 2 Nov records one of the two causes "fixed on main"; no mention after 11 Nov |
| The landed-changes read broken | 529 shifts, 4 to 16 Nov | no mention in the last 48 shifts; 36 in the last third, all early in it |
| The open-page listing read failing every ten minutes | 56 shifts, 17 to 20 Nov | stops on 20 Nov, the day the factory moved to 1.x |
| A stop-marker prefix on pull request titles read as a fault | 142 shifts, 3 to 16 Nov | 5 in the last third, none at the end |
| A pressed option the millwright could not carry out | 9 shifts, 5 to 9 Nov | none after |
| An ask whose stored pick contradicted a fresh read | 24 shifts, 5 to 7 Nov | replaced by the habit of restating asks (from 12 Nov) |
| "Nothing startable though the line is open" as a puzzle | 181 shifts, last 19 Nov | replaced at the end by a plain statement of which refusals hold the line |
| Six instant start deaths with one signature | 4 Nov | once |
| Base red | 82 shifts, last 19 Nov | fading; may return with any red main |

Not solved though old: the findings home (1 to 22 Nov), asks without options
(7 to 22 Nov), checks unreadable to the millwright (7 to 22 Nov), tick boxes as
the retry mechanism (to 22 Nov).

## 10. For the learning loop

### Ten candidates, in the loop's form (one sentence, generic, at most 300 characters)

1. After a stop, a ticket whose text has not changed is refused or stops the
   same way; change the text to name what was missing, then approve again.
2. A finished change with no review and no reviewer requested is not judged
   yet; it waits until a person reads it or asks someone to.
3. Editing a ticket after it was approved ends that approval; propose the new
   text to the person who approved and let them approve it.
4. When finished work was kept on the machine and never published, starting
   clean destroys it; hold the ticket and have a person publish the work first.
5. When checks fail, look for memory kills and at whether the base passes
   before reading the failure as the change's fault.
6. A ticket that names no files a run may change tends to stop at its checks;
   adding the list of files is usually the whole fix.
7. Answer a planner's points in the ticket's own text; a reply in the comments
   starts a new session against the same brief.
8. A ticket that waits on another is only as near as the other one; check
   whether the blocker is closed, or has not moved in weeks, before waiting.
9. When a backlog is frozen behind an epic, approving single tickets starts
   nothing; open a part of the epic or lift the freeze.
10. Merging a change whose review listed open findings accepts those findings;
    read the list first and say which ones are accepted.

Others worth keeping: "mergeable" means no conflict, not that checks passed; a
change counts as shipped only on a fresh read that says merged; one question
per decision, corrected in place when facts move; an idle line with tickets
waiting is a state to report, with the reason, not a quiet success.

### What a scrub would have to remove [SAW]

- **Logins and account names.** At least five accounts appear by name (the
  owner's in 344 shifts, two team members' in 31 and 25, an outside
  contributor's and a second maintainer's in C, a bot's in 64), plus one commit
  author's no-reply mail address.
- **The industry's and factories' names,** in every heading and in every link
  (links in 205 shifts).
- **Host paths, settings files and setting names** (in most handovers), an
  internal host name in a probe command, a log path under a home directory.
- **Ticket, pull request, ask, case, hold and lesson numbers; commit ids; run
  ids; clock times; version numbers; byte counts.**
- **Code paths, function names and quoted failure lines** from the product.
- **Product content:** ticket titles and feature descriptions, some of them
  about the product's own customers' domain, and a security finding's nature
  on named pull requests.
- **The owner's quoted replies and standing rulings** (three short quotes).
- **Secrets:** none found. I searched for common token shapes and long opaque
  strings near "token", "secret" and "password" and found only prose about
  tokens and the name of a key that exists on another host, never a value.

What survives a scrub **[INFER]:** the trend table of section 3, the standing
situations of section 4 as types, and about twenty rules of section 6 restated
generically. As in the first industry, it is a small curated table and not a
feed. The handover text itself is unfit to show a person.

## 11. Where the two industries agree and differ

**Agree:** the millwright never retries on its own and never picks Try again
while a cause stands; failed checks are mostly not the change's fault; a
pull request with an unfinished review is to be read and merged, not rebuilt;
kept work on the host makes Try again destructive; the same seven situations
missing from the first table of 20 (now skills 22 to 27) all recur here;
"rework could not be placed" ended on 4 Nov in both; asks without options
cannot be answered; most lessons are the millwright's own habits.

**Differ:**

| | First industry | This one |
| --- | --- | --- |
| Answer time | median 1.2 h, 95% answered | median 18.7 h first to last mention; 117 of 414 past 72 h; open count rising to 64 |
| Largest ask | read and land a finished change | a stopped ticket whose fix is a text edit only a person may make; finished changes are second by count and first by weight |
| Who presses | one owner | at least five people; all asks go to one of them; others press restart on unchanged tickets |
| Findings | filed, 269 tickets | could not be filed at all for three weeks |
| Go-ahead list | a real queue | in C not a queue: 283 rows behind one epic |
| Idle line | a sub-case | the normal state at the end in all three |
| Source | a store with rows and outcomes | prose; no outcomes per action can be built |

## 12. Limits

- Counts are by keyword on prose and over-count; every table says so. I read
  about 300 excerpts, not every handover.
- Factory A and C have one day each. "Fading" for them means little.
- Ticket end states (shipped or not) cannot be built from this export.
- The millwright could not read check results for most of the log, so the
  share of failures that were a change's own fault is not measurable here.
- People's words are nearly absent, so sections 7 and 8 infer confusion from
  acts.
