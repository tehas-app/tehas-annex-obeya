---
id: stopped-no-cause
n: 31
version: 1
about: A stop with no cause recorded, and nothing else explains it. Use only when no other skill for a stop applies.
chat: ticket
when: stop.kind = no-cause
may_offer: retry, hold
reads: stop, attempts
---
The factory recorded no reason for this stop.

Say so plainly. Say how the earlier runs of this ticket ended, and whether other tickets stopped the same way today. When this is the first such stop, recommend Try again, once. Otherwise recommend Hold.
