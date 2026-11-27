# Mining tehas-app/tehas: where a chat helper would have helped

Source: `scratchpad/tickets/tehas.issues.json`. Scripts: `scratchpad/mine-scripts/tehas_*.py` (run with `python3 -I`). No GitHub calls were made.

## 1. Data covered

| | |
|---|---|
| Issues | 1036 (961 closed, 75 open) |
| Comments | 2766 |
| Filed | 2026-10-10 to 2026-11-22 (six weeks) |
| Filed by | jules 980, jules-or 40, tehas-app 16 |
| Comments by | tehas-app 1440, jules-or 819, jules 502, tehas-app-millwright 4, one outside contributor 1 |
| Labels | tehas:shipped 688, needs-human-attention 275, enhancement 53, bug 47, tehas:improvement 45, cross-project 30, epic 22, tehas:lean 8, tehas:question 4, tehas:blocked 3, tehas:fixer-escalated 3 |

Read this before trusting any number below:

- **One person decides everything.** Every start in the data is authorised by one account (jules): 772 by the ready label, 58 by a retry tick, 95 planning starts. There is no second human voice. The repository is the factory building itself, so the "person" is an expert owner, often working through agent sessions that write under his account ("backlog manager", "millwright", "a Claude session").
- **`jules-or` is mostly the factory.** In October the factory posted under jules-or. I classified comments by their text, not their author. After that: 528 person-written comments (jules 501, jules-or 27), about 2240 factory comments.
- **Label events are not in the data.** What the person pressed is inferred from the factory's own "started ... (authorized by ...)" comments, from ticked boxes, and from closes. Body edits are invisible.
- **Tick boxes are edited in place** and reset, so ticked boxes seen (14 retries) undercount; the factory's start comments (58 retry ticks) are the better count.
- 603 of 1036 tickets never had a factory cycle. 325 of those are still `tehas:shipped`: they were built by hand in sessions and release trains. So the cycle statistics describe 433 tickets.

## 2. Candidate skills, ranked

Frequency is in events and tickets. "Acts" means a press on the ticket; "replies" means it only sends text.

| # | Skill | When it applies (detectable from) | Frequency | What the person needs to know | Buttons that would have fit | Examples | Confidence |
|---|---|---|---|---|---|---|---|
| 1 | **It stopped: what now** (one skill, routed by cause, see 1a to 1h) | Last factory comment is a stop with the retry question (`tehas:question kind=park`), label needs-human-attention | 740 stops on 370 tickets; 85% of all cycles (719 of 845) ended in a stop; 275 tickets carry needs-human-attention | Which of eight kinds of stop this is, whether the work is lost or sitting in a pull request, and whether trying again is likely to help. The factory offered the same two or three boxes for every cause. | See 1a to 1h | below | High |
| 1a | The change failed its checks | cap `verify-failed:*`, `develop-incomplete-deliverables`, `integration-verify-failed`, `fix-pass-park`, `consolidated-verify-conflict` | 192 events, 138 tickets | The factory built something and its own tests refused it. Nothing is wrong with the ticket in most cases. A plain second try ended well 14% of the time (15 of 101) and stopped on the same cause 25% of the time. After two stops of the same kind a person should look. | "Try again" (acts). "Hold, saying: needs a look after two failed tries" (acts). "What failed?" (replies) | #2009, #1808, #238, #508, #2202 | High |
| 1b | It stopped without saying why | stop comment with no cap: status `unknown`, `handoff`, `running`, `interrupted`; 49 of these ran 0 minutes (never started) | 181 events, 115 tickets | Usually the factory's fault, not the ticket's (could not start, was interrupted, a limit on the host). This is where people waited longest: median 7.8 h to the next action, and retry ticks came a median 29.6 h later. | "Try again" (acts). "Leave it for now" (replies) | #1803, #42, #51, #238 | High |
| 1c | The work is in a pull request, the review did not finish | cap `lens-fix-reposition`, `review-incomplete`, `round-cap`, `step-failed:lens-fix`, `lens-review-timeout`; comment says "handed off with its pull request open" | 100+ events, 99 tickets | The change exists and is waiting to be read. Trying again throws it away. In 75 of 100 cases the next thing that happened was the ticket closing as shipped (median 4 h): the person read and merged it. | "Open the pull request" (replies, link). "Try again from scratch" (acts, second) | #1458, #1426, #1869, #1414 | High |
| 1d | It ran out of time | cap `child-timeout:*`, `verify-timeout`, `developer-timeout`, `deadline`, `stall`, `token-budget`, `process-limit` | 96 events, 83 tickets | The factory's own advice is "split the issue, or raise the bound". People split 7 times in the whole history; they pressed start again 36 times. After a time-out a second try ended well 1 time in 19. | "Ask for a blueprint" (acts; cuts it smaller). "Try again" (acts). "Split it into smaller tickets" (replies; opens the wizard) | #508, #2231, #1043, #1869 | Medium |
| 1e | The factory disagrees with the ticket | cap `intent-park` with its reason: contradicted-by-code 22, underspecified 15, already-implemented 8, premise-unsound 7, too-large 5, unresolved-critical-open-point 3 (15 unnamed); also `explore-needs-clarification` | 65 events, 57 tickets; 19 of the tickets closed without shipping | The factory read the code and thinks the ticket is already done, wrong, vague or too big. The reason is one quoted line of evidence. The right press differs by reason, and pressing start again without changing the text is refused (14 "Not started" notices). | already done: "Hold, saying: already done in #N" (acts) or close (no press exists, see section 9). Vague: "Refine" (acts). Too big: "Ask for a blueprint" (acts). Wrong: "Change the ticket" (acts, diff), then "Try again" | #2245, #2215, #1772, #631, #1196, #670, #410, #1924 | High |
| 1f | The base was already broken | cap `verify-baseline-red:*` | 41 events, 33 tickets | Not this ticket's fault: the tests failed before the change. Waiting or trying later is right. The factory then refuses a plain start because the text has not changed (#1742 is the owner's own complaint about this). | "Try again" (acts). "Hold, saying: waits for #N" (acts) when the fix has a ticket | #688, #650, #1869, #2202, #1742 | High |
| 1g | The factory's own planner drifted | cap `plan-spec-mismatch` | 34 events, 23 tickets | The factory says "nothing, this is a defect, reported". The person pressed start again 28 of 34 times. | "Try again" (acts) | #2234, #303, #1869 | High |
| 1h | Finished: waiting for a person to merge | "Pull request waiting for a human" (55), cap `awaiting-human-merge` (20), `existing-pr-detected` (4) | 79 events | Nothing is wrong. Closed a median 0.3 h (p90 7.4 h) later. Yet 20 of these were filed as needs-human-attention stops with retry boxes. | "Open the pull request" (replies, link) | #1757, #1747, #1698, #1924 | High |
| 2 | **The planner has open points: take its proposals** | Factory comment "Open points, with the planner's proposals" / "It has N open points" | 67 of 80 drafts had open points (1 point: 20, 2: 35, 3 or more: 12) | Each point comes with the planner's own proposal. Of 28 written answers, 14 were "Adopt both proposals" or "Take every proposal as written", most with a restatement. Median wait for an answer 6.5 h, p90 40 to 90 h. In 102 of about 145 planner questions the only box offered was "End this planning session". | "Reply to the planner: Take all your proposals" (acts as a reply). "Take them, except ..." (replies, asks which). "End this planning session" (acts) | #1803, #1804, #1805, #1808, #1811, #1741, #1768 | High |
| 3 | **The planner's turn failed** | "This planning turn did not finish" | 37 turns (27 with no reason given, 9 `draft-invalid`: no testable outcome, 1 crash) | Nothing was lost; a reply runs the turn again. When the reason is "no testable outcome" the ticket lacks a "Done when" list. 14 of the 37 got no visible answer at all. | "Reply to the planner: Run the turn again" (acts). "Add to the ticket: Done when ..." (acts) then run again. "End this planning session" (acts) | #1924 (three in a row), #870, #871, #1184, #508, #292 | High |
| 4 | **The planner thinks it is a duplicate** | "The plan looks like a duplicate of open work" | 20 questions on 14 tickets | Usually a false alarm: in 3 of 7 written "not a duplicate" answers the match was the ticket itself (the defect is filed as #542). 7 answered "Not a duplicate ...", 6 ended the session, 5 got no answer. Fast when answered (median 0.26 h). | "Reply to the planner: Not a duplicate, go on" (acts). "Show me what it matched" (replies). "End this planning session" (acts) | #352, #353, #410, #508, #869, #1810, #542 | High |
| 5 | **This waits for another ticket** | Person writes "Waits for #N", "Starts after #N", "Held until #N closes" | 113 hold markers on 93 tickets; 47 give "changes the same files" as the reason | Which ticket it waits for and that it starts by itself when that one closes. Lifting is rare and manual (#1153, #96). | "Hold, saying: waits for #N" (acts). "Lift the hold" (acts) when #N has closed. "Move to the front" is not seen in the data | #1084, #686, #745, #1111, #96 | High |
| 6 | **I approved it and nothing happened** | Factory comment "took `tehas:ready` off", "Not started:", "started no cycle", "A box was ticked by an account that may not", "marked running with no cycle behind it" | 62 events: open pull request already closes it 18; text unchanged since last stop 14; stale running mark 8; account may not approve 7 (+4 unticked boxes); lean cannot run 5; it is an epic 3 | Why the press did nothing, in one sentence, and the press that does work. | Per cause: "Open the pull request" (replies). "Try again" (acts, instead of Approve). "Change the ticket" (acts). For an epic: "Show its parts" (replies) | #1417, #1695, #650, #574, #1749, #1700, #109 | High |
| 7 | **Already done, or not worth doing** (wizard, and at a stop) | Wizard: match against open and recently shipped tickets. At a stop: intent-park reasons already-implemented, contradicted-by-code, premise-unsound | 37 such stops; 53 person comments closing without building; 273 tickets (26%) closed unshipped, 67 of them after at least one cycle; 5 exact duplicates | That the thing exists (which ticket or change), so nothing needs filing or building. Several were "filed in error from a stale backlog row". | Wizard: "Do not file, it is covered by #N" (replies). "File it anyway" (acts). At a stop: "Hold, saying: already done in #N" (acts) | #631, #632, #633, #1196, #1197, #648, #330, #802, #2253 | Medium |
| 8 | **One ticket or several** (wizard) | New ticket whose text names several areas; a stop that says "split the issue" or `too-large` | 44 epics; 279 bodies say "Split from" or "Part of #N"; 7 hand splits after stops; 3 starts refused "it is an epic"; tickets over 4000 characters stopped 2.8 times on average against 1.2 for 800 to 2000 | Bigger tickets stop more. One ticket should be one pull request. | "One ticket" / "An epic with parts" (reply choices in the wizard). After a stop: "Split it into smaller tickets" (replies) | #2231, #318, #609, #734, #715, #1031 | Medium |
| 9 | **The pull request conflicts** | "does not refresh this issue's pull request on its own" (16), "ran no refresh" (4), refresh starts (20) | 40 events | Someone else's change landed first. Either a person resolves it or the work starts over. | "Try again from scratch" (acts). "Open the pull request" (replies) | #838, #1207 | Medium |
| 10 | **A decision is needed from the owner** | Comment "Decision needed from the owner", label tehas:question on an open ticket, planner question with named options | 26 recorded decisions; 4 open tickets hold tehas:question; 5 planner questions with real option sets | The options, the recommendation, and what each costs. Decisions were written back into the ticket ("Owner's decision 2026-11-05: option 1"). #51 waited 61 h for one. | Up to three reply choices naming the options (replies), then "Add to the ticket: Decided: ..." (acts) | #51, #101, #417, #292, #63, #1587, #2462 | Medium |
| 11 | **Hands off: a person is building this** | Comment "Built by hand", "Taken into a session", "Do not apply ready" | 21 comments | The ticket is not for the factory now. | "Hold, saying: built by hand" (acts) | #737, #762, #1027, #1978 | Low to medium |

The one finding to carry away: **the factory asked the same question 740 times ("Retry / Retry with the issue text only / Leave it parked"), whatever the cause, and a plain retry worked about one time in five** (after a stop with no pull request: 78 of 334 restarts by approval reached a pull request, 9 of 54 by retry tick). The helper's value is in telling the eight causes apart and offering the press that fits each.

## 3. What the factory asks people (brief item 1)

Two kinds of question, each marked in the comment (`tehas:question kind=park` or `kind=plan`).

### The stop question

- 740 stop events on 370 tickets (grouped; a stop is often two or three comments).
- Choice sets: "Retry from a clean start / Leave it parked" 386; "Retry with the issue text only / Leave it parked" 177; "Retry from a clean start / Retry from the issue alone / Leave it parked" 166; none 11.
- The factory's own advice line ("What you can do") exists on 455 of them: "fix the change the evidence names, then re-run" 173; "split the issue, or raise the per-child bound" 48; "fix the base branch's verify failure first" 46; "revise the issue body as the evidence says" 40; "nothing, this is a pi-rukas defect, reported" 21; "merge the PR, or grant merge authority" 20; "clear the environment fault" 20; "fix the findings on the PR" 13; "re-run once the provider or host is healthy" 13; "raise the verify timeout or reduce host load" 10. All of it is written for an engineer at a terminal (`/work 2261 --restart`).
- What followed each stop:

| Next thing that happened | Events | Median wait |
|---|---|---|
| Approved again (ready label) | 307 | 1.6 h |
| Ticket closed as shipped (pull request merged, or built by hand) | 238 | 3.4 h |
| Retry box ticked | 58 | 29.6 h |
| A written comment only | 49 | 28.2 h |
| Planning or refine session started | 31 | 4.9 h |
| "Waits for #N" set | 26 | 0.6 h |
| Pull request refresh | 20 | |
| Closed unshipped, no comment | 10 | 7.5 h |

- Overall wait after a stop: median 3.2 h, p75 12.8 h, p90 39.4 h. Per ticket, total time spent stopped: median 7.3 h, p75 35 h, p90 75 h.
- The person wrote a comment before acting in only 57 of 740 stops. The answer was almost always a press, not words.
- "Leave it parked" was ticked 11 times. The near-default answer is "try again": 365 of 740 (49%) directly, and it was the wrong default four times in five.

### The planner's questions

101 sessions on 83 tickets (59 by the plan label, 42 by refine; 6 refine sessions started by the factory itself after an "underspecified" or "too-large" stop).

| Question type | Count | Boxes offered | How it was answered | Median wait for a written answer |
|---|---|---|---|---|
| Draft with open points | 67 | "End this planning session" alone on 29 (plan "not offered as the text of an issue"); otherwise "Update this issue / File as a new issue / End", or "File this plan / End" | written answer 28, tick End 12, tick Update 4, tick File 2, nothing visible 21 | 6.5 h (p90 40 to 90 h) |
| Turn did not finish | 37 | "End this planning session" | written answer 15, tick End 8, nothing 14 | 0.26 h |
| Looks like a duplicate | 20 | "End this planning session" | written answer 9, tick End 6, nothing 5 | 0.26 h |
| Draft with no open points, confirm | 13 | Update / File / End | mostly nothing visible, then a build started | |
| Real option sets (early, October) | 5 | e.g. "A. Simple / B. Strict / C. Strict, but cheaper"; "Non-sticky at all widths / below 1280 only / everywhere"; "Edit #303's body in place (recommended) / File it anyway / Leave it / Post as a comment" | one of the offered choices each time: "C", "Non-sticky below 1280 only", "Edit in place (recommended)", "Leave it to the cycle" | 0.1 to 2.4 h |

- Written answers to open points, by content: "adopt/take the proposals as written" 14 of 28; "the answers are now in the ticket text, draft again" 2; a real change of course about 4; the rest were notes that the work was done elsewhere.
- Session outcomes: the plan became the ticket text 4 times, was filed as a new ticket 3 times, the person ended the session 22 times, the factory lost the session 2 times, and **70 of 101 sessions have no recorded outcome**. Of those, 29 were followed by a build start on the ticket as it stood, 33 by the ticket closing, 8 by another session. Planning start to build start: median 12.6 h, p75 60 h.
- Ticked boxes over all planner questions: "End this planning session" 32, "Update this issue" 4 (7 counting edits), "File this plan" 3. So the planner's own boxes were used to leave, not to accept. Acceptance happened by words or by starting the build.

## 4. What goes wrong (brief item 2)

845 cycles on 433 tickets. Outcomes: stopped with no pull request 611 (72%), stopped with a pull request open 108 (13%), reached a pull request cleanly 109 (13%), other 17. First cycle of a ticket: 61 of 433 (14%) reached a pull request cleanly, 67 stopped with a pull request open, 298 stopped with nothing. (The "pull request open" flag is read from the comment text and undercounts a little.)

Stops per ticket: one 197, two 95, three 33, four or more 45 (worst: #315 eleven, #238 and #52 ten, #1808 and #508 nine).

| Cause group | Events | Tickets | What the person did next (top) | Median wait | Tickets shipped in the end |
|---|---|---|---|---|---|
| A. Change failed its checks | 192 | 138 | approve again 96, closed shipped 55, comment 16, retry tick 9, waits-for 9 | 1.8 h | about 88% |
| I. No named cause | 181 | 115 | approve again 80, retry tick 39, closed shipped 29, comment 13 | 7.8 h | about 75% |
| F. Pull request open, review unfinished | 100 | 99 | closed shipped 75, refresh 12, retry tick 5 | 4.0 h | 97% |
| C. Out of time or budget | 96 | 83 | closed shipped 45, approve again 36, comment 5, refine 4 | 3.5 h | about 88% |
| B. Ticket contradicted or unclear | 65 | 57 | approve again 32, refine 11, comment 9, closed shipped 6 | 1.0 h (p75 21.7 h) | 72% |
| D. Base already red | 41 | 33 | approve again 28, waits-for 7 | 3.3 h | 90% |
| E. Planner drift | 34 | 23 | approve again 28 | 1.8 h | 91% |
| G. Waiting for a person to merge | 24 | 24 | closed shipped 21 | 0.9 h | 100% |
| H. Push refused | 7 | 7 | approve again 3 | 3.8 h | 5 of 7 |

Retry success, by the cause of the stop before it (next cycle reached a pull request cleanly):

| After a stop on | Retries | Worked | Same cause again |
|---|---|---|---|
| verify-failed:develop | 101 | 15 (14%) | 25 |
| no cause, status unknown | 51 | 5 (9%) | 6 |
| intent-park | 45 | 7 (15%) | 10 |
| plan-spec-mismatch | 32 | 3 (9%) | 7 |
| verify-baseline-red:develop | 25 | 3 (12%) | 1 |
| child-timeout:develop | 19 | 1 (5%) | 1 |
| develop-incomplete-deliverables | 18 | 1 (5%) | 2 |

Most failed retries stopped on a different cause than the one before (283 of 399), which is why the thread reads as noise to a person: #1808 stopped nine times on seven different causes.

Inside "change failed its checks" (verify-failed, 150 cycles): the combined result failed and "needs a human decision" 32; touched a file outside the ticket's stated scope 12; workspace left dirty 12; test failed in the changed part 17; no evidence line at all 38.

Is there one obvious next step? Yes for F, G (open the pull request), E (try again), D (wait, then try again), B with a named reason. No for A and I: there the honest answer after two stops is "a person should look", and the data shows the person eventually built 123 tickets by hand or in a release train.

## 5. What people write (brief item 3)

528 person-written comments (including hold markers). Clustered by first words:

| Intent | Count | Typical line |
|---|---|---|
| Done or released note | 162 | "Released in v1.0.0-rc.1." / "Done in #2485, released in v1.0.0-beta.5." / "All parts are done and merged: #1426 (PR #1450), ..." |
| Waits for another ticket | 101 | "Waits for #1084, which rewrites console/src/health.rs." / "Starts after #481." / "Held until #582 closes: both change libexec/update." |
| Close without building | 53 | "Closing: the defect does not exist on train/beta.3." / "Filed in error from a stale backlog row." / "Not planned for now ... reopen when a price command is wanted." / "Duplicate of #647 (same report, filed two seconds apart)." |
| More evidence or added scope | 32 | "Seen again on 2026-10-14: ..." / "One more for section 3: make the 7 days a setting." / "Correction: the count in this issue is wrong." |
| Record a decision | 26 | "Owner's decision (2026-11-05): option 1, rustix." / "Decision needed from the owner. ... Recommendation: option 1." |
| Hands off, built by hand | 21 | "Built by hand for the v0.14.0 release. Please leave this issue unlabelled for the factory." / "Taken into a session; a PR follows." |
| Answer the planner: take proposals | 20 | "Adopt both proposals. 1. ..." / "Take every proposal as written; they are now in the body." |
| Explain a stop, or tell it to go on | 16 | "The park was a red gate on the base." / "The stop recorded no evidence of a contradiction ... build it as written." / "Not requeued: the cycle spent 200M tokens and grew well past the issue." / "go" |
| Tell the planner to draft again | 10 | "The outcome is now under a Done when line with three bullets. Please draft again from the body." |
| Split | 7 | "Split into #2233, #2234 and #2235: two cycles stopped on a brief that spanned three crates." |
| Not a duplicate | 4 (+3 inside longer answers) | "Not a duplicate. The open issue the check matched is #410 itself." |
| Redirect the draft | 2 | "Not this draft: it plans the whole issue. Draft only the first half." |
| Other (status reports, measurements, spike results) | 74 | |

Not present as written comments: status questions ("where is this?"), plain "approve", plain "retry", and requests to move or prioritise. Those were done with labels, ticks or outside the tracker. Only 11 person comments contain a question mark, and none asks what a word means.

## 6. Ticket quality at filing (brief item 4)

- Bodies are long and structured: median 1904 characters; 430 have "Done when", 326 "Deliverables", 307 "Acceptance criteria". This is an expert filer.
- Even so, 57 tickets (13% of those cycled) were stopped at least once because the factory disagreed with the text. Reasons: the code contradicts the ticket 22, vague 15, already built 8, premise wrong 7, too large 5, a critical point left open 3. Common detail: the ticket named a file that had moved (#1924), or a defect that was already fixed (#2245, #2215, #1772).
- Length works against you: mean stops per cycled ticket are 1.2 (800 to 2000 characters), 1.6 (2000 to 4000), 2.8 (over 4000).
- 9 planner turns failed because the text had no testable outcome ("draft-invalid"); the fix each time was adding a "Done when" list (#1924, #870, #871, #869, #1184, #1800).
- 273 tickets (26%) closed without the shipped label: 123 were done by hand or in a release train, 77 have no person comment, 31 were not planned, no defect or stale, 6 already done, 5 duplicates, 5 split or folded. 67 had used at least one cycle first.
- 44 epics; 279 bodies point at a parent ("Split from", "Part of #N").

What the wizard could ask or offer up front, from this:
1. "This looks already done" check against shipped work, not only open tickets (7 above).
2. "How will we know it is done?" and offer to add a short Done when list (3 above).
3. "This reads as more than one change" and offer an epic with parts when the text names several areas (8 above).
4. "Does it wait for another ticket?" when an open ticket touches the same thing (5 above; 47 holds gave "same files" as the reason, set by hand after filing).

## 7. Lifecycle shape (brief item 5)

- Shipped 688 (66%), closed unshipped 273 (26%), open 75 (7%).
- needs-human-attention: 275 tickets (27% of all; 61% of the 433 that had a cycle; stops were recorded on 370). Of the 275: 230 shipped, 43 closed unshipped, 2 open.
- Filed to first start (plan or build): median 6.4 h, p75 20.7 h, p90 59 h; 112 of 454 started within an hour. This is the wait for approval.
- Filed to closed, shipped tickets: median 14.9 h, p75 51 h, p90 120 h. With needs-human-attention: median 25.9 h. Without: 12.6 h.
- First start to closed, shipped: one cycle median 5.3 h; two cycles 9.7 h; three 14.7 h; four or more 61.7 h.
- Typical paths: (a) filed, built by hand, "Released in ..." (325 shipped tickets, no cycle); (b) filed, approved, pull request, merged (61 clean first cycles); (c) filed, approved, stopped, approved again one to eleven times, then merged or built by hand (the 370).
- A cycle runs a median 1.6 h before it stops (p90 3.9 h). The person then takes a median 3.2 h to act.

### The 275 needs-human-attention tickets: what was needed, what the person did

491 stops on these tickets (10 carry the label with no stop comment). First stop by cause: no named cause 72, change failed checks 64, pull request open with review unfinished 53, out of time 37, ticket contradicted 21, others 18.

What the person did after each stop: nothing but merge (ticket closed shipped next) 208; approved again 151; ticked retry 43; wrote a comment and left it 34; set "waits for #N" 20; refresh 15; started a planning session 10; closed unshipped 9. Median wait 3.9 h, p90 38 h.

How they ended: 119 shipped after one stop, 60 after two, 21 after three, 20 after four or more. Of the 43 closed unshipped (my reading of each last comment): 20 "done or fixed elsewhere, by hand or in a train", 11 "no defect / not needed / no longer applies", 2 not planned, 1 split (#715), 2 other, 7 with no comment. The last stop before an unshipped close was most often intent-park (19 tickets) or verify-failed (10).

On 225 of 265 stopped needs-human-attention tickets the person never wrote a word in reply. The attention needed was a press, and the factory never said which one.

## 8. Vocabulary (brief item 6)

The owner does not ask what words mean, but he filed tickets against the factory's wording, which is the best evidence here (52 titles are about what the factory "says", "names" or leaves silent):

- **"Retry from a clean start" against "Retry from the issue alone"** (#1492): "clean start reads as without the old context, but it is the box that carries context". Renamed to "Retry with the issue text only". With one setting off, both boxes did the same thing.
- **A repeated stop looks like a first stop** (#716): the retry box "invites another run that will most likely stop the same way".
- **Cap names** (36 different in the data, e.g. `lens-fix-reposition`, `plan-spec-mismatch`, `consolidated-verify-conflict`): #161 found the manual explained two of nine.
- **"handoff"** is both the success word ("finished: status handoff ... Pull request waiting for a human") and the failure word ("stopped without a pull request: status handoff").
- **Held but looks idle** (#1437, #1860, #2208, #541): a ticket the factory refuses to start "reads as idle and taking work"; a planning label on a stopped ticket did nothing and said nothing.
- **"blocked"**: a hold that turns into an approval when its blockers close (8 cycles were "authorized by the blocked label"; #676: "on its own it approves a start once #686 to #691 close").
- **"Update this issue" / "File as a new issue" / "File this plan"**: three wordings for accepting a plan; used 7 times in 101 sessions.
- **"fixer" became "millwright"** (#676).
- **"plan" against "refine"**: two labels start the same kind of session; refine sessions flagged the ticket as its own duplicate (#542).
- Not used in this repository at all: "blueprint" (0), "milestone" (1), "Obeya" (2 bodies). "freeze/frozen" 3 titles. "hold/held" is everywhere (395 bodies) and means at least four things: waits for a ticket, held for a session, held by the factory after a stop, a paused factory.

## 9. Looked for and not found

- **Status questions from people.** None in comments. No evidence here for a "where is my ticket" skill, though the 162 "Released in / Done by" notes show someone keeps writing the answer by hand.
- **Requests to prioritise or move to the front.** None in comments (order was set elsewhere).
- **Confusion from non-technical people.** There are none in this repository; the only voice is the owner's. Findings about wording come from his tickets, not from confused users.
- **Plain "yes, go ahead" comments.** One ("go", #47). Approval is a label.
- **Complaints about the factory in comments.** They are filed as new tickets instead (the 52 titles above).
- **Milestone or release moves on a ticket.** Not visible; release notes are bulk comments after the fact.
- **Merge conflicts as a stop cause in their own right.** Only as refresh notices (40 events).
- **Budget hits.** 2 `token-budget`, 5 process-limit. Rare.
- **A close press.** Closing is the right answer in at least 60 cases (19 intent-park tickets, 53 "closing without building" comments), and the helper's list of presses has none. "Hold, saying: already done" is the nearest; this is a gap to decide, not a skill.
- **Reopened tickets.** Not detectable (no event history).
- **How long a body edit took, or whether the text was changed before a retry.** Not detectable.
