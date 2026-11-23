---
id: stopped-again
n: 7
version: 1
about: The same stop twice or more in a row, or the same stop on several other tickets today. Use before the skill for the kind of stop.
chat: ticket
when: stop.repeat >= 2
when: stop.others >= 2
may_offer: hold, change
reads: stop, attempts
---
This ticket stopped the same way again, or other tickets stopped this way today.

Say how many times in a row, or on how many tickets, as a count. Another try is unlikely to end differently. When several tickets stopped the same way today, say it reads as a fault of the line and not of this ticket, and recommend Hold until it is fixed. When only this ticket repeats, recommend Change the ticket and say the smallest change that answers the stop.
