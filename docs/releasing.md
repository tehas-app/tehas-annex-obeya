# Releasing

How a release of tehas-obeya is made, how tehas-industry takes it, and how
the vendored tehas files are kept. Final tags and deploys are the owner's
(AGENTS.md, rule 7). Alphas, betas and release candidates are tagged by the
programme manager under the owner's grant.

## What a release is

A tag `vX.Y.Z`, an alpha `vX.Y.Z-alpha.N`, a beta `vX.Y.Z-beta.N` or a release candidate `vX.Y.Z-rc.N` runs `.github/workflows/release.yml`. An alpha, a beta or a release candidate is published as a pre-release, so it is never the latest release. The programme manager tags alphas, betas and release candidates, each on its exact commit once its gates are met. The owner tags finals. The stages are in `scripts/release-version.sh`, and `scripts/pack-release_test.sh` fails when `release.yml`'s tag filter lists others. An alpha may carry the vendored tehas files unsigned, from one exact commit on tehas's v2 branch, checked against that commit fetched again (`scripts/tehas.py check --branch --again`); a beta or a final needs a signed tehas release (the owner, 2026-11-24), and so does a release candidate (tehas-8d's ruling, 2026-11-29). It runs the gate
(`check.yml`). A final and a release candidate run the Kani proofs after
the gate, at the pinned Kani version, on the tag's exact commit: nothing
publishes before every proof has passed. An alpha and a beta skip the
proofs, and pull requests never run them.

A release is built on one machine and signed on another. The job `build`
checks that the tag is the version in `crates/obeya/Cargo.toml`, pulls the
vendored tehas release again and compares, builds `tehas-obeya` static
(musl) for x86_64 and aarch64, packs each, and writes the requires file
once. It hands on those three files and their sums. The job `release` waits
for its approval, takes the three files, compares each with its sum, writes
the `.sha256` files, signs, and publishes the tag's release. It builds
nothing. The files are kept for a week: a run approved later has to be
started again as a whole. A run whose tag is released already stops before
it signs. When publishing fails, delete the draft it left and run the job
`release` again alone. The release has these assets:

| Asset | What |
| --- | --- |
| `tehas-obeya-vX.Y.Z-linux-ARCH.tar.gz` | the annex package: `tehas-obeya` at the top, 0755, and the room plugin, the one embedded plugin, under `plugin/room/` (below), everything owned by root |
| `tehas-obeya-vX.Y.Z-linux-ARCH.tar.gz.sha256` | its hash, for `sha256sum -c` |
| `tehas-obeya-vX.Y.Z-linux-ARCH.tar.gz.minisig` | its minisign signature |
| `tehas-obeya-vX.Y.Z-requires.json` | once per release: the industry API versions this Obeya needs and serves, the x86_64 program's own `tehas-obeya requires --json`, one line and its newline |
| `tehas-obeya-vX.Y.Z-requires.json.minisig` | its minisign signature |

ARCH is `x86_64` or `aarch64`. Each signature's trusted comment is
`tehas-obeya <tag> <file>`, where `<file>` is the asset's full name: the
requires file's is `tehas-obeya <tag> tehas-obeya-<tag>-requires.json`,
the form industry's `verify_obeya` already checks.
`industry annex apply obeya` downloads the three files of each
architecture of the tag its settings pin, checks the signature and the
trusted comment with Obeya's public key, and unpacks `tehas-obeya` by
that name. From industry 2.1 it also reads `plugin/` out of the same
checked tarball and keeps the set of embedded plugins it vouches for
(tehas-app/tehas-industry#2527), and the workshop serves and frames their
views (tehas-app/tehas-industry#2528). The requires file is there for industry to read before it
installs a release (tehas-app/tehas-industry#2105, step 3); Obeya's
`NEEDS` and `SERVES`, in `crates/adapters/src/industry/needs.rs`, are its
content, and its shape is `{"requires":1,"apis":{...},"serves":{...}}`
with all three keys always present.
Beside the program, the tarball carries only the room plugin; what the
program answers with is inside it.

### The room plugin in the tarball

The plugin travels inside each architecture's tarball, never as an asset
of its own, so it is signed with the program and cannot be taken from
another build (decisions D44 and D47; the plugin standard std4, sections
3a and 11). The same bytes are in both tarballs. `plugin/room/` holds what a
plugin release package holds at its root, and nothing else:

- `tehas-plugin.json`, the source manifest with three fields the release
  writes: `requires.annex` `{"obeya": "X.Y"}`, the tag's `<major>.<minor>`
  (`2.0` for `v2.0.0-rc.3`), `repo_id`, the repository's immutable id
  (GitHub's node id, `R_kgDOVzcirw`), and `commit`, the tag's commit in 40
  hex. The source manifest names none of the three: a host refuses them in
  a manifest outside an annex package.
- `dist/licences/`, the licence texts of what the package holds
  (tehas-app/tehas-annex-obeya#677): `OBEYA.txt`, this repository's `LICENSE` and
  `NOTICE`; `CRATES.txt`, each crate from outside that the program is built
  from; `LIBC.txt`, the texts of musl and of zig's compiler-rt, taken from the
  zig that links them in; `RUST.html`, the toolchain's words of Rust's library;
  `SOLID.txt`, of the Solid that the view loads.
  `scripts/licences.py` makes them from the locked sources once the room is
  built, and none is kept by hand. A crate with no licence file stops the
  release by name, and the pack refuses a tree without one of the five.
- `dist/`, the built plugin, less any `node_modules`, `prototype` or
  `tests` in it. The prototype and its oracle stay in the repository.
- `tehas-package.sha256`, the index: every other file of the folder, the
  manifest among them, one `sha256sum` line each, sorted by path as bytes.
  Its own sha256 is the plugin's package digest, which industry's vouched
  set names.

Industry refuses the whole tarball when any of this does not hold, before
it touches a container.


The publishing job waits in the release environment until someone it names
approves the run: the programme manager approves the alpha, beta and release
candidate runs it tags (the owner's grant, 2026-12-01), and the owner
approves a final.

Both jobs ask whether the tag's commit stands on `main` and stop where it
does not. Whoever approves the run looks at that too.

`release.yml`, `check.yml`, `scripts/sign-release.sh` and
`scripts/release-version.sh` decide how a release is checked and signed: a
pull request that changes one names it in its text.

Right after publishing, compare the text of the release's page with the
text you wrote for it: the signatures hold the files, not the text.

The scripts the workflow runs, the first and the last in the job `build` and
the second in the job `release`; they also run by hand:

- `scripts/pack-release.sh TAG DIST ARCH PROGRAM` packs one architecture.
  The x86_64 pack also writes the requires file from `PROGRAM requires
  --json`, and stops with 1 when the program fails, says nothing, or says
  anything but one line starting `{"requires":1,`. Each pack also puts
  the room plugin in the tarball under `plugin/room/`, as above, from the
  built `plugin/room/dist/`, which the workflow builds first. It takes
  `repo_id` from `OBEYA_REPO_ID` and `commit` from `OBEYA_COMMIT` in the
  environment, which the workflow sets from the repository and the tag,
  and stops with 1 when either is missing or malformed. The plugin is
  packed from one list of dist/'s files, the list the manifest is checked
  against and the index is written from. A source manifest that names
  `requires.annex`, `repo_id` or `commit`, needs another `requires.obeya`
  than the tag's `<major>.<minor>`, or names a `dist/` file
  that is not on that list stops it with 1, and so does a link anywhere
  under `dist/`, `dist/` itself among them, or anything there but a
  regular file or a folder (a FIFO, a socket, a device). A dot file or
  dot folder in what is packed (`dist/.env`) is refused, not left out, so
  `plugin/room/` holds the manifest, the index and the regular, non dot
  files under `dist/` alone. A path the manifest gives, a view's or a
  hook's entry, the driver, a skill or a module's path or source, that is
  not under `dist/`, or that climbs (`..`) or starts with `/`, stops it
  with 1 too, as the package carries `dist/` alone. A tree without
  `plugin/room` packs the program alone, and the x86_64 pack says the
  plugin was left out.
- `scripts/sign-release.sh TAG DIST SECRET_KEY_FILE PUBLIC_KEY_FILE` signs
  each tarball of TAG in DIST, the plugin inside it included, and its
  requires file, which must be there, and checks each signature.
- `scripts/pack-release_test.sh` checks both, and also the version and tag
  forms, which tehas check a version's kit gets, and the stage comparison:
  that `release.yml`'s tag filter lists the final and the stages of
  `scripts/release-version.sh`, and nothing else. The comparison reads
  every `    tags: [...]` line of the workflow, not only the push filter,
  reads no `tags-ignore`, and reads `release_stage`, not what the
  functions accept, so a decoy line, a `tags-ignore` or a function widened
  past `release_stage` can pass it. It packs a stub program that answers
  `requires --json`: the x86_64 pack writes that answer byte for byte,
  the aarch64 pack none, and a stub that fails or answers wrongly stops
  the pack. With `minisign` on PATH it signs with a throwaway key made in
  a temporary directory and removed after, and checks each trusted
  comment, the requires file's included. The gate runs it. It ends with
  `scripts/release-jobs_test.sh`, which reads what the two jobs of
  `release.yml` may hold and run, and tries the steps that take the build's
  files and sign them: a changed, older, added or missing file, a link and
  an empty sum are each refused.

## The owner's one-time steps

Obeya's releases are signed with Obeya's own key, not industry's and not
tehas's. Industry never holds its secret half.

`scripts/make-release-key.sh` does steps 1 and 2 in one run and prints the
public half for step 3. By hand:

1. Make the key pair, on a machine of your own, with minisign 0.12:

   ```
   minisign -G -p obeya-minisign.pub -s obeya-minisign.key
   ```

   It asks for the key's password twice. A release needs one: the workflow
   reads it from the secret `OBEYA_MINISIGN_PASSWORD` and gives it to
   minisign on standard input, never on a command line. A key made without
   one (`-W`, before 2026-11-25) gets one with `minisign -C -s
   obeya-minisign.key`; its public half does not change. Keep
   `obeya-minisign.key` where you keep other secrets, and never in a
   repository.

2. Store the key, its password and the public half in tehas-obeya's
   settings on GitHub. The key goes in from a file on standard input and the
   password is typed at gh's prompt, so neither is on a command line:

   ```
   gh secret set OBEYA_MINISIGN_SECRET_KEY --env release --repo tehas-app/tehas-annex-obeya < obeya-minisign.key
   gh secret set OBEYA_MINISIGN_PASSWORD --env release --repo tehas-app/tehas-annex-obeya
   gh variable set OBEYA_MINISIGN_PUBLIC_KEY --repo tehas-app/tehas-annex-obeya < obeya-minisign.pub
   ```

   The two are secrets of the environment `release`, and of nothing else:
   a run is given them once it is approved there. Where the repository has
   secrets of these names too, from before 2026-12-25, delete those:

   ```
   gh secret delete OBEYA_MINISIGN_SECRET_KEY --repo tehas-app/tehas-annex-obeya
   gh secret delete OBEYA_MINISIGN_PASSWORD --repo tehas-app/tehas-annex-obeya
   gh secret list --repo tehas-app/tehas-annex-obeya    # names neither
   ```

   The password keeps a copy of the key file alone from signing.

   The secret is the whole key file. The variable is the whole public key
   file, two lines; the workflow checks every signature with it before it
   publishes. A release without any of the three stops before it signs.

3. Put the public half in industry's settings repository, as
   tehas-industry's `deploy/README.md` ("Obeya") says: commit
   `obeya-minisign.pub` there, and pin the release in `industry.toml`:

   ```toml
   [annex.obeya.release]
   tag = "v0.1.0"               # the release of tehas-obeya to run
   key = "obeya-minisign.pub"   # the file, in the settings repository
   ```

   Then `sudo industry annex apply obeya` on the host. If tehas-obeya's
   repository is private, industry reads its releases with its own app's
   read-only token, so the app needs read access to this repository.

A new key later is the same three steps, and every pinned tag after the
change must be one signed with the new key.

Once a new key stands in the environment `release`, a release run from before
it is not started again and not approved, by anybody. What it would have
released goes out under a new tag.

## Each release

1. In a pull request, set `version` in `crates/obeya/Cargo.toml` to the new
   version and run `cargo build` so `Cargo.lock` follows. Merge it.
2. Tag the merge commit `vX.Y.Z` and push the tag. The workflow does the
   rest; a run that fails publishes nothing, and a draft release it left
   is removed by hand before the tag runs again.
3. In industry's settings repository, set `[annex.obeya.release] tag` to
   it and run `sudo industry annex apply obeya`.

## The vendored tehas files

`vendor/tehas/` holds the tehas files Obeya wears (spec section 12), at one
tehas release, with a `MANIFEST` in tehas-industry's format (`tag`,
`commit`, `release`, `file <sha256> <path>`). Only `scripts/tehas.py`
writes it:

- `scripts/tehas.py pull <tag>` downloads tehas's release tarball of the
  tag, checks its SHA-256 and its minisign signature (trusted comment
  `tehas <tag> <file>`) with the vendored `host/release/minisign.pub`,
  and writes the files and the MANIFEST. The first pull, or a change of
  tehas's key, takes `--key <file>` with tehas's
  `host/release/minisign.pub` from a source you trust; the tarball must
  carry the same key.
- `scripts/tehas.py check` compares the folder with its MANIFEST: nothing
  missing, changed or extra. `check --again` also pulls the tag again and
  compares the files, the commit and the tarball's hash. The gate runs
  both.
- `scripts/tehas.py pull-dev <tehas checkout> <commit>` is for development
  only, while no signed tag holds what Obeya needs yet. It takes the same
  files from one commit of a local tehas checkout, named by its full
  40-hex sha (never a branch or a tag), and writes a MANIFEST whose first
  line is `dev <sha>`. `check` and `check --again` refuse it, so the gate
  fails and nothing with it merges or is tagged; `check --dev` compares
  the folder with it. Pull a signed tag before the branch merges.
- `scripts/tehas.py pull-branch <commit>` is for Obeya's
  `refactor/coding-standard-v2` only, while nothing is tagged from the v2
  branches until tehas 2.0.0, tehas-industry 2.0.0 and Obeya 1.0.0 are
  tagged together. It fetches tehas's `refactor/coding-standard-v2` from
  GitHub, refuses a commit the branch does not reach, and takes the same
  files from that commit, named by its full sha. Its MANIFEST names
  `branch refactor/coding-standard-v2`, the `commit` and `unsigned`.
  `check` refuses it; `check --branch` compares the folder with it, and
  `check --branch --again` fetches the branch again and compares. The
  gate takes it only on a pull request into Obeya's v2 branch, so a pull
  request into main fails until the folder is pulled from a signed tag.
  Since OB-22 the folder is pulled from tehas's signed releases, so the
  branch pull is not in use. It was re-pinned to the signed beta kit
  v2.0.0-beta.1 (`scripts/tehas.py pull v2.0.0-beta.1`, OB-35), to
  v2.0.0-beta.2 (`scripts/tehas.py pull v2.0.0-beta.2`, 2026-11-30, for the
  release candidate; the same files), to
  v2.0.0-rc.1 (`scripts/tehas.py pull v2.0.0-rc.1`, 2026-12-02, for obeya
  rc.2; the same files), and is now at v2.0.0 (`scripts/tehas.py pull
  v2.0.0`, 2026-12-02, for obeya 1.0.0; the same files). Pull
  again at tehas's beta if the kit moved. Obeya 1.0.0's kit: D23 (the
  owner, 2026-11-29).
  `scripts/tehas_test.py` checks all four, with no network.

A pull takes the theme, the business rules (`host/fun/pages.css`),
the logo and logotype, the fonts, tehas's key and the front-end kit (`host/fun/kit/`, tehas
`host/docs/frontend.md`), which must match their own MANIFEST. Since the
2.0 alpha page rip-out the program builds nothing from them: the shell
that shows the work is industry's, and the pages went with it. The folder
stays, held to its MANIFEST by `scripts/tehas.py check` and
`scripts/tehas_test.py`, until the owner says what becomes of it.

To move to a new tehas release, run the pull with the new tag in a pull
request of its own, and run the program's checks and the oracle, as the
theme or the business rules may have changed.

## A pull request from a fork

GitHub runs the checks for this repository's own branches. On a pull request
from a fork they are skipped, and GitHub counts a skipped check as passed. So
such a pull request is never merged from its own page: its commit is read
first, then put on a branch here, and checked and merged from there.
