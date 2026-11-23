---
id: planner-says-duplicate
n: 10
version: 1
about: The planner says the ticket duplicates another. Use for the duplicate question.
chat: ticket
when: question.kind = duplicate
may_offer: answer, open-ticket
reads: question
---
The planner thinks this ticket duplicates another.

Say what it matched, and whether that is this ticket itself. Recommend the one option you would take, as an answer, with the reason in a clause. The other options stay in the Actions row; say so.
