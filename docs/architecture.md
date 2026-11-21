# How Obeya plugs into tehas and industry

Date: 2026-11-18. Status: proposal for the owner, with the decisions in
`decisions.md` and the details in `specs/2026-11-18-obeya.md`. Built on
branches in tehas, tehas-industry and here, none merged yet
(`handover.md`). Where an assumption (A1 to A22) or a call made while
building (B1 to B19, both in `decisions.md`) changed this page, it is
named.

Obeya is a pluggable piece. A factory works the same with it or without it,
and industry can turn it on or off per factory. It follows the pattern the
ticket wizard set in tehas-industry: its own program, run by industry, shown
on a factory's dashboard through the host bridge, reaching factories only
through industry.

## The oracle

The prototype (`prototype/index.html`) is the reference for how Obeya
behaves and looks, and `prototype/oracle/scenarios.js` holds that behaviour as
named scenarios with checks. The built Obeya's end-to-end tests replay the
same scenarios against its pages. A behaviour changes in the prototype, its
scenario and `decisions.md` first, then in the build.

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
6. **Removable.** Turning Obeya off for a factory removes its menu item and
   nothing else. It writes nothing into a factory's `live/`, so nothing is
   left behind pointing at a service that is gone.

## The pieces

```
  person ──► factory dashboard (tehas) ── menu item "Obeya" ──┐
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
  (`industry obeya create`, as `industry wizard create`). Upgrades are the
  owner's, as for every industry program.
- Industry pins the Obeya release it runs (`[obeya.release] tag`) and
  checks its minisign signature with Obeya's own public key, a file in the
  settings repository (`[obeya.release] key`, B1). `industry obeya create`
  downloads, checks and unpacks it; `industry upgrade` does not move the
  tag. A new release is adopted only once the end-to-end tests are green
  with it in their manifest (tehas-e2e is not started).

### 2. Settings in industry

Beside `[wizard]` in industry's settings (`crates/settings`), as built on
`obeya/access` and `obeya/install`:

```toml
[obeya]
listen = "0.0.0.0:8493"
url = "http://obeya.tehas"     # an origin, not on any dashboard's host
model = "…"                    # a model of industry's models.json
pool = "main"                  # the millwright's pool: Obeya shares its gateway key
attachments = true             # optional, false by default
memory = "local"               # optional; "vipune" once its adapter is built
experimental = true            # optional, false by default: the debug output (D17)

[obeya.release]                # industry's alone; never in Obeya's config.json
tag = "v0.1.0"                 # the release of tehas-obeya to run, vX.Y.Z
key = "obeya-minisign.pub"     # Obeya's public key, a file in the settings repository

[obeya.limits]                 # optional; defaults in the code
messages_per_10_minutes = 30   # per person
tokens_per_person_per_day = 2000000

[workshop]
obeya = true                   # optional, false by default (A17)
```

A factory's own `factory.toml` may set `[workshop] obeya` to override
industry's, as `[workshop] wizard` works today. Industry has no
`[factories.<name>]` table.

A malformed value is refused and stops the command before it touches a
factory. Obeya needs a host of its own: industry refuses an `[obeya] url`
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
  - a **menu** item, `{"id": "obeya", "label": "Obeya", "url": "<[obeya]
    url>/f/<factory>/"}`, beside "New ticket" and "Releases". Until tehas
    has a menu item that opens a page of its own, it opens in the dock,
    where Obeya shows "Open in a full page" (A18). tehas's branch
    `host-bridge-page-items` adds `menu[].open = "page"`; industry sends
    it once it vendors a tehas release with it;
  - **ticket notes**, a short text on a ticket's card, from the ticket's
    state only (a question waits, a run stopped). tehas refuses `http://`
    note links, so the workshop links each note to
    `/host/obeya/ticket/<n>` on the factory's site, which answers 303 to
    the person's chat about the ticket, `<[obeya] url>/f/<factory>/t/<n>`
    (A19);
  - optionally the **ticket link**, so a ticket's card opens its chat in
    Obeya, when the owner prefers that to the ticket page.
- **Taken strictly.** The workshop polls the fragment in the background
  and takes only the menu item labelled Obeya at its exact address and the
  two note texts the spec names, from a fragment at most 120 s old. Obeya
  sends notes only from a fresh read of the tickets (B8).
- **Public by construction.** The bridge's answer is the same for every
  visitor of the dashboard, so nothing personal goes into it: no chat's
  words, no person's name, no count of one person's chats. A note says
  that something waits and links to it; what was said stays in the
  person's chat, behind their sign-in.
- **Messages** to a factory as a whole go by `tehas host-message` through
  industry, as industry's alerts do, never by the bridge.
- **New kinds of view** go to tehas as asks, never as patches: first a menu
  item that opens a page of its own rather than the dock, since Obeya is a
  full page. A new bridge field is added to tehas's contract and samples,
  pulled into industry with `cargo xtask tehas pull`, and only then sent.
- The workshop's landing page links each factory's Obeya too.

### 4. Who is signed in

- The person signs in through industry's GitHub sign-in, as on the ticket
  page and in the wizard. Obeya holds a session of its own, made from
  industry's one-use frame hand-off (`/auth/frame`, then `/obeya/take`),
  kept in memory behind a host-only cookie, `obeya_session`, so a reload
  keeps the view (A5). Every call it makes to industry names the person,
  so GitHub decides what their account may do.
- Obeya never sees a GitHub token. Industry's App key stays in the workshop.

### 5. Talking to industry

- Obeya calls the workshop's routes with a key of its own
  (`INDUSTRY_OBEYA_KEY` in industry's Secrets) and the person's session,
  as the wizard calls `/wizard/` routes today.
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
  prompts, and tools that call industry's `/obeya/*` routes.
- Obeya still grows no second wizard or assistant where it counts: filing
  goes through industry's filing code (`/obeya/f/<f>/file`), and every
  press is industry's ticket press (`/obeya/f/<f>/ticket/<n>/act`), the one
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

### 8. The look

- The beesknees26 theme and the logo and logotype come from a pinned tehas
  release (v1.0.0-beta.7, A20), pulled by `scripts/tehas.py`, which writes them
  with a manifest naming the tag in the format `cargo xtask tehas pull`
  uses in tehas-industry (B2). Never edited by hand.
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
  The kit is pulled with `scripts/tehas.py`; until a signed tehas tag holds
  it (v1.1.0), it is a development pull of tehas commit `0377f3d8`, which
  the gate refuses, so this cannot merge until it is pulled again from that
  tag. The page runs under `script-src 'self'` with no inline script.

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
  beside it (`industry obeya create` installs both). Only Obeya reaches it,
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
