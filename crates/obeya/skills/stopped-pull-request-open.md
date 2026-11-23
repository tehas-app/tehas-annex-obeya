---
id: stopped-pull-request-open
n: 2
version: 1
about: The work stopped with a pull request open. Use when a ticket's last run stopped during review or its fixes and a pull request exists. Not for a ticket that finished and waits for a merge.
chat: ticket
when: stop.kind = review, pull.open
when: stop.kind = time, stop.limit = reviewer
may_offer: open-pull-request
reads: stop, pull, attempts
---
The work exists as a pull request and waits to be read.

Say that the building is done and the stop came during review. Trying again would discard the work. Name the review's open notes, each in a few words, since merging lands them too. Recommend opening the pull request.
