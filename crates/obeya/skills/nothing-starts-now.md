---
id: nothing-starts-now
n: 25
version: 1
about: No ticket can start on the line now, or this ticket sits behind a frozen epic. Use before recommending any press that starts work.
chat: ticket
when: line.can_start = no
when: epic.frozen
may_offer: none
reads: line
---
Nothing starts for this ticket now.

Say why, as you read it this turn: the line is drained, held or at its limit, or the ticket's epic is being worked on. Say what would lift it, when that is given. Say the ticket itself is fine as it is. Offer no press: none would act.
