# Handover: take the Claude trailers out of tehas-obeya's history

Date: 2026-11-21. Status: cancelled (the owner, 2026-11-22). No
rewrite of tehas-obeya's history. The owner's decision of 2026-11-21
stands: the existing history on main, on `refactor/coding-standard-v2`
and in the tags stays as it is, and only new commits leave out the
trailers. Nothing below is to be carried out, and no one force-pushes
to tehas-obeya. The text is kept as a record of what was planned.

## What and why

The owner's rule, since 2026-11-20: no Claude promotion lands anywhere in
a tehas-family repository. That means no `Co-Authored-By: Claude ...`
trailer, and no "Generated with Claude Code" line in commits, pull
request bodies, squash bodies, tag messages or release notes. New work
follows it. The history from before the rule does not:

- On main at v0.6.3, 96 of about 167 commits carry a
  `Co-Authored-By: Claude` trailer. No commit has a "Generated with" line.
- The other tehas-app repositories have already been rewritten
  (tehas-industry, tehas-settings, tehas-docs, buzzword-buster,
  cypress-realworld-app and others). Their old-to-new maps are in
  `/tmp/claude-1000/om-purge-maps/` on the owner's machine.

It is cosmetic. The code does not change: every tree stays identical, and
only commit messages are rewritten.

## Why it waits

A history rewrite changes every commit id from the first rewritten commit
on, so any branch made from the old history is stranded. The coding
standard v2 work runs on a long branch forked from v0.6.3. Rewriting
before that branch merges would strand it. So the rewrite runs after the
merge, when nothing is in flight.

## Before it starts

1. `refactor/coding-standard-v2` has merged into main, and v1.0.0 is
   tagged, released and deployed.
2. No pull request is open on tehas-obeya, and no session has unpushed
   Obeya work. Ask on the sessions list and wait for answers. The
   overseer of the coding standard v2 effort (tehas-docs-fa) and the
   industry operations session should know the window.
3. Tell every session that works on Obeya to push or stash its branches,
   and to make no pushes until the rewrite is done.

## The procedure

The same one used for the other repositories (tehas-om-a5's):

1. A fresh mirror clone of tehas-app/tehas-obeya.
2. `git filter-repo` on commit messages only. Remove each
   `Co-Authored-By:` line that names Claude, and a "Generated with Claude
   Code" line if any. Leave every other trailer and every word of the
   messages as they are.
3. Check: for every branch tip and every tag, the tree before and after
   is the same (`git rev-parse <ref>^{tree}` on both). Stop if any
   differs.
4. Keep every tag name (v0.1.0 to v1.0.0), moved to its rewritten commit.
   Annotated tags keep their message ("tehas-obeya vX.Y.Z") and tagger.
5. Force-push heads and tags.
6. Write the old-to-new map, one "old new" pair per line with full ids,
   for the commits that changed, to
   `/tmp/claude-1000/om-purge-maps/tehas-obeya.map`. Keep it local, never
   in a gist: the map describes a private repository. A commit not in the
   map kept its id.

## What stays valid, and what to check after

- **Releases.** GitHub's releases stay attached to their tag names. The
  signed assets (`.tar.gz`, `.minisig`, `.sha256`) are files of the
  release, not of the history, so they stay valid. Check that
  `gh release view vX.Y.Z` still lists the six assets for the latest few.
- **Settings.** tehas-settings pins Obeya by tag (`[obeya.release] tag`
  in `industry/industry.toml`), not by commit, so nothing there changes.
  Run `sudo industry doctor` on koala afterwards to be sure.
- **The vendored kit.** `vendor/tehas/MANIFEST` names a tehas commit, not
  an Obeya one, so it is untouched.
- **Docs that cite Obeya commit ids.** Re-point these with the map:
  - `docs/handover.md` (about 20 ids);
  - `docs/specs/2026-11-18-obeya.md` (about 9);
  - `docs/plans/2026-11-21-coding-standard-v2.md` (4);
  - `docs/decisions.md` (3);
  - `docs/architecture.md` (2).
  Where an id is not in the map, it did not change. Cite by pull request
  number where you can, as those never change. The tehas-docs wiki also
  cites Obeya commits; its keepers re-point them the same way.
- **Worktrees and clones.** Everyone fetches, then
  `git reset --hard origin/main`, or re-clones. Never merge the old
  history back in. Old worktrees of merged branches can simply be removed.

## Done when

- No commit on any branch or tag carries a Claude trailer
  (`git log --all --format=%B | grep -ci "co-authored-by: claude"` gives 0).
- Every tree is the same as before, every tag name is there, and the
  releases list their assets.
- The docs above cite the new ids or pull request numbers.
- Every Obeya session has reset to the new main.
