# Bot settings: the Obeya-side draft of the tehas-industry proposal

Date: 2026-12-05. This is the Obeya-side draft of what tehas-industry
would do for the bot surface, part P2 of Obeya's bot surface plan
("Bot surface: Obeya chats on Slack, Teams and the like", 2026-12-03;
Obeya's own document, landing in its docs/plans/ with the
programme's go). Every line this draft quotes from that plan is
quoted here in full, so the draft reads on its own.
The programme manager carries it into tehas-industry; it is not a pull
request there yet. No code of Obeya's or of industry's changes here, and
the bot surface's build steps wait on the programme's go. Where this
draft speaks of what industry would do, it proposes: industry's own
gate and its maintainers rule.

The plan's P2, quoted in full:

> **P2. Industry, the settings.** `[obeya.bots]` table, fail closed;
> `bots` written into Obeya's `config.json`; the shared keys in
> industry's Secrets; `industry obeya create` unchanged otherwise. A
> pull request in tehas-industry, its own gate, its samples refreshed.

For context in one paragraph: the bot surface lets the person talk to
their helper from a direct message on a platform, same chats, same
helper, same presses. Obeya owns the surface; each platform comes as a
connector beside the factory, `tehas-plugin-slack` first. The connector
posts events it has verified to Obeya's inbound route, and Obeya calls
it back to deliver lines. Industry's part is only the settings below:
so that an enabled connector appears in Obeya with its address, its
label and its shared key, fail closed.

## What industry is asked for, in short

1. A new settings table, one per connector: `[obeya.bots.<name>]`.
2. Writing the enabled connectors into Obeya's `config.json` as a new
   `bots` table, which widens that frozen term additively.
3. Holding one shared key per enabled connector in industry's Secrets,
   as `INDUSTRY_OBEYA_KEY` is held, and giving it to Obeya through the
   serve's secrets directory.
4. A new optional key in industry's `[obeya.limits]`,
   `bot_messages_per_10_minutes`, passed through into Obeya's
   `config.json` beside the other two limit numbers.

And what is not asked: no platform knowledge in industry (no signature
schemes, no card formats); no chat or link data in industry (the
person's chats, the link rows and the follow marks stay in Obeya's own
stores); no new `/obeya/*` routes; nothing new in the host bridge,
which stays public by construction.

## The settings table

Beside `[obeya]` in industry's settings (`crates/settings`):

```toml
[obeya.bots.slack]           # one table per connector; optional
url = "http://connector.tehas:8790"  # the connector's address Obeya calls
label = "Slack"              # what the Connect page shows
enabled = true               # optional, false by default
```

The plan's line, quoted in full:

> Industry writes it from a new `[obeya.bots.<name>]` settings table
> (`url`, `label`, `enabled`; the shared keys in industry's Secrets, as
> `INDUSTRY_OBEYA_KEY` is). A malformed table stops `industry obeya
> create` before it touches anything, as `[obeya]` does.

Field rules, following the `[obeya]` pattern (a malformed value is
refused and stops the command before it touches a factory):

- The table name is the connector's name: lowercase letters, digits
  and hyphens. It is the key in Obeya's `config.json`, and, upper
  cased with every hyphen turned into an underscore (industry's own
  `env_suffix` rule, the one that gives a factory `ms-teams` the key
  name `INDUSTRY_MCP_KEY_MS_TEAMS`), the middle of the key's name:
  `ms-teams` gives `INDUSTRY_OBEYA_BOT_MS_TEAMS_KEY`.
- `url`: an origin, http or https, with a host, no user info, no query
  and no fragment. Anything else is refused, as `[obeya] url` and the
  written `workshop.url` are refused today for what they are. Whether
  Obeya's first connector client speaks TLS is Obeya's own call for its
  build step, so the settings accept both schemes and industry need
  not guess.
- `label`: a short one-line name for the Connect page, shown as it is
  set.
- `enabled`: a bool, false by default. A connector is off until it is
  set on, as `[workshop] obeya` and `attachments` are.
- Unknown keys inside the table are refused, as every settings table
  refuses them.
- The bot belongs to the industry, not to one factory: Obeya serves
  several factories, and the connector's wire carries the factory with
  every call. A factory without `[workshop] obeya` has no bot either,
  so the table has no factory key and no per-factory override.

The bot's rate limit rides along as one new optional key in
`[obeya.limits]`, beside the two it already holds:
`bot_messages_per_10_minutes`, above 0, with the default in Obeya's
code, passed through into Obeya's `config.json` exactly as
`messages_per_10_minutes` and `tokens_per_person_per_day` are today.
That table refuses unknown keys too, so this key is part of the ask.

## What industry stores

- The settings table: the settings repository, beside `[obeya]`.
- The shared key, one per enabled connector: industry's Secrets, as
  `INDUSTRY_OBEYA_KEY` is. The key joins the list of keys industry's
  settings step generates, beside Obeya's own key, the factories'
  gateway keys and the workshop's keys. When `[obeya.bots.<name>]`
  is enabled and the Secrets hold no value for the name yet, that
  step writes a fresh key and names what it generated, never the
  value. `industry obeya create` reads what the Secrets hold and
  generates nothing itself; a missing key for an enabled connector
  stops it by name, fail closed, as a malformed table does. Never
  printed, and never copied into the settings repository.
- Nothing else about the bot. No chats, no link rows, no follow marks,
  no platform person ids: those are Obeya's stores and stay there. No
  platform tokens: the plan has decided the connector's platform token
  "the connector holds it in its own secrets file, not in the
  repository, not in industry yet".

The connector's own copy of the key: industry sets up no connector,
so the owner hands the key over once, by copy. The value sits in
industry's Secrets, beside `INDUSTRY_OBEYA_KEY`, where the settings
step wrote it; the owner copies it from there into the connector's
secrets file, beside the platform token. Obeya reads its copy from
the key file `industry obeya create` writes in the serve's secrets
directory, and the connector reads its copy from that file. The two
copies are one value: a mismatch answers 404, as the inbound route
rule says.

## What industry writes, and how Obeya reads it

`industry obeya create` already writes Obeya's `config.json` and hands
the serve `--config`, `--state` and `--secrets`. Two additions, both
additive:

| New part | Where | Shape |
| --- | --- | --- |
| `bots.<name>.url` | `config.json` | origin, http or https, host only |
| `bots.<name>.label` | `config.json` | the one-line Connect label |
| `INDUSTRY_OBEYA_BOT_<NAME>_KEY` | a file in the `--secrets` directory, one per enabled connector | mode 600, or 640 and root's |
| `limits.bot_messages_per_10_minutes` | `config.json`, beside the other two limit numbers; it carries the value of the new optional `[obeya.limits]` key of the same name | optional, above 0, default in the code |

Written for enabled connectors only; `enabled = false` means no table
in `config.json` and no key file, as today's optional settings work.

Obeya reads them as it reads its settings today: at startup, before it
serves a page, and what it cannot read it refuses with 78 rather than
guess (fail closed). A missing, short or empty key for an enabled
connector is a 78 naming the file and never what is in it, the way
`INDUSTRY_OBEYA_KEY` (one word of 32 characters or more, from the
environment only) and the gateway key file (mode 600, or 640 and
root's) are refused today by name only.

A `config.json` written before this feature has no `bots` table and
no bot limits key, and an Obeya that knows them serves exactly as it
does today without them. An older Obeya refuses unknown keys in every
table, so it would stop with 78 on a `bots` table it does not know
and, the same way, on a `bot_messages_per_10_minutes` key inside
`limits`. The order matters for both, and it is the one Obeya took
for `industry_version` at v1.0.0 (R9, expand, then contract): the
Obeya release that accepts `bots` and that limits key ships first and
its release notes name that first tag; industry writes the table and
the key only for the Obeya release it pins (`[obeya.release] tag`)
once that release accepts them. No Obeya is ever handed a table or a
key it cannot read.

## What stays as it is: the reads through the API

The API is frozen after the v2.1 betas, and this proposal consumes it
as it stands. The bot surface adds no industry read: every call a bot
turn makes is a call the web pages make today, with Obeya's key and
the person's session, unchanged.

A bot message reaches a person only while they are signed in to
Obeya: sessions live in memory only, they end after 12 idle hours,
and a restart signs everyone out. Expect "sign in" lines from the
bot; that is the safety, not a fault. Obeya never presses for a
person who is signed out: a choice stays open until that person
signs in and presses it themselves.

| The bot needs | It uses, exactly as today |
| --- | --- |
| the person and their session | `GET /obeya/who`, the sign-in hand-off |
| the board, tickets, releases, the live stream | `GET /obeya/f/<f>/tickets`, `/releases`, `/ticket/<n>`, `/events` |
| the helper's turn and tools | the gateway's wire and the tool set, unchanged |
| a press on a choice | `POST /obeya/f/<f>/ticket/<n>/act`, with Obeya's own once-only claim |
| what a turn files or comments | `POST /obeya/f/<f>/file`, `/ticket/<n>/comment`, `/ticket/<n>/text` |

The shared connector key never travels these routes: it opens Obeya's
inbound route from the connector and the connector's route from Obeya,
between the two only. A wrong key answers 404, as the plan's inbound
route already says.

The frozen terms this proposal does not touch: industry's `/obeya/*`
routes as Obeya sends and expects them, the gateway's wire, the bridge
fragment, the stores' schema, the serve command line and exit codes,
the sign-in hand-off, the page addresses, the release assets. The only
frozen term that widens is `config.json`, additively, as above. If the
surface later needs a route industry does not have, it comes as its own
additive ask in tehas-industry; the plan's P5 names one such ask
already, "a gateway route that attaches the platform credential for
the connector's outbound calls, if the owner wants the token at
industry rather than the connector". It is not part of this draft.

## Boundary rules

- The host bridge takes nothing, and the bridge fragment's contract
  does not change. The bridge's answer is the same for every visitor
  of the dashboard, "so nothing personal goes into it: no chat's
  words, no person's name, no count of one person's chats". A followed
  chat delivers to that person's own bot thread only, never through
  the bridge.
- Keys never appear in pages, logs or command lines. The Connect page
  reads names and labels, never a key. Log and error text names the
  setting or the file and never its value, as the key rules do today.
  The scrub that keeps `INDUSTRY_*KEY*` out of child processes keeps
  holding, and a connector key stays out of the environment so it has
  nothing to be scrubbed from.
- One connector's key is one shared secret between Obeya and that one
  connector. It opens no other connector's route, no page route and no
  industry route, and it says nothing of any person: the connector
  carries only platform person ids, never logins or sessions.
- Fail closed on both sides: industry refuses a malformed table before
  `industry obeya create` touches anything, as `[obeya]` does; Obeya
  refuses a malformed setting before it serves a page.

## What this draft is not

- Not code. The Obeya parts (the port, the pure rules, the inbound
  route, the Connect page, the stores' step, the echo connector) are
  the plan's P1, which comes later with the programme's go.
- Not the connector. `tehas-plugin-slack` is its own repository (P3),
  and a second platform proves the generic in P4.
- Not the plugin-surface ask to tehas, and not the gateway credential
  ask: each is its own proposal in its own repository (P5).

## Open points, with what Obeya recommends

- Where the shared key sits: its own file in the serve's secrets
  directory, one per enabled connector, as the gateway key file is
  today, and never a value inside `config.json`. The mode and
  ownership check (600, or 640 and root's) already guards that
  directory, its error rules already name the file and not the value,
  and `config.json` stays settings only, so no page copy and no
  support copy can ever carry a key. The plan's line shows `key`
  inside the written table; this draft asks industry to keep the key
  in Secrets and hand it to Obeya as the key file, the one shape
  Obeya reads. `config.json` widens only by the `bots` table and the
  new limits key above, and that widening gets its own entry in
  `docs/stability.md` when the Obeya part lands: OB-20 recorded that
  unknown keys there stay refused, so every widening of the file is
  named in it. What may not change: the key is never on a page, in a
  log or on a command line.
- The limits field, `bot_messages_per_10_minutes`, rides along here as
  an optional pass-through with a default in the code, so industry's
  gate touches these settings once. The delivery queue's own depth is
  an Obeya default, not a setting ask.
- `industry obeya create` is otherwise unchanged, as P2 says: no unit
  changes, no new commands, no other config written.
