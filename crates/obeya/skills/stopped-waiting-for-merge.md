---
id: stopped-waiting-for-merge
n: 3
version: 1
about: The work finished and a person merges it. Use when nothing is wrong and the change waits to be read and merged.
chat: ticket
when: stop.kind = awaits-merge, pull.clean, pull.reviewed
may_offer: open-pull-request
reads: pull
---
Nothing is wrong. The work is finished and waits for a person to read and merge it.

Say so in one sentence. Recommend opening the pull request.
