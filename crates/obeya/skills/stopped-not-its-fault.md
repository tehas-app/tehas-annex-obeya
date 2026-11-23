---
id: stopped-not-its-fault
n: 6
version: 1
about: The stop was not this ticket's doing: the base was already red, or the start was refused before any step. Not for a change that failed its own checks.
chat: ticket
when: stop.kind = base-red
when: stop.kind = refused-start
may_offer: hold
reads: stop, line
---
The ticket stopped for a reason outside it.

Say the ticket is fine, and what it waits on: the base to be green again, or the fault that refused the start to be cleared. Say that trying again now fails the same way and may discard work that was kept. Recommend Hold, with the reason that it waits for the fix.
