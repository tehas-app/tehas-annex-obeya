# Bot surface: Obeya chats on Slack, Teams and the like

Date: 2026-12-03. A scope and plan, not yet a build. It waits on the v2
release line and the trio programme manager's go (per the owner's word
that routine calls are the PM's). Nothing here merges on its
own: each step opens a pull request and stops.

## What it is

The person talks to their helper where they already are: in a direct
message on Slack, on Teams, or on any platform a connector speaks for.
Same chats, same helper, same presses. Obeya grows a generic bot surface;
each platform comes as its own plugin repository, `tehas-plugin-slack`
first as the reference implementation. The helper assistant spec already
listed this as a later goal: "the bot in Teams or Slack. Both would use
the same skills later" (`docs/specs/2026-11-22-helper-assistant.md`,
"Not goals").

The surface is generic in Obeya's terms, as every outside system is
(R2). Obeya knows "a connector", "a platform person id", "a delivered
line", "a press token". It never knows Block Kit, Adaptive Cards, a
channel id's shape or a signature header. Those live in the connector.

## Why a connector, and what the plugin is

The tehas plugin system v2.1 (spec 2.0.0 "the operator") cannot receive a
webhook. A plugin run has no network and no listening socket; the `http`
grant belongs to the `adapter` kind alone; inbound webhooks are named
backlog in the operator spec (section 10.11, with its own rule: verify
`X-Hub-Signature-256`, check freshness). Outbound calls to one outside
service do fit: an adapter with exact `origins`, the credential held by
the host, industry's gateway able to attach it
(tehas-industry `docs/specs/2026-11-23-plugin-endpoints.md`).

So the split follows the console precedent (tehas-plugin-console: what
the plugin runtime cannot do is a feature; the plugin ships what it can):

- **Obeya** owns the bot surface as a feature of its own: the inbound
  route, the chats, the turns, the linking, the presses. This keeps hard
  rule 2 (only through industry for factory matters; a chat message is
  not a factory matter), hard rule 3 (private by default) and the press
  rule (the person presses, the helper only offers).
- **`tehas-plugin-slack`** (reference implementation, its own repository,
  owned by the Obeya line as the console plugin is) ships:
  - the **connector**: a small program with no state of its own beyond
    its secrets. The platform posts its events to the connector; the
    connector verifies them with the platform's signing secret (which
    only it holds), normalizes them to Obeya's wire, and forwards them
    to Obeya's inbound route. Obeya calls it back to deliver: it gets
    Obeya's generic form of a line (text, choices with opaque tokens,
    card marks) and renders it to the platform; it calls the platform's
    API with the platform's token, kept in its own secrets file, in the
    repository never (hard rule 6).
  - the **plugin parts that v2.1 allows**: manifest v2 with a view for
    "Connect Slack" and connector status in the dashboard, an `adapter`
    kind for the platform's API when the gateway hosts the credential,
    and skills and tools as additive shaped parts (D14, D34). The views
    come when the 2.1 runtime is real; the connector does not wait for
    it.
  - its own contract tests: recorded samples of the platform's events
    and API answers, as Obeya's industry tests read industry's samples
    (R7).

A file `docs/research/` note and the operator spec's backlog are the
evidence that this is the only shape the plugin system permits today.
When tehas adds the inbound webhook surface (a plugin-surface request,
below), the connector can fold into the plugin runtime and the wire stays
as it is.

### The wire

One owner, Obeya's (R1), versioned: `{"bot_surface": 1}`. Expand, then
contract (R9). Typed across the seam, no `Value` (R4):

- **In**, connector to Obeya, `POST /bots/<connector>/event` with the
  connector's key (a secret Obeya and the connector share, from
  Obeya's `config.json`; the route is not a page route and a wrong key
  answers 404): one of four named events, in Obeya's terms only.
  - `Said { connector, platform_person, text, thread }`: the person
    typed at the bot.
  - `Pressed { token }`: the person pressed a choice Obeya delivered.
    The token is Obeya's own, opaque to the connector.
  - `Linked { code, platform_person }`: a link claim.
  - `Unlinked { platform_person }`.
- **Out**, Obeya to connector, `POST /deliver` with Obeya's key:
  `Deliver { platform_person, chat_ref, line }`, where `line` is
  Obeya's typed form: the text, its speaker kind, the choices as
  `{ label, token }`, and the marks the page reads too (draft card,
  shaped label per D14, "by <login>" per D34). And `Recall { token }`
  to grey a choice the person took elsewhere or that has gone stale.

Failures, retries and time limits sit in each side's client, a few named
outcomes out (R6): `Delivered`, `Unknown`, `Down`, `Refused`. A delivery
that cannot be made is not retried into spam: the line stays in the chat,
the follow says "not delivered", the next news retries once.

## Identity and linking

The person is still their login on industry, exactly as on the pages
(architecture.md, "Who is signed in"). The connector only ever carries a
platform person id, never a login, never a token.

- The person signs in to Obeya in a browser as today, opens **Connect**
  in the menu, and picks a connector the factory has set. Obeya makes a
  one-use code (short, timed out, one attempt per use; the pure rules in
  `decide::bots`).
- The person messages the bot: `link <code>`. The connector relays
  `Linked`; Obeya binds the platform person id to the person's store key
  in the shared store. The page says "Slack connected" when it sees the
  row (live `hello`-adjacent event, or a poll while the dialog is open).
- One platform id binds to one person, one person once per connector.
  Rebinding needs both the page and a fresh code. `unlink` at the bot
  removes the row; the page offers it too. Removing a chat or clearing
  history behaves as rule 3 says, and unlinking is separate: it stops
  delivery, it does not delete chats.
- An unlinked platform person gets one sentence and nothing else:
  "I don't know you yet. Sign in to Obeya and use Connect." It is the
  same sentence for a bad code and an unknown id, so the bot reveals
  nothing. Fail closed.
- A press delivered to a bot needs the person's live industry session,
  as every press does today. When it is gone, the press answers
  "Sign in to Obeya first" on the bot and the choice stays open. Obeya
  never presses for the person from a bot message. This is the whole
  safety of the surface: the bot is a window, not a delegate.

## What the person can do (release 1)

Yes:

- Say anything to the bot. It lands in a chat as `say` does: a mention
  of a ticket (`#418`) or an epic routes to that chat through the pure
  refs rules (`decide::refs`); otherwise it continues the chat the bot
  thread maps to; a first message makes a chat as today. The helper
  turn runs unchanged, with the person's session, skills shaping (D14)
  and the token limit.
- See the answer: helper text, the choices as buttons (one primary per
  set, the platforms' own rule the research found: Teams shows at most
  three, Slack one primary), the draft card as text plus a link, a
  plugin answer drawn by its text as D34 says.
- Press a choice. It goes through Obeya's `choose` path, the same
  `claim_choice` claim, so a press taken in a browser wins once and the
  bot's button greys (`Recall`).
- Follow a chat on the bot: a per-chat "Follow on Slack" mark, set in
  the chat's view or by the bot ("follow", "stop following"). New
  helper lines and millwright tellings for a followed chat are
  delivered to the person's bot thread. This is the person's own chat
  only, never another's (rule 3), and never through the host bridge,
  which is public (rule, architecture.md "Public by construction").
- Read the board and ask the same questions as in the web chat: the
  tools are the turn's tools, unchanged. The bot adds no tool.
- Ask for the course, the health line, the plain things the pages say.
  Words stay the server's own (`plain::sentence`), platform-rendered by
  the connector.

Not in release 1, each a later step:

- Rooms in channels (D18). It needs its own privacy pass: a channel is
  not one-to-one. Only D18's room rules carry over, with the channel's
  own audience.
- Attachments and uploads; the wizard's file parts.
- Millwright ask answers over the bot beyond what a `Pressed` covers.
- Search UI in the bot (the person can ask; there is no slash command
  for it yet).
- Offline press consent (presses while signed out). That is an industry
  ask at most, and no today for now.
- Teams and any second platform until the wire has one real connector
  beside the fixture.

## The pieces, in Obeya's terms

- **`crates/port/src/bots.rs`**, new: the two port traits in Obeya's
  terms, `Connector` (outbound: deliver, recall, and the address and
  name from config) and the inbound event types above, plus
  `BotsStore` for the link rows (or a part of `Shared`, decided at the
  interface, R7 style). No supplier word anywhere near them.
- **`crates/core/src/decide/bots.rs`**, new, pure with its own tests:
  the link code rules, which lines may be delivered (own chat, followed,
  person's session alive or not required for text), button token shape
  and staleness, the one sentence for the unknown, per-person rate
  limits. No network, clock or files inside (R3).
- **`crates/obeya/src/web/bots.rs`**, the edge: `POST
  /bots/<connector>/event` (connector key, body cap, time limit, like
  every api route: person standing resolved before the body, `Origin`
  does not apply as the caller is not a page; the connector key is the
  proof), and the `choose`/`say` reuse. Pages: the Connect page and the
  per-chat follow mark, in `web/api.rs` as small routes.
- **`crates/adapters/src/bots/`**: the client for the wire out
  (retries, one named outcome per failure, R6). The connector itself is
  not in this repository; the fixture mode grows an **echo connector**
  in `crates/obeya/src/fixture/`, a second listener that speaks the wire
  both ways and prints what it would post. The oracle drives the bot
  scenarios through the echo connector, so the built Obeya replays them
  without any platform (hard rule 1).
- **Store**: shared `obeya.db` gains `bot_links(connector,
  platform_person, key, at)`, index on `(connector, platform_person)`;
  person store gains `follows(cid, connector, on)` or a `chats` column,
  decided against the schema's one owner at design time (the table
  version rises with a `PERSON_STEPS`/`SHARED_STEPS` step, folders and
  modes as the rest). The wire's JSON is the connector protocol's,
  frozen at the connector's first release (R9, as `lines.data` is).
- **Config**: `config.json` grows `bots.<connector>` with
  `{"url": …, "key": …}` and a name and label for the page; every table
  still refuses unknown keys, fail closed before a page (rule 4).
  Industry writes it from a new `[obeya.bots.<name>]` settings table
  (`url`, `label`, `enabled`; the shared keys in industry's Secrets, as
  `INDUSTRY_OBEYA_KEY` is). A malformed table stops `industry obeya
  create` before it touches anything, as `[obeya]` does.
- **Limits**: `[obeya.limits]` grows `bot_messages_per_10_minutes`
  (per person) and the delivery queue's depth; the token budget is the
  turn's own, already checked. A person who sends nothing but bot
  messages still spends the same budget as one who types it in.
- **Live**: a person's stream gains nothing new in 1.0; the follow
  marks travel as a chat's `Summary` already does. The Connect page
  reads like the rest, a kit feed.

## Words and looks

The bot's words are the server's own, the polite and plain set, with no
exclamation marks and no tracker names ("File 4 tickets", never "on
GitHub"), which the connectors must keep: the wire carries the sentence,
the connector may only wrap it. The Connect page and the follow marks
are page parts, so the owner's method for UI work applies: bring
`prototype/index.html` up to whatever the build gains, design the Connect
page, the follow marks and the card forms there first over the LAN, and
only then port with the scenarios. `TOUR` in the prototype and in
`crates/obeya/assets/obeya-tour.js` gains its part in the same pull
request (decision D4; the tour scenario fails while a step points at
nothing). A new page part means the pages' byte ceilings: a rise comes
with its own commit and its `why`, per the ruling of 2026-11-26
(correctness and fail-closed cost their own bytes; the R4 floor-list
items go to the beta boss item by item as before).

## Tests and gates

Each pull request runs the whole gate as AGENTS.md says: `cargo fmt`,
clippy with `-D warnings`, `cargo test`, the page tests and tsc, the
oracle on both drivers, `npm run test:browser`, and
`python3 -I scripts/architecture.py` with its own tests. On top:

- `decide::bots` has pure tests, as every pure decision does.
- The wire has contract tests at the interface (R7): the echo connector
  answers the port; the only place the wire's JSON is named is its
  contract test and the protocol's fixture files under
  `tests/` (samples of every inbound and outbound shape, as
  `tests/industry-samples/` does for industry).
- `tests/it/bots.rs`: linking end to end with the echo connector, the
  one sentence for the unknown, a press that wins once across browser
  and bot, a press refused without a live session, delivery that fails
  and retries once, the rate limit, unlink.
- New oracle scenarios, prototype and built, on the echo connector:
  "a message to the bot lands in the chat and the answer comes back",
  "a press on a bot choice is the person's press, once", "an unknown
  person gets the one sentence", "a followed chat delivers news, an
  unfollowed one does not".
- In `tehas-plugin-slack`: contract tests against recorded Slack
  samples (Events API payloads, Block Kit answers), a signature check
  that refuses a forged `X-Slack-Request-Signature` and a stale
  timestamp, and a run against the echo Obeya fixture.

## Phases

Each is one pull request at a time, the gates above, the architecture
review questions answered in the request (`docs/architecture-review.md`).

- **P0. The design.** This plan reviewed against the rubric, the spec
  written to `docs/specs/2026-12-03-bot-surface.md`, the decisions
  entered in `docs/decisions.md` (next D numbers), the wire's fixture
  files drafted. The programme manager's ruling on scope and the calls
  below, as the trio's word makes recommendations decisions.
- **P1. Obeya, the surface with the echo connector.** Port, `decide`
  rules, inbound route, delivery, linking, follow marks, config, store
  step, fixture connector, tests, prototype parts, tour. The wire is
  frozen additively from here (`bot_surface: 1`).
- **P2. Industry, the settings.** `[obeya.bots]` table, fail closed;
  `bots` written into Obeya's `config.json`; the shared keys in
  industry's Secrets; `industry obeya create` unchanged otherwise. A
  pull request in tehas-industry, its own gate, its samples refreshed.
- **P3. `tehas-plugin-slack`, the reference connector.** Events API
  endpoint with the signature rule the operator spec's backlog names,
  Block Kit rendering of the generic line, the link handshake, delivery
  with the grey-out. Manifest v2 with what 2.1 allows today; its view
  waits for the runtime like the console's does. Recorded samples and
  contract tests.
- **P4. A second connector proves the generic (`tehas-plugin-teams`).**
  Adaptive Cards, the Activity protocol. If anything in the wire has
  Slack in its shape, P4 is where it is paid for; fix it in the
  protocol, not the connector (R1).
- **P5, later,** as separate plans of their own: rooms in channels with
  their own privacy pass; attachments; a gateway-hosted credential for
  platform APIs (industry's endpoint work); the plugin-surface ask
  landing and the connector folding in; counts and telemetry inside the
  learning loop's rules.

## Asks of other repositories

- **tehas** (`tehas-app/tehas-factory`): a plugin-surface request, in
  the shape `plugins-2.1-readiness-draft/docs/specs/2026-11-23-plugin-surface-requests.md`
  uses: an inbound webhook front door for a plugin, following the
  operator spec's own backlog rule (verify signature, check freshness,
  no plugin listening). Until it lands, the connector stands outside the
  plugin runtime, as the console's backend stands outside it.
- **tehas-industry**: the `[obeya.bots]` settings table and the
  `bots` table in the written `config.json` (P2). Later, a gateway route
  that attaches the platform credential for the connector's outbound
  calls, if the owner wants the token at industry rather than the
  connector (tehas-industry `docs/specs/2026-11-23-plugin-endpoints.md`
  is the road).
- **Nothing of Obeya goes into the host bridge** for this: the bridge
  stays public by construction and the bot surface is one-to-one.

## Open questions, with the recommendation taken as decided

Answered 2026-12-03 under the standing word that these recommendations
are decisions; the owner may overrule any, and the programme manager
rules first on scope.

1. **Where the platform posts.** *Decided:* to the connector, which
   verifies with the platform secret and forwards to Obeya. Posting
   straight to Obeya would put platform knowledge (signature schemes)
   into the signed binary and break R2.
2. **Presses from a bot with no live session.** *Decided:* refused,
   with the sign-in line. The press is the person's, and the person is
   their industry session.
3. **Channels and mentions.** *Decided:* release 1 answers direct
   messages only. A channel is not one-to-one and needs the rooms pass.
4. **The connector's platform token.** *Decided:* the connector holds
   it in its own secrets file, not in the repository, not in industry
   yet. Moving it to the gateway is P5.
5. **Does the connector speak to the person's browser at all?**
   *Decided:* no. The page talks only to Obeya; the person links by
   code. No third-party script on Obeya's pages, whose CSP is
   `script-src 'self'`.
6. **One connector process per platform, per industry, or per
   factory?** *Decided:* per industry (Obeya serves several factories;
   the wire carries the factory as every Obeya call does). A factory
   without `[workshop] obeya` has no bot either.

## What would make this fail, and the honest limits

- The plugin runtime is a draft (target mid-Feb 2027); the plugin views
  here ride on it and may slip. The feature does not wait.
- The wire is the risky part: it freezes with P1, and P4 pays for it if
  it is Slack-shaped. Keep its vocabulary to what the pages already
  render, which is the same typed line the page reads.
- Sessions: a bot window is only as alive as the person's industry
  session. Expect "sign in" lines; that is the safety, not a bug.
- Platform review: Slack app and Teams bot review are outside our
  gates; plan slack in the schedule, not in the contract.
- A platform's message length, rate and edit rules are the connector's
  problem, not the wire's; a delivery a platform refuses becomes the
  "not delivered" state, never a silent drop.
