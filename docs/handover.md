# Handover: from the prototype to a plan and a build

Date: 2026-11-18. For the next session, a person's or an agent's, that
plans Obeya and starts building it.

## Where things stand

- **Done:** a clickable prototype, agreed with the owner over several
  sessions (`prototype/index.html`); the decisions behind it
  (`docs/decisions.md`); a proposal for how it plugs into tehas and
  industry (`docs/architecture.md`); the oracle, the prototype's behaviour
  as fourteen scenarios that pass (`prototype/oracle/scenarios.js`, run by
  `run.js`); and the spec,
  `docs/specs/2026-11-18-obeya.md`.
- **Assumed, for the owner to confirm:** the open questions were settled
  on 2026-11-18 while the owner was away, as A1 to A21 in
  `docs/decisions.md`, each with its reason in the spec. The owner reviews
  them first; a changed assumption changes the spec, the decisions and,
  where it shows, the prototype and its scenarios in one pull request.
- **Started on branches, each meant to end as a pull request:** the
  prototype and oracle renamed to `obeya-` with a URL for every view and
  two oracle drivers; the program in Rust with its fixture mode; in
  tehas-industry the release rules in `queue`, `[obeya]` settings and
  access, the `/obeya/*` routes, the bridge merge and `industry obeya
  create`; in tehas the `menu[].open` ask. Nothing is merged. Check each
  repository's open pull requests for what landed and what is left.
- **Not done:** tehas-e2e, a gateway caller of Obeya's own, the `vipune`
  memory adapter, and installing an Obeya release from industry.
- **The repository** is private, `tehas-app/tehas-obeya`. The prototype
  started in tehas-industry and moved here; nothing of it is left there.

## Read first, in this order

1. `AGENTS.md`: the rules here.
2. The prototype, in a browser. Click through it with the oracle's
   scenarios beside you; each names a behaviour.
3. `docs/decisions.md`: every decision and the open questions.
4. `docs/architecture.md`: the pieces, the settings, the routes, the host
   bridge, the order of work.
5. In tehas-industry (`tehas-app/tehas-industry`), the specs Obeya builds on
   and changes:
   - `docs/specs/2026-11-06-ticket-wizard.md`: the wizard Obeya's chat
     uses for new tickets. Obeya changes its "File it on GitHub" to "File
     the ticket", adds the split into sub-tickets, and adds a ticket to an
     epic's release.
   - `docs/specs/2026-11-05-ticket-state.md`: the ticket page, its
     assistant, its progress line, and release naming.
   - `docs/specs/2026-11-12-release-target.md`: releases as the target.
     Obeya changes it: epics ship as one, a fixed backlog release, a cap of
     ten in current and next, the refill of the next release.
   - `docs/specs/2026-11-08-host-bridge.md`: how industry pushes views to a
     factory's dashboard; Obeya pushes its own the same way.
   - `docs/specs/2026-10-29-millwright-chat.md`: the chat page Obeya's
     conversation follows (lines, streams, presence).
   - `docs/specs/2026-11-02-millwright-brainstorm.md` and
     `docs/specs/2026-11-17-yokoten-knowledge.md`: `vipune` and yokoten,
     for the per-person memory.
6. In tehas-industry's code: `crates/workshop/src/` (`assistant.rs`,
   `assistant.md`, `ticket_chat.rs`, `attach.rs`, `markdown.rs`,
   `milestones.rs`, `wizard_api.rs`, `session.rs`), `crates/wizard/`,
   `crates/queue/src/` (`order.rs`, `milestone.rs`, `epic.rs`, `pick.rs`),
   `crates/settings/src/lib.rs` (the `[wizard]` table, the pattern for
   `[obeya]`), and `AGENTS.md` (its gate, its rules).
7. In tehas (`tehas-app/tehas`): `host/docs/api.md` ("The host bridge",
   `tehas panel`, `tehas host-message`) and `host/fun/` (the beesknees26
   theme, `business.css`, `favicon.svg`, `tehas-logotype.svg`).

## A planning session

1. The open questions below were settled as assumptions (A1 to A21 in
   `docs/decisions.md`); confirm them with the owner, one at a time. They
   were:
   - a service of its own, or a part of the workshop shipped from here as a
     crate (`docs/architecture.md`, "Open");
   - the per-person memory: `vipune` with a store per login, or a store of
     Obeya's own; where it lives, how long it keeps chats;
   - "current" or "live" for the latest released minor (the ticket state
     spec and Obeya disagree);
   - the URL Obeya is exposed at.
2. Write the spec, `docs/specs/2026-11-18-obeya.md`, in tehas-industry's
   spec style: why, decided by the owner, goals, non-goals, anti-goals,
   how it works, order of work, left open. It names the oracle and lists
   what it changes in the other specs.
3. List the asks of other repositories as issues there, each standing on
   its own: in tehas, a menu item that opens a page of its own; in
   tehas-industry, `[obeya]` settings, the unit, the key, the routes, the
   bridge merge, the release rules in `queue`.
4. Break the build into pull requests in the order below, each with the
   oracle scenarios it makes pass.

## The build, in order

From `docs/architecture.md`, "Order of work":

1. tehas: a menu item kind that opens a page of its own.
2. tehas-industry: `[obeya]` settings (fail closed), `industry obeya
   create` and its unit, `INDUSTRY_OBEYA_KEY`, the routes Obeya needs, the
   merge of Obeya's bridge fragment (designed, not built yet: a separate
   check), the release rules in `queue` with their tests.
3. Here: the program; the pages, built from the prototype's parts and
   checked with the oracle's scenarios; the sign-in hand-off; the
   per-person memory adapter; commands; attachments behind their setting.
4. tehas-e2e: Obeya in the manifest and a run that opens it on a factory.

## Working here

- Dev servers bind to `0.0.0.0` so the owner can open them over the LAN.
  The prototype is usually served on port 8765.
- The URL always names the view on screen. Opening a chat, a ticket, a
  release, a "View all" list or a dialog worth returning to updates the
  address, with an anchor, a path or another durable form, so a copied
  link, a reload or the back button lands on the same view. Nothing about
  the view lives only in memory or in browser storage. The prototype does
  this for every view, with the route after `#` (`index.html#/t/431?view=ticket`);
  the build has the same route under `/f/<factory>`. The spec lists the URL
  of each view (section 3), and `docs/decisions.md` maps the two forms.
- Every pull request: the oracle passes; a behaviour change updates the
  prototype, its scenario and `docs/decisions.md` together.
- Nothing merges on its own; the owner merges, tags and deploys.

## The owner's preferences, seen in these sessions

- Calm and uncrowded pages, with whitespace and separators.
- The beesknees26 look of the factory dashboard: its tokens, its header
  (logo, logotype, product tag), its footer.
- Professional, plain words; no friendliness for its own sake.
- Lists of more than seven items get "View all" into a sortable list.
- Decisions with the person: nothing is filed, moved or changed without a
  press, and work in progress is never pulled from the production line.
