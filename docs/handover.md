# Handover: Obeya, merged and ready to release

The repository is tehas-app/tehas-annex-obeya, the first annex on the factory
and industry core; the program keeps the name `tehas-obeya`.

> **2026-12-07: the pages were ripped out for the 2.0 alpha line.** The
> shell that shows the work is industry's. The program keeps the chats,
> the store, each person's memory, the JSON API, the bridge fragment, the
> health answer and the fixture; issue 476 carries the live stream's
> retirement, the one thing left of that side. What follows is the
> record of how Obeya was built, kept as written: where it says the
> program serves pages, read it as history, and `README.md` and
> `AGENTS.md` as the truth of today.

> **2026-11-21: Obeya is moving to coding standard v2 for its v1.0.0.**
> #38 and #24 merge first and ship in v0.6.3; then the work runs on the
> branch `refactor/coding-standard-v2`, forked from v0.6.3, and new work
> stays off Obeya until it is merged. Start a session on it with
> `docs/plans/2026-11-21-coding-standard-v2.md`. What follows is the
> record of how Obeya was built.

Date: 2026-11-18, brought up to date on 2026-11-19. Obeya was specified,
built and reviewed overnight from the prototype and the assumptions A1 to
A22, and on 2026-11-19 every pull request was merged with the owner's
go-ahead:

- tehas: #2499 (a menu item that opens a page of its own) and #2507
  (`tehas status --json` reports previews).
- tehas-industry: #1420 (the release rules), #1426 (Obeya's whole side,
  which carries the stack #1421 to #1425), #1430 (the specs), #1431
  (version 0.37.0, not yet tagged).
- tehas-obeya: #1 (spec and docs), #2 (prototype), #3 (the program), #4
  (industry's samples now name industry's `main`, 5158d1d0).
- Draft: tehas-settings#92 turns Obeya on for tehas-lab. It merges last.

What is left is the owner's: the signing key, the tags, and the deploy
("Before a first deploy" below). The sections after it describe the
branches as they were reviewed; they are kept for the record.

## Branch solid-ui: Solid 2 on the tehas kit (0.2 Kiinteä Kärppä)

Date: 2026-11-19, round 2 on 2026-11-20. Not merged; it cannot be until
the kit is repinned.

- The islands are drawn in Solid 2 on the tehas kit (kit 1, tehas branch
  `solid-ui`): element, pure model and `.render.js` per island, one kit
  page store for the person's state (`obeya-page.state.js`). The page
  runs under `script-src 'self'`, with no import map.
- `vendor/tehas/` is a development pull of tehas commit
  `e08a1687479ee6b7403577e7e56aa0562000edc0` (`scripts/tehas.py
  pull-dev`), the kit with its feed options, `stream.js`, `press.js` and
  `request.js`. The gate refused it on purpose. Since then the kit is
  pinned on `refactor/coding-standard-v2` to one commit of tehas's branch
  of the same name, unsigned (D23), and since OB-22 to tehas's signed
  releases, at the signed factory kit v2.0.0 since 2026-12-02
  (v2.0.0-rc.1 before it that day, v2.0.0-beta.2 from 2026-11-30, v2.0.0-beta.1 from OB-35). Obeya
  1.0.0's kit: D23 (the owner, 2026-11-29).
- The data follows the kit's contract (B21, round 2): `/state`,
  `/tickets`, `/releases` and a ticket's view are kit feeds
  (`obeya-data.render.js`), the live stream is the kit's stream into the
  page store's `live` action, and every press is a Solid `action` around
  the kit's press, with the person's message and the busy marks as
  optimistic writes. The islands draw inside `<Loading>` and `<Errored>`;
  `isPending` marks the board and the ticket view while they are read
  again. `obeya-api.js`, `obeya-live.js`, the `pending` overlay and
  `landed()` are gone; `obeya-acts.js` is `obeya-acts.render.js`, since
  it imports Solid's `action`. Left for the owner in B21: the chat in
  view and search stay one-shot reads (the kit's press as a GET), a live
  `tickets` event reads `/tickets` again and a ticket press its view, a
  4xx on the stream is asked once more for its sentence, and the stream
  waits 1 s after the server ends it. Asks of the tehas kit, the owner's
  call: a promise-returning refresh, a stop rule and the answer's body
  for a stream, and a way to seed a feed from a press's answer.
- tehas-obeya#13 is fixed on this branch (B23): a factory that plans no
  releases shows industry's sentence on the board and in the Milestones
  menu, not "Cannot read the factory now". The server passes industry's
  404 on with `planned: false`; the prototype has `?sample=no-releases`,
  the fixture `POST /fixture/reset {"releases": "none"}`, and the
  scenario holds both.
- `pages.max` was raised in commits of their own, confirmed by the owner
  on 2026-11-20: the kit's new files in the total, and the first view by what
  the kit's feed, stream, press and request modules and Obeya's sources
  add to it. The chat, the ticket view and the board are over tehas's
  12288 bytes for an island's three files, accepted by the owner.
- tehas's kit 1 changes "one feed source per address" to "per address and
  options" (an open point for tehas's owner). Obeya gives one set of
  options per address, so it has one source per address either way.
- `AGENTS.md` names Solid as the chosen front-end library (the owner,
  2026-11-20), and keeps islands as custom elements on native features as
  the architecture, whatever library draws inside them.
- Scripts are no longer hashed or immutable (B22). Without an import map
  a module's relative imports need plain names, so `build.rs` hashes only
  the stylesheets, and every script, the 123689 bytes of `solid.js` among
  them, is served `no-cache` with no ETag and no gzip: each load fetches
  all of them again. Follow-up: an ETag (or a hashed directory name for
  the whole asset tree) and gzip for plain names. No inline import map:
  the policy forbids it. The spec's route table still says JS is hashed.

## In short

- The spec (`docs/specs/2026-11-18-obeya.md`) describes Obeya as built.
  Its "As built, for the owner to confirm" lists B1 to B19, the calls made
  while building where the build differs from the first draft. Its "Left
  open" is ordered by what blocks a first deploy.
- The program (`tehas-obeya`, branch `program`) serves the pages, passes
  the prototype's 15 scenarios against its fixture, and signs in end to end
  against a stand-in for industry. It reads every answer of industry's
  routes from industry's own samples.
- Industry's side is one queue branch and a stack of six branches: the
  release rules, settings and access, the `/obeya/*` routes, the bridge
  merge, `industry obeya create`, the shared samples, and the milestones
  pass with the refill.
- tehas has one branch: a host bridge menu item that opens a page of its
  own.
- To deploy: review and merge the pull requests, make Obeya's signing key,
  tag a release, pin it in the settings repository, cut an industry
  release, and run `obeya create` (since industry 2.1, `industry annex
  apply obeya`). The steps are below.

## The pull requests, in merge order

Each has an open pull request: tehas #2499; tehas-industry #1420
(`obeya/queue-release`) and #1421 to #1426 (the stack); tehas-obeya #1
(`obeya-spec`), #2 (`prototype-urls`) and #3 (`program`). Merge them in
this order. Each industry branch after the first of the stack is based on
the one before it; once one merges, the next one's base becomes `main`.

### 1. tehas: `host-bridge-page-items`

Worktree `/mnt/bulk/work/wt/tehas-page-item`, base `origin/main`
(`e5b5704a`), tip `2945b41d`, two commits.

- An optional `open` on each host bridge menu item, `dock` (the default)
  or `page`. A page item is a plain link to a new tab, with no dock and no
  frame; any other value reads as `dock`. Still `bridge: 1`, additive:
  schema, samples, `api/surface-1.0.txt`, `host-bridge.js`, `panels.js`,
  the docs, the host-bridge spec and a changelog fragment.
- `host/fun/pages.max` rises by 112 bytes (business and floor script
  lines) and 27 (dashboard) in the same commit: a person's call.
- Tests (the builder and reviewer): node tests 38 pass, host bridge shell
  17 pass (1 skipped, no caddy), JSON contract 164, API 26, the byte
  ratchet 9, surface 8, and `scripts/verify.sh --changed`. Nine install
  tests failed in one run from a shared temp folder used by other sessions
  and passed on their own.
- Look at: the raise, and whether a page item should show that it opens a
  new tab (question 3 below). Not seen in a real browser yet.

### 2. tehas-industry: `obeya/queue-release`

Worktree `/mnt/bulk/work/wt/ind-queue`, base `main` (`3f17dbfc`, 0.36.1),
tip `300aeec2`, six commits. Merge it before the stack: `obeya/routes`
and `obeya/refill` merge it in (`obeya/refill` has its tip).

- `queue::release`, pure, with no clock, files or network: Auto release as
  a port of the prototype's `autoPlan` (held to the prototype's sample and
  to 500 generated boards), the cap of ten, epics as one, urgency (A11),
  the board, `basis`, `place`, strays, writes, `order_after`, the roll
  (A9), the refill and its size (A10).
- `queue::apply` refuses to move or pin an epic while a part runs, is
  planned or has its pull request refreshed (A13, B6). A pinned unit
  weighs nothing under the cap (A14, B7). `order_after` keeps such a busy
  epic at its place in the work order when an Auto release plan is
  applied; the other epics follow the plan around it.
- Tests: `scripts/verify.sh` passed for the reviewers; `cargo test -p
  queue` 218 tests at `300aeec2`, the release module about 70.

### 3. to 8. tehas-industry: the stack

Worktree `/mnt/bulk/work/wt/ind-obeya`, each based on the one before:

| # | Branch | Tip | What it adds |
| --- | --- | --- | --- |
| 3 | `obeya/access` | `2ad733c4` | `[obeya]` settings, fail closed; `[workshop] obeya` and its per-factory override; `INDUSTRY_ANNEX_OBEYA_KEY` in `init`; `ObeyaAccess`; `/auth/frame` for Obeya's origin; `/obeya/take`, `who`, `signout`, `serves`; Obeya's fixed address and door; Obeya refused on another site's host |
| 4 | `obeya/routes` | `32fa9ee4` | the `/obeya/f/<f>/...` routes of spec section 7 (tickets, queue, releases with plan, apply and move, the ticket view, act, comment with the ask guard, file with sub-tickets, events) |
| 5 | `obeya/bridge` | `dd293b16` | the background poll of Obeya's fragment and its strict merge into `/host/bridge.json`; `/host/obeya/ticket/<n>` 303; the landing page link; the host-bridge spec |
| 6 | `obeya/install` | `d3024762` | `[obeya.release]` (tag and key file, B1), `release::verify_obeya`, `industry obeya create`, the unit and its drop-in, `deploy/README.md` "Obeya" |
| 7 | `obeya/contract` | `f9eb036f` | samples of every answer Obeya is handed, in `crates/workshop/tests/samples/obeya/`; a token the tracker refuses on a write ends the person's sessions |
| 8 | `obeya/refill` | `fc53bfcf` | the milestones pass with Obeya on (four milestones, the roll, strays, the refill, B4) and `release-target.md` "With Obeya on"; N7 withdraw and change, M1 activity; the ask guard counts only writers (B10); every millwright act told; a board move carries its basis (B9); sub-tickets filed into an epic join it with no parent, and every file answer names its `epic` (B13); `obeya/queue-release` merged in again, at its tip; the bridge poll asks Obeya on the host, at its fixed address with `Host` set to `[obeya] url`'s authority (B19, `settings::bridge`); every `/obeya/f/<f>/*` route checks the reader (B18); the ticket view's `millwright.ask.answers`, and the comment's 409 only when the comment would count (B10, B17); an ask is open only while it is the millwright's newest decision with no park after it, as `facts.rs` reads it, counting only the millwright's and the factory's own logins; the factory API reads each open pull request's preview from `tehas status --json` (`previews`, optional feature `status-previews`, the whole list dropped when one item is bad), and N3 and N6 carry `preview: {"url","state"} \| null` (A22) |

- Tests: each reviewer ran `scripts/verify.sh` after their fixes (names,
  fmt, clippy with every warning an error, every workspace test); `cargo
  test -p industry --test it obeya::` was 25 at `obeya/install`. Browser
  page tests skip on this machine (no Chromium). `scripts/verify.sh` ran
  on `obeya/refill` at `caac3156` (names, format, clippy and every
  workspace test passed), and again after each later round, by the
  session that made it.
- Look at: `obeya/routes` and `obeya/refill` are the large ones. If
  reviewing six pull requests is too many, `obeya/refill` holds the whole
  stack and can be reviewed as one, after `obeya/queue-release`.

### 9. tehas-obeya: `obeya-spec` (these docs)

Worktree `/mnt/bulk/work/wt/obeya-docs`, base `main` (`867eeed`). The
spec, `docs/decisions.md` (A1 to A22, B1 to B19, C1 and C2),
`docs/architecture.md` and this page. It already holds the changes the
prototype and program branches made to these four files, so it describes
the final state of all branches.

When merging the next two, git reports conflicts in `docs/handover.md`
and the spec only (checked with `git merge-tree`); `decisions.md` and
`architecture.md` merge clean to this branch's text. Keep `main`'s side
for the two (`git checkout --ours docs/handover.md
docs/specs/2026-11-18-obeya.md` during the merge): it is the later text. `docs/releasing.md`, `AGENTS.md` and
`README.md` come with the program and do not conflict.

### 10. tehas-obeya: `prototype-urls`

Worktree `/mnt/bulk/work/wt/obeya-proto`, tip `b5657ba`.

- Every id, class, data attribute and custom property the prototype adds
  starts with `obeya-` (A20). Every view has an address after `#`, in the
  form the built page has under `/f/<factory>` (A4). No browser storage.
  Markdown writes `strong`; references are links.
- The oracle is split into `scenarios.js`, `driver-prototype.js` and
  `run.js`, with three new scenarios for addresses, reload and back.
- Decided on the handover's recommendation (C1, C2): a chat id that is not
  the person's own, or names no chat, gets "Chats are one-to-one, so that
  chat is not shared here."; "File N tickets" counts what is filed, and
  sub-tickets filed into an epic file no parent, with a scenario of their
  own.
- A22: a ticket ready to merge says "#440 is ready to merge. Try it:
  uat-470.acme.tehas" with the link when its preview is up, and only
  "#427 is ready to merge." when it has none; the ticket view offers "Try
  it" beside "Open the pull request". The sample `PREVIEWS` give #424,
  #435 and #440 a preview. The news scenario checks both lines, its name
  now "the news: comments wait for the work, and a ticket ready to merge
  says to try it".
- Tests: `npm test` in `plugin/room/prototype/oracle`, 15 of 15 scenarios.

### 11. tehas-obeya: `program`

Worktree `/mnt/bulk/work/wt/obeya-program`, tip `43fdc9a`. It holds
`prototype-urls` and the branches `program-server`, `program-pages`,
`program-slim` and `program-release`, merged in; review `program` alone.

- `crates/obeya`, the binary `tehas-obeya`: config fail closed (exit 78), a
  store per person with secure delete and a schema version, the `Memory`
  trait with the local FTS5 adapter, sessions from industry's frame
  hand-off, the industry client typed by industry's samples, the gateway
  client, the helper turn and its tools, the page API, the live stream,
  the bridge fragment and the fixture mode.
- The pages in `crates/obeya/assets`: ES modules with JSDoc, Solid in the islands,
  later parts loaded on first use, a byte ceiling (B3). The first view
  preloads only its own modules and gets only the picked business rules
  (B16). The state's `readable` turns tickets and releases into "Cannot
  read the factory now" and turns off presses to industry (B14).
- Filing follows the prototype's `fileDraft` and industry's answer:
  sub-tickets filed into an epic join it with no parent, the press counts
  only what it files, the note says "filed 3 sub-tickets of epic #415
  (...)", and the chat is then about the epic (B13, C2). A chat id that
  is not the person's gets the one sentence of C1.
- Industry's checks: the millwright's options show only where the
  person's comment would count (B17), and industry's 403 for a person who
  cannot read the factory is shown as that, with the kept standing dropped
  (B18). The industry samples are from `fc53bfcf`, the tip of
  `obeya/refill`.
- A22 as the prototype has it: each read of industry's tickets, on its
  stream hints and on a page's reads, tells a ticket that reached the
  ready stage in each chat about it, with the link when its preview
  serves, and a preview that comes up later once per address. The pure
  rules are in `decide::tickets` (`try_it`, `web_host`) and
  `decide::news` (`ready_said`, `previews_up`, `told_since_ready`,
  `tell_try`). The link is industry's
  address only, `http` or `https` as reported; anything else is no link.
  Status lines are now plain words, as in the prototype. The fixture
  gives #424, #435 and #440 the prototype's previews.
- `scripts/tehas.py` and `vendor/tehas/` (B2), then at a tehas beta; now
  the kit from tehas's signed releases, at the signed factory kit
  v2.0.0 since 2026-12-02 (v2.0.0-rc.1 before it that day, v2.0.0-beta.2 from 2026-11-30,
  v2.0.0-beta.1 from OB-35; OB-22 pinned
  alpha.1). Obeya 1.0.0's kit:
  D23 (the owner, 2026-11-29).
- `.github/workflows/check.yml` (the gate) and `release.yml` (signed
  tarballs for x86_64 and aarch64), `docs/releasing.md`.
- The oracle's built driver (`npm run test:built`), the sign-in check, and
  `npm run test:browser` in headless Chromium.
- Tests, run on `43fdc9a`: `cargo fmt --check` ok, `cargo clippy
  --all-targets -D warnings` ok, `cargo test` 149 pass, `node
  --test` 46 pass with the `pages.max` ratchet, tsc strict ok, the
  prototype oracle 15 of 15, the built oracle 15 of 15 and every sign-in
  check, and `npm run test:browser` in headless Chromium (named in
  `OBEYA_BROWSER`) all passed.
- Look at: `src/plain.rs`,
  which rewords industry's sentences.

## What to test by hand

In the fixture, before any deploy:

1. `cargo run -- serve --fixture --state /tmp/obeya-fixture --listen
   0.0.0.0:8766` in the `program` worktree, then open
   `http://<host>:8766/f/acme-web/` from a laptop and from a phone.
2. Open a chat, a ticket's view, Milestones, Commands, each "View all" and
   a search. Copy each address into a new tab, reload, and use back and
   forward: each lands on the same view.
3. On Milestones, drag a ticket, then run Auto release and apply it. A
   ticket being built does not move, and its epic stays whole.
4. Draft a ticket with the helper, split it into sub-tickets and file it.
   Then draft one that the helper relates to an epic, say yes, and file
   it: the press counts only the sub-tickets, they join the epic after
   its other tickets, no parent is filed, and the chat then says "View
   epic".
5. Open #435: the millwright's ask shows in the chat and the ticket view,
   and the ticket view offers "Try it". Open #440's chat and wait about 40
   seconds: it comes to the top, unread, with "#440 is ready to merge.
   Try it: uat-470.acme.tehas"; #427's chat says only "#427 is ready to
   merge.".
   Remove that chat with "Add to logbook": it asks whether to post it as
   the answer.
6. Remove a chat and search for a word from it: nothing comes back.
7. Compare each view with `plugin/room/prototype/index.html` by eye, at 390 px wide
   and on a wide screen.

On a test factory, after the first deploy:

1. The factory's dashboard menu shows Obeya. In the dock it shows "Open in
   a full page"; the full page asks you to sign in through the pop-up.
2. A ticket note on the dashboard links through `/host/obeya/ticket/<n>`
   to your chat about it.
3. Approve a ticket in Obeya; the ticket page and the millwright see an
   ordinary press by you.
4. Sign out in one window; another window stops hearing news.
5. Stop industry for a minute: your chats stay readable, the factory's
   tickets show as unreadable and presses are refused.
6. `sudo industry obeya create` (since industry 2.1, `sudo industry
   annex apply obeya`) with the key file removed from the settings: it
   stops with 78 before touching anything.
7. When a release completes, the next release is refilled once, and the
   chats about the moved tickets say so.
8. Once tehas ships page items and industry pulls them: the menu item
   opens Obeya in a new tab.

## Before a first deploy, in order

Done: every pull request merged; industry's samples refreshed against
`main`; the industry release bumped to 0.37.0 (#1431); the settings drafted
(tehas-settings#92, checked with industry's own settings load: its one
problem is the key file step 2 adds). Industry's GitHub App (`tehas-app`)
is installed on all of the organisation's repositories, so `obeya create`
(since industry 2.1, `annex apply obeya`) can read tehas-obeya's releases.

1. Make Obeya's release key and store it in tehas-obeya's settings on
   GitHub: `scripts/make-release-key.sh` (needs minisign 0.12 and `gh`).
   It keeps the secret at `~/.minisign/obeya-minisign.key` and prints the
   public half.
2. Commit that public half as `industry/obeya-minisign.pub` on
   tehas-settings#92's branch, `obeya-on-tehas-lab`.
3. Tag tehas-obeya `v0.1.0` on `main` and push the tag. The release
   workflow builds both architectures, signs and publishes; it is its
   first run on GitHub, so watch it.
4. Tag tehas-industry `v0.37.0` on `main` (c9c2f3ec, "release: industry
   0.37.0 (#1431)") as `industry v0.37.0`, as the earlier tags are, and
   let its release run.
5. Upgrade koala to industry 0.37.0 (`sudo industry upgrade`).
6. Merge tehas-settings#92, pull the settings on koala, then `sudo
   industry init`, `sudo industry workshop create`, `sudo industry obeya
   create` (tehas-industry `deploy/README.md`, "Obeya").
7. Test by hand on tehas-lab, as above.

Not needed for a first deploy: a tehas release with #2499 and #2507 (until
then Obeya's menu item opens in the dock with "Open in a full page", and a
ready ticket's line carries no link), tehas-e2e (tehas-e2e#13), the
millwright's markers (tehas-industry#1429), the `vipune` adapter.

## Questions only the owner can answer

Each with a recommendation. Filing sub-tickets into an existing epic was a
question here; rule 1 settles it as the prototype's `fileDraft` has it, and
industry and Obeya now file that way (B13).

1. **A chat id from a shared command.** Decided on the handover's
   recommendation, 2026-11-19 (decisions C1): the spec's words stay, and
   the prototype and its scenario now say "Chats are one-to-one, so that
   chat is not shared here." for any id not the person's own.
2. **The pages' size.** Decided on 2026-11-19: the first view's 96432
   bytes of script and 48043 of style are accepted, with the four ceiling
   raises. The ceiling in `assets/pages.max` keeps it from growing. A
   fifth raise waits for your word: 412 bytes of script for the first view
   (to 96844) and 17 to 86 bytes for five later parts, for the build to
   match C1 and C2 and to offer the millwright's options only to a person
   whose comment would count (B17). A sixth too: 1132 bytes of script for
   the first view (to 97976) and 246 for the ticket view, for A22's link
   and "Try it". *Recommendation:* confirm both; each byte is behaviour
   the prototype or industry now has.
3. **tehas's page item.** It raises tehas's byte ceilings by 112 and 27
   bytes, shows no mark that it opens a new tab, and adds no feature word.
   *Recommendation:* merge as it is. A feature word cannot be taken back
   within 1.x and nothing needs it; a mark can come later.
4. **Obeya's release key in the settings repository** (B1), not vendored
   into industry. *Recommendation:* keep it. The settings repository is
   already trusted with everything, and a new key is then a commit, not an
   industry release.
5. **The assumptions A1 to A22 and the calls B1 to B19.** *Recommendation:*
   read A1 (a service of its own), A7 (memory), A8 (the words for
   releases) and A10 (the refill's size) first, as they shape the most.
   A changed one changes the spec, the decisions and, where it shows, the
   prototype and its scenarios in one pull request.
6. **Millwright words industry cannot tell yet** ("assigned this to be
   worked on", "put a hold on this" and others, spec section 11).
   *Recommendation:* ask the millwright to write a marker on each of those
   acts; until then Obeya leaves them out rather than guess.

## What is not done

The spec's "Left open" has the whole list. The ones most likely to matter
first:

- Obeya still refuses `memory = "vipune"`, though its adapter now sends
  its words on standard input.
- Obeya does not call industry's withdraw, change or activity routes yet.
- A22 (a ticket ready to merge tells the link to try it) is built in the
  prototype, industry and the program, but a real factory shows no link
  yet: tehas does not report previews to programs. The ask for tehas, as
  a plain host feature, not filed yet: `tehas status --json` lists each
  open pull request's preview as `previews: [{"number", "state", "url"}]`,
  `url` only while it serves, under the feature word `status-previews`.
  Until then the line says only "ready to merge".
- The ticket wizard, ticket state and release target specs in
  tehas-industry are updated for Obeya on the branch `obeya/specs`
  (worktree `/mnt/bulk/work/wt/ind-specs`, based on `main`), which has no
  pull request yet. tehas-e2e is not started.

## Read first, in this order

1. `AGENTS.md`: the rules here.
2. The prototype, in a browser, with the oracle's scenarios
   (`plugin/room/prototype/oracle/scenarios.js`) beside you; each names a behaviour.
3. `docs/decisions.md`: every decision, the assumptions and the open
   questions.
4. `docs/specs/2026-11-18-obeya.md`: the spec, as built.
5. `docs/architecture.md`: the pieces, the settings, the host bridge.
6. `docs/releasing.md` (with the program): how a release is made.
7. In tehas-industry: `deploy/README.md` ("Obeya"),
   `docs/specs/2026-11-12-release-target.md` ("With Obeya on"),
   `docs/specs/2026-11-08-host-bridge.md`, and the samples' README in
   `crates/workshop/tests/samples/obeya/`.
8. In tehas: `host/docs/api.md` ("The host bridge") on the page item
   branch.

## Working here

- Dev servers bind to `0.0.0.0` so the owner can open them over the LAN.
  The prototype is usually served on port 8765, the fixture on 8766.
- The URL always names the view on screen. The prototype does this for
  every view with the route after `#` (`index.html#/t/431?view=ticket`);
  the build has the same route under `/f/<factory>`. The spec lists the
  URL of each view (section 3), and `docs/decisions.md` maps the two
  forms.
- Every pull request: `cargo fmt --check`, clippy with `-D warnings`,
  `cargo test`, and the oracle (`npm test` in `plugin/room/prototype/oracle`). A
  behaviour change updates the prototype, its scenario and
  `docs/decisions.md` together.
- Nothing merges on its own. The programme manager tags alphas, betas and
  release candidates and approves their release environment; the owner tags
  finals. Deploys stay the owner's.

## The owner's preferences, seen in these sessions

- Calm and uncrowded pages, with whitespace and separators.
- The beesknees26 look of the factory dashboard: its tokens, its header
  (logo, logotype, product tag), its footer.
- Professional, plain words; no friendliness for its own sake.
- Lists of more than seven items get "View all" into a sortable list.
- Decisions with the person: nothing is filed, moved or changed without a
  press, and work in progress is never pulled from the production line.
