# Rename to tehas-annex-obeya: the ticket plan for the v2.1 line

Dated 2026-12-03, true after the press. Companion to
`2026-12-03-repo-rename-annex-obeya.md`, which holds the why and the
risk notes. This file is the stepped form a pm creates tickets from:
industry takes one rename commit on `v2.1`, Obeya takes one mirror
pull request on the 2.0 branches, factory takes none in phase 1. It
carries tehas-pm7's delivery-order ruling of 2026-12-03: the press
itself is the timing anchor, the press gates the 2.0.0 kickoff and the
Obeya 2.0 branches, in-flight branches are folded by the rename
commit.

The tracker is tehas-app/tehas-annex-obeya issue #488: the repository
renames to tehas-annex-obeya per the stepped plan.

Milestones: Obeya GitHub milestone 7 (2.0.0). Industry tickets carry
the v2.1 label the branch uses. One owner per ticket. The press (R-T4)
is not a branch's ticket.

## R-T1: kickoff inventory and tip freeze

- Repos: tehas-industry, tehas-annex-obeya. Branch: none, it measures.
- Scope:
  - Fresh worktrees at the origin refs, per the standing survey rule.
    Never a shared or stale checkout.
  - The tips were frozen for the press: tehas-pm7 held the fleet quiet
    on all three repo tips from the rc mark to the resume line, about
    twenty minutes for factory and Obeya, until the rename commit
    landed for industry.
  - Run `git grep -l tehas-app/tehas-obeya` across every open branch
    plus `origin/v2.1` in industry, and across open branches plus the
    2.0 base in Obeya.
  - Produce the union list. The section 2 list in the parent plan is a
    2026-12-03 snapshot, not the truth. Known `v2.1` additions beyond
    it: `crates/workshop/tests/it/obeya_routes.rs` (slug assertions
    and the filed-issue sentence) and
    `crates/workshop/tests/fixtures/route-snapshots.json`.
- Accept: the union list posted in the ticket; every later ticket's
  file list drawn from it, not from the plan's snapshot.

## R-T2: industry rename commit on v2.1

- Repo: tehas-industry, one commit on a branch off `v2.1`.
- Depends on: R-T1. Landed: the commit is on `v2.1`. Its merge gate,
  landing on `v2.1` before the first tag cut after the press, is
  closed; v2.1.0-rc.1 is already cut. Its obeya mirrors side is R-T3.
- Scope (confirm each against the R-T1 union list):
  - `crates/provision/src/layout/release.rs`: `OBEYA_REPO` to
    `tehas-app/tehas-annex-obeya`. `OBEYA_PROGRAM` and
    `obeya_tarball()` do not move: phase 1 keeps the product name.
  - `crates/workshop/tests/it/obeya_routes.rs`: the slug assertions
    and the asserted sentence "Your account cannot open issues in
    tehas-app/tehas-obeya." follow the new slug.
  - `crates/workshop/tests/fixtures/route-snapshots.json` (`v2.1`
    only).
  - The four recorded samples
    `crates/workshop/tests/samples/obeya/report*.json`.
  - `docs/contract.md` report rows and `deploy/README.md` lines.
  - `CHANGELOG.md`: one new dated line. History keeps its words.
  - `crates/service-containers/src/obeya.rs` and
    `crates/workshop/src/report.rs` follow `OBEYA_REPO` through the
    constant: no code change, their contract tests must prove it.
  - Any further file the R-T1 union names on `v2.1`.
- Accept: `cargo fmt --all --check`, `cargo clippy --locked
  --all-targets -- -D warnings` and `cargo test --locked` green, in a
  temp `HOME` per the standing industry rule until industry #1873
  landed. After merge, `git grep tehas-app/tehas-obeya origin/v2.1`
  returns only `CHANGELOG.md` history.

## R-T3: Obeya mirror pull request on the 2.0 branches

- Repo: tehas-annex-obeya, one pull request against the 2.0 base.
- Depends on: R-T2 landed. R-T3 waits for the 2.0 base cut and lands
  before the finals, not simply after R-T2's landing. Obeya's fixtures
  follow industry's answer, never the other way round.
- Scope:
  - `crates/obeya/src/fixture/sent.rs` (`REPORT_REPO`; `world.rs`
    takes it through the import), `crates/obeya/tests/it/debug.rs`,
    the four `crates/obeya/tests/industry-samples/report*.json` and
    the four `crates/obeya/tests/golden/fixture/report*.json`.
  - `prototype/index.html` and `prototype/oracle/scenarios.js` (the
    three filing checks), in the same pull request as the code:
    hard rule 1.
  - `docs/releasing.md` (`gh secret`/`gh variable --repo` lines) and
    `scripts/make-release-key.sh`.
  - A dated line in `docs/decisions.md` logging the rename.
  - `README.md`, `AGENTS.md`, `docs/handover.md`: one line naming the
    repository as an annex. They quote the product name, which phase
    1 keeps: no product rename in prose.
  - `.github/workflows/*`: no change. Their `tehas-obeya` is the
    binary and the asset name, which phase 1 keeps.
- Accept: the full AGENTS.md gate, the oracle on the prototype and on
  the built Obeya, `test:browser`, and
  `python3 -I scripts/architecture.py` with no count moved (only
  comment and fixture strings change) plus its own tests.

## R-T4: the press (the programme manager pressed, on the owner's acceptance)

- Not a branch's ticket. The programme manager pressed at the owner's
  acceptance, at the rc mark. The three repository tips were held from
  the rc mark to the resume line, about twenty minutes for factory and
  Obeya, until the rename commit landed for industry.
- Scope:
  - The programme manager, at the owner's acceptance:
    `gh repo rename tehas-annex-obeya --repo tehas-app/tehas-obeya`.
  - R-T2 is landed on `v2.1`; v2.1.0-rc.1 is already cut, so no tag
    is held for it.
  - Never create a repository under `tehas-obeya` again, or every
    redirect and every pinned old download dies. The name stays
    reserved.
- Accept: `gh repo view tehas-app/tehas-annex-obeya` is the live
  page; an old-slug API call answers 301; a pinned release asset
  downloads through the redirect; the `OBEYA_MINISIGN_*` secrets and
  tag protections ride the repository id unchanged.

## R-T5: after-press verification

- Repo: tehas-industry (the filing side) and tehas-annex-obeya (the
  fixture side). One branch.
- Depends on: R-T4.
- Scope:
  - The debug filing end to end files in the new slug and the
    sentence matches the truth (it is fail-closed and polite about a
    wrong repo, so a stale constant would read fine and be wrong).
  - `service-containers` `is_public` and `download_release` reach a
    pinned old tag through the redirect.
  - `git grep -l tehas-app/tehas-obeya` across both repos returns
    only history files and the dated logging lines.
- Accept: the checks above, recorded in the ticket.

## R-T6: branch merge sweep

- Repo: tehas-industry, then tehas-annex-obeya. Every open branch
  owner.
- Depends on: R-T4.
- Scope:
  - Branches cut before the press merge the renamed tip in as a new
    commit. Their conflicts are theirs to resolve as new commits, and
    the branch is never rebased or force-pushed.
  - Branches do not merge ahead of the press to protect stale literals
    (tehas-pm7 ruling). The rename commit folds open branches that
    carry the old slug (for example `surface-draft` and
    `fix-1081-creds-fail-closed` carried it in
    `crates/industry/src/host/release.rs` and
    `crates/industry/tests/it/obeya.rs` where `origin/v2.1` did not);
    R-T1's grep is what finds the live set at kickoff.
- Accept: no open branch merges with the old slug in it after the
  press.

## R-T7: the neighbours

- Repos: tehas-docs, tehas-standard, tehas-e2e, plus handover notes.
- Depends on: R-T4.
- Scope: manifests and notes that quote the slug get one dated
  correction line each, no history rewrite. `tehas-e2e` names no slug
  today; re-check its manifests at execution.
- Accept: the grep of R-T5 over these repos returns only dated lines.

## R-T8: phase 2, the product name (do not create yet)

- Blocked until tehas-pm7 calls phase 2, which rides the #443/#2105
  release-contract change and lands with the first v2 tag, and which
  pm7 will not call before the press settles.
- Scope, when called: `OBEYA_PROGRAM` and `obeya_tarball()` in
  industry, the bin name in `crates/obeya/Cargo.toml`, the asset
  names and the minisign trusted comment in `.github/workflows/release.yml`
  and `scripts/pack-release.sh`, the usage line and `--fixture` help
  text. Old pinned tags keep the old name forever; industry pins tags
  and the slug redirects, so that is safe.
- This ticket exists as a placeholder so nobody opens a piecemeal
  product rename early.

## Sequence in one line

R-T1 at kickoff, at the rc mark, ahead of the press. R-T2 has landed
on `v2.1`, and v2.1.0-rc.1 is already cut. The programme manager
pressed (R-T4), on the owner's acceptance. R-T3 waits for the 2.0
base cut and lands before the finals. R-T5 verifies the press. R-T6
merges the renamed tip into the branches. R-T7 tidies the neighbours.
R-T8 stays blocked on pm7.
