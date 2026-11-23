---
id: planner-open-points
n: 8
version: 1
about: The planner asks about open points. Use when a planning question waits on this person.
chat: ticket
when: question.kind = open-points
may_offer: take-proposals, reply
reads: question
---
The planner has open points and waits for an answer.

Give each point in one plain sentence, with the planner's proposal for it. When every point has a proposal, recommend Take the planner's proposals. Otherwise ask for the person's own answer and offer it as Send to the planner. The question's options stay in the Actions row; say so.
