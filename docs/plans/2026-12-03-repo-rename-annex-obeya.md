# Move the repository: tehas-obeya to tehas-annex-obeya

Plan, 2026-12-03, true after the press: the rename press fired at the
programme manager's hand at the rc mark, on the owner's acceptance.
Factory and industry reached v2.1.0-rc.1, obeya released v1.1.0-rc.2,
then the freeze held the three repository tips, then the press ran,
then the resume line lifted the freeze for obeya. Tied to the Obeya
**2.0.0 milestone** (GitHub milestone 7); the industry and factory
sides ride **v2.1** where they are needed.

The tracker is tehas-app/tehas-annex-obeya issue #488: the repository
renames to tehas-annex-obeya per the stepped plan.

## 1. Why

The owner's direction of 2026-12-02: a long-running stable factory plus
industry core, decorated with annexes and plugins. Obeya is the first
annex (tehas-industry `docs/specs/2026-12-01-ui-layer.md` section 11,
tehas-pm7's 2.1 ruling, #2105, #2224, #443). The naming already started:
`tehas-app/tehas-annex-bodyshop` exists. Renaming this repository to
`tehas-annex-obeya` says what Obeya is: an annex on the core, released
and versioned on its own line.

The 2.0.0 cycle is the right moment because #443 reworks the release
contract anyway (the `tehas-obeya-<tag>-requires.json` asset, the
declaration in the signed binary). The naming can change once, in the
same contract change, instead of twice.

## 2. What is coupled to the name today

Industry owns the slug in one place (R1), everything else mirrors it:

- `tehas-industry/crates/provision/src/layout/release.rs`:
  `OBEYA_REPO = "tehas-app/tehas-obeya"`, `OBEYA_PROGRAM = "tehas-obeya"`,
  `obeya_tarball()` builds `tehas-obeya-<tag>-linux-<arch>.tar.gz`.
- `tehas-industry/crates/service-containers/src/obeya.rs`: download and
  reachability (`is_public`, `download_release`) through `OBEYA_REPO`.
- `tehas-industry/crates/workshop/src/report.rs`: `REPO` is `OBEYA_REPO`.
  The debug filing of an issue runs against that slug in production.
- Industry docs: `docs/contract.md` (report rows), `deploy/README.md`,
  `CHANGELOG.md` (release notes, keep as history).
- This repository mirrors it in fixtures and tests, which must match
  industry's answers: `crates/obeya/src/fixture/sent.rs` (`REPORT_REPO`),
  `crates/obeya/tests/it/debug.rs`, the four `tests/industry-samples/report*.json`
  and the four `tests/golden/fixture/report*.json`,
  `prototype/index.html`, `prototype/oracle/scenarios.js` (three checks).
- Release side: `.github/workflows/release.yml` asset names
  `tehas-obeya-<tag>-...`, the minisign trusted comment
  `tehas-obeya <tag> <file>`, `scripts/pack-release.sh`,
  `scripts/make-release-key.sh` (names the repo for `gh secret`),
  `docs/releasing.md` (`gh secret`/`gh variable --repo` lines),
  `crates/obeya/Cargo.toml` (bin `tehas-obeya`, description).
- Prose: `README.md`, `AGENTS.md`, `docs/handover.md`,
  `.tehas/architecture.toml` comments. History keeps its words:
  `docs/decisions.md`, `docs/research/**`, old `docs/plans/**` are not
  rewritten. `tehas-e2e` names no slug today; re-check its manifests at
  execution.

Factory: no reference to this repository's slug found in the factory
clone. Factory changes are not needed for the rename; they ride v2.1
only if the product name changes too (item 4).

This list is a snapshot of the checked-out refs on 2026-12-03 and is
already stale for `v2.1` (tehas-pm7's ruling, 2026-12-03):
`origin/v2.1` also carries the literal slug in
`crates/workshop/tests/it/obeya_routes.rs` (assertions and the
filed-issue sentence) and in
`crates/workshop/tests/fixtures/route-snapshots.json`. At kickoff,
freeze the tips and re-derive the inventory with
`git grep -l tehas-app/tehas-obeya` across every open branch plus
`origin/v2.1`; one rename commit covers the union. Open branches merge
the renamed tip in as a new commit and resolve their conflicts as new
commits; branches do not merge ahead of the press to protect stale
literals.

## 3. Why the rename itself is cheap

- GitHub keeps 301 redirects on a rename for clones, API calls, issues,
  pull requests and release assets, for as long as no repository is
  created under the old name. Running hosts on released industry 2.0.x
  (pinned Obeya tags, old slug compiled in) keep downloading and filing
  through the redirect.
- Secrets, variables, App installations, branch protection, webhooks and
  tag protections ride the repository id, not the name. The minisign
  key in `OBEYA_MINISIGN_*` is untouched.
- No CI workflow hardcodes the slug; `tehas-obeya` there is the binary,
  which does not move in phase 1.
- Old tags and releases are never retagged or renamed (annex ruling of
  2026-12-02: no retags).

## 4. Scope: two phases

**Phase 1, at the start of the 2.0.0 cycle (recommended, do this).**
The repository is renamed; the product keeps the `tehas-obeya` binary
and asset names. Only the slug moves. The press gates the 2.0.0 kickoff
and the opening of the Obeya 2.0 branches: one cutover, no half-renamed
world (tehas-pm7, 2026-12-03). Design work that names nothing (the
#485 rooms design, the #443/#2105 design passes) may run in parallel.
The fleet held all three repo tips quiet from the rc mark to the
resume line, about twenty minutes for factory and Obeya, until the
rename commit landed for industry (tehas-pm7).

1. tehas-pm7 endorsed the timing and scope; the programme manager
   pressed the rename at the rc mark, on the owner's acceptance:
   `gh repo rename tehas-annex-obeya --repo
   tehas-app/tehas-obeya`. This is an outward-facing settings change:
   it was the press, not a branch's work. The press day was named, so
   the fleet held the tips.
2. Industry `v2.1` branch: one commit changes `OBEYA_REPO` to
   `tehas-app/tehas-annex-obeya`, with its contract tests
   (`crates/workshop/tests/it/obeya_routes.rs`, which asserts the slug
   and the filed-issue sentence, and
   `crates/workshop/tests/fixtures/route-snapshots.json` on `v2.1`),
   plus `docs/contract.md` and `deploy/README.md` lines. Its recorded
   Obeya-side samples (`crates/workshop/tests/samples/obeya/report*.json`)
   change in the same PR. Timing (tehas-pm7, 2026-12-03): the anchor is
   the press itself, not a beta or rc tag. The commit has landed on
   `v2.1`, so no release cut after the press ships whose download
   constant or filed-issue sentence points at a moved slug. The merge
   gate, landing before the first tag cut after the press, is closed;
   v2.1.0-rc.1 is already cut. Its obeya mirrors side is R-T3. Tags
   cut while the old slug was
   still the truth shipped it happily; there was no beta-blocking duty
   before press day.
3. Obeya `2.0` branches, in one pull request: `REPORT_REPO` in
   `fixture/sent.rs`, `tests/it/debug.rs`, the industry-samples and
   golden files, `prototype/index.html`, `prototype/oracle/scenarios.js`,
   `docs/releasing.md`, `scripts/make-release-key.sh`, and a dated line
   in `docs/decisions.md` logging the rename. `README.md`, `AGENTS.md`
   and `docs/handover.md` quote the product name, not the slug, which
   phase 1 keeps: they take only a line naming the repository as an
   annex, never a product rename. Hard rule 1: prototype, oracle and
   code move in the same pull request. Industry's PR lands first;
   Obeya's fixtures follow industry's answer, not the other way round.
4. Housekeeping: `git remote set-url origin` on new branches; the live
   worktrees (45 here on 2026-12-03; recount at execution) keep working
   through the redirect, no bulk sweep and no worktree removals beyond
   the standing rule.

**Phase 2, only on pm7's call: the product name.**
Renaming the program too (`tehas-annex-obeya` bin, tarball, trusted
comment, usage line, `--fixture` help text) touches both sides of the
signed contract: `OBEYA_PROGRAM` and `obeya_tarball()` in industry, the
bin name and asset names here. Do it only as part of the #443/#2105
release-contract change, so the declaration, the `requires.json` asset
and the names all flip in one release. Old pinned tags keep the old
name forever, which is fine because industry pins tags and the slug
redirects; the first v2 tag carries the new name. If pm7 declines
phase 2, phase 1 stands alone. tehas-pm7 (2026-12-03): phase 2 rides
#443/#2105 on the manager's call, and will not be called before the
press settles.

## 5. Checks before the pull requests open

Per AGENTS.md, on both sides: `cargo fmt --all --check`, `cargo clippy
--locked --all-targets -- -D warnings`, `cargo test --locked`; pages:
`node --test`, tsc; the oracle on the prototype and on the built one;
`test:browser`; `python3 -I scripts/architecture.py` (only comment
strings move, no count may change) and its tests. Fresh worktrees at the
origin ref for any measurement, per the standing survey rule.

## 6. Risks and open questions

- N1 (pm7): ruled 2026-12-03, on the delivery-order questions: the
  press is the timing anchor, not a beta or rc tag; the press gates
  the 2.0.0 kickoff and the Obeya 2.0 branches; phase 1 is
  factory-free; in-flight branches are folded by the rename commit,
  they do not merge ahead of the press. Phase 2 will not be called
  before the press settles. A rename is reversible only by renaming
  back, and the old name stays redirected, so it is nearly one-way.
- N2 (owner): never create a repository under `tehas-obeya` again, or
  every redirect and every pinned old download dies. If in doubt, keep
  the name reserved.
- N3: the debug filing is fail-closed and polite about a wrong repo
  ("cannot open issues"); after the rename the old slug still works via
  redirect, but the industry constant should be current before the next
  industry release so the sentence and the asset match the truth.
- N4: sweep `tehas-docs`, `tehas-standard`, `tehas-e2e` manifests and
  the handover notes at execution time; anything that quotes the slug
  gets one dated correction line, not a rewrite.

## 7. Sequence in short

The press fired at the rc mark: factory and industry reached
v2.1.0-rc.1, obeya released v1.1.0-rc.2, the freeze held the three
repository tips, the programme manager pressed at the owner's
acceptance, and the resume line lifted the freeze for obeya. The tips
were held from the rc mark to the resume line, about twenty minutes
for factory and Obeya, until the rename commit landed for industry.
pm7's delivery-order ruling arrived 2026-12-03 (N1): the press gates
the 2.0.0 kickoff and the Obeya 2.0 branches. At kickoff
the tips are frozen and the inventory re-derived from every open branch
plus `origin/v2.1` with `git grep -l tehas-app/tehas-obeya`. Industry
v2.1 took the constant, its tests, its samples and the route snapshots;
the commit has landed, and v2.1.0-rc.1 is already cut. Obeya 2.0
branches open, and one pull request takes the mirrors, prototype and
oracle: it waits for the 2.0 base cut and lands before the finals.
Open branches merge the renamed tip in as a new commit, conflicts
resolved as new commits. Remotes tidied as branches are born. Phase 2,
if pm7 calls it after the press settles, rides #443's release-contract
change and lands with the first v2 tag.
