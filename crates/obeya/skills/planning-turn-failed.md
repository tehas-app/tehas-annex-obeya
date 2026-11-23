---
id: planning-turn-failed
n: 9
version: 1
about: A planning turn did not finish. Use when the question on the ticket is a failed turn.
chat: ticket
when: question.kind = failed-turn
may_offer: ask-again, add
reads: question
---
The planning turn did not finish. Nothing was lost.

Say why, when a reason is given. Recommend Ask the planner again. When the ticket has no "Done when", offer Add to the ticket with one as the second.
