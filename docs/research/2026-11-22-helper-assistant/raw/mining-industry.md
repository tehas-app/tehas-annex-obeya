# Mining: tehas-industry and the small repositories

Scripts: `/tmp/claude-1000/-mnt-bulk-work-tehas-obeya/dd899e63-7564-4042-8127-ba9ca2279ffe/scratchpad/mine-scripts/ind_*.py` (run with `python3 -I`). No GitHub calls were made.

## 1. Data covered

| Repository | Issues | Comments | Dates | Who comments |
| --- | --- | --- | --- | --- |
| tehas-industry | 670 (279 open, 391 closed) | 930 | 2026-10-18 to 11-21 | tehas-app 381, jules 356, tehas-app-millwright 185, jules-or 8 |
| tehas-monozukuri (tehas-lab) | 84 (58 open) | 270 | 10-18 to 11-19 | tehas-app 183, jules 57, millwright 30 |
| cypress-realworld-app | 33 (17 open) | 91 | 11-20 only | tehas-app 73, jules 18 |
| tehas-billet | 11 | 26 | 10-17 to 11-02 | jules-or 12, jules 10, tehas-app 4 |
| buzzword-buster | 9 (all open) | 19 | 11-21 only | tehas-app 14, jules 5 |
| tehas-obeya | 5 | 3 | 11-19 to 11-21 | jules |
| tehas-settings 8, tehas-plugin-floorplan 9, tehas-e2e 2, tehas-yokoten 2 | 21 | 2 | | jules |

Limits of this data, which shape every number below:

- **One person.** Every human comment is from the owner's two accounts. There is no second, non-technical voice. Many of the owner's comments were written in agent sessions ("Triage 2026-11-13 (with Claude Code)").
- **Industry is mostly built by hand.** Of 401 person-filed industry tickets, 253 are shipped, but only 43 ever had a factory cycle on them (358 have no cycle comment). The factory-run picture comes mainly from tehas-monozukuri, cypress-realworld-app and buzzword-buster, plus about 53 industry tickets.
- **Ticks are not timestamped.** A ticked box is an edit of the factory's comment. Tick counts read from comment text undercount: only 6 park boxes read as ticked, but 15 cycle starts say "authorized by @jules's retry tick".
- **Comments written by a press** are visible: "jules asked for a plan." (3), "jules assigned this to be worked on." (6), "jules answered: End this planning session" (4), "Held by jules: ..." (1). All from 11-20 and 11-21. Obeya's own use is two days old in this data.

## 2. Candidate skills, ranked

Frequency is occurrences in these files. "Acts" means the button presses on the ticket. "Replies" means it only sends text in the chat.

| # | Situation, and how to detect it | Frequency | What the person needs to know | Buttons that would have fit | Examples | Confidence |
| --- | --- | --- | --- | --- | --- | --- |
| 1 | **The planner asks about its open points.** Last factory comment is a plan question (`tehas:question kind=plan`) after "Drafted plan ... It has N open points" and "Open points, with the planner's proposals". Label `tehas:question`. | 83 plan questions on 51 planned tickets. 39 of 42 drafts had 1 to 5 open points. Each open-points comment is about 2,300 characters of file names and line numbers. | What each open point asks, in one plain sentence each, and what the planner proposes. That "Update this issue" takes the proposals. That a typed answer goes to the planner and starts a new turn of some minutes. That the draft is in the comments, not yet in the ticket. | "Update this issue" (acts, a tick, only when the box is there). "Reply to the planner: take your proposals" (acts). "End this planning session" (acts). | industry #387, #399, #367; cypress #20, #6; monozukuri #26, #27, #30; buzzword-buster #2; tehas-obeya #33 | High |
| 2 | **Stopped with a pull request open.** Last factory comment is a handoff with "handed off with its pull request open" or "with pull request #N open". Caps: lens-fix-reposition 17, review-incomplete 15, round-cap 6, cap none 6, integration-verify-failed 4, lens-review-timeout 3, adversarial-loop 2, step-failed:ci 2. Label `needs-human-attention`. | About 55 of 152 stops. | The work is written and waits in a pull request. Whether the review finished and how many findings are open. That trying again costs a whole run (36 to 166 minutes here) and may stop the same way. That landing it is a person's step outside the chat. | "Open the pull request" (a link). "Try again" (acts). "Hold, saying: waits for a person to read the pull request" (acts). Missing today: there is no press for "land it as it stands", which is what was chosen most often. | industry #377, #376, #375, #374, #449, #168; monozukuri #110, #107, #90, #65, #63, #24, #73; buzzword-buster #3, #6 | High |
| 3 | **Stopped for a reason the ticket did not cause.** Handoff says Cause: **environment** or **pi-rukas**: verify-baseline-red 20, child-timeout 16, review-incomplete 15 (also in row 2), provider-unavailable 1, cap none 6, plan-spec-mismatch 4. Also "Tehas found this issue marked running with no cycle behind it" (3). | 64 of 141 stops name environment or the driver as the cause. | That nothing in the ticket is wrong and editing it will not help. What has to be true before trying again (the base branch's checks pass, the model answers). Whether the factory will start it again on its own (it does once after an outage, monozukuri #72). | "Try again" (acts), offered only when the cause has cleared. "Hold, saying: waits for the checks on main to pass" (acts). "What stopped it?" (replies). | industry #1060 (3 stops), #1306, #1169, #1080, #1092, #304, #397; monozukuri #72, #131, #133, #123 | High |
| 4 | **The ticket itself cannot be built as written.** Handoff cap `intent-park` with a reason: contradicted-by-code 7, unresolved-critical-open-point 6, underspecified 6, too-large 3, premise-unsound 2. Then "Not started: the last cycle parked on ... and the issue text has not changed since. Edit the body, or tick Retry" (7). | 26 stops, plus 7 refused restarts. | Which sentence of the ticket is wrong or missing, in plain words. That a retry without a change to the text is refused. For too-large: that it should be split. | "Change the ticket" (acts, shown as a diff). "Ask for a blueprint" (acts). "Try again" (acts, after the text changed). | industry #465, #464, #462, #403, #1190, #1084 (twice), #133, #112; monozukuri #132, #21, #22, #29; cypress #15 | High |
| 5 | **The planning turn did not finish.** Comment "This planning turn did not finish: it exited with status 2", followed by a question whose only box is "End this planning session". | 31 turns on 20 tickets. 28 give no reason. 3 say draft-invalid (no "Done when" in the ticket). | That the planner failed, not the person. That a reply runs the turn again and that ending the session and asking again starts fresh. For draft-invalid: that the ticket needs a "Done when" list. | "Reply to the planner: try again" (acts). "End this planning session" (acts), then "Ask for a blueprint" (acts). For draft-invalid: "Add to the ticket" with a Done-when list (acts). | industry #465, #464, #462, #399 (twice), #397; monozukuri #36, #21; cypress #20, #6 | High |
| 6 | **Sorting a finding the millwright filed.** Ticket has `from:millwright`, `untriaged` or `triaged`, `severity:*`. | 269 tickets, 194 still open, 124 untriaged. 139 carry a comment from the owner, nearly all triage verdicts, and 157 of industry's triage comments were written on one day (2026-11-19). Median age at triage 13 to 16 days. | Whether it is still true, how bad it is, and whether it is already fixed or a duplicate. The millwright's own verdict if it gave one. | "Needed for this release" (acts: move to the current release). "Later" (acts: move to next or backlog). "Close it: already fixed / not planned / a duplicate of #N" (acts, the close dialog of tehas-obeya #29). | industry #1346, #1267, #1413, #1415, #1291, #1286, #1272, #782 | High for the pattern, medium for fit: the verdicts here rest on reading code |
| 7 | **A press that did nothing, or is still on its way.** The person presses and the state does not change yet, or the press does not apply: "Retry was ticked, but this issue is not parked" (industry #1332), "Retry was ticked and nothing was started: pull request open" (cypress #4), four "answered: End this planning session" comments in two minutes (buzzword-buster #2). | 2 refused retries, 1 fourfold press, 5 presses with no matching ask (industry #1334), 14 "took `tehas:ready` off and started nothing". | That the press was sent and the factory acts at its next poll, a minute or two later. Or why this press cannot work now and which one can. | No new press. One line of status, then the one press that does apply. "Tell me when it has moved" (replies). | tehas-obeya #33, buzzword-buster #2, industry #1332, #1334, cypress #4 | High that it happens, low on count |
| 8 | **Approving an epic, or a ticket whose pull request is open.** Factory comment "took `tehas:ready` off this issue and started nothing": it is an epic (9), a pull request is open and closes it (3), the millwright's label does not count (2). | 14 | An epic is never built: its parts are. Or: the earlier pull request must be landed or closed first. | "Approve its parts" is not a press today. What fits: "Open part #N" (a link), and for the open pull request "Open the pull request" (a link). "Hold" does not fit. | industry #1350, #1349, #1079, #683, #379, #315; cypress #7, #2, #16; monozukuri #62, #21 | Medium |
| 9 | **This waits for another ticket.** A comment with "Blocked by #N" or "Waits for #N" and the marker; later "Every issue the marker names is closed, so the hold has cleared". | 18 written by the owner, 7 by the millwright, 2 "hold has cleared" | Which ticket it waits for and why (most often: both change the same files). That it starts on its own when the other closes. | "Hold, saying: waits for #N" (acts). "Lift the hold" (acts) once #N is closed. "Move to the front" does not help and should not be offered. | industry #37, #35, #270, #667; monozukuri #64, #71, #84, #87, #88; cypress #28, #14, #11, #6 | Medium |
| 10 | **The plan looks like a duplicate.** Comment "The plan looks like a duplicate of open work. Answer to explain why it is not, or stop here", only box "End this planning session". | 9 comments on 5 tickets | Which ticket it is thought to duplicate: the factory's comment does not name it. In at least one it was the ticket's own parent (industry #452; #463 is a split child of the same kind). | "Open #N" (a link). "Reply to the planner: it is not a duplicate, because ..." (acts). "End this planning session" (acts). | industry #463, #452, #283, #58; tehas-billet #7 | Medium |
| 11 | **An epic with every part closed.** Epic open, all sub-tickets closed. | 26 closing comments ("Every part is closed as completed", "All five parts shipped. Closing.") | That nothing is left, with the list of parts. | "Close it as done" (acts). | industry #432, #401, #323, #321, #320, #318, #317, #805, #837, #845 | Medium |
| 12 | **The pull request conflicts and the factory will not refresh it.** Comment "Tehas ran no refresh: pull request #N conflicts with main" or "does not refresh this issue's pull request on its own". | 6 comments on 3 tickets | That a person must resolve the conflict by hand, or close the pull request and approve again for a fresh build. | "Open the pull request" (a link). "Try again" only after the pull request is closed. | monozukuri #97, #70; cypress #26 | Low count, clear case |
| 13 | **Wizard: the ticket has no checkable "done".** Seen later as draft-invalid, underspecified, or an open point that "looks right" cannot be tested. | 3 draft-invalid, 6 underspecified, and buzzword-buster #2 (filed by the wizard) | Not a state. A question to ask before filing: how will someone check it is done. | Reply choices in the wizard: "I will check it by eye", "It has a number to hit", "Not sure, suggest one" (reply only). | buzzword-buster #2; cypress #20, #6; monozukuri #21, #132; industry #329, #308 | Medium |

## 3. The clusters behind it

### 3.1 What the factory asks people

Every question the factory posts in this data is one of two kinds. The millwright adds a third through its own asks.

**A. Plan questions (`kind=plan`): 83.**

| Choice set offered | Count | Ticked |
| --- | --- | --- |
| "End this planning session" only | 48 | 16 |
| "Update this issue" / "End this planning session" | 23 | 11 Update |
| "Update this issue" / "File as a new issue" / "End this planning session" | 12 | 3 Update, 0 File as new |

What came next after each plan question:

- A typed reply from the person: 22. Median wait 13.7 hours, longest 17 days.
- Nothing at all: 21 (the ticket was approved, closed or left).
- A cycle started with no tick: 11 (the person approved the ticket and skipped the question).
- "Update this issue" ticked, then "This issue now holds the plan": 8, median wait 8.4 hours.
- "End this planning session" ticked: 16, median wait 0.4 to 6 hours until the factory's next comment.

The typed replies are near-defaults in the small repositories: "Agreed, take the proposal as a deliverable ... Then file it." and "Agreed: commit the proposal into the spec ... No open questions left for the operator: file it." (cypress #20), "The issue now has a Done when list; please plan again from it." (cypress #6). In industry they are long rulings written in agent sessions ("Owner rulings on the residual gap-gate findings", industry #419 to #422, 2,000 to 8,500 characters), about 30 comments of this kind in all.

"Update this issue" is not always there. Five times the factory refused its own draft: "Tehas did not make the drafted plan this issue's text: the body is the planner's brief" (industry #466, #398, #396, #367; cypress #20 after three rounds of agreed answers) and once "the title is nothing but prefixes: feat feat" (#416). The person is then left with "End this planning session" as the only box.

**B. Park questions (`kind=park`): 153.**

| Choice set | Count |
| --- | --- |
| "Retry from a clean start" / "Retry from the issue alone" / "Leave it parked" | 96 |
| "Retry with the issue text only" / "Leave it parked" | 57 |

"Leave it parked" is never ticked in 153 offers. 15 cycle starts were authorised by a retry tick. 150 cycle starts were authorised by the `tehas:ready` label instead (15 of those applied by the factory's own fixer). So the common answer to a park is to approve again, not to tick a box. The difference between "a clean start" and "the issue alone" is explained once, in one line under the boxes ("Issue text only means the title and body, nothing else").

**C. The millwright's asks.** These live in its own store and reach the ticket as comments: "Ask 153 has a pick, and it is **(a)** mark pull/115 ready and land it owning the one unreviewed lane" (monozukuri #110), with (a) land, (b) retry, (c) leave it. On 2026-11-02 it had six parked changes with this same three-way ask (#107, #110, #90, #65, #63, #24) and revised its own pick from retry to land on evidence. When an ask went unanswered past its window it took its own answer and said so ("Decision recorded by the millwright from its own memory", monozukuri #79). Its triage verdicts on findings form a fixed set: factory 19, batch 18, duplicate 6, other team 5, by hand 4, moot 3, security (owner) 3, split 1, fixed 1. "owner ok" is appended to 5.

### 3.2 What goes wrong

152 stops with a named cap on 103 tickets (73 tickets stopped once, 23 twice, 7 three or four times).

| Cause the factory names | Count | Caps mostly under it (11 stops carry no cause line, so the caps do not sum exactly) |
| --- | --- | --- |
| environment | 58 | verify-baseline-red 20, child-timeout 16, review-incomplete 15, lens-review-timeout 3, step-failed 3, provider-unavailable 1 |
| change | 45 | verify-failed 19, lens-fix-reposition 17, round-cap 6, integration-verify-failed 4, adversarial-loop 2, fix-pass-park 2 |
| issue | 32 | intent-park 26, existing-pr-detected 5, push-refused 2 |
| pi-rukas (the driver itself) | 6 | plan-spec-mismatch 4, cap none |

What happened next, by cap (industry, then the small repositories):

- **verify-baseline-red (20).** The base branch's checks were failing before the change. 19 of the 20 are in industry, and the ones read name one failing test, tracked as the flaky test of industry #1060. Median wait to the next start 40 hours. 9 restarted, 9 shipped without a new cycle. The stop text says "Fix the gate at the base commit". No press in the chat fixes it.
- **lens-fix-reposition (17) and other stops with a pull request open.** In industry 10 of 13 shipped with no further cycle and no comment: a person read the pull request and landed it. In monozukuri the millwright asked land, retry or leave.
- **review-incomplete (15).** One review lane gave no verdict in 30 minutes. In the small repositories 7 of 14 shipped and 7 are still open, the monozukuri ones after 16 to 18 days. The millwright noted that 5 of 6 retries of this kind did ship.
- **intent-park (26).** The person amended the ticket and approved again (industry #466, #465, #304: "Body amended. The gate spent 20 minutes on one CRITICAL and it was right"), or started a planning session (5), or closed it (2).
- **verify-failed (19).** Of the 16 the factory posted, 10 shipped without a new cycle on the ticket and 6 were started again.
- **child-timeout (16).** "split the issue, or raise the per-child bound". In practice 7 were started again as they were, and no ticket was split.
- **existing-pr-detected (5).** "decide whether to resume, retarget or close that PR".

The stop comment's "What you can do" line is always a command for an engineer: "fix the change the evidence names, then re-run `/work N --restart`" (39), "revise the issue body as the evidence says" (23), "fix the base branch's verify failure first" (20), "nothing: this is a pi-rukas defect, reported" (6). One obvious next step exists for environment (wait, then try again) and for intent-park (change the text). For "change" stops with a pull request there are three real choices and the data shows all three taken.

Monozukuri #131, #133 and #123 are a cluster of their own: three cycles died in 8 seconds within 15 minutes. The millwright wrote seven comments, two of them corrections of its own earlier note, and ticked nothing. All three are still open 13 days later.

### 3.3 What people write in comments

471 comments from the owner's accounts, sorted by intent:

| Intent | Count | Typical line |
| --- | --- | --- |
| Triage verdict on a finding | 221 | "Triage for v1.0.0: **lowered to low**. Optional for 1.0." |
| Ruling on the planner's open points, or "body amended" after a stop | about 30 | "All five open points are answered in the body under Decisions, settled" |
| Closing an epic: all parts done | 26 | "All five parts shipped (#832 to #836). Closing." |
| Pasted factory text from the second account | 23 | |
| Progress note | 19 | "Landed in #1022: #1011" |
| Blocked by / waits for | 18 | "Waits for #72, which changes `bin/lab-try` too." |
| Owner decision put on record | 18 | "Owner decision 7, 2026-11-13: the bridge menu is the one link" |
| The other repository's side was filed | 10 | "Factory side filed: tehas-app/tehas#1872" |
| Related ticket or scope note | 9 | "Related: #328 overlaps; whichever lands first, check the other." |
| Written by a press | 14 | "jules asked for a plan." |
| Superseded, withdrawn, moved to a release | 5 | "Moved to v2.1.0." |
| Status question, complaint, "what does this mean" | 0 | |

Triage verdicts in detail (industry): lowered to low 66, required for the release 51, closing as fixed 20, closing as stale 12, closing as duplicate 10, not a bug 7, not this repository or other team 7, security stays in the backlog 5, still true and buildable 21 (monozukuri, 2026-11-04).

There are no status questions and no complaints in comments. The owner asks those elsewhere. The complaints that exist are filed as tickets (3.7).

### 3.4 Ticket quality at filing

- 39 of 42 drafted plans came back with open points. The usual count is 1 or 2.
- 26 cycles stopped at intent-park before writing code. The reasons name the ticket: citations gone stale (7), a decision left open (6), no testable outcome (6), too large (3), a false premise (2).
- 3 planning turns failed with draft-invalid because the ticket had no "Done when" list. The owner then pasted one (cypress #20, #6) and the next turn ran.
- 5 tickets were flagged as duplicates in planning. 10 millwright findings were closed as duplicates in triage, one of them a byte-for-byte double filing (industry #1286 and #1285).
- Of person-filed tickets that closed without shipping: 63 in industry (24 of them epics), 5 in monozukuri.
- buzzword-buster #2 was "Shaped with the ticket wizard". Its text says "Done means it looks right to the person checking it ... No measured size or exact circle is required", and then lists acceptance criteria. The planner raised 3 open points, the first being that the criterion "cannot be met by any 8 px sprite". A ticket the wizard wrote for a non-technical person led straight to questions that person could not answer.

What the wizard could have asked up front: how someone will check it is done; whether an existing ticket already covers it (and then open that ticket, see industry #765); whether it touches the same thing as work in progress.

### 3.5 Lifecycle shape

| | Person-filed, industry | Millwright-filed, industry | monozukuri | cypress | buzzword-buster and the rest |
| --- | --- | --- | --- | --- | --- |
| Tickets | 401 | 269 | 84 | 33 | 46 |
| Shipped (label `tehas:shipped`) | 253 (63%) | 48 (18%) | 21 (25%) | 16 (48%) | 0 (the label is not used there) |
| Closed, not shipped | 63 | 27 | 5 | 0 | 20 |
| Open | 85 | 194 (72%) | 58 (69%) | 17 | 26 |
| Ever `needs-human-attention` | 45 | 11 | 41 (49%) | 11 (33%) | 3 |
| Open with `needs-human-attention` / with `tehas:question` | 1 / 2 | 2 / 2 | 22 / 29 | 3 / 5 | 3 / 3 |

- Days from filing to shipped, person-filed industry: quartiles 0.2 / 1.2 / 3.6, 90th percentile 4.2.
- Tickets a cycle built (industry, 40): filed to first cycle, median 17 hours (quartiles 6 and 74). First cycle to closed, median 21 hours.
- Millwright findings wait far longer: shipped ones took a median 16 days, almost all of it before triage.
- Monozukuri's open tickets that wait on a person have waited 13 to 19 days: 4 plan questions (#26, #27, #34, #36) for 16 days, about 14 stops for 6 to 19 days, 8 with no factory comment at all.
- Waiting on the person is the largest loss in the factory-run repositories. Typed answers to the planner took a median 13.7 hours. A baseline-red stop waited a median 40 hours.

### 3.6 Vocabulary

Nobody questions a term in a comment: the one commenter built the system. The evidence is on the other side, in what the factory says and what Obeya says about it:

- **Plan and blueprint.** The factory says "plan", "planning session", "drafted plan" in every comment. "Blueprint" appears in 2 of the owner's ticket texts and no factory comment. tehas-obeya #33 point 6: the chat says "Ask for a plan" while the button says "Ask for a blueprint".
- **Parked, cap, handoff, lens, adversarial, round-cap, baseline-red, intent-park.** All stop comments use them, under the heading "Cap hit: needs human attention". None is a word a non-technical person has.
- **Hold, held, blocked, queued behind, frozen, paused, drained.** At least six words for "not moving". tehas-obeya #33: the status read "Paused → Planning" and the comment box said "frozen" after the label was off. Industry #824 had two overlap holds with different rules.
- **Epic.** "An epic is never started" was told to the person 9 times after they approved one.
- **Refine and plan.** Both start the same "planning session" (19 by `tehas:refine`, 39 by `tehas:plan`). The comments do not say how they differ.
- **Retry from a clean start, from the issue alone, with the issue text only.** Three wordings, one line of explanation.
- **Ask, wait, deck, press.** The millwright's own words for a question to the owner and its answer (industry #1270, #1282, #1334).

### 3.7 Tickets that are about the chat, the helper, the wizard, buttons or choices

These are direct evidence for the owner's complaint.

**tehas-obeya**

- **#33, "Answer presses post comments instead of ticking, so 'End this planning session' starts a new turn"** (closed 11-21). The owner's words: "very janky ... it feels like the tickets were out of date and the system didn't understand that the session was already told to be over". He pressed "End this planning session" four times. Each press posted a comment, which the planner read as a reply and ran a new turn on. Seven points, each one a skill gap: (1) no pending state after a press, so the same button was offered again; (2) the chat could not carry a typed answer to the planner and said "The only answer the ticket accepts right now is End this planning session"; (3) the chat did not know the drafted plan sits in the comments and offered "Ask for a plan" when the fit was "Update this issue"; (4) "Add to the ticket" edited the text in mid-session, where the planner never reads it; (5) it blamed "the factory's maintainer" for a turn its own press had started; (6) mixed words; (7) the state shown was not the factory's.
- **#34, "Debug output of a ticket's flow and discussion"** (open). Asked for because working out #33 "meant piecing the story together by hand". Wants the choices the helper offered, which was pressed, and the state it was given at each turn.
- **#29, "Close a ticket from Obeya: type, note and confirmation"** (closed). Done, Not planned or Duplicate of #N. This is the press the triage verdicts in 3.3 need.
- **#48, "Plugin tools in Obeya's chat"** (open). A turn shaped by a tool gets labelled proposals and no one-press hold.
- #13 is about the board showing DOWN, not the chat.

**tehas-industry**

- **#765, "Wizard: 'Go to issue #N instead' continues the chat instead of opening the issue"** (shipped). A choice button could only say its own words, so the button that looked like a link sent text.
- **#398, "Ticket view page + chat with history"** (closed, superseded by #432). The first statement of the wish: "Decisions should be buttons ... Language should be simple to understand and decisions laid out simply."
- **#399, "Chat page should show token (+ maybe CPU) to indicate real activity"** (shipped). The queue said "Working on now: runs to its end, nothing here stops it" with no sign of life.
- **#775, "Ticket page: an option to hide the status box under the timeline"** (shipped). The box read "Stopped while planning the change", "Waits on a person: retry or change it from the chat".
- **#387, "Chat prioritized cards too slim with three side by side"** (shipped). Layout. Its thread shows the millwright answering the planner's question and the factory refusing the answer: "A person answers this question."
- **#1334, "A press naming a ticket with no open ask has no router, so three presses in one turn settled nothing"** (open). "An unanswered press reads, to the person who pressed it, as the millwright ignoring them." It also records a press word ("approve") read as a verb for the wrong object.
- **#1270, "An ask recorded without its choices draws no buttons, so the owner is never asked"** (open). Eleven open asks had no choices. One had no question text and sat for 23 hours.
- **#1282, "An ask whose choices do not read loses all of them in silence"** (open). Same deck. The millwright later judged its own finding moot.
- **#1262, "A settled ask leaves its stalled ticket with no pressable row, so the owner is never asked again"** (shipped).
- **#1287, "An ask outlives the work it asks about"** (shipped). The deck kept offering buttons for closed tickets and merged pull requests. #1291 is its duplicate.
- **#1275 and #1318** (open). A press that half-fails leaves a comment that says the opposite of the labels.
- **#1114, #1227, #1242** (one shipped, two open). The takeover offer for a conflicting change is shown when the work has landed, or vanishes while the conflict is still there.
- **#214, "Concierge: a visitor's press files the draft"** (closed, superseded by the wizard).
- **#970, "Ticket chat: attach files"** (shipped). **#1519** (shipped) and **#1542** (open) are about plugin skills and tools in the assistant and wizard. **#1429** (open) has the millwright mark its own acts so Obeya can tell a person what it did. **#1497** (open) is Obeya on a public origin.
- Epics **#1351** and **#1366**, "Asks and the waits deck", group ten of the above.

## 4. What I looked for and did not find

- **Status questions, confusion or complaints in comments.** None in 471 human comments. The complaint evidence is in the tickets of 3.7 only.
- **People questioning a term.** None. See 3.6 for what there is instead.
- **A second person.** No ticket or comment by anyone other than the owner's two accounts and the bots.
- **"File as a new issue" being chosen.** Offered 12 times, never ticked.
- **"Leave it parked" being chosen.** Offered 153 times, never ticked.
- **Requests in comments to move or prioritise.** Two "Moved to v2.1.0" notes. No "move to the front" request. Release moves happen as milestone changes, which this data does not carry.
- **Requests to split.** No comment asks for a split. Splits exist as structure (industry #413, #414, #402 as "split parent" with children) and as the factory's advice on child-timeout and too-large stops.
- **Budget or token limit stops.** None. Token counts are printed in each stop (9M to 547M) but no stop names a budget.
- **Merge conflicts as a stop cap.** Only as refused refreshes (6 comments, 3 tickets).
- **`tehas:fixer-escalated`, `frozen`, `tehas:refined` in use.** Not on any ticket here, except `tehas:refined` once.
- **Direct questions from the millwright in comments.** A search for question sentences addressed to the owner found 2 in 215 comments, both rhetorical. It states verdicts and picks. Its questions are in its ask store, which is not in this data.
- **Timing of ticks.** Not recoverable.
