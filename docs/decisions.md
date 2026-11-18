# Obeya: decisions so far

Date: 2026-11-18. Status: notes from the mockup sessions with the owner, the
input for the spec. Prototype: `prototype/index.html`.

## What it is

- The name: **Tehas obeya**. The top bar has the brand as the factory
  dashboard's header does: the tehas logo (`favicon.svg`), the logotype
  (`tehas-logotype.svg`) and "OBEYA" as the product tag in small capitals.
  The page title is "Tehas obeya". The logotype is not in industry's
  vendored tehas files yet (pinned at v0.30.0): it comes in with the next
  `cargo xtask tehas pull` of a release that has it, never by hand.
  Obeya is the Toyota "big room" where people see how the
  work stands, talk it through and decide where it goes. It sits beside
  yokoten, from the same vocabulary.
- A new page on a factory, `/factory/<name>/obeya`: a chat-focused place
  where a person sits in and works.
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
- **Chats are one-to-one,** between a person and their helper. No one else
  reads them, the helper included when it works in another person's chat.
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
  who made it and the chat it was made in (`/check`, from @bobby, chat
  `#j1i2j3123`). Using it runs it in one's own chat.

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
- Nothing is filed until the person presses "File N tickets on GitHub"
  (the wizard spec's anti-goal holds). One press files the parent and every
  ticked sub-ticket, linked as sub-issues.

## The assistant

- Reads and explains; offers presses as buttons the person makes. Writes
  nothing on its own.
- **Work in progress is frozen.** While a ticket is being planned or built,
  nothing pulls it from the production line: no hold, no release change, no
  move on the board, for it or for its epic. Its chat says so. People can
  still comment; the comments are kept and answered in the same thread when
  the work is done.
- When a ticket's status changes, it says so in that ticket's thread, in the
  chat that filed it, and in a chat about its epic. A chat not open is marked
  unread and comes to the top.

## Releases and the work order

- Three releases: **current** (worked on now), **next** (when current is
  done) and the **backlog**, a release that already has its name but can
  hold any number of tickets. The last completed release is **live**, and
  the Milestones button names it.
- Every ticket is always in a release. A ticket in none joins the backlog,
  at the end of its line.
- **An epic ships as one.** All of an epic's tickets are in one release.
  Moving any of them, on the board or from a chat, moves the whole epic; a
  ticket the wizard adds to an epic joins the epic's release.
- The order of tickets within a release is the order the factory works in.
  People set it on the Milestones board by drag and drop, or with the arrows
  and the release picker on each card.
- Auto release proposes a plan; nothing changes until the person applies it.
  Current and next take at most 10 open tickets each; the backlog keeps the
  rest. An epic with any part under way or finished stays where it is,
  whole; the rest move as units (a ticket, or an epic). Urgent units go
  first, to the earliest of current and next with room; the rest keep their
  order and are dealt out in waves between current and next. An epic bigger
  than the room goes only to a release with nothing else in it. The planner
  is a pure function with its own tests (AGENTS.md rule 4).
- **Refilling the next release.** When a release is completed and the next
  release holds nothing, the assistant fills the next release from the
  backlog with 1 to 10 tickets, by the same rules as Auto release: urgent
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
  not on GitHub or in a logbook; a ticket chat can be added to its logbook
  first.
- The account menu: sign out, and clear one's own history, confirmed
  separately.
- A ticket's chat holds only the conversation and its progress line. The
  ticket view is where its actions are: the presses that fit its state (try
  again, approve, answer, open the pull request), move to the front, and its
  release. The Milestones board sets order and releases too.
- The chat's header opens the whole ticket: text, progress, comments, and a
  link to the issue on GitHub. Epics wear a marker wherever they are listed.
- No back arrow: earlier chats are in the side's Chats list, as in other
  chat apps. Each chat opened is still a history step, so the browser's
  back works.
- The foot is the dashboard's (business.css), in the slim form of the
  workshop's full-height pages (chat.css, `foot slim`): one quiet line,
  "tehas industry v<version>", as every workshop page has.
- Motion, beyond the theme's busy signs: the reminder shake and the pin's
  flight to Pinned chats, both off where motion is reduced.

## Open questions

- The per-person memory: vipune with a store per login, or a store of the
  workshop's own? Where it lives, how long it keeps chats, and how the
  helpers search it (the wizard and millwright specs left vipune's host and
  store open too).

- The ticket state spec calls the latest released minor "current" (it
  takes the patches); the console calls it "live" and "current" the one
  being worked on. One set of words has to win.

- Refilling the next release: within 1 to 10, what decides the size (the
  last release's size, the factory's pace, a setting)? Who is told, and
  where: a note in a chat, an item under Needs you, or both?
- The release target spec makes a later milestone the next one in turn;
  with a fixed backlog release, how is the new backlog named when the old
  one becomes next?
- Where chats, pins, anchors and recent tickets are stored per login, and
  for how long.
- What makes a ticket urgent beyond a problem, a paused run or a wait on a
  person: a label?
