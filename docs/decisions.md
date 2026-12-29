# Obeya: decisions so far

Date: 2026-11-18. Status: notes from the mockup sessions with the owner, the
input for the spec (`docs/specs/2026-11-18-obeya.md`). Prototype:
`plugin/room/prototype/index.html`. The open questions were settled for now by
assumptions, listed under "Assumed, for the owner to confirm" at the end.

## What it is

- The name: **Tehas obeya**. The top bar has the brand as the factory
  dashboard's header does: the tehas logo (`favicon.svg`) and the logotype
  (`tehas-logotype.svg`). It had "OBEYA" as a product tag in small capitals
  beside them; the owner took it out on 2026-11-20. The page title is
  "Tehas obeya". Obeya vendors the tehas files itself,
  by a pull step with a manifest, never by hand. Since OB-22 the pin is
  tehas's signed tag, at the signed factory kit v2.0.0 since 2026-12-02 (v2.0.0-rc.1 before it that day, v2.0.0-beta.2
  from 2026-11-30, v2.0.0-beta.1 from OB-35),
  and each beta takes tehas's newest signed tag (A20, D23; before OB-22,
  one unsigned commit of tehas's v2 branch). Obeya 1.0.0's kit: D23 (the
  owner, 2026-11-29).
  Obeya is the Toyota "big room" where people see how the
  work stands, talk it through and decide where it goes. It sits beside
  yokoten, from the same vocabulary.
- A page per factory at `<[obeya] url>/f/<factory>/` (assumed, A3): a
  chat-focused place where a person sits in and works. Every view on it has
  a URL of its own (the owner's rule; the list is in the spec, A4).
- The chat is the ticket wizard and the ticket assistant in one place, not
  the millwright. With no ticket picked it is the wizard; with a ticket or an
  epic picked it is the assistant.
- The beesknees26 tokens, light only. No dark mode toggle on this page.
- Tone: polite and professional, short and plain. No exclamation marks,
  no "glad to help", no apologies or praise. No code names, routes or
  timings in what it says.
- The words stay tracker-agnostic: "File 4 tickets", "Open the issue",
  "not filed yet". The page never names GitHub, though industry files to it
  underneath. (The wizard spec's "File it on GitHub" changes with this.)
- The person is named by their GitHub login: `@login` in the chat, the plain
  login in the top bar.

## People, chats and helpers

- **Each person has their own history.** Chats, drafts, pins, anchors and
  recently opened tickets belong to one GitHub login.
- **Chats are one-to-one,** between a person and their helper. Rooms (D18)
  are the one kind of chat that is shared, and draw on no one's own chats.
  No one else reads a person's own chats, the helper included when it works in another person's chat.
  A chat id that is not the person's own, one a shared command shows
  included, gets "Chats are one-to-one, so that chat is not shared here."
  The same words go for an id that names no chat, so they never say whose
  a chat is or whether it exists (C1).
- **A person's helpers share that person's memory.** Every helper working
  in one person's chats can read and search all of that person's chats,
  not only the one it is in. The chats are kept in a memory store per
  person: `vipune` (the team's memory today) or something like it, but in a
  store of the person's own, keyed by their login. Never the team's store,
  never yokoten, and never readable by another person or another person's
  helpers. Clearing one's history empties it too.
- Each chat has an **id** (nine lowercase letters and digits with at least
  one letter, so it never reads as a ticket number) and its helper a
  **name**. Together they are written `Mustikka#s6jm98q59`; that is what
  copying a chat gives, and a mention works as `Mustikka#s6jm98q59` or
  `#s6jm98q59`.
- Copying works over plain http too (the tailnet is not https): a selected
  field where the clipboard API is missing, as the chat page does, and the
  page says it copied only when it did.
- **Helper names** come from a fixed list of Finnish flora, as release names
  come from fixed lists of adjectives and animals: one word in the basic
  form (Puolukka, Mustikka, Karpalo, Horsma, Käenkaali). No word in the
  list may be a first name or a surname: the list is checked against the
  Finnish name registers (DVV's open data of first names and surnames) and
  reviewed by hand, which rules out Kanerva, Lilja, Ruusu, Vuokko, Kielo,
  Hilla, Kaisla, Minttu, Sara, Koivu, Kuusi, Mänty, Tammi, Pihlaja and the
  like. Nothing poisonous, invasive or unpleasant to say either. The pick is
  a pure function of the chat id, avoiding a name already used by one of
  the person's chats while any is free.
- **Every chat is aware of all the person's chats.** When something is
  raised in a chat that fits another one better (by ticket, title or
  meaning), the helper points there and offers to continue there, which
  takes the message over to that chat and answers there, or to keep it where it is.
- **Mentioning a chat** (`#k7m2q9x4a`) in another of one's own chats points
  the helper at it (it could find it in the person's memory anyway), and
  the mentioned chat gets a backlink note. Another person's chat id gets a plain answer that it is not
  shared.
- The helper can **suggest moving a related ticket** to where it belongs:
  send the message to that ticket's chat, or start a chat about it.
- **Ticket numbers and chat ids** in what the helper says are links to the
  ticket's chat or the chat.

## Messages

- **Markdown is always shown formatted,** in what people type and in what
  the helper answers: bold, italics, code, code blocks, lists, quotes,
  headings and links. It is escaped first, so no markup gets in; mentions
  and ticket numbers still become links, but not inside code.
- **Every message and every code block has a copy button.** A message
  copies as it was written (its Markdown); a code block copies its code.

## Commands

- Typing `/` in the message box opens an autocomplete of commands; `#`
  suggests tickets and one's own chats.
- Built in: `/new`, `/needs`, `/status`, `/find`, `/define`, `/commands`.
- People define commands: a name and the text it runs, as one would ask it
  in a chat (`/define check: …`, or the Commands view). A command is the
  person's own until they share it with the team; a shared command shows
  who made it (`/check`, from @bobby), and not the chat it was made in
  (D21). Using it runs it in one's own chat.

## Files

- Attachments are optional, a factory setting. When on: a paperclip in the
  message box, drag and drop, and paste. Up to 10 MB a file. Each file shows
  that it is uploading; a message waits for its files. Files stay in the
  chat, and go to a ticket's logbook only when the chat is added to it.
  The workshop's existing attachment handling (`crates/workshop/src/attach.rs`)
  is the starting point.

## The wizard

- Asks first: an idea for something new or better, or something not working.
- Names the existing part an idea touches, and offers to add it to an epic.
- Splits an idea bigger than one piece of work into sub-tickets
  automatically. A problem stays one ticket. The person can untick a
  sub-ticket or keep it as one ticket.
- Nothing is filed until the person presses "File N tickets" (the wizard
  spec's anti-goal holds). One press files the parent and every
  ticked sub-ticket, linked as sub-issues. Into an existing epic, the
  sub-tickets join the epic as its parts and no parent is filed, as the
  prototype's `fileDraft` has it (B13).
- N is the number of issues the press files (C2): the parent and the
  ticked sub-tickets for a new idea, only the ticked sub-tickets when they
  join an epic. A press that files one issue reads "File the ticket".

## The assistant

- Reads and explains; offers presses as buttons the person makes. Writes
  nothing on its own.
- **Work in progress is frozen.** While a ticket is being planned or built,
  nothing pulls it from the production line: no hold, for it or for its
  epic, and its text stays as it is. Its place in line and its release stay
  the person's to change (D5). Its chat says so. People can
  still ask about the work and get an answer at once, from where it stands,
  with an estimate (D6). A change they ask for is kept and answered in the
  same thread when the work is done.
- When a ticket's status changes, it says so in that ticket's thread, in the
  chat that filed it, and in a chat about its epic. A chat not open is marked
  unread and comes to the top.
- **Add to the ticket** (owner, 2026-11-19). The helper may offer a press
  "Add to the ticket" that adds a point agreed in the chat to the ticket's
  text, as the person, so a later refine uses it. Why: the factory's refine
  reads only the ticket's title and text, never its comments, so a rule
  settled only in the chat never reaches it. The rules:
  - The line that offers the press shows the exact point it adds before
    the person presses. Nothing is written without the press.
  - The point goes under a short heading, "## Agreed in the chat", one
    bullet a point. When the heading is there, the bullet goes under it.
    The text already there is never rewritten.
  - Refused while the ticket is frozen, being planned or built, or its
    epic is: the same rule as a hold (A13, D5), with a plain sentence:
    "#428 is frozen while its epic is being worked on, so its text stays
    as it is until that ends."
  - Changing the text ends any earlier go-ahead, as the factory already
    treats a text change, and the helper says so in one plain sentence when
    it offers the press.
  - The words are tracker-agnostic and plain. Nothing personal beyond what
    the person pressed reaches the tracker.
  - A point is at most 500 characters, one or two sentences, written by
    the helper as the person would write it, from this person's chat
    only, never quoting another person.

## Releases and the work order

- Three releases, in industry's words and the ticket state spec's
  (option A, decided by the owner, 2026-11-19): **current**, the latest
  release's minor, which takes patches; **next**, the minor the factory
  works toward; and the **backlog**, a release that already has its name
  but can hold any number of tickets. The Milestones button names the
  current release; before the first release there is none, and nothing
  moves into it. "live" is no release name.
- Every ticket is always in a release. A ticket in none joins the backlog,
  at the end of its line.
- **An epic ships as one.** All of an epic's tickets are in one release.
  Moving any of them, on the board or from a chat, moves the whole epic; a
  ticket the wizard adds to an epic joins the epic's release.
- The order of tickets within a release is the order the factory works in.
  People set it on the Milestones board by drag and drop, or with the arrows
  and the release picker on each card.
- Auto release proposes a plan; nothing changes until the person applies it.
  It fills next only, up to 10 open tickets; the backlog keeps the rest.
  What is in current stays there: a person pulls a patch into current, by
  a drag or the release picker, and Auto release never fills it. In next
  and the backlog, an epic with any part under way or finished stays where
  it is, whole; the rest move as units (a ticket, or an epic). Urgent units
  go first, into next while it has room, else to the front of the backlog;
  the rest keep their order, into next while it has room, else to the
  backlog. There are no waves between two minors. An epic bigger than the
  room goes into next only when nothing else is in it. The planner is a
  pure function with its own tests (AGENTS.md rule 4), in industry's
  `queue::release::auto`.
- **Refilling the next release.** When a release is completed and the next
  release holds nothing, the factory fills the next release from the
  backlog (as built, industry's milestones pass does it as the App, B4) with 1 to 10 tickets, by the same rules as Auto release: urgent
  first, then the work in order, epics whole. It does this only when no person has explicitly
  chosen tickets for the next release. A ticket counts as chosen when a
  person put it there (a drag, the release picker, Auto release applied by a
  person, or the wizard's "add it to" an epic in that release); a ticket
  that landed there by the default rule does not.
- Ready to merge and finished tickets show in one "almost done" green on the
  board, apart from the stage colours.

## Search

- Search covers only the factory's tickets (the public issues) and the
  person's own chat history. Never another person's chats.
- **The helper keeps searches private too.** What it reads, recalls or
  answers with comes only from the person's own chats and memory and the
  factory's tickets. It never quotes, summarises or hints at another
  person's chats, memory or searches, even when asked, and its answers never
  carry one person's private words into another person's chat.
- **Search by meaning.** Besides exact words, search finds what means the
  same (semantic search, as the person's memory store gives): "slow" finds
  "Faster first load". Exact matches come first; matches by meaning are
  marked "related". Ticket numbers and chat ids match exactly only.
- **One's own chats come first.** Search lists the person's own chats
  above the factory's tickets, in the top bar's results and in the search
  list: a search's list whose address names no group shows the chats.
  Within each, exact matches still come first and matches by meaning after,
  marked "related". Decided by the owner, 2026-11-19.

## Feel

- **Everything shows it is busy.** A press greys out and turns until the
  answer is back, and a second press does nothing. Lists, menus, the ticket
  view and the board show placeholder rows while they load. Search says it
  is searching; the board says when a move is saved.
- **Work goes on in the background.** Switching chats does not stop what a
  chat was doing, however long its answer takes; its row shows it is
  working, and when it finishes the chat is marked unread and a note offers
  to open it. If the answer needs a decision (a question with choices, a
  draft to file), the chat goes under Needs you with the shaking reminder,
  as a chat left with a choice open does.
- **Native features first:** `<dialog>` for every modal, `<details>`,
  `<select>`, form validation, `inert`, the History API, the Web Animations
  API. A custom widget only where the platform has none.

## The page

- Top bar: the factory name; Tasks, Milestones and Pinned chats, each a
  button that opens a mega menu (three items per column, "View all" into the
  sortable list); search; the account menu.
- Tasks and Milestones show a thin bar in the stage colours while closed.
  Either can be anchored as a band under the bar, per person.
- Side: New chat, Needs you (with a shaking reminder for a chat left with a
  choice open), and Chats | Tickets. Tickets is the person's recently opened
  tickets.
- **Removing is removing everywhere.** Removing a chat, or clearing one's
  history, takes it out of the search index and the person's memory store
  at once: nothing removed turns up in a search or in a helper's answer
  afterwards.
- Chats can be pinned (up to five) and removed. Removing says the chat is
  not on the tracker or in a logbook; a ticket chat can be added to its logbook
  first.
- The account menu: sign out, and clear one's own history, confirmed
  separately.
- A ticket's chat holds only the conversation and its progress line. The
  ticket view is where its actions are: the presses that fit its state (try
  again, approve, answer, open the pull request), move to the front, and its
  release. The Milestones board sets order and releases too.
- The chat's header opens the whole ticket: text, progress, comments, and a
  link to open the issue. Epics wear a marker wherever they are listed.
- No back arrow: earlier chats are in the side's Chats list, as in other
  chat apps. Each chat opened is still a history step, so the browser's
  back works.
- The foot is the dashboard's (business.css), in the slim form of the
  workshop's full-height pages (chat.css, `foot slim`): one quiet line,
  "tehas industry v<version>", as every workshop page has.
- Motion, beyond the theme's busy signs: the reminder shake and the pin's
  flight to Pinned chats, both off where motion is reduced.

## Addresses and names in the prototype

Decided on 2026-11-18, with A4 and A20, and made in the prototype and the
oracle in the same pull request (AGENTS.md rule 1).

- **Every view has an address.** The prototype reads it on load and on
  back or forward, and writes it with the History API: a new view pushes a
  step, a change within one (sorting, filtering, typing a search, closing a
  dialog, proposing a plan) replaces the step it is on. A reload lands on
  the same view.
- **The prototype carries the route after `#`.** It is one static file,
  served by any static server (`python3 -m http.server`), which knows no
  paths of the page's own. What follows the `#` is exactly what the built
  page has after its base, `/f/<factory>`:

  | Prototype | Built |
  | --- | --- |
  | `index.html#/` | `/f/<f>/` |
  | `index.html#/c/<cid>` | `/f/<f>/c/<cid>` |
  | `index.html#/t/<n>?view=ticket` | `/f/<f>/t/<n>?view=ticket` |
  | `index.html#/?view=milestones&plan=auto` | `/f/<f>/?view=milestones&plan=auto` |
  | `index.html#/?list=stage&stage=review&sort=at&dir=desc` | `/f/<f>/?list=stage&stage=review&sort=at&dir=desc` |
  | `index.html#/?q=slow` | `/f/<f>/?q=slow` |
  | `index.html#/t/<n>#m-<seq>` | `/f/<f>/t/<n>#m-<seq>` |

- **A ticket's or an epic's chat is named by its number,** `/t/<n>`, from
  wherever it is opened; `/c/<cid>` of such a chat is rewritten to it. A
  chat of one's own without a ticket is `/c/<cid>`. A new chat is the base
  until its first words name it, and then becomes `/c/<cid>`.
- **Search words are in the address only while their results show.**
  A click outside folds the results and takes `?q=` out; back in the box,
  they show again and the words come back. A search's "View all" is
  `?list=search&in=chats|tickets&q=<words>`; without `in` it is the chats.
- **A chat the address names but the person does not have** shows "This
  chat is not here." with a link to a new chat. Unknown keys and values
  drop out of the address.
- **Anchors and recently opened tickets** are in an object in the page
  that stands in for the person's store on the server, never in browser
  storage. The prototype has no server, so a reload starts it afresh, as
  it starts the sample world; the seeded chats keep fixed ids, so their
  addresses hold across a reload. A chat made after loading is gone after
  a reload, as on a server that restarted, and its address then says so.
- **Every class, id, data attribute and custom property the prototype adds
  starts with `obeya-`**, as the spec's table says. `topbar`, `mark`,
  `panel`, `panel-head`, `foot` and `slim` keep their names, to wear the
  vendored business rules, as do the theme's tokens and the logo's own
  `bit-column` drawing. Bold in Markdown is `strong`, and nothing inside
  inline code is formatted. Ticket and chat references, in a person's
  words and in the helper's, are links to their addresses. Chat ids always hold a letter, and new ticket
  numbers skip the ones the sample already has.

## Open questions, assumed for now

Each was settled by an assumption below, for the owner to confirm.

- The per-person memory: a store of Obeya's own per login first, `vipune`
  later behind a setting; chats kept until the person removes them
  (A7).
- One set of words has to win for the latest released minor, "current" or
  "live". Settled by the owner, 2026-11-19, in favour of the ticket state
  spec: current, next and the backlog, as industry names them (A8, option
  A).
- The refill's size and who is told (A10). Confirmed by the owner,
  2026-11-19.
- The new backlog's name when a release completes: it keeps its name and
  is retitled one minor up (A9). Confirmed by the owner, 2026-11-19.
- Where chats, pins, anchors and recent tickets are stored: in the
  person's store on Obeya's server, never in browser storage (A4, A7).
- What makes a ticket urgent (A11).

## Assumed, for the owner to confirm

Made on 2026-11-18 while the owner was away, from the code, the documents
and the prototype. The spec gives the reason for each.

- A1. Obeya is a service of its own, run by industry as the wizard is:
  `tehas-obeya serve --config --state --secrets`, exit codes 0/1/64/78.
- A2. Rust on industry's stack, with no dependency on industry's private
  crates.
- A3. The address is `<[obeya] url>/f/<factory>/...`.
- A4. Every view has a URL: `/f/<f>/`, `/c/<cid>`, `/t/<n>`, `#m-<seq>`,
  `?view=ticket|milestones|commands`, `?list=…`, `?q=…`. Anchors and recent
  tickets move to the person's store on the server.
- A5. Sign-in by industry's frame hand-off, then Obeya's own session in a
  host-only cookie, `obeya_session`.
- A6. The helper runs in Obeya, through industry's gateway, with tools
  that call industry's `/obeya/*` routes. Every press is industry's ticket
  press, the one the ticket page makes.
- A7. Memory behind one interface; first a SQLite store per login with
  word and related search; `vipune` later behind a setting. Chats are kept
  until removed.
- A8. Replaced by the owner's option A, 2026-11-19 (tehas-industry's
  `docs/plans/2026-11-19-v1.0.0.md`, "One milestone model"). The words are
  industry's: current is the latest release's minor, which takes patches;
  next is the minor worked toward; the backlog is the last open one. Live
  goes as a release name, and Obeya's old next, a later milestone that
  industry 1.0 no longer keeps, merges into the backlog. Industry's slots
  map one to one onto Obeya's words. Obeya's API carries the words, so it
  breaks: a ticket's `release` and the `release=` filter are
  `current|next|backlog|null`, and the `to` of `POST
  /api/f/<f>/releases/move` keeps `current|next|backlog`, where current is
  now the patch release. Auto release fills next only, up to 10 open
  tickets, then the backlog, with no waves.
- A9. Confirmed by the owner, 2026-11-19. When a minor is released, the
  old next becomes current, the backlog keeps its name and moves one minor
  up, and a fresh next is made. A patch rolls nothing.
- A10. Confirmed by the owner, 2026-11-19. The refill takes as many
  tickets as the completed release shipped, 1 to 10, and is told as a note
  in the chats about the tickets it moved.
- A11. Urgent: a problem, a paused or stopped run, a wait on a person other
  than approval, or the label `urgent`. Waiting for approval alone is not
  urgent.
- A12. Approve is start.
- A13. Work in progress is frozen in industry's queue rules too, for a
  ticket and its whole epic, so the millwright's moves keep it as well.
  Amended by D5: a person's own moves of frozen work are taken.
- A14. A millwright pin still ranks first; Obeya shows it as "Pinned to the
  front" and does not count it against the cap.
- A15. A comment on a ticket with an open millwright ask counts as its
  answer; Obeya says so and offers the ask's choices.
- A16. Millwright actions are shown in the chats, recognised by its
  markers, never by login. Obeya never hides or reverses them.
- A17. The switch per factory is `[workshop] obeya = true`, overridable in
  a factory's own settings, as the wizard's is.
- A18. The Obeya item opens a page of its own: the bridge sends it with
  `open: "page"`, which tehas 2.0's menu items take. Should Obeya be shown
  in a frame all the same, it shows "Open in a full page".
- A19. Bridge notes link through the workshop to `/f/<f>/t/<n>`, and come
  from ticket state only.
- A20. The look: vendored tehas files, the kit as pinned on this branch
  (since OB-22 tehas's signed tag, v2.0.0-beta.1 since OB-35, v2.0.0-beta.2
  since 2026-11-30, v2.0.0-rc.1 and then v2.0.0 since 2026-12-02, then
  tehas's newest signed tag at each beta, D23); `obeya-` in front of
  every class, id, data attribute and custom property Obeya adds; the
  prototype and the oracle renamed in the same pull request; cascade
  layers.
- A21. Markdown: one pure module, escaped first, nothing formatted inside
  inline code, bold as `strong`, ticket and chat references as links.

- A22. When a ticket reaches the ready stage ("Ready to merge"), its chats
  get one line with the link to try it, when the factory's preview of the
  pull request is up; with no preview reported, the line has no link.
  Decided by the owner, 2026-11-19. The prototype has it: its sample
  tickets carry the preview of their pull request, the sample news moves
  #440 to ready with its preview up and #427 with none, so both lines
  show, and the ticket view offers "Try it" beside "Open the pull
  request". The scenario "the news: comments wait for the work, and a
  ticket ready to merge says to try it" checks it. A preview that comes up
  later, and telling each address once, are the spec's and not shown in
  the prototype. Built: industry gives N3 and N6 `preview: {"url",
  "state"} | null` from `tehas status --json`'s `previews` through the
  factory API (`obeya/refill`, `fc53bfcf`), and the program tells it as
  the spec says, with the pure decisions in `decide.rs` and the
  prototype's scenario passing against the built pages. A preview counts
  as up only while its state is `serving` and its address is plain `http`
  or `https`. On a real factory the link waits for a tehas release with
  `previews` in `tehas status --json` (tehas#2507, merged); until then the
  line says only "#431 is ready to merge."

- The vendored tehas files carry tehas's new wordmark (tehas#2494); the
  prototype's inline wordmark is the same file. Owner, 2026-11-19. They
  were pinned to tehas's betas then; Obeya 1.0 wears tehas 2.0's, as
  pinned on this branch until the trio (D23).

## As built, for the owner to confirm

Calls made while building on 2026-11-18, where the build differs from the
spec's first draft or settles what it left loose. The spec's "As built"
gives the reason for each.

- B1. Obeya's release is checked with a public key kept in the settings
  repository (`[obeya.release] key`), not vendored into industry.
- B2. `build.rs` puts the pages into the binary, and `scripts/tehas.py`
  pulls the vendored tehas files. No `cargo xtask`.
- B3. The pages are over the budget of 40 KB of script and 30 KB of style
  for the first view: 97976 and 48043 bytes, with the later parts loaded on
  first use and a ceiling in `assets/pages.max` that only a person raises.
  The owner accepted 96432 and 48043 on 2026-11-19, with the four raises.
  A fifth raise, 412 bytes of script, waits for the owner: the build
  matching C1, C2 and B17. A sixth waits too: 1132 bytes of script for
  the first view and 246 for the ticket view, for A22.
- B4. The refill is done by industry's milestones pass, as the App, once
  per completed release; the millwright's chat gets a note, and Obeya
  tells it in the chats about the tickets that moved.
- B5. Obeya does not call industry's ticket withdraw, change or the
  millwright's activity yet, though industry serves them. It calls
  industry's text route only for "Add to the ticket", which adds a point
  and never rewrites the text.
- B6. Industry's queue freezes an epic while a part runs, is planned or
  has its change refreshed; a loose ticket only while it runs or is
  planned, as before.
- B7. A pinned unit weighs nothing under the cap of ten.
- B8. Ticket notes on the factory's dashboard go out only from a fresh read
  of the tickets, and industry takes only the menu item and the two note
  texts the spec names.
- B9. A move on the board names the board it was made on, and is refused
  when the board changed; a move with no place goes to the end of the
  release.
- B10. A comment counts as the answer to a millwright's ask only from
  someone who may write to the repository. Industry asks first only for
  such a comment; where the tracker cannot tell, the comment counts, so
  the person is asked.
- B11. A chat added to a ticket's logbook keeps its newest lines that fit
  in one comment, and says the earlier ones are left out.
- B12. A hold the helper proposes shows its reason on the button.
- B13. Sub-tickets filed into an existing epic join it, with no parent of
  their own. This was open; rule 1 decides it, as the prototype's
  `fileDraft` adds them to the epic's parts.
- B14. The page state says whether the factory can be read; when it
  cannot, tickets and releases say so and presses to industry are off,
  while chats and a failed line's Try again stay usable.
- B15. A ticket frozen only by its epic keeps every press but hold and
  release (Lift the hold). Its moves and Move to the front stay (D5).
- B16. The first view fetches only itself: its own modules, the picked
  business rules, and each part's stylesheet by its hashed name.
- B17. The millwright's options are offered only to a person whose comment
  would answer the ask; industry's ticket view says so for each person.
  To anyone else the question shows with no presses.
- B18. Industry checks on every factory route that the person may read
  the factory, and refuses with 403 otherwise. Obeya shows that as not
  being allowed to read the factory and asks again on the next read.
- B19. The workshop asks Obeya for its bridge fragment on the host, at
  Obeya's own address, so Obeya's key never crosses a network.
- B20. A press on a choice is taken while the choice is open, whatever
  chat version the page sent. Only a choice answered in another window or
  replaced by a newer turn since is refused as stale.
- B21. Branch solid-ui: the data follows tehas's island contract, on kit
  1 as tehas commit `e08a1687` has it. `/state`, `/tickets`, `/releases`
  and each ticket's view are kit feeds (`obeya-data.render.js`), one per
  address with the same options wherever they are read, so each address
  has one source. They live as long as the page, under its owner, so the
  controller can ask one again after a press. Every status that is not
  2xx is data through the feed's `accept`, as the page read it before:
  "cannot be read now" with the server's sentence, or "nothing" (B23), so
  a view says so in place and the rest of the page goes on. Only a
  request that could not be made at all throws, and a ticket's view has
  a boundary of its own for that. The islands draw inside `<Loading>`, where the
  server's HTML stands until the feeds they read have answered, inside
  `<Errored>`, which says the factory cannot be read now and asks again.
  A ticket's view is read under a boundary of its own for each ticket, in
  the ticket view and in the chat's progress, so the chat never waits for
  it. The islands read the feeds through `latest`: a plain read made every
  write to the store wait while a feed was asked again, so a live event
  that asks for the tickets again held the chat's new lines back. The live stream is the kit's stream: its events go into the page
  store through the store's `live` action, and a second listener does
  what goes beyond the store (asking a feed again, the line that says who
  changed a view). Every press is a Solid `action` around the kit's press.
  Its busy mark is a write to an optimistic store, shown at once and gone
  when the action ends, so today's signs stay: the press greys out and
  turns. The person's message is an optimistic line over the chat's lines
  (`createOptimisticStore`) until the server's line replaces it.
  `isPending` marks the board and the ticket view busy while their feed is
  asked again. The controller's `pending` overlay, its `landed()` call,
  `obeya-api.js` and `obeya-live.js` are gone: the controller lands its
  own writes with `flush()` and follows the store with effects for the
  dialogs, the parts to load and the side's marks. Left as they were, for
  the owner to confirm: the chat in view and search are one request each,
  made with the kit's press as a GET and kept in the page store, since
  the live stream changes the chat line by line; and the kit's requests
  are sent with `cache: "no-store"`, so the browser adds `Cache-Control:
  no-cache` and `Pragma: no-cache` to each. On the kit of tehas d8260f3e
  (kit 1's options for a page moved from a client of its own), the rest
  is as the old client did: the tickets a live `tickets` event carries,
  and the view a press on a ticket answers, go into their feeds with
  `put()`, with no second read; the live stream ends for good on a 4xx
  (`end`), and Obeya reads the server's sentence from the refused
  answer's body, then asks for a sign-in on a 401 or says the sentence
  otherwise; when the server ends the stream it connects again at once
  (`ended: 0`). A feed asked again after a press or a live event waits on
  the kit's refresh promise, which settles with that answer, the same as
  the last or not, failed or timed out (`again`). `/state` is heard on
  each answer by its `meta()` or `error()` being new (`each`).
- B22. Branch solid-ui: scripts are served by plain names, `no-cache`,
  with no ETag and no gzip, since the policy forbids the inline import map
  that let hashed names work. Only stylesheets are hashed and immutable.
  A follow-up adds an ETag or hashed directory names.
- B23. A factory that plans no releases, its milestones kept by hand or
  none at all, is an empty plan, not a factory Obeya cannot reach
  (tehas-obeya#13, after tehas-industry#1479). Industry answers its
  releases with a 404 and "This factory plans no releases."; Obeya's
  server passes that sentence on for `GET releases` as a 404 with
  `planned: false`, and the board and the Milestones menu show it in
  place of the releases, with nothing to drag or plan. Industry's
  sentence is the only mark of that 404, so only a 404 that says it is
  passed on: any other 404 of a release route, such as Obeya not on for
  the factory, is still "There is no Obeya here.". A field of its own on
  industry's answer would be firmer; that is industry's to add. The prototype shows
  the same with `?sample=no-releases`, the fixture with
  `POST /fixture/reset {"releases": "none"}`, and the scenario "a factory
  that plans no releases has an empty board" holds both.

## Decided on the handover's recommendation

The owner's go-ahead on 2026-11-19 was to act on the handover's
recommendations. Each of these is decided on the handover's
recommendation, 2026-11-19, and the prototype and its scenarios changed
with it.

- C1. A chat id that is not the person's own, one a shared command shows
  included, gets "Chats are one-to-one, so that chat is not shared here."
  An id that names no chat gets the same words, so they never say whose a
  chat is or whether it exists. The prototype named the other person; it
  now says what the spec and the build say.
- C2. "File N tickets" counts the issues the press files. Sub-tickets that
  join an existing epic file no parent, so N is the ticked sub-tickets; a
  new idea with sub-tickets files its parent too; one issue reads "File
  the ticket". The prototype counted a parent it did not file, and filed
  one beside the epic; it now files only the sub-tickets, and the chat is
  about the epic.

The built Obeya follows both in the same round: its reply to such a chat id
is the sentence alone, its filing press counts what it files, and a chat
whose sub-tickets joined an epic is about the epic.

## Decided by the owner

- D1. The logbook wears its tracker's mark. Obeya's words stay
  tracker-agnostic ("Open the issue", never "on GitHub"), but the logbook
  column beside a ticket's chat, and the press in the chat's corner that
  brings it back, show the mark of the tracker the issue lives on, so it is
  clear where the logbook comes from. The factories' issues are on GitHub,
  so that is GitHub's mark; a factory on another tracker shows that
  tracker's mark, and the words beside it stay the same. The owner's call,
  2026-11-20; the prototype and the built Obeya show it the same.
- D2. A chat's actions sit under its message box. The presses of what the
  chat is about are one quiet row of small buttons right under the box, on
  its edges and above the hint, wrapping on a phone. A ticket's chat has
  the ticket's presses (industry's, Prioritize, Open the pull request, Try
  it, its release or the epic it ships with); the ticket view has no
  Actions section any more. An epic's chat has the epic's own: Move to the
  front of its release, Prioritize, which opens Milestones at its group,
  and its release, which moves the whole epic. An epic being worked on
  stays where it is, so it has only Prioritize. A chat with nothing filed
  has none. The frozen band and the millwright's question stay over the
  stream, as notes about the ticket. The owner's call, 2026-11-20; the
  prototype and the built Obeya show it the same.
- D3. The owner's design round on D2, tried live and kept. The row under
  the box is named: "Actions", with a rule, then the presses beside it.
  "Ships with epic #n in 0.x" leaves the presses for the bottom right of
  the chat's head; a ticket on its own keeps its release to choose among
  them. The top bar names the repository beside the wordmark, read from a
  ticket's address, the factory's name until then, and not on a phone.
  The logbook shows the issue's labels as chips under its state line.
  The ticket view has its presses again, as well as the chat: its progress
  and presses are one block pinned between its head and its text, which
  never scrolls while the text does, with the compact tracker, its
  details folded under it, and the presses in one row with no heading,
  absent when there is nothing to press (no "Nothing to do here"). "Open
  preview" takes the place of "Try it", in the chat, in the ticket view
  and on a plain press of the status line's link (a press with a modifier
  key still opens a tab): a dialog draws the preview at 1440 by 900,
  scaled to fit and centred, with "Open in a full window" and a close.
  For that the page's policy gains `frame-src http: https:`: any web
  address may be framed, never a script, data or blob one, and only
  addresses the factory reports as its preview are. The frame is
  sandboxed (`allow-scripts allow-same-origin allow-forms allow-popups`,
  never top navigation), so the preview cannot move or reach the Obeya
  page; `allow-same-origin` is the preview's own origin, which is never
  Obeya's. It sends no referrer. A preview that refuses to be framed
  stays blank, and the dialog says to open it in a full window. The
  owner's call, 2026-11-20; the prototype and the built Obeya show it the
  same.

- D4. The tour: Obeya's documentation is in the page. Asked for by the
  owner, 2026-11-21: a step-by-step overview, once for each person, in
  parts by function, kept up to date as Obeya grows, and found again in
  the account menu as "Take the tour".
  - It opens on its own once, on a person's first sign-in, in whichever
    factory that is. The person's store keeps that it was offered
    (`toured`, the person's schema 2); clearing one's history keeps it, as
    it keeps anchors. A page that opens on a dialog (a link to a ticket's
    view, say) leaves it for the next visit. A mark that cannot be read
    offers no tour, so it is never pressed on anyone twice.
  - Parts, each a few steps: Obeya (what it is), Chats (the chat, the box,
    the actions under it), Your list (Needs you, chats and tickets), Tasks,
    Milestones (the releases, the board, prioritizing, setting releases,
    Auto release), Pinned chats, Search, Your account. Every part is one
    press away from any step, so it doubles as the documentation of one
    function.
  - A step points at an area and says what it is for ("Here are the
    actions you can take", "Here you find your pinned chats"), never at
    each button. It explains what is Obeya's own (the three releases, the
    work order, epics as one, Auto release, privacy), not what any page
    has. Research on tutorials finds they rarely help with ordinary
    controls and that a tour forced on people is left; so it is short per
    part, skippable at once ("Not now", "Leave the tour", Escape), and
    never comes back unasked.
  - It opens the real menus and the Milestones board as it goes, quietly:
    the address keeps naming the view under it, nothing is changed, and
    what it opened is closed when it ends. The tour itself has no address;
    it is a guide over the views, not a view.
  - A modal `<dialog>` with a clear backdrop; a hole lights up the part and
    dims the rest, and the card sits beside the part where there is room.
    Focus is in the card, Back and Next (and the arrow keys) move, and each
    step's words are said aloud, since the light is not seen by everyone.
    On a phone the card sits at the foot and the part is scrolled to the
    top. The hole does not glide where motion is reduced.
  - Kept current (AGENTS.md): a change that adds, moves or renames a part
    of the page changes its part of the tour, `TOUR` in the prototype and
    in `crates/obeya/assets/obeya-tour.js`, in the same pull request. The
    oracle's tour scenario walks every step and fails while one points at
    nothing.

- D5. Frozen work is the person's to move and prioritize, and the actions
  are one row, the safe ones first. The owner's calls, 2026-11-21; the
  prototype and the built Obeya show them the same.
  - A ticket or an epic being planned or built may be moved by a person: on
    the board it lifts and drags, its arrows and its release are there, and
    in its chat and its view Move to the front and its release are offered.
    Its work goes on where it is put. Hold and Lift the hold stay off while
    it is frozen, and its text stays frozen. This amends A13 and the frozen
    rule above: Auto release still leaves work under way where it is, and
    the helper does not offer to move it. Industry's queue takes the moves
    (tehas-industry#1501).
  - The presses under the chat's box and in the ticket view are in one
    order: Prioritize, Hold, Ask for a plan, Refine, Move to the front, the
    release (or "Ships with epic #n in 0.x" in the ticket view), Open
    preview, Open the pull request, the millwright's question's answers,
    then Lift the hold, Approve and Try again. The common and safe ones are
    first from the left. The row keeps to one line: what does not fit goes,
    from the end, into "More actions" at the row's end, a menu whose items
    press the real ones. The presses sit centred in the panel, and the
    frozen band is a note over the stream, or over the presses in the
    ticket view, never in the row.
  - Hold asks why in a dialog of its own, "Hold #n", with the reason
    required, up to 300 characters, and "Keep it going" to leave it. The
    row has no reason box any more. The reason is posted on the ticket.
  - A ticket ready to merge whose preview serves shows it at the foot of
    the logbook column, headed "Preview": the app drawn at 1440 by 900 and
    scaled whole to the column, with Enlarge, which opens the preview's
    dialog (D3), and "Open in a full window". It is framed as the dialog
    frames it.

- D6. A ticket's chat talks about the ticket as it stands: frozen work is
  answered at once and never paused, and a change to what a ticket does is
  shown first and made by a press. The owner's calls, 2026-11-21; the
  prototype and the built Obeya show them the same.
  - **Frozen work answers at once.** Every message in a chat about a ticket
    being planned or built gets the helper's answer right away, shown busy
    like any chat; nothing is kept up front, and no "Saved." note is left.
    A question about how it goes is answered from the ticket's progress:
    what it is doing, the step or the turn, and the estimate. Every answer
    about frozen work says once that it cannot be paused or pulled from the
    production line until the work is done. A change the person asks for
    is kept, the line marked "Answered when the work is done", and the
    answer says so: "Kept. #440 is being built, so its work cannot be paused
    or changed now. This is answered when the work is done." The kept lines
    are answered together once the ticket is no longer frozen, and for a
    ticket frozen through its epic once nothing of the epic is. The band
    reads "#440 is frozen while it is being built. It cannot be paused or
    held until the work is done. Ask here how it is going; a change you ask
    for is kept and answered when the work is done." The box asks "Ask how
    the work on #440 is going".
  - **The one timing Obeya says** is the estimate, and only as "at least N
    hours", followed by "It may take longer": N is whole hours rounded up,
    never under 3. It goes by the planning plus production time of up to
    the last ten finished tickets (the highest numbers stand for the
    newest): their upper quartile, less what has run, or that span's share
    of the steps left if that is more. With nothing to go by it is 3 hours,
    and it says so; past the usual span it is 3 hours and says the work is
    taking longer than tickets usually do. Never a time of day, a date or
    "about". What has run is counted from the start of the step or the
    turn, which industry sends, so the estimate errs long. This amends the
    voice's "no timings" for this one sentence (`decide::frozen::estimate`,
    `decide::frozen::estimate_said`).
  - **Change the ticket.** In a ticket's chat the helper answers what the
    ticket does from its text, quoting it, and says what the text does not
    say. When the person wants what the ticket does changed, removed or
    replaced, the helper proposes the ticket's whole text with that change
    as a card under its line: "Proposed change to #443 · not changed yet",
    the lines taken out struck, the lines put in marked, the lines that
    stay folded, and "Change it", which starts "Change the ticket: " in the
    box. Its presses are "Change the ticket" and "Not now", and the line
    says that changing the ticket's text ends any earlier go-ahead. The
    press writes the title and text as shown, as the person, through
    industry's change route, and notes "@alice changed #443's text" with no
    words of the change; the card then reads "Changed" with its presses
    gone. A later proposal replaces an open one ("Replaced by a later
    proposal"). The press is refused when the text changed since the
    proposal ("#443's text changed since this was proposed. Ask again, and
    the change is made on the text as it is now."), when the person may not
    change it ("Only the person who filed #443, or someone who may triage
    it, can change its text."), and while the ticket or its epic is frozen;
    a change asked for then is kept, as above. "Add to the ticket" stays
    for one settled point. A ticket's or an epic's chat drafts no new
    ticket, and the wizard changes no ticket's text.
- D7. View session on frozen work (2026-11-21).

The band of a ticket being planned or built has a "View session" press. It
opens a dialog with the console of the work, as industry reads it from the
factory as the person (`GET .../ticket/<n>/session`). The dialog opens on
the latest piece and follows the end while the work runs; scrolling up stops
following, and "Jump to the latest" starts it again. When the work ends, the
dialog says so and keeps the last session. Industry hides secrets and
removes control characters, and Obeya removes control characters again and
binds the text only as text. The view only reads: work in progress is never
pulled from the production line. When industry answers the read as not
found, the dialog says the ticket is not open here.

- D8. An epic never goes into the current release. Current takes patches
  only, bugs and chores; an epic is new work for a release to come. The
  owner's call, 2026-11-21; industry refuses the move since v0.37.9
  (`queue::release::place`: "Epic #n goes to the next release or later:
  the current release takes bugs and chores only."), and the fixture
  refuses it the same way.
  - An epic's release, under its chat's box and on its head on Milestones,
    offers next and the backlog, not current, unless the epic is there
    already: one in current may still move within it or out.
  - Held over current on Milestones, an epic shows no drop line, and
    letting go there moves nothing. While it is held over it, the current
    column says why in one line: "The current release takes bugs and
    chores only."
  - Auto release never puts an epic in current: it never fills current at
    all. A ticket on its own keeps current as a choice, as a patch. The
    helper does not offer to move an epic, or a ticket of one, there.
- D9. An epic's "Ask for a plan" asks for a plan for every ticket of the
  epic that is not started: in line, not held and not finished. A ticket
  frozen only because another of its epic is being built still waits in
  line, and is asked too; one being planned or built itself is further
  along. The owner's call, 2026-11-21. Industry's plan works one ticket at
  a time, so Obeya sends it for each such ticket, in the epic's order, as
  the person.
  - The press is among the epic's own, after Prioritize, as D5 orders
    them. It is on only when at least one ticket qualifies; otherwise it is
    off, and its title says why ("No ticket of epic #421 waits for a plan:
    1 is already further along and 2 are finished.").
  - It shows it is busy while it sends, then says how many were asked for
    and why the others were left out, in one short sentence ("Asked for a
    plan for 2 tickets of epic #415. 1 is already further along and 1 is
    finished."). A ticket industry refuses is named with its reason, never
    hidden.
  - The epic's ticket view has no presses, so the press is only under its
    chat's box.

- D10. A release is made from Obeya's Milestones in two presses, both the
  person's, and every one asks first. The owner's call, 2026-11-21:
  "always visible, but not enabled by default"; "first prepare release,
  and then it becomes approve release, but that opens a modal with the
  change log and an UAT link"; "all release buttons require a
  confirmation". Industry offers them on the board's answer and takes
  them as the person (tehas-industry#1504: `release` on
  `GET .../releases`, `POST .../releases/prepare` and
  `.../releases/release`, each `{"kind": "minor" | "patch"}`); the fixture
  plays them the same way.
  - Next's head has "Prepare release X.Y", the minor; current's has
    "Prepare patch X.Y.Z". Both are always there and off unless industry
    says the release can be prepared now. Off, the press says why as its
    title and in one quiet line under it, in industry's words ("4 tickets
    in 0.9 are still open."). Only one release can be pending; the other
    press says so in industry's words.
  - Prepare asks first ("Prepare release 0.11? This opens a version bump
    for 0.11.0. Nothing is released until you approve it."). Once
    prepared, the same press reads "Approve release X.Y" (or "Approve
    patch X.Y.Z") and opens a dialog of its own: the version and a link to
    the version bump, the changelog grouped as Features, Bugs, Chores and
    Other (a patch's as Bugs and Chores only, D8), each line "#n title" opening the ticket in Obeya, the notes as
    Markdown when there are any, and the UAT preview: "Open UAT", which
    opens the preview's dialog (D3), and "Open in a full window" while it
    serves, else a quiet line that it is not up yet, with its state in
    plain words. Approve is on only when industry says the release can be
    made, else off with why.
  - Approve asks first ("Release 0.11.0? This merges the version bump as
    you. The release is tagged and the milestones roll."; a patch rolls
    nothing, so it says only that the release is tagged). The pressed
    button shows it is busy, and so does the press on the board; then
    industry's sentence shows, and the board is read again. A refusal
    shows industry's sentence.
  - A board answer without `release`, or with one that does not read or
    does not hang together, has both presses there and off with "The
    release presses cannot be read now.", never on: Obeya's server passes
    it on as null, and the page checks it again (D24).

- D11. The helper sizes a request itself and drafts it in one go, so
  planning takes less back and forth. The owner's call, 2026-11-21: "make
  sure the obeya chat recommends and maybe builds the epic + tasks for
  large features itself".
  - A large feature, one with several parts that can be built and reviewed
    apart, more than one change, or more than about a day of work, is
    recommended as an epic and drafted at once with its tasks as
    sub-tickets, in the order they are built. Each has a short title and a
    text with a What and a Done when. The helper says in the same answer
    that it is more than one piece of work, so it is drafted as an epic of
    that many tickets.
  - A small one, a problem, a chore or one change, stays one ticket, and
    the helper says so: it is one piece of work, so it stays one ticket.
  - The helper asks at most one question before the draft, and only when
    something essential is missing; asking whether to add it to an open
    epic counts as that question. What it assumed it says, so the person
    can change it. The steps of the wizard still run in order, but a step
    the person already answered is skipped.
  - The draft is one card: the epic's text, its tasks, each with its What
    and Done when folded under its title, and one press that files them
    all ("File 5 tickets"). Nothing is filed until the person presses it;
    a change asked in the chat rewrites the whole draft.
  - The draft tool takes the sub-tickets in the same call. Obeya's server
    holds a draft to its shape, a pure rule (`decide::filing::draft_shape`): a
    problem is never split, one part alone is the ticket itself, at most
    ten parts, and each part names its What and its Done when; a draft
    that does not hold is refused with why, so the helper writes it again.
  - The prototype and the fixture show it by a sample rule: a new chat's
    first words that ask for something to be built ("Add a team calendar:
    show each person's days off, let people add their own, warn when half
    the team is away, and show it on the dashboard") are drafted at once,
    the parts after the colon as its tasks, at most ten; "Add a print
    button to each ticket" stays one ticket, and so does a request with no
    colon, "and" or not. The real helper judges the size from the
    words and the factory's tickets.

- D12. "Blueprint" names the step where the factory works out how to build
  a ticket; "plan" was not clear to people. The owner's call, 2026-11-21.
  The press is "Ask for a blueprint", for a ticket and for an epic; the
  stage is "Blueprint" on the progress line and in the lists; frozen work
  reads "frozen while its blueprint is drawn" and "Frozen while
  blueprinted"; the helper says "#n's blueprint is being drawn" and "The
  blueprint for #n is agreed". Auto release's plan keeps its name, and so
  do the code's names, the API's kinds and keys, and industry's own words,
  which Obeya shows as industry sends them. The entries above keep the
  words of their day. The prototype and the built Obeya say it the same.

- D13. Milestones shows industry's automatic release roll under each
  release press (tehas-industry#1512, industry 1.0.0-beta.3). A factory
  with `[release] roll = "prepare"` has the next pass prepare a release's
  version bump on its own once the release is done; a person still
  approves it with the Release press (D10). Industry sends where each
  release stands on every offer of `GET .../releases`:
  `"roll": {"mode", "state", "at", "why"}`.
  - One quiet line under the press, only while the factory rolls: waiting,
    "Rolls on its own once it is done: " and industry's why ("1 ticket in
    0.8 is still open."); a why the press already says under it is not
    said twice, so the line is then "Rolls on its own once it is done.".
    Due: "Done. The version bump is prepared on the next pass." Prepared:
    "Prepared on its own 12 min ago. Approve it to release.", by the page's
    clock from `at`, without the time when `at` does not read.
  - A factory that does not roll says nothing of it. An offer without its
    roll does not read (D33). Industry's why when roll is off names a
    setting, not something the person can act on here, so it is not shown
    either.
  - The Approve dialog of a bump prepared on its own says so once, under the
    version: "The version bump was prepared on its own 12 min ago, once
    the release was done."
  - Approving an automatic bump whose release gained a ticket since it was
    prepared is refused, and industry closes the bump: "0.8 gained a ticket
    since the bump was prepared. The bump is closed." It shows as any
    refusal does, and the board is read again, for every page of the
    factory.
  - Fail closed: a roll that does not read, or does not hang together (a
    state other than off while the setting is off, a wait with no why, a
    mode or state Obeya does not know), is left out of its offer by Obeya's
    server, and the page checks it again. It is never read as on. The
    presses themselves still read. (Corrected 2026-11-30: since #316
    (beta.3, A6, OB-46) that holds only for a roll that reads but does not
    hang together. A roll that is there and does not read leaves the
    offers unread (D33): Obeya's server sends the release presses as null,
    and the page shows both presses off and says they cannot be read,
    never on (`Verbatim::plain_presses`, D24).)
  - Industry's roll does not say who prepared a bump: while a factory
    rolls, a bump a person prepared is "prepared" too. Obeya reads
    "prepared" as prepared on its own. Recommended for tehas-industry: send
    whether the pending bump is automatic (its `Pending.auto`) on the roll,
    and Obeya says "on its own" only then.
  - The prototype shows it in two samples, `?sample=rolling` and
    `?sample=rolled` (the patch prepared on its own 12 minutes before, once
    #440 moved on to 0.9); the fixture plays them the same way
    (`/fixture/reset` with `{"roll": "prepare"}` or
    `{"roll": "prepared"}`). The sample's due release is not prepared by a
    pass: there is none.

- D14. A plugin's skills can shape the chat, and nothing a shaped turn
  wrote leaves the chat unseen. From the tehas plugin spec, v2 chats
  part, 2026-11-21. A plugin skill is instruction text the factory's
  people granted. At each turn's start Obeya asks industry for them as the
  person (`GET /obeya/f/<f>/skills`), sending nothing more than every call
  sends. The answer is used only when it holds together: API 1, for
  Obeya's chat, each skill granted for it, its sha256 its text's, and no
  control character but a newline. Otherwise, and on any refusal (a 404
  among them, D33) or a slow answer, there are none, in one log line, and
  the turn runs. They go into the helper's instructions after
  Obeya's own rules, which come first, and before the chat's data: one
  section per plugin, headed with its label, its name and its pin, at most
  8192 bytes of skill text, the first skill that does not fit leaving the
  rest out whole. A turn whose instructions hold one is shaped, and so is
  every later turn of a chat whose lines or draft a plugin shaped, even
  when its skills cannot be read. Every way its text leaves the chat:
  - The draft (`draft_ticket`): its card's head says "Shaped with
    <label>", with the whole text as before. The kept draft records each
    skill as `<plugin>@<commit>:<id>` and the labels. Its ticket view shows
    sub-tickets by title only, so it has no File press there: it is filed
    from the card.
  - A point for the text (`propose_text`): shown whole beside "Add to the
    ticket", with the label.
  - A change to the text (`propose_change`): its card's head has the
    label; the whole text was shown already.
  - A hold (`propose_press` with a reason) posts its reason in one press,
    with no label to say what shaped it: refused. The helper is told why,
    and the person gets no button; the actions under the box still hold.
  - An answer to the millwright's question is offered, in any turn, only
    when it is one of the question's choices word for word, as read just
    then, so it posts the question's own words; any other is refused, and
    the helper is told to give one of them.
  - The helper's answer: its links are shown as the text written, never
    live, in the chat and on its draft. A choice it offered is shaped too
    once the person presses it.
  - The logbook: a chat added to the ticket's logbook leaves a shaped
    answer out, with one line saying it stays in the chat.
  - Moves, the other presses and the plan carry no words, and choices,
    "Continue there" and sending a message stay among the person's own
    chats, so they are as before.
  The fixture serves the sample plugin "Spec interview" for the oracle's
  `plugin` sample, and a 503 when its plugins cannot be read.

- D15. A ticket can be closed from Obeya, as done, not planned or a
  duplicate, with a note, and the logbook shows it. The owner's call,
  2026-11-21 (tehas-obeya#29): "tickets should be able to be closed from
  the interface"; "put a text box and type (duplicate, etc.)"; "add it to
  the work log". Industry takes it on its ticket press as the person
  (tehas-industry#1521: `POST .../ticket/<n>/act` with `{"kind": "close",
  "reason": "completed" | "not_planned" | "duplicate", "of": <n>, "note":
  ...}`). It lists the press last among a ticket's actions as `{"kind":
  "close", "text": "Close", "enabled", "why", "reasons": [...]}`, and
  answers 200 with the ticket's view and its sentence beside it as
  `said`, or 409 with its refusal. An answer without `said` does not read
  (D33). As the person it posts one comment:
  "Duplicate of #m." first for a duplicate, then the note, then "<login>
  closed this as completed." ("as not planned", "as a duplicate of #m").
  The fixture plays it the same way.
  - "Close ticket" ("Close epic" in an epic's chat) is the last of the
    presses, after Approve and Try again, under the chat's box and in the
    ticket view. It is a plain press; the danger look is for the press
    that closes. It is offered only when industry lists `close` among the
    actions with the ways it takes (`reasons`); a list that does not read
    offers none, and a factory kept by labels alone, for which industry
    lists none, offers none (D25). Off, it says industry's why as its
    title: "#440 is being worked on. It can be closed once that ends.",
    "Epic #415 has 3 open tickets. Close them first." An
    epic's ticket view has no presses (D9), so Close epic is only in its
    chat.
  - It opens a dialog of its own, "Close #n": "Close it as" with Done, Not
    planned and Duplicate as radio buttons, none chosen and one required;
    with Duplicate, a required "Duplicate of" that takes "#123" or a few
    words and suggests up to eight of the factory's open tickets, by number
    or title, in a native `<datalist>`; "Note (optional)", at most 2000
    characters, posted on the ticket as the person's comment; "Keep it
    open" and "Close #n", the danger. A duplicate of nothing or of itself
    is caught by the form's own validation ("Name the ticket it
    duplicates.", "#n cannot duplicate itself."). Until Duplicate is
    chosen the field is off as well as hidden, so a message it held never
    holds back Done or Not planned. Choosing a way leaves focus on the
    radio buttons, so arrowing through them stays there; an empty
    "Duplicate of" takes focus when the form asks for it.
  - "Close #n" asks first, as every decisive press does: "Close #n as
    done?", "as not planned?", "as a duplicate of #m?", saying it leaves
    the factory's line and its release, and that one comment is posted on
    the ticket: "Duplicate of #m" and the note when there are, then who
    closed it and how.
    The press is busy while it goes, and so are the dialog's "Close #n"
    and the one in the row. After it, both dialogs close, focus goes to
    the chat's box (the press that opened them goes with the close),
    industry's sentence shows ("#424 is closed as not planned. Its
    change #454 stays open.", its "completed" said as "done"), the chat
    notes "@alice closed #n as done",
    and the view, the tickets and the releases are read again. A refusal
    shows industry's sentence in the dialog, which stays open.
  - A closed ticket leaves its release and the open list; its chat and its
    logbook stay. The logbook's pill reads "Closed (done)", "Closed (not
    planned)" or "Closed (duplicate)", industry's comment shows as the
    comment it is, and the closing as a line of its own ("alice closed this as a
    duplicate") with "Duplicate of #m" linking to that ticket in Obeya.
    Its stages, in its chat and its view, have no current one, no place
    in line and no fact, and none is ticked: closing is not shipping, as
    done, not planned or a duplicate alike. A ticket counts as closed
    only while its view says so and no reopening follows its last
    closing; a closing is never kept on a guess.
  - Obeya's server holds the request to industry's shape before it goes
    out (`decide::closing::close_request`): a known reason, `of` only and always
    for a duplicate and never the ticket itself, a note of at most 2000
    characters, nothing else. Industry refuses the same ("Only a duplicate
    names another ticket.", "A note is at most 2000 characters.") and
    more ("There is no ticket #m here.", "The work order has not been
    read yet."), each shown in its words. Closing is not one of the helper's presses:
    the helper never offers it, and only the page's dialog sends it.

- D16. A blueprint's question is answered by a tick, a reply goes to the
  planner in the person's own words, and a press waits as pending until
  the factory acts. From tehas-obeya#33 and industry's #1526, 2026-11-21.
  D26 supersedes its tick parts: an answer goes by the factory's answer
  verb, by its word, and no box is ticked anywhere.
  Industry's answer press now ticks the box in the factory's newest plan
  question, as the person, and posts no comment, so "End this planning
  session" ends the session with no new turn. The view's choices are the
  unticked boxes, none once one counts. A press the factory acts on later
  is kept as `pending` (its kind, an answer's choice, who and when, and
  `stale` after 30 minutes) until the factory moves the ticket. Obeya:
  - While a press is pending, its own button reads "Sent, waiting for the
    factory" and is off, under the box and in the ticket view; a ticked box
    keeps its button so. The chat says once, in a quiet line, what was sent
    and that the factory acts on it at its next look. A stale press is on
    again, and a line says plainly that the factory has not acted on it yet.
    A repeat meanwhile is refused in industry's words: "That is sent
    already. The factory acts on it at its next look."
  - "Reply to the planner" opens a small form, 1 to 4000 characters, and
    sends the person's words as a reply. A refusal shows in the form, and
    the words stay. The helper offers it only with the person's own words:
    a line they wrote in this chat, or whole sentences of it, never a part
    of a sentence, which could say the opposite. It is labelled "Reply to
    the planner: <their words>", and offered only when they asked to answer
    an open point in words. Nothing is sent until pressed.
  - The helper is told of a pending press and never offers it again while
    it waits. When a drafted blueprint waits (the choices hold "Update this
    issue"), it is given the factory's newest question as the draft, and
    asked to put it into the ticket it offers that answer; it never says the
    plan is not written.
  - While a blueprint session is open (its blueprint drawn, or its question
    waiting), "Add to the ticket" and "Change the ticket" are not offered,
    and the routes refuse them: the planner does not read the text again
    until the session ends. The helper offers Reply to the planner instead,
    and says a change to the text reaches only a later refine or build.
  - When the person's own press started the turn running now (their reply,
    or an answer other than the end, just before the turn began, with no
    press by anyone else between), the helper says "Your answer started a
    new turn of the blueprint; it ends when that turn ends", and never puts
    it on the factory's maintainer. When the turn's start is not known, it
    is not said to be theirs.
  - The helper's words name the press "Ask for a blueprint", never "Ask for
    a plan". A status line names each state as Obeya does ("Waits on you"
    for a question) and adds the factory's own words for where it stands.
    A ticket's view is frozen by its own fresh state, so a label taken off
    by hand thaws it at once, and the band that says a change is answered
    when the work is done goes with it. This part is the built Obeya's
    only: the prototype keeps one record of each ticket, so its list and
    its view never disagree. The Rust and page model tests cover it.
  The prototype shows it in `?sample=blueprint`, #443 with its drafted
  blueprint and tehas's two answers (two boxes before D26), its strip at Blueprint waiting on the
  person, and `?sample=blueprint-stale`, with a reply sent long ago; the
  fixture plays both, and leaves out industry's disabled Start, as the
  prototype's row does (`/fixture/reset` with
  `{"blueprint": "on"}` or `{"blueprint": "stale"}`), and starts a turn a
  few seconds after a reply. Industry's samples for the new presses are
  inlined in the tests: copying them in would bring other changes too.

- D17. A ticket's debug output, and filing it as an issue, behind Obeya's
  own experimental setting. From tehas-obeya#34 and the owner's three
  additions to it, and industry's #1527, 2026-11-21.
  - The setting is `experimental = true` in `[obeya]`, which industry
    writes into Obeya's `config.json`. It is off when left out, and any
    value that is not a boolean stops Obeya before it serves a page. With
    it off no item shows, Obeya keeps nothing more, and the routes answer
    404. Industry's `settings::Obeya` does not carry the field yet: it is
    industry's to add, so until then the setting can only be off.
  - "Debug output" is the last of a ticket's actions, under the box (often
    under More actions) and in the ticket view. It opens a dialog with the
    output as plain text in a read-only text area, a Copy button, and
    downloads as Markdown and as JSON Lines, one event a line.
  - The output is industry's flow of the ticket (labels, comments whole,
    edits of a question with the boxes ticked, states, presses, the
    factory's plan lines and turns) merged with Obeya's own record of the
    viewer's chats about it: the person's messages and the helper's replies
    in full, the choices offered and the one pressed, each press Obeya sent
    with its answer or refusal, and the ticket as the helper was given it at
    each turn. Oldest first, each line with its UTC time to the second and
    who. Verbatim, with no summary and no model. Its first lines say when it
    was read, where each record begins, and what industry could not read.
  - Obeya kept no record of what the helper was given, nor of a refused
    press, so it keeps both now, as small rows of the chat in the person's
    own store, and only while the setting is on. They go with the chat, and
    with the person's history when they clear it.
  - Only the viewer's own chats are read, never another person's (rule 3).
    Every string is masked again, with industry's rules: a value that
    looks secret by the rules (a known token shape, the value of a name
    that names a secret, an `Authorization` or `Bearer` value, a password
    in an address) is hidden, and a field named as a secret is hidden
    whole. The masking does not catch every secret: one the rules do not
    recognise shows as it came. (Corrected 2026-11-29: this said tokens
    and keys never show.) A file is
    named with its size, never its body. A chat or record that cannot be
    read stops the output, or says so, never left out in silence.
  - "File as a GitHub ticket" shows in the same dialog only when industry
    says the person may open issues in tehas-app/tehas-obeya; otherwise it
    is not shown at all, and Copy still is. It always files there, with no
    picker. Its form has an editable title ("Debug output of <factory> #n"),
    "What did you expect to happen?" (needed), "What happened instead?",
    and "Include my chat log", on at first; off, the person's chat lines are
    left out of what is filed. Before filing it asks, saying whether the
    repository is public or private and whether the chat log goes in, and
    shows the text that is filed. Filing is busy while it runs, then links
    the new issue; a refusal shows its sentence. Industry files as the
    person, with their own token, and asks the tracker again first.
  The prototype shows it in `?sample=debug`, and `?sample=debug-nofile`
  for someone who may not file; the fixture plays both (`/fixture/reset`
  with `{"experimental": "on"}`, and `"report": "none"`), with another
  person's chat about #431 that the output never shows. Industry's
  `debug.json` sample is inlined in the tests, as D16's are.

- D18. Rooms: a chat shared by everyone in the factory, where the helpers
  of several tickets and epics talk a question through, with people in it
  or without. The owner's direction, 2026-11-21; the details are Claude's
  recommendations, taken as decisions.
  - **Where.** A Rooms button pinned at the foot of the left column, with
    the count of open rooms, "Talking" while any room is, and a dot while
    one has news unread. Pressed, its list opens upward over the column:
    every room, whoever opened it, seven at most, and a line on how a room
    starts. A room's address is `/r/<id>`; its id is a chat id.
  - **Who.** Everyone signed in to the factory's Obeya reads every room and
    writes in it. In a public Obeya (tehas-industry#1497), only people with
    write access write or open one; the others read.
  - **Always from a person's chat.** A room never opens by itself. In a
    ticket's or an epic's chat, when the talk names another ticket, the
    helper offers "Talk it through in a room" beside its other offers; or
    the person types `/invite #418 #421` (tickets, epics or their own
    ticket chats' ids), and the chat's own ticket comes along. The helper
    shows the brief the room starts with and opens it only on "Open the
    room". A room needs two tickets or epics at least; `/invite` in a room
    brings in more.
  - **The brief is made from the tickets alone.** The room's helpers see its
    tickets (text, comments, progress, the work order) and what is written
    in the room, never anyone's own chats or memory. So the brief names the
    tickets and the question, and nothing from the chat it came from; the
    room says who opened it, not from which chat.
  - **One voice for each ticket or epic, and the epic speaks for what it
    owns.** Each has a helper with a flora name, unique in the room, and
    every line says whose it is ("Mustikka, for epic #421"). Inviting a
    sub-ticket brings in its epic's helper instead, and the room says so
    ("#418 belongs to epic #415. The epic's helper speaks for it."). A
    sub-ticket never has a voice of its own beside its epic.
  - **A lead, and no actions.** A room's helpers never act: no press, no
    filing, no move, no comment. The room's lead is its one epic's helper;
    a room with no epic, or with several, gets a lead of its own that
    follows the talk without speaking. When the talk calls for a change,
    only the lead asks, with ordinary presses under its line ("Move #421
    before #415", "Keep the order"). Any person who may press presses it as
    themselves, and the room notes who did.
  - **It runs without anyone.** A room wakes when someone writes in it,
    when a ticket in it changes on the line, or when a ticket is invited;
    its helpers then take a few turns and rest. A room that talked while
    no one had it open is marked unread. No clock wakes a room. On the real
    page a durable runner keeps rooms going across restarts
    (`docs/architecture.md`, "10. Rooms").
  - **In a room, only `/invite`.** Every other command answers from one's
    own work, so it stays in one's own chats; the room says so.
  - **Closing.** Anyone who may press closes a room, after a question. Its
    helpers stop; it stays readable and drops out of the count.
  - **Removing.** Removing one's own message, or clearing one's history,
    replaces one's lines in rooms with "Removed by @login" in the same
    step. (The build covers this; the prototype does not show it.)
  - **Not in this round.** Search does not cover rooms yet; it stays on one's
    own chats and the tickets. "View all" for more than seven rooms comes
    with the build. Nothing from a room goes into the host bridge.

- D19. The industry port is one method per thing Obeya asks of industry,
  not a relay. Step O4 of coding standard v2
  (`docs/plans/2026-11-21-coding-standard-v2.md`), 2026-11-21. Chosen by
  a panel of three fresh judges, as the plan asks; the owner's calls it
  leaves are in `docs/architecture.md`, "Found on the way". The design in
  full, with every call site, is `docs/plans/2026-11-21-o4-o5-ports.md`.
  - **The choice.** `Industry` has 24 named methods: take, me, sign out,
    access, tickets, releases, a ticket, its console, its flow, may
    report, skills, hints, plan, apply, move, prepare, release, press,
    close, a point, a change, a comment, filing, a report. Each takes
    Obeya's request types and answers the types of `answers.rs` or a few
    named outcomes: `Fail` (`Down`, `Refused(Refusal { why, said })`,
    `Unreadable`), and each route's own answers (`Board::NotPlanned`,
    `Access::NotServed` and `Hidden`, `Comment::AskWaits`, skills as
    `Option`). `HttpIndustry` alone knows routes, headers, bodies and
    limits; pure decoders in `industry/read.rs` alone read statuses and
    industry's sentences. The pass-through at `web/api.rs:388` becomes the
    six release methods and one page-side mapper, `releases_reply`.
  - **The forms weighed.** Named methods (o4-named); named methods with
    one typed relay for the page's board, answering checked bytes
    (o4-relay); named methods by least change, with shared decoders and
    the callers' own parameters (o4-third). The plan's question, named
    methods or a relay inside the adapter, is answered by the first and
    the third against the second.
  - **The scores.** Each judge scored R1, R2, R4, R6, R7 and churn out of
    10 (a higher churn score is less churn). o4-named 48, 47 and 48
    (143); o4-third 47, 46 and 48 (141); o4-relay 42, 36 and 39 (117).
    Named won 3 of 3, narrowly over third: the third judge's sums tie the
    two, and each judge chose named for its order of pull requests.
  - **The reasons.** Named best meets O4's wording: one method per ask,
    one route each, the answer's type fixed by the method, so the compiler
    pairs a request with its answer (R2). Its fakes are set by document
    or outcome, never by status or path (R7). Its order is the only safe
    one besides relay's: `App::new` always wraps the industry in `Ending`
    (`web.rs:300`), so `Ending` must forward every named method before any
    fake overrides one, or the fakes' answers are bypassed and the oracle
    on the built Obeya fails. Third put those forwards last. Relay keeps
    two ways to read the releases, moves the page's words and the stage
    into the adapter, and is the pass-through R5 names as a fault.
  - **The grafts.** From o4-third: the `Verbatim` newtype, serialize-only
    and opaque, with `plain_view`, `plain_answer` and `plain_presses`
    (which merges `answers::release_presses` and `web/api.rs`
    `presses_plain` into one owner), and one listed `as_json` floor;
    `asks.rs` as plain request types, the adapter alone writing the
    body's field names, in today's key order; shared pure decoders from
    `(status, bytes)` to the typed outcome, used by the adapter, the
    fixture and the fake, so the fixture's answers pass the same reading
    as industry's; word-set enums at the request edge (`Slot`,
    `ReleaseKind`, `CloseReason`, each tied to `decide`'s
    words by a test); the "a field dropped is unreadable" and "statuses
    by name" contract tests; the check `industry-port-untyped`. From
    o4-relay: `PressKind`, beside third's word-set enums; the rule that
    keeps `Down::NotReader` to a person's call on
    a factory route (`Route::is_factorys()`), so `access` answers a 403
    as `Access::Hidden` and `Ending` forgets no standing it keeps today;
    the fixture's unplanned world spelled out (GET releases is
    `Board::NotPlanned`, a POST on `releases/*` is `Refused(Missing)`,
    the page's `NO_OBEYA`, as `pass` gives it now); the raw-bytes body
    test; the fake's path fallback while the tests move. Named's
    `Shown<T>` is renamed `Answered<T>`, so it does not meet D20's `Shown`.
  - **What it keeps.** Nothing a person sees changes; every request goes
    byte for byte. Behaviour on malformed input stays as today, through
    types that say so: `Ticket { view: Option<View>, doc }` for the four
    lenient readers; `asks::AsCame` for a press, a pin, a basis and the
    chat's stored move, passed on as they came; `Refusal::reads_as` for
    the status line's board. Each is an owner's call, not changed in O4.
    Industry's missing samples (debug, report can, report, the
    no-releases 404, a skills 404) are asked of tehas-industry, not made
    up.
  - **The order** (R9: expand, move the callers by area, the fakes,
    contract), each its own pull request, with the counts it lowers:
    1. Expand: the port as provided methods over today's `call`, the
       decoders, the contract tests. None lower; `untyped-signatures` up
       3, with a `why`.
    2. `Ending` forwards every method. None.
    3. The person's asks: `industry-calls` 28 to 24, `industry-statuses`
       26 to 22.
    4. The reads: calls 24 to 9, `industry-rests` 26 to 15, statuses 22
       to 17.
    5. The pass-through: `industry-routes` 2 to 1, rests 15 to 6,
       statuses 17 to 11, `industry-sentences` 1 to 0, calls 9 to 8.
    6. The presses and writes: calls 8 to 1, rests 6 to 0, statuses 11
       to 1. Then filing, after O3's `Draft`: calls and statuses to 0.
    7. The stream typed: `untyped-fields` 12 to 11.
    8. The fixture at the port: `fixture-routes` 25 to 0.
    9. The fake at the port, in two: `tests-industry-paths` 115 to 0.
    10. Contract: `call` and its helpers go; `industry-routes` 1 to 0,
        `untyped-fields` 11 to 10, `industry-port-untyped` in at 0.

- D20. The model port takes a turn's messages and the tools as Obeya's
  types. Step O5 of coding standard v2, 2026-11-21, chosen by a panel of
  three fresh judges as D19 was. The design in full is
  `docs/plans/2026-11-21-o4-o5-ports.md`.
  - **The choice.** A port module, `model.rs`:
    `Model::ask(&[Message], &[ToolSpec]) -> Result<Answer, Failure>`, with
    `Message` (system, user, assistant with its calls, a tool's result),
    `ToolCall`, `Args` (the model's untrusted arguments behind a private
    map, read as the tools read them today), `ToolSpec`, `Fields` and
    `Param`. gateway.rs alone writes the gateway's JSON, from private wire
    structs, and reads its answer. The prompt's words stay in turn.rs.
  - **The forms weighed.** Shape A (o5-a): the callers build typed
    messages and tool specs, and the adapter writes the wire. Shape B
    (o5-b): the port takes the turn's whole context in Obeya's terms (the
    system prompt's parts, the chat's lines, a cue, the rounds), and a
    new `prompt.rs` owns every word.
  - **The scores.** R1, R2, R4, R6, R7 and churn, out of 10. o5-a 43, 44
    and 43 (130); o5-b 44, 43 and 40 (127). A won 3 of 3. The sums are
    close, and the first judge's favours B by one; each judge chose A for
    its lower risk.
  - **The reasons.** A is the plan's O5 as written and changes little
    outside gateway.rs, turn.rs and tools.rs. Its account of the wire is
    right: `preserve_order` is on (`Cargo.toml:22`), so serde's field
    order writes today's bytes. B is the cleaner port for R1 and R2, but
    rests on a false premise (sorted keys), so its byte-for-byte promise
    breaks; it rewrites the system prompt's builder and the fixture's
    reading of the prompt, the code riskiest for the oracle, and lets
    `Value` cross its port.
  - **The grafts, from o5-b.** The `Tool` enum with `name` and `parse`,
    and `Name::Unknown` for a name the model makes up, inside O5 rather
    than after it; it lives in tools.rs, which owns the tools, and a new
    check `tool-names` (R1) holds the names there. A `Shown` newtype for a
    tool's result in `Message::Tool`. The wider set of recorded request
    cases (wizard, ticket, a round with four calls and the fourth
    refused, an unknown name, string and object arguments, a result cut
    as too long, the nudge, intro, catch-up, shaped), and a test that the
    turn asks what v0.6.3 asked, through `App::handle` and a `Gateway` on
    a stand-in. The privacy tests search the bytes `Gateway::request`
    writes, what would leave Obeya, not a hand-made concatenation of the
    messages. The prompt's sentences the fixture reads back become consts
    of turn.rs and decide.rs, and a new check `prompt-sentences` (R1) holds
    them there: 13 in fixture.rs when added, 0 once the fixture compares
    with the consts. The words stay in turn.rs; B's `prompt.rs` waits
    until O3 types the line.
  - **The wire byte for byte.** `draft_ticket.subs` writes `maxItems`
    before `description` and `items`; `offer_choices.choices` writes
    `items` before `maxItems`. The gateway's wire does not move, so the
    bytes are kept: `Param::Objects` carries `max_first`, set only for
    `subs`, and the tools are compared byte for byte. A's proposal to swap
    the keys is not taken.
  - **The order**, each its own pull request: 1. the samples and the
    contract tests, recorded from v0.6.3's code (new checks
    `gateway-imports` at 5, `tests-gateway-wire` at 14 and
    `prompt-sentences` at 13); 2. the port's
    types beside the old, with temporary converters; 3. the tools as
    `ToolSpec` and `Tool` (`gateway-tools-wire` 6 to 2, `tool-names` in
    at 20); 4. arguments as `Args`; 5. the turn's messages as `Message`
    (`gateway-wire` 29 to 19, `gateway-tools-wire` 2 to 0); 6. the trait
    in Obeya's terms (`untyped-fields` down 1, `gateway-imports` 5 to 2);
    7. the fixture's model at the port (`tool-names` 20 to 0,
    `prompt-sentences` 13 to 0,
    `gateway-imports` 2 to 1); 8. the tests' model at the port
    (`tests-gateway-wire` 14 to 0, `gateway-imports` 1 to 0); 9. contract:
    the converters go, the `gateway-wire` pattern is narrowed to the
    wire's own names (of the 19 hits left, 15 are a chat line's
    `"choices"`, O3's, 3 the `offer_choices` tool's own parameter, O5's,
    and 1 industry's `question.choices`, O6's) and
    the fixture leaves its allowed list: `gateway-wire` 0.
    `untyped-signatures` falls by 12 over the nine. The gateway's answer
    samples are asked of tehas-industry.

- D21. A shared command carries nothing of its maker's own chats. Others
  see who made it ("from @bobby"), in the suggestions, the Commands view
  and the note when it runs, and never the chat it was made in: a chat id
  of another person's is a hint at their chat (AGENTS rule 3). The shared
  store keeps no chat for it, and what an older Obeya kept there is
  cleared when Obeya starts. Clearing one's history, or removing the
  chat, forgets the chat one's own commands were made in, in the same
  step, and the commands stay. The owner's call, 2026-11-22, in the 0.6.x
  patch with the live stream that stops once a person may no longer read
  the factory, and the message limit that fails closed; the prototype and
  the built Obeya show it the same.
- D40. A ticket's preview is offered whenever it serves, at any stage.
  "Open preview" among the ticket's presses, and the Preview block under
  the logbook, show for any ticket that is not finished and whose pull
  request has a preview up, not only one that is ready to merge: a ticket
  that stopped with its pull request open has a preview worth opening
  too. It opens in the dialog as before, with "Open in a full window" as
  a plain link. This amends A22 and D3, which showed it only at the ready
  stage. The chat's line "#N is ready to merge. Try it: ..." stays as
  A22 has it, said once when the ticket becomes ready. The owner's call,
  2026-11-23: "it should open it in a modal and then with a regular
  link". The number skips D22 to D39, which are left to the v2 branch. The
  scenario "a ticket's preview is offered at any stage while it serves"
  checks it.
- D41. The tour stands out more. The page behind it is dimmed further.
  The card that describes a part has a green border and a green shadow
  that pulses, larger text in a wider card, and a close button at its
  top right that ends the tour as "Leave the tour" does. The part a step
  is about has a thicker green outline with a green glow around it. With
  reduced motion asked for, the shadow is steady and does not pulse. The
  owner's call, 2026-11-23: "the tour should make the help block,
  highlighted feature and background more distinctive". The number
  skips D22 to D39, which are left to the v2 branch. The scenario "the
  tour's card has a way out at its top right" checks the button.
- D42. The preview under the logbook is a picture, and the dialog is
  where the app is used. The picture is locked: nothing in it scrolls,
  takes a press or a key, or holds the focus. A press on it, or on
  "Enlarge", opens the dialog. "Open in a full window" is in the dialog
  only, and the preview's address is under the picture as text a person
  can select. The picture and the dialog's stage both have the green
  outline the tour's highlight has. The owner's call, 2026-11-23: "open
  in the full window should not take space there, but be in the modal
  window - you can show the url under the image - also be sure the
  preview also has green outlines + make sure it is locked
  (non-interactive) in this thumbnail view". The "Preview" heading is a
  press that folds the picture and its address up into the head row and
  unfolds them down again, so the block need not take the space;
  "Enlarge" stays in the head row. The browser keeps the choice, one for
  every ticket, and it starts open. With reduced motion asked for it
  folds at once. The owner, the same day: "you can also collapse the
  preview from taking space there", "collapse up/down". The scenario "a ticket
  ready to merge shows its preview at the foot of the logbook" checks
  it.

- D22. A ticket's progress line starts with an Idea stage: the ticket in
  development, before it is in line. Then come In line, Blueprint,
  Production, Review and Shipped, six stages in the chat, the ticket view
  and a closed ticket's line alike. Idea replaces the Prototype stage and
  its `skip` mark, and nothing in Obeya is called Prototype: tehas 2.0
  parks the Protolab, its prototype uploads, to bring back later (tehas
  step T14, tehas-obeya#80). Idea is now until the ticket is in line, and
  done after, with no note under it. A ticket not ready yet, industry's
  `not_ready`, waiting for its go-ahead, is at Idea: the stage `idea`,
  first in Tasks, the lists and the stage bars, in the colour of a wait on
  a person until tehas has a colour of its own for it. Every other ticket
  the prototype and the fixture show is in line or later, so its Idea is
  done. A closed ticket's stages are all to do, Idea among them (this
  updates D15). Industry sends the stage with the key `idea`
  (tehas-industry#1577, merged as 7c1eadec). The owner's call,
  2026-11-22; the prototype and the built Obeya show it the same. The
  helper's ticket list filters by `idea` too, the first of its stage
  words (the owner, 2026-11-22, in O5.9).

- D23. Obeya 1.0 runs only with industry 2.0 and tehas 2.0, and keeps no
  compatibility with an older industry, tehas or gateway. Configs written
  for an earlier Obeya load as they are. The docs name the tehas kit as it
  is pinned on this branch: one commit of tehas's
  `refactor/coding-standard-v2`, unsigned, which moves to tehas's signed
  v2.0.0 tag at the trio, and never tehas's 1.x betas or releases. The
  Obeya menu item opens a page of its own (`open: "page"`, A18), which
  tehas 2.0 takes. The owner's call, 2026-11-22; nothing a person sees
  changes with it, so the prototype and its scenarios stay as they are.
  The levers kept for older industry go in their own pull requests.
  Amended 2026-11-25 (chief ruling Q3; OB-22): the kit is pinned to
  tehas's signed v2.0.0-alpha.1, pulled with `scripts/tehas.py pull`, from
  OB-22 on, so Obeya's v1.0.0-beta.1 carries it; each later Obeya beta pulls tehas's newest
  signed tag, and the final takes v2.0.0 (OB-35). The pin on one unsigned
  commit above is the history. Amended again 2026-11-29 (the owner): the
  final, Obeya 1.0.0, takes the kit of the tehas release candidate that
  is current when the final trio is tagged, in place of v2.0.0. This
  replaces OB-35's ruling of 2026-11-27, that 1.0.0 ships on the latest
  signed beta kit and 1.0.1 re-pins to the signed v2.0.0, and tehas-8d's
  reading of 2026-11-29T09:35Z that 1.0.0 takes the signed v2.0.0 kit.
  From that release candidate to the final, only the pin's tag, commit
  and hash may change (the `tag`, `commit` and `release` lines of
  `vendor/tehas/MANIFEST`); the vendored files stay byte for byte the
  same. A kit file that changed between tehas's release candidate and its
  final stops the release. No check does this yet: it is done by hand before the final is tagged.

- D24. Industry always offers the release presses on the board's answer,
  so an answer without `release` is one that does not read: both presses
  are there and off with "The release presses cannot be read now.", as a
  `release` that does not read is (D10, AGENTS rule 4). There is no
  longer an industry before the presses, and no "This factory cannot make
  releases from here yet.". It follows the owner's call of 2026-11-22
  that Obeya 1.0 runs only with industry 2.0 and tehas 2.0, which sends
  the board's `release` or refuses. The prototype's sample of an industry
  before the presses, its scenario and the fixture's are replaced by a
  board answer that leaves them out, shown as unreadable in the prototype
  and the built Obeya alike.

- D25. The sample of a factory without Close is a factory kept by labels
  alone, and it shows one as industry 2.0 does. Obeya 1.0 runs only with
  industry 2.0, so there is no industry before closing any more. Industry
  2.0 lists no `close` only for a factory whose tickets it does not
  manage, and for that factory it lists no press on a ticket at all,
  refuses each one but a log with "This factory's tickets are kept on
  GitHub alone. Change it there." (Obeya says "in the tracker"), and keeps
  no milestones, so it plans no releases. So on such a factory a ticket
  offers no Prioritize, Hold, Move to the front, release, Lift the hold,
  answer, Approve, Try again or Close; only its preview and its pull
  request, which are not industry's presses, and the debug output where it
  is on. The board says "This factory plans no releases." The prototype's
  `?sample=labels-only`, the fixture's `POST /fixture/reset {"kept":
  "labels"}` (its tickets and views with `managed` false, no actions, no
  question, a 409 for each press and a 404 for the releases) and the
  scenario "a factory kept by labels alone offers no press on a ticket"
  show it, in place of "an industry without Close offers no press"
  (`?sample=no-close`, `{"close": "none"}`), which kept every other press.
  Industry records no sample of such a factory yet; the fixture's answers
  are checked against industry's shapes and its sentence, and a recorded
  sample is for industry to add. The owner's call on no backwards
  compatibility, 2026-11-22; the prototype and the built Obeya show it the
  same.

- D26. A question is answered through the factory's answer verb, never a
  tick (tehas-obeya#61, tehas#2782, industry#1580). Industry's view lists
  a question's answers as `{label, choice}`; Obeya shows each by its label
  and sends `{issue, choice, by}`, the choice the word the question lists
  beside that label, read fresh from the ticket when the answer is sent,
  and `by` the person signed in. A word is never made from a label or a
  place in the list, and a label without a word Obeya can send is not
  offered. The page and the helper's offers name an answer by its label;
  a label the question does not offer now is refused in Obeya's words.
  `pending.choice` is the word, read back as its label wherever a person
  sees it. While an answer waits, its own button reads "Sent, waiting for
  the factory" and is off, and the other answer stays on: pressed, it is
  sent and replaces the one that waits, as tehas takes it. No box is
  ticked anywhere: the sample's question shows its answers as plain text
  until tehas's own words for it come, the flow has no tick, and the
  debug output no edit of a ticked box. Industry's statuses: a 400 is
  Obeya's own sentence, "That answer could not be sent."; a 504, or a
  connection lost after the answer went out, may mean it is recorded, so
  the page says "The factory did not say in time whether it has the
  answer. The ticket shows it on its next look.", with no note that it was
  answered and no line that it waits, the ticket read again, and never
  "try again". 403 and 409 are industry's own words, as for any press,
  and 502 and 503 say industry cannot be reached. Reply to the planner and
  a stopped ticket's Try again stay as they are; a stop's own answers
  (retry, retry-text, park) and an answer in words wait for a later round.
  The owner's call, 2026-11-22; the prototype and the built Obeya show it
  the same.

- D27. The page's live stream carries no `refill` event. No page read
  one: a refill reaches the person as the note in each chat about a
  ticket it moved, sent as that chat's `line` and `chat`, and the board
  reads the releases again on industry's own `releases` hint. Industry's
  `refill` hint is read and told in the chats as before (A10, B4); only
  the page event goes. Nothing a person sees changes. Recommended in the
  O8 design (`docs/plans/2026-11-22-o6-o8.md`, O8.7), which the owner
  counts as answered, 2026-11-22; the prototype has no live stream.

- D28. A ticket in a state Obeya does not know is kept and shown, never
  dropped or hidden. In tehas 2.1 a plugin may add phases to a ticket's
  flow, and industry sends each as a state word of its own. Obeya has no
  stage for such a word, so it guesses none: the ticket is listed under
  Other, a group that shows in Tasks, the dock and the lists only while
  such a ticket is open, after the known stages, and its stage is named by
  the word as it came ("spec-review"). It reads "at spec-review" where a
  ticket's state is said in a few words (a card on the board, the list's
  Status, the helper's brief), and a move into or between such phases is
  told in the ticket's chats as "#457 is now at spec-review.". Its
  progress line has no stage current or ticked. It is counted among the
  open tickets, a stage filter of the helper's list passes over it, and
  the bridge's fragment notes it as it notes any ticket that is neither a
  question nor a stop: not at all. Fail closed still holds (AGENTS rule
  4): a word is 1 to 40 letters, digits, spaces and `-_:.`, starting with
  a letter or digit; anything else is shown as unreadable. The prototype's
  `?sample=plugin` and the fixture's `{"skills": "plugin"}` put #457 in
  the sample plugin's phase `spec-review`, and the scenario "a ticket in a
  stage Obeya does not know is kept and shown under Other" shows it. The
  owner's call, relayed by the trio, 2026-11-23; the prototype and the
  built Obeya show it the same.

- D29. The page's live stream is server-sent events (`text/event-stream`)
  in place of JSON lines. Each event is named by its kind, and its one
  `data` line is the JSON it carried before, `kind` and all, byte for
  byte, so the page's readers are unchanged. A comment keeps it open in
  place of a blank line. No event has an `id`, as nothing is replayed
  after a reconnect, and none a `retry`, as the page keeps its own waits.
  The page reads it through the kit's own SSE reader, and the stream's
  names move to the rule's in a later step. Nothing a person sees
  changes. Recommended in the O8 design (`docs/plans/2026-11-22-o6-o8.md`,
  O8.8), which the owner counts as answered, 2026-11-22; the prototype
  has no live stream.

- D30. Only the factory's events are `tehas:` events on the page, and
  Obeya's own live kinds keep their words. tehas settled in #2878 that
  `tehas:` is only for the names in `api/events.txt`, the kit's `names`,
  and that a consumer's own page events use its own namespace,
  `obeya-<element>:<verb>`. So the O8 design's provisional `tehas:` names
  for Obeya's own kinds (`chat.changed`, `line.added` and the rest) are
  dropped: hello, chat, line, gone, needs, done, tickets, releases, ticket
  and signed_out stay the internal wire between Obeya's server and its
  page, are not renamed, and are not dispatched as `tehas:` events.
  Industry's stream carries each factory event as its envelope
  (industry#1608). Obeya's server passes one on to the person's own pages
  under its name, its data the envelope as it came, when the name is one
  of the kit's and the envelope is one line of a JSON object, and passes
  over anything else. The page hands it to the kit's `raise`; one the kit
  refuses, or one named other than its envelope's event, is dropped,
  never guessed or rewritten, and only counted, with nothing shown.
  O8.15's rename to the kit's names applies only to factory events.
  Nothing a person sees changes. tehas's ruling in #2878, relayed by the
  trio, 2026-11-23; the prototype has no live stream.

- D31. A chat line's `text` is its full fallback, and a line Obeya does
  not know is drawn as its text. From 2.1 a plugin adds rich chat parts
  as typed `blocks` in a line's data, which the host draws with its own
  components, so no plugin code runs on Obeya's origin; 1.x may carry
  `blocks` and draws none. A line of a kind the page does not know, or
  with fields it does not know, `blocks` among them, is drawn as its
  text, as a helper's turn, and the page does not fail. The server does
  the same for anything from industry or a store: such a line is read,
  stored and passed on as it came, never refused or dropped. Before
  this, the page already drew such a line as its text and the store kept
  unknown data keys, but a line whose `who` the store did not know made
  the whole chat unreadable; it is now kept as its word. Fail closed
  still holds for settings (AGENTS rule 4): `config.json` refuses unknown
  keys. The contract is under "A chat line" in `docs/architecture.md`.
  The sample chat "Can tickets have due dates?" ends with such a line in
  the prototype and the fixture, and the scenario "a chat line of an
  unknown kind, with blocks, is drawn as its text" shows it. The owner's
  requirement for 1.0, relayed by the trio, 2026-11-23.

- D32. A plugin's phase is named by its label without tehas's prefix, and
  the ticket in it is frozen as its own work under way. Industry sends a
  ticket in a plugin's phase as `state.kind` "phase" with its label in
  `state.phase`, `tehas:p-<name>`, on the ticket list's rows and on the
  ticket's answer (industry#1641). Obeya reads `state.phase` as an
  optional field. When the kind is "phase" and the label is `tehas:p-`
  followed by a short word (D28's rule), the stage is that word, the
  prefix dropped ("audit-review" for `tehas:p-audit-review`), under Other
  as D28 shows it, and the ticket is frozen as when it is built: a
  plugin's phase is the factory working on it. A phase with no readable
  label is the stage "phase", not frozen, never guessed, and the `says`
  sentence is never parsed for one. Industry's own pages show the full
  label; Obeya keeps the code name out of what a person reads, so the
  prefix is also dropped from industry's sentences and the progress
  line's facts. A state word of its own (D28) is still named as it came.
  For a caller of `industry::read::ticket`, `ViewState::stage_name` and
  `ViewState::own_frozen` say the same. The prototype's `?sample=plugin`
  and the fixture's `{"skills": "plugin"}` put #457 in
  `tehas:p-audit-review`, and the scenario "a ticket in a stage Obeya does
  not know is kept and shown under Other" shows it named and frozen. This
  amends D28's sample word. The owner's call, relayed by the trio,
  2026-11-23; tehas-e2e expects "audit-review"; the prototype and the
  built Obeya show it the same.


- D33. Obeya reads only industry 2.0's answers, so a field industry 2.0
  always sends is required, and an answer without it does not read, as
  any answer that does not read (AGENTS rule 4); it is never taken for an
  older industry's. A ticket row's `pulls` and `preview`, a release
  offer's `roll`, a ticket view's `pending` and a console piece's `size`
  are each always there, null where there is none, and one left out makes
  the list, the board's presses, the view or the piece unreadable. One
  that is there and does not read is read as before: a preview, a roll or
  a pending as none, a size as the piece's `next`. (Corrected 2026-11-30:
  that sentence, kept as it was written, no longer holds since #316
  (beta.3, A6, OB-46). One that is there and does not read, as one of the
  wrong type, makes what holds it unreadable: the list, the board's
  presses, the view or the piece, as one left out does. Null is still
  none, and a null size still says the piece's `next`.) A close's answer
  carries industry's sentence as `said`, which is text: the view alone is
  unreadable, and Obeya's own "#n is closed as ..." no longer stands in
  for it. A plan applied and a move say industry's `said`, which their
  answers require, with no sentence of the page's in its place. The
  plugin skills' 404 is a refusal like any other ("Obeya is not on for
  that factory"), not a factory without skills: the turn runs without
  them, with the one log line any refusal leaves (D14). What a factory
  without a feature sends is unchanged: a factory that does not roll
  sends a roll that is off, and one kept by labels alone no close (D25).
  The fixture and the samples already send every such field, so no page
  reads differently. The owner's call on no backwards compatibility,
  2026-11-22 (D23); nothing a person sees changes, so the prototype and
  its scenarios stay as they are.

- D34. An answer by a plugin is read and drawn by its text, never as the
  person's own act, and the question stays open to the person. In tehas
  2.1 a plugin may answer a question: the factory's bot posts it, and the
  answer record carries `how` "plugin", `by` the bot's login and a new
  optional `plugin` (its name and commit). It reaches Obeya through
  industry's `/obeya/*` answers as a logbook entry and a chat item of the
  ticket's view (industry#1645). Obeya types no `how`: a logbook entry is
  read for its `who`, `kind` and `text`, a chat item is passed on as it
  came, and fields or kinds it does not know (`how`, `by`, `plugin`, and
  `blocks` per D31) are passed over, never refused, dropped or shown as
  unreadable. Such an answer is drawn by its `text`, as a comment by `by`,
  the bot's login, in the logbook. It is never shown as the person's: no
  "you", no own styling, no "Sent" on the person's presses, which come
  only from industry's pending press and Obeya's own notes. The
  question's presses stay open, so the person can answer again. "Answered
  by <plugin>" is not drawn; that is 1.1. The contract is under "An
  answer by a plugin" in `docs/architecture.md`. The fixture's and the
  prototype's `?sample=plugin` add such an answer to #418's logbook, and
  the scenario "an answer by a plugin is drawn by its text, and the
  question stays open to the person" shows it. The owner's decision,
  relayed by the trio, 2026-11-23; the prototype and the built Obeya show
  it the same.

- D35. A chat named in a message and a command's name each take one form,
  the server's. A mention (`decide::refs::chat_refs`) and the page's link
  read only a chat id's own form, `is_chat_id`'s: nine of
  `CHAT_ID_CHARS` (no i, l, o, 0 or 1) with a letter, so text that cannot
  be a chat id, such as `#hello1234`, is neither a mention nor a link, and
  the helper says nothing of it. A command's name takes at most 32
  characters when it is saved, as in `decide::commands`: the Commands
  form's field takes no more, and the page's checks save no longer name.
  A command in a message is read at any length on the page, as
  `command_of` reads it, so the page chips what the server answers as a
  command. A closing's "Duplicate of" still reads a leading
  zero: a field read kindly and a ticket number in an address are two
  inputs with their own rules. The page's copies are held by
  `test/words.test.mjs`, the mention and the link by one list of samples,
  `tests/chat-ref-samples.json`, which the Rust and node tests both read.
  The prototype's other person's chat takes the fixture's id,
  `bq7k4m9x2`. The PM's ruling on the three drifts O8.14 recorded,
  2026-11-24; the prototype and the built Obeya show it the same, in the
  scenario "mentions, commands and privacy".
- D36. Obeya's crate cut is five crates, with the answer types in the
  core: obeya-core (answers, asks, plain, outcomes, decide, related,
  bridge, the digest), obeya-port (the industry trait and `On`, model,
  memory's port, origin, `Fut`, `Secret`), obeya-store (the store),
  obeya-adapters (industry's http and read, the gateway, memory's local
  and vipune halves) and obeya (the program: web, turn, tools, the
  fixture, main.rs, the tests). The six-crate design put the types below
  the core, but answers, asks and plain read decide's words and decide
  reads them back, so the types sit with the rules they use. tehas-e2e's
  paths stay valid through a face of five lines, `pub use obeya_` lines in
  lib.rs and industry.rs only, held by a `facade` check that allows
  exactly those lines and a `face-only-e2e` check that keeps Obeya's own
  code and tests off them; a later PR takes the face away once tehas-e2e
  names the crates. The release stays one binary, `tehas-obeya`, built
  from `-p obeya`. Nothing a person sees changes. The re-plan of
  2026-11-24, in `docs/plans/2026-11-22-o6-o8.md` ("O7 re-planned,
  2026-11-24"), with the order of its pull requests. The PM (work-a8, as
  chief) gave the go on 2026-11-24; the face's removal is out of alpha.1.

- D43. The repository is renamed tehas-app/tehas-annex-obeya. Obeya is the
  first annex on the factory and industry core. Phase one keeps the program
  name, the binary, the tarball and the asset names as `tehas-obeya`; only
  the repository slug and the repository URLs change. The owner's ruling,
  2026-12-05, in `docs/plans/2026-12-03-repo-rename-annex-obeya.md`, with
  the steps in `docs/plans/2026-12-03-repo-rename-tickets.md`.

- D44. Obeya ships as an annex package: the annex, its core behind industry,
  and its UI as a UI plugin embedded in the same package. The UI follows the
  plugin contract, the same contract every UI plugin follows, and the
  industry shell hosts it in a framed plugin view; industry keeps the frame
  around it (sign in, navigation, theme and the tehas kit). Small views for
  the factory dashboard are not part of the plugin: Obeya declares them as
  surface data the shell draws. The pattern is general: an annex package is
  an annex plus one or more embedded plugins, and a UI plugin is optional,
  since an annex may have no UI at all. An annex that has a UI ships it
  inside its package, never as a plugin installed on its own, and every item
  of its embedded plugins lives under one top level `plugin/` folder, in the
  repository and in the package alike, apart from the annex core. An
  embedded plugin is a trusted first party part of its annex: industry
  treats it as a blessed plugin with full access, with no separate blessing
  step. Obeya is the first such package and is never a special case: the
  plugin contract and industry's annex install carry embedded plugins for
  any annex. The rip out of the pages before 2.0 removed the pages the
  program served itself, not Obeya's ownership of its UI; the UI comes back
  as the embedded plugin. This replaces the plan of
  tehas-app/tehas-annex-obeya#442 and tehas-app/tehas-annex-obeya#474, in
  which industry drew the room from Obeya's declared views. The owner's
  direction, 2026-12-08; not part of v2.0.0-rc.1.

- D45. No product rename in 2.x. The program, the binary, the release
  assets and the minisign trusted comments keep the name `tehas-obeya`
  through the 2.x line; they froze at v2.0.0-rc.1. Phase one of D43 renamed
  the repository only, and phase two of that plan does not run in 2.x
  (tehas-app/tehas-annex-obeya#488, closed as not planned). A product
  rename, if one comes, is a 3.0 question. The programme manager's ruling
  on the owner's delegation, 2026-12-08.

- D46. The prototype and its oracle scenarios are the room UI plugin's
  specification. A check is to run the same scenarios against the
  prototype and against the built plugin, green before Obeya's 2.0.0-rc.2
  tag, and a difference on either side then fails the gate: a scenario the
  prototype passes and the built plugin fails is drift in the code, and
  one the built plugin passes and the prototype fails is a change to the
  design made without its record. The prototype belongs to its UI plugin,
  in that plugin's own root, since not every annex has a UI and an annex
  may carry more than one plugin; Obeya's room plugin's root is
  `plugin/room/`, so its prototype is `plugin/room/prototype/`. The room
  plugin is the page inside the shell's frame: where the shell draws
  something itself, the prototype changes first, or the scenario is marked
  designed with its reason. As a written departure: the standard's
  repository tool (`dot_tehas`) still pins the oracle kit at
  `prototype/oracle` only, so until the standard learns an embedded plugin
  root, the kit's own hash check in CI is to hold the kit once the kit is
  vendored there, and this departure ends when the standard's tool learns
  that root. The owner's decisions 430 to 433, 2026-12-08, with the
  programme manager's approval of the plan and its rulings of the same
  day: each embedded plugin has its own root `plugin/<name>/` (decision
  444), and the departure above.

- D47. The room plugin travels inside each architecture's program tarball,
  under `plugin/room/`, with its index `tehas-package.sha256` and its
  manifest carrying `requires.annex`, `repo_id` and `commit`: the form of
  D44's "in the package alike" that industry 2.1's `annex apply` reads and
  vouches for (tehas-app/tehas-industry#2531). The separate
  `tehas-obeya-<tag>-plugin.tgz` asset of v2.0.0-rc.2, which no industry
  read, is gone from v2.0.0-rc.3, with no alias. The plugin is signed with
  the program, so it cannot come from another build. The owner's decision,
  2026-12-10, with v2.0.0-rc.3 to carry this change alone.
- D48. A passing note, and the note that a newer version is ready, is
  shown as a popover, raised each time it is said, in the prototype and
  the built room alike. A board or a sheet is a modal dialog, which the
  browser draws over everything else whatever its `z-index`, so a note
  said while one was open lay behind it and nobody read it. The note's
  words, place and time stay as they were. Over a modal dialog a note is
  for reading alone: the browser gives a press there to what is under
  it. A move or a press chosen in a chat and refused for certain gets a
  line in that chat that says so, since the line above shows it as
  chosen. It does not say that nothing was done: the same press may be
  sent already.
- D49. What Obeya writes into a person's chats with no page of theirs
  asking, a ticket's move, its preview, the refill and what the millwright
  did, is written only when industry says at that moment that the person may
  read the factory. Obeya asks with a live session of theirs. With none, or
  with no answer in a few seconds, nothing is written and no helper's turn
  starts, and it is not made up for later: the ticket itself shows where it
  stands. Only the millwright's acts not yet told are told when the person
  opens the ticket, or at its next act. A line kept while the ticket was
  frozen goes on waiting then, and is answered when the person next opens
  that chat and industry says yes. The page tells Obeya of the opening with
  `POST chats/<cid>/read`, also when nothing is unread. The right is asked
  as a turn begins, not again while the helper answers.
- D50. Clearing one's history in every factory at once takes the factories
  that industry says the person may read, asked as they clear and with the
  session they clear with. What stays, in a factory they may not read now,
  one that industry gave no answer for in a few seconds, or one this Obeya
  no longer serves, is said with one word in the answer, and which factory
  it is is not said. When nothing may go and industry did not answer, the
  answer is to try again soon. The room's own menu clears the open factory
  alone, as before.
- D51. Decided by the programme manager, not the owner: the room shows no
  button that does nothing yet, and its tour names none. The built room
  leaves out three that the prototype has: "Sign out" in the menu under the
  account, as signing out is the host's and the host offers the room no way
  to it; "Rooms" at the foot of the list, as no room can be opened yet; and
  the button that attaches files, as none can be attached. The prototype
  keeps them as they are designed, so until each comes back with what it
  does, this departs from the rule that the built room follows it.
  The button that opens the list of chats needs no decision: on a wide
  page the prototype hides it too.
- D52. A link opens the room at one ticket, or at the milestones
  (tehas-app/tehas-annex-obeya#687). The shell names the place in the
  fragment of the address it frames, in the form the room's own address has:
  `#/t/<n>?view=ticket`, `#/?view=milestones`, and `#/` for the front. These
  three stay as they are through 2.x. The shell takes the place from a list
  of its own and never passes on what a link says, so what is not on the
  list opens the front. The room reads the fragment by its own fixed forms.
  A fragment never reaches a server, and it names a place alone: the factory
  is still the context's to name, as the plugin standard has it (a view never
  takes its scope from its own address), and a ticket opens only when
  industry lets the person read it. A field in the context was not taken:
  the standard lets a host add none. The room in a frame has no `<base>`, so
  its path is a file's and no place; before this it was read as an unknown
  chat, and the room opened with "This chat is not here."
- D53. Refine leaves (the owner, 2026-12-26: the factory and the industry
  remove refine in their 2.4, and the room stops offering it first, so no
  press leads to a refusal). The room, the helper and the prototype offer
  it no more, and an industry that still lists it is not drawn. Where a
  text said "a refine or a build" it says "a blueprint or a build". The
  helper says of Ask for a blueprint that the build starts without another
  go-ahead when nothing in the blueprint is open, as the factory does. A
  chat or a ticket's history from before reads as it did, in the words kept
  with it. A kept line's Refine button is closed and says why, its other
  choices stay open, and a press sent from a page opened before the change
  is refused by its name: "Refine is no longer offered. Ask for a
  blueprint, or change the ticket's text." This replaces Refine in "Add to
  the ticket", in the order of the presses and in D16's sentence above; the
  entries stay as they were written.
- D54. A person writes a comment on a ticket from the ticket view, with no
  chat (#688). The place stands under the comments and over the foot, and
  the words are posted on the ticket as the person's. Where the ticket waits
  for a person the same place is offered as the answer, and it says only
  what a comment does there. The millwright takes it as the answer to its
  question, which is shown with its choices; a choice fills the box and is
  not sent by itself. The factory reads it as the answer to its question,
  unless industry says the person's account is not one it takes answers
  from, and then that is said. On a ticket that stopped, a comment in the
  person's own words does not start the work again, so the place says so and
  names the press that does. While the factory works on a ticket industry
  takes no comment, and the place says so with the press off.

  A comment whose answer is lost is not posted twice. The page names each
  press, and the same press of the same words goes to industry under one key
  (`key`, in industry's contract since 2.1). Industry answers a key that
  posted with the first address, and posts nothing while a press of the key
  has no end; since 2.3 it runs a comment to its end when the caller is
  gone, and before that such a press is one with no end. When the
  code host did not say whether it took the comment, the next press looks
  for it on the ticket. A key with no end is held for half an hour. For the
  time after that the room reads the ticket itself before it sends a press
  again, and sends nothing when the comment is there or the ticket cannot be
  read. An answer that did not come is said as not known, never as not
  posted, and the words stay until they are posted, for as long as the page
  is open. They leave the box on one of two proofs: the press that carried
  them was answered, or those very words stand on the ticket, whole. industry
  gives the first 2000 characters of a comment, so a longer one that begins
  alike proves nothing: the room says that one is there, sends nothing, and
  the person looks. Words that were changed are another comment, and the
  press of the first is kept beside it while its end is not known. When the
  ticket shows it, the room names it and lets it go: the same words written
  after that are a comment of their own, such as "Yes" to another question.

  This holds while the page is open. A page loaded again has neither the
  words nor the name, so the same words typed again are posted again: look at
  the ticket first. The person's own chat about the ticket may note a comment
  twice when the answer was lost between Obeya and the page; the ticket has
  it once.

## Open, for the owner

Found while building; each needs the owner's word. The handover gives a
recommendation for each.

- **Industry, for D6.** These are tehas-industry's to add; Obeya works
  without them, as said:
  - The progress of work being built carries only the start of the current
    step. Industry knows when the run began; sending it would make the
    estimate tighter. Until then Obeya counts from the step's start, which
    errs long.
  - There is no list of finished tickets' durations. Obeya reads the view
    of each finished ticket it knows from the ticket list, at most ten,
    once each. If industry does not serve a closed ticket's view, or the
    list drops shipped tickets, the estimate is always "at least 3 hours".
  - The change route (`/obeya/f/<f>/ticket/<n>/change`, through the
    wizard's change) does not check the epic's freeze as the text route
    does (`rules::text_frozen`), and takes no condition on the text it
    overwrites. Obeya checks both itself, from a fresh read just before
    the press, which leaves a short window. Recommended: industry checks
    the freeze, and takes an optional hash of the title and text the
    change was made from, answering 409 when they differ.
- **Industry, for D15.** The logbook is the issue's text and its
  comments; it has no entry for the closing itself, and the view of a
  closed ticket says only "done". Obeya shows how it was closed from a
  logbook entry `{"kind": "closed", "who", "at", "reason", "of"}`, which
  the fixture sends; until industry sends it, a closed ticket's pill reads
  as industry's state says, and its comment ("Duplicate of #m.", the
  note, "<login> closed this as ...") shows as the comment it is.
  Recommended: industry adds that entry from the issue's timeline (its
  closing, with the state reason, and the duplicate's target, and a
  reopening as `{"kind": "reopened", "who", "at"}`, so a ticket reopened
  is not shown closed). Industry answers a close with the view and
  `said` beside it (tehas-industry#1521); a bare view does not read
  (D33).
- **For the owner, D6.** Whether very long estimates say days past 48
  hours (recommended: hours always, for now); whether a change may be
  offered on a ticket already in review (industry allows it; recommended:
  yes, and the helper says it reaches the work only through a new
  blueprint or build); whether a kept request should go to the ticket as a comment
  (recommended: no, it stays in the person's own chat, as a comment would
  answer an open question of the millwright's).
