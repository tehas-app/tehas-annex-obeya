# How Obeya plugs into tehas and industry

Date: 2026-11-18, kept current since. Status: the architecture of Obeya
as built for v1.0.0 (the Contract section brought up to date since beta.5 by the lanes that landed after it; the one narrowing, an https `workshop.url` refused with 78 since beta.5, #362, its `config.json` table names; the API freeze), at the tip of `refactor/coding-standard-v2`
(graded "adopting" at 03641eb, the final grade before alpha.1). It began as a proposal for the owner;
the decisions are in `decisions.md` and the details in
`specs/2026-11-18-obeya.md`. What is not yet as the rubric asks is
written here as a departure or a floor, each with its cause and an end
naming the beta that ends it. Where an assumption (A1 to A22) or a call made while
building (B1 to B19, both in `decisions.md`) changed this page, it is
named.

> **2026-12-07: the pages were ripped out for the 2.0 alpha line.** The
> shell that shows the work is industry's. The program keeps the chats,
> the store, each person's memory, the JSON API, the bridge fragment, the
> health answer and the fixture, and answers nothing else; issue 476
> carries the live stream's retirement, the one thing left of that side.
> Where this page still describes the pages, their routes and
> their assets as parts of Obeya, read those as the record of how Obeya
> was built; `README.md` and `AGENTS.md` say what it answers today.

Obeya is a pluggable piece. A factory works the same with it or without it,
and industry can turn it on or off per factory. It follows the pattern the
ticket wizard set in tehas-industry: its own program, run by industry, shown
on a factory's dashboard through the host bridge, reaching factories only
through industry.

## The oracle

The prototype (`plugin/room/prototype/index.html`) is the reference for how Obeya
behaves and looks, and `plugin/room/prototype/oracle/scenarios.js` holds that behaviour as
named scenarios with checks. The std5 oracle kit runs them, on the
prototype and, as `npm run test:both` in that folder, on the built room
view under its fake host (the oracle's `built/page.mjs`, fake F2
FakeRelayHost): the same scenarios on both, so a difference on either
side is drift (decision D46). A scenario the built view cannot pass yet
is marked designed with its reason, and the run lists each; the kit's
hash list (`kit.sha256`) holds the kit itself. A behaviour changes in
the prototype, its scenario and `decisions.md` first, then in the build.

## The rules it keeps

These are tehas-industry's hard rules (its `AGENTS.md`), applied here.

1. **tehas stays a single-project appliance.** Obeya never talks to a
   factory's files or runs `tehas` itself. What it needs from a factory, it
   asks industry for, and industry reaches the factory only through the
   factory API. If Obeya needs more from tehas, it is proposed in the tehas
   repository.
2. **Industry owns the queue and the releases.** The work order, the
   releases and every press on a ticket are industry's. Obeya shows them and
   asks industry to change them, as the person who pressed; it keeps no copy
   that could disagree.
3. **Fail closed.** A missing or malformed setting stops Obeya before it
   serves a page. A factory it cannot read is shown as unreadable, never
   guessed.
4. **Pure decisions have their own tests.** Auto release, the refill of the
   next release, urgency and the helper's name are pure functions, with no
   network, clock or files inside them.
5. **No secrets in the repository,** and no tokens in command lines, logs or
   pages.
6. **Removable.** Turning Obeya off for a factory removes its place on the
   factory's dashboard (its ticket notes, and its menu item while it has
   one) and nothing else. It writes nothing into a factory's `live/`, so nothing is
   left behind pointing at a service that is gone.

## The pieces

```
  person ──► factory dashboard (tehas) ── (menu item later) ──┐
               ▲ menu, ticket notes (host bridge,              │
               │ merged by industry's workshop)                ▼
                         ┌──────────────── tehas-obeya ────────────────┐
                         │ pages, chats, helpers, per-person memory    │
                         └───────┬───────────────────────┬─────────────┘
                                 │ industry's routes      │ model calls
                                 │ (key + person)         │ (industry's gateway)
                                 ▼                        ▼
                     tehas-industry: workshop, wizard,  gateway
                     queue, milestones
                                 │ factory API only
                                 ▼
                         tehas factories
```

### 1. Its own program, run by industry

- `tehas-obeya` is a service of its own (A1), a Rust program of this
  repository with no dependency on industry's crates (A2), released as
  industry is: a tag `vX.Y.Z` builds, signs and publishes it.
- It follows the wizard's program: `tehas-obeya serve --config FILE --state
  DIR --secrets DIR`, a `config.json` industry writes, the key from the
  environment, exit codes 0, 1, 64 and 78.
- Industry installs and runs it as a unit beside the workshop and the wizard
  (`industry annex apply obeya`, as `industry wizard create`). Upgrades
  are the owner's, as for every industry program.
- Industry pins the Obeya release it runs (`[annex.obeya.release] tag`)
  and checks its minisign signature with Obeya's own public key, a file in
  the settings repository (`[annex.obeya.release] key`, B1).
  `industry annex apply obeya` downloads, checks and unpacks it;
  `industry upgrade` does not move the tag. A new release is adopted only
  once the end-to-end tests are green with it in their manifest
  (tehas-e2e is not started).

### 2. Settings in industry

Industry 2.1 holds Obeya's settings as an annex entry, `[annex.obeya]`,
with its plant's own table beside it (tehas-industry #2263; 2.0 wrote
them as `[obeya]` and `[workshop] obeya`, which 2.1 refuses):

```toml
[workshop]
annexes = ["obeya"]            # Obeya on for every factory; [] for none (A17)

[annex.obeya]
url = "http://obeya.tehas"     # an origin, not on any dashboard's host
listen = "0.0.0.0:8493"        # where Obeya listens in its container
grants = ["person", "tickets.read", "tickets.write", "releases.read",
          "releases.write", "events"]

[annex.obeya.plant]            # written into Obeya's config.json
model = "…"                    # a model of industry's models.json
pool = "main"                  # the millwright's pool: Obeya shares its gateway key
attachments = true             # optional, false by default
memory = "local"               # optional; "vipune" once its adapter is built (Obeya
                               # refuses it until then; industry can already write it)
# experimental: the debug output (D17). Obeya reads it from its
# config.json, but industry cannot write it yet (tehas-industry #1936)

[annex.obeya.release]          # industry's alone; never in Obeya's config.json
tag = "v0.1.0"                 # the release of tehas-obeya to run, vX.Y.Z
key = "obeya-minisign.pub"     # Obeya's public key, a file in the settings repository

[annex.obeya.limits]           # optional; defaults in the code
messages_per_10_minutes = 30   # per person
tokens_per_person_per_day = 2000000
```

The grants are what Obeya asks of a person's factory, today's calls and
no more: `person`, `tickets.read`, `tickets.write`, `releases.read`,
`releases.write` and `events`. Obeya calls no queue route, so it asks
for no `queue.read` or `queue.write`, and it reads nothing as itself, so
it needs no `factory.read`. Industry 2.1 refuses a route the grants do
not hold with 403 (tehas-industry #2271).

The `config.json` industry writes from these is the same as before, every
table refusing a key it does not know (`crates/obeya/src/config.rs`):
`obeya` holds `listen`, `url` and the plant's settings, beside
`gateway_url`, `workshop`, `industry_version`, `industry_apis` and
`factories`.

A factory's own `factory.toml` may set `[workshop] annexes` to override
industry's, as `[workshop] wizard` works today. Industry has no
`[factories.<name>]` table.

A malformed value is refused and stops the command before it touches a
factory. Obeya needs a host of its own: industry refuses an `[annex.obeya] url`
on the landing site's host, a dashboard's or the wizard's, as cookies go
by host. `memory = "vipune"` passes industry's check, but Obeya refuses it
until its adapter is finished.

### 3. Views it pushes to tehas

Industry pushes views and functions into a factory's dashboard through the
host bridge (tehas `host/docs/api.md`, "The host bridge"; tehas-industry
spec `2026-11-08-host-bridge.md`). Obeya pushes its own the same way, and
only that way.

- **The channel.** The workshop answers each factory's `/host/bridge.json`.
  Obeya serves a bridge fragment for each factory it serves
  (`GET /bridge/<factory>.json`, with industry's key, asked on the host at
  Obeya's own address so the key never crosses a network, B19), and the
  workshop merges it into its answer within the contract's limits (four
  menu items in all, the notes' length). If Obeya is down, slow or answers
  something malformed, its parts are left out and industry's answer is
  sent as it is: fail closed, and the dashboard never waits on Obeya.
- **What it can push today**, with the contract as it is:
  - a **menu** item: none since 2.0.0-rc.2. The one item Obeya wrote,
    `{"id": "obeya", "label": "Obeya", "url": "<[obeya]
    url>/f/<factory>/", "open": "page"}`, named an address Obeya answers
    with 404 since the pages left, so the fragment now carries an empty
    menu and the dashboard shows no Obeya line beside "New ticket" and
    "Releases". The item comes back when industry's shell frames Obeya's
    embedded UI plugin (tehas-app/tehas-industry#2528,
    tehas-app/tehas-annex-obeya#592);
  - **ticket notes**, a short text on a ticket's card, from the ticket's
    state only (a question waits, a run stopped). tehas refuses `http://`
    note links, so the workshop links each note to
    `/host/obeya/ticket/<n>` on the factory's site, which answers 303 to
    the person's chat about the ticket, `<[obeya] url>/f/<factory>/t/<n>`
    (A19); the first time a person opens it for a ticket, Obeya makes
    that chat and runs one helper turn, which asks the model within the
    day's token limit (tehas-obeya #347, open);
  - optionally the **ticket link**, so a ticket's card opens its chat in
    Obeya, when the owner prefers that to the ticket page.
- **Taken strictly.** The workshop polls the fragment in the background
  and takes only the menu item labelled Obeya at its exact address and the
  two note texts the spec names, from a fragment at most 120 s old. An
  empty menu, which is what Obeya sends since 2.0.0-rc.2, simply gives no
  item: the reader looks for the well shaped one and finds none. Obeya
  sends notes only from a fresh read of the tickets (B8).
- **Public by construction.** The bridge's answer is the same for every
  visitor of the dashboard, so nothing personal goes into it: no chat's
  words, no person's name, no count of one person's chats. A note says
  that something waits and links to it; what was said stays in the
  person's chat, behind their sign-in.
- **Messages** to a factory as a whole go by `tehas host-message` through
  industry, as industry's alerts do, never by the bridge.
- **New kinds of view** go to tehas as asks, never as patches, as the menu
  item that opens a page of its own did (tehas 2.0). A new bridge field
  is added to tehas's contract and samples, pulled into industry with
  `cargo xtask tehas pull`, and only then sent.
- The workshop's landing page links each factory's Obeya too.

### 4. Who is signed in

- The person signs in through industry's GitHub sign-in, as on the ticket
  page and in the wizard. Obeya holds a session of its own, made from
  industry's one-use frame hand-off (`/auth/frame`, then `/annex/obeya/take`),
  kept in memory behind a host-only cookie, `obeya_session`, so a reload
  keeps the view (A5). Every call it makes to industry names the person,
  so GitHub decides what their account may do.
- Beside the cookie's session there is the door's (from 2.1, once industry
  relays the room plugin's calls, #644). A call industry relays from the
  room comes through industry's door with the annex key and a frame
  session industry made for the person, `x-industry-session`, and no
  cookie. Only a call with the key is read that way (`through_door`,
  `door_session`, `crates/obeya/src/web.rs`): Obeya asks industry once who
  the frame session is (`at_door`) and keeps the answer in `Sessions` as
  it keeps a cookie's, under an id no cookie can name
  (`Sessions::at_door`, `crates/obeya/src/session.rs`), until it is idle or
  industry says the session is over. Obeya trusts the door, never the
  view.
- Obeya never sees a GitHub token. Industry's App key stays in the workshop.

### 5. Talking to industry

- Obeya calls the workshop's routes at its annex door, `/annex/obeya/`,
  with a key of its own (`INDUSTRY_ANNEX_OBEYA_KEY` in industry's Secrets)
  and the person's session, as the wizard calls `/wizard/` routes today
  (tehas-industry #2263).
- What it reads: the factory's queue and its states, the releases and their
  order, a ticket's text, comments and progress, the live stream of changes.
- What it asks: a press on a ticket (try again, approve, answer), a move in
  the work order or to another release, applying an Auto release plan,
  filing a ticket.
- Changes come back over industry's live stream, so every window agrees
  with industry, never with a guess.
- The routes it needs and does not find are added to the workshop in
  tehas-industry, each in a pull request of its own.

### 6. The helpers

- The chat is the ticket wizard and the ticket assistant in one place.
- Changed by A6: the helper's turn runs in Obeya, not in the wizard or the
  workshop. The workshop's assistant writes ticket-chat rows every person's
  view shares and takes no outside context, and the wizard has no service
  API; the person's conversation must stay in the person's own store. So
  Obeya runs the turn, with the wizard's and the assistant's rules in its
  prompts, and tools that call industry's `/annex/obeya/*` routes.
- Obeya still grows no second wizard or assistant where it counts: filing
  goes through industry's filing code (`/annex/obeya/f/<f>/file`), and every
  press is industry's ticket press (`/annex/obeya/f/<f>/ticket/<n>/act`), the one
  the ticket page makes, so the factory and the millwright see an ordinary
  person's press.
- Model calls go through industry's gateway, with the millwright's gateway
  key and pool, as the wizard's do. Obeya holds no gateway key of its own.

### 7. The person's memory

- Each person's chats are kept in a store of their own, keyed by their
  login, behind one interface in Obeya (`Memory`: add, search by words and
  by meaning, remove, clear).
- The first adapter is a SQLite store of Obeya's own per person, with
  search by words and a pure expansion for search by meaning (A7). A
  `vipune` adapter with a store per person comes later, behind a setting.
  Never the team's store, never yokoten.
- Removing a chat or clearing one's history removes it from the store and
  its search index in the same step.
- Memory first, then the store, for both (OB-69). `remove`
  (`crates/obeya/src/web/api/chats.rs`) and `clear`
  (`crates/obeya/src/web/api.rs`) ask memory to forget before the store
  removes. If memory refuses, the error is answered and the chat stays,
  so a retry works. With `LocalMemory` nothing changes, as its removal is
  one statement. With `VipuneMemory` a refusal of its refill comes after
  the local index has forgotten the lines, so the chat stays but its
  words may no longer be found. If memory forgets and the store then
  fails, the store's failure is answered, saying the lines are gone from
  search. Forgetting first is the safe side of hard rule 3. `ChatRemoved`
  goes out only once the store has removed. The store says a removal it
  committed apart from a step after the commit (the watch rows, the
  checkpoint, the vacuum): it answers `Removal { done, after }`, and a
  failure only for a removal that was not committed, so its rows stand.
  Some or all of its files' bytes may already be gone by then, and a
  retry finishes. Where more than one step fails, `after` is the watch
  rows' failure. An `after` failure is
  logged, and the chat or the history counts as removed, so the pages
  hear it is gone. After a failed checkpoint or vacuum, the removed
  words may stay on disk, in the write-ahead log or in freed pages,
  until the next checkpoint that succeeds. Search and memory are still
  clear of them in the same step. The clearing still reads the chat list
  first, so the pages can be told, and chats that cannot be read stop it
  before anything is removed. Decided by work-69 as chief, 2026-11-25,
  for the owner's review.
- With `vipune` memory, which the config refuses until its adapter is
  finished (`crates/obeya/src/config.rs`), a removal and a clearing have a
  window: memory has forgotten (`removed`,
  `crates/obeya/src/web/api/chats.rs`, and `cleared`,
  `crates/obeya/src/web/api.rs`) and the store has not yet committed. A
  line kept in that window, in the chat being removed or, for a
  clearing, in any of the person's chats, is still remembered (`kept`,
  `crates/obeya/src/web.rs`), and `VipuneMemory::add`
  (`crates/adapters/src/memory.rs`) adds it to vipune after memory was
  forgotten. The store's commit takes its row from the local index, but
  its words stay in the person's vipune store on disk
  (`people/<key>/vipune/`) until the next refill, which comes with
  memory's next removal or clearing for that person. Search does not
  show them, because its hits are filtered by the chats still there
  (`App::search_messages`, `crates/obeya/src/web.rs`). A known limit of
  1.0.0. A follow-up before rc.1 forgets again after the store commits.
- An upload, a chat's removal and a clearing take the person's files lock
  for all of their run (`Person::change_files`, `crates/store/src/lib.rs`).
  It is an OS file lock on `people/<key>.files-lock`, so it also holds
  between processes that run this code, but not against an older Obeya.
  They change bytes only while the person's connection and SQLite's write
  lock are free: first a check in a transaction that is always rolled
  back, then the bytes, then one transaction that checks again and
  commits. An upload's bytes are synced to the disk in its bytes step,
  under the files lock and with the connection free, before its row
  commits, and then the folder that names the file. When the upload made
  that folder, as the first one ever does and the first after a clearing,
  the two folders above it are synced too. A sync that fails is not tried
  again: the file is deleted and the upload fails, with no row. The check does not find every failure of
  the SQL. For a removal and a clearing it runs only reads
  (`owned_files` and `every_file`, `crates/store/src/shared.rs`), not the
  DELETEs and the UPDATE that follow: a departure from design-f2b section
  2, which named all the call's SQL, then ROLLBACK, accepted by the PM on
  2026-11-29. A DELETE that fails after the bytes are gone leaves the
  rows without their bytes, and a retry finishes. A removal that fails after its bytes began to go keeps its
  rows, says it failed, and a retry finishes. Bytes with no row can be
  left by an upload that fails twice in a row (its write, its sync or its
  row, then its cleanup), or that meets a crash or a panic, and by an
  older Obeya or one from before this lock. A clearing takes them with
  the folder, if it can; an older Obeya can write more after that.
- A chat made after a clearing has listed the chats, and before its
  commit, goes with the others, and its page is not told. From then on,
  each of the page's calls on it answers 404 and writes nothing
  (`tests/it/after_clear.rs`). The time between the two has no limit: it
  has memory's clearing, the wait for the files lock (at most 5 s), each
  wait for the database (SQLite's is at most 5 s) and the deletes, which
  have no limit. The wait for a place comes before the list.
- While another process has the database's write lock, the removal of a
  missing chat, or of another factory's, answers Busy. Tried again once
  the lock is free, it says that the chat is not there.
- After a panic that follows a removal's or a clearing's commit, the
  answer is the store's failure, though the rows are gone. No test makes
  one. By reading the code, a removal tried again answers that the chat
  is not here, and writes nothing. A clearing tried again does every
  step again. The pages may not be told, removed words may stay in the
  write-ahead log until a checkpoint, and a removed chat's watch rows may
  stay until a clearing, all as after a crash there. A watch row holds
  the person's file key, the factory, the ticket's number and the chat's
  id, and no words of the chat. Only that person's own needs and notes
  read it: a note to a chat that is gone is not kept, and the ticket can
  still count as one the person follows. No one else is shown it. The
  removal had the same order before the files lock (the watch rows after
  the commit). A way to clean them up is on the 1.0.1 list.
- A choice in another chat that points at a chat that has been removed,
  by a removal of that chat or by a clearing, stays open there. Pressing
  it answers 409 ("That choice is no longer open."), sends nothing, and
  marks it as chosen in that other chat. On the 1.0.1 list.
- "Add to logbook, then remove" shows "Adding to the logbook…" until the
  whole request ends. The design of the files lock said "Removing…" there
  (its section 6). The page keeps its words.
- Those three calls run off the runtime's own threads
  (`crates/obeya/src/web/file_calls.rs`), with at most 64 at once for all
  of Obeya. A call waits for its place for at most 5 s, before anything
  is forgotten or changed, and then for the files lock for at most 5 s
  more. So the two can add up to about 10 s. A clearing of every factory at
  once asks industry between the two, with its place held, for at most
  5 s more, so its three can add up to about 15 s. 64 and the limits are
  judgements, not measurements. That clearing takes files one by one, so
  a files folder that is itself a link fails it, as it fails the clearing
  of one factory. The fixture's reset takes a place too.
  Its seed at the start runs on the main thread, before anything is
  served, with none. A removal or a clearing that has started
  goes on when its caller goes away, and the stop counts it. A call that
  still waits for its place when the stop's grace ends never starts. One
  that has its place may go on past the grace while the process still
  runs, even to its first change of bytes, if it was waiting for the
  files lock. By reading tokio 1.54.1 (`src/runtime/runtime.rs:466`), and
  not tested, the runtime's drop waits for a blocking task that is
  running, so such a call goes on until the watch ends the process, 9.5 s
  after it sees SIGTERM (under the exit codes, below), or until a kill.
  Either cuts it off as a crash would: rows or bytes may stay as said
  above. An upload whose sync outlasts the grace is told that the factory
  cannot be read, as its connection is cut, and its row may still be
  kept, with a file that no line names until a clearing or the chat's
  removal. One person can
  take every place, and then other people's file calls wait and may fail:
  a known limit of 1.0.0.
- The person's connection is held for each COMMIT, and SQLite syncs its
  log inside it. The 2 s limit on that hold was measured only under one
  load: one person's back-to-back 10 MiB uploads straight into the store,
  on one host. A backlog of many GB from elsewhere on the same file
  system, or a disk that leaves a write unanswered, can stall any COMMIT
  (an upload's row, a chat's lines, any other write) far longer, and every
  read of that person waits for it. Stalls of tens of seconds were seen
  on the test host, which logged write timeouts on its disk; they are not
  numbers for other hosts. A known limit of 1.0.0. An upload's own sync
  can stall the same way, under the files lock and not the connection:
  then that person's other file calls answer Busy after 5 s, with the
  store's general sentence, and slow ones can hold every place.
- The presses of one person on their commands (one added, defined, shared,
  no longer shared or removed) go one at a time, in the order they came
  (`crates/obeya/src/web/one_by_one.rs`), so the last one holds. A press
  reads the command in its turn, and the turn ends with the work, not with
  the request. It is waited for as long as a place is; past that the press
  fails and does nothing later. Nobody waits for another person's.

### 8. The look

- The beesknees26 theme and the logo and logotype come from the pinned
  tehas kit (A20, D23): tehas-factory's signed release, re-pinned to the
  signed beta kit v2.0.0-beta.1 (OB-35), then to v2.0.0-beta.2 for the
  release candidate (2026-11-30, the same files), then to v2.0.0-rc.1 for
  obeya rc.2 (2026-12-02, the same files), then to the final v2.0.0 for
  obeya 1.0.0 (2026-12-02, the same files), pulled again at tehas's
  beta if the kit moved. Obeya 1.0.0's kit: D23 (the owner, 2026-11-29).
  `scripts/tehas.py` pulls them and writes a manifest in the format
  `cargo xtask tehas pull` uses in tehas-industry (B2). Never edited by
  hand.
- Everything Obeya adds is named `obeya-` (A20).
- The pages are JavaScript modules with JSDoc types checked by `tsc`, built
  on native features first (`<dialog>`, `<details>`, `inert`, the History
  API). From 0.2 (Kiinteä Kärppä) their islands are drawn in Solid 2 on the
  tehas kit (`host/fun/kit/`, kit 1, tehas `host/docs/frontend.md`), as the
  owner decided on 19 Nov 2026 for the tehas family: each island is a kit
  island element (`obeya-<name>.js`), a pure model (`.model.js`, tested in
  node) and a Solid component (`.render.js`, the only kind of file that
  imports the library) with `html` tagged templates. The person's state is
  one kit page store (`obeya-page.state.js`) that the islands read and only
  the page's controller (`obeya-page.js`) writes; the controller keeps the
  address, the dialogs, the live stream and the calls to Obeya's server.
  The kit is pulled with `scripts/tehas.py pull` from tehas's signed
  releases since OB-22, at v2.0.0 since 2026-12-02 (v2.0.0-rc.1 before it that day, v2.0.0-beta.2 from 2026-11-30, v2.0.0-beta.1 from OB-35). The page runs under `script-src 'self'` with no inline script.

### 9. Where the pure decisions live

The work order is industry's (`queue::rank`). So the rules that move
tickets between releases (Auto release, the refill of the next release,
epics shipping as one, the cap of ten) belong in industry's `queue` crate,
where the order is decided, with their tests. Obeya calls the route that
proposes a plan and the route that applies it. Only what is Obeya's own,
the helper's name and how a chat finds a better chat, lives here.

### 10. Rooms, and the runner that keeps them going

Rooms (`docs/decisions.md`, D18) are shared chats whose helpers talk on
their own, with no one in them. They need what a person's chat does not: a
turn that survives a restart halfway, and work that goes on while no page
is open. So rooms run in a runner of their own, built on pi-durable
(`@earendil-works/pi-durable`, the `packages/durable` package of the pi
monorepo).

```
  pages ──► tehas-obeya ──── local socket ────► obeya-rooms (pi-durable)
               │  ▲ committed lines, streamed        │ one conversation per room
               │  └──────────────────────────────────┤ one task per wake
               │ industry's routes                   │ model calls
               ▼ (Obeya's key; a press as the person) ▼ (industry's gateway)
         tehas-industry ◄── live stream: a ticket in a room changed
```

- **The runner.** `obeya-rooms` is a small Node program in this repository
  (`rooms/`), released with Obeya and run by industry as a second unit
  beside it (`industry annex apply obeya` installs both). Only Obeya reaches it,
  over a Unix socket in Obeya's state directory. It keeps its storage
  there too: pi-durable's SQLite store, `rooms/rooms.db`.
- **What pi-durable does here.** Each room is one durable conversation;
  every line is committed before Obeya shows it. Each wake (a message, a
  change on the line, an invite) is one task that checkpoints after every
  turn, so a runner that stops halfway resumes the wake where it was
  (`harness.resume()` at start) and never says a line twice. The lead and
  each ticket's helper are subagents of the room's task.
- **Why it fits here and not in tehas (ADR 0001 there).** tehas declined
  pi-durable because it would replace an agent harness already running in
  a sandbox, and because its state must live on the host. Rooms have no
  harness to replace, and their state is meant to live in one process that
  owns it. The risk that stays is the one ADR 0001 names: the package is
  experimental. So it is pinned to an exact version with its lockfile,
  only one file of the runner imports it (`rooms/src/durable.js`, behind a
  `Runner` interface: open, wake, stream, close), and a contract test kills
  the runner in the middle of a wake and checks that it resumes with no
  line lost or repeated. An upgrade is on purpose and passes that test.
  If pi-durable stops fitting, the same interface is kept over a turn log
  in Obeya's own SQLite.
- **No actions, by construction.** The room's helpers have read tools only:
  a ticket's text, comments and progress, the work order, the room's own
  lines, all through Obeya, which asks industry with its key and no
  person. The lead has one more, `ask`: a line with presses, each an
  industry press Obeya already knows. A press on it is made by a person,
  through Obeya, as that person, like any other press. No tool files,
  moves, comments or presses.
- **What it never sees.** No person's memory or chats: the `Memory`
  interface (section 7) has no way into the runner, and the brief that
  starts a room is made from its tickets. Nothing of a room goes into the
  host bridge.
- **Wakes and limits.** Obeya forwards a change on industry's live stream
  to the rooms with that ticket (an epic's room hears its tickets). No
  clock wakes a room. A wake takes eight turns at most and ends early when
  the helpers have nothing new; each room has a daily token limit and the
  factory a cap on open rooms (`[obeya.rooms]`: `enabled`, `daily_tokens`,
  `open_max`), all failing closed when malformed. A room over its limit
  rests and says so. Model calls go through industry's gateway, as the
  helpers' do.
- **When the runner is away.** Obeya still serves people's own chats; the
  Rooms button and an open room say the rooms cannot be read now, and a
  message to a room is not taken until the runner is back.

## Order of work

As built: steps 1 to 4 are on branches, not merged; step 5 is not started.

1. This repository: the prototype, the decisions and this proposal. Then
   the spec.
2. tehas: a menu item kind that opens a page of its own.
3. tehas-industry: `[obeya]` settings, the unit and `industry obeya
   create`, the key, the routes Obeya needs, the merge of Obeya's bridge
   fragment into the workshop's answer, and the release rules in `queue`.
4. This repository: the program, its pages and its memory adapter.
5. tehas-e2e: Obeya in the manifest and a run that opens it on a factory.
6. Rooms: `[obeya.rooms]` settings and the second unit in tehas-industry;
   here, `obeya-rooms` with its contract test, then the pages from the
   prototype's Rooms scenarios.

## Open

- Settled for now: a service of its own (A1), at `<[obeya] url>/f/<factory>`
  (A3), on the tailnet only, as industry's other sites are.
- How industry installs a program released from another repository:
  built on `obeya/install`, with the key in the settings repository (B1).
- The rest is under "Left open" in the spec.

## Crates

Obeya is a Cargo workspace of five crates, cut by what each knows (the
O7 re-plan of 2026-11-24, O7.4 to O7.7). The root `Cargo.toml` is a
virtual workspace. It names every member and has no `default-members`.

| Crate (dir) | What it holds | Obeya crates it depends on | Outside crates | Since |
| --- | --- | --- | --- | --- |
| `obeya-core` (`crates/core`) | Industry's answers and Obeya's asks as types (`answers`, `asks`); industry's sentences in Obeya's words (`plain`); the outcomes of an ask (`outcomes`: `Fail`, `Down`, `Refusal`, `Why`); the pure decisions (`decide` and its 20 modules, `related`, `bridge`); `digest` (`hex`, `sha256`, from lib.rs) | none | serde, serde_json, ring | O7.4 |
| `obeya-port` (`crates/port`) | The ports in Obeya's terms: the `Industry` trait and `On`; the model port (`model`); memory's port (`Memory`, `memory::Fail`, `Doc`, `Hit`) and, since OB-15, memory's narrow store port (`memory::Index`, `Find`); since OB-61 the secure random source (`random`: `Random`, `random::Failed`); since OB-77a the store port (`store`: the five part traits `Chats`, `Lines`, `Records`, `Ledger` and `Shared`, the whole `Store`, and the answer types they name, in Obeya's words, beside the traits, with the outcome `Fail`); `Fut`; `Secret` | core | serde, serde_json, tokio (`sync` alone, for the hints' receiver); serde since OB-77a, for the pages' `Serialize` types | O7.5 |
| `obeya-store` (`crates/store`) | The stores: `store.rs` as the crate's `lib.rs` (`Person`, `SqliteStore`, the schema); since OB-15 `SqliteStore` answers memory's `Index`; since OB-16b split by what it keeps, a move; since OB-77a the answer types are owned by the port, named at the crate that owns them with no re-export (the tehas-8d ruling of 2026-11-28); since OB-77f the port's `Store` is the one store trait, answered by `SqliteStore`, `own` and `Shared` in `shared.rs` with the parts beside it, and `lib.rs` keeps no store trait of its own: it keeps how a file is opened, and `shared.rs`, `chats.rs`, `lines.rs`, `index.rs`, `records.rs` and `person.rs` each part's reads and writes; `accounts.rs` whose file is whose and how an earlier file comes to an account; `copy.rs` the copy of `obeya.db` from before its last change | core, port (since OB-15) | rusqlite, serde, serde_json | O7.6 |
| `obeya-adapters` (`crates/adapters`) | The suppliers: `industry::{http, read}` (`HttpIndustry`), `gateway` (`Gateway`), memory's `LocalMemory` and `VipuneMemory`; since OB-61 `origin` (`authority`), the one reading of an origin, which industry's adapter and the config's check share | core, port (the store until OB-15) | bytes, http-body-util, hyper, hyper-rustls, hyper-util, serde, serde_json, tokio (`rt`, `sync`, `time`) | O7.7 |
| `obeya` (`crates/obeya`) | The program: `web/**`, `turn`, `tools`, `fixture`, `session`, `live`, `config`, `debug`, `mask`, `secrets`, `clock`, `random` (`random::System`, the `Random` port's answer from `ring`'s system source, since OB-61, and since OB-62a the helpers `random::bytes` and `random::id`); `assets` with `build.rs`, and `html` (`html::escape`, since OB-74b), went with the 2.0 alpha page rip-out; `claim`, the rule of which file a person who signs in meets, which `web/sign_in.rs` carries out, and `web/at_work.rs`, who works on a file now; `main.rs` and the one binary, `tehas-obeya`; `tests/it` and `tests/account` | all four | as before O7, less what moved; rusqlite a dev-dependency since O7.6, for the store's contract test | v0.6.3, the same name and path |

### The edges Cargo enforces

A crate names only the crates its manifest lists, so the compiler
refuses a path into any other crate. Cargo holds the edges between the
crates, and they point inward (R8). A path inside one crate, `crate::`
and its modules, Cargo does not see: a check holds each crate's own
paths.

- `obeya-core` lists no crate of Obeya. The decisions cannot reach the
  `Industry` trait, the store, an adapter or the program, nor tokio,
  hyper or rusqlite. Inside the crate, `core-inward` holds its files to
  its own modules.
- `obeya-port` lists the core alone, and `obeya-store` the core and the
  port. A port cannot reach the adapters' crate or the store, and the
  store cannot reach an adapter or the program: it answers memory's
  narrow port (`memory::Index`, since OB-15). Inside them,
  `port-to-adapter` holds the port to its own modules, never
  `industry::http` or `industry::read`, and `store-inward` holds the
  store to its root.
- `obeya-adapters` lists the core and the port, never the store or the
  program (since OB-15; the store before it). An adapter cannot reach
  the shell or another adapter: memory's adapters keep their index
  through `memory::Index`, which the store answers. Inside the crate,
  `adapters-inward` and `adapters-inward-lists` hold its files to its
  own modules.
- `obeya` lists all four. It is the composition root: `main.rs` builds
  the adapters and hands them to the shell as ports.

What Cargo does not see, the checks hold, each 0 at O7.8:

| What | Held by |
| --- | --- |
| Each inner crate depends on its allowed outside crates and Obeya crates alone | `crate-core`, `crate-port`, `crate-store`, `crate-adapters` (R8, standard `cargo-deps`) |
| No tokio feature but `sync` in the core's and the port's manifests, and the root's workspace tokio names no feature | `inner-crates-effects` (R3) |
| The core's code holds no effect: ring is there for `digest::sha256`, never `ring::rand` | `core-effects` (R3) |
| Inside `obeya-core`, the answer types (`answers`, `asks`, `plain`) name only each other, `outcomes` and decide's word owners (`state`, `releases`, `blueprint`, `frozen`, `presses`) | `types-inward` (R8) |
| `obeya-core`'s files reach only its own modules | `core-inward` (R8) |
| `obeya-store`'s files reach only its root; `obeya-port`'s only its own modules, never `industry::http` or `industry::read`; `obeya-adapters`' only its own modules | `store-inward`, `port-to-adapter`, `adapters-inward` and `adapters-inward-lists` (R8) |
| The decisions read and build no `Value` | `core-untyped` (R4) |
| Only `main.rs`, the fixture and the face name the adapters in the program | `program-adapters`, `program-adapters-lists`, `program-adapters-crate` (R8) |
| The fixture names no adapter but `industry::read` and `memory::LocalMemory` | `fixture-adapters` (R8) |
| The root is virtual, names every crate under `crates/` and globs none, has no `default-members`; every crate takes `[lints] workspace = true` and `serde_json.workspace = true` (`preserve_order`, so stored JSON keeps its order); `[[bin]] tehas-obeya` is in `obeya` alone, every other crate a library | `tests/it/crates.rs`, 3 tests |

The release does not change. `crates/obeya` keeps its package name, its
`[[bin]] tehas-obeya` and its version line, so `release.yml` and
`check.yml` build and check what they did. The inner crates are
libraries with no version of their own (`publish` is false), and the
program names each by path alone (`obeya-core = { path = "../core" }`).
`Cargo.lock` is committed with each step.

### Why the answer types are in the core

The O7 design at 11179cc had six crates, with `obeya-types` (answers,
asks, plain, outcomes) under the core. At d5f6b95 `types-inward` read
14, not the design's 1: the answer types call decide's word owners
(`releases::Slot`; `state`'s `kind_of`, `stage_name`, `own_frozen`,
`is_held`, `stage` and `PHASE_PREFIX`; `blueprint::Pressed`;
`frozen::Progress`; `presses::Waiting`), and decide reads answers, asks
and the digest (`core-inward` 7). Those edges are real knowledge, so
the types cannot sit below the core. Two other cuts were weighed and
left. Moving decide's word owners down drags `state`, `frozen`, `text`,
`blueprint` and `presses` with them, or splits the types from their
rules (R5). Moving the answers' readings up into decide puts `Value`
parsing in the decisions (`core-untyped` above 0), and `ViewState`'s
own methods are paths tehas-e2e uses. So the types and the decisions
are one crate, and `types-inward` and `core-inward` hold the edges
inside it. What that costs is under "Departures (R4, in obeya-core)".

### The e2e face

Ended with OB-19 (branch ob-19), beta.4. The section stays as the
record of what the face was and how it ended.

tehas-e2e read Obeya as a library, through the paths of v0.6.3's one
crate that `tests/it/e2e_seam.rs` held (see "Contract", "The library
paths tehas-e2e reads"). The face kept each of them valid while the
crates split: five `pub use` lines in the program crate that re-exported
an inner crate's items at their old paths (R9: expand, then contract).
Obeya's own code never went through it.

| Line | File | Kept | Since |
| --- | --- | --- | --- |
| `pub use obeya_core::{answers, decide};` | `crates/obeya/src/lib.rs:30` | `obeya::answers::*`, `obeya::decide::*` | O7.4 |
| `pub use obeya_port::Secret;` | `crates/obeya/src/lib.rs:31` | `obeya::Secret` | O7.5 |
| `pub use obeya_adapters::industry::{http::HttpIndustry, read};` | `crates/obeya/src/industry.rs:6` | `obeya::industry::HttpIndustry`, `obeya::industry::read::{ticket, tickets}` | O7.7 |
| `pub use obeya_core::outcomes::Fail;` | `crates/obeya/src/industry.rs:7` | `obeya::industry::Fail` | O7.4 |
| `pub use obeya_port::industry::{Industry, On};` | `crates/obeya/src/industry.rs:8` | `obeya::industry::{Industry, On}` | O7.5 |

Since O7.7 the program's `industry.rs` was the face alone; lib.rs kept
`pub mod industry;` for it, a module line that `facade` did not count.

Two checks held the face. `facade` (R9), pattern `^\s*pub use obeya_`
over `crates/*/src/**/*.rs`, counted the five lines against a max of 5,
each named in its why, above its fork value of 0 on purpose.
`face-only-e2e` and its `-lists` twin (R9) kept Obeya's own `src` and
`tests/it` off the face, so taking it away moved no line of Obeya's
own.

End. tehas-e2e #53 moved its `tests/obeya_seam.rs` to the crates' own
paths (`obeya_core::`, `obeya_port::`, `obeya_adapters::`), and #58
re-pinned the three crates at v1.0.0-beta.3, so nothing needed the face.
OB-19 (branch ob-19, beta.4) took the five lines away, with
`crates/obeya/src/industry.rs` and its `pub mod` line in lib.rs.
`tests/it/e2e_seam.rs` now pins what e2e names at the crates' own
paths; the face's own guard test went with the face. The three checks
stayed at 0 as guards, the shared script keeping every check the base
has: `facade` that no cross-crate `pub use` returns, and the two
face-only checks, their `allowed` lists emptied with the face's files,
that no face path returns in Obeya's own code ("Temporary rises"). The
lead told tehas-e2e first, as the standing order asks. The tehas-e2e
obeya seam ran against the branch head, recorded on the exact sha in
the beta gate log and the pull request. It was not part of
v1.0.0-alpha.1.

The e2e run at the alpha.1 candidate: tehas-e2e #45 ran green at Obeya
03641eb against tehas ae1e5ba and industry fe3f786, through these
paths: `cargo test --locked`, 23 passed, 0 failed, 0 ignored.

## Knowledge map

Step O1 of `docs/plans/2026-11-21-coding-standard-v2.md`, read at the fork
(v0.6.3, a38547a3). Each piece of knowledge, its owner, and where else it
is known. Counts are lines from a grep at the fork; a count held by a
check names the check in `.tehas/architecture.toml`. "Step" is the plan step
that moves the break. Paths are under `crates/obeya/` unless they name
another crate's directory: since O7 (see "Crates") the core is
`crates/core/src/`, the ports `crates/port/src/`, the store
`crates/store/src/lib.rs` and the adapters `crates/adapters/src/`. A
source line given for where something is now was checked against the
code at 532f53f1, and again at O7.8 in the files O7 moved; a line
marked "at the fork" is at a38547a3, under the fork's paths
(`src/answers.rs` and the rest, all in the one crate then), and the code
there has since moved or gone. What does not
move, the frozen list, is written out under "Contract" below.

### Outside names

| Name | Supplier | Owner | Known elsewhere | Check | Step |
| --- | --- | --- | --- | --- | --- |
| Industry's routes `/annex/obeya/take`, `/annex/obeya/who[?factory=]`, `/annex/obeya/signout`, `/annex/obeya/f/<f>/events`, the prefix `/annex/obeya/f/<f>/` (under `/obeya/` before the annex door) | industry | `crates/adapters/src/industry/http.rs`, `HttpIndustry`'s methods, since O4.9 | none since O4.9. At the fork 2: `src/web.rs:174` (the Ending decorator parsed the path back, `factory_of`), `src/web/api.rs:396` (`pass` built it from the page's path); `src/fixture.rs` 25 (`FixtureIndustry` matched the path segments; 0 since O2.1); the integration tests 115 (`FakeIndustry` keyed by method and path; 0 since O2.3, the contract tests on the samples the exception) | `industry-routes`, `fixture-routes`, `tests-industry-paths` | done (O4, O2) |
| Industry's route rests: `tickets`, `releases`, `releases/{plan,apply,move,prepare,release}`, `ticket/<n>[/session,/debug,/act,/text,/change,/comment]`, `file`, `report`, `skills` | industry | `crates/adapters/src/industry/http.rs` since O4.9 | none since O4.6. At the fork 26: web/api.rs 14, web/chat.rs 6, tools.rs 4, turn.rs 1, web.rs 1 | `industry-rests` | done (O4) |
| The transport helpers `industry::get`, `post`, `take`, `who`, `signout`, `skills`, and the port's `call` and `events` | industry | gone in O4.9: the port is one named method per ask, and `HttpIndustry::send` (private) is the transport | none since O4.9. At the fork 28 calls: web/api.rs 11, web/chat.rs 7, web.rs 4, tools.rs 4, turn.rs 2; and `call` made directly at `src/web/api.rs:400` (`pass`) and `src/web.rs:141` (`Ending`), 30 in the check | `industry-calls` | done (O4) |
| Headers `x-industry-annex`, `x-industry-annex-key`, `x-industry-session`, `x-industry-framed`, `x-industry-relay` (`x-industry-obeya` before the annex door); `Host` is the landing's authority | industry | `crates/adapters/src/industry/http.rs` names `KEY_HEADER`, `SESSION_HEADER`, `FRAMED_HEADER` and `RELAY_HEADER` and makes the request, since O4.9; since DRY-R1 `src/main.rs` hands the names to the program (`App::with_bridge_header` until #644, `App::with_door` since), which reads them on the inbound calls of industry's door: the bridge, and the room's calls industry relays, whose frame session names the person and whose framed version Obeya answers `reload` when it does not serve it | none since DRY-R1 (`src/web.rs` read `industry::http::KEY_HEADER`, an adapter's name, until then); `src/config.rs:81` documents the landing's origin; `crates/adapters/src/origin.rs` (obeya-adapters since OB-61, obeya-port from O7.5) reads its `authority` as a `Host` header, for the config's check and the adapter alike, since O7.2d | `industry-headers` | done (O4) |
| What industry's statuses mean (400, 401, 403, 404, 409, 413, 5xx, 504) | industry | `crates/adapters/src/industry/read.rs`: the status table maps them to `Down`, `Why` and the named answers; the stream's refusal too (`stream_refused`), since O4.9; the one table of a status for each `Why` (`STATUSES`, read by `why_of_status`) beside it since OB-77g (#351), in `crates/core/src/outcomes.rs` from OB-13b until then, so the core's outcomes name no status | none since O4.7. At the fork 26 places by the old reading, a `match` counted once: web/api.rs 15, web/chat.rs 6, web.rs 3, turn.rs 2 (27 by today's checks) | `industry-statuses` | done (O4) |
| Industry's sentences `KEY_REFUSED`, `NOT_READER`, `NO_RELEASES` | industry | `crates/adapters/src/industry/read.rs` | none since O2.1. At the fork `NO_RELEASES` at `src/web/api.rs:384`, compared at 424, and `src/fixture.rs:206` | `industry-sentences` | done (O4, O2) |
| Industry's answer shapes (N1 to N13, R1 to R6, D17, skills) | industry | `crates/core/src/answers/` (since OB-16a, #326, which split `answers.rs` by what each part reads, behind the one `answers::` path), typed, tested on industry's samples in `tests/industry-samples/` (70 at industry 4047d9e0; 51 at 9e2458b0 when first written) | the ticket view read raw by key: 0, and read by its own types since #316 (OB-10e): `answers::View`, `ViewState`, `Question`, `Action` and `Entry` answer the shell's reads in `tools.rs` (was 11), `turn.rs` (was 3) and `web/chat/presses.rs` (was 2), and one that does not read is unreadable, never a default (A6, OB-46); `decide::offers::press_checked` checks a press against the whole view read, from the ticket as the caller got it, and offers reads no `Value` (OB-17, reworked by #316: `Verbatim::listed` and `question` are gone); what passes through whole is only the R4 pass-through list below and the edge's `Verbatim::progress`, `presses` and `finished`, tested on industry's samples; none in decide or web.rs (O6.5 typed `millwright_news`; O6.10 moved `others_pressed`'s, `took`'s and `progress_facts`' reading, and web.rs's done test, into those three); the releases answer and the list read typed by `decide::releases::Places::from_releases` and `decide::tickets::tickets_from` since O4.4; industry's sentences in a view and an answer made plain by `Verbatim::plain_view` and `plain_answer` (O6.11), so `view[` is 0 in the core; at the fork parsed to check and then used raw at tools.rs:356, web/api.rs:458-463,717,1278, web/chat.rs:471,600,817,946; the session piece typed as `decide::console::Shown` since O6.9; the flow events read through `Fields` by name since OB-10e; the flow's kind words owned by `answers::FlowKind` (`of`, `word`) since OB-77g, the debug output matching its variants and never one of industry's words; a written floor, named by the rc.2 re-grade: `src/fixture/sent/` writes industry's answer shapes field by field, one module per answer since #456 (the module re-exports its items at `pub(super)`, the width they had as one file), the fixture's play of the supplier, its bytes read back through `industry::read` as the app reads every answer the fixture sends, so the writer and the reader agree (`fixture-adapters` 0) | `untyped-signatures`, `untyped-fields` | O4, O6 |
| Industry's releases and view as the page reads them (passed through by `releases_reply`, `src/web/api/releases.rs`, and the ticket's `view`, `src/web/api/tickets.rs`) | industry | `crates/core/src/answers/` (since OB-16a, #326) | none on the page since OB-13a: `assets/obeya-answers.js` reads the releases, an Auto release plan and a ticket's view into Obeya's names (`factory`, `plannedOf`, `viewOf`, typed in `assets/obeya-types.d.ts`); at the fork the releases fields (`.slots`, `.units`, `pin.issue/epic`, `.basis`) were 39 lines in 10 JS files, the view fields (`.millwright`, `.logbook`, `.pending`, `.progress.stages/detail`, `.question.answers` since AP, D26) 13 lines in 5, and 50 lines in 12; `roll.auto` is `Roll::auto`, required (no-compat item 6) | `industry-fields-pages` | done (OB-13a) |
| Industry's request bodies (take, text, change, move, apply, prepare, release, comment, file, report, close, an answer) | industry | `crates/adapters/src/industry/http.rs`, from the requests of `crates/core/src/asks.rs`, since O4.9 | none written elsewhere since O4.7; what goes as it came is kept as `asks::AsCame` (a press other than an answer or a reply, a move's `pin` and the chat's `to`, an apply's `basis`: the owner's calls under "Found on the way") | none | done (O4) |
| Industry's stream: `event:`/`data:` framing, the hint kinds | industry | `crates/adapters/src/industry/http.rs` (framing, the event limit), `crates/adapters/src/industry/read.rs` (`hint`, the kinds as `answers::Hint`), `answers::HINTS` (the kinds' words) | none since O4.8: `hint` in `src/web/chat/upstream.rs` matches `Hint`; `chat` is `Hint::Other` | none | done (O4) |
| Industry's word sets: state kinds, release slots, board stages | industry | the state kinds: `decide::state::Kind`, the one owner since O6.14a (its words written there alone; `Plugin` and `Other` keep a plugin's phase and an unknown word as they came, D28, D32; `stage`, `kind_of`, `is_held`, `waits_on` and the rest match it; the fixture matches it too); the slots: `decide::releases::Slot` (D8), the one owner since O6.14a (`Slot::WORDS`, `word`, `of`), and `answers::SlotWord` types industry's slot as a `Slot` or a word Obeya does not plan with; `Ticket.kind`, `ViewState.kind` and `Ticket.release` stay `String`, parsed by `Kind::of` and `Slot::of`. the board stages: `decide::state::BoardStage` since OB-13d (`of`, `word`), and `BoardTicket.stage` stays `String`, parsed by `BoardStage::of` | at the fork, state kinds: decide.rs 39, fixture.rs 32, tools.rs 6, web/chat.rs 5, plain.rs 4, web/api.rs 2, web.rs 2, bridge.rs 2, turn.rs 1; slots `current/next/backlog`: tools.rs 9, fixture.rs 8, decide.rs 7, web/chat.rs 4, web/api.rs 1; quoted in 7 JS modules | `state-words` 0 (the fixture counted, the kind `phase` added, a word in a value counted since OB-13d), `board-stages` 0, `slot-words` 0, `page-words` 0 | done in Rust (O6.3, O6.14a); the pages' copies in O8.14; the pages compare the stage words in `assets/obeya-stage-words.js` and the slot and press-kind words in `assets/obeya-text.js` (`shipped`, `inReview`, `planning`, `working`, `frozenAs`, `isCurrent`, `isNext`, `closing`, `holding`, `replying`, `asks`), each set in its own module since #431 and in `assets/obeya-text.js` alone since DRY-R1 item 1, 47 lines in 12 modules before |
| Industry's sign-in hand-off `<landing>/auth/frame` | industry's landing | none in Obeya since the 2.0 alpha page rip-out, which took `assets/obeya-signin.js`, the page that opened the pop-up, with the pages; Obeya's side is `POST /api/session` alone (`session` in `src/web/api.rs`), which trades the `code` and `verifier` it is sent at industry's `/obeya/take` | none | `industry-in-pages` | none |
| The gateway's chat wire (messages, roles, `tool_calls`, `tool_call_id`, an answer's `choices[0]`, `finish_reason`, `usage.total_tokens`) | gateway | `crates/adapters/src/gateway.rs`: private wire structs write the request from the port's `Message`, and `read` reads the answer | none since O5.9; the fixture is counted. At the fork `gateway-wire` counted 43: 10 the wire in turn.rs and 7 in `FixtureModel` (`role` and `tool_call_id`); 26 a line's or an answer's `"choices"`, which the narrowed pattern no longer counts. The tests name the wire only in the contract tests on the recorded samples (`tests/it/gateway_samples.rs`, `tests/it/gateway_port.rs`; `tests-gateway-wire`) | `gateway-wire`, `tests-gateway-wire` | done (O5) |
| The gateway's tool wire (`type: function`, `function`, `arguments`, `parameters`, `properties`, `additionalProperties`, `minItems`, `maxItems`) | gateway | `crates/adapters/src/gateway.rs`: the wire structs write a call and a tool's schema from the port's `ToolCall` and `ToolSpec` | none since O5.5; the fixture is counted. At the fork 6: tools.rs 4, turn.rs 2, and the test model read `t["function"]["name"]` | `gateway-tools-wire` | done (O5) |
| The gateway's route, auth and busy statuses | gateway | `crates/adapters/src/gateway.rs:65,92,106` | none | `gateway-route` | none |
| The industry API versions Obeya needs (`gateway`, `obeya`) and serves (none yet), each `major.minor`, and the declaration that says them, `{"requires":1,"apis":{...},"serves":{...}}` | industry | `crates/adapters/src/industry/needs.rs`: `NEEDS`, `SERVES` and `Declaration`, written by `tehas-obeya requires --json` (`src/main.rs`) and the release's signed requires file; the version form `ApiVersion` and the fit rule `fits`, with its `Misfit`, are the core's, `crates/core/src/decide/apis.rs` | none: `src/config.rs` reads `industry_apis` into the core's `ApiVersion`; `fits` is called twice, at start by `ready` in `src/main.rs` against `industry_apis`, and on every answer by `HttpIndustry::fit` in `crates/adapters/src/industry/http.rs` against the `x-industry-apis` header, read by `read::served_apis`; the header's name is written in `http.rs` alone | `industry-headers`, `exit-codes` | none |
| `config.json` keys | industry writes it | `src/config.rs`, the one owner since O6.14b, tested on industry's sample: `Config` and its tables, with the required `industry_apis` (API names to the core's `ApiVersion`, `major.minor`, in `crates/core/src/decide/apis.rs`, #559, required since #443), and `Limits::MESSAGES` and `Limits::TOKENS`, the two limit keys' names, held equal to serde's by a test | none since O6.14b: `App` holds the parsed `config::Config` (`App::config`), `main.rs` hands the loaded one over, the fixture builds its own in `fixture::site` (`src/fixture/model.rs`), and main.rs's `fixture_config` sets only the `--gateway` model on it (O7.2h), and `web/api/chats.rs` `limit_word` reads `Limits::MESSAGES` and `TOKENS`. Before O6.14b `web::Site` restated the fields (`src/web.rs:57-69`), copied field by field at `src/main.rs:274-286`, and `limit_word` wrote two key names again; the check counted 6 then | `config-keys` | done (O6.14b) |
| The `serve` command line and exit codes | industry's unit | `src/main.rs`; `older` for whoever runs Obeya, `src/older.rs` | none | `cli-flags`, `exit-codes` | none |
| Environment and secrets: `INDUSTRY_ANNEX_OBEYA_KEY`, the file `INDUSTRY_GATEWAY_KEY_MILLWRIGHT`, the `INDUSTRY_*KEY*` scrub | industry's install | `src/secrets.rs` since O7.2f: the three names, `KEY_MIN`, `scrubbed`, `group_secret` and the key's rule `obeya_key`, named by `obeya::secrets` since OB-62a (re-exported from lib.rs before it); before it split, names in `src/lib.rs:42-61`, rules in `src/main.rs:179-192` | none since O7.2f: `VipuneMemory::new` takes the scrub, handed in by main.rs; before it `src/memory.rs` called `lib::scrubbed` | none | done (O7.2f) |
| State files: `<state>/obeya.db`, `obeya.db.before-2` (`crates/store/src/copy.rs`), `people/<key>.db`, `people/<key>.files-lock`, `people/<key>/files/<id>`, `people/<key>/vipune/` | filesystem | `crates/store/src/shared.rs` (`SqliteStore::person` names the person's database, its `files` folder and `files-lock` beside it; `SqliteStore::open` the shared `obeya.db`; the crate root only says this in its own text) | `crates/adapters/src/memory.rs` (`VipuneMemory::root` and `run`) builds the vipune folders from the person's own folder, `Index::home`, which the store answers with `Person::root()` (since OB-15; before it the adapter read `Person::root()` itself); `file` in `src/web/api/files.rs` leans on the key's form for a draft id | none | closed at O7: the store is obeya-store (O7.6) and vipune's folder the memory adapter's (O7.7); the two places left are named here |
| The SQLite stores' tables | SQLite | `crates/store/src/lib.rs` | none since O6.12: memory asks the store by method (`Person::remember`, `recall`, `remembered`, `forget`, `forget_all`), and since OB-15 through memory's port, `Index` (`keep`, `find`, `kept`, `forget`, `forget_all`, `home`), which `SqliteStore` answers with those methods; at the fork 7 in `src/memory.rs` (rusqlite, the memory index, a read of `chats`) through `Person::with`, private to the store since O6.13; the tests' SQL lives in the store's contract test alone (`tests/it/store.rs`), which other tests ask by name for a failure play or an old file | `store-sql`, `tests-store-sql` | done (O6.12, O6.13; obeya-store since O7.6) |
| The memory store: the FTS5 index; vipune's command line and environment | vipune | `crates/adapters/src/memory.rs`, behind the port in `crates/port/src/memory.rs`; since OB-15 the FTS5 expression is the store's (`fts_of`, `crates/store/src/index.rs` since OB-16b), built from the port's `Find`, words alone | the index is created in obeya-store (`crates/store/src/lib.rs`) and its rows removed twice: `Memory::remove` and `clear`, then `SqliteStore`'s `Store::remove_chat` and `clear` (memory first since OB-69); the program name is the adapter's since OB-7G (`VipuneMemory::PROGRAM`, read by main.rs to name the binary and by `root` to name each person's folder) | `store-sql` | done (O7.5, O7.6, O7.7: port, store and adapter in their crates) |
| The host bridge: `GET /bridge/<f>.json`, the fragment's fields, the note sentences | industry's workshop | `crates/core/src/bridge.rs` (fields), `src/web.rs` (the route: the `bridge` arm of `App::handle`; the key: `App::bridge`) | the note sentences written once since O6.3, in `decide::state::Wait::text` (`crates/core/src/decide/state.rs`), at the fork again at `src/decide.rs:715-716`; `rfc3339` lives in bridge.rs and is used by debug.rs and the fixture (`src/fixture/state/`, `src/fixture/world.rs`) | `bridge-fragment` | O6 |
| The page API's routes, and what its statuses mean | Obeya's pages | `route` in `src/web/api.rs`, and the arms under a factory in its `factory`; on the page none since the 2.0 alpha page rip-out, which took with the pages the client in `assets/obeya-routes.js` (since O8.3), the statuses read in `MEANS` and `meaning` in `assets/obeya-answers.js`, and `assets/test/routes.test.mjs`, which held the asks equal to the router | none since the page rip-out took the callers; before it none since O8.5b, when every caller asked by name, the client was private to obeya-routes.js and no raw status was compared outside the data and routes modules | `page-api-routes`, `page-statuses`, `page-requests` | none |
| The places the shell opens the room at: `#/`, `#/t/<n>?view=ticket`, `#/?view=milestones` (D52) | the room plugin | `parseRoute` and `routeFromLocation` in `plugin/room/src/view/route.ts`; the shell's list of them is tehas-interface's, `crates/program/src/view_page.rs` | none in this repository | none | held by `plugin/room/tests/route.test.mjs` and `forms.test.mjs` |
| The page's addresses `/f/<f>/`, `/c/<cid>`, `/t/<n>` | Obeya's pages | none in `App::handle` (`src/web.rs`) since the 2.0 alpha page rip-out: an address under `/f/` is Not found, as the Contract table's page addresses row says; until then the `/f` arms there, and on the page `assets/obeya-route.js` since O8.10: `baseOf` the `/f/<f>` base, `chatAt` a chat's or a ticket's own address under it, and the routes after it; in Rust the factory base `/f/<f>/` is built by `decide::refs::page_base` since OB-7G and was read at the bridge's menu (`crates/core/src/bridge.rs`) until 2.0.0-rc.2, since when no code of Obeya's own reads it: it is kept for the menu item that returns when industry's shell frames Obeya's embedded UI plugin (tehas-app/tehas-annex-obeya#592); and until the page rip-out it was read at the `/f/<f>` redirect and the fixture's served line (`src/web.rs`, `src/main.rs`) | `/f/{f}/` written three times before OB-7G: the bridge's menu, the redirect and the fixture's line; none since, the base is `page_base` alone. In JS none since O8.10. At the fork 4: obeya-markdown.js 2, obeya-log.model.js 1, and obeya-page.js 1, which built the `/f/` base | `page-addresses` | done on the page (O8.10) and in Rust (OB-7G) |
| The live stream `/api/f/<f>/live`, server-sent events since O8.8 (named by kind, the data the same JSON with `kind`, D29), its event kinds (`reach`, whether industry's stream can be reached, since OB-68) | Obeya's pages | `src/live.rs` on the server since O8.7: `News`, one variant a kind, written kind first with today's bytes (a test pins each), `News::name`, and `News::frame`, the event as the stream writes it; on the page `assets/obeya-events.js` (`LIVE`) since O8.6, today's words keyed by `News`'s variants; these are Obeya's own kinds and keep its words (D30); the factory's events go under the kit's names, `answers::FACTORY_EVENTS`, which `tests/it/industry_samples.rs` holds equal to the kit's `names` in `kit/events.js` (api/events.txt), the same at tehas 422328ba (O8.15) and at its signed v2.0.0-alpha.1 (OB-22) | at the fork 24 writes: web/api.rs 10 (one a search hit of the same form), web/chat.rs 8, web.rs 6; since O8.7 none outside live.rs; the 2 the check counted after it, neither a live event, are named by their owners since DRY-R6: the search hits are `Hit` in web/api.rs, and the fixture's closed ticket state is built by `state_of` as every other, so the check counts 0; read by kind in `assets/obeya-page.js` 7 and `obeya-page.state.js` 5 (O8.1), through `LIVE` since O8.6, which the check counts 0; `refill` had no reader and is not sent since O8.7 (D27) | `live-event-kinds`, `live-kinds-pages` | O8 (O8.6 to O8.9) |
| The shell's `data-obeya-*` attributes | Obeya's pages | none since the 2.0 alpha page rip-out, which took the shell and its attributes with the pages; until then `src/assets.rs`, `assets/obeya.html`, and on the page `shell(d)` in `assets/obeya-routes.js` since O8.12, read once for each document, which the routes' paths, obeya-page.js and, through `use(d, css)`, obeya-kit.js's stylesheet links read | none since the page rip-out; until then `FALLBACK_SHELL` (`src/assets.rs`), and at the fork the factory read twice (`obeya-routes.js`, `at`, and `obeya-page.js:45`) and the CSS map parsed in obeya-kit.js; on the page none since O8.12 | `pages-json-parse` (the CSS map) | O8; done on the page (O8.12); ended with the 2.0 alpha page rip-out |
| The kit (`vendor/tehas` at tehas-factory's signed v2.0.0 since 2026-12-02, v2.0.0-rc.1 before it that day, v2.0.0-beta.2 since 2026-11-30, v2.0.0-beta.1 since OB-35, at v2.0.0-alpha.1 since OB-22, before it `refactor/coding-standard-v2` 422328ba unsigned since O8.15; `host/fun/kit`, linked as `assets/kit`; re-pinned to the signed beta kit v2.0.0-beta.1 by OB-35; Obeya 1.0.0's kit: D23 (the owner, 2026-11-29)) | tehas | `vendor/tehas/MANIFEST`, written by `scripts/tehas.py` | its file list again in `src/assets.rs:295-305`, `scripts/tehas.py:60-67`; `build.rs` reads it from the kit's own `MANIFEST` since OB-60b | none | done (O8.15) |
| Browser storage keys, `BroadcastChannel obeya-presses:<f>`, page events | browser | the channel and the page's event names in `assets/obeya-events.js` (`windows`, `islandEvent`) since O8.6, and islands speak through the kit's `emit`; since O8.14 the storage keys in `assets/obeya-page.state.js` (`KEPT`), which obeya-page.js, obeya-composer.render.js and obeya-log.render.js import and obeya-columns.js reads from the page (`P.kept`) | before O8.14: `localStorage` 6 lines in obeya-columns.js, obeya-composer.render.js, obeya-page.js; `obeya-log-hidden` in two; none since; the channel, the island key and the forged document events 6 (O8.1): obeya-acts.render.js 2, obeya-parts.render.js 2, obeya-page.js 1, obeya-prioritize.js 1; 0 since O8.6 (View session, Debug output and Prioritize said by the chat and ticket islands) | `page-events` | O8 (O8.6, O8.14) |
| `GET /health`, `POST /fixture/reset` | the unit, the oracle | the routes in `src/web.rs` (`App::reset`, through `web::Fixture`); the reset's words in `src/fixture/world.rs` (`ResetAsk`), and the fixture's `config::Config` in `fixture::site` since O7.2h | none since O7.2h: main.rs sets only the `--gateway` model on `fixture::site`'s config. Before it the reset words were read in web.rs and the fixture's config written in main.rs (`fixture_config`) | `program-fixture`, `fixture-web` | done (O7.2h) |
| Release assets, tehas's release downloads | industry, tehas | `scripts/pack-release.sh` (the requires file too, from `tehas-obeya requires --json`), `scripts/sign-release.sh`, `scripts/tehas.py` | none | none | none |

### Obeya's own knowledge

| Piece | Owner, or proposed owner | Known elsewhere | Check | Step |
| --- | --- | --- | --- | --- |
| A chat line's data (choices, press, pressed, edit, status, queued, shaped, internal, failed, adds) | the store, as one `Line` type: `Line.data: LineData` since O3, the types owned by the port since OB-77a (`Line`, `LineData` and `LineData::of` in `crates/port/src/store.rs`), at the fork `Value` | at the fork `data["..."]`: turn.rs 15, web/chat.rs 11, web/api.rs 6, store.rs 4, debug.rs 4, tools.rs 2, decide.rs 1, web.rs 1; choice items built at turn.rs:54,517,537,548 and web/chat.rs:29 at the fork; now by `Choice::new` in `crates/port/src/store.rs` (since OB-77a; in `lines.rs` from OB-16b), called in `turn.rs` (the try-again choice and the turn's choices) and `web/chat.rs`, and in the fixture's model; JS models and renders | none | O3 |
| A chat's kind words (wizard, ticket, epic) | the port: `crates/port/src/store.rs` since OB-77a, as `ChatKind` (`Chat.kind: ChatKind`, its `of` and `as_str`); on the page `assets/obeya-chat-words.js`: `isWizard`, `isEpic` and `aboutTicket`, which `chatKind`, `chatTitle` and `chatState` read too, the words read through one module since O8.11 and from their own since #431 | At the fork, Rust 18: compared web/chat.rs 5, web/api.rs 5, turn.rs 3, tools.rs 2; written web/api.rs 2 (`web/api.rs:612,672`), tools.rs 1 (`tools.rs:241`). JS 36 in 11 modules: obeya-chat.model.js 11, obeya-side.model.js 5, obeya-chat.render.js 4, obeya-page.js 4, obeya-acts.render.js 3, obeya-composer.model.js 3, obeya-ticket.model.js 2, one each in obeya-account.model.js, obeya-log.model.js, obeya-mega.model.js, obeya-ticket.render.js. In JS none since O8.11 | `chat-kinds`, `chat-kinds-pages` | O3; done on the page (O8.11) |
| A line's speaker words (person, helper, note, status; any other kept as `Speaker::Other`, D31) | the port: `crates/port/src/store.rs` since OB-77a, as `Speaker` (its `as_str` and `of`) | compared at web/chat.rs 3, tools.rs 2, decide.rs 1, web.rs 1; mapped to roles at debug.rs:50-54, turn.rs:268-292, web/api.rs:1205,1491; since OB-10d + OB-13c every one matches `Speaker`, and a word read from memory's index is read with `Speaker::of` | `speaker-words` | O3; done (OB-10d + OB-13c) |
| The draft card, and its `joined` rule | the port: `Chat.draft: Option<StoredDraft>` in `crates/port/src/store.rs` since OB-73 (#356), a `Draft` as kept or `Unreadable` with the stored text whole, read by `Chat::draft` (`Option<Draft>` before; the answer types left the store for the port in OB-77a) | `joined`: `Draft::joined` and `Chat::joined` in `crates/port/src/store.rs` (OB-16b wrote them into `chats.rs`, OB-77a moved them with the types), and `Filing::joined` in `crates/core/src/decide/filing.rs` | none | O3 |
| A draft's kind (`idea`, `problem`) | the core: the `DraftKind` enum in `crates/core/src/asks.rs` since OB-7a (`ALL`, `WORDS`, `word`, `of`; serde lowercase), as `PressKind` does its words; the port's `Draft.kind` is a `DraftKind` (`crates/port/src/store.rs`). It lives in the core because the port reads the core: the core is the crate both the decides and the stored `Draft` can name (R8) | the words are written only by `word` and read only by `of`: `draft_shape` takes a `DraftKind`; `draft_of` reads the word with `of` and refuses any other with the same sentence; the tool's `one_of` offers `DraftKind::WORDS`; the fixture's model matches the variants; the pages asked `isProblem` in `assets/obeya-text.js` (the chat and ticket models), and that copy and the `assets/test/words.test.mjs` that held it equal to `DraftKind::WORDS` went with the pages; none since the pages left. `a_draft_is_an_idea_or_a_problem_of_a_titled_shape` (`crates/obeya/tests/it/decide/offers.rs`) reads the two words with `draft_of` and refuses any other. A stored kind outside the two words makes the draft `Unreadable`, never a guess | `draft-kinds`, `draft-kinds-pages` | OB-7a |
| Debug record kinds (`given`, `sent`) | the port: `crates/port/src/store.rs` since OB-77a, as `RecordKind` (its words `RecordKind::GIVEN` and `SENT`), carried by `Record` and by `RecordData` (`Given`, `Sent`), which `Person::record` takes, since OB-10d + OB-13c | at alpha.1 `pub type Record = (i64, String, Value)` (`crates/store/src/lib.rs:54`) hid `Value` from `untyped-signatures`; counted by `untyped-fields` since ARCH-TIGHTEN; read in debug.rs, web/api.rs. Since OB-10d + OB-13c debug.rs matches `RecordKind`, turn.rs writes a `Given`, web/chat.rs a `Sent` | `record-kinds` | O3; done (OB-10d + OB-13c) |
| Use kinds (`message`, `tokens`) | the port: `crates/port/src/store.rs` since OB-77a, as `Use`, which `used` and `uses_since` take, since OB-10d + OB-13c | turn.rs:416,436; web/api.rs:715,743 at alpha.1; none since OB-10d + OB-13c | `use-kinds` | O3; done (OB-10d + OB-13c) |
| The time | `App::now()` (`src/web.rs`); the wall clock in `src/clock.rs` (`now_ms`) since O7.2g, read there and in main.rs only | at the fork `crate::now_ms()` at `store.rs:403`, `web/api.rs:370` and 10 in fixture.rs; none since O7.2g: `SqliteStore::open(root, clock)` is handed the clock that stamps `people.seen`, the fixture's `World` keeps a clock that defaults to `clock::now_ms` and hands its `State` the time, and the tour's stamp and the fixture's seed take `app.now()` | `shell-clock` | done (O7.2g) |
| The file kinds: which extension is served as which content type | `src/kinds.rs` since OB-7C: one table of rows, each with its extension and content type, and one reader, the upload (`kind_of`, `src/web/api/files.rs`), as `src/kinds.rs` says of itself; the page and live readers, `build.rs` and `src/assets.rs`, went with the 2.0 alpha page rip-out | none since OB-7C. Until then the map was written three times: `build.rs` (`kind`), `src/assets.rs` (the live js and css) and `src/web/api.rs` (`kind_of`), where the page's `text/plain` kept its charset and the upload's did not | `tests/it/kinds.rs` pins every answer of its one reader | done (OB-7C) |
| Helper tool names | `src/tools.rs`, the `Tool` enum (`Tool::ALL`, its names, `Tool::parse`; `Name::Unknown` for a name Obeya does not know) | the prompts (`src/system-*.md`), prompt craft; `FixtureModel` calls a `Tool` (`src/fixture/model.rs`, `call`). At the fork: tools.rs 29 lines, fixture.rs 20 | `tool-names` | done (O5) |
| The prompt's sentences | `src/turn.rs` (`INTRO`, `CATCH_UP_ASK`, `ABOUT`, `FROZEN_WHILE`, `TICKET_DATA`, `NOTE_LEAD`, `SESSION_IS_OPEN`) and `crates/core/src/decide/skills.rs` (`FROM_THE_PLUGIN`), as consts | `FixtureModel` compares with the consts. At the fork it parsed 13 back, written again | `prompt-sentences` | done (O5) |
| The plugin skills' answer words: the API it reads and the chat it is for | `crates/core/src/answers/skills.rs` (`Skills::API`, `Skills::CHAT`) since OB-7 R1-a, read by `decide::skills_hold` and served by the fixture's industry (`src/fixture/sent/skills.rs`, `src/fixture/world.rs`) | none since OB-7 R1-a. Until then written again at the check (three) and in the fixture (five); `test/words.test.mjs` held the reads until the pages left; the fixture reads the consts from their owner (`crates/obeya/src/fixture/sent/skills.rs`), so no copy is left to hold | none | done (OB-7 R1-a) |
| Stage words and names | `decide::state::Stage` (`WORDS`, `name`; the stage filter in `src/tools.rs` reads `Stage::WORDS` since O6.3) | the page's copy in `assets/obeya-stage-words.js` (`STAGES`, `CHANGE`; in `assets/obeya-text.js` since O8.14, its own module since #431), which obeya-route.js's stage ids and obeya-progress.js's names read, went with the pages; `test/words.test.mjs` held them equal to `Stage::WORDS` and `Stage::name` until then, and `each_stage_word_is_read_back_and_named` (`crates/obeya/tests/it/decide/state.rs`) holds the words and names now | none | done (O8.14) |
| Waiting sentences ("A question waits for an answer", "Stopped, waiting for a person", "Ready for your go-ahead") | `decide::state::Wait` (`text`, `waits_on`) since O6.3 | none: `decide::needs` and `bridge::note_of` ask `waits_on`; at the fork written twice, `needs` and `bridge.rs:52-53` | none | done (O6.3) |
| Limit names (the page's `limit` words for a refused message) | `src/web/api/chats.rs` `limit_word`, beside its one caller, since O6.7 (in `src/web/api.rs` until #392) | none in Rust; two are `config.json` keys, read from `config::Limits` since O6.14b (see that row) | `config-keys` (the two keys) | done (O6.7, the keys O6.14b) |
| Press kinds and labels; close reasons; the note limit; input limits; chat id and ticket number forms | `src/decide.rs`; since O6.6 the chat id and ticket number forms in `decide::refs` and the command names in `decide::commands`; since O6.7 the input limits in `decide::limits` and the comment limit in `decide::logbook`; since O6.8 the press kinds in `asks::PressKind::WORDS`, the close reasons in `asks::CloseReason::WORDS`, the labels in `decide::presses` and the note limit in `decide::closing` | the page wrote them again (obeya-text.js, obeya-close-words.js, obeya-fit.js, obeya-acts.render.js, obeya-composer.render.js, obeya-mega.render.js, obeya.html, obeya-markdown.js, obeya-route.js); since O8.14 `test/words.test.mjs` read the Rust constants by name and held the copies equal (the press kinds, labels and close reasons, the message, reply, note and file limits, the pin cap, the chat id form, a ticket number in an address), until the page copies left with the pages. `the_asks_words_are_decides` (`crates/obeya/tests/it/industry_samples.rs`) holds the press kinds and the close reasons equal to their `WORDS` now, and `every_answer_reads_as_its_type` there holds a sample row's reasons equal to `CloseReason::WORDS`. The three drifts O8.14 found, the PM's ruling (DRIFTS, D35): a command's name takes `decide::commands`' 32 characters on the page too (`NAME_CHARS`); a chat named in a message is a mention and a link only in `is_chat_id`'s form, `chat_refs` and `obeya-markdown.js` (from `CHAT_ID`) held to one list of samples, `tests/chat-ref-samples.json`, held by `mentions_are_the_samples_the_page_links` (`crates/obeya/tests/it/decide/refs.rs`) since the page's node test left; a duplicate's leading zero is no drift, the field read kindly and the address two inputs with their own rules | none | done (O8.14, DRIFTS) |
| The hold reason's limit, 300 characters (a hold's reason is 1 to 300) | `crates/core/src/decide/limits.rs` (`HOLD_REASON_CHARS`) since DRY-R1, read by `decide::offers::hold_reason` since OB-17 (by `propose_press` in `src/tools.rs` before); the page's copy was the hold field's `maxLength` in `assets/obeya-acts.render.js`, held equal by `test/words.test.mjs` as the other input limits were, until both left with the pages; none since the pages left | none since DRY-R1. Until then written twice: `src/tools.rs:717` and `assets/obeya-acts.render.js:544`, with no owner and not held equal | none since the pages left | done (DRY-R1) |
| A ticket's title and text limits (one line of 1 to 256 characters, a text of at most 20,000), a command's text (2000), a file (10 MB), what one person may keep (200 files, 200 MB), a debug output filed (960 KiB, what one answer to the room holds) and its answers (200, 4000), and each route's body limit | the ticket's in `crates/core/src/decide/text.rs` (`TITLE_CHARS`, `TEXT_CHARS`, `is_title`, `title_refused`), read by `decide::offers::draft_of` since OB-17 (by `draft_ticket` in `src/tools.rs` before), by `edit_of`, and by the fixture's change, which plays industry's rule; the command's in `decide::commands::TEXT_CHARS`; the file's in `decide::limits::FILE_BYTES`; the per-person caps on what a person may keep in `decide::limits::FILES_KEPT` and `BYTES_KEPT`, judged by `decide::limits::may_keep` and read by `upload` in `src/web/api/files.rs` through the store's `Lines::holding`, which counts the person's `files` rows, their one owner, since #346; the report's in `asks::ReportAsk` (`TITLE_MAX`, `SAID_MAX`, `OUTPUT_MAX`), read by `report` in `src/web/api/tickets.rs` and the fixture's report; each route's body limit in `src/web/api.rs` (`body_max`, beside the routes), the upload's and the report's built from `FILE_BYTES` and `OUTPUT_MAX`. Every refusal sentence is built from its constant since OB-85, with the same bytes; the pin refusal joined them at OB-7B, as `decide::limits::pins_full` built from `PINS_MAX` (until then the shell wrote "Five chats" apart from the cap, at `src/web.rs`). Since OB-60a a point's 500 characters are `decide::text::POINT_CHARS` alone (the tool's text built from `point_chars!`, its literal), and a file's name and a search's words take `decide::limits::FILE_NAME_CHARS` and `SEARCH_CHARS` (200 each) | the page's copies: the address's search words and list filter in `assets/obeya-route.js`, the file toast's "10 MB" in `assets/obeya-page.js` and the debug form's `maxLength`s in `assets/obeya-debug.js`, held equal by `test/words.test.mjs` until the page copies left with the pages; none since the pages left. Until OB-85 the numbers were written again in the sentences (`src/web/api.rs` and `src/tools.rs`), the title rule three times (`src/tools.rs` twice, `decide/text.rs`) and in the fixture, the command limit as a bare 2000, and the body limits chosen in `src/web.rs` | none since the pages left | done (OB-85) |
| The ticket list's freshness ages (how fresh a read must be before a press on a ticket acts, and for the page's state) | `crates/core/src/decide/limits.rs` (`TICKETS_FRESH_MS`, `TICKETS_FRESH_FOR_STATE_MS`) since OB-7B, asked by the five `tickets_fresh` callers: three in `src/web/chat/presses.rs`, the state's in `src/web/api.rs`, and `App::frozen_now` in `src/web.rs`, which `say` in `src/web/api/chats.rs` calls; `App::tickets_fresh` in `src/web.rs` takes the age as it always did | none since OB-7B. Until then bare ages with no owner: 30 000 ms at `src/web/chat.rs:1028` and `:1117` and `src/web/api.rs:842`, and 15 000 at `src/web/api.rs:584` | `tests/it/decide/limits.rs` pins both ages | done (OB-7B) |
| Offer rules (one point, one change, three proposals, a press, a move, a draft's shape) | `crates/core/src/decide/offers.rs` since OB-17, over the ticket and the chat as read; `src/tools.rs` reads and keeps | none since OB-17. Until then in `src/tools.rs`, mixed with I/O: `run`, `propose_press`, `propose_move`, `propose_text`, `propose_change`, `draft_ticket` | none | O5; done (OB-17) |
| The release cap of ten and Auto release | industry's `queue` crate (AGENTS rule 5) | `src/fixture/` plays it (CAP in `mod.rs`, Auto release's fill in `state/releases.rs`); the page's words at `obeya-board.model.js:12-14`, `obeya-tour.js:35` | none | O2 |

### Ports

| Port | Methods | Adapters | Fake | Obeya's terms | Untyped `Value` across it | Step |
| --- | --- | --- | --- | --- | --- | --- |
| `Industry` (`crates/port/src/industry.rs`, obeya-port since O7.5) | one method per ask, 24 since O4.9: `take`, `me`, `sign_out`, `access`; `tickets`, `releases`, `ticket`, `console`, `flow`, `may_report`, `skills`, `hints`; `plan`, `apply`, `move_unit`, `prepare`, `release`; `press`, `close`, `add_point`, `change`, `comment`, `file`, `report`. Each takes `On` and the requests of `crates/core/src/asks.rs`, and answers the types of `crates/core/src/answers/` or `Fail` (`Down`, `Refused(Refusal)`, `Unreadable`; in `crates/core/src/outcomes.rs` beside the answers since O7.2a); `hints` answers a stream of `Hint` or `Down` | `HttpIndustry` (`crates/adapters/src/industry/http.rs`, reading through `crates/adapters/src/industry/read.rs`); the `Ending` decorator (`src/web.rs`), which forwards each method and watches `On` | `FixtureIndustry` (`src/fixture/world.rs`, its `World` methods read by `industry::read`, O2.1); `FakeIndustry` (`tests/it/common.rs`, keyed by a test-only `Ask`, O2.2, O2.3; its stream answers a `Down` since OB-63); a stand-in server on the samples (`tests/it/industry_samples.rs`) for `HttpIndustry` | yes; does not retry (Departures (R6)) | none in the port's file (`industry-port-untyped` 0); the written floor below | done (O4, O2) |
| `Stream` (`crates/port/src/industry.rs`, since OB-77g), the stream of hints kept up | `keep(asker, factory) -> Feed`: while the shell holds the feed the adapter asks industry's stream and re-establishes it per the adapter's named policy, each ask made as the session its `Asker` (`session() -> Option<String>`) gives at that moment, and the two sides speak only `Link` (opened and refused, each with the session asked as; nobody to ask as; out of reach, back, no longer a reader, which alone ends it for good) and `Said` (read, gone, again), with no time and no attempt count across the seam (R2, R4). Opened, refused and nobody each wait for the shell's word, and a word left over acts on no later ask or open; the stream's retries, waits and time limits are the adapter's own (R6, OB-77g) | `industry::link::Keeper` (`crates/adapters/src/industry/link.rs`), composed over the watched `Industry` by whoever builds the app (`main.rs`, the test worlds), as the `Ending` decorator is | the same `Keeper` over `FakeIndustry` (the test worlds compose it, as `main.rs` does) and over `FixtureIndustry`; the stream's tests (`tests/it/web.rs`, and `tests/it/stream_asker.rs` for who it is asked as) drive the policy through the app, `tests/it/stream_words.rs` drives the `Keeper` at the port with an `Asker` of its own, `tests/it/stream_end.rs` plays the stream to the app to drive how its upstream ends, and `tests/it/stream_http.rs` plays industry's bytes to `HttpIndustry` | yes, the stream's own only: after an ask that finds industry out of reach or unheard it waits, doubling from one second to a longest wait of thirty, while an ask refused because its session is over is no such failure and changes no wait; an unanswered ask is out of reach after the hang, and an open counts as back after the steady time; the no-retry rule of reads and writes below is untouched | none | OB-77g |
| Industry's answers (`answers::read<T>(&Value)`) | `read`, `release_presses`, `closed`, `Offers::sound`, `Roll::sound` | serde types | contract tests on the samples | the types are industry's, not Obeya's | `read` takes `&Value`; 1 signature (`read`) and no field since OB-10e, which gave the flow's rest and the document their `Fields` | O4 |
| `Model` (`crates/port/src/model.rs`, obeya-port since O7.5) | `ask(&[Message], &[ToolSpec]) -> Result<Answer{text, calls: Vec<ToolCall>, tokens, cut}, Failure>`; `Failure` is `Busy`, `Unreadable { tokens }` (since F3: a 200 that cannot be read, counted against the day's tokens: its usage, or with none the request's max_tokens) or `Other`; a call's arguments are `Args`, a result `Shown`. Outside the adapter only `main.rs` names `obeya_adapters::gateway` (to build it), and the contract tests (`gateway-imports`) | `Gateway` (`crates/adapters/src/gateway.rs`) | `FixtureModel` (`src/fixture/model.rs`, reads the port's `Message` and the prompt's consts); `Script` (`tests/it/common.rs`, keeps each round's `Message`s and `ToolSpec`s, and since F3 plays a failure per ask, `ModelPlay`: `Busy`, `TimedOut`, `Unreadable`); a stand-in gateway on Obeya's own recorded requests (`tests/it/gateway_samples.rs`, `tests/gateway-samples/`), the same samples read back as the port's types (`tests/it/gateway_port.rs`), the gateway's answers recorded by industry (`tests/gateway-answers/`) read through `Gateway` (`each_recorded_answer_reads_through_the_gateway_as_the_port_says`), and `gateway::read` on hand-written answers for the edges no recording holds (bytes that do not read; a count of zero, text or below zero; a `content_filter` or unknown finish; the limits on calls, ids, names and arguments) | yes; does not retry (Departures (R6)) | gateway.rs 1 signature, `call` (the floor below); none across the port | done (O5) |
| Helper tools (`tools::run`, `src/tools.rs`) | `run(ctx, left, &Name, &Args) -> Outcome`, `schemas`, `schemas_for`, `last_schemas` (each `Vec<ToolSpec>`) | `src/tools.rs` | none | no | no signature since OB-10b: a result is `tools::Outcome`, the answers each tool gives as types that write the JSON the model read before (at the fork: args, results, schemas, `Offer.action`, three `Left` fields; 26 signatures, 4 fields; 17 signatures at O7.8). Three private fields hold industry's parts as they came, as `Fields` (a `Value` until #316): `Viewed.actions`, `Viewed.millwright` and `Viewed.waits`, on the R4 pass-through list below, which the PM's one yes covers (below); `ProgressRead.says` and `Blueprint.drafted` are read as types since #316 (`Option<String>`: what does not read is null, never a default) | signatures done (OB-10b); the three fields are on the pass-through list, which the yes covers |
| `Index` (`crates/port/src/memory.rs`, since OB-15), memory's narrow store port | `keep`, `find(&Find)`, `kept`, `forget`, `forget_all`, `home`; `Find` is `Prefixes` or `AnyWord`, words, never a query language | `SqliteStore` (`crates/store/src/index.rs` since OB-16b), in each person's own file, the FTS5 expression its own; the program hands memory's adapters the `Store`, of which `Index` is a supertrait | `FakeIndex` (`tests/it/common.rs`), each person's lines in a list with no store under it, and a failure every call plays once set; `FakeStore` answers it too, behind its `StorePlay::Person` play (`tests/it/memory.rs`) | yes; `memory::Fail::Down` for any failure of the store, which does not retry (Departures (R6)) | none | done (OB-15) |
| `Memory` (`crates/port/src/memory.rs`) | `add`, `search_words`, `search_meaning`, `remove`, `clear` | `LocalMemory`, `VipuneMemory` (`crates/adapters/src/memory.rs`) | `FakeMemory` (`tests/it/common.rs`, O6.12): the local index, or a failure play (`Never`, `Late`, `Unreadable`, since OB-63 `Refused`) on every call, or `MeaningDown` on the search by meaning alone; `LocalMemory` on a temporary store, and since OB-15 on `FakeIndex`, the narrow port's fake; fake vipune programs that keep, refuse or garble (`tests/it/memory.rs`) | yes; neither adapter retries (Departures (R6)) | none; since O6.12 the outcomes are `memory::Fail` (`Down`, `Refused`, `Unreadable`), at the fork `String` | done (O6.12; port and adapters in their crates, O7.5, O7.7) |
| `Store` (`crates/port/src/store.rs`, since OB-77a; answered whole by `obeya-store` since OB-77f), the adapter keeping `Person` | the one store trait since OB-77f, in Obeya's terms: the five parts `Chats`, `Lines`, `Records`, `Ledger` and `Shared` as supertraits, and `own` beside them, the gate the shell and a turn ask before a call that must not be answered from a store it cannot read (hard rule 4); what the shell, a turn and memory ask of the store, each call naming the person's `Owner` (since OB-15 memory asks through `Index`, the `Store`'s supertrait, alone); the old `person`, answering `Arc<Person>`, is the adapter's own, named by `SqliteStore` alone, and its opening answers through the port as `own`; the answer types belong to the port (OB-77a) | SQLite, `SqliteStore` | `FakeStore` (`tests/it/common.rs`), a full fake of the port since OB-77f (R7, the tehas-8d ruling of 2026-11-28): each person's chats, lines, files, own commands, anchors, recents, uses, tour mark and memory rows, and the shared file's people, watch and command rows, all in the fake's own maps, answering the adapter's observable semantics (the newest-first list, the version a line moves, a missing chats row as `Unwritable`); no `SqliteStore` under it; it plays `StorePlay::Shared(StoreFail)` on the shared file's reads and the sharing of a command, `StorePlay::Person(StoreFail)` on the opening `own` counts and the person's own calls answer, `StorePlay::AfterRemoval(StoreFail)` on what a removal does after its commit, and `StorePlay::Records` (since OB-69 `StorePlay::Removal`), with one test per play through the app; the corruption and contract tests over the real file (`break_lines`, `refuse_uses`, `garble_chat`, `garble_lines`, a dropped table) ask the adapter directly, the world they run on being `World::over_real_store`, the garbled rows also played through the app in `tests/it/store.rs` | yes; does not retry (Departures (R6)); `with` is private since O6.13 (`write` since OB-11, beside `read`), the shared reads answer `StoreFail` (`Busy`, `Corrupt`, `Unreadable`), and a chat read that fails answers a failure, never a chat that is not here or has no lines (O6.13b); since O6.13d `Person`'s reads answer `StoreFail` too, and their callers in web/chat/, turn.rs and tools.rs say the failure, never an empty answer; since DRY-R6b their callers in web/api.rs, its parts under web/api/, and web.rs too; since OB-11 its writes, the opening of a person's store and the reads `pins`, `recall` and `remembered` answer `StoreFail` too (`Unwritable` beside the three, for a write), so its public surface answers no `String` (the better-chat offer alone skips itself on a failure, an offer, not an answer) | lines, drafts, records, files; 4 signatures and 2 fields at O7.8, `Record` and `Rest` (the floors above); since OB-10d + OB-13c none: `Record` is a type, its kind `RecordKind` and its data `RecordData`, `Rest` passes through (the R4 pass-through list), and `Sent`'s `refused` keeps the refusal's JSON as text since OB-77g, the way `Args` keeps a call's arguments, its states named (not carried, carried null, the text); the per-item floor item #271's refusal was goes with it | O3; done in O7 (obeya-store, O7.6) |
| The live hub (`live::Hub`, `src/live.rs`) | `to_person`, `to_factory`, `listen_person`, `listen_factory`, `watching`, `listening` | tokio broadcast; `ChannelBody` | none; tests read the stream through `App::handle` | yes | none since O8.7: `Event` carries `News`; at the fork every event, live.rs 4 signatures, 1 field | done (O8.7) |
| The page API, inbound (`App::handle`, `src/web.rs`; `api::route`, `src/web/api.rs`) | `handle(Request) -> Response` | hyper | tests call `App::handle` | yes | none since OB-10a: each route reads its body into its own type (beside its handler under `src/web/api/` since #436, or in `src/web/requests.rs` for the routes `api.rs` answers itself) and refuses one that does not read with a 400; at O7.8 the bodies were read by key, web/api.rs 19 signatures, web/chat.rs 5, web.rs 0 | O3, O4 |
| The turn's context (`crate::web::App` in turn.rs and tools.rs) | `append`, `ticket`, `stores`, `industry`, `model`, and more | `src/web.rs` | none | no; the turn depends on the shell (R8) | `append(.., Value)`, `append_all`; turn.rs no signature since OB-10b (3 at O7.8: `system`, `fit`, `cut`); two `Brief` fields pass the answer's whole documents through (`actions`, `millwright`), on the R4 pass-through list below, and `says` and `text` are read as types since #316 (null when they do not read, never a default) | kept in the program by the O7 cut (decided 2026-11-22: the turn and the tools take `App`), not a crate seam |
| Sessions (`src/session.rs:45`) | `start`, `get`, `alive`, `end`, standing | in memory | not needed | yes | none | none |
| The clock (`App.clock`, with `App::with_clock` and `App::now`, `src/web.rs`; the store's, `SqliteStore::open(root, clock)`; the fixture world's, `World::with_clock`) and randomness (the `Random` port, `crates/port/src/random.rs`, since OB-61; `App.random`, handed to `Sessions::start` and to `random::bytes` and `random::id`, `src/random.rs`, since OB-62a) | `now()`; `Random::fill`, answering `random::Failed` | `SystemTime` in `src/clock.rs`; `ring`'s system source in `src/random.rs` (`random::System`), the app's by default | the clock is set in tests; a test hands `App::with_random` a source that pins an id or fails (`tests/it/random.rs`) | yes; a source that fails starts no session and makes no id | none | done (the clock O7.2g, randomness OB-61: no bypass left) |
| The config (`config::load` and `config::problems`, `src/config.rs`) | `load`, `problems` | serde from the file | industry's sample `config.json` | yes | none | none |
| Secrets (`src/secrets.rs` since O7.2f; the `Secret` type in `crates/port/src/lib.rs` since O7.5) | `group_secret`, `obeya_key`, the environment | `std::fs`, `std::env` | tests write files with modes | yes | none | done (O7.2f, O7.5) |
| The host bridge out (`bridge::fragment`, `crates/core/src/bridge.rs`) | `fragment`, `notes_fresh`, `note_of` | `App::bridge`, `src/web.rs` | pure; `fragment.json` sample | yes | none: returns `bridge::Fragment`, written by Serialize in the sample's order and checked byte for byte against `fragment.json` with the sample's menu item set aside (Obeya's menu is empty since 2.0.0-rc.2) | done (O6.11) |
| The fixture's control (`web::Fixture`, in `src/web.rs`, since O7.2h) | `login`, `experimental`, `choice_time`, `news_start`, `reset_from(body, now)`, `seed(stores, memory, first, now)`; `App` holds an `Arc<dyn Fixture>` | `World` (`src/fixture/world.rs`); main.rs and the tests build it and call `fixture::seed` (`src/fixture/model.rs`) | it is the fake | no; the shell names only the trait (`program-fixture`, `fixture-web`, R7, R8) | none since OB-10c: `World::filed() -> Vec<ReportAsk>` | O2, O7 (done O7.2h) |
| The page files (`src/assets.rs`), until the 2.0 alpha page rip-out | `find`, `href`, `shell`, `live` | `build.rs`; the filesystem in live mode | none | yes | none | ended with the page rip-out, which took the module, `build.rs` and the page files: the row names nothing left in the tree |
| The page's client (the asks, `ask.<name>` in `assets/obeya-routes.js` since O8.3, handed on as `P.ask` since O8.4; the client under them, `call`, private to the module since O8.5b) | each ask answers `{ok: true, body}` or `{ok: false, why, said, body}`; `why` is `unanswered` for a request that could not be made, and `down` with DOWN for a 2xx that is not JSON (a press's too since OB-67) | the kit's `press` | `assets/test/routes.test.mjs` and `data.test.mjs` fake `fetch` | no | `body: unknown` from `call` since O8.13e; every caller branches on `ok` and `why` since O8.5b | O8 (O8.13) |
| The page's feeds (`person`, `tickets`, `releases`, `view(n)`) | kit feeds with the accept maps of `obeya-answers.js`, which read the answer's body as obeya-routes.js's `bodies` parses it (O8.12) | the kit's `feed` | `data.test.mjs`, `answers.test.mjs` | yes | tickets and releases typed once where they are made (`TicketsFeed`, `ReleasesFeed` in `assets/obeya-types.d.ts`, O8.13e); person and view still `data: any`; releases and view are industry's JSON | O4, O8 |
| The page's live stream (`live`, `obeya-data.render.js:118`) | `live(on, out)`, `out` given the why of the status that ended it (O8.5b) | the kit's `stream` | `data.test.mjs`, `events.test.mjs` | yes | `e.data: any`; the readers compare its kinds through `LIVE` (`live-kinds-pages`), and the bridge sets the clock from the opening event (O8.6); proposed for O8: `live(out)` the one bridge from the stream to page events; over SSE since O8.8 | O8 (O8.6, O8.8, O8.9) |
| The sign-in hand-off (`signIn`, `assets/obeya-signin.js`), until the 2.0 alpha page rip-out | `signIn(w, landing, trade)` | `window.open`, `postMessage` | the oracle's `signin-built.js` | yes | `card(P: any)` | ended with the page rip-out, which took the file: Obeya's side is `POST /api/session` (`session` in `src/web/api.rs`) alone |
| The page context `P` (`assets/obeya-page.js:389-391`) and island events (`emit`) | every helper of the page, typed `Page` (`assets/obeya-types.d.ts`) since O8.13; `emit(verb, detail)` | the controller; the kit's `island` | `events.test.mjs` for the events; tsc | yes | typed since O8.13 (`pages-untyped` 0); the island key in `assets/obeya-events.js` (`islandEvent`, `page-events`) since O8.6 | done (O8.6, O8.13) |
| The kit (`assets/kit`) | `feed`, `press`, `stream`, `shared`, `island`, `view` | tehas | `resetPage` | tehas's terms; the factory's events by its `names` and `raise` (`kit/events.js`) | `data: any` | done (O8.15) |
| Browser storage, other windows, the clipboard, the preview | `localStorage`, `BroadcastChannel`, `copy`, `openPreview` | the browser | none | storage is used directly, the channel through `windows` in `assets/obeya-events.js` (O8.6); the keys named once in `assets/obeya-page.state.js` (`KEPT`, O8.14) | none | done (O8.6, O8.14) |

The industry port's written floor, with its reason (the end of O4;
paths since O7.4):

| `Value` in a signature | Where | Why | Stays while |
| --- | --- | --- | --- |
| `answers::read` | `crates/core/src/answers/wire.rs` (`read`, in `answers.rs` before OB-16a) | the adapter's own parsing, beside the types it fills ("Departures (R4, in obeya-core)") | always: it is the parse |
| `asks::AsCame::of` | `crates/core/src/asks.rs` | a request passed on as it came: every caller holds the `Value` already, so `of` takes it (the beta boss's F8 of 2026-11-26), beside its private field, the per-item floor item below | always, while requests pass on (the owner's calls 2 to 5) |

`as_json` is gone since #316, the adapter embedding an `AsCame` whole,
being the JSON it holds (the beta boss's conditional yes of 2026-11-26,
ruling Q15, taken as a small change), and with F8 its silent
`unwrap_or(Value::Null)` went too: `of` takes the `Value` every caller
already holds, and what cannot be written is no longer quietly made into
a null that would be sent.

The model port's written floor, with its reason:

| `Value` in a signature | Where | Why | Goes |
| --- | --- | --- | --- |
| `call(i, &Value) -> ToolCall` | `crates/adapters/src/gateway.rs` | the adapter's own lenient reading of an untrusted answer: an id, a name and arguments each kept within their limits or left empty | stays |

After #316 (2026-11-26, its delta rework after the beta boss's review
of the same day) the floors are `untyped-signatures` 3:
`answers::read` (the parse, table above), `asks::AsCame::of` (F8, table
above) and `crates/adapters/src/gateway.rs`'s `call` (the model port's
floor, table above); and `untyped-fields` 2: `AsCame`'s private field
and `Sent`'s `refused`, with `Sent` in the port since OB-77a
(`crates/port/src/store.rs`); 1 since OB-77g, `Sent`'s `refused`
keeping its JSON as text, the way `Args` does. #271's fix of
2026-11-26, the beta boss's instruction that a refused press keeps its
error verbatim, is kept as the port's `Refused` since OB-77g, read
through `kept_present<T>`, a generic helper with one caller:
the refusal's JSON sits in the body of the store's own read, so its
name counts nowhere.
The counted remains are items of the per-item floor list below, whose
yes sits with the beta boss, item by item, since ruling Q15 of
2026-11-26. Nothing else is counted: the fixture, the page
API's bodies, the helper tools and the turn, the store's lines and
records, the debug events, the answer's readers and the passed-on
requests were all typed by OB-10a to OB-10e, #271's fix and #316, the
bytes on the wire and in the store as before.

R4's pass types what can be typed. A per-item floor stays only for JSON
passed through whole, and its list (item, cause, why) goes to the PM for
one yes before it lands (the PM's rule for R4; since ruling Q15 of
2026-11-26 the beta's per-item yes sits with the beta boss). The two
counts now stand at nothing but the items of that list, each check's max
lowered to what is left; the written floors above are their floors for
keeps, the rest go as their causes go.

The helper tools' results are typed since OB-10b: `tools::run` answers
`tools::Outcome`, whose types write the JSON the model read before, byte
for byte (tested in `tools.rs`). A ticket's view that reads as
`answers::View` gives its title, what its state says (in Obeya's words),
its kind, its text and its last comments' authors and words as types
(`Viewed`, `Comment`). No check counts a `Value` in a private field,
and none counts `Fields`, so the fields that pass data through whole are
written here, item by item: `Rest` and `Given`'s two hold a `Value`, the
others `Fields`. They are R4's pass-through list for the PM's one yes
(the PM's rule above). The yes is given, and it covers every item on the
list, `Event.f` included. tehas-8d's R4 pass-through yes of
2026-11-28T18:07Z gave it for every item but `Event.f`, which it made
conditional on the debug output no longer matching industry's flow kinds
or reading their fields by name. After #366 landed as 1c2502ae,
tehas-8d's ruling of 2026-11-29T08:24Z says:
"CONFIRMED: my R4 pass-through yes (2026-11-28T18:07Z) now covers
Event.f, so it covers every item on that list." The yes is for the list;
whether R4 is met is the re-grade's to say:

| Item | Cause | Why it passes through |
| --- | --- | --- |
| `PageView.doc` (`crates/obeya/src/web/chat/presses.rs`, since OB-10a) | the page's view of a ticket is industry's document after `plain_view`, with Obeya's `stage`, `frozen` and `tryIt` added in place; the pages read its fields (the "Industry's releases and view as the page reads them" row) | the page reads the view as industry sends it, in Obeya's words, byte for byte as before |
| `Viewed.actions` (`crates/obeya/src/tools.rs`) | the view's presses after `plain_view`, which puts each `why` in Obeya's words in the JSON only; `answers::Action` is read, not written | the model reads the presses as industry offers them, with every field industry sends |
| `Viewed.millwright` (`tools.rs`) | `answers::Millwright` keeps only the open ask and the acts, and is read, not written | the model reads the millwright's whole record as industry sends it |
| `Viewed.waits` (`tools.rs`) | `answers::View` has no `waits`: what a ticket waits on is industry's, put in Obeya's words in the JSON by `plain_view` | as it came, with no Obeya reading of it |
| `Rest` (`crates/port/src/store.rs` since #337, `crates/store/src/lib.rs` before it; a private field since OB-10d + OB-13c) | a line's stored keys this Obeya does not know, or data that does not read as `LineData`, kept as stored ("Ended: two reads of Obeya's own JSON that did not fail") | written back as stored and shown to the page as before, so nothing a later Obeya wrote is lost |
| `Given.row`, `Given.state` (`crates/port/src/store.rs` since #337, `crates/store/src/lib.rs` before it; since OB-10d + OB-13c) | a `given` debug record keeps the ticket's row as the pages list it and the brief's state as the turn was given it (D17) | the debug output shows what the helper was given, as it was given |
| `Brief.actions`, `Brief.millwright` (`crates/obeya/src/turn.rs`) | whole documents Obeya does not read, given to the model as industry sent them; `Brief.says` and `Brief.text` were on this line until #316 read them as types (null when they do not read, never a default); the brief marks a view that does not read at all `unreadable`, so the model never reads a null `pending` as "nothing waits" | the same parts as the tool's view, as they came |
| `Verbatim.doc` (`crates/core/src/answers/fields.rs` since OB-16a, #326; a private field since OB-10e) | an industry answer's whole document, held as `Fields` under `#[serde(transparent)]`: read as its own types, or carried whole by `fields()` and `into_fields()` to the writers on this list (the page's `with_stage`, the pass-through fields); it holds `Fields`, not `Value`, so no count reads it | the answer goes to the reader that needs it whole exactly as industry sent it; everything else is read by type, and what does not read is unreadable |
| `FlowEvent.rest` (`crates/core/src/answers/flow.rs` since OB-16a, #326; a private field behind `rest()`, since OB-10e) | a flow event's keys beyond its time, who and kind (`at`, `who`, `kind`) are the factory's, not Obeya's; it holds `Fields`, not `Value`, so no count reads it | the flow shows the event whole, as it came |
| `Event.f` (`crates/obeya/src/debug.rs`, a private field, since OB-10e) | a debug event's fields: `Event` keeps named accessors for what the output selects on (`at`, `kind`, `source`) and masks through `mask`; since OB-77g an industry event also carries its kind as `answers::FlowKind`, and the fields of a kind Obeya knows are read by `FlowKind::parts` in obeya-core, the one place the program reads them by name: the line formats the typed `FlowParts` it gives, made from the masked `f` as the line is written and never kept; Obeya's own fields are read through `Fields`' readers on `f` in the one file that writes the output (`line()`): `who`, `unread` and `chat` for every event, a flow event's too, `chat` said only when the kind is not a flow kind Obeya knows (Obeya's own records, and a kind it does not know); the records' other fields for Obeya's own records, and for a flow kind Obeya does not know when it is spelled as a record of Obeya's own; it holds `Fields`, not `Value` | the debug output writes the line of a kind Obeya knows from its parts. For a kind Obeya does not know, the text line says the event's fields as JSON, in the order `a_kind_obeya_does_not_know_says_its_fields_as_json` pins (`tests/it/debug_lines.rs`), which is not the order they came in. The JSON Lines keep the order `the_json_keeps_its_order_and_the_source_is_industrys` pins: the time, who and kind first, then the fields in the order they came, and the source last, or in the place of a `source` the event carried |

Each is read and written through `Verbatim::fields` and `Fields`, whole, as
they came (OB-10e). `Args` reads the model's
arguments once into the kinds a tool takes (a number, a text, a list of
texts or of objects) and keeps the object's JSON text for the gateway
to write again, so `untyped-fields` no longer counts it
(`crates/port/src/model.rs:77` until OB-10b). `industry-port-untyped` reads only
`crates/port/src/industry.rs` and `crates/core/src/outcomes.rs`, and
counts `Value` there alone. `AsCame` is not in its files:
`untyped-signatures` and `untyped-fields` count it, in `asks.rs`;
`Verbatim` holds `Fields` since OB-10e, counted by neither. Widening its
files to `asks.rs` would raise its count, so it stays as it is.

The page's models' written floor (`page-models-pure`, O8.1): 0. The
models and their pure helpers read no DOM, network, clock, storage,
timer or randomness, and import no outer module (`page-models-inward`,
0). The person's own zone, day and hour come in as an input, `Local` in
`assets/obeya-types.d.ts`, which `useModel` (`assets/obeya-parts.render.js`)
reads from the browser and hands every model with the clock (OB-72).
Since OB-105 `Local` also carries `stamp`, which parses a stamp industry
wrote (RFC 3339, always with Z) and gives null for one missing, without
a zone, in another form or naming a date or time that does not exist, so the board's model reads a release roll's time as a
number and never parses one.

The pages' types' written floor, with its reason (`pages-untyped`,
O8.13e): 0. The check counts only Obeya's own modules. `assets/kit` is the
tehas kit as vendored (`vendor/tehas`), which git tracks as one symlink;
the check lists files with git, cannot open the link as a file and skips
it, so the kit's own `data: any` at the feed edge is outside the count (in
tehas). All 105 left after O8.13e are Obeya's own: the person's and
a ticket's view's feeds (`View`), the live stream's events (the `Events`
detail map), the models' outputs drawn by their renders, and the page
context's own helpers. O8.13f to O8.13i typed them all: the count is 0,
the floor. The kit's own `any` (a stream event's and a feed's data, a
CustomEvent's detail) reach Obeya's modules only where a named type takes
them.

`State`'s and `Ticket`'s fields in `assets/obeya-types.d.ts` are typed
too (`Ticket`'s `hold` is `unknown`), and the check reads that file, so 0
covers them.

### The core's modules

The core after O6 (O6.3 to O6.11): `decide.rs` holds its `//!` and one
`pub mod` line per module and nothing else (`decide-root` 0). Each module
says in its first `//!` line what it knows, stays pure (`core-effects`),
reads and builds no `Value` (`core-untyped` 0), and reaches only the
core's own modules (`core-inward` 0). Since O7.4 the core is
`obeya-core`: Cargo keeps it from every other crate of Obeya, and
`core-inward` holds its paths inside the crate (see "Crates"). Paths are under `crates/core/src/`
since O7.4. The public items are counted as the `public-items`
report counts them (its pattern, `pub`, `pub(crate)` and `pub(super)`
items, methods included, fields not), recounted at 532f53f1. Since the
visibility pass, part 2 (VIS2), an item no other module, the binary,
`tests/it` or tehas-e2e names is private. `decide.rs`, `decide/`,
`plain.rs` and `bridge.rs` have 193: the 184 VIS2 left, and O6.14a's 9
(`state::Kind` with `of`, `word` and `stage`; `releases::Slot` with
`ALL`, `WORDS`, `word` and `of`). Of the 193, 14 that only the crate
names are `pub(crate)` and `releases::where_said` is `pub(super)`, and
the other 178 are the 20 module lines and items that the binary,
`tests/it` (the decisions' own tests, AGENTS rule 5) or tehas-e2e names.
`related.rs` adds 2, so the `core-surface` report reads 195. At O7.8 it
reads 196: DRY-R1 added `limits::HOLD_REASON_CHARS`, so `decide/limits.rs`
has 10. OB-85 adds 4, each a limit or a check given its one owner:
`text::TITLE_CHARS`, `text::is_title`, `text::title_refused` and
`commands::TEXT_CHARS` (`CHANGE_CHARS` renamed `TEXT_CHARS`, no item
added), so the report reads 4 more than before it. OB-60a adds 3, each
a limit given its one owner: `limits::FILE_NAME_CHARS`,
`limits::SEARCH_CHARS` and `text::point_chars!`, the exported literal
that `POINT_CHARS` and the point tool's text are built from. F3 (branch
ob-77g-upload-time) adds 4, the time a body and an upload may take, each
given its one owner: `limits::BODY_MS`, `limits::UPLOAD_RATE`,
`limits::UploadCut` and `limits::upload_end`.

| Module | What it knows | Decisions | Public items at 532f53f1 |
| --- | --- | --- | --- |
| `decide/state.rs` | Industry's state words and what Obeya makes of them: the stage, the frozen work, what a ticket waits on. The one owner of the state words, as `Kind`, since O6.14a, and of the board's stages, as `BoardStage`, since OB-13d; the fixture matches them too | D22, D28, D32 | 30: `Stage` (`ALL`, `WORDS`, `word`, `name`, `parse`), `Kind` (`of`, `word`, `stage`), `BoardStage` (`of`, `word`), `stage`, `other_stage`, `PHASE_PREFIX`, `kind_of`, `phase_name`, `own_frozen`, `frozen_now`, `stage_name`, `state_words`, `said`, `is_ready`, `blueprint_open`, `frozen_while`, `is_held`, `Wait` (`text`), `waits_on` |
| `decide/tickets.rs` | Obeya's ticket row from industry's list, frozen work marked on it, and where a ready ticket can be tried | A13, A22 | 5: `Ticket`, `tickets_from`, `PREVIEW_UP`, `TryIt`, `try_it` |
| `decide/releases.rs` | Where a ticket sits among industry's releases, and the slot words | D8 | 10: `Slot` (`ALL`, `WORDS`, `word`, `of`), `Places` (`from_releases`, `of`), `epic_refused`, `where_said` |
| `decide/news.rs` | What a chat is told about its tickets, each thing once | A16, A22 | 8: `changes`, `ready_said`, `previews_up`, `Told`, `told_since_ready`, `tell_try`, `Acted`, `millwright_news` |
| `decide/refs.rs` | Chat ids and ticket numbers, and where text names them | | 6: `chat_id`, `is_chat_id`, `ticket_number`, `chat_refs`, `ticket_refs`, `exact_only` |
| `decide/naming.rs` | A chat's helper's name and its title | | 3: `FLORA`, `helper_name`, `title_from` |
| `decide/search.rs` | Finding by words and by meaning (with `related.rs`) | | 5: `Subject`, `better_chat`, `Found`, `search_tickets`, `snippet` |
| `decide/commands.rs` | A person's commands: the built-in ones, names and definitions | | 5: `BUILTIN`, `TEXT_CHARS`, `is_command_name`, `command_of`, `definition` |
| `decide/needs.rs` | What needs the person, the rows under "Needs you" | | 3: `Need`, `ChatFacts`, `needs` |
| `decide/choices.rs` | Where a helper's choice stands, and a press on it | | 5: `LineFacts`, `ChoiceNow`, `choice_now`, `ChoicePress`, `choice_press` |
| `decide/limits.rs` | What a person may send, and how much is listed; since F3 (#373), also how long a body may take, and when an upload's read ends; since OB-7B, also the pin refusal's sentence and the ticket list's freshness ages | | 9 at 532f53f1: `WINDOW_MS`, `DAY_MS`, `PINS_MAX`, `FILE_BYTES`, `CHATS_LISTED`, `Refusal` (`text`), `may_send`, `may_call`; 16 since F3, the 7 added after 532f53f1 named above the table: `HOLD_REASON_CHARS` (DRY-R1), `FILE_NAME_CHARS` and `SEARCH_CHARS` (OB-60a), `BODY_MS`, `UPLOAD_RATE`, `UploadCut` and `upload_end` (F3); 19 since OB-7B, the 3 added then named for what they are: `pins_full`, `TICKETS_FRESH_MS` and `TICKETS_FRESH_FOR_STATE_MS` |
| `decide/logbook.rs` | A chat as one comment on the ticket, within industry's limit | | 3: `COMMENT_BYTES`, `comment_fits`, `logbook` |
| `decide/presses.rs` | Presses on a ticket: their words and labels, a press that waits, the helper's names for them | D5, D16, D26 | 13: `speaks_of_press`, `press_words`, `press_label`, `REPLY`, `SENT_ALREADY`, `Waiting`, `same_press`, `waits_already`, `pending_said`, `stale_said`, `PENDING_STALE_MS`, `own_names`, `frozen_refuses` |
| `decide/closing.rs` | Closing a ticket: what the page sent, held to industry's shape | D15 | 6: `CLOSE_NOTE_CHARS`, `Field`, `Asked`, `close_request`, `close_words`, `close_said` |
| `decide/blueprint.rs` | The blueprint's question and session | D16 | 8: `UPDATE_ISSUE`, `END_SESSION`, `OWN_TURN`, `reply_of`, `own_words`, `own_turn`, `Pressed`, `others_pressed` |
| `decide/text.rs` | A ticket's text: a point agreed in a chat, a change of the whole, and when it stays as it is | A13 | 19: `session_text`, `ADD_TO_TICKET`, `POINT_CHARS`, `ENDS_GO_AHEAD`, `says_go_ahead`, `says_go_ahead_for`, `point_of`, `text_frozen`, `CHANGE_TICKET`, `CHANGE_ENDS_GO_AHEAD`, `TITLE_CHARS`, `TEXT_CHARS` (`CHANGE_CHARS` until OB-85), `is_title`, `title_refused`, `Edit`, `edit_of`, `text_base`, `text_stale`, `not_yours` |
| `decide/filing.rs` | A draft's shape and what filing it says | D11 | 10: `SUBS_MAX`, `Shape`, `draft_shape`, `listed`, `Filing` (`joined`, `first`, `note`, `said`, `place`) |
| `decide/frozen.rs` | Frozen work: where it stands and how long it takes yet | A13, D6 | 9: `ESTIMATE_FLOOR_HOURS`, `ESTIMATE_PAST_MAX`, `FROZEN_CANNOT`, `Estimate`, `estimate`, `estimate_said`, `Progress`, `progress_said`, `kept_said` |
| `decide/skills.rs` | Plugin skills in a turn | D14 | 10: `SKILL_BYTES`, `FROM_THE_PLUGIN`, `FROM_A_PLUGIN`, `Shaping` (`shaped`, `keep`), `skills_hold`, `shaping`, `SHAPED_STAYS`, `shaped_refused` |
| `decide/console.rs` | A piece of a ticket's session console, checked and cleaned | | 3: `SESSION_PIECE_MAX`, `Shown`, `session_piece` |
| `decide/offers.rs` | The helper's offer rules (spec section 8): what one answer may offer, from the ticket and the chat as read: one point, one change and three proposals to an answer; a press as the ticket allows it now; a move, a point, a change and a draft's shape | | 25 at this tip (24 at OB-17, #299): `CHOICE_CHARS`, `ANSWER_THE_PLANNER`, `PLACES_UNREAD`, `No`, `room`, `one_point`, `one_change`, `choices`, `here`, `press_on`, `hold_reason`, `answer_choice`, `reply_words`, `reply_own`, `Pressable`, `press_checked`, `press_label`, `move_of`, `move_label`, `point_on`, `change_on`, `change_of`, `draft_of`, `shape_said`, `takes_parts` |
| `decide/standing.rs` | A person's standing on a factory, from industry's answer on their access: what it lets them do, or why they are not let in | | 4, since OB-17 (#299): `Shut`, `Heard`, `heard`, `gate` |
| `decide/reach.rs` | When industry's live stream counts as out of reach though it opens: a run of short connections that has gone on for the hang (OB-98) | | 3, since OB-98 (#302): `Drops` (`after`, `due`) |
| `plain.rs` | Industry's sentences in Obeya's words, the meaning kept. The walkers of a view and an answer are `Verbatim::plain_view` and `plain_answer` in `answers/fields.rs` (in `answers.rs` from O6.11 until OB-16a) | D32 | 3: `sentence`, `unlabelled`, `says` |
| `bridge.rs` | The bridge fragment: what industry merges into the public host bridge, from the tickets as last read | | 7: `NOTES_FRESH_MS`, `notes_fresh`, `rfc3339`, `Fragment`, `MenuItem`, `Note`, `fragment` |
| `related.rs` | Search by meaning, the small way: a word's stem and the words that mean the same | | 2: `stem`, `expand` |

#### Departures (R5)

Three surfaces outside the decisions were grouped by kind, not by
knowledge, and large: `store.rs` (95 public items at 532f53f1), `answers.rs` (101,
`Verbatim`'s lenient readers among them) and `lib.rs` (31, helpers of
several kinds). O6 left them as they were, and O7's cut into crates took
them up. At O7.8: `answers.rs` is in `obeya-core` (101), beside the
decisions that read it ("Crates", "Why the answer types are in the
core"); `store.rs` is the whole of `obeya-store` (96), the stores and
nothing else; and `lib.rs` is 15, as most of its helpers went to
`secrets` (O7.2f), `clock` (O7.2g), `digest` in the core (O7.4), and
`Secret` and `Fut` in the port (O7.5). Not all went: see "Departures from the
final grade", R5, below. At 03641eb `answers.rs` has 102 public
items and 1196 lines (F2 added one; `public-items` 708 in all), and the
store 96 items and 2091 lines in one file. Both stay large. What each holds is
one kind of knowledge, and the visibility passes keep public only what
another crate, `tests/it` or tehas-e2e names.

- Cause: O7 moved them whole (R10), and splitting them is R5's work,
  not the crates'.
- End: done. Closed 2026-11-28. The store split by what it keeps in
  OB-16b (145dfb0e, #305): the shared file, a person's chats and lines,
  memory's index and the debug records, behind the narrow port of
  "Ended: the store port lived with its adapter". `answers.rs` split
  into sixteen modules under `crates/core/src/answers/` by industry's
  answer in OB-16a (44cba6c6, #326), each with its
  readers. The moves of O6 changed their callers in the same pull request
instead of a literal "expand then contract". `answers/mod.rs` has re-exported
each module by glob since OB-16a, so every item kept the one public
`answers::` path the whole codebase already named; OB-77g (#363) made
the modules themselves private. Each answer item is still reachable by
that one path, and the files are how the module is kept readable, not
paths of their own. Serde does not read paths, so the wire shape is
untouched. A pass-through would be a second path that only forwards;
none stands. Until 2026-11-28 this said: "End: beta.3, with OB-16b.";
both splits landed in beta.4.

The store's half ended with OB-16b, a move (R10): `crates/store/src/lib.rs`
(2375 lines, 103 public items) is split by what it keeps. The crate root
keeps the stores' types as the rest of Obeya names them, the person's
file and its schema, and how a file is opened and brought to it (844
lines, 47 public items). Each part's reads and writes are a module of
their own: `shared.rs` (the shared file, `SqliteStore` answering
`Store`, and the removals that end in its watch rows; 308 lines),
`chats.rs` (a person's chats, 381), `lines.rs` (a person's lines and
their files, 513), `index.rs` (memory's index, answering `Index`; 140),
`records.rs` (the debug records, 104) and `person.rs` (the anchors, the
tour, recent tickets, own commands and uses; 168). No type moved its
path and nothing is re-exported, so no caller changed and no
pass-through stands: the modules are private, and each holds `impl`
blocks of the root's types. `public-items` is 822 before and after, 103
in obeya-store. `store-inward` names the six modules, as its `what` says
a split does, and stays 0. The stores' schema and stored JSON are
unchanged. `answers.rs` is OB-16a's.

Nine files at the edges have no written departure. Each is one edge
module grown feature by feature, or two that read each other, and each
row gives what it holds, its size measured at this pull request, the
cause, the split by what each part would know, and the end:

| Where | What it holds | Size | Cause | Split | End |
| --- | --- | --- | --- | --- | --- |
| `crates/obeya/src/web.rs` | The HTTP side: the `Cut` stream body, the connection caps and their refusal reads, the session cookie, the person's standing, `App` with its 63 methods (serve and routing, the body limits, the bridge fragment, the ticket cache, the turn locks, the reach news), and the response builders; when written it also held the `Ending` decorator over industry's port and the asset serving with gzip | 2174 lines, 129 fns when written; 1921 lines after #390, with `web/ending.rs` 213 | One home for the HTTP edge: every feature that answers a request added a method to `App` or a const beside it, from the cookie and the caps to the body limits and the stream's ask, and the decorator and the asset serving were written here and never moved | `Ending` to `web/ending.rs`, the asset serving to `assets.rs`, the response builders beside the replies they build; `App` and the routing stay in `web.rs` | ended in the 2.0 alpha line (#390): the decorator answers from `web/ending.rs`, and every route answers from `web.rs` as before; the asset half went with the page rip-out, which took the asset serving out of `web.rs` |
| `crates/obeya/src/web/chat.rs` | What follows a person's words or press in a chat: Obeya's own answers (the commands, the ask about a chat's kind, the better-chat offer), the presses a person makes from a chat (the press, the answer, the close, the text add and change, the choices), the status lines when a ticket moves (the status, the catch-up, the preview, the refill keeps), and industry's hint stream (the upstream ask, its ends) | 2107 lines | One module for the chat's whole edge: each chat feature wrote its functions beside the ones before, and OB-77's store-port steps rewrote a little of every part, so the file grew with the shell instead of by subject | commands, presses, news and upstream, each part its own module naming what it knows | ended in the 2.0 alpha line (#391): the four parts are private modules under `web/chat/`, `commands.rs` (509 lines), `presses.rs` (982), `news.rs` (460) and `upstream.rs` (242), with what two parts share in the root, `mod.rs` (52), which re-exports what the rest of `web` calls, so every `web::chat::` name answers as before |
| `crates/obeya/src/web/api.rs` | The page API whole: the route table and its body limits, the session, signout and clearing handlers, and a handler for each ask of the page: chats with their lines, drafts, keeps and pins, files and uploads, ticket views, comments, the debug output and report, releases replies, the own and shared commands, search, and the live stream | 2116 lines when written; today `api.rs` 900, `chats.rs` 674, `tickets.rs` 417, `files.rs` 330, `commands.rs` 186 and `releases.rs` 56 | The page API grew one route per feature, each handler written beside `route` with its reply helpers; OB-77's port steps and the blind review's findings each added handlers and limits here | by subject: chats, tickets, releases, files and commands, each a module; `route`, its body limits and the request helpers stay at the root | ended in the 2.0 alpha line (#392): `web/api/` holds the subjects as private modules (`chats.rs`, `files.rs`, `tickets.rs`, `releases.rs`, `commands.rs`) that only the route table calls; `api.rs` keeps the route table, its body limits, the session, signout and clearing, the state, search, the live stream and the helpers every part reads; every route answers the same status, bytes and refusals, and no caller or test changed |
| `crates/obeya/src/web/requests.rs` | The page API's shared request reading: the `Body` reader that takes a JSON object or nothing, the field as sent (`Sent`), the chat's version (`Versioned`), a ticket's press and close (`TicketAct`, `PressAsk`, `CloseAsk`), which `web/chat` answers too, the bodies of the routes `web/api.rs` answers itself (`SessionAsk`, `ClearAsk`, `ApplyBody`, `ReleaseBody`, `MoveBody`, `AnchorsBody`), and three tests of the reading; when written it held one type per route as well (the test that read every body the pages sent went with them) | 479 lines when written; 423 before #436; 336 after | Each new route set its body type beside the others in one module instead of beside the handler that reads it, so the module grew with the page and no handler holds its own type's home | each body type goes beside the handler that reads it, in the module under `web/api/` that #392 gave its subject; the shared body reading and the 400 on a body that does not read stay at the root | ended in the 2.0 alpha line (#436): the bodies sit beside their handlers, the chats' in `web/api/chats.rs`, the upload's in `files.rs`, the comment's and the report's in `tickets.rs` and the commands' in `commands.rs`, each private to its module with a test of its reading; the shared part stays in `requests.rs`, and every body reads, and is refused with the same 400 and sentence, as before |
| `crates/obeya/src/tools.rs` | The helper's tools: the `Tool` enum with the schema text of its fourteen tools, what a turn may offer (`Offer`, `Outcome`, `What`), the shapes a read answers back to the model (`Listed`, `Tickets`, `Row`, `Viewed`, `Found`, `ChatRead`, `ProgressRead` and the rest), the reads, the proposals, the draft card, the keep-for-later mark, `pending` and `blueprint`, and the file's own tests | 1497 lines | Each tool added its schema, its read and its answer shape at once, in one place, and the model-facing shapes grew as a second set of types beside the tools that answer them | grouped by what the tools do: the ticket reads, the chat and memory reads, the proposals, the draft and the keep; the schemas and the outcome types beside the root | ended by 1.1.0 (#393): a `tools/` module answers `run`, `schemas` and `schemas_for` as now, each tool beside the shapes it reads |
| `crates/port/src/store.rs` | The store's ports: the five parts `Chats`, `Lines`, `Records`, `Ledger` and `Shared`, the whole `Store`, and every type they name, with the stored-JSON readers that keep the bytes the stores have always written (the hand-written `Serialize` of `Refused`, `Line`, `Speaker` and `LineData`, and the hand-written `Deserialize` of `Refused` and `LineData`) | 1556 lines, 76 public items | OB-77a moved the ports, their answer types and the JSON readers into the port crate as one file, with the types set beside the traits that name them; each later port step added one more stored type, and the stores' schema and stored JSON are a frozen term, so the module only grew in place | `store/line.rs` for the line and its data, `store/draft.rs` for the draft and what it names, and the rest behind the same `obeya_port::store` path | ended by 1.1.0 (#394): the parts sit under `crates/port/src/store/`, and every `obeya_port::store::` name and the stored bytes are as now |
| `crates/obeya/src/fixture/model.rs` and `world.rs` | The seeding of the world's chats and the sample memory, which needs the world it seeds and is built from the model's canned answers | model.rs 1125 lines, world.rs 1598 | OB-7D made every other pair of the fixture's six parts read one way only (`sent` nothing, `data` `sent`, `state` `sent` and `data`, `world` the three, `releases` read by `state` and `world`) and hid what no sibling names; `seed` is the model's own and `model.rs` stayed outside that pass, so `world.rs` calls `model::seed` (world.rs:15, 579) and `model.rs` names `World` (model.rs:23), its `title`, `state_of` and `parts` (model.rs:638-686) and its `search_down` (model.rs:1092) | a seventh part, `fixture/seed.rs`, holding `seed`, the sample-memory build and the seed-only helpers it alone uses, importing `model` and `world`, so `model` keeps the canned answers and reads no later part | ended by 1.1.0 (#404), with the model's prompt-craft work, or a ruling to keep the cycle as written history |
| `crates/obeya/assets/obeya-text.js` | Obeya's short wording whole: "stage names, ages, a chat's title and kind", the close ways and the rest every page module reads | `obeya-text.js` 40, `obeya-stage-words.js` 14, `obeya-close-words.js` 7 and `obeya-chat-words.js` 6 (`page-exports`; the one module recorded 64 before the split, the doc 39, DRY-R1 33) | one home for the page's wording: each feature added its words beside the ones before, and the module grew with the pages while the recorded count stayed at DRY-R1's | by word set: the stage words, the close ways and the chat kinds each to a module of their own, the rest beside what reads them | ended by #431 (1.1.0): the word sets answered from their own modules under `crates/obeya/assets/`, and every page read the words it read, held by `test/words.test.mjs` until both left with the pages; none since the pages left |
| `crates/obeya/assets/obeya-parts.render.js` and `obeya-kit.js` | What the islands draw with: the models from the page store and its feeds, the boundary, the icons, the placeholders, the helper's face, the Markdown the one renderer made, the stage bars, the presses and the sheet's head and foot; and what the controller and its dialogs draw with outside the islands: elements, the busy sign, the face, the copier, the stylesheets and keeping focus, which the islands' file reads for `busy` and `copier` | parts.render.js 185 lines, obeya-kit.js 114 | Each page feature added its icon, stamp, skeleton or press beside the ones before in whichever drawing module it used, and the in-island and outside drawing read each other, so the pair grew by kind of code instead of by what each part knows | by what each part knows: the icons and the helper's face under one owner, the sheet frame, the presses and the Markdown each in a module of its own, the clipboard and the stylesheet links beside what uses them, all behind the same import paths | ended by 1.1.0 (#435): the drawing helpers answer from their own modules under `crates/obeya/assets/`, and every island and dialog reads the same |

#### Departures (R6)

R6 asks for retries inside the adapter. Obeya's adapters do not retry,
as the PM ruled (work-a8, 2026-11-24), and this is the rule they keep:

- A read is not retried, because the next stream event or press reads
  again. A failed read is shown as unreadable (hard rule 4), never as
  empty.
- A write is never retried, so nothing is sent twice. A write that went
  unheard may have been done (D26), so it is not sent again.
- Where a read's failure blocks a person's action, the page says so
  plainly, in the family of "Obeya cannot reach the factory's records
  just now. Try again soon."

What each adapter does, and the test that holds it:

| Adapter | On a failure | Held by |
| --- | --- | --- |
| Industry's `HttpIndustry` (`crates/adapters/src/industry/http.rs`) | answers `Fail` (`Down`, `Refused`, `Unreadable`) once; since F2 a yes whose bytes are not JSON is `Unreadable`, never an empty document, and a no whose body is not JSON keeps its status and says nothing; an ask with no answer in 60 seconds is `Down::Unheard` (skills: 10 seconds, then `Down::Unreachable`), asked once | `an_industry_that_never_answers_is_out_of_reach_in_a_minute` and `a_renamed_or_missing_field_is_unreadable_not_empty` (`tests/it/industry_samples.rs`); `an_unreadable_yes_is_a_failure_never_an_empty_answer` (`tests/it/robust.rs`), against a truly empty `{}`; through the app, `a_failed_tickets_read_is_unreadable_never_empty_and_nothing_is_retried` (`tests/it/web.rs`): the page API answers 502 and the sentence, never an empty list, asks industry once per read, and sends an unheard comment once |
| The gateway, `Gateway` (`crates/adapters/src/gateway.rs`) | answers `Failure::Busy` (429, 503), `Failure::Unreadable` (a 200 whose body cannot be read whole, is not JSON, or has no first choice with a message; since F3, never an empty answer) or `Failure::Other` (any other status, out of reach, or no answer in 120 seconds) once; the turn stops with its line, which offers to try again as the person's press, and counts an unreadable answer's tokens: its usage when it has one, and an unreadable answer with no usage is charged the request's max_tokens, the most it could have cost in output | `busy_is_429_and_503_and_any_other_failure_is_other`, `a_gateway_that_never_answers_fails_in_two_minutes`, `an_answer_too_long_or_cut_short_is_unreadable`, `an_unreadable_answer_with_no_usage_charges_the_requests_max_tokens` (through the gateway and then the app's daily limit) and `an_unreadable_answer_is_a_failure_charged_its_usage_or_the_requests_max_tokens` (`tests/it/gateway_port.rs`), which also hold that each failure was asked once; through the app with `Script`'s plays, `a_busy_model_says_it_is_busy_and_offers_to_try_again`, `a_model_that_times_out_fails_the_turn_once` and `an_unreadable_answer_fails_the_turn_and_is_counted` (`tests/it/turn.rs`) |
| Memory's `VipuneMemory` (`crates/adapters/src/memory.rs`) | names why a run came to nothing (`memory::Fail`: `Down`, `Refused`, `Unreadable`), never no hits | `vipune_outcomes_are_named_and_never_read_as_no_hits` (`tests/it/memory.rs`) |
| Memory's `LocalMemory` (`crates/adapters/src/memory.rs`) | answers its index port's failure, `memory::Fail::Down`, which the store names for any `StoreFail` (since OB-15; before it the adapter did); a search that cannot be read is said so on the page and to the helper | `local_memory_over_a_store_that_fails_is_a_failure_never_no_hits` (`tests/it/memory.rs`, over `FakeStore`), and since OB-15 `local_memory_over_an_index_that_fails_is_a_failure_never_no_hits` (over `FakeIndex`, no store under it) and `the_store_answers_memorys_port_with_words_never_fts_syntax`; through the app with `FakeMemory`, `memory_that_never_answers_keeps_the_line_and_fails_the_removal`, `memory_that_answers_unreadably_fails_the_clearing`, `a_page_search_that_cannot_be_read_is_never_nothing_found` and `a_helper_is_told_a_failed_memory_cannot_be_searched` (`tests/it/memory.rs`) |
| The store, `SqliteStore` (`crates/store/src/lib.rs`) | its reads answer `StoreFail` (`Busy`, `Corrupt`, `Unreadable`) once; since OB-11 its writes answer `StoreFail` (`Busy`, `Corrupt`, `Unwritable`) once, and the opening of a person's store `Busy`, `Corrupt` or `Unreadable`; either way its callers say the failure, never an empty answer: since DRY-R6b the page API's handlers in web/api.rs, its parts under web/api/, and web.rs too (the state, the clearing, a new chat, a message's files, a line's press, the pins, a logbook entry, the commands, own and shared, the needs), and news that cannot be read is not sent and is logged | `a_shared_read_that_fails_is_unreadable_not_empty` and `a_busy_or_damaged_file_is_named` (`tests/it/store.rs`), and since OB-11 `a_write_that_fails_is_named` and `a_person_store_that_is_not_a_store_is_named`; through the app, `an_unreadable_shared_store_is_said_so`, `a_person_store_that_cannot_be_opened_is_never_an_empty_chat` and `lines_that_cannot_be_read_are_never_an_empty_chat` (`tests/it/web.rs`), and since DRY-R6b a failure against a truly empty answer for each handler: `a_state_with_nothing_kept_is_empty_lists` against `chats_that_cannot_be_read_fail_the_state_never_an_empty_list`, `lines_that_cannot_be_read_fail_the_state_never_a_chat_with_no_question`, `recent_tickets_that_cannot_be_read_fail_the_state`, `shared_commands_that_cannot_be_read_fail_the_state`, `own_commands_that_cannot_be_read_fail_the_state_and_are_never_missing` (with `a_command_not_kept_is_not_there`) and `needs_that_cannot_be_read_fail_the_state_and_are_said_so`; `clearing_chats_that_cannot_be_read_removes_nothing`, `a_new_chat_beside_chats_that_cannot_be_read_is_not_made` (an untitled chat whose lines cannot be read), `a_file_that_cannot_be_read_is_never_a_file_not_here`, `a_line_that_cannot_be_read_is_never_a_line_not_here`, `pins_that_cannot_be_read_are_never_none` and `a_logbook_entry_of_lines_that_cannot_be_read_is_not_posted` (`tests/it/web.rs`); since F4 a press's write held against one that fails, for keeping a draft and for a pin and an unpin: `a_draft_that_cannot_be_kept_is_never_answered_as_kept` and `a_pin_that_cannot_be_kept_is_never_answered_as_held` (`tests/it/web.rs`) |

A ticket list whose releases cannot be read falls back to tickets with
no release places. On the page it ends here, by OB-57 (A8, decided by
the owner, 2026-11-25): `decide::releases::Places::read` gives no places
when the releases fail, `App::refresh` keeps that as `places_unread`, and
the tickets answer, the live news and the search's answer carry it. The
lists of tickets (all tasks, a stage, the tickets one opened, Needs you,
a search's tickets) say "The releases cannot be read now." over their
rows, each row's release unreadable, never "No release"; the top
search's ticket hits name the release unreadable; and a refresh that
loses the releases tells no ticket "moved to another release"
(`obeya-change.js`, `note`). Held by
`tickets_whose_releases_cannot_be_read_say_their_places_are_unread` and
`a_search_whose_releases_cannot_be_read_says_so_beside_its_hits`
(`tests/it/web.rs`), `releases_that_cannot_be_read_leave_the_places_unread`
(`tests/it/decide/releases.rs`), the page's tests in `models.test.mjs`
and `change.test.mjs`, and the oracle's scenario "tickets whose releases
cannot be read say so, never in no release". The helper's list tool
no longer reads a null release as none, ended by OB-108: with the
releases unread, `list_tickets` (`crates/obeya/src/tools.rs`) tells the
helper "the releases cannot be read just now" beside the list and each
ticket's release "cannot be read", and refuses a list by release; a
ticket read from the list alone says its release the same way; and an
epic's move to the current release, which `epic_refused` judges by where
the epic is now (`decide::releases::needs_place`, the one owner of
that rule, which `epic_refused` calls since OB-116), is refused as
unread in `decide::offers::move_of`, where OB-17 moved the move rule,
never with a reason guessed from no release. Held by
`the_list_tool_says_releases_that_cannot_be_read_never_no_release` and
`a_move_of_an_epic_whose_release_cannot_be_read_is_refused_as_unread`
(`tests/it/turn.rs`), `only_an_epics_move_to_current_needs_its_place`
(`tests/it/decide/releases.rs`) and
`a_move_takes_the_whole_epic_and_never_work_in_progress`
(`tests/it/decide/offers.rs`). The views that waited on
the releases end by OB-109, where before each kept its placeholder for
releases that never came. "Tickets by release", all of them or one
release's, while the releases cannot be read (the tickets answer's
`places_unread`, or the releases' own read failed) says "The releases
cannot be read now." in place of its rows and lists no ticket, one
release's view headed by its slot's own word, such as "Next"
(`obeya-list.model.js`, `spec`). Once the releases' read failed, the
Milestones menu says the same in place of its releases
(`obeya-mega.model.js`), and the top bar's Milestones shows "Unreadable"
alone and says the same in its label and title, never that the releases are
not read yet (`obeya-topbar.model.js`). The sentence is written once,
`PLACES_UNREAD` in `obeya-text.js`, and `releasesSaid` there reads the
releases' failure for all three: a failed read is that sentence, while
the server's own sentence, or "The releases are not made yet.", is shown
as it came (on the top bar, "Unreadable" with it as the title). The board's own words are OB-117's.
Held by the list's, menu's and top bar's tests in `models.test.mjs` and
the oracle's scenarios "tickets by release whose releases cannot be read
say so, never a placeholder" and "the Milestones menu and button whose
releases cannot be read say so, never a placeholder".

Three read fallbacks stay as they are, none an empty answer. The chat's version
read again after a write falls back to the version the write made
(web/api/chats.rs: `say`, where it is the version plus one, `choose`,
`press_line`, `draft`, `keep`; web/api/files.rs: `file`); a stale version is caught by the
next write's check. A ticket's chat read again after it is made falls
back to the chat as made (`ticket_chat`, web/api/tickets.rs). Whether the tour was
offered falls back to offered (`toured`), an offer never pressed on a
person twice. Shared commands that cannot be read fail the state, as
every other part of it does since DRY-R6b, and running one says it cannot
be read (O6.13). A part that fails fails the whole state, which fails
closed and is tested per part (the DRY-R6b tests in the store's row
above). Named failures for each part are not in 1.0: a stage move to the
1.1 line, decided by the owner, 2026-11-25 (A5, OB-12).

R6's no-retry is a departure that stays, decided by the owner,
2026-11-25 (A2, OB-44). No adapter retries, a read or a write, and none
will in 1.0:

- Cause: R6 is a "must" in the rubric, and it asks for retries. Obeya
  does not retry, so a write is never sent twice: a write that went
  unheard may have been done (D26). The PM ruled for it (work-a8,
  2026-11-24), and the owner signed it off.
- What the person sees: a read that fails is shown as unreadable, never
  as empty (hard rule 4); where it blocks an action, the page says so
  plainly, as above, and the next try is the person's own press. A
  write that fails or goes unheard says so, and is not sent again.
- Held by: for industry and the gateway, the tests that count how
  often they ask: `an_industry_that_never_answers_is_out_of_reach_in_a_minute`
  (`tests/it/industry_samples.rs`);
  `busy_is_429_and_503_and_any_other_failure_is_other`,
  `a_gateway_that_never_answers_fails_in_two_minutes`,
  `an_answer_too_long_or_cut_short_is_unreadable` and
  `an_unreadable_answer_with_no_usage_charges_the_requests_max_tokens`
  (`tests/it/gateway_port.rs`); and through the app
  `a_failed_tickets_read_is_unreadable_never_empty_and_nothing_is_retried`
  (`tests/it/web.rs`), which asks industry once per read and sends an
  unheard comment once. The memory and store rows hold only that a
  failure is named and never shown as empty. They count no calls, so a
  retry added there would not fail a test.
- Why it is safe: the next stream event or press reads again, so a read
  that failed is read anew without a retry; a failed read is shown
  unreadable, never guessed; and a write is never sent twice.

R6's writes-once rule had one gap, a removal with a logbook entry
(`remove`, `crates/obeya/src/web/api/chats.rs`, OB-82), now closed by
industry's comment key:

- Cause, then: the entry was posted to the ticket before memory and the
  store remove the chat, and industry's `POST .../ticket/<n>/comment`
  took no entry id, so it could not dedup. A removal retried after the
  post went through and memory or the store then failed posted one more
  logbook entry. That was a visible duplicate comment, not a privacy
  leak or a wrong state: hard rule 3 held, as memory forgets before the
  store removes (OB-69).
- The order still posts first: posting first keeps A15's choice.
  Industry's 409 for an open millwright ask posts nothing and comes back
  while the chat is still there, so the person can choose and press
  again
  (`the_millwrights_ask_holds_a_logbook_entry_until_it_is_the_answer`,
  `tests/it/fixture.rs`: "Still there: nothing is removed while the
  person chooses"). It also leaves everything as it was when industry is
  down or refuses, so a retry is clean. Posting last would remove the
  chat before either answer, and lose the entry. Ruled by
  tehas-obeya-02, 2026-11-25: no memory of posted entries in the
  process. The key keeps that memory in industry instead.
- Closed: `remove` sends industry's `key` with the entry
  (`CommentAsk::key`), one per removal, the chat's own id, the same on
  every retry. A repeat of a posted key answers the first press's url
  and posts nothing more. While a press of the key is still on its way,
  industry answers 409 with its own sentence (`KEY_ON_WAY`,
  `crates/adapters/src/industry/read.rs`), read as `Comment::OnWay`;
  the removal answers 409 with Obeya's own sentence and keeps the removal
  pending: nothing is posted and the chat stays, so the person tries
  again. The end this note waited for, industry's optional
  client entry id (IND-P1, reserved as IND-B77), is in industry's 2.1
  contract. `a_logged_removal_retried_after_the_store_failed_posts_the_entry_once`
  and `a_removal_whose_key_is_on_its_way_stays_pending_and_posts_nothing_new`
  (`tests/it/memory.rs`) hold it.

#### Departures (R4, in obeya-core)

R4 asks that industry's JSON be parsed at the edge and that no `Value`
cross a seam, and R3 asks for a pure, typed core. In the six-crate
design the compiler held both, as the core's crate could not see a type
that holds `Value`. With the answer types in `obeya-core` (see
"Crates"), the crate depends on serde_json and holds `Value` in
`answers` and `asks`:

| Item | Where | Counted by | Why it is there |
| --- | --- | --- | --- |
| `answers::read<T>(&Value)` | `read` in `crates/core/src/answers/wire.rs` (`answers.rs:31` until OB-16a) | `untyped-signatures` | The one parse of industry's answers, beside the types it fills. The adapter (`crates/adapters/src/industry/read.rs`) calls it |
| `AsCame`'s private field and `AsCame::of` | `crates/core/src/asks.rs:15,23` | `untyped-fields`, `untyped-signatures` | Requests passed on as they came (the floor under "Ports"). `of` takes the `Value` every caller already holds (the beta boss's F8 of 2026-11-26), its silent `unwrap_or(Value::Null)` gone with the generic form; the adapter embeds an `AsCame` whole, being the JSON it holds |

That is 2 of `untyped-signatures` here (`read` and `of`) and 1 of `untyped-fields`; the floors' last signature is `gateway.rs`'s `call` (the floor under "Ports"), 3 and 1 in all since OB-77g, when `Sent`'s `refused` went as text the way `Args` keeps its arguments; the store's `kept_present<T>`, a generic helper with one caller, names what it keeps, its refusal's JSON in the body of the store's own read. A
grep, not the compiler, keeps `Value` out of the rest of the core:
`core-untyped` 0 over `decide`, `plain`, `bridge` and `related`, and
`types-inward` 0. The decisions take and give types. `AsCame` goes with its cause (the floor under
"Ports"); `answers::read` stays. `Verbatim`, the flow's rest and the debug
events hold `Fields` since OB-10e: read by name, written back in the order
they came.

#### Departures (R5, R9: the e2e face)

R5 asks for no pass-throughs and no needless exports, and R9's contract
step takes a re-export away once nothing needs it. The e2e face (see
"Crates") was five re-exports kept on purpose, for tehas-e2e alone.
`facade` counted each line against a max with a why, and
`face-only-e2e` kept Obeya's own code and tests off them, so the face
was the only pass-through and nothing of Obeya's own leaned on it.
While it stood, each path it kept was frozen, as `tests/it/e2e_seam.rs`
holds. End: OB-19 (branch ob-19), beta.4, after tehas-e2e #53 moved to
the crates' own paths: the five lines and `industry.rs` went, and all
three checks stay at 0 as guards (the shared script keeps every check
the base has): `facade` against a cross-crate `pub use`, and the two
face-only checks, `allowed` emptied with the face's files, against a
face path returning. No pass-through is open ("Temporary rises"). It
was not part of v1.0.0-alpha.1.

#### Departures (R4: config.json refuses unknown keys)

R4 says outside data is parsed with "unknown fields ignored". The
config refuses them. Every table of `config.json` is
`#[serde(deny_unknown_fields)]` (`Config`, `Obeya`, `Limits`,
`WorkshopReach` and `Factory` in `crates/obeya/src/config.rs`), so a key Obeya does not know stops it before it
serves a page, with exit 78.

- Cause: `config.json` is a frozen contract, and it has refused unknown
  keys since v0.1.0 (see "Contract", `config.json`). Hard rule 4 says to
  fail closed. A mistyped key, such as a limit under the wrong name,
  would otherwise be dropped without a word, and Obeya would run on the
  default in its place.
- Cost: a key that industry adds before Obeya knows it stops Obeya. In
  practice industry writes the config for the Obeya release it
  installs, and `industry_version` names the industry that wrote it.
- End: done. Closed 2026-11-28 as a departure that stays, by the
  owner's answer on OB-20 of 2026-11-25: unknown keys stay refused
  (`docs/stability.md`, `config.json`). Hard rule 4 agrees: a malformed
  setting stops Obeya before it serves a page. The refusal has stood
  since v0.1.0 and shipped unchanged through v1.0.0-beta.4, with
  `deny_unknown_fields` on every table above. Ignoring unknown keys
  would change a frozen contract; should the owner rule it later, it is
  made in parallel steps with industry (R9). Until 2026-11-28 this said:
  "End: beta.3. The owner either confirms it as a written departure
  that stays, or rules that unknown keys are ignored."

#### Ended: press words in the shell (R1)

Ended by OB-14, before the beta. A press's kind has one owner,
`asks::PressKind` (its words in `PressKind::WORDS`), and a close's word
is `asks::Close::WORD`. Each word is parsed into `PressKind` where it
enters, and everyone after matches the type:

| Where it enters | Read as |
| --- | --- |
| the model's `kind` argument (`tools.rs` `propose_press`) | `args.text("kind").and_then(PressKind::of)`; any other word is refused as no press |
| a ticket view's `actions` (`tools.rs` `propose_press`) | each action's `kind` by `PressKind::of`, then compared as a `PressKind` |
| the page's `act` body and a stored offer (`web/requests.rs` `PressAsk`) | `PressAsk.kind` is `Option<PressKind>`; a word that names no press is none, which `web/chat/presses.rs` `press_sent` refuses as before ("That is not a press."), with its debug record kept; one that names a press that left (`PressKind::gone`, D53) is refused by its name |
| a press the person made, as stored (`web/chat/mod.rs` `newest_press`) | the newest press note's kind by `PressKind::of`; one that names no press is no press |
| industry's pending press (`answers::View::waiting`) | its kind by `PressKind::of`; one that names no press is none, as a pending that does not read is |

`decide::presses` (`press_words`, `press_label`, `Waiting`,
`same_press`, `waits_already`, `pending_said`, `stale_said`,
`frozen_refuses`) and `decide::blueprint::own_turn` take `PressKind`, so
their matches are exhaustive and no fallback word is guessed. The
adapter writes a reply's and a close's body from `PressKind::word` and
`Close::WORD` (`industry/http.rs`), and the fixture writes and reads
them the same way (its `Acted`). The stored JSON is unchanged: a
stored offer's and a stored press's kind stay the word, written from
`PressKind::word`. The request bytes to industry are unchanged
(`tests/it/industry_samples.rs`).

The check `press-words` (R1) counts the raw words outside `asks.rs` and
holds them at 0 (63 lines on OB-14's base, 4213cb4). `web/requests.rs`
is allowed: its press and close tests write the body bytes as the wire
holds them, literals on purpose, so a renamed word fails a test (OB-90);
nothing else in that file holds a word.

#### Departures (R7: recorded answers for vipune, and none against a live model)

R7 asks that the adapters' contract tests run on recorded samples.
Industry's answers are recorded (`tests/industry-samples/`, from
industry itself). Obeya's requests to the gateway are recorded too
(`tests/gateway-samples/`, from v0.6.3, a38547a3, against a stand-in
server). The gateway's answers are recorded by industry
(`tests/gateway-answers/`, copied by its `refresh.sh` with a `MANIFEST`
naming industry's commit): the gateway's own test
(`crates/gateway/tests/it/samples.rs` in tehas-industry) runs the real
gateway on a fake model server and keeps what the gateway sent on, and
the 503 of a pool with no model server is the gateway's own.
`tests/it/gateway_port.rs` reads each through `Gateway`: words, tool
calls with their arguments as text and as an object, an answer cut at
`length`, one with no usage charged `USAGE_MISSING`, and `Busy` for
429, a relayed 503 and the gateway's own 503. The hand-written answers
there stay only for the edges no recording has (other statuses, odd
fields, limits); the turns in `gateway_samples.rs` keep answers written
in words of their own.

So the gateway's answers are not recorded against a live model. That is
enough for R7's gateway half (the chief's ruling R7g, 2026-11-25):
Obeya's contract is the gateway's wire, and the gateway passes the model
server's answer on as it came. No live key is asked for.

vipune has no recorded samples, and in 1.0 that stays (the chief's
ruling Q6, 2026-11-25). `VipuneMemory`'s tests run on stand-in `vipune`
programs written in the test (`tests/it/memory.rs:226-334`), not on
recorded output of a vipune build. No 1.0 install runs `VipuneMemory`,
so there is no 1.0 output of it to record. The config refuses
`obeya.memory = "vipune"` (`src/config.rs:214-217`, in `problems`,
which `config::load` runs at `src/config.rs:97`). `serve_real` stops
with exit 78 on any problem (`src/main.rs:261-269`) before it opens the
stores or builds a memory (`src/main.rs:295-306`). The fixture builds
`LocalMemory` alone (`src/main.rs:378`). Lines checked at dbdb3d3.

- Cause: the config refuses vipune in 1.0, so the adapter cannot run
  in a 1.0 install, and the checks have no vipune build to record
  from.
- Check: `every_problem_is_listed_at_once` (`tests/it/config.rs:52-89`)
  sets `obeya.memory = "vipune"` (line 60) and fails unless the config
  refuses it (line 75). While it passes, `VipuneMemory` cannot run in a
  1.0 install.
- End: the step that turns the setting on, the vipune memory adapter
  behind a setting (backlog, OB-55). That step lifts the refusal, and
  its tests then run on vipune's recorded output. It has no date. The
  gateway's half is ended by the recorded answers above.

#### Departures (R1: words with no owner yet)

Each set of words below is written in more than one place, with no one
owner and no check. The PM's rule for alpha.1: each has an owner to come
and ends by beta.3.

| Words | Where, at O7.8 | Owner to come |
| --- | --- | --- |
| Logbook entry kinds (`opened`, `closed`, `reopened`, `question`) | ended in the program by OB-13b but for the fixture; at O7.8 `crates/obeya/src/tools.rs:669-670`; the page's half ended with OB-13a | Ended in the program by OB-13b: `answers::EntryKind` beside `answers`' logbook entry in obeya-core, whose `word` the blueprint's draft compares; `log-kinds` at 0 since OB-13d (the fixture's words), which ended the one OB-13b left (`crates/obeya/src/fixture.rs:749` then): the fixture's flow skips the opening entry by `EntryKind::Opened`'s word, and writes its entries' kinds by `EntryKind`'s word. Ended on the page by OB-13a: `assets/obeya-close-words.js` alone compares them, in `opened`, `closed` and `closedOf` (`obeya-text.js` before #431), as the stage words are; `log-kinds-pages` at 0 (3 at 8eae06c: log.model 2, ticket.model 1) |
| Industry's statuses, written twice: read into a `Why` and written back from one | ended by OB-13b; at O7.8 `crates/adapters/src/industry/read.rs:54-61` and `crates/core/src/outcomes.rs:92-101` (`Refusal::new`) | Ended by OB-13b: one table, `STATUSES`, a status for each `Why`, then in `outcomes` (`Refusal::new` wrote a status from it until OB-59, since when a refusal keeps no status). Since OB-77g (#351) the table and the reading of a status into a `Why` (`why_of_status`) are in the industry adapter's reader, `crates/adapters/src/industry/read.rs`, where the status is read, and `Refusal::answered` went with them: a refusal is built by `Refusal::new(why, said)`. `industry-statuses` counts a bare `status` as well as `.status`, and a status written for a `Why`, with `read.rs` alone allowed; still 0 |
| Press kinds in the adapter's bodies | ended by OB-14; at O7.8 `crates/adapters/src/industry/http.rs:398` (`{"kind": "reply"}`), `:410` (`{"kind": "close"}`) | Ended by OB-14: the adapter writes a reply's kind from `asks::PressKind::word` and a close's from `asks::Close::WORD`, beside `CloseReason`'s words; `press-words` at 0 (with "Ended: press words in the shell (R1)", above) |
| A line's speaker words | ended by OB-10d + OB-13c; at O7.8 `crates/obeya/src/web/api.rs:1232-1233`, `:1552-1553` | Ended by OB-10d + OB-13c: `as_comment` matches the line's `Speaker`, and search reads a memory hit's stored word with `Speaker::of`; `speaker-words` at 0 (6 lines on the base, all in web/api.rs) |
| Use kinds (`message`, `tokens`) | ended by OB-10d + OB-13c; at O7.8 `crates/obeya/src/turn.rs:417,437,449`; `crates/obeya/src/web/api.rs:713,745` | Ended by OB-10d + OB-13c: `obeya_store::Use`, which `used` and `uses_since` take and store by its word; `use-kinds` at 0 (5 on the base) |
| Debug record kinds (`given`, `sent`) | ended by OB-10d + OB-13c; at O7.8 `crates/obeya/src/turn.rs:361`; `crates/obeya/src/web/chat.rs:662`; `crates/obeya/src/debug.rs:86,269,279` | Ended by OB-10d + OB-13c: `obeya_store::RecordKind`, which `Record` carries and `record` takes through `RecordData`; a word this Obeya does not know is kept as `RecordKind::Other`; `record-kinds` at 0 (5 on the base) |
| Industry's flow kinds (`label`, `state`, `state_now`, `comment`, `press`, `factory`) and the names of their fields | both ended by OB-77g, the kinds first (#358), the fields' names after it (branch ob-77g-event-parts): at 711dd414 the debug output still read those by name; at a77c28e2 the debug output matched these words by name and read the kinds' fields from an untyped `Fields` (`crates/obeya/src/debug.rs:210-300`, the grade note's break (b)) | The kinds ended by #358: `answers::FlowKind` beside the flow types in obeya-core, the one owner, whose `of` reads industry's word as the answer decodes and whose `word` writes it back; the debug output matches the variants and never one of industry's words; a word this Obeya does not know is kept as `FlowKind::Other`, its spelling said in the output, never compared as one of industry's kinds (one spelled as a record of Obeya's own is said as that record is). The fields' names ended on branch ob-77g-event-parts: `FlowKind::parts` beside it, the one place the program reads them, gives each kind's typed `FlowParts` from the event's masked fields, and the debug output only formats them; the two names it says, `press_kind` and `choice`, come with their part (`NamedPart`) |
| The board stage `finished` | ended by OB-13d; at O7.8 `crates/obeya/src/web/chat.rs:463,468`; `crates/obeya/src/fixture.rs` (5 lines, 926 to 1096) | Ended by OB-13d: `decide::state::BoardStage` (`Open`, `Review`, `Underway`, `Finished`), beside the stage words, writes industry's four board words and reads one with `of`; the release's status line and the fixture compare the `BoardStage`, and the fixture writes a board ticket's stage by its word; `board-stages` at 0 (10 on the base: fixture.rs 8, web/chat.rs 2) |
| Industry's fields as the pages read them (the releases' `slots`, `units`, `pin`, `basis`; the view's `millwright`, `logbook`, `pending`, `progress`, `question`) | ended by OB-13a; at 8eae06c 50 lines in 12 page modules, `assets/obeya-board.model.js` the most (11) | Ended by OB-13a: `assets/obeya-answers.js` reads each answer once, the releases in `factory` (places, each place's work, a unit's key and epic, `asOf`), an Auto release plan in `plannedOf`, a pin in `pinOf` and `pinNumber`, and a ticket's view in `viewOf` (`log`, `ask`, `acts`, `sent`, `stages`, `detail`, `answers`, `answersWhy`); the types in `assets/obeya-types.d.ts` give industry's shapes and the page's apart; `industry-fields-pages` at 0 |

- Cause: each set was left as found while O4 to O8 gave the larger sets
  their owners (industry's words in Rust, the stage, slot and press
  words on the page). No check counts these, so they can grow without
  the test failing.
- End: done. Closed 2026-11-28 for the sets then in the table, each at
  its owner with its check at 0, named in its own row: the logbook entry
  kinds by OB-13a, OB-13b and OB-13d (`log-kinds`, `log-kinds-pages`),
  industry's statuses by OB-13b (`industry-statuses`; the table in the
  adapter's reader since OB-77g, #351), the press kinds by OB-14
  (`press-words`), the speaker, use and record words by OB-10d + OB-13c
  (dc302992, #271), the board stage by OB-13d (d17c919f, #321), and the
  pages' industry fields by OB-13a (365ad41a, #237). Industry's flow
  kinds and their fields' names, added to the table after, ended by
  OB-77g on 2026-11-29 (#358, #366), with `answers::FlowKind` their one
  owner; no check counts them. Until 2026-11-28 this said: "End: beta.3,
  each moved to its owner with a check at 0."

#### Ended: the store port lived with its adapter (R2, R8)

Ended by OB-15 (#234). At alpha.1 the `Store` port was in
`obeya-store` beside its one adapter, `SqliteStore`, and answered
concrete types (`Store::person` answers `Arc<Person>`, the SQLite file
itself); memory's adapter read `Person::root()` for vipune's folder and
`Person`'s memory methods for its index. So obeya-adapters depended on
obeya-store, one adapter on another, and `crate-adapters` allowed it.
Cause: O7.6 moved the store whole, a pure move (R10).

Now memory's adapters take a narrow store port in obeya-port, in
memory's terms: `obeya_port::memory::Index` (`keep`, `find`, `kept`,
`forget`, `forget_all`, `home`), answering the port's `Doc` and
`memory::Fail`. `Find` is words (`Prefixes`, `AnyWord`), never FTS5
syntax: the store builds its own expression, each word quoted, so the
query language is the store's alone. `SqliteStore` answers it in each
person's own file, naming any `StoreFail` `Fail::Down`, as the adapter
did. `Store` takes `Index` as a supertrait, so the program hands memory
the store it has. The store's own row type for the index, `Remembered`,
is gone: the store keeps the port's `Doc`, and `Person`'s writes to
the index (`remember`, `forget`, `forget_all`) are private to it, so
`public-items` goes 714 to 712 with `Index` and `Find` added
(measured against main at 8eae06c, OB-11 and OB-10b in). `crate-adapters` drops
obeya-store, and `crate-store` lists obeya-port, an edge inward (R8).
The stores' schema and stored JSON are unchanged.

The tests' narrow port has a fake of its own (R7): `FakeIndex`
(`crates/obeya/tests/it/common.rs`), each person's lines in a list with
no store under it, which plays a failure on every call once it is set.
`FakeStore` answers the port too, behind its `StorePlay::Person` play,
by passing each call to the real store under it, since the app's memory
keeps its index in the same file the shell's removals clear (AGENTS
rule 3). Held by
`local_memory_over_an_index_that_fails_is_a_failure_never_no_hits`,
`local_memory_asks_its_port_for_words_by_login` and
`the_store_answers_memorys_port_with_words_never_fts_syntax`
(`tests/it/memory.rs`), with every memory test as before.

#### Ended: the wide store answered its SQLite file (R2, R7)

Ended by OB-77f (#342), 2026-11-28, the sixth and last lane of the OB-77
store-parts programme (tehas-8d's rulings of 2026-11-28, cross-session,
the session ledger). At the fork the wide `Store` trait lived in
`obeya-store` beside its one adapter and answered concrete types:
`Store::person` answered `Arc<Person>`, the SQLite file itself, and
`FakeStore` was a real `SqliteStore` on a temporary folder that failed
where a test set it, not a fake of a trait (R7). OB-15 had ended only
memory's edge, the one that made obeya-adapters depend on obeya-store;
OB-16b split the store by what it keeps, a move (R9); OB-77a put the
store port and its answer types in `obeya-port`, the types named at the
port that owns them with no re-export (the tehas-8d shape-B ruling of
2026-11-28); OB-77b to OB-77e moved each caller group of the five parts
behind the port; OB-77f contracts the wide trait.

Now the port's `Store` (`crates/port/src/store.rs`) is the one store
trait: the five parts `Chats`, `Lines`, `Records`, `Ledger` and
`Shared`, as supertraits, with `own`, the gate that says whether a
person's store opens, asked before a call that must not be answered
from a store it cannot read (hard rule 4). `obeya-store`'s `lib.rs`
keeps no store trait of its own, only `SqliteStore`, `Person` and
how a file is opened: `SqliteStore` answers the whole port, `own` and
`Shared` in `shared.rs` and the other parts beside them, and
`SqliteStore::person`, which hands out the SQLite file itself, is the
adapter's own, named by no one but the adapter and its contract tests.
The shared part answers its port, and the removals ask the fake's own
state: `FakeStore` is a full fake of the port. What it keeps in its own
memory: each person's chats (with the waiting a turn leaves), lines
per chat (`at`, who, text, and the debug data as the file writes it),
attachments (the chat, name, kind and size of each), own commands,
anchors, the tour mark, the tickets opened lately, the uses the limits
count and memory's rows; and, in the file every person shares, the
people seen, the watch rows and the shared commands. The fakes of
`StorePlay` (`Shared`, `Person`, `Removal`, `AfterRemoval`, `Records`)
are plays over those maps, taken once and never held across another,
and `opened` is the fake's own counter, moved by `own` and memory's
index calls as the old pass-through moved it. The tests that corrupt a
file, or play what no map can hold, ask the adapter directly:
`World::over_real_store` opens a real `SqliteStore` under the app and
makes the fake answer nothing, and the memory tests that answered the
index over a real file (the contract half of
`the_store_answers_memorys_port_with_words_never_fts_syntax`, `home`
equal to the person's root)
now sit beside the contract tests in `tests/it/store.rs` (R7). The
delegations OB-77c to OB-77e left to the real store, where in-memory
rows would have broken R10, end here: the ruling of 2026-11-28 keeps
them as the way the parts landed and names this lane the full-fake end
state.

#### Ended: decisions in the shell (R3)

Ended by OB-17, after beta.1. At alpha.1 these decided in the shell,
from Obeya's own replies or mixed with I/O: apply, the releases step and
the move each told the factory's pages from the status of Obeya's own
reply (`if r.status() == StatusCode::OK`, and 409 for a release); the
page's shell read the person's standing from the status of the
`Response` that `standing` answered, and picked the page from it; and the
offer rules sat in `src/tools.rs`, mixed with the calls that read the
ticket. Cause: O6 moved what the core already held, and left these as
found; O5 named the offer rules.

Now each is a pure decision in `decide`, with its tests in
`tests/it/decide/`:

- `decide::releases::changed(Write, &outcome)`: a write changed the
  releases when industry said yes, or refused a release (an automatic
  bump may have closed, D13). It reads industry's outcome, before the
  reply is made; `written` in `src/web/api/releases.rs` tells the pages from it.
- `decide::standing`: `heard` reads industry's answer on access as a
  `Heard` (granted, the last standing, hidden, or `Shut` with its
  reason), and `gate` lets in only a person who may read. `standing` in
  `src/web.rs` answers `Shut`, and the API alone says it, through `shut`
  in `src/web.rs`: the page's own way went with the 2.0 alpha page
  rip-out.
- `decide::offers`: the offer rules, over the ticket and the chat as
  read: three proposals (`room`), one point and one change to an answer,
  the choices, a press as the ticket allows it before and after its view
  is read (`press_on`, and `press_checked` against the view read whole,
  refusing the press as unreadable when it does not read), a move
  (`move_of`), a point and a
  change (`point_on`, `change_on`, `change_of`), and a draft's shape
  (`draft_of`, `takes_parts`). They answer `No`, the reason and what the
  helper says or does instead; `src/tools.rs` keeps the reads and the
  writes.

The `tokio::time::Instant::now()` of the live stream's end
(in `live`, `crates/obeya/src/web/api.rs`) stays: a monotonic duration for the
stream's life, not the wall clock, so `shell-clock` does not count it and
no stamp or decision is taken from it.

#### Ended: a ticket industry could not read (industry #1736)

Ended by OB-66, with industry #1781 (57de3bf2) and #1780's reservation
(931237ec). It was a gap another part caused, written here beside the
departures. Obeya 1.0 reads the reserved row flags now, option (a) of
A11, decided by the owner, 2026-11-25; the first view grew for it, by
its cost, under the owner's ruling of 2026-11-26 on pages.max: a
needed fail-closed or correctness feature may raise its line by its
cost, with a why; folds still pay down; no comment mining.

- Cause: industry #1736 (slice 18). A ticket whose read fails is left
  out of industry's `/tickets`, `/queue` and `/releases` answers, so
  Obeya's board lost that ticket, without a word, until a later read
  brought it back.
- End: since industry 2.0 (#1781), `/tickets` and `/releases` list such
  a ticket in a top-level `left_out: [{issue, why}]`, absent when none
  was. Obeya reads it (`answers::LeftOut`; a list or an entry that does
  not read makes the answer unreadable), passes each `why` through
  `plain::sentence`, and the board and every list of tickets say "N
  tickets cannot be read now:" with each number linked to its ticket and
  its why as the title, drawn as text (hard rule 4). And the row flags
  industry reserves for 2.2 (`unread`, `changes_unread`, in the Contract
  below) are read already: a row whose own read failed shows unreadable,
  never its last-known state as current. The chat's status counts it as
  neither finished nor urgent and says how many tickets cannot be read,
  those left out among them, and the helper's list tool carries
  `left_out`, so the helper never takes the list as whole.
- What is not ended: a stage change made during the gap, while a ticket
  is left out or unread, is still not told in its chat.
  `decide::news::changes` compares two consecutive reads and passes over
  a ticket missing or unread on either side, so the change against its
  last readable stage goes untold.
- `/queue` still leaves an unread ticket out, `held[].unread` with it,
  but Obeya does not read `/queue`, so nothing of Obeya's shows it.

The labels effect #1736 brought ended earlier: since industry #1746
(industry 95f5c685) a ticket row's `labels` again lists every label
shown, names that are not marks among them, so Obeya's board and ticket
show them as before. `urgent` and the queue still read marks alone.
Dropped on work-69's word, 2026-11-25.

#### Known gap: a millwright act told only on the next read (industry #1798)

Not a departure of Obeya's, but a gap another part causes, written here
beside the one above.

- Cause: industry's sync pass sent the hints of the queue, the tickets
  and the releases, never a ticket hint for a ticket whose millwright
  acts or logbook changed. The acts are read from the issue's comments
  into the ticket's view (`millwright.acts`). With real industry, an act
  that moves neither the ticket's stage nor its kind reached a following
  chat or an open ticket page only on the next read of that ticket.
  OB-93's ticket-changed news from `App::refresh` does not cover it, as
  it compares the list's fields, which such an act leaves as they were.
- End: industry #1798 (IND-B82, 9eb2952f), in industry's 2.0.0 line. A
  sync pass now sends a ticket hint (`Change::Ticket`) once for each
  issue whose millwright acts or logbook changed by content, after it
  forgets that issue's kept read. A ticket the last sync did not read
  sends none. Obeya already turns a ticket hint into the ticket-changed
  news and the millwright's round (`hint`, `crates/obeya/src/web/chat/upstream.rs`),
  so Obeya builds nothing.

Against an industry at or after 9eb2952f the gap has ended. Beside an
industry before it, the gap stays open.

#### Known limit: a debug output filed over a slow line (1.0.0)

Not a departure, but a limit Obeya 1.0.0 keeps, written here so it is
not taken for a fault. `POST /api/f/<f>/t/<n>/report`, which files a
debug output as an issue (D17; the route is there only while the debug
output is on), reads its body within the same 30 s as every body
(`BODY_LIMIT`, `crates/obeya/src/web.rs`), and the body may be up to
`REPORT_MAX`, 5,963,776 bytes (`crates/obeya/src/web/api.rs`: six
times `ReportAsk::OUTPUT_MAX`, as JSON may write each byte of it, and
`BODY_MAX`). An output the room was shown is at most `OUTPUT_MAX`, 960
KiB, so its report is about 2 MiB at the most unless most of it is
control characters; such a report needs about 0.6 Mbit/s, and the
largest body the route reads about 1.6 Mbit/s, from the person's
browser to Obeya. On a slower line it
is answered 408, "That took too long to send.", and nothing is filed.
A file's upload no longer has the same 30 s since F3 (#373): one whose
data keeps coming may take longer, in one of 8 places for the whole
Obeya (`SLOW_UPLOADS`, `crates/obeya/src/web.rs`). Its read ends 30 s
after its last data, or once it is slower overall than 512 kbit/s (each
byte adding its own time at that rate to the first 30 s), and at the
most after 254 s, the 30 s and the whole of `UPLOAD_MAX` (`crates/obeya/src/web/api.rs`), 14 MiB, at
that rate (`limits::upload_end`, `crates/core/src/decide/limits.rs`);
never before 30 s. With all 8 places taken, an upload is read within the
same 30 s as every body, so 14 MiB then needs about 3.9 Mbit/s. The
report's limit stays as it is in 1.0.0, for 1.0.1.

#### The caps on connections, and their 503

Not a departure: the limits on how many connections Obeya serves at
once, written here since #360 added the first of them and the blind
review (finding C, 2026-11-30) found that the docs did not say so. All
are in `crates/obeya/src/web.rs`, read by `App::serve`.

- `MAX_CONNS`, 128. Every connection takes one of these places as it is
  accepted, before anything is known of it, so connections that never
  sign in, or never send a request, are bounded here. Hyper lets a
  connection that has not finished its headers go after 30 s.
- `LIVE_CONNS`, 512. A connection whose request is answered with a live
  stream (`/api/f/<f>/live`, which only a signed-in person with standing
  on the factory is given, and in the fixture its one person) moves into
  one of these places and gives its place under `MAX_CONNS` back, so open
  tabs do not use up the places a page load, a press, `GET /health` or
  industry's `GET /bridge/<f>.json` needs. It keeps the live place for as
  long as the connection is open; the stream is answered with
  `connection: close`, so the connection closes when its stream ends, and
  its live place is given back. With all 512 taken, a new stream keeps
  its place under `MAX_CONNS`. A browser's six connections to one origin
  bound none of this: behind Caddy, which speaks HTTP/2 to the browser,
  each tab's stream reaches Obeya as a connection of its own.
- Past `MAX_CONNS`, a new connection is refused and never queued:
  `503 Service Unavailable`, `application/json`,
  `{"error": "Too many are asking at once. Try again soon."}`, with
  `connection: close`. Before it is written, the request is read until
  its headers end, for at most 0.5 s (`REFUSAL_READ`), and after it what
  the client still sends is read and dropped for at most 1 s
  (`REFUSAL_LINGER`), so the answer is not lost to a reset. At most 32
  are answered at once (`REFUSALS`); one past those is closed unanswered.

So at most 128 + 512 + 32 connections are open at once, well within a
default limit of 1024 open files. That bound counts inbound connections
only: the outbound streams to industry, the stores' files and the other
calls come on top. With every place under `MAX_CONNS`
held, by connections that never sign in too, a new connection is
answered the 503, one to `GET /health` as well.

#### Ended: the store's writes, and three reads, answered `String`

Ended by OB-11 (#233). Every write of the store, the opening
of a person's store, and `Person`'s reads `pins`, `recall` and
`remembered` (with `safeguards`) answer `StoreFail`, so nothing in the
store's public surface answers `String`. A write's failure is named by
`StoreFail::of_write`: `Busy`, `Corrupt`, or `Unwritable` for any other
(a full disk, a refused row, an attachment's folder that cannot be
made); a person's file that cannot be opened is `Busy`, `Corrupt` or
`Unreadable` (`OpenError::fail`). `make_chat` answers none for a chat id
that is taken or is no chat id, a refusal and not a failure of the
store. Memory's adapter answers each as `memory::Fail::Down`, as before.
The callers say the failure as they did (the DRY-R6b tests stay as
they were). The store's surface is held by `a_write_that_fails_is_named`,
`a_person_store_that_is_not_a_store_is_named`,
`a_file_that_cannot_be_kept_is_named`, `a_chat_id_taken_makes_no_chat`
and `pins_and_memory_that_cannot_be_read_are_a_failure_never_none`
(`tests/it/store.rs`).

No caller drops a write of the store with no report. There are two
kinds, and no write is retried (Departures (R6)):

- A write that is the person's press stops its caller on a failure,
  which says "Something went wrong on Obeya's side. Try again soon.":
  the person's words of a reply, a message continued or sent to another
  chat (`chat::choose`), and the shared command: sharing one keeps the
  team's copy first, then the person's mark, and only then says
  "@login shared /name"; removing one unshares it first, so a command
  the person no longer has is never left shared (`DELETE /commands/<name>`).
- A write beside the answer, which its caller does not stop on, goes
  through `App::unkept`: a failure is logged with the chat and what was
  not kept, never taken for one kept. These are a chat's title, unread
  and read marks, the watches on opening a ticket's chat, the opening of
  a ticket, a turn's started and ended marks (a restart's "cut short"),
  the helper's and the notes' lines (`helper`, `note`, a press's note, a
  millwright note, a comment's note, a turn that could not answer), the
  debug records of a press sent and of what a turn was given, a line's
  data changed (`App::update_line`, whose line is then not sent), and a
  filed draft's writes (below).

The log lines go through `App::warn`, which the tests capture
(`App::with_log`), and `logs_carry_no_message_text_login_or_session`
scans it as it scans `eprintln!`. Held by
`a_draft_filed_whose_mark_cannot_be_kept_is_answered_as_filed`,
`a_press_whose_record_cannot_be_kept_is_logged` and
`a_command_the_team_file_cannot_take_is_never_said_shared`
(`tests/it/web.rs`).

#### Ended: a filed draft's writes after industry filed it

Ended by OB-11 (#233). After industry files a draft, `file`
(`crates/obeya/src/web/api/files.rs`) makes five writes: the draft with its
filed mark (`set_draft`), the chat's filed number (`set_filed`), the
watches on the ticket and its sub-tickets (`app.stores.watch`), the
draft line's data (`App::update_line`), and the note that says it was
filed (`app.append(.., Speaker::Note, ..)`). Each one that fails is
logged with the chat (`App::unkept`), and none is sent again. The person is still answered as filed,
because industry filed it. If the filed mark failed, the draft shows as
unfiled, and File can be pressed again; that is safe:

- A second press sends the same draft id,
  `o<the first 8 hex of the login's key><cid>`, and industry keys a
  filing by factory, login and draft id (`wizard_api::file`,
  `store.filed(factory, login, draft)`). Once the first filing is
  recorded, a second press is answered with the same ticket; while the
  first may still be on its way, it is answered 409 ("The last press may
  still be filing this ticket"). Either way nothing is filed twice.
  Industry's tests hold it, in `crates/workshop/tests/it/obeya_routes.rs`
  at fe3f786:
  `sub_tickets_filed_into_an_epic_join_its_parts_in_its_release`
  ("Pressed again, nothing is filed twice", `:2172`) and
  `a_filing_pressed_again_while_the_first_may_be_on_its_way_says_so_plainly`
  (`:2416`); and in `crates/workshop/tests/it/wizard_api.rs`,
  `filing_twice_makes_one_issue` (`:470`).
- Obeya's side is held by
  `a_draft_filed_whose_mark_cannot_be_kept_is_answered_as_filed`
  (`tests/it/web.rs`): the filed mark, the draft line's data and the
  note refused, the person is answered as filed, each of the four
  failures is logged once with the chat, the draft shows as unfiled,
  and the second press sends the same draft id.

#### Ended: two reads of Obeya's own JSON that did not fail

The dry grade's "unreadable becomes empty" names two more places. F2
fixed industry's reader and the page's reads; these two stayed, by the
lead's ruling. The first ended with OB-11, the second with OB-67.

Ended by OB-11: a stored line's data that does not read (`LineData::of`,
`crates/store/src/lib.rs`) is told apart from no data. It is one of two
cases, and `unread()` flags both:

- Data that is not a JSON object is kept as it was stored, in
  `LineData.damaged`, which is never read and never sent to the page. It
  is written back as stored while no field is set on it; a field set on
  it wins, as over a key kept.
- A JSON object that does not read as `LineData` is kept whole in `rest`.
  It is shown as stored, as before.

The stored JSON's shape does not change: what is written is what was
stored, or the line's typed fields as always. Held by
`what_does_not_read_is_kept_as_it_was` (`tests/it/store.rs`).

Ended by OB-67 (#238). A press's 2xx whose body is not JSON
(`call`, `crates/obeya/assets/obeya-routes.js:53-65`) was read as done
with no details. It is now a failure, as a read's has been since F2: a
502, `down`, with the reason `DOWN` (`obeya-text.js`), "Cannot read the
factory now.", which the press's caller shows as it shows any failure.
The existing words are reused, as the first view has no room for new
ones under `pages.max`. Obeya's server answers every press with JSON, so
such a 2xx can only come from something between the page and Obeya, and
the page cannot read whether the press was done; it never claims so.
A 2xx that does not read is said as DOWN; the press may have been
done, and the next read shows it (work-69's ruling, 2026-11-25: no
longer sentence, as it would need 128 bytes of the first view).
Held by "a press's 2xx whose body is not JSON is a failure, never done"
(`assets/test/routes.test.mjs`) and the press case in
`assets/test/data.test.mjs`.

#### Departures (R4: a gateway answer with no usage is charged 4000)

R4 asks that what does not read is refused, not given a default. The
gateway's reader (`read`, `crates/adapters/src/gateway.rs:142-173`, the
default at `:153`)
charges a readable model answer that carries no usage block, or a usage
of 0, a fixed `USAGE_MISSING`, 4000 tokens (`:31-33`), against the
person's limit for the day. It is a default, not a refusal. It fails
closed: a request asks for at most `MAX_TOKENS`, 3000 (`:29`), so the
default charges more than the answer's output could have cost, and a
count that cannot be read is never 0. An unreadable answer with no usage
is charged the request's `max_tokens` instead.

It is a departure that stays, decided by the owner, 2026-11-25 (A9,
OB-58).

- Cause: the model answered with no usage. The answer itself reads, so
  refusing it would drop a good answer the person waited for.
- What the person sees: the answer, as any other. The day's limit counts
  4000 for it, more than its output could have cost.
- Held by: `a_count_of_zero_or_none_counts_as_missing` (no usage, a
  count of 0, of text or below zero, each charged 4000), the recorded
  `gateway.no-usage.json` in
  `each_recorded_answer_reads_through_the_gateway_as_the_port_says`, and
  `USAGE_MISSING` held at 4000 in
  `an_unreadable_answer_is_a_failure_charged_its_usage_or_the_requests_max_tokens`
  (`tests/it/gateway_port.rs`).
- Why it is safe: it fails closed, since 4000 is more than the 3000 a
  request may cost in output, and a count that cannot be read is never 0.

#### Departures from the final grade (R1, R2, R5, R6, R7)

The final grade at 03641eb named these breaks, which no departure above
wrote. Each is measured again at the head, with its cause and its end.
Every end names the beta that ends it. The rows the rc.2 re-grade added
end at 1.1.0 instead, each with its issue.

**R1: knowledge with two owners.**

| Where | What is written twice | Cause | End |
| --- | --- | --- | --- |
| `crates/obeya/src/fixture.rs:179-191` (`kind_of`), `:1411` | industry's state kinds (`planning`, `running`, `in_review`, `needs_person`, `done`, `question`, `not_ready`, `queued`, `phase`), written as values in the fixture. `state-words` does not count them: its pattern sees a word before `=>` or `\|`, after `==`, `!=` or `\|`, or as the argument of a few named functions (`stage`, `said` and others), not a word after `=>` (`kind_of`) or given to `state_of` (`:1411`) | the fixture writes industry's answers as industry does, and O6.3 and O6.14a moved only the matches to `decide::state::Kind` | ended by OB-13d: the fixture's `kind_of` answers a `Kind` and `state_of` writes the state by the `Kind`'s word; `state-words` counts a word an arm maps a word, a const or `_` to, a word that is a block's whole value, and a word given to `state_of`, 10 lines on the base, all in the fixture, and 0 now |
| `crates/obeya/src/web/api.rs:1430`, `:1434`, `:1437` | the report's limits as numbers in the refusal sentences ("1 to 200 characters", "at most 4000 characters"), against `ReportAsk::TITLE_MAX` and `SAID_MAX` (`crates/core/src/asks.rs:256`, `:259`) | the sentences were written before the limits were named | ended by OB-85: the sentences are built from the two constants, in the same bytes (`a_report_that_does_not_read_is_refused` in `tests/it/requests.rs`), and the fixture's from them too |
| `crates/obeya/assets/obeya-debug.js:65`, `:67`, `:69` | the report form's `maxLength` 200 and 4000, not held equal to the server's | `test/words.test.mjs` (O8.14) held other limits equal, not these | ended by OB-85: `words.test.mjs` read `TITLE_MAX` and `SAID_MAX` and held the form's limits equal, until the form left with the pages; none since the pages left |
| `crates/obeya/src/tools.rs:1429-1445`, `crates/core/src/decide/text.rs:89`, `crates/obeya/src/fixture.rs:2530` (the dry-run grade at dbdb3d3) | a ticket's title limit, 256, and a draft's text limit, 20,000, as bare numbers in three checks and in the refusal sentences; `CHANGE_CHARS` named the text limit for a change alone | each was written where it is checked | ended by OB-85: `decide::text::TITLE_CHARS` and `TEXT_CHARS` (`CHANGE_CHARS` renamed), one check `is_title`, the sentences built from them in the same bytes (`a_draft_is_refused_past_a_tickets_limits` in `tests/it/frozen.rs`) |
| `crates/obeya/src/web/api.rs:1635`, `:1655` (the dry-run grade) | a command's text limit, 2000, in the check and the sentence, with no owner | written where it is used | ended by OB-85: `decide::commands::TEXT_CHARS`, the sentence built from it (`a_command_that_does_not_read_is_refused`) |
| `crates/obeya/src/web/api.rs:1237-1241`, `:1507`; `crates/obeya/assets/obeya-page.js:345` (the dry-run grade) | "10 MB" against `decide::limits::FILE_BYTES` and "2 MiB" against `ReportAsk::OUTPUT_MAX` in the refusals, and "10 MB" in the page's toast | the sentences were written as text | ended by OB-85: both built from the constants (`a_file_or_an_output_over_its_limit_is_refused_in_its_sentence` in `tests/it/requests.rs`); the toast's "10 MB" left with the pages, and none since the pages left holds it equal to `FILE_BYTES` |
| `crates/obeya/src/web.rs:731-735` (the dry-run grade) | the body limit chosen by route words (`files`, `report`) away from the routes, with the upload's and the report's limits written apart from `FILE_BYTES` and `OUTPUT_MAX` | the limit is read before the routes match | ended by OB-85: `body_max` in `src/web/api.rs`, beside the routes, with `UPLOAD_MAX` as `FILE_BYTES` and 4 MiB (14 MiB, as before) and `REPORT_MAX` as twice `OUTPUT_MAX` and `BODY_MAX` (4 MiB and 64 KiB, as before). Since the blind review's finding B (2026-11-30), `body_max` reads the route's method and whole shape, not the path's last word: the upload's limit is only `POST f/<f>/chats/<cid>/files`'s with attachments on, the report's only `POST f/<f>/t/<n>/report`'s with the debug output on, and every other body, an unknown path's too, takes `BODY_MAX`. A GET's body is not read. The body is still read after the person and standing, but before the route is matched, so a path that answers 404 has had up to 64 KiB of it read |
| `crates/obeya/src/tools.rs:230`, `:902` | the point limit, "at most 500 characters", against `decide::text::POINT_CHARS` (`crates/core/src/decide/text.rs:18`) | the tool's text and refusal were written as text | ended by OB-60a: the refusal (`decide::offers::point_on`) and the fixture's are built from `POINT_CHARS`, and the tool's text, a `&'static str`, with `concat!` from `point_chars!`, the one literal, of which `POINT_CHARS` is made; the bytes are as before (`point_on`'s test in `tests/it/decide/offers.rs`) |
| `crates/obeya/src/web/api.rs:1193` (a file's name), `:1516` (a search); `crates/obeya/assets/obeya-route.js:46` (the search in an address), `:55` (a list's filter) | the limit 200 on a file name and on a search, with no owner; the page copies the search limit | each was written where it is used | ended by OB-60a: `decide::limits::FILE_NAME_CHARS` and `SEARCH_CHARS`, read by `upload` and `search`; the address's two copies left with the pages, and none since the pages left holds them equal to `SEARCH_CHARS` |
| `crates/obeya/src/main.rs:32`, `:34`, `:40` | the usage text restates `GATEWAY_KEY_FILE` and `OBEYA_KEY` (`crates/obeya/src/secrets.rs:9`, `:6`) and the fixture's address `FIXTURE_LISTEN` (`main.rs:45`) | the usage is one `&str` constant, and a constant cannot be formatted into it | ended by OB-60b: `usage()` builds the text from the three constants, and `--help` writes the same bytes as before, held by `help_is_64_with_the_same_usage` in `tests/it/serve.rs` |
| `crates/obeya/build.rs:264-275` | the kit's file list, copied (the knowledge map's row for the kit lists the copy). No check reads `build.rs`: the Rust checks' files are `crates/*/src/**` and, for some, `crates/obeya/tests/it/**`; none names `build.rs` | `build.rs` sits beside `src`, outside the globs | ended by OB-60b: the 31 checks that read `crates/*/src/**/*.rs` also read `crates/*/build.rs`, which adds 0 to each, so each stays at the count it had, and `build.rs` reads the list from the kit's `host/fun/kit/MANIFEST`, stopping the build on a line it cannot read |
| `crates/obeya/src/web.rs:634, 646, 956`; `crates/obeya/src/web/api.rs:59, 368, 527, 876, 1215, 1519, 1615` (the rc.2 re-grade) | the page API's refusal body: the keys `error`, `stale`, `version`, `limit`, `sign_in`, `planned` and `ask` written inline by each route as a `json!` literal, and `web/chat.rs:709-719` parsing its own reply back to read `error` again | each route wrote the body it needed as the page asked for it, before any type owned the refusal; the read-back is #415's half | ended by 1.1.0 (#427): one typed refusal reply beside `error()` in `web.rs` builds every refusal, and #415 (1.0.1) has `press_sent` take the sentence from it, no reparse |
| `crates/obeya/src/web/api.rs` 15, `crates/obeya/src/web/chat.rs` 12, `crates/obeya/src/web.rs` 3 (the rc.2 re-grade) | how a port's `Fail` becomes a page response: the 502 with `DOWN` written at 30 sites, and the refused mapping restated per route with arms of its own: `comment_refused` (`api.rs:1781-1790`) folds `TooLarge` into the 409, "That is not allowed now."; `press_refused` (`chat.rs:955-967`) leaves `TooLarge` at 502, "That press is not allowed now."; `releases_reply` (`api.rs:518-540`) answers `Conflict` with 409 and `stale`, `Missing` with 404 `NO_OBEYA`, `Invalid` with 400 and `Forbidden` with 403; and the filing refusal (`api.rs:1208-1215`) answers `Conflict`, `Invalid` and `Forbidden` all with 409 carrying `version` | each route answered its own failure first, and every port step wrote the policy again beside it | ended by 1.1.0 (#428): one `App::failed` beside `App::down` answers `Down`, `Unreadable` and the default `Refused`, and a handler keeps only the arms it means differently |
| `crates/port/src/store.rs:689` (the rc.2 re-grade) | the line as the page reads it: which `LineData` keys go out and what stays off, a choice's `action` and Obeya's own marks, is written in the port's hand-written `Serialize` for `Line`, so the page's line shape and the stored JSON share one type | OB-77a moved the store's ports, their answer types and the JSON readers into the port crate as one file, and the page's form was written inside the stored form's writer | ended by 1.1.0 (#429): a `PageLine` in `web/api.rs` holds the page's form, and the port's `Serialize` answers the stored form alone, both held byte for byte by the tests |
| `crates/obeya/src/fixture/model.rs:96, 248, 249, 258, 271` (the rc.2 re-grade) | the helper tools' result keys: the model's play reads `error`, `say` and the brief's `text` from an outcome by name, shapes that `tools.rs`'s `Outcome` and `turn.rs` write | the fixture played the model by the wire the tools answer, and each tool grew its result keys beside its own read | ended by 1.1.0 (#430): `tools.rs` answers a typed reading of an outcome, its refusal's sentence and its `say`, and beside `turn.rs` the brief's text, which the fixture calls naming no raw key |

**R2: what a port leaves out.**

- `obeya_store::Record` was `(i64, String, Value)`
  (`crates/store/src/lib.rs:54` at alpha.1). `untyped-fields` counted the alias, in the
  alpha.1 floor, but a field, alias or signature that carries a
  `Record` (`crates/obeya/src/debug.rs:21`, `crates/obeya/src/web/api.rs:1355`,
  `Person::records` in `crates/store/src/records.rs`) names no `Value`,
  so neither check counts it. Cause: the alias was named
  for the debug records (D17) before the check existed. Ended by
  OB-10d + OB-13c: `Record` is a struct, its time, its kind a
  `RecordKind` (`Given`, `Sent`, or a word this Obeya does not know,
  kept) and its data a `RecordData` (`Given` or `Sent`), none where the
  stored data does not read as its kind's, which the debug output says
  is unread. `Person::record` takes the `RecordData` and writes its
  kind's word and its fields as the records were always stored: a
  `given`'s `n`, `row` and `state`, a `sent`'s `n`, `press`, `answer`
  and `refused` (null where the refusal said no sentence), in that
  order. Held by `records_are_stored_as_they_always_were`
  (`tests/it/store.rs`). The stored JSON and the schema do not change.
- Randomness was called directly, with no port: `random` and `random_id`
  (`crates/obeya/src/lib.rs`) read `ring`'s system source for
  session ids. Cause: a session id must come from a secure source, and
  nothing so far needed a test to pin one. Ended by OB-61: the `Random`
  port (`crates/port/src/random.rs`, `fill` answering `random::Failed`)
  is answered by `ring`'s system source in the program
  (`crates/obeya/src/random.rs`, `random::System`), which `App` holds
  by default and hands to `Sessions::start` and to `random` and
  `random_id`. A test hands `App::with_random` a fake that pins a
  session id, and one that fails, which starts no session
  (`tests/it/random.rs`). Since OB-62a the two helpers are
  `random::bytes` and `random::id` (R5, below).
- `crates/port/src/origin.rs` parsed an origin (`authority`,
  `host`) in the port crate, a URL's form in Obeya's terms' crate.
  Cause: the config's check (`crates/obeya/src/config.rs:13`) and
  industry's adapter (`crates/adapters/src/industry/http.rs:67`) must
  read an origin the same way, and the port was the one crate both
  reach. Ended by OB-61: it is `crates/adapters/src/origin.rs`, which
  industry's adapter reads as `crate::origin` and the config's check as
  `obeya_adapters::origin`, so the port holds no parsing.
  `program-adapters-crate` lets that one path through, as an origin's
  reading is no adapter; any other name of the crate in the program
  but the composer, the fixture and the face is still counted.

**R5: deep modules.**

- What lib.rs still held. `crates/obeya/src/lib.rs` kept helpers of three
  kinds: `same`, a secret's compare; `random` and `random_id`, on the
  `Random` port since OB-61; and `escape`, HTML text. It also re-exported
  six items of the private `secrets` module for `main.rs` and `tests/it`.
  Cause: O7.2f and O7.2g moved the secrets and the clock and left these.
  Ended by OB-62a: `same` is `secrets::same`, `escape` is `web::escape`
  (the escape went with the pages at the 2.0 alpha page rip-out),
  the random helpers are `random::bytes` and `random::id` beside
  `random::System`, and `secrets` is public, so `main.rs` and `tests/it`
  name `obeya::secrets::*`. lib.rs holds module lines alone, no helper
  and no re-export: the face's two lines went with OB-19 (branch
  ob-19), which folded the e2e face into the crates. tehas-e2e named
  none of what moved (`tests/it/e2e_seam.rs`).
- `crates/obeya/src/fixture.rs` is 5323 lines in one file. Cause: it is
  one sample world for the oracle and the tests, and O2.1 typed it to
  the ports without splitting it. Ended by OB-62b, on the PM ruling of
  2026-11-28: the fixture is a module, `crates/obeya/src/fixture/`,
  six parts and a root, split by what it holds: `data.rs` the world's
  tickets and their data and words, `sent.rs` the views and the presses
  as industry's answers are written, `releases.rs` the releases,
  `state.rs` the world's state and the presses it takes, `world.rs` the
  world, its reset and industry's port, and `model.rs` the model's
  canned answers with the seeding of the chats and the sample memory.
  `mod.rs` holds the timings and re-exports, so every path used before
  compiles unchanged (move-only: no name, signature or behaviour
  changed, only visibility widened inside the module, `pub(super)`).
  The golden pins of OB-104 are untouched. Completed by OB-7D: the
  parts name each other with named imports, one way only (`sent` reads
  no sibling, `data` reads `sent`, `state` reads `sent` and `data`,
  `world` reads the three), and each part keeps private all that no
  sibling names. The `model` and `world` cycle is the one that stands,
  written in the Departures (R5) table above. #456 (1.1.0) split two
  of the six by the answer they hold, not by kind: `sent.rs` is
  `sent/`, one file per answer as `answers/` is one file per answer it
  reads (the ticket view and its progress, the list, the board, the
  releases and their plan, the presses and the close, the flow, the
  console, the skills, the person, the report, the refusals, with
  `StateOf` at the root), and `state.rs` is `state/`, the state's
  `impl` blocks by the answer they serve (the view, the list, the
  board, the releases and their plan) beside the state itself. The
  modules are private and re-export their items, so every `sent::`
  and `state::` name is as before and no caller changed; the split
  moves code, not behaviour (the golden pins again untouched).

**R6: failures the fakes cannot play.** Ended by OB-63: the fakes play
both failures.

- `FakeIndustry::hints_answer` (`crates/obeya/tests/it/common.rs`) makes
  the stream answer a `Down` of the test's choosing, every time it is
  asked. `industrys_stream_that_ends_the_session_tells_the_page_to_sign_in`
  (`tests/it/web.rs`) drives `Down::SignIn` through the app: the page
  hears `signed_out`, and its stream ends.
- `MemoryPlay::Refused` plays `memory::Fail::Refused` on every call.
  `memory_that_refuses_is_said_so_never_nothing_found`
  (`tests/it/memory.rs`) holds that a page search answers 503 and
  "Search cannot be read just now.", never nothing found, and that the
  helper is told memory cannot be searched.

The two plays showed two failures that were not said right. Both were
open, and no test pinned what they did. Decided by work-69 as chief,
2026-11-25, for the owner's review. OB-68 ended the first, and OB-69 the
second.

- Ended by OB-68, decided by work-69 as chief, 2026-11-25, for the
  owner's review: industry's stream out of reach is told to the page. In
  industry's stream, kept up by the industry adapter (`industry::link`,
  OB-77g; the shell's `upstream`, `crates/obeya/src/web/chat/upstream.rs`, consumes
  it), `Down::Unreachable` and `Down::Unheard` still wait and ask again,
  the wait doubling to 30 seconds, and the person's pages hear
  `News::Reach` (kind `reach`) with
  "Live updates cannot be reached; trying again." before the first wait, or
  once an ask of the stream has gone unanswered for `HANG` (4 seconds),
  and with "" once the stream has stayed open for `STEADY` (10 seconds,
  when the waits also begin again, so a stream that opens and drops at
  once is not told as back and is asked again after the waits): once on each
  change, never on a retry (`App::reach`, `crates/obeya/src/web.rs`).
  "Back" is told only then, never as `upstream` ends, as nothing has
  reached industry. Since F1 (#370), each ask of the stream, the first
  and every one after a wait, is made as the person's live session at
  that moment: the adapter asks the shell's `Asking`
  (`crates/obeya/src/web/chat/upstream.rs`) just before it, which gives that
  person's live session and no one else's, and only while a page of the
  person listens. When industry says a session is over, on an ask or
  during an open, that session alone ends (`refused`): the stream is
  asked again as another live session of the person, and ends signed out
  only when none is left. An end is decided in one hold of
  the reach lock (`App::upstream`, `crates/obeya/src/web.rs`), the lock
  `App::listen` takes to let a page listen and to start its upstream, so
  a page either listens by then and is counted, or comes after the hold
  and starts the next. In that hold, with a page that listens, an end
  that found no page (idle) starts again, and so does one that found
  nobody signed in when it looks again and finds a live session of that
  login, never the fixture's; either keeps its key and the state, and
  tells no page anything. Otherwise its key goes before any page is told.
  One that ends for good, signed out or no longer a reader, drops the
  state, so a page opened later is told nothing of it; one that ends
  idle, with no page open, keeps it as it stands.
  Signed out, the pages are told so once, in that hold, and only when the
  look found no live session (the fixture's are told as before); a
  signed-out end that found one, with no page listening, tells nobody; no
  longer a
  reader, the end wakes the person's streams on the factory once with
  `News::Refused`, an internal kind that is never written, and each ends
  at once; the standing is forgotten for every session of the person
  (`Sessions::forget_standing_of`), so each page asks industry again on
  its next connect, is refused there and drops the reason, and no upstream
  starts again. Each hello takes the page's standing note away, as the
  state is told again right after it while industry is out of reach, so a
  page whose stream ended and came back never keeps a stale note. The state is kept by factory and person
  once the stream has been out of reach, and a page opened since is told
  it right after its hello (`App::listen`, under the same lock as the
  telling), so a second window, or a page that reconnected and missed the
  change, shows the truth. The page shows the note a refused stream
  shows, the toast, with the reason, as a standing note: a passing note
  shows over it and gives way to it again when it ends, and "" takes
  away only the standing note, never a passing one. A page whose own
  stream is refused, as once the person may no longer read the factory,
  drops the reason with it and shows the refusal. A page whose stream
  missed events is told how the reach stands now. Each change is logged
  once, with no person in the line. A stream that goes
  silent with no word, as a connection a router drops, ends by TCP
  keepalive on industry's connections (`crates/adapters/src/industry/http.rs`)
  and is then asked again and told as above; a stream open and quiet with
  its connection alive is not told, as industry's stream has no
  heartbeat to read. The tests:
  `industrys_stream_out_of_reach_tells_the_page_once_and_again_once_back`,
  `industrys_stream_that_opens_and_drops_is_not_told_as_back`,
  `a_page_that_lagged_is_told_how_industrys_stream_stands`,
  `industrys_stream_unheard_tells_the_page_as_out_of_reach`,
  `industrys_stream_unanswered_tells_the_page_once_the_hang_has_passed`,
  `industrys_stream_given_up_after_an_outage_takes_the_reason_away`,
  `an_upstream_that_ends_never_tells_the_page_it_is_back`,
  `a_person_no_longer_a_reader_is_refused_on_every_session_and_industry_is_not_asked_again` and
  `a_page_opened_after_industrys_stream_went_out_of_reach_is_told_after_its_hello`
  (`tests/it/web.rs`); the fixture plays it with `{"lost": ms}`, and the
  oracle's "industry's stream out of reach shows the page is not live,
  until it is back" runs on the prototype: the note within the first
  wait, a passing note over it and the reason again after, and its end,
  which it waits for up to `REACH.out` plus `DEADLINE`
  (`plugin/room/prototype/oracle/scenarios.js`).
  OB-98 closed a gap the review of OB-68 found: a stream that was steady
  and then opened and dropped at once, again and again, was never told,
  as each ask opened it. A connection now counts as steady only once it
  has stayed open for `STEADY`; a hint heard on it does not count, as
  industry sends the queue as each connection opens. Connections that
  each drop before `STEADY`, one after another, are told as out of reach
  once `HANG` has passed since the first dropped, during the wait before
  the next ask, as an unanswered ask is; a single one followed by a
  steady one is not told. The time open counts from the moment the
  steady time starts, after the read as the stream opens, and the steady
  time is checked before a drop, so a slow read cannot make one
  connection steady to the run and short to "back". The decision is
  `decide::reach::Drops` (`crates/core/src/decide/reach.rs`, its tests in
  `tests/it/decide/reach.rs`), with the times and both constants passed
  in by the stream's keeper in the industry adapter
  (`crates/adapters/src/industry/link.rs`, since OB-77g; by `upstream`
  before it). The tests through the app:
  `industrys_stream_that_was_steady_and_then_opens_and_drops_is_told`,
  `one_drop_of_industrys_stream_then_a_steady_one_is_not_told` and
  `industrys_stream_that_opens_and_drops_after_a_slow_read_is_told`
  (`tests/it/web.rs`). The fixture plays it with `{"lost": ms, "flap":
  true}` (`the_stream_lost_sample_refuses_and_its_flapping_variant_drops_at_once`,
  `tests/it/fixture.rs`). Nothing on the page differs from the sample
  above, so the oracle has no scenario of its own for it.
- Removing a chat and clearing the history changed the store before
  memory, so a memory refusal left them half done. `remove`
  (`crates/obeya/src/web/api.rs`) removed the chat from the store
  (`Store::remove_chat`), then asked memory, and on a failure answered
  500 with the chat already gone and no `ChatRemoved` sent; `clear` (the
  same file) cleared the store, then memory, the same way. With
  `VipuneMemory` the lines might still be found by meaning, against hard
  rule 3. Cause: the store came first
  when memory could not fail by name (before O6.12). Ended by OB-69,
  decided by work-69 as chief, 2026-11-25, for the owner's review: memory
  first, then the store (the rule under "7. The person's memory" above).
  Held by
  `memory_that_refuses_a_removal_leaves_the_chat_and_a_retry_removes_it`,
  `a_store_that_fails_a_removal_after_memory_says_the_lines_are_gone`,
  `memory_that_refuses_the_clearing_leaves_the_history_and_a_retry_clears_it`
  and `a_store_that_fails_the_clearing_after_memory_says_the_lines_are_gone`
  (`tests/it/memory.rs`), over `MemoryPlay::Refused` and the new
  `StorePlay::Removal`.

**R7: the tests' own seams.**

- Ended by OB-64 for the routes: `obeya-routes.js` asks for the factory
  of the page it is given. The page hands it its document once, at the
  start (`onPage(d)`, `obeya-routes.js:36`, called at
  `obeya-page.js:46`, which takes the shell back from it), and `at`
  (`:38`) reads that factory, not `globalThis.document`. So
  `test/routes.test.mjs` and `test/bodies.test.mjs` hand it a shell
  with `onPage`, and their bare `document` stubs are gone.
- One page test still sets a bare `document` on `globalThis` before it
  imports the module: `crates/obeya/assets/test/data.test.mjs:8`.
  Cause, measured again by OB-64: it is not `obeya-data.render.js` that
  reads `document` when it loads, but the tehas kit's Solid
  (`kit/vendor/solid.js`, vendored from tehas), whose `html` template
  calls `document.createTreeWalker(document, 129)` when the module is
  imported. Every module that imports the kit (`kit/feed.js`,
  `kit/stream.js`, `kit/state.js`, so `obeya-page.state.js` and
  `obeya-data.render.js`) needs a document to load. Obeya does not
  change the kit (hard rule 2). End: the kit's template reads the
  document on first use; the change is tehas-factory's to make in its
  kit, tracked as tehas-factory #3523 (open); then the stub goes.
- Ended by OB-64 for the gateway: `privacy.rs`'s checks read the bytes
  each round sends from a stand-in gateway server, as the contract
  tests do (`sent`, `crates/obeya/tests/it/privacy.rs:16`, through
  `on_stand_in`, `crates/obeya/tests/it/gateway_port.rs:209`, which
  hands it the adapter as the model port). So `privacy.rs` names no
  gateway module and left `gateway-imports`' allowed list. And
  `tests-gateway-wire` counts `finish_reason`, `total_tokens` and an
  answer's `["choices"][0]` too, as the production check `gateway-wire`
  does. Both stay at 0.

#### Departures (std4: what it adds that the tree does not meet yet)

The repository followed std4 from the sync to the standard's stamp
2026-12-06.2 until 2.2.0, and these rows stand under std5 too. std4 is v3 with stronger proof (its coding standard §8,
repository conventions §5 and §7). The architecture test holds every
check under std4 as it did under v3, with no count moved; what std4
adds beyond the checks, the tree does not meet yet. Each row is a
departure until its issue meets it, at the latest by the release its
End column names.

| What std4 asks | Where it stands | Cause | End |
| --- | --- | --- | --- |
| Decisions with weight are made in proved Rust (repository §7, SHOULD), and review asks §5's proofs question on every pull request | The decisions with weight are in Rust already, in the core the program serves from, none in a page: what a person may send, spend and keep (`decide::limits`) and who is let in (`decide::standing`). Kani proves `may_send`, `may_call`, `may_keep` and `upload_end` in `decide::limits`, and `gate` in `decide::standing`; what remains is `heard` and the rest of decide. `docs/architecture-review.md` asks the proofs question now, in its §7 proofs row | the decisions moved into the core for R3, before the standard asked for proofs | Obeya 2.1 (#556) |
| The feature record (contracts C11 item 1; repository §2): `.tehas/features.toml`, one `[features.<name>]` table for each feature with its `state`, `default`, `added` and `description` | No record: Obeya turns `attachments` and `experimental` on and off from `config.json` (`src/config.rs`). C11 items 2 and 3, the registry and the `tehas-flags` library, are SHOULD until `tehas-flags` publishes its packages; item 1 is not | v3 asked for it too, and the sync to std4 wrote rows only for what std4 adds over v3, so it had no row | Obeya 2.1 (#558) |
| Decision records (repository §2): `docs/adr/`, one record for each decision, `NNNN-<slug>.md`, in the MADR 4.0 template | No `docs/adr/`: the decisions are in `docs/decisions.md` and in this document's rows | v3 asked for it too, and the sync to std4 wrote rows only for what std4 adds over v3, so it had no row | Obeya 2.1 (#558) |
| The architecture description in arc42's sections and order (repository §2.1): sections 1, 3, 5, 8, 9 and 10 required | This document keeps its own order (the oracle, the rules, the pieces, the order of work, the crates, the knowledge map with the departures in it, the contract, the fork values, the grades), and has no section 9 listing decision records | v3 asked for it too, and the sync to std4 wrote rows only for what std4 adds over v3, so it had no row | Obeya 2.1 (#558) |

#### Departures (std5: what it adds that the tree does not meet yet)

The repository follows std5 since 2.2.0. Since then the checks of R11, R12 and
R13 read the room (`plugin/room`), where they read the stubs of the old pages
before (tehas-app/tehas-annex-obeya#683). Each count is today's and may only
fall.

| What std5 asks | Where it stands | Cause | End |
| --- | --- | --- | --- |
| A page draws in its render files alone (R11, `kit-dom-outside-render`), and Solid is imported there alone (`kit-solid-import`) | 446 places in the room's modules draw by hand, and 25 modules import Solid, on 26 lines; the room has no render files | the room was built from the prototype before the rule | open (tehas-app/tehas-annex-obeya#696): a module's drawing moves into a file `*.render.ts` when the module is next reworked |
| No raw HTML in a page (R11, `kit-raw-html`) | 14 places: constant drawings, a button's own content put back, and Markdown by `md()`, which escapes each character first | as above | open (tehas-app/tehas-annex-obeya#696), with the row above |
| Every model is a module of its own (R13) | two modules are pure and held as such, `text.ts` and `md.ts`, each with its property tests; pure functions in the other modules have example tests | as above | open (tehas-app/tehas-annex-obeya#696): a module that becomes pure joins the three checks |
| Property tests run with a larger number in the release's gate (R13; repository §7) | they run from a fixed seed, with the same number everywhere: 3000 texts for `md()`, 100 cases for the others | they are new with this move, and the gate runs the pull request's checks | open (tehas-app/tehas-annex-obeya#696) |
| An OpenAPI document of the routes and an AsyncAPI one of the events, `api/openapi.yaml` and `api/asyncapi.yaml` (contracts, C2) | neither: the routes stand in this document and in the spec | the room reads them, and it is in the same package; industry's workshop reads one, `GET /bridge/<f>.json`, whose form this document holds | open (tehas-app/tehas-annex-obeya#696) |
| A refusal is `application/problem+json` (contracts, C7) | `{"error": ...}`, at times with `notice` or `ask` beside it, as `application/json` | the form is older than the rule, and the room reads it | open (tehas-app/tehas-annex-obeya#696) |
| The package's form (the plugin standard, 11a): files named for the repository, one top folder with `VERSION`, `COMMIT` and `LICENSE`, the program in `bin/` | the older form, named for the program and flat, with the licence texts in the room's `dist/licences/` | industry reads the new form from v2.3.0 on; an earlier one looks for the files by the program's name, finds no declaration and cannot say in plain words why it refuses | the first release that needs industry 2.3 for a reason of its own (tehas-app/tehas-annex-obeya#696) |

### Found on the way

Not refactoring: each changes what happens, so each is the owner's call
before a step takes it.

| Where | What |
| --- | --- |
| `say`, `src/web/api/chats.rs` | Done in 0.6.4 (#62): a failed write of the message use stops the message, so the message limit fails closed, as the token count does. At the fork `let _ = p.used("message", 1, now)` dropped the failure (`src/web/api.rs:777`). |
| `crates/adapters/src/industry/read.rs` `hint_of` | Done in #316 (A6, OB-46): a `refill` whose data does not read is no hint, and Obeya never refreshes for a release it guessed; a factory event without its envelope is no hint either. A `ticket` event whose data does not read still re-reads the list, as `Hint::Tickets`: the event said something changed, and a list left to stand is the older lie, while Obeya claims no ticket number it could not read (the beta boss's F7 of 2026-11-26). |
| The two `Lagged` arms of `live`, `src/web/api.rs` | Events the page's stream lags behind on are skipped, and the page is not told. |
| the `draft` column read in `crates/store/src/chats.rs` (`chat_of`), and `LineData::of` in `crates/port/src/store.rs` (`LineData::of` moved from `lines.rs`, and the types from the crate root, to the port in OB-77a; both were in `lib.rs` before OB-16b); at the fork `src/store.rs:416-549,572,594-596` | At the fork database errors became empty answers; since O6.13 and O6.13d the store's reads answer `StoreFail` instead (the `Store` port's row). Still, until OB-73: an unparsable draft becomes none (the `draft` read in `chats.rs`): unreadable is guessed. Done in OB-73 (#356): `chat_of` keeps a draft that does not parse as stored, as the port's `StoredDraft::Unreadable`, and the chat's view says it is unreadable; `Chat::draft` answers none for it to the code that uses a draft. Line data that is not a JSON object read as empty data (`LineData::of`, then in `lines.rs`) until OB-11, which keeps it as damaged and flags it unread. O3 kept this as it was. Since O3 a line's data that is JSON but does not read as `LineData` is kept whole and unread (sent to the page and written back as stored, its fields read as absent, a field set on it wins over the stored key, and a frozen request is not kept on such a line), and a draft that does not read as `Draft` is none (until OB-73, which keeps it and reads it unreadable). |
| `src/web/api.rs` `search` | Since O6.13b `search_messages` answers None when the store or the search by words fails, and the helper is told the chats cannot be searched. A search by meaning that fails leaves out only the related hits, and the server logs it. Since O6.13c the page API answers a failed search with a named failure (503, "Search cannot be read just now."), and the page shows that one line in place of the hits, in the search box and in the list of a search, never nothing found. Tests hold a failure and a truly empty search apart at the tool answer, the page API and the page's model. |
| `live`, `src/web/api.rs` | Done in 0.6.4 (#62): a page's live stream ends once Obeya is told the person may no longer read the factory. At the fork (`src/web/api.rs:1592-1650`) it kept the factory's broadcast for up to ten minutes after the person lost read access, checking only that the session lived. |
| at the fork `src/web/chat.rs:346-352`, `src/store.rs:505-539` | Done in 0.6.4 (#62, D21): a shared command keeps no chat, so it no longer carries its author's chat id to other people, and clearing history leaves nothing of it. |
| `answers::Serves` (then `crates/core/src/answers.rs:79-81`; now `crates/core/src/answers/ticket.rs`), `src/web/api.rs:103` at the fork | `/obeya/serves` (industry 2.1's `/annex/obeya/serves`) is typed and in the samples but never called; `/api/me` has no page caller. |
| `crates/core/src/answers.rs:32,127,361,493,1155` (at the time) | Found by the O1 grade (R4): `preview`, `roll` and `pending` parsed with `lenient`, so a field that did not parse became none instead of being refused; a console piece's `size` too. Done in #316 (beta.3, A6, OB-46): the `lenient` readers are gone and each of the four is read with `present`, must be there and read, or the whole answer is unreadable. A `roll` that reads but does not hang together is still left out by `Verbatim::plain_presses`, which is Obeya's own reading, not a silent guess. |
| at the fork `src/turn.rs:276-284`, `src/tools.rs:547-557`, `src/tools.rs:784-795`, `src/web.rs:762-775` | Four readers use a 2xx answer of `ticket/<n>` without checking it reads as a view: unreadable is read by key. O4 keeps them through `answers::Ticket` (D19). |
| The `AsCame` arm of `press_sent`, `src/web/chat/presses.rs` | A press other than a reply goes to industry as it came, with any other keys and values. O4 keeps it through `asks::Press::AsCame`. Since AP (D26) an answer no longer does: it goes as `asks::Press::Answer`, `{issue, choice, by}`, its word read from the ticket's question. Since DRY-R6b a reply goes as `asks::Press::Reply`, the person's words alone, and the adapter writes its body (`{kind, text}`, the same bytes as before); the other presses still go as they came. |
| `MoveBody`, `src/web/requests.rs` (since OB-10a; `src/web/api.rs:277-284` before) | A move's `pin` is checked only as an object and sent on; industry refuses an off-shape one in its words. O4 keeps it through `asks::AsCame`. |
| `ApplyBody`, `src/web/requests.rs` (since OB-10a; `src/web/api.rs:243-244` before) | Apply sends the page's `basis` as it came, text or not. O4 keeps it through `asks::AsCame`. |
| The `Action::Move` arm of `choose`, `src/web/chat/presses.rs` | The chat's move sends the stored offer's `pin` and `to` unchecked, and takes a 2xx not of the move's shape as moved. O4 keeps both. |
| `status`, `crates/obeya/src/web/chat.rs` until the split (now `crates/obeya/src/web/chat/commands.rs`) | Ended by OB-59 (A10, decided by the owner, 2026-11-25; hard rule 4). Until then the status line read the releases board from industry's body whatever its status, through `Refusal::reads_as`, and `Refusal` carried industry's raw status and body. Now only a yes is read as a board, and a refusal is said as "could not be read just now". `Refusal` keeps its `Why` and industry's sentence alone (`crates/core/src/outcomes.rs`); the millwright's ask in a comment's 409 is read from the answer's bytes in `crates/adapters/src/industry/read.rs` `comment`, and a turn logs a refused plugin skills read by its `Why`. |
| `serve_fixture`, `src/main.rs`; `App::bridge`, `src/web.rs` | `serve --fixture` builds its `App` with no Obeya key (`App::new(.., None)`), so the bridge refuses everyone with 401, whatever header they send. It is not new with DRY-R1 (#190): #190 added `with_bridge_header` and called it in `serve_real` alone (`main.rs`), but the bridge answered `None => false` before #190 and at the fork too. The fixture has no bridge to show, and no test or scenario reads it. Giving the fixture a key would change what it serves. |
| `assets/obeya-acts.render.js` `chatCall` | A press about the chat in view (a line's press, a choice, the draft split, filed or kept) takes a request that could not be made as answered: no word is shown and the chat is not read again, while a refusal or a server that is down says why. O8.5a kept it, reading the answer's status 0; O8.5b keeps it without the status, through the why `unanswered` that obeya-answers.js gives a request that could not be made. Whether it should say why instead is the owner's call. |

### Found by the O1 grade

Breaks the graders found that the map above did not list:

- **R8:** the core reads industry's answer types. At the grade, `decide.rs`
  used `crate::answers` (`read`, `ReleasesAnswer`, `Pin`, `Tickets`,
  `Preview`, `Pending`, `Skills`) at 225, 237, 269, 270, 361, 1194, 1201,
  2008 and 2025 (9). Since O6.11 the core reads no `read` and no `Value`,
  and 5 lines are left for O7, one `use` line in each module that needs
  them: `decide/tickets.rs:10` (`Preview`, `Tickets`),
  `decide/releases.rs:6` (`Pin`, `ReleasesAnswer`), `decide/console.rs:5`
  (`Console`) and `decide/skills.rs:3` (`Skill`, `Skills`), which
  `core-inward` counts (4), and `decide/closing.rs:4` (`asks::Close`,
  `CloseReason`), which it does not, since `asks` names requests in
  Obeya's terms. The design counted 6 before O6.8 took `Pending` off
  presses. Closed by O7.4: the answer types are in the core's own crate,
  `obeya-core`, which Cargo keeps from the rest of Obeya, and
  `core-inward` holds the paths inside it at 0 ("Crates").
- **R4:** the `lenient` fields in `answers`, under "Found on the way".
  Closed by #316 (beta.3, A6 and OB-46): the `lenient` readers are gone,
  each of the four fields is read `present`, and `hint_of` is strict,
  each site with a test that an off-shape field gives unreadable, not
  the default.

### Owners to settle

The readers named different owners for the same knowledge. Proposed:
industry's word sets (state, slot, stage, hint kinds) as enums in
`answers.rs` (settled by O6.14a for the state kinds and the slots: their
owners are `decide::state` and `decide::releases`, since the core may not
use `answers.rs`, R8); a line's data shapes (status, choices, edit, queued,
pressed) in a typed `Line` in `store.rs`; the live event kinds as an
enum in `live.rs` (`News`, O8.7); the fixture's constants in `fixture.rs`; `rfc3339` in
a time helper, not the bridge.

## Contract

What v1.0.0 freezes. The plan states it under "Contracts that do not
move", in its section "What must keep passing", and this is that list
as it stands there:

> The `/obeya/*` routes Obeya calls are industry's; this work changes
> how Obeya calls them inside, never what it sends or expects. The same
> for the gateway's wire, `config.json`, the `tehas-obeya serve` command
> line and exit codes, the bridge fragment and the stores' schema. If a
> step seems to need one of these to change, stop and ask the owner.

So eight things are frozen, each written out in its section below, with
where the code and the tests hold it. The final grade at 03641eb found
two more terms that Obeya keeps and neither the plan's list nor these
eight named: industry's
sign-in hand-off and the page addresses. The release assets, which
industry's installer reads, are a third such term, named since the
grade. They are frozen too, eleven in all:

| Frozen | Section below | Held by |
| --- | --- | --- |
| Industry's `/annex/obeya/*` routes: what Obeya sends and what it expects | Industry's `/annex/obeya/*` routes, as Obeya calls them | `crates/adapters/src/industry/http.rs`, `crates/core/src/asks.rs`, `crates/core/src/answers/`; the samples in `tests/industry-samples/`, read by `tests/it/industry_samples.rs` |
| The gateway's wire | The gateway's wire | `crates/adapters/src/gateway.rs`, the tools in `src/tools.rs`; the samples in `tests/gateway-samples/`, read by `tests/it/gateway_samples.rs` and `tests/it/gateway_port.rs`; the gateway's answers, recorded by industry, in `tests/gateway-answers/`, read by `tests/it/gateway_port.rs` |
| `config.json` | `config.json` | `src/config.rs`; `tests/it/config.rs` on industry's sample |
| The `tehas-obeya serve` command line and exit codes | The `tehas-obeya serve` command line and exit codes | `src/main.rs`; `tests/it/serve.rs`: 64 (`bad_arguments_are_64`), 78 for a setting or secret (`every_missing_setting_is_named_and_is_78`, `a_secret_readable_by_others_is_refused_without_its_value`) and for a newer store (`a_store_a_newer_obeya_wrote_is_78`), 1 (`a_failure_that_is_not_a_setting_is_1`), and how a serve ends (`a_serve_runs_until_it_is_stopped_and_a_stop_by_sigterm_is_0`, `an_open_live_stream_does_not_delay_the_stop`, `a_request_open_at_the_stop_is_answered_before_the_exit`, `a_stop_while_it_starts_is_0`, with stuck work `a_stop_with_its_work_stuck_is_0_within_10_s`, `a_stop_with_its_only_worker_stuck_is_0_within_10_s` and `a_full_stderr_does_not_hold_up_a_stuck_stop`, and in process `a_request_still_open_at_the_grace_is_cut_and_the_serve_returns` and `the_stop_lets_a_turn_finish_within_the_grace_and_no_longer` (`tests/it/robust.rs`)) |
| The bridge fragment | The bridge fragment | `crates/core/src/bridge.rs`, the route in `src/web.rs`; `tests/industry-samples/fragment.json`, read by `tests/it/industry_samples.rs` |
| The stores' schema | The stores' schema | `crates/store/src/` (the tables and their steps in `lib.rs` and `shared.rs`), the stored JSON's types in `crates/port/src/store.rs` since #337; `tests/it/store.rs` |
| The library paths tehas-e2e reads Obeya through | The library paths tehas-e2e reads | `obeya-core` (`answers/`, `decide/`, `outcomes.rs`), `obeya-port` (`lib.rs` for `Secret`, `industry.rs`), `obeya-adapters` (`industry/`), the owning crates; `tests/it/e2e_seam.rs` pins them |
| `GET /health` | `GET /health` | the route in `App::handle`, `src/web.rs`; `health_and_plain_answers` (`tests/it/web.rs`) and `nothing_obeya_answers_may_be_framed` (`tests/it/robust.rs`) |
| Industry's sign-in hand-off, `<landing>/auth/frame` and its message | Industry's sign-in hand-off | `POST /api/session` in `src/web/api.rs`, which trades the message's `code` at industry's `/annex/obeya/take`; `sign_in_keeps_a_host_only_cookie` and `a_bad_code_or_verifier_is_sign_in_again` (`tests/it/web.rs`). The page that opened the pop-up went with the 2.0 alpha page rip-out |
| The page addresses `/f/<f>/`, `/f/<f>/c/<cid>`, `/f/<f>/t/<n>` | The page addresses | frozen through 1.x and not a frozen term of 2.0, which removed them (`docs/stability.md`, "Removed in 2.0"): since the 2.0 alpha page rip-out, Obeya answers Not found at each (`App::handle`, `src/web.rs`; `health_and_plain_answers`, `tests/it/web.rs`); `/f/<f>/` is no longer a link Obeya sends: the bridge fragment's menu has been empty since 2.0.0-rc.2, and the address lives on in `page_base` (`crates/core/src/decide/refs.rs`), industry's contract, for the menu item that returns when industry's shell frames Obeya's embedded UI plugin (tehas-app/tehas-annex-obeya#592) |
| The release assets: `tehas-obeya-TAG-linux-ARCH.tar.gz` holding `tehas-obeya` and, from 2.0.0-rc.3, the room plugin under `plugin/room/`, with its `.sha256` and its `.minisig` signature, and once per release the signed requires file `tehas-obeya-TAG-requires.json` with its `.minisig` | The release assets | `scripts/pack-release.sh`, `scripts/sign-release.sh`; the names, the hash and the trusted comment held by `scripts/pack-release_test.sh`, run by the gate and by the release workflow |

A chat line (D31) and an answer by a plugin (D34) are written below too:
rules for what a later Obeya or a plugin may add, decided since the
plan. Each frozen term is frozen in the form it has at v0.6.3, the
fork. "First in" is the first release that had it, from the tags. A
change to any of these is the owner's, and goes in parallel steps (R9).
The plan, `docs/plans/2026-11-21-coding-standard-v2.md`, says more
about how the work keeps them, under "What must keep passing" and step
O1.

This section stays the one owner of what each term is. Whether a term
holds for 2.0 as it stands, and what 2.0 removed, is in
`docs/stability.md`, with the 1.0 statement kept below it as history.

### Industry's `/annex/obeya/*` routes, as Obeya calls them

Every call carries `x-industry-annex: obeya` (the annex calling),
`x-industry-annex-key` (Obeya's key) and, as a person,
`x-industry-session`; `Host` is the landing's authority; bodies are
JSON. Industry 2.1 serves these routes under its annex door,
`/annex/obeya/`, and nowhere else, with the key in that header alone
(tehas-industry #2263); Obeya moved to them in one change, with no
alias, and 2.0's prefix `/obeya/`, header `x-industry-obeya` and variable
`INDUSTRY_OBEYA_KEY` are used nowhere since. The "First in" column names
the release that first had each route, under either prefix. Industry's answers are those `crates/core/src/answers/` types, as recorded
in `tests/industry-samples/`. Obeya reads 401 as
"sign in" and a 403 with `NOT_READER` as "cannot read this factory",
and matches the sentences `KEY_REFUSED`, `NOT_READER` and
`NO_RELEASES`. Every answer, refusals included, and the stream's
opening answer say the API versions industry serves in
`x-industry-apis`, `obeya=2.0,view-list=2.0,a2ui=2.0,gateway=2.0`; one
that does not fit `NEEDS`, does not read or is not there makes the
answer unreadable and the stream out of reach, logged once per value
(`HttpIndustry::fit`, since #443). The samples are copied again as industry moves, with
`refresh.sh --at <commit>`, and their `MANIFEST` names the commit: last
at the merge of tehas-industry #2503, the change where industry writes
`industry_apis` into `config.json`; `refresh.sh` also copies industry's
record of each served API version beside them, into `api-versions/`,
and `MANIFEST` hashes those too. Earlier
at industry 4047d9e0 (its #1871, by OB-125, #325), whose only change to
them was a made-up login in place of a real one; before it at industry
e19c62cb (#1731), and at 931237ec (#1780) for
`ticket.changes-unread.json`, a ticket view whose pull requests industry could not read
(`changes_unread`: Obeya says they cannot be read, never that there are none),
and at 57de3bf2 (#1781) for `tickets.left-out.json` and
`releases.left-out.json`, answers that list the tickets the sync could not
read in `left_out` (OB-66; every other sample the same blob); since e305947 `events.envelopes.sse` has industry 2.0's
event envelopes (industry #1646). Obeya passes each envelope on to the
page as it came (D30), and tests that the kit's `raise` accepts every
one.

| Method | Route | What Obeya sends | First in |
| --- | --- | --- | --- |
| POST | `/annex/obeya/take` | `{code, verifier}` | v0.1.0 |
| GET | `/annex/obeya/who`, `/annex/obeya/who?factory=<f>` | | v0.1.0 |
| POST | `/annex/obeya/signout` | `{}` | v0.1.0 |
| GET | `/annex/obeya/f/<f>/events` | the stream: `event:` and `data:` lines; kinds `queue`, `tickets`, `releases`, `ticket`, `chat`, `refill`, `signed_out` | v0.1.0 |
| GET | `/annex/obeya/f/<f>/events`, the factory's events | on the same stream, industry 2.0's nine event envelopes, each under its name, its data one line of a JSON object: `cycle.started`, `cycle.parked`, `question.asked`, `cycle.ended`, `change.offered`, `factory.limit-changed`, `ticket.acted`, `ticket.closed`, `change.merged`. Obeya passes one on to the person's pages as it came and passes over any other (`answers::FACTORY_EVENTS`, `industry::read::hint_of`, D30) | not yet released: on this branch since O8.9 (ce29a30), recorded in the samples at industry e305947 (a47431b, #143); first in v1.0.0 |
| GET | `/annex/obeya/f/<f>/tickets` | | v0.1.0 |
| GET | `/annex/obeya/f/<f>/releases` | | v0.1.0 |
| POST | `/annex/obeya/f/<f>/releases/plan` | `{}` | v0.1.0 |
| POST | `/annex/obeya/f/<f>/releases/apply` | `{basis}` | v0.1.0 |
| POST | `/annex/obeya/f/<f>/releases/move` | `{pin: {issue} or {epic}, to: current, next or backlog, at?, basis?}` | v0.1.0 |
| POST | `/annex/obeya/f/<f>/releases/prepare`, `/releases/release` | `{kind: minor or patch}` | v0.6.0 |
| GET | `/annex/obeya/f/<f>/ticket/<n>` | | v0.1.0 |
| GET | `/annex/obeya/f/<f>/ticket/<n>/session[?offset=<o>]` | | v0.6.0 |
| GET | `/annex/obeya/f/<f>/ticket/<n>/debug` | only with `obeya.experimental` in its `config.json` | v0.6.2 |
| POST | `/annex/obeya/f/<f>/ticket/<n>/act` | a press `{kind, ...}`; a close `{kind: close, reason, of?, note?}` (v0.6.2); an answer `{issue, choice, by}`, in place of `{kind: answer, choice: <label>}`, industry 2.0's answer press (AP, D26, the owner's change) | v0.1.0 |
| POST | `/annex/obeya/f/<f>/ticket/<n>/text` | `{append}` | v0.1.5 |
| POST | `/annex/obeya/f/<f>/ticket/<n>/change` | `{title, body}` | v0.6.0 |
| POST | `/annex/obeya/f/<f>/ticket/<n>/comment` | `{text, answers_ask, key?}`; `key` from a chat's removal and from a comment whose page names its press (D54) | v0.1.0 |
| POST | `/annex/obeya/f/<f>/file` | `{draft, kind, title, body, epic?, subs?}` | v0.1.0 |
| GET, POST | `/annex/obeya/f/<f>/report` | POST `{title, expected, instead, body}` | v0.6.2 |
| GET | `/annex/obeya/f/<f>/skills` | | v0.6.2 |

`/annex/obeya/serves` is in the samples but Obeya does not call it, so it is
not frozen here.

What a `/tickets` or `/releases` answer may carry, as Obeya 1.0 reads it
(OB-66; industry's contract, `docs/contract.md` at 57de3bf2, "What an
answer left out", lines 190-223, and "Reserved for a later 2.x release",
lines 538-590). All are add-only: absent reads as before.

| Field | On | Sent by | Obeya 1.0 |
| --- | --- | --- | --- |
| `left_out: [{issue, why}]` | the top of `/tickets` and `/releases` | industry 2.0 (#1781) | the board and every list of tickets say the numbers, each linked, with `why` (through `plain::sentence`) as its title; absent is none; a list or an entry that does not read makes the answer unreadable |
| `unread: true` | a `/tickets` row; a ticket of a unit, `slots[].units[].tickets[]`, in `/releases` | reserved, planned for 2.2 (#1780) | the ticket shows unreadable: who it is, none of its last-known state as current, and no stage change told (one across the gap goes untold, as above); absent is false; one that is not a boolean makes the answer unreadable |
| `unread: true` | `view.loose[]` and `view.epics[].parts[]` in `/queue` | reserved, planned for 2.2 | not read: Obeya does not call `/queue` |
| `changes_unread: true` | a `/tickets` row | reserved (#1780); 2.0 sends it on the ticket view | the pull requests read are kept, and the chat and the ticket view say the rest cannot be read (OB-80's sentence); absent is false; one that is not a boolean makes the answer unreadable |

The tests: `tests/it/left_out.rs` on industry's samples, and
`tests/it/row_flags.rs` on rows written from the reservation's example
row, since industry 2.0 sends neither flag on a row.

### The gateway's wire

First in v0.1.0. `POST <gateway_url>/<pool>/v1/chat/completions`, with
`Authorization: Bearer <INDUSTRY_GATEWAY_KEY_MILLWRIGHT>` and
`Content-Type: application/json`.

| Part | Fields |
| --- | --- |
| Request | `model`, `stream: false`, `max_tokens`, `temperature`, `messages`, `tools` (when there are any) |
| A message | `role` (system, user, assistant, tool), `content`, `tool_calls[{id, type: function, function: {name, arguments}}]`, `tool_call_id` |
| A tool | `{type: function, function: {name, description, parameters}}` |
| Answer | `choices[0].message.content`, `choices[0].message.tool_calls`, `choices[0].finish_reason` (stop, tool_calls), `usage.total_tokens` |
| Busy | 429 or 503 |

The tools Obeya offers, their names, descriptions and parameters, are
written by `tools.rs` and held byte for byte by the samples in
`tests/gateway-samples/`, recorded on v0.6.3. Two changes to the tool set
since: the stage filter of `list_tickets` offers `idea` first, the Idea
stage of D22 (the owner, 2026-11-22), and `propose_press` offers no
`refine` (D53). The answers and the busy statuses
are held by industry's recordings in `tests/gateway-answers/`, read
through `Gateway` by `tests/it/gateway_port.rs`.

### `config.json`

Written by industry; every table refuses unknown keys (the `deny_unknown_fields` structs of `src/config.rs`, `Config` to `Factory`, a departure from R4 under "The core's modules").

| Key | Type | First in |
| --- | --- | --- |
| `obeya.listen` | socket address | v0.1.0 |
| `obeya.url` | origin, no default port | v0.1.0 |
| `obeya.model`, `obeya.pool` | names | v0.1.0 |
| `obeya.limits.messages_per_10_minutes`, `obeya.limits.tokens_per_person_per_day` | numbers above 0 | v0.1.0 |
| `obeya.attachments` | bool, default false | v0.1.0 |
| `obeya.memory` | `local` (`vipune` refused in 1.0: Departures (R7); industry can already write it: tehas-industry #1936), default `local` | v0.1.0 |
| `obeya.experimental` | bool, default false; industry cannot write it yet (tehas-industry #1936) | v0.6.2 |
| `gateway_url` | http(s) URL | v0.1.0 |
| `workshop.url` | http URL with a host, and no user, query or fragment; an https URL is refused with 78 since v1.0.0-beta.5 (#362), as the industry client speaks no TLS (`problems`, `src/config.rs`; `an_https_workshop_url_is_refused`, `tests/it/config.rs`), a narrowing of the frozen term, accepted for 1.0.0 by tehas-a6's ruling of 2026-11-29T21:10Z | v0.1.0 |
| `workshop.landing` | origin, http or https | v0.1.0 |
| `industry_version` | any value, and it may be left out: a setting removed in 2.0, accepted and ignored through 2.x (owner rule), never read and never written back (`a_config_without_industry_version_starts`, `the_removed_settings_still_load_and_change_nothing`, `tests/it/config.rs`); until 2.0 a required string, `X.Y.Z`, `-beta.N` and `-rc.N` from v0.5.2, `-alpha.N` from v1.0.0, additively | v0.1.0 |
| `factories.<f>.dashboard` | a string or null, and it may be left out: a setting removed in 2.0, accepted and ignored through 2.x (owner rule), never read; until 2.0 an origin or null | v0.1.0 |
| `industry_apis` | a map of industry API names to `major.minor` versions, each as a string; a name Obeya does not know is kept. Required since v2.0.0-beta.1 (#443): a file without it is refused with 78 and the key named (`a_config_without_industry_apis_is_refused_and_named`, `tests/it/config.rs`), and `ready` stops with 78 for each API of `NEEDS` it does not serve as needed (`each_api_version_problem_at_start_is_named_and_is_78`, `tests/it/serve.rs`). Optional and unread from v2.0.0-alpha.2 (#561); making it required is a narrowing of the frozen term, taken on the 2.0 line before its first release candidate and recorded in `docs/stability.md` | v2.0.0-alpha.2 |

`industry_version` takes an industry alpha, `X.Y.Z-alpha.N`, from
v1.0.0 (decided by the owner, 2026-11-25). Without it Obeya 1.0 would
stop with 78 against an industry alpha, and its canary would wait for
industry's beta. It widens a frozen contract additively: every
`industry_version` an older Obeya took, this one takes too.
Since the 2.0 alpha page rip-out nothing in Obeya reads
`industry_version`, so its shape check left with it, and since it is
ignored through 2.x a file without it starts too; an unknown key is
still refused with 78 (`an_unknown_key_is_still_refused_with_78`). The three stage
words, `alpha`, `beta` and `rc`, still name Obeya's own releases, in
`scripts/release-version.sh`.

### The `tehas-obeya serve` command line and exit codes

| Part | Form | First in |
| --- | --- | --- |
| Serve | `tehas-obeya serve --config FILE --state DIR --secrets DIR` | v0.1.0 |
| The fixture | `serve --fixture --state DIR [--listen ADDR]` | v0.1.0 |
| The fixture on a real model | `[--gateway URL --pool NAME --model ID --secrets DIR]`; `--live`, the fixture reading the pages live, went with the pages in v2.0.0-alpha.1 and is a bad argument since (64) | v0.4.0 |
| Industry's key | `INDUSTRY_ANNEX_OBEYA_KEY` in the environment, at least 32 characters, one word; named `INDUSTRY_OBEYA_KEY` from v0.1.0 through 1.x and v2.0.0-alpha.1, which 2.0 reads nowhere | v2.0.0-alpha.2 |
| The gateway key | the file `INDUSTRY_GATEWAY_KEY_MILLWRIGHT` in `--secrets`, mode 600, or 640 and root's | v0.1.0 |
| Exit codes | 0 done, which a serve is when SIGTERM stops it (from v1.0.0, see below); 1 failed; 64 bad argument; 78 a setting or secret missing or wrong, or a store written by a newer Obeya | v0.1.0 |

The exit codes as `src/main.rs` gives them (its `usage`), each
pinned in `tests/it/serve.rs`. 78: `ready` refuses a setting or secret
before anything is made, an `industry_apis` that is missing or does not
fit `NEEDS` among them; `serve_real` refuses a landing that
`HttpIndustry::new` does not take or a gateway that `Gateway::new` does
not take; `serve_fixture` refuses its gateway key file or its gateway;
and `open_stores` refuses a store
a newer Obeya wrote (`OpenError::newer`, from the store's `migrate`),
from `serve` and the fixture alike, the shared file or a person's. 1: a
runtime that cannot be built (`main`), a
store that cannot be opened though no newer Obeya wrote it, a restart's
recovery that fails, a listen address that cannot be bound (`bind`), a fixture that cannot be seeded, a stop that cannot be
listened for (`terminated` or `watch_stop`), or a requires line that
cannot be written (`requires`). 64: a bad
argument. 0 is "done", and a serve is done when SIGTERM stops it
(decided by the owner, 2026-11-25; until v1.0.0 no signal was handled
and a stop was the signal's, with no exit code). `main.rs` sets up the
watch's listener (below) and then the app's, before the stores open and a
restart's recovery runs, so a SIGTERM while Obeya starts is a stop too:
the serve then ends at once, with 0. The fixture's start ends as soon as
its stores are open, before it binds or seeds, since its seed is many
writes, each synced to disk, which a busy disk can stretch past the
watch's limit (`a_stop_while_it_starts_is_0`). One
that comes between the two listeners is heard by the watch alone, and the
process ends at the limit, with 0. On
SIGTERM,
`App::serve` (`src/web.rs`) takes no more connections, ends the live
streams at once (a page's stream never ends by itself, so a stop that
waited on it would run into systemd's 90 s stop timeout and its
SIGKILL), lets the other open requests and the background work (a reply
being written) finish within the one grace it is given, and returns, and
`main.rs` exits 0 (`served`). `main.rs` gives it `STOP_GRACE`, 9 s.
Requests and work still open at the grace are cut, and the exit is still
0: the Contract names no other code for it. A second SIGTERM is ignored,
and moves neither the grace nor the watch's limit. SIGINT is not handled,
as before. Industry's unit sees the stop as a clean exit; nothing in
industry depends on how Obeya stops (tehas-industry-12). What the unit
sets for its stop time was not checked.

Work that never yields, such as a wait for SQLite's lock, can hold every
worker of the app's runtime, so its grace never starts, and can hold the
runtime's drop afterwards. So a thread with a runtime of its own
(`watch_stop`) hears SIGTERM too, sleeps for `STOP_LIMIT`, 9.5 s, and
calls `process::exit(0)`. The aim is an exit, with 0, within 10 s of the
signal. A forced stop says nothing. From the moment it sees SIGTERM, the
watch only sleeps and exits, in one poll. It awaits `recv()` on a `Signal`
it keeps, and drops nothing afterwards, since a drop, a lock, an
allocation or another thread could delay the exit with no limit.

A forced stop is like a crash. A removal that is cut off gets no answer.
Some or all of its bytes may be gone while its rows stay, and memory may
already have forgotten it; a retry after the restart finishes it. An
upload may leave bytes with no row. SQLite rolls back an open transaction,
and so a migration that was cut off. The WAL stays, and may hold removed
words until the next checkpoint.

The 10 s are an aim, with these limits:

- The 9.5 s count from when the watch sees the signal. Before that, tokio
  can wait with no limit for another thread that holds one of its locks,
  or that has read the signal and has not yet passed it on. No Obeya code
  was found under those locks; for the orphan queue's lock, that is so
  only while the queue is empty. This rests on reading and isn't proven.
  A descheduled thread or a page wait could also delay it.
- If `std::thread::sleep` fails with anything but `EINTR`, it panics and
  the watch is lost. No reachable cause was found.
- On musl, the exit takes the lock of C's stderr. The search of the
  x86_64 release build found no reachable user; for two libunwind
  messages, that rests on reading and isn't proven. Both come just before
  an `abort()`. If C's stderr is full then, the exit can wait for that
  thread. As far as was found, that takes memory corruption or a toolchain
  fault.
- `process::exit` can wait for `main` in std's cleanup. If one thread is
  stuck in libc's exit, another can't end the process, in either order.
- A disk wait that can't be interrupted can outlive the exit. A library
  load that is stuck can hold up the exit of a glibc (development) build.
- On glibc (the development build), `exit()` runs the watch thread's own
  thread-local destructors, whose drop may free memory and so take an
  allocator lock after SIGTERM. The musl build calls no such destructor.
  By reading; not run.
- The search found references only as written in the code or data. An
  address worked out while the program runs, and the vtable slots of
  libunwind's cursor, were not traced.
- While `posix_spawn`'s child has not yet run its program, the thread that
  started it waits in the kernel. Whether the exit can end that wait was
  not checked.
- No panic, fork, vipune launch, full C stderr or two exits at once was
  run on musl; those parts rest on reading.
- Nobody ran this on aarch64. The reading there was weaker: libunwind's
  other messages, whose unwind tables were never seen, asserts if they are
  compiled in, and what is linked and every stored or computed address are
  neither ruled out nor found reachable. It doesn't cover the locks before
  the watch sees SIGTERM, or the rest of the new analysis.

### The bridge fragment

First in v0.1.0. `GET /bridge/<factory>.json` with Obeya's key in
`x-industry-annex-key` (`x-industry-obeya` before the annex door); 401
without it or with the key in `x-industry-obeya`, 404 for a factory not served
(the route in `App::handle` and `App::bridge`, both in `src/web.rs`).

```
{"fragment": 1, "factory": "<f>", "time": "<RFC 3339>",
 "menu": [],
 "ticketNotes": [{"issue": <n>, "text": "<note>"}]}
```

The menu is empty since 2.0.0-rc.2: the one item Obeya wrote named
`<obeya url>/f/<f>/` (`page_base`), an address Obeya answers with 404
since the pages left. The `menu` field and `MenuItem` stay so the
fragment's shape is unchanged, and industry's reader takes an empty list
as no entry. The item comes back when industry's shell frames Obeya's
embedded UI plugin (tehas-app/tehas-industry#2528,
tehas-app/tehas-annex-obeya#592).

At most 200 notes of 60 characters, sent only from a read of the tickets
under 5 minutes old or while a page of the factory is open. The notes
are "A question waits for an answer" and "Stopped, waiting for a person"
(the limits, `Fragment`, `MenuItem`, `Note` and `fragment` in
`crates/core/src/bridge.rs`; the notes' words in `Wait::text`,
`crates/core/src/decide/state.rs`).

### The library paths tehas-e2e reads

First in v0.6.3, the fork. tehas-e2e (its `tests/obeya_seam.rs`) uses
Obeya as a library, and `tests/it/e2e_seam.rs` pins each item by the
path and shape e2e uses, so a move, a rename or a narrower signature
fails Obeya's build first. Since tehas-e2e #53 e2e names each item at
its owning crate's own path; the v0.6.3 path stands beside it in
parentheses:

- `obeya_adapters::industry::http::HttpIndustry`,
  `obeya_port::industry::{Industry, On}` and
  `obeya_core::outcomes::Fail` (v0.6.3's
  `obeya::industry::{HttpIndustry, Industry, On, Fail}`):
  `HttpIndustry::new(&str, &str, Secret)`, and its `take`, `me`,
  `tickets` and `ticket`; `On { session, factory }`.
- `obeya_adapters::industry::read::{tickets, ticket}` (v0.6.3's
  `obeya::industry::read::{tickets, ticket}`).
- `obeya_core::answers::{read, Tickets, View, ViewState, Ticket,
  Answered}` (v0.6.3's `obeya::answers`):
  `ViewState::{obeya_kind, stage_name, own_frozen}`, `Ticket::read`,
  `Ticket.doc`, `Tickets.tickets[i].issue`, `View.issue`.
- `obeya_core::decide::releases::Places` (`Default`),
  `obeya_core::decide::state::{Stage, stage_name, other_stage}`, and
  `obeya_core::decide::tickets::{Ticket, tickets_from}`, with `Ticket`'s
  `n`, `kind`, `stage` and `frozen`. `kind` stays a `String`. (v0.6.3's
  `obeya::decide`.)
- `obeya_port::Secret` (`new`) (v0.6.3's `obeya::Secret`).

Since O7 these items live in the crates ("Crates"). While the crates
split, the e2e face, five `pub use` lines in the program's `lib.rs`
and `industry.rs`, kept each of them at its v0.6.3 path (R9: expand,
then contract). tehas-e2e moved first (#53, re-pinned at the three
crates by #58), and OB-19 (branch ob-19, beta.4) took the face away;
the checks that held it stayed at 0 as guards ("The e2e face"). The paths
move only in parallel steps still: tehas-e2e names the crates' own
paths first, then one Obeya pull request changes
`tests/it/e2e_seam.rs`. The lead tells tehas-e2e before any of it.

### `GET /health`

First in v0.1.0. `GET /health` answers 200, `text/plain;
charset=utf-8`, body `ok`. It needs no key and no session, in the
fixture as in the real Obeya. Industry's unit and the oracle wait on it
before they call Obeya. The route is in `App::handle`, `src/web.rs`.
Past the cap on connections it is answered 503 like any other request
("The caps on connections, and their 503", above).

### Industry's sign-in hand-off

First in v0.1.0. A person signs in through industry's landing, not
through Obeya. Until the 2.0 alpha page rip-out Obeya's page opened
the pop-up at `<landing>/auth/frame` (`signIn`, in
`assets/obeya-signin.js`, which went with the pages) and took the
`code` from its message. Since it Obeya keeps its own side alone:
`POST /api/session` (`session` in `src/web/api.rs`) takes
`{code, verifier}`, the verifier the PKCE one whose challenge the
landing was given, and trades them at industry's `/annex/obeya/take`
(above). The route and its message are industry's; a change to the
body Obeya is sent is made in parallel steps with industry (R9).

### The page addresses

First in v0.1.0. The pages a person opened, routed in `App::handle`,
`src/web.rs`, until the 2.0 alpha page rip-out. Since it Obeya answers
Not found at each, as the Contract table's page addresses row says. The
bridge fragment's menu has been empty since 2.0.0-rc.2, so `/f/<f>/` is
no longer a link Obeya sends; the address lives on in `page_base` for
the menu item that returns when industry's shell frames Obeya's embedded
UI plugin (tehas-app/tehas-annex-obeya#592). As
they were served:

| Address | What it was |
| --- | --- |
| `/f/<f>` | a 308 to `/f/<f>/`, for a factory in `config.json` |
| `/f/<f>/` | the factory's board |
| `/f/<f>/c/<cid>` | a chat, `<cid>` in `decide::refs::is_chat_id`'s form |
| `/f/<f>/t/<n>` | a ticket, `<n>` a number as `decide::refs::ticket_number` reads it |

Links that people kept and shared pointed at these, and through 1.x
they were frozen. 2.0 removed them (`docs/stability.md`, "Removed in
2.0"), so they are not a frozen term of 2.0, and nor is the page API
under `/api/` that replaced the pages' own calls.
The query and the fragment after them were the page's own state
(`assets/obeya-route.js`), not frozen. `tests/it/web.rs` holds the
server's half now, the Not found at each (`health_and_plain_answers`);
the page's half, `assets/test/route.test.mjs`, went with the pages.

### The release assets

First in v0.1.0. Each release carries, once, since #576, the signed
requires file: `tehas-obeya-TAG-requires.json`, the x86_64 program's own
`tehas-obeya requires --json`, one line and its newline, and
`tehas-obeya-TAG-requires.json.minisig`, whose trusted comment is
`tehas-obeya <tag> tehas-obeya-TAG-requires.json`; `industry annex apply
obeya` checks it and refuses a release it does not fit, or one without
it (tehas-industry #2503). Each architecture of a release carries three files:
`tehas-obeya-TAG-linux-ARCH.tar.gz`, holding `tehas-obeya` at the top
and, from 2.0.0-rc.3, the room plugin under `plugin/room/`: its manifest
with the annex claim, `repo_id` and `commit`, its built `dist/` and its
index `tehas-package.sha256` (`docs/releasing.md`, "The room plugin in
the tarball"), `tehas-obeya-TAG-linux-ARCH.tar.gz.sha256`, its hash for
`sha256sum -c`, and `tehas-obeya-TAG-linux-ARCH.tar.gz.minisig`, its
minisign signature, whose trusted comment is `tehas-obeya <tag> <file>`.
`industry annex apply obeya` downloads the three files of the tag its
settings pin, checks the signature and the comment with Obeya's public
key, and unpacks `tehas-obeya` by that name (`docs/releasing.md`,
"What a release is"); from industry 2.1 it reads `plugin/` out of the
same checked tarball and keeps the set it vouches for.
`scripts/pack-release.sh` writes the tarball and a hash,
`release.yml`'s job `release` writes the published hash from the tarball
it checked, and `scripts/sign-release.sh` makes the signature. The names,
the hash and the comment are held by `scripts/pack-release_test.sh`,
which the gate and the release workflow run before anything is built. A name is
what industry's installer reads, so a change to one goes in parallel
steps with industry (R9).

### A chat line

First in v0.1.0; the rules for what Obeya does not know are D31. The
page reads a chat's lines from `GET /api/f/<f>/chats/<cid>` and the
live stream's `line` event, each line one JSON object:

| Field | What it is |
| --- | --- |
| `seq`, `at` | its place in the chat, and when it was said |
| `who` | its kind: `person`, `helper`, `note` or `status` |
| `text` | what it says, in Markdown: its full fallback |
| the data's fields | beside these, at the top level: `files`, `choices`, `press`, `adds`, `edit`, `shaped`, `draft`, `queued`, `pressed`, `status`, `failed` |

The rules for 1.x, so that a later Obeya, or a plugin in 2.1 and on,
can add to a line without breaking an older reader:

- A line's `text` is its full fallback. A line read only as its text
  still says all it means.
- A line's data may carry `blocks`, the typed parts a 2.1 plugin adds
  for the host to draw with its own components. No plugin code runs on
  Obeya's origin. 1.x draws no blocks.
- A line of a kind the page does not know, or with fields it does not
  know, `blocks` among them, is drawn as its text, as a helper's turn,
  and the page does not fail.
- The server does the same: such a line is read, stored and passed on as
  it came, never refused or dropped. In the store a `who` it does not
  know is `Speaker::Other`, kept as its word, and data keys it does not
  know are kept beside the ones it reads (`LineData.rest`). The helper is
  given its text as a note. Industry sends no chat lines; a line comes
  only from Obeya's own store.

`tests/it/store.rs` and `tests/it/robust.rs` hold the server's half,
`assets/test/models.test.mjs` the page's model, and the oracle's
scenario "a chat line of an unknown kind, with blocks, is drawn as its
text" the page on the prototype and the built Obeya.

### An answer by a plugin

First in v1.0.0-alpha.1, the first Obeya release with these rules and
their tests (D34; not yet tagged at 03641eb, and no v0.6 tag has
`tests/it/plugin_answer.rs`); frozen for 1.x from there. The answer
itself comes from tehas 2.1 (D34). A plugin may answer a question as the factory's
bot. tehas's answer record then carries `how` "plugin", `by` the bot's
login and an optional `plugin`, `{name, commit}`. Industry passes it on
in its `/annex/obeya/*` answers as a logbook entry and as an item of the
ticket view's `chat`. The rules for 1.x:

- Obeya types no `how`. A logbook entry is read for `who`, `kind` and
  `text`; a chat item is not typed and is passed to the page as it came.
  A `how`, a field or a kind Obeya does not know (`plugin` among them,
  and `blocks` on a chat item, D31) is passed over, never refused,
  dropped or shown as unreadable.
- Such an answer is drawn by its `text`, in the logbook, as a comment by
  `by`, the bot's login.
- It is never the person's act. Obeya shows a press as sent only from
  industry's `pending` and its own notes of the person's presses, and
  counts a chat item's press by another login as someone else's
  (`decide::blueprint::others_pressed`). No "you", no own styling, no "Sent".
- The question's presses stay open after it, so the person can answer
  again.
- "Answered by <plugin>" is not drawn in 1.x.

`tests/it/plugin_answer.rs` holds the server's half,
`assets/test/models.test.mjs` and `assets/test/text.test.mjs` the page's
model, and the oracle's scenario "an answer by a plugin is drawn by its
text, and the question stays open to the person" the page on the
prototype and the built Obeya.


### The stores' schema

Under `--state`: `obeya.db`, shared, and `people/<key>.db` per person,
`<key>` the first 32 hex of the SHA-256 of `account:<host>:<id>`, the
person's account at the code host, or of the lower-cased login for a file
made before accounts were kept, or where industry names none;
attached files at `people/<key>/files/<id>`, and the lock for changing
them, `people/<key>.files-lock`, which is empty and is never deleted.
Folders 0700, files 0600.
The version is SQLite's `user_version`; a file at a higher version is
refused with exit 78 (the versions, `SHARED_VERSION` and
`PERSON_VERSION` in `crates/store/src/lib.rs`; the steps, `PERSON_STEPS`
there for a person's file and `SHARED_STEPS` in
`crates/store/src/shared.rs` for the shared one; the refusal in
`migrate`, `lib.rs`; the exit code in `open_stores`,
`crates/obeya/src/main.rs`).

Whose file is whose stands in `obeya.db`: a row of `people` names
the account a file belongs to, its host and its id together, in one row
at most, and `login` is only what is shown. `met` is the login the account
was first met under: it is written once, with the account, and an earlier
file goes by no other login than that one. `given_up` names the empty
files their person gave up for an earlier one (`crates/store/src/accounts.rs`);
such a file has `application_id` 0x6f626775 and takes no more writes. One
that holds a chat all the same, kept there by another process, is never
noted as `done`, and each start says that there is one.

A file from before accounts that an account took over says so itself too, in
its table `whose`: the account, and the login it was first met under
(`crates/store/src/accounts/mark.rs`). `obeya.db` can be put back to an older
one, and a person's file is not. The mark is written once, after every check
and before `obeya.db` decides, and no clearing takes it. It is no step of the
file's schema: the version stays, and an earlier Obeya passes over the table.
A file with a mark opens for its account and for nobody else, whatever
`obeya.db` says, also where industry names no account. Its account gets it
without a proof, on any day. Each start reads the marks and writes the row of
a file that names an account where `obeya.db` has none for either, so a stop
between the two is healed there, or at the account's next sign-in. A mark that
does not read, two files that name one account, or a file that is another's by
`obeya.db`: such a file stays shut, and the start says how many there are.
Where one keeps the file of an account from it, that account's sign-in fails.

An earlier file goes to an account for 30 days alone (`OPEN_DAYS`), from
the first sign-in that names an account. That one writes the one row of
`begun` together with its row in `people`: the day, the day from which no
such file goes to an account any more, both as days since 1970, and whether
there was a file that belongs to none (`held`). The first sign-in with an
account that sees the last day come writes `over`, and the log has a line:
a clock that goes back opens nothing again. Nothing is removed on that day,
and whoever has no chat in any factory then reads what became of older ones,
unless their file is the one of the login they were first met under. It is
told from their own row and file alone (`Shared::no_longer_opens`): file or
no file, the answers are the same. Where industry names no account each file opens by its login as before.

Sign-ins decide one after the other, under one lock, so nothing there
waits for a person's own file, its files lock or its opening. What does is
done before it (`Shared::ready`), for that person alone and for 10 seconds
at most (`crates/obeya/src/web/sign_in.rs`); under the lock a file that is
in use is `Busy`. The store marks the lock with `ForAll`, and a debug build
panics where a call would wait with it held.

Before `obeya.db` goes from version 1 to 2 it is copied to
`obeya.db.before-2` (0600), which SQLite writes and which is opened and
checked first: without it nothing changes and Obeya does not start. The
copy goes 30 days after `copied(at)`, at a start or while Obeya runs: the
program looks once an hour whether a day has come (`Shared::days_pass`), and
so does a press that has to look through the copy. The machine's clock alone
decides that, and the log says both days. Where the copy cannot be removed
the log says so once, it is tried again, and nobody hears of a day that is
past. A clearing, the
end of a sharing and each start take out of it what `obeya.db` no longer
holds (`crates/store/src/copy.rs`). Where one cannot, it is done all the
same and the person whose rows are left there hears so, with the copy's
last day (`Shared::left_in_copy_of`). What the last time left in it is
remembered: nothing, rows of some people, or not known, and a removal says
so of its own rows in the step that takes them. A press on what is already
gone hears that. A chat that is not here, removed before, never there or
somebody else's, is a 404 with the same bytes and the same questions to the
store, and the copy is told of as something of theirs, in `error` and again in
`notice`. While Obeya runs the
copy is looked through beside `obeya.db`, by one at a time and with
`obeya.db` held for 200 rows of a table at once. A look is due at once when a
removal took rows. What went while one was under way is taken out by one
more, however many removals that were. Where something is left after a look,
the next is due a minute later for the whole program, or when a hand has
changed the file. Who removed something waits for the look, and so does who
finds one due: five seconds at most, and nobody else does. Past that it goes
on, and they hear of the copy. The copy is removed on its day in the same place, so never
under somebody who looks, and with `obeya.db` held for the removal of its name
alone. A start goes through the whole copy before it serves anybody. To go
back to an Obeya from before: stop Obeya, put `obeya.db-wal` and `obeya.db-shm` away, and move the copy
into the place of `obeya.db`, and `obeya.db.before-2-journal`, if there is
one, into that of `obeya.db-journal`. A start that finds the copy and no
`obeya.db`, or an empty one, changes nothing and does not go on.

An Obeya that then has the store again begins anew: with a new copy, new
first logins and, from the first sign-in that names an account, new days.
Whoever wrote something under their account before that, in a file made for
it, meets it again at their next sign-in, as the key of that file is made
from the account. What they wrote with the earlier Obeya in between is in the
file of their login. Where the account's own file holds something, that one
stays shut, without an account and not given up, and the log says once that
something waits for whoever runs Obeya.

While the earlier Obeya runs, a file goes by its login alone, also one that an
account had taken over. So the start that raises `obeya.db` notes in `waiting`,
in the same step, each file that has a mark by then: an ordinary first update
finds none. Such a file opens for its account under the login of the file, on
any day, and the note goes. Under another login it waits, whether it was used
in between or not, also at every later start, and nobody else gets it. The
account's sign-in goes on with a file of its own, and the log says once in a
run that a file waits. A file that was not there at that start is not noted,
so one that was set aside before the way back and is put back after that start
is its account's under any login. `docs/going-back.md` has the steps for
whoever runs Obeya.

`tehas-obeya older` opens a file that no sign-in opened, for the account that
whoever runs Obeya names (`crates/store/src/accounts/by_hand.rs`; its words
are in `crates/obeya/src/older.rs`). The look at the store changes no byte of
it, also where a kill left something in SQLite's logs, and every refusal comes
of it alone. The giving is `handed_over`, the same that a sign-in's take-over
ends in, but it begins no days: `begun` is a sign-in's. The account need not
have been here. `serve` holds a shared lock on the state folder itself, from
before it opens the store until its process ends, and the command holds it
alone: `older open --yes` to its end, and `older show` and `older open` without
`--yes` until they have read the store and before they print. The lock is the system's (`flock`), so a kill lets go of it
and no file is left. A `serve` that meets the command ends with 1. Where the folder takes
no lock, `serve` says so and goes on, and the command opens nothing. What is
opened is noted in `by_hand` before the file is touched, and counts once
`people` says the same, so a stop between the two is ended by the command, a
start or a sign-in and is in the log all the same. The next start says the day
alone and writes `said`; the login and the account stand in the table and in
`older show`. That answer names people and goes to standard output, to whoever
typed the command: only `older.rs` writes so, and nothing of it is reached
from `serve`. A word out of the store or the arguments is printed by `shown`,
which writes out what a terminal would act on or not show. The table is no step of the schema, and an opening makes it.

| File | Version | Tables | First in |
| --- | --- | --- | --- |
| `obeya.db` | 1 | `people(key, login, seen)`; `watch(key, factory, issue, cid)`, index `watch_issue`; `commands(factory, name, text, by, cid, at)` | v0.1.0 |
| `obeya.db` | 2 | `people` with `host, account, met`, index `people_account`; `commands` with `key`, by which each is told from another's; `given_up(key, instead, done)`; `copied(at)`; `begun(day, last, held, over)`; `waiting(key)`; `by_hand(key, login, host, account, at, said)`, made by the first opening by hand | v2.1.0 |
| `people/<key>.db` | 1 | `chats(cid, factory, helper, title, kind, ticket, draft, filed, pinned_at, unread, waiting, at, version, kept)`, index `chats_factory`; `lines(cid, seq, at, who, text, data)`; `memory` (FTS5: `text`, `factory`, `cid`, `seq`, `at`, `who`); `anchors(factory, tasks, milestones)`; `recent(factory, issue, at)`; `commands(factory, name, text, shared, cid, at)`; `uses(at, what, amount)`, index `uses_at`; `files(id, cid, name, kind, size, at)` | v0.1.0 |
| `people/<key>.db` | 2 | `toured(at)` | v0.5.2 |
| `people/<key>.db` | 3 | `records(cid, at, kind, data)`, index `records_cid` | v0.6.2 |
| `people/<key>.db` | 3 | `whose(one, host, account, met)`, made when an account takes the file over, with no change of the version | v2.1.0 |

The JSON in `lines.data`, `chats.draft` and `records.data` is frozen
with the schema, each from its table's release above (`lines.data` and
`chats.draft` v0.1.0, `records.data` v0.6.2): a later Obeya reads what
an earlier one wrote. Its shape is the store's own (O3): `LineData`, the
`Draft` and the debug records (`Record`, `RecordData`), in
`crates/port/src/store.rs` since #337, which `crates/store/src/` writes
and reads. A key may
be added, and a key of a line's data that Obeya does not know is kept
beside the ones it reads (`LineData.rest`, "A chat line"). No key is
removed or changed outside parallel steps (R9). "Departure: two reads
of Obeya's own JSON that do not fail" says how a stored line's data that
does not read in this shape is read today, kept as stored.

## Fork values

Each check's count at the fork, a38547a3 (v0.6.3, where the v2 branch
left main), measured with `scripts/architecture.py` and
`.tehas/architecture.toml` at O7.8. A file allowed or checked today that came
later is read at its fork-era path, so each check counts the same code:
`crates/adapters/src/industry/http.rs` (O4.9, obeya-adapters since O7.7)
and `crates/adapters/src/industry/read.rs` (O4.1) are
`src/industry.rs`, as is `crates/port/src/industry.rs` (the port, O7.5);
`crates/adapters/src/gateway.rs` is `src/gateway.rs`; the adapters'
crate as a whole is the fork's three adapter files, `src/industry.rs`,
`src/gateway.rs` and `src/memory.rs`, and the port's crate as a whole
is `src/industry.rs` and `src/memory.rs`, which held each port beside
its adapter; `crates/store/src/**` (O7.6) is `src/store.rs`;
`src/clock.rs` (O7.2g) is `src/lib.rs`; and `assets/obeya-routes.js`
(O8.3) is `assets/obeya-data.render.js`. The core, `crates/core/src/`
since O7.4, was `crates/obeya/src/`, with `digest.rs` in `lib.rs`;
`core-inward` and `core-effects` read every file of `obeya-core`, which
at the fork were `answers.rs`, `decide.rs`, `plain.rs`, `bridge.rs` and
`related.rs` (`asks.rs` and `outcomes.rs` came later).
A check whose files are the program crate's glob,
`crates/obeya/src/**/*.rs` (`face-only-e2e`, `face-only-e2e-lists`,
`program-adapters-crate`), reads at the fork only the files that stayed
in the program: `assets.rs`, `config.rs`, `debug.rs`, `fixture.rs`,
`lib.rs`, `live.rs`, `main.rs`, `mask.rs`, `session.rs`, `tools.rs`,
`turn.rs`, `web.rs` and `web/`. The answer types, `decide.rs`,
`bridge.rs`, `plain.rs`, `related.rs`, `store.rs`, `gateway.rs`,
`memory.rs` and `industry.rs` are in the other crates today, where
these checks do not look, so they are left out.
`assets/obeya-events.js` (O8.6), `assets/obeya-types.d.ts` (O8.13a), the
contract tests `tests/it/gateway_port.rs` (O5.2) and
`tests/it/gateway_samples.rs` (O5.1), `crates/port/src/model.rs` (O5.2)
and `origin.rs` (O7.2d), and the inner crates' manifests (O7.4 to O7.7)
are new with no fork-era file, and the core's directories (`decide/`,
`plain/`, `bridge/`, `related/`) did not exist, so those entries match
nothing at the fork. An owner allowed in `decide/` (`decide/state.rs`
for `state-words`, `decide/releases.rs` for `slot-words`,
`decide/skills.rs` for `prompt-sentences`) did not exist either, so the
fork's `decide.rs` counts there. `industry-port-untyped` reads
`src/industry.rs`, which at the fork held the adapter as well as the
port. A fork value is the fork's code read by today's patterns and
allowed lists, so it moves when a check changes. Measured with
f50718b's checks, this table had `prompt-sentences` 13 and
`pages-untyped` 228, and with O6.2's (8b5cae2), which added it,
`state-words` 43; O6.9 moved `prompt-sentences`' allowed owner to
`decide/skills.rs`, O8.13f widened `pages-untyped`'s pattern, and
O6.14a added the kind `phase` to `state-words` and took the fixture off
its allowed list. Measured with 532f53f1's checks, this table had
`page-statuses` 35, which DRY-R1 narrowed since, and
`untyped-signatures`, `untyped-fields` and `core-inward` as the
ARCH-TIGHTEN table below gives them. The Tip and Max columns were the
branch at O7.8 until 2026-12-01. Every check in `.tehas/architecture.toml` has a row. The final
review compares each count with this.
Re-measured on main at v1.0.0-alpha.1 (8c2e918), by the steps under
"To measure again" below: each of the 68 checks' Fork, Tip and Max is
as the table gives it. Re-measured on main at 6492b99f (the head after
the v1.0.0-rc.1 merge) on 2026-12-01, by the same steps: each of the 76 checks'
Fork, Tip and Max is as the table gives it. The five checks added after
alpha.1 (`board-stages`, `speaker-words`, `use-kinds`, `record-kinds`,
`log-kinds`) are measured at the fork for the first time, and the Tip and
Max columns are brought from the branch at O7.8 to this head. Six Fork
values moved from the readings the notes under the table first gave:
`industry-statuses` 26 to 27, `state-words` 54 to 62, `page-models-pure`
3 to 5, `port-to-adapter` 8 to 7, `fixture-web` 3 to 0, `program-adapters`
2 to 3. The notes under the table keep the old readings; those that moved
say so.

| Check | Rule | Fork | Tip | Max |
| --- | --- | --- | --- | --- |
| `industry-routes` | R1 | 2 | 0 | 0 |
| `industry-rests` | R1 | 26 | 0 | 0 |
| `industry-calls` | R2 | 30 | 0 | 0 |
| `industry-statuses` | R6 | 27 | 0 | 0 |
| `industry-sentences` | R1 | 2 | 0 | 0 |
| `industry-in-pages` | R2 | 0 | 0 | 0 |
| `fixture-routes` | R7 | 25 | 0 | 0 |
| `tests-industry-paths` | R7 | 129 | 0 | 0 |
| `industry-headers` | R1 | 0 | 0 | 0 |
| `gateway-wire` | R2 | 17 | 0 | 0 |
| `gateway-tools-wire` | R2 | 8 | 0 | 0 |
| `gateway-route` | R1 | 0 | 0 | 0 |
| `gateway-imports` | R2 | 5 | 0 | 0 |
| `tests-gateway-wire` | R7 | 14 | 0 | 0 |
| `prompt-sentences` | R1 | 14 | 0 | 0 |
| `tool-names` | R1 | 20 | 0 | 0 |
| `untyped-signatures` | R4 | 154 | 3 | 3 |
| `untyped-fields` | R4 | 13 | 1 | 1 |
| `industry-port-untyped` | R4 | 5 | 0 | 0 |
| `pages-untyped` | R4 | 236 | 0 | 0 |
| `pages-json-parse` | R4 | 2 | 0 | 0 |
| `core-effects` | R3 | 0 | 0 | 0 |
| `core-inward` | R8 | 2 | 0 | 0 |
| `core-untyped` | R4 | 49 | 0 | 0 |
| `decide-root` | R5 | 163 | 0 | 0 |
| `state-words` | R1 | 62 | 0 | 0 |
| `board-stages` | R1 | 11 | 0 | 0 |
| `slot-words` | R1 | 22 | 0 | 0 |
| `press-words` | R1 | 58 | 0 | 0 |
| `speaker-words` | R1 | 20 | 0 | 0 |
| `use-kinds` | R1 | 4 | 0 | 0 |
| `record-kinds` | R1 | 5 | 0 | 0 |
| `page-api-routes` | R1 | 30 | 0 | 0 |
| `page-addresses` | R1 | 4 | 0 | 0 |
| `chat-kinds` | R1 | 18 | 0 | 0 |
| `chat-kinds-pages` | R1 | 36 | 0 | 0 |
| `draft-kinds` | R1 | 7 | 0 | 0 |
| `draft-kinds-pages` | R1 | 2 | 0 | 0 |
| `live-event-kinds` | R1 | 25 | 0 (DRY-R6) | 0 |
| `store-sql` | R1 | 7 | 0 | 0 |
| `tests-store-sql` | R7 | 15 | 0 | 0 |
| `shell-clock` | R3 | 12 | 0 | 0 |
| `page-statuses` | R4 | 38 | 0 | 0 |
| `page-requests` | R2 | 0 | 0 | 0 |
| `page-models-pure` | R3 | 5 | 0 | 0 |
| `page-models-inward` | R8 | 0 | 0 | 0 |
| `page-events` | R1 | 6 | 0 | 0 |
| `live-kinds-pages` | R1 | 12 | 0 | 0 |
| `page-words` | R1 | 41 | 0 | 0 |
| `industry-fields-pages` | R1 | 53 | 0 | 0 |
| `log-kinds-pages` | R1 | 3 | 0 | 0 |
| `log-kinds` | R1 | 3 | 0 | 0 |
| `cli-flags` | R1 | 0 | 0 | 0 |
| `exit-codes` | R1 | 0 | 0 | 0 |
| `bridge-fragment` | R1 | 0 | 0 | 0 |
| `types-inward` | R8 | 0 | 0 | 0 |
| `store-inward` | R8 | 10 | 0 | 0 |
| `adapters-inward` | R8 | 10 | 0 | 0 |
| `adapters-inward-lists` | R8 | 0 | 0 | 0 |
| `port-to-adapter` | R8 | 7 | 0 | 0 |
| `crate-core` | R8 | 0 | 0 | 0 |
| `crate-store` | R8 | 0 | 0 | 0 |
| `crate-port` | R8 | 0 | 0 | 0 |
| `crate-adapters` | R8 | 0 | 0 | 0 |
| `fixture-adapters` | R8 | 0 | 0 | 0 |
| `inner-crates-effects` | R3 | 1 | 0 | 0 |
| `facade` | R9 | 0 | 0 | 0 |
| `face-only-e2e` | R9 | 58 | 0 | 0 |
| `face-only-e2e-lists` | R9 | 8 | 0 | 0 |
| `program-fixture` | R8 | 16 | 0 | 0 |
| `program-fixture-lists` | R8 | 1 | 0 | 0 |
| `fixture-web` | R8 | 0 | 0 | 0 |
| `fixture-web-lists` | R8 | 0 | 0 | 0 |
| `program-adapters` | R8 | 3 | 0 | 0 |
| `program-adapters-lists` | R8 | 0 | 0 | 0 |
| `program-adapters-crate` | R8 | 0 | 0 | 0 |
| `store-connection` | R8 | 5 | 0 | 0 |
| `config-keys` | R1 | 7 | 0 | 0 |

`config-keys` (O6.14b) at the fork: `web::Site`'s four restated fields,
the two limit keys in `decide.rs`'s refusal names, and the fixture's
`"factories"` in industry's `serves` answer, a word the fixture no
longer writes since it answers the port.

`shell-clock` at the fork: the fixture's ten stamps (`fixture.rs` 536 to
2941), `store.rs:403` (people.seen) and `web/api.rs:370` (the tour).
`now_ms`'s own body, `lib.rs:102-104`, is the clock itself, allowed in
`clock.rs` since O7.2e (54fa220, #191), so the mapping reads it there.

`page-statuses` at the fork reads 38 since DRY-R1 (6e0c50d, #190), which
left `obeya-answers.js` the one owner of what a status means and took
`obeya-routes.js` and `obeya-data.render.js` off the allowed list. The
fork's `obeya-data.render.js` reads a status three times (lines 32 and
95, a 401; 103, a 4xx), so the 35 by 532f53f1's checks is 38 by today's.
The code did not change, the check narrowed.

`page-words` (DRY-R1 item 1) at the fork: 41. Its why gives 47, read on
DRY-R1's base, 532f53f1, not at the fork: the pages there compared six
more words outside `obeya-text.js` than v0.6.3's did.

`industry-fields-pages` and `log-kinds-pages` (OB-13a, after alpha.1) at
the fork: 53 and 3, read with their own patterns on a38547a3's pages
(acts.render 8, board.model 10, board.render 5, chat.model 8, ticket.model
8, text 5, topbar.model 3, mega.model 2, dock.model 1, log.model 1,
progress 1, search.model 1; and log.model 2, ticket.model 1). Their whys
give 50 and 3 on OB-13a's base, 8eae06c.

`press-words` (OB-14, after alpha.1) at the fork: 58, read with its own
pattern on a38547a3's code (fixture.rs 26, decide.rs 13, tools.rs 11,
web/chat.rs 5, turn.rs 2, web/api.rs 1). Its why gives 63 on OB-14's
base, 4213cb4.

The checks O7.1 (#182) added, at the fork. `types-inward` 0: the answer
types reached nothing then. `adapters-inward-lists` 0.
`program-fixture` 16: `web.rs` held the fixture's world, its reset
words (`Rolling`, `Plugins`, `Blueprint`, `Sample`) and the seed, and
`program-fixture-lists` 1 is its `use crate::{Secret, assets, bridge,
fixture};` (web.rs:34). `fixture-web` 3 (0 by today's checks): `fixture.rs`
used `web::App`
and `web::make_chat_for_seed` twice; `fixture-web-lists` 0.
`program-adapters` 2 (3 by today's checks): `turn.rs:14` (`gateway::Failure`) and `web.rs:28`
(`gateway::Model`), the model port then inside its adapter;
`program-adapters-lists` 0. `store-connection` 5: memory's SQL in
`memory.rs`, through `Person::with` closures.

The checks O7.4 to O7.7 added or redefined, at the fork. `core-inward`
2: as O7.4 redefined it, every file of the core may reach its own
modules, so what is left is `decide.rs`'s two calls of
`crate::hex(&crate::sha256(..))` (2014, 2126), lib.rs's helpers then,
`digest` now. `types-inward` 0 by O7.4's definition as by O7.1's.
`store-inward` 10, over the store's crate since O7.6, which may reach
its own root alone: `store.rs` reached lib.rs's `sha256`, `hex` and
`now_ms` (114, 115, 403) and decide's choice rules (932 to 945, 7
lines), which the crate names as `obeya_core::` now, an edge
`crate-store` allows and the check does not see. `adapters-inward` 10,
over the adapters' own modules since O7.5 and O7.7: `gateway.rs:18` and
`industry.rs:22` (`use crate::{Fut, Secret}`, the port's now),
`industry.rs:110` (`config::authority`, `origin` since O7.2d), and
`memory.rs` 7 (`related`, `store::Stores`, four calls into decide's
search, `scrubbed`). `port-to-adapter` 8 (7 by today's checks), over every file of the port
since O7.5: at the fork each port shared its file with its adapter, so
the 8 are the adapter halves' own reach, `industry.rs:110` and
`memory.rs`'s 7, the lines `adapters-inward` counts too. `crate-core`,
`crate-port`, `crate-store` and `crate-adapters` 0: no manifest at the
fork. `inner-crates-effects` 1: the root's workspace tokio named every
feature (`Cargo.toml:24`); since O7.5 it names none, and each member
names its own. `fixture-adapters` and `program-adapters-crate` 0: one
crate, no adapters' crate to name. `facade` 0: one crate, no face.
`face-only-e2e` 58 and `face-only-e2e-lists` 8: at the fork `answers`,
`decide`, `Secret` and the `industry` items were the one crate's, and
every path to them from a file that stayed in the program reads as a
path through the face today. Read over every fork file, as the table
had them before O7.8's review, they were 79 and 9 (`face-only-e2e-lists` 10
by today's checks): the other 21 and 1
are in `decide.rs`, `bridge.rs`, `store.rs`, `memory.rs` and
`gateway.rs`, whose code is in the other crates now (52 and 1 by
O7.4's pattern; O7.5 added `Secret`, `Industry` and `On`, and O7.7
`HttpIndustry`, `read` and `http`). O7.4 to O7.7 rewrote Obeya's own
paths to the crates'.

The shared checks, tightened (ARCH-TIGHTEN, PM work-a8's ruling,
2026-11-24). `scripts/architecture.py` gained standard patterns, the
same bytes in tehas, industry and Obeya, and the checks below name one
in place of their own pattern. They now see what the old patterns did
not, so their fork values and maxes move. These are fork-value
corrections, not rises: the code did not change, the reading did.
Measured at the fork a38547a3 by the method above, with this change's
script and `.tehas/architecture.toml`; the old fork values are the table's, which the old script still gives. The
table above has the new numbers since O7.8, with `core-inward`,
`adapters-inward` and `port-to-adapter` as O7.4 to O7.7 redefined them;
the old ones are here.

| Check | Rule | Old fork | New fork | Old max | New max | Why it moved |
| --- | --- | --- | --- | --- | --- | --- |
| `untyped-signatures` | R4 | 151 | 154 | 84 | 87 | a signature past the `;` of `[Vec<u64>; 3]`, where the old `end` stopped: three in fixture.rs |
| `untyped-fields` | R4 | 12 | 13 | 2 | 8 | newtypes, tuple structs, `pub(crate)` and type aliases over `Value`; at the fork, store.rs's `Record` alias |
| `core-inward` | R8 | 9 | 11 | 4 | 7 | an allowlist now: `crate::hex` and `crate::sha256` from the core, and `crate::asks`, which came later |
| `adapters-inward` | R8 | 2 | 6 | 2 | 6 | an allowlist now: `crate::Secret` in gateway.rs and the industry adapter, `crate::related` and `crate::store` in memory.rs |
| `port-to-adapter` | R8 | none | 2 | none | 4 | new: the industry port declaring and re-exporting its adapters, `http` and `read` |
| `public-items` (report) | R5 | 580 | 582 | | | `pub use`: web.rs's two at the fork; at the tip those and industry.rs's two re-exports, 688 to 692 |

At O7.8 one check is above its fork value, on purpose: `facade`, 5
against 0, the e2e face ("Crates"), which one later pull request took
to 0 (OB-19, branch ob-19, beta.4). `port-to-adapter`, above its fork value since O4.1 split the
industry adapter out into modules the port declared, is 0 since O7.5,
when the port became a crate of its own. `store-inward`,
`page-models-inward` and `types-inward` name a standard too, and count
the same. No other check is above its fork value.

Every other check is at or below its fork value, and so is every other max. The
three reports are not checks and have no max, but grew: `public-items`
582 at the fork, 707 at O7.8, 1197 at 6492b99f on 2026-12-01;
`page-exports` 200 at the fork, 230 at O7.8, 247 at 6492b99f;
`core-surface` 172 at the fork, 196 at O7.8, 255 at 6492b99f (the 195
of 532f53f1 and DRY-R1's `limits::HOLD_REASON_CHARS`). Since 532f53f1,
each step's Log row gives its own: `public-items` ran to 702 by O7.2g,
stood at 702 after O7.4 merged with #197 and #216, then rose to 707 with
O7.5 (the port's crate), fell to 706 with O7.6 (lib.rs's `pub mod
store;`) and rose to 707 with O7.7 (the adapters' crate root). The
causes up to O7.2g, all measured at
532f53f1 (O6.3: the six
new items of `decide::state` and its module line, less `urgent`, which
went to the fixture; O6.4: the module lines of `decide::tickets` and
`decide::releases` and `releases::where_said`, less `mark_frozen` and
`web_host`, now private; O6.6: the module lines of `refs`, `naming`,
`search` and `commands`, less `CHAT_ID_CHARS`, `CHAT_ID_LEN` and
`keywords`, now private; O6.5: the module line of `decide::news` and
`news::Acted`, the millwright's action in Obeya's words; O6.7: the
module lines of `needs`, `choices`, `limits` and `logbook`, less
`RECENT_MAX`, `Refusal::name`, which went to web/api.rs, and
`MESSAGE_CHARS` and `FILES_PER_MESSAGE`, now private, so no change;
O6.8: the module lines of `presses`, `closing` and `blueprint`, and
`closing::Field` and `closing::Asked`, less `PRESS_KINDS`,
`CLOSE_REASONS` and `SENT_WAITING`, which went, and `REPLY_MAX`, now
private; VIS1: `related::GROUPS`, now private; O6.9: the module lines of
`text`, `filing`, `frozen`, `skills` and `console`, and `console::Shown`,
and `short_title`, `append_agreed` and `asks`, which went to the fixture
and stay public there, and `AGREED`, which went there and is now
private, so `public-items` rose by 5 and `core-surface` by 2; O6.10: `blueprint::Pressed`, less `took`, `progress_facts` and `Progress::json`, which went into `answers.rs` as `Verbatim::finished`, `progress` and `presses`, with `answers::Finished`, so `core-surface` fell by 2 and `public-items` rose by 2; VIS2:
`state::OTHER_MAX`, `tickets::Hold`, `bridge::NOTES_MAX`,
`bridge::NOTE_CHARS` and `bridge::note_of`, now private, so both fell
by 5; O8.14: one page export, so `page-exports` rose 215 to 216;
O6.14a: `decide::state::Kind` with its `of`, `word` and `stage`, 23 to
27, and `decide::releases::Slot` with its `ALL`, `WORDS`, `word` and
`of`, 5 to 10, so `core-surface` rose by 9, `asks.rs` 36 to 33 and
`answers.rs` 99 to 101 (`SlotWord` and its `plan`; its `Slot` is now
`BoardSlot`), so `public-items` rose by 8; O7.2g: the module line of
`clock`, where `now_ms` went from lib.rs, and `World::with_clock`, so
`public-items` rose by 2, 700 to 702).

The visibility pass, part 1 (VIS1), took `public-items` from 762 to
674. In every module but `decide.rs`, `decide/`, `plain.rs` and
`bridge.rs`, an item no other module, the binary, `tests/it` or
tehas-e2e uses is now private, 87 of them (64 were `pub`, 23
`pub(crate)` or `pub(super)`), and 93 that were `pub` and only the
crate uses are now `pub(crate)`, which the report still counts. An
item already `pub(super)` stayed so, and `chat::START` went from `pub`
to `pub(super)`. `Stores::touch`, which nothing called, went. The
compiler found the users: each item was narrowed, and kept wider only
where a build of the library, the binary and the tests needed it. What
`tests/it/e2e_seam.rs` holds for tehas-e2e is unchanged. The growth
left, 94 items, has these causes:

- Ports with named outcomes, where the fork passed `Value` and
  statuses (O4, O5): `asks.rs`, Obeya's asks of industry in its own
  types, is new with 36, among them `PressKind::WORDS` and
  `CloseReason::WORDS`, which `tests/it` names; the industry port and
  its adapter, one file of 19 at the fork, are now 46 (`industry.rs`
  11, `industry/read.rs` 30, `industry/http.rs` 5); `model.rs`, the
  model port's types, is new with 22.
- Strict reading: `answers.rs` 69 to 95, the types industry's answers
  are read into, which the store, the tools, the web layer, the tests
  and tehas-e2e all name.
- `store.rs` 71 to 96: the store's methods, called from `web/` and the
  turn and by the store's tests in `tests/it`, so they stay `pub`.
- The core split (O6.2 to O6.8): `decide.rs`, `decide/`, `plain.rs`
  and `bridge.rs`, 169 at the fork, are 188, the module lines and the
  items of the new files.
- Less elsewhere: `web.rs` 67 to 23, `web/chat.rs` 19 to 15, and a few
  in `lib.rs`, `config.rs`, `debug.rs`, `fixture.rs`, `gateway.rs`,
  `assets.rs` and others; `tools.rs` (+4) and `live.rs` (+3) grew by
  the named answers they hand over.

Of the 484 items outside the core, 99 are `pub(crate)` and 15
`pub(super)`; the rest are named by the binary, `tests/it` or the
crate's own tests.

The visibility pass, part 2 (VIS2), took the core the same way, after
O6.9 to O6.11 had moved its items: `decide.rs`, `decide/`, `plain.rs`
and `bridge.rs` went from 189 to 184 (`core-surface` 191 to 186, with
`related.rs`'s 2), and `public-items` from 682 to 677 (684 to 679 with O6.13c merged in). Five items no
one else names are now private: `state::OTHER_MAX`, `tickets::Hold`,
`bridge::NOTES_MAX`, `bridge::NOTE_CHARS` and `bridge::note_of`. Fourteen
that were `pub` and only the crate names are now `pub(crate)` (among
them `BUILTIN`, `PINS_MAX`, `PHASE_PREFIX`, `PREVIEW_UP`,
`presses::same_press`, `Shaping::keep` and `plain::unlabelled`), which
the report still counts, and so are `Ticket`'s `title` and `author`; eight fields that only
serde or their own module reads are private (the fragment's `factory`
and `time`, `MenuItem`'s `id` and `label`, `Ticket`'s `url`, `pinned`
and `hold`, and `Hold`'s `reason`). What
tehas-e2e uses stays public: `decide::releases::Places`,
`decide::state::{Stage, stage_name, other_stage}` and
`decide::tickets::{Ticket, tickets_from}` with `Ticket`'s `n`, `kind`,
`stage` and `frozen`, each held by `tests/it/e2e_seam.rs`. The core's growth left, 169 at the fork to 184, is the
module lines of the split (20 in `decide.rs`, where the fork had one
file) and the named types the new modules hand over (`closing::Field`
and `Asked`, `console::Shown`, `blueprint::Pressed`, `news::Acted`),
which `tests/it` names in the decisions' own tests (AGENTS rule 5): a
pure decision is reached directly there, so its inputs and outputs stay
`pub`.

`page-exports` grew from 200 to 215 by modules that name what the pages
share, so that one module owns each kind of word (O8): `obeya-routes.js`
is new with 6 (the addresses, the sign-in and the bodies, of which
`api`, `call`, `said` and `onSignIn` left `obeya-data.render.js`, now
14 with `envelopes`); `obeya-events.js` is new with 3 (the live events);
`obeya-text.js` 33 to 39 (the stage, phase and kind words the pages
read, `ordinal` gone); `obeya-route.js` 6 to 8 (`baseOf`, `chatAt`);
`obeya-answers.js` 9 to 11 (`meaning`, `MEANS`); `obeya-board.model.js`
12 to 11. This pass changes no page; the pages lane narrows them.

To measure again, from the owner's checkout:

```sh
git -C /mnt/bulk/work/tehas-obeya fetch origin
git -C /mnt/bulk/work/tehas-obeya worktree add --detach /mnt/bulk/work/wt/obeya-v2-fork-a385 a38547a3
cd /mnt/bulk/work/wt/obeya-v2-fork-a385
git show origin/main:scripts/architecture.py > scripts/architecture.py
mkdir -p .tehas
git show origin/main:.tehas/architecture.toml > .tehas/architecture.toml
sed -i -e 's#"crates/obeya/src/\*\*/\*\.rs"#"crates/obeya/src/assets.rs", "crates/obeya/src/config.rs", "crates/obeya/src/debug.rs", "crates/obeya/src/fixture.rs", "crates/obeya/src/lib.rs", "crates/obeya/src/live.rs", "crates/obeya/src/main.rs", "crates/obeya/src/mask.rs", "crates/obeya/src/session.rs", "crates/obeya/src/tools.rs", "crates/obeya/src/turn.rs", "crates/obeya/src/web.rs", "crates/obeya/src/web/**/*.rs"#g' \
  -e 's#"crates/adapters/src/industry/http.rs"#"crates/obeya/src/industry.rs"#g' \
  -e 's#"crates/adapters/src/industry/read.rs"#"crates/obeya/src/industry.rs"#g' \
  -e 's#"crates/adapters/src/gateway.rs"#"crates/obeya/src/gateway.rs"#g' \
  -e 's#"crates/adapters/src/\*\*"#"crates/obeya/src/industry.rs", "crates/obeya/src/gateway.rs", "crates/obeya/src/memory.rs"#g' \
  -e 's#"crates/port/src/industry.rs"#"crates/obeya/src/industry.rs"#g' \
  -e 's#"crates/port/src/\*\*"#"crates/obeya/src/industry.rs", "crates/obeya/src/memory.rs"#g' \
  -e 's#"crates/store/src/\*\*"#"crates/obeya/src/store.rs"#g' \
  -e 's#"crates/obeya/src/clock.rs"#"crates/obeya/src/lib.rs"#g' \
  -e 's#"crates/obeya/assets/obeya-routes.js"#"crates/obeya/assets/obeya-data.render.js"#g' \
  -e 's#^files = \["crates/core/src/\*\*"\]#files = ["crates/obeya/src/answers.rs", "crates/obeya/src/bridge.rs", "crates/obeya/src/decide.rs", "crates/obeya/src/plain.rs", "crates/obeya/src/related.rs"]#' \
  -e 's#"crates/core/src/#"crates/obeya/src/#g' \
  .tehas/architecture.toml
python3 -I scripts/architecture.py --force
cd /mnt/bulk/work/tehas-obeya
git worktree remove --force /mnt/bulk/work/wt/obeya-v2-fork-a385
```

The tip column is `python3 -I scripts/architecture.py --force` on the
branch. Without the path mapping the fork reads higher where the
allowed file is missing: `industry-routes` 10, `industry-calls` 33,
`industry-statuses` 31, `industry-sentences` 4, `industry-headers` 2,
`gateway-wire` 22, `gateway-tools-wire` 10, `gateway-route` 1,
`pages-json-parse` 3, `page-api-routes` 36, `store-sql` 94,
`shell-clock` 15, `bridge-fragment` 2, `program-adapters` 20,
`store-connection` 43, `face-only-e2e` 79 and `face-only-e2e-lists` 10. It reads 0 where the checked files are missing,
as the inner crates' are: `industry-port-untyped`, `core-inward`,
`core-untyped`, `decide-root`, `store-inward`, `adapters-inward` and
`port-to-adapter`. Mapping all of `crates/core/src/**` to
`crates/obeya/src/**` for `core-inward` would read the whole program
crate, so that check maps to the core's five fork files alone.

## Temporary rises

No check's count at the tip, and no max, is above its fork value (as
"Fork values" gives them). No rise is open, and `.tehas/architecture.toml`
has no temporary_rises entries. The claim rests on the head 6492b99f,
re-measured on 2026-12-01: the fork a38547a3 read by today's checks
under the path mapping of "Fork values", the tip read by the same.

Earlier rises, all ended. The e2e face: `facade` was 5 against 0 at
the fork (at O7.8 and at 03641eb), a written temporary rise.

- Cause: the e2e face, R9's expand, then contract. tehas-e2e read Obeya
  through v0.6.3's paths, and five `pub use` lines kept them while the
  crates split ("Crates", "The e2e face"). `facade` held it at 5, each
  line named in its why, and `face-only-e2e` kept Obeya's own code off
  it.
- End: OB-19 (branch ob-19), beta.4, after tehas-e2e moved to the
  crates' own paths (#53, re-pinned at #58). The five lines and
  `industry.rs` went. `facade` is 0, kept as the guard that no
  cross-crate `pub use` returns, and the two face-only checks stay at
  0 with `allowed` emptied with the face's files, the guard that no
  face path returns. It was not part of v1.0.0-alpha.1.

O6.2 added `decide-root` at 175 and
`state-words` at 45, above their fork values of 163 and 43 (by O6.2's
checks; 62 by today's), since the
work between the fork and O6 added the items and lines before the
checks existed (the Idea stage, D22, the answer press, D26, the unknown
states, D28, the phase names, D32, and O4.8). O6.3 took them to 156 and
0, O6.4 took `decide-root` to 144, O6.6 to 118, O6.5 to 111, O6.7
to 86 and O6.8 to 54. `decide-root` falls with each move of O6, to 0 at O6.9.

Counts raised on the way and since lowered, such
as `untyped-signatures` (O5.2, O4.1) and `core-inward` (O4.4), are in
each check's `why` in `.tehas/architecture.toml`.

## Grades

The grade at each point the plan names: the end of O1, the end of O4,
and before the final pull request. The grader sees only the code at the
commit and `docs/architecture-rubric.md`. This section stays last, so it
can be cut for a grader.

| Date | Commit | Grader | R1 | R2 | R3 | R4 | R5 | R6 | R7 | R8 | R9 | R10 | Pass line | Notes |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| 2026-11-21 | f9df0c64 | the session that wrote the plan; not a fresh reviewer | partial | partial | mostly | partial | partial | partial | partial | partial | absent | not graded | below adopting | Baseline from the plan. R9 absent: no contract written (O1 writes it). |
| 2026-11-21 | 3853a8df (end of O1) | three fresh graders, each on an export with no history or plan | mostly | partial | mostly | partial | partial | partial | partial | mostly | mostly | met | below adopting | Split, lower band where no two agreed. R1 p/m/m, R2 p/m/p, R4 p/m/p, R6 p/m/p, R7 p/m/p, R8 p/m/m, R9 p/m/m; R3 and R5 agreed. R10 met 3 of 3, from the diffs of #42 and #44 and their CI. Pass line 2 of 3 below adopting, 1 adopting: CI skips the test at `v1`, so "the test in CI" did not hold. CI now runs it with `--force` on pull requests into the branch. |
| 2026-11-23 | f8f681a9 (end of O4, after NC-A) | three fresh graders, each on an export with no history or plan, from a different angle (structure, tests and checks, contract) | partial | mostly | mostly | partial | partial | partial | mostly | mostly | mostly | not graded | adopting | Two of three agreed on every rule: R1 m/p/p, R3 m/m/met, R6 p/p/m; the rest agreed. Up from O1: R2 and R7 to mostly (the industry and model ports with fakes and sample tests). R1 down a band, read more strictly: industry's state and slot words as String across modules, config keys in web::Site, press kinds and limits again in the pages, store-sql 7. Still partial: R4 (untyped-signatures 100, pages-untyped 223), R5 (decide.rs 165 public items, store.rs 101; O6), R6 (memory and the store have no named outcomes or failure fakes). R8 waits on O7's crates. R9's note on the answer press (D26) and the tool filter (D22) changed in place: both land before 1.0.0, the first release of this contract. R10 not graded: an export has no pull requests. Pass line adopting 3 of 3. |
| 2026-11-24 | 03641eb1 (alpha.1 candidate, after O7 and F2 to F4) | three fresh graders, each on an export with no history or plan, from a different angle (structure, tests and checks, contract), run by the overseer (tehas-docs-1e) with the grade kit | mostly | mostly | mostly | partial | mostly | mostly | mostly | met | mostly | met | adopting | Combined per rule as two of three, else the lower: R1 p/m/m, R8 met/m/met, R9 met/m/m; the rest agreed. Tests 428, pages 125; the architecture test holds (above 0: untyped-signatures 87, untyped-fields 8, page-models-pure 3, facade 5); the Fork values equal the graders' measurement for all 68 checks. Against the dry run at b1b4008: R3 and R9 one band down (the apply and move status decisions, the open facade rise, three Contract terms), R10 one up. The gaps below met are written as departures and floors with an end then written as "before the beta" (#227; every one re-dated by OB-96, beta.2). The PM ruled that v1.0.0-alpha.1 may tag at adopting; conformant applies from the beta. The grade is in the grade kit's final-03641eb.md. |
| 2026-11-26 | f8af134 (v1.0.0-beta.1, the API freeze) | three fresh Opus graders, each on an export with no history or plan, from a different angle (structure, tests and checks, contract), run by the final boss (work-6c) with the grade kit | partial | mostly | mostly | partial | partial | mostly | mostly | met | mostly | mostly | adopting | Lower band per rule; no verifier pass, which the grade file says; confirmed honest by the final boss. The one fail, from all three: the facade rise is open past its "before the beta" end. beta.1 is the API freeze, not a grade gate (the owner's early-beta rule, 2026-11-25); beta.2 ends the facade rise (OB-19), re-dates or ends the expired "before the beta" ends, and brings R1 and R4 to at least mostly. The grade file: work-6c's export at obeya-grade-b1-f8af134. |
| 2026-11-28 | a77c28e2 | three fresh blind Opus graders, each on an export with no history or plan, from a different angle, run by the final boss with the grade kit | mostly | mostly | met | mostly | mostly (allowed) | mostly | mostly | met | met | mostly | adopting | Not conformant, so below the 1.0.0 gate. Lower band per rule. The confirmed blockers were the damaged draft read as none and the industry status table in the core. The rest was documentation, the fork table, small owner moves, a FakeStore parity suite and six small security and robustness fixes. The audit found no blocker. A person confirmed the grade: the final boss ruled the verdict stands (G1). The grade is in the final boss's grade file. A fix round followed (a blind review of it found no blocker) and rc.1 is the current candidate. |
