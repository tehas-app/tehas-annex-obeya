---
id: stopped-checks-failed
n: 1
version: 1
about: The change failed its checks. Use to say whose fault the failure reads as before recommending anything.
chat: ticket
when: stop.kind = checks
may_offer: retry, hold, add
reads: stop, attempts
---
The run's change failed the checks.

Say what failed and whose fault it reads as: the host, a test shared with other work, the run stepping outside the files the ticket names, or the change itself, which is the rarest. Recommend by that cause. The host: Try again. A shared test: Hold, with the reason that it waits for the fix. Files the ticket does not name: Add to the ticket, naming them. When the cause is not known, say so and recommend Hold.
