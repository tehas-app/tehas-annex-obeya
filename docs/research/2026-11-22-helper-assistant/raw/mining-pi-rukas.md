# Mining: trail-openers/pi-rukas

Source: `tickets/pi-rukas.issues.json`. Scripts: `mine-scripts/pir_01.py` to `pir_15.py`.
People are named by role: maintainer (files 70% of tickets), owner (the tehas owner's two accounts, one of them a bot-like "improvement loop" filer), contributor A (8 tickets, 7 comments), contributor B (4 tickets, 1 comment), contributor C (2 tickets, June), two outside visitors (1 comment each), and the tehas host account (3 comments).

## Read this first: how this repository differs from the brief

- **There are no factory bot comments here.** No `tehas-app` or millwright comments, no planner sessions, no "Update this issue / End this planning session" tick boxes. The one exception is three comments from the tehas host account on #1392.
- **The product is itself a ticket-to-PR driver** (`/plan`, `/work`, `/work-lean`). It writes the ticket bodies and posts its own stop reports ("Cap hit, needs human attention") under the account of whoever ran it. So "what the factory asks people" shows up as stop reports and as unresolved decision lists inside ticket bodies, not as questions with choices.
- **Almost every comment is written by an agent on a person's behalf.** Of 546 comments, 297 are machine stop reports or loop reports; the other 249 read as agent-drafted notes (closing notes, "PM decisions", session coordination). I found 8 comments containing a question, and 1 from a true outsider.
- **The outside people are developer-operators, not non-technical users.** They run the driver on their own machines. What they show is where an operator gets stuck, which is still useful, but there is no beginner chatter to mine. That absence is a finding.

## Data covered

| | |
|---|---|
| Issues | 847 (546 closed, 301 open), 2026-05-19 to 2026-11-22; 638 of them filed in Oct and Nov |
| Authors | maintainer 591, owner 162 + 74 (loop account), contributor A 8, tehas app 6, contributor B 4, contributor C 2 |
| Comments | 546 on 271 issues; 576 issues (68%) have no comment at all |
| Commenters | maintainer 458, owner 46 + 29, contributor A 7, tehas host 3, contributor B 1, two visitors 1 each |
| Labels | tehas:shipped 253, frozen 122, tehas:improvement 75, bug 46, epic 16, needs-human-attention 9 |
| Outcome | shipped 253 (30%), closed without the shipped label 293 (35%), open 301 (36%) |

Limits: no label or edit history in the file, so I cannot time when a label was applied or when a body was edited. Clusters come from regex on the first 300 characters and were checked by reading samples, not by reading every thread.

## Candidate skills, ranked

"Acts" means a press on the ticket. "Replies" means it only sends text.

| # | Situation and how to detect it | Frequency | What the person needs to know | Buttons that fit | Examples | Confidence |
|---|---|---|---|---|---|---|
| 1 | **The work stopped and the report is unreadable.** Last comment is a stop report ("Cap hit", `needs-human-attention`, or the tehas park comment). | 86 issues (10%), 272 reports; 30 issues stopped more than once | One sentence: what stopped it, whose problem it is (the ticket, the change, the machine, or the tool), and whether anything was built. The reports are 3 to 15 thousand characters of commands and paths; each already carries a one-line "What you can do" that the helper can translate. | By cause, see rows 2 to 5. Generic: "Try again" (acts), "Leave it parked" (replies or holds), "What stopped it?" (replies). | #2160 (9 stops), #1392, #2372, #2200 | High |
| 2 | **Stopped because the ticket has open decisions.** Stop cause is "issue"; body has "Open points" with CRITICAL items not marked resolved. | 14 stops on 13 issues; 125 bodies carry an "Open points" section, 192 mention CRITICAL, 289 carry "Residual gap-gate findings" (median 8 findings each) | Which decisions are open, in plain words, one at a time, with the proposed answer when the ticket gives one. The tool refuses to pick ("The driver will not choose the answer for you"). In 5 of 14 the next event was another stop of a different kind. | "Take the proposed answer" (acts: Change the ticket, shown as a diff), "Decide it differently" (replies), then "Try again" (acts). | #2160, #2283, #2352, #2156, #2161 | High |
| 3 | **Stopped because the ticket is out of date or already done.** Stop evidence says "contradicted by code" or "already implemented". | 4 of 14 intent stops; plus 29 late closes as "fixed elsewhere" and 25 as duplicate, superseded or folded in | The ticket describes a state that no longer holds. Rewrite it or close it. | "Rewrite the ticket to match" (acts: Change the ticket), "Close it as done" (replies; closing is not a listed press), "Show what changed" (replies). | #2372, #1941, #1943, #1944 | Medium |
| 4 | **Stopped by the machine, not the change.** Timeouts, a red base, a dead child, the tracker unreachable. | 136 unreachable-tracker reports (132 of them on two issues, see below), 11 verify timeouts, 12 step failures, 2 red-base, 2 child timeouts | Nothing is wrong with the ticket. Trying again is right only once the cause is cleared. A person in the chat cannot fix a host. | "Try again" (acts), "Hold, saying: waiting for the machine to be fixed" (acts), "Who can fix this?" (replies). | #2372 (two timeouts in 7 h), #2364, #2156, #1863 | High |
| 5 | **Stopped by a defect in the tool itself.** Report says "nothing, this is a defect, reported". | 9 of 12 plan mismatches; 7 of 12 were followed by the same stop again | Retrying will not help. The honest answer is "wait, or hold". Today people retry anyway. | "Hold, saying: waiting for a fix" (acts), "Tell me when it is fixed" (replies). | #2160, #1908, #1909 | Medium |
| 6 | **The same stop keeps coming back.** Two or more reports with the same cause on one ticket. | 30 issues with 2+ stops; #1863 has 100 reports and #1900 has 32, median 1.6 and 12 minutes apart | Stop retrying. Say how many times it has failed the same way. The tehas host already refuses: "Not started: the last cycle parked ... and the issue text has not changed since." | "Hold, saying: failed the same way N times" (acts), "Change the ticket" (acts), "Try again anyway" (acts). | #1863, #1900, #2160, #1392 | High |
| 7 | **A ticket is frozen and nobody says why.** Label `frozen`. | 122 issues, 103 still open; 73 have no comment; one comment in the whole file explains a freeze (#1704) | Frozen here means "parked by policy until epic #1642 lifts it", not "broken" and not "rejected". The lift condition is written only inside the epic body. The epic is still open five weeks on. | "Why is this frozen?" (replies), "Open the ticket that holds the freeze" (replies with a link), "Ask for an exception: <reason>" (acts: Reply or Add to the ticket). No Lift button unless the person may lift it. | #1060, #1061 (contributor B, 6 weeks, no word), #1704, #1731, #1642 | High |
| 8 | **A proposal waits for a person's go.** `tehas:improvement`, no `tehas:ready`. | 75 proposals from the loop account; 46 closed (median 39 h, 18 with no comment), 29 open at a median age of 32 days | "Nothing starts until a person labels it." The person needs the proposal in two sentences and the three real choices. | "Approve" (acts), "Not now" (acts: hold or backlog), "Already fixed or a duplicate" (replies, then close). | #1768, #1392, #1708, #1691 | High |
| 9 | **A loop report says the problem came back.** Comment with "Seen again: yes/no". | 29 reports: yes 16, no 13 | Yes means the fix did not hold. No means the ticket can probably close. The report itself warns "A model wrote this: check it against the log." | Yes: "Try again" or "Change the ticket" (act). No: "Close it as fixed" (replies). | #1768 | Medium |
| 10 | **Filing a ticket that already exists.** Wizard, before filing. | Of 117 unshipped closes since October: 12 duplicate, 13 superseded or folded, 29 fixed elsewhere, 52 with no reason given | Show the nearest open tickets first. Offer to add to one instead. | "Add this to #N" (acts), "File it anyway" (acts), "Show me #N" (replies). | #2193 into #2191, #2056 = #2055, #1637 into #1634, #2471 into #2479 | High |
| 11 | **Filing a problem by hand.** Wizard, problem path. | 95 hand-written bug tickets: 15% give steps, 27% a version, 34% what was expected, 36% the environment | Ask the four missing things, one at a time: what you did, what you saw, what you expected, which version or where. | Reply choices only: "I can repeat it" / "It happened once" / "Not sure". | #210, #2480, #1439 | Medium |
| 12 | **An epic whose list does not match reality.** Label `epic`. | 35 epics. 19 list sub-tickets as "#N" placeholders that were never filled in (174 placeholders). Boxes are almost never ticked (8 ticks in 35 epics). 2 epics closed with children still open. | The checklist in the epic cannot be trusted. Status must be computed from the children. | "Show what is done and what is left" (replies), "File the missing sub-tickets" (acts, wizard), "Close the epic" only when all children are closed. | #2477, #1883, #1026, #608, #868 | High |
| 13 | **Work was fine but was closed "for direction".** A PR closed unmerged with the ticket left open. | Seen clearly once, to contributor A | The contributor needs "not now, and here is what must happen first", plus where the ticket sits in the order. | "What needs to happen first?" (replies), "Move to backlog" (acts). | #2188 | Low (one case) |
| 14 | **Stale "needs attention" flag.** `needs-human-attention` on a closed, shipped ticket. | 7 of 9 | The helper must not offer attention presses from the label alone. Check state first. | None. A guard, not a skill. | #2450, #2449, #2441 | High |

## 1. What the factory asks people

There is no question-and-choices traffic. The asks take four shapes.

**a. Stop reports with one remedy line** (272 reports on 86 issues). Each has a cause class and "What you can do":

| Remedy offered | Count | Cause class |
|---|---|---|
| "fix the gh setup, then re-run" | 133 | environment |
| "fix the change the evidence names, then re-run with restart" | 21 | change |
| "revise the issue body as the evidence says, then re-run" | 12 | issue |
| "raise the verify timeout or reduce host load, then re-run" | 9 | environment |
| "nothing, this is a defect, reported" | 9 | the tool |
| "split the issue, or raise the per-child bound" | 2 | environment |
| "fix the base branch's failure first" | 2 | environment |
| "decide whether to resume, retarget or close that PR" | 1 | issue |

Older reports (about 45) have no cause class and no remedy line, only a "Pick one" block of shell commands (#1402). What people did next: 49 of the 86 issues shipped, 24 are open, 13 closed unshipped. After a verify failure, 15 of 34 simply shipped later with no further comment (median 5 h to close), so the usual answer was a silent retry or a fix by hand. After an intent stop, the next event came a median 2.9 h later (n=9).

**b. Decision lists inside ticket bodies.** The plan step files tickets with "Open Questions" (236 of 503 have at least one; 18 have six or more), "Residual gap-gate findings" (289 tickets; 1058 HIGH, 1069 MEDIUM, 63 CRITICAL in total) and "Open points" (125 tickets, 214 items, 17 with a written proposed answer). Typical wording: "decision owner: PM; status: pending" (#2362), "proposed resolution: drop the ci tier from AC1 ..." (#2085). Answers arrive as a "PM decisions" or "Resolutions (binding)" section in the body (215 bodies) or as a comment (18, posted within minutes of filing, so written in the same sitting). 62 of the 125 open-point tickets shipped; 58 are still open.

**c. Proposals awaiting a label** (75, row 8).

**d. One real tick-box question,** from the tehas host on #1392: "Retry with the issue text only / Leave it parked. Tick one box." It sat under a report of about 15 thousand characters. Not answered in the data; the host's next comment, 16 hours later, was "Not started ... Edit the body, or tick Retry in the park comment."

Near-default answers cannot be counted: answers are body edits or re-runs, neither of which the file records.

## 2. What goes wrong

- **Unreachable tracker, 136 reports.** 132 of them on #1863 (100) and #1900 (32): a scheduler kept starting a run that could not read the ticket and posted a report each time, up to once every 1.6 minutes. Nobody commented in between. Both closed weeks later with "The later parks were an environment fetch failure."
- **Verify failed, 34.** The change did not pass the checks. One obvious next step exists (try again or fix) but the report cannot say which.
- **Lean runs handed back, 18, and "not ready to build from", 12.** Short plain reports ("build stopped: turns budget 400 exceeded", "no pi-spec v1 block. Run /plan to regenerate it"). 8 of 18 hand-backs were followed by another hand-back.
- **Intent stops, 14** (rows 2 and 3). **Plan mismatches, 12** (row 5). **Timeouts, 13** (row 4).
- **One-offs with a clear single decision:** an open PR already exists (#2330), the push was refused (#2236), work incomplete after one corrective pass (#2200, #2168).
- **Cost is visible but unexplained.** 85 reports give a token count: median 61 million, largest 321 million. No person comments on cost on a ticket.

## 3. What people write in comments

249 non-machine comments, by intent (regex, sampled):

| Intent | Count | Example |
|---|---|---|
| Closing as fixed or delivered | 34 | "Closing: fixed by #1666." |
| Evidence or measurement added | 27 | "Confirmed in the field on v0.14.90 ..." |
| Superseded, folded in, redundant | 22 + about 8 | "Folded into #1758 (same plan unfence pass)." |
| Decisions recorded | 18 | "PM decisions. These settle the three CRITICAL open points ..." |
| Duplicate | 15 | "Duplicate of #2055 (same title and body); created accidentally by a second run of the filing step." |
| Status or progress | 15 | "in progress: session B, hand-managed." |
| Epic membership | 14 | "Part of epic #1544." |
| Corrections to own earlier text | 12 | "Correction to the motivation above ..." |
| Coordination between two working sessions | 11 | "session A to pick up or hand back." |
| Cross-references and scope notes | 11 | "please read before implementing" |
| Not planned, invalid, misfiled | 5 | "Misfiled by a headless plan invocation run from the wrong working directory." |
| Reopen | 1 | "Reopening, this was auto-closed by mistake" (#1156: a PR that did half the work closed the ticket) |

Absent: status questions, "what does this mean", approve or go comments, retry requests, complaints. The only outsider question is a visitor on #1250 asking whether a fix "also cover[s] that standing-rule case, or does a gap remain?" It got no reply.

Contributor A's seven comments: six are stop reports posted from their machine, one is "Operator answers to the open decisions ... Take them as recommendations, not requirements" (#2341), which shows a newcomer unsure whether they may decide.

## 4. Ticket quality at filing

- **Bodies are written by an agent.** 507 of 847 (60%) use the plan step's template (Context, Prior context inventory, Technical context, Acceptance criteria, Test surface, Edge cases, Dropped investigation items, Open Questions, Out of scope), median 26 thousand characters, largest 64 thousand. From September on it is 507 of 701. 278 more are structured by hand or agent (median 3 thousand). 60 are free text (median 3 thousand), mostly the owner's. Contributor A's tickets are the longest of all (median 34 thousand). Only contributor C wrote like a person: 395 and 799 characters.
- So the wizard's problem here is the opposite of "too little": **the ask is buried.** Bodies carry file paths, line numbers and "[context param]" markers; the one-line descriptor at the top is the only part a non-technical reader can use. A helper should read that line and the open-decision sections, and ignore the rest.
- **Underspecified despite the length:** 13 tickets stopped at intent; 192 bodies ship with a CRITICAL finding mentioned; half of the open-point tickets are unshipped.
- **Stale premises:** #2372 was re-planned because the original "was stale in three ways".
- **Duplicates and misfiles by automation:** filed twice by a second run (#2056, #1536), filed in the wrong repository (#2380), body pasted into itself (#1761).
- **Bug reports.** Agent-planned ones (259) nearly always carry evidence and acceptance criteria but only 42% say what was expected and 47% name a version. Hand-written ones (95): steps 15%, version 27%, expected 34%, environment 36%, any evidence 65%, why it matters 35%. Many open with "Found while reviewing #N", which is context only an insider has.

## 5. Lifecycle shape

- Paths: filed, then silent ship (178 of 253 shipped tickets have no comment); or filed, stopped once or more, shipped (49); or filed and closed with no reason given (52 of 117 unshipped closes since October).
- Time to close: shipped median 8.8 h (p75 27 h, p90 93 h); closed unshipped median 16 h (p90 258 h).
- Open tickets: median age 30 days; excluding frozen, 19 days.
- Needing a person: 86 issues with a stop report (10%); 9 carry `needs-human-attention`, 7 of them already shipped.
- Where time is lost: frozen tickets (103 open, 32 to 65 days), proposals waiting for a label (29 open, median 32 days), and repeat stops (#2160: 9 stops over about 2 days before shipping).

## 6. Vocabulary

- **frozen** has two unrelated meanings here: the label (work parked by policy under #1642) and "frozen acceptance tests" (tests fixed before building), as in "frozen tests failing". The second is far more common in the text. A helper must tell them apart.
- **parked, handed back, handoff, cap hit, stopped** all mean "the run ended without finishing and needs a person". Five words for one state.
- **PM, operator, session A, session B** name roles of people and agents interchangeably. "PM decisions (binding)" is usually an agent recording the maintainer's choice.
- **epic, sub-issue, member, item, ticket A/B1/B2** are used for the same thing.
- **gap gate, residual findings, open points, open questions** are four overlapping lists of undecided things.
- **shipped vs landed vs merged vs released vs "fixed on main, not yet released"** are distinguished by insiders (#1694) and would not be by anyone else.
- Nobody questions these terms in a comment. They are simply used.

## Looked for and not found

- Planner questions with tick-box choices, and people's answers to them: none (one park tick box, unanswered).
- Comments from `tehas-app` or millwright accounts; labels `tehas:question`, `tehas:blocked`, `tehas:fixer-escalated`, `tehas:refined`, `untriaged`: none.
- People asking what `frozen` means, objecting to it, or asking for a thaw: none. Contributor B's two frozen tickets have had no comment in six weeks.
- Status questions ("where is this?"), prioritise or move requests, split requests from a person: none. Splits are done by the plan step or silently.
- Hold, approve or retry expressed in words: none. They happen as labels and re-runs.
- Complaints or confusion written down by a newcomer: none beyond the hedged "recommendations, not requirements".
- Merge conflicts and review findings as stop causes on tickets: one push refusal, otherwise not visible (they live on pull requests, not in this file).
