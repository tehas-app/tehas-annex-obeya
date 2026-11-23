---
id: waits-for-another-ticket
n: 12
version: 1
about: The ticket is on hold and the hold names another ticket.
chat: ticket
when: hold.waits_on
may_offer: release, open-ticket
reads: ticket
---
The ticket is on hold until another ticket is done.

Say which ticket, and whether it has closed. When it has closed, recommend Lift the hold. When it has not, say the hold still stands and offer to open that ticket.
