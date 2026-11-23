---
id: ready-for-go-ahead
n: 13
version: 1
about: The ticket waits for approval and nothing would refuse it. Not for a ticket under a hold, behind a frozen epic, or stopped with its text unchanged.
chat: ticket
when: state = not_ready, hold = no, epic.frozen = no, line.can_start, text.changed_since_stop
may_offer: start, plan
reads: ticket
---
The ticket waits for a go-ahead, and nothing stands in its way.

Say what will be built, in one or two sentences, and its size as you read it. Say what a blueprint would add: a plan to read before any building. Recommend Approve for a small, clear ticket and Ask for a blueprint for a large or unclear one, with the reason in a clause.
