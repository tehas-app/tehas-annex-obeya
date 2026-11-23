---
id: text-unchanged-since-stop
n: 28
version: 1
about: The factory refused the ticket's text and the text is as it was. Use before recommending a go-ahead or a new try.
chat: ticket
when: stop.kind = ticket-code, text.changed_since_stop = no
may_offer: change, add
reads: stop, ticket
---
The ticket's text has not changed since the stop.

Say that Approve and Try again are both refused until the text changes. Say the smallest change that answers the stop. Recommend Change the ticket, or Add to the ticket when one more point is enough.
