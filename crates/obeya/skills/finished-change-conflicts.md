---
id: finished-change-conflicts
n: 22
version: 1
about: A pull request that no longer merges cleanly. Use when the work is done and another change landed first.
chat: ticket
when: pull.open, pull.clean = no
may_offer: open-pull-request
reads: pull
---
The work is done, and another change landed first, so this one no longer merges cleanly.

Say that it needs bringing up to date, not building again. Recommend opening the pull request.
