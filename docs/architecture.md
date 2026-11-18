# How Obeya plugs into tehas and industry

Date: 2026-11-18. Status: proposal for the owner, with the decisions in
`decisions.md`. Nothing here is built yet.

Obeya is a pluggable piece. A factory works the same with it or without it,
and industry can turn it on or off per factory. It follows the pattern the
ticket wizard set in tehas-industry: its own program, run by industry, shown
on a factory's dashboard through the host bridge, reaching factories only
through industry.

## The oracle

The prototype (`prototype/index.html`) is the reference for how Obeya
behaves and looks, and `prototype/oracle/run.js` holds that behaviour as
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

- `tehas-obeya` is a program of this repository, released as industry is: a
  tag `vX.Y.Z` builds, signs and publishes it.
- Industry installs and runs it as a unit beside the workshop and the wizard
  (`industry obeya create`, as `industry wizard create`). Upgrades are the
  owner's, as for every industry program.
- Industry pins the Obeya release it runs. A new release is adopted only
  once the end-to-end tests are green with it in their manifest.

### 2. Settings in industry

Proposed, beside `[wizard]` in industry's settings (`crates/settings`):

```toml
[obeya]
listen = "0.0.0.0:8493"
url = "http://obeya.tehas"     # an origin, not on any dashboard's host
model = "…"                    # a model of industry's models.json
pool = "main"                  # the gateway pool of its model calls
attachments = true             # optional, false by default

[obeya.limits]                 # optional; defaults in the code
messages_per_10_minutes = 30   # per person
tokens_per_person_per_day = 2000000

[factories.acme-web]
obeya = true                   # optional, false by default
```

A malformed value is refused and stops the command before it touches a
factory.

### 3. Views it pushes to tehas

Industry pushes views and functions into a factory's dashboard through the
host bridge (tehas `host/docs/api.md`, "The host bridge"; tehas-industry
spec `2026-11-08-host-bridge.md`). Obeya pushes its own the same way, and
only that way.

- **The channel.** The workshop answers each factory's `/host/bridge.json`.
  Obeya serves a bridge fragment for each factory it serves
  (`GET <[obeya] url>/bridge/<factory>.json`, with industry's key), and the
  workshop merges it into its answer within the contract's limits (four
  menu items in all, the notes' length). If Obeya is down, slow or answers
  something malformed, its parts are left out and industry's answer is
  sent as it is: fail closed, and the dashboard never waits on Obeya.
- **What it can push today**, with the contract as it is:
  - a **menu** item, `{"id": "obeya", "label": "Obeya", "url": "<[obeya]
    url>/f/<factory>"}`, beside "New ticket" and "Releases";
  - **ticket notes**, a short text and a link on a ticket's card: that a
    ticket has a decision waiting in Obeya, or that a release plan moved
    it, linking to the ticket's chat in Obeya;
  - optionally the **ticket link**, so a ticket's card opens its chat in
    Obeya, when the owner prefers that to the ticket page.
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
  industry's one-use hand-off, and every call it makes to industry names the
  person, so GitHub decides what their account may do.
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
  Obeya does not grow a second wizard or a second assistant: it calls the
  wizard's service to shape and file tickets, and the assistant's turn to
  explain a ticket and offer presses.
- What both need from Obeya (the person's other chats, the attachments, the
  commands) is handed to them as context, not by giving them Obeya's store.
- Model calls go through industry's gateway, as pi's and the wizard's do.
  Obeya holds no gateway key of its own.

### 7. The person's memory

- Each person's chats are kept in a store of their own, keyed by their
  login, behind one interface in Obeya (`Memory`: add, search by words and
  by meaning, remove, clear).
- The first adapter is `vipune` with a store per person. Never the team's
  store, never yokoten.
- Removing a chat or clearing one's history removes it from the store and
  its search index in the same step.

### 8. The look

- The beesknees26 theme and the logo and logotype come from a pinned tehas
  release, pulled by a step that writes them with a manifest naming the
  tag, as `cargo xtask tehas pull` does in tehas-industry. Never edited by
  hand.
- The pages are JavaScript modules with JSDoc types checked by `tsc`, built
  on native features first (`<dialog>`, `<details>`, `inert`, the History
  API), with no framework, as the workshop's pages are.

### 9. Where the pure decisions live

The work order is industry's (`queue::rank`). So the rules that move
tickets between releases (Auto release, the refill of the next release,
epics shipping as one, the cap of ten) belong in industry's `queue` crate,
where the order is decided, with their tests. Obeya calls the route that
proposes a plan and the route that applies it. Only what is Obeya's own,
the helper's name and how a chat finds a better chat, lives here.

## Order of work

1. This repository: the prototype, the decisions and this proposal. Then
   the spec.
2. tehas: a menu item kind that opens a page of its own.
3. tehas-industry: `[obeya]` settings, the unit and `industry obeya
   create`, the key, the routes Obeya needs, the merge of Obeya's bridge
   fragment into the workshop's answer, and the release rules in `queue`.
4. This repository: the program, its pages and its memory adapter.
5. tehas-e2e: Obeya in the manifest and a run that opens it on a factory.

## Open

- Whether Obeya is a service of its own or a part of the workshop that
  ships from this repository as a crate. A service keeps it removable and
  versioned on its own; a crate saves a unit and a sign-in hand-off.
- The URL it is exposed at, and whether it is reachable outside the
  tailnet.
- The questions in `decisions.md`.
