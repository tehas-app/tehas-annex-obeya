# Architecture rubric

What a grader reads. The grader sees the code at one commit and this
page, nothing else: not the plan, not the session that wrote the code.
The rules are coding standard v2 (tehas-docs,
`wiki/decisions/architecture-method.md`). The checks that hold what a
grep can hold are in `architecture.toml`; run them with
`python3 -I scripts/architecture.py --force`.

## The rules

| Rule | Must hold |
| --- | --- |
| R1 One owner per piece of knowledge | A supplier's paths, fields, headers; a file's layout; a set of state words: each written in one module |
| R2 Ports in our terms | Outside systems behind traits named for what Obeya needs, not `call(method, path, Value)`; the adapter alone knows the supplier |
| R3 Pure core | Decisions are pure functions; effects at the edge |
| R4 Typed seams | No `serde_json::Value` across a seam; parse at the edge, every read field required, refuse what does not parse |
| R5 Deep modules (should) | Small public surface against what a module hides; group by knowledge, not by kind of code; no pass-throughs |
| R6 Failures in the adapter | Time limits, retries, edge cases as normal answers inside the adapter; a few named outcomes out of it |
| R7 Tests at the interface | Tests and the fixture drive the ports, never the supplier's paths; adapters have contract tests on recorded samples |
| R8 Inward dependencies | The core uses nothing of the shell or the adapters; the crate graph holds it once there are crates |
| R9 Expand, then contract | A new form beside the old, callers moved, the old removed |
| R10 Small steps | Behaviour kept; each step its own pull request |

## Grading

Each rule gets one band. The grade is the ten bands, never a sum.

| Band | Score | Means |
| --- | --- | --- |
| `absent` | 0 | The code breaks the rule widely, and nothing measures it |
| `partial` | 0.25 | Holds in some modules; the breaks are not listed |
| `mostly` | 0.75 | Holds except listed breaks, each counted in the test or written in `docs/architecture.md` |
| `met` | 1 | Holds, or holds to a written floor, and CI checks it where it can |

Pass lines: **adopting**, every rule `partial` or better with the test in
CI and the map written; **conformant**, R1 to R4 and R6 to R10 `met` and
R5 `mostly` or better.

Each band names its evidence: a count, a file and line, a test. A person
confirms the grade.

R10 is the exception to "the code at one commit": whether behaviour was
kept and each step was its own pull request is not in the code. A person
grades R10, outside the fresh reviewer's pass, from the list of merged
pull requests for the plan's steps and the oracle run on each. The fresh
reviewer leaves R10 `not graded`.
