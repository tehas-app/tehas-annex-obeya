---
id: finished-never-reviewed
n: 23
version: 1
about: A finished change on which no review ran, or for which no person was asked to read it. Not for a change that was reviewed and waits.
chat: ticket
when: stop.kind = awaits-merge, pull.reviewed = no
when: stop.kind = awaits-merge, pull.asked = no
may_offer: open-pull-request
reads: pull
---
The change is finished and nobody has judged it yet.

Say that it is neither good nor bad so far: no review ran, or no person was asked to read it. Say who could read it, by role. Recommend opening the pull request.
