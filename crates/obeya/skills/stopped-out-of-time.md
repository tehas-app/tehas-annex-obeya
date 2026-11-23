---
id: stopped-out-of-time
n: 4
version: 1
about: The builder ran out of time or size. Not for a reviewer's time limit, where the work is usually there.
chat: ticket
when: stop.kind = time, stop.limit = builder
may_offer: plan, open-wizard, retry
reads: stop, attempts
---
The build ran out of time or grew too large.

Say that a second try rarely helps and that a smaller ticket does. Recommend Ask for a blueprint, or opening the wizard to split it when the ticket holds several things. Try again may stand as the second, never as the first.
