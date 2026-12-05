# Rooms as views drawn by the industry: the Obeya-side draft

Date: 2026-12-05. This is Obeya's draft of what tehas-industry must add
so rooms land as shell-drawn surfaces, with the one ask that belongs to
tehas-factory named in A4. The programme manager carries it into those
repositories; it asks nothing of this repository's code and touches
nothing there.

It is written against the Obeya issues #442, #472, #474 and #455 and
the epic #470, the industry issues #2097, #2098, #2099 and #2103 and
the UI layer epic #2107 (all read from GitHub on 2026-12-05), D18 in
`docs/decisions.md`, and `docs/architecture.md`, sections 3 and 10.

## Where the work stands

- Rooms are designed, not built. D18 in `docs/decisions.md` holds the
  design, the prototype shows it, and the oracle carries it as designed
  scenarios. `docs/architecture.md`, "10. Rooms", holds the runner's
  design. The built Obeya serves no room page yet, and `[obeya.rooms]`
  is not in the settings yet.
- The industry is becoming the one UI layer (tehas-industry#2107,
  tehas-standard v3 rule A7): the only part that serves pages to
  people. Every other part offers an API and declares its views, and
  the shell draws them. Obeya keeps its plant and stops serving pages
  of its own (tehas-obeya#442, decided by the owner 2026-12-01).
- The industry's bases: the view list (#2097) and the A2UI renderer
  with the room's minimal core (#2099) are merged; the shell (#2098)
  and Obeya's room in it (#2103) are open.
- The owner's rule of 2026-12-05: the industry and factory APIs are
  frozen after the v2.1 betas. Obeya consumes the API as it stands
  there, and anything else becomes a proposal in that repository. This
  document is that proposal for the room.

## What each issue asks, in the person's words

**#442, the room as views drawn by the industry; the plant stays.**
Under the UI layer the industry draws every page. "Obeya keeps its
plant (chat, store, per-person memory) and its API, and declares its
views in the industry's view list. Obeya stops serving pages of its
own." Obeya's prototype, the most developed oracle prototype, becomes
the starting point of the industry's. #442 tracks the room side across
the epic's parts 2, 4 and 5.

**#472, the view list: Obeya declares the room and the ticket
placement.** Obeya answers `GET /view-list` in the public schema that
tehas-industry#2097 sets: id, title, placement, source. "It declares
the room (a factory tab) and the ticket placement." Its done-when: "an
unreadable list leaves the shell's Obeya tab absent and every Obeya
page working." A view carries titles and paths, never content:
"Nothing personal is in any declared view."

**#474, the room as a declared surface in the shell, in the renderer's
minimal core.** "Obeya publishes the room as declared surface data for
the industry's shell: the stream source, the presses and the
attachments, each named in the vocabulary of the renderer" of
tehas-industry#2099. "The shell draws the room. Obeya draws nothing
inside the shell and keeps no dialect of its own." The helper's offers
are not part of it: "They add rows to the same contract later."
tehas-industry#2103 carries the industry half.

**#455, rooms across issues and factories, where the project and
program managers live.** The owner widened D18 on 2026-12-02: rooms
are the place for internal, informal chats across issues and across
factories, and the home of the managers. Five decisions: "A blocked
cycle can get its answer in a room. It does not need a ticket for it."
"Agents may open a room." "One generic list of all open rooms, with
live data." "Transcripts are kept, for now, to see what can be made of
them." "A room across factories is seen only by people with access to
both factories' repositories." What it needs, in order: a decision
amending D18 with the five points, with the prototype's rooms
scenarios changed in the same pull request; the project manager of
each factory and the industry's program manager joining rooms as
participants, the names `manager:project:<factory>` and
`manager:program`, from the messages and managers plan
(tehas-factory#3438); the rooms runner unchanged in kind, its access
check reading both repositories' access from industry; and an answer
to where the live list is drawn, "in Obeya's views for the industry's
UI layer (#442), or by the industry".

**Epic #470, the frame.** Obeya 2.0.0 is a clean UI through the
industry's shell and a clean annex cut. What stays in the plant, by
its own words: "Chat store and lines, attachments and blobs,
per-person memory, the shared memory, commands, search and debug
output. No part of it is ported into the industry." Each part opens
only after its industry base lands and the go-ahead is given, and
"Obeya never blocks the industry's work."

## What Obeya does and owns: the room's plant stays here

Everything about the room that is not drawing stays in Obeya.

- The room's store. A room is a shared chat: its lines, the brief made
  from the tickets alone, one helper per ticket or epic with a flora
  name unique in the room, the lead, the unread marks, the closing,
  and the removal wording that replaces a removed person's lines
  (D18). Transcripts are kept here (#455, point 4), in the chat store,
  beside the rest of the plant.
- The presses. A room's helpers never act; their tools are read tools
  only. The lead's asks carry ordinary presses, "each an industry
  press Obeya already knows", and a press on one is made by a person,
  through Obeya, as that person, over the industry port (D19).
  Opening, inviting and closing are Obeya's own actions on its own
  store, and opening becomes an action an agent may take (#455,
  point 2) through the same door.
- The runner. `obeya-rooms` is Obeya's program, released with Obeya
  and run by industry as a second unit beside it (`industry obeya
  create` installs both, architecture, "10. Rooms"). Only Obeya
  reaches it, over a local socket; each room is one durable
  conversation, each wake one checkpointed task; model calls go
  through industry's gateway; the limits come from `[obeya.rooms]`
  and fail closed. Installing and running it is the industry's part,
  asked in A6; its limits table is asked in A5. None of it moves
  into the shell.
- The privacy rules. The brief is made from the tickets alone, never
  from anyone's own chats or memory; nothing of a room goes into the
  host bridge; a declared view carries titles and paths, never
  content (#472). What the shell may show about a room is what the
  declared surface says, and the person's access decides the rest.
- The access decision. Who may read a room across two factories is
  Obeya's decision, made from industry's answers about the two
  repositories' access (#455, point 5).

What Obeya gives up is drawing. Once #474 lands and the two halves
are proven together in the shell, the shell draws the room from the
declared surface. Obeya's own room page and its stream retire only
with the epic's part 5 (#476), when the old addresses read as gone.

## What the industry's shell must draw and declare (the proposal)

1. The Obeya tab on a factory comes from the declared list, not from
   the shell's own code. Obeya answers the view list with the room as
   a factory tab and the ticket placement (#472), in the schema of
   #2097: "id, title, placement (a menu, a factory's tab, a ticket)
   and source (an A2UI surface from the part's API, or a plugin
   view)". The shell draws it as it draws every annex's views. The
   done-when of #472 is a shell rule too: an unreadable list leaves
   the tab absent and every other page working.
2. The room page is drawn from declared surface data only. The
   renderer's minimal core for the room is "the live stream, the
   presses and the attachments" (#2099); the shell draws those, and
   Obeya "keeps no dialect of its own" (#474). If a row of the room
   needs a word the catalog lacks, the word is added to the catalog,
   which the industry owns, never as a private format.
3. The live list of rooms: Obeya declares it, the shell draws it.
   This answers the open question of #455 with a recommendation. The
   list is Obeya's own data: the count of open rooms, "Talking" while
   one talks, the unread dot, and the rooms themselves, now one
   generic list with live data (#455, point 3), no longer seven at
   most. Under one UI layer the shell draws it from the declared
   view's source, the way it draws any A2UI surface; a room-specific
   drawing inside the shell would put Obeya's knowledge in two owners'
   hands. The pinned foot placement of D18 belongs to the bottom area
   of the navigation vocabulary of tehas-industry#2227, with the
   entry saying what it is and the live rows coming from Obeya's
   source.
4. The managers as participants are drawn by the shell, not judged by
   it. The project manager rows and the program manager join rooms as
   participant lines in the room's stream, from Obeya's store
   (#455). Who holds those roles comes from the messages and managers
   plan (tehas-factory#3438); the shell needs no new knowledge of
   managers.
5. The helper's offers wait. They are not in the minimal core; they
   "add rows to the same contract later" (#474), under the same rule:
   the catalog in the industry owns every word the shell draws.

## What is consumed of the frozen v2.1 API, and the additions asked

Consumed unchanged, as it stands there after the v2.1 betas:

- the view-list schema of #2097, as written;
- the renderer and catalog of #2099, including the room's minimal
  core rows;
- the shell and navigation of #2098 and #2227, as they land;
- the sign-in hand-off, every press as the person, the live stream of
  ticket changes that wakes rooms, and the model gateway, all as
  Obeya already calls them (D19);
- the host bridge as it is, frozen legacy: the room sends it nothing.

Additions asked. Each is additive, expand then contract, and each
becomes a proposal opened and gated in the repository that owns what
it asks: tehas-industry for A1, A2, A3, A5 and A6, tehas-factory for
A4. If one is refused, the matching part of the room waits; the
industry is never blocked.

- A1. A declared surface stays live: the shell, or industry's own
  stream (#2101), carries Obeya's stream for a declared surface
  behind the annex key, so the room, its presses and its attachments
  work in the shell as they do on Obeya's own room page, and the
  stream ends the moment Obeya learns of a refused read (#470). One
  channel is named, not both.
- A2. The bottom area of #2227 covers a pinned item that carries a
  count and states ("Talking", the unread dot) with its declared
  view, for the Rooms button at the foot of the column. If its
  vocabulary already covers this, A2 asks nothing.
- A3. A pair access check: "both factories' repositories" access for
  a room across factories (#455, point 5), read fail closed. If
  reading each factory's access with today's route is enough, A3
  asks nothing; which route answers it is the industry's call.
- A4. The manager identities of tehas-factory#3438 stay reachable to
  Obeya through the API as it stands, so the room can draw its
  manager participants. This ask goes to tehas-factory, where that
  plan lives; Obeya reaches the identities only as it reaches every
  factory thing, over the industry's API.
- A5. The `[obeya.rooms]` settings table in industry's settings,
  beside `[obeya]` and `[obeya.limits]` (architecture, sections 2
  and 10): `enabled`, `daily_tokens` and `open_max`, read fail
  closed. Industry's `[obeya]` table refuses unknown keys and sits
  on the frozen surface, so the table is asked as its own addition,
  never as keys under `[obeya]`. When tehas-industry#2155 lands,
  Obeya's tables there move under `[annex.obeya]`, and this one
  with them.
- A6. Industry running `obeya-rooms` as a second unit: `industry
  obeya create` installs it beside Obeya and keeps it running, as
  architecture "10. Rooms" already describes ("industry obeya create
  installs both"). Its state stays in Obeya's state directory, and
  Obeya stays the only one who reaches it.

None of these changes an existing name, field or status. Within the
freeze, the core's APIs are add-only within a major (#2107), and
that is what A1 to A4 do. A5 and A6 are additive in the same shape:
a settings table and an installed unit beside the ones there, never
a changed key, name or status. The room's vocabulary is the
renderer's, and every word in it stays the industry's knowledge, not
Obeya's.

## Landing order across the two repositories

1. Industry: the shell (#2098) lands, on the merged view list (#2097)
   and renderer (#2099).
2. Obeya: #472, the view list. Obeya answers `GET /view-list` with
   the room and the ticket placement; its scenarios join the oracle
   in the same pull request, prototype first. Its gate: industry
   #2097 landed, plus the per-pull-request go-ahead.
3. Obeya: the room built. The decision amending D18 with #455's five
   points, the prototype's rooms scenarios changed in the same pull
   request (hard rule 1); then the room's store, pages and presses;
   then the runner, once the industry has A5's `[obeya.rooms]` table
   and installs the unit of A6. Until both are there, no runner
   starts, and rooms fail closed the way architecture "10. Rooms"
   sets for an away runner.
4. Together: tehas-industry#2103 and Obeya #474. Obeya publishes the
   room as declared surface data; the shell draws it; the stream, the
   presses and the attachments work there as they do on Obeya's own
   room page; with the views absent the shell's Obeya tab is absent
   and nothing else breaks. The two halves are proven together in
   the shell before anything retires.
5. Later, in the epic's order: the ticket as a shell surface (#475),
   the helper's offers as added rows in the same contract, and the
   page deletion and stream retirement (#476) once the shell is
   proven.

Obeya never blocks the industry's work: each part opens only after
its base lands and the go-ahead is given (#470).

## Open, carried from #455

The rooms' scopes (per issue pair, per factory pair, per industry),
how long a transcript is kept and what is scrubbed from it, and how
an answer in a room releases a held cycle stay open with the owner,
with tehas-factory#3438 and tehas-industry#667. None of them changes
what the shell must draw; they change what Obeya keeps, and for how
long.
