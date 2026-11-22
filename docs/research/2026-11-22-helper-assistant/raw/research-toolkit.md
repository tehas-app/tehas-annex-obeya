# The helper's toolkit, as it stands

Read-only research. Refs: tehas-obeya `origin/main` 9a97ae6, tehas-industry
`origin/main` 033fd78a, tehas `origin/main` a0aa16a5,
tehas-plugin-mattpocock-skills `origin/main`. Paths are relative to each
repository. "Code" is what the files say. "Inference" is my reading.

---

## 1. Buttons in and under a chat (Obeya)

### 1.1 Where a button can come from

| # | Source | Where drawn | Label decided by | Code |
|---|--------|-------------|------------------|------|
| a | Helper proposal (`propose_press`, `propose_move`, `propose_text`, `propose_change`, `propose_plan`, `point_to_chat`) | Under the helper's line, class `obeya-choices obeya-offer` | Code, except the free text inside three labels (below) | `crates/obeya/src/tools.rs:256-266, 287-306, 481-611, 613-650, 654-693, 698-767`; drawn `assets/obeya-chat.render.js:146-154` |
| b | Question choices (`offer_choices`) | Under the helper's line, class `obeya-choices` (no `obeya-offer`) | The model, whole label, 1 to 3 of at most 60 characters | `tools.rs:18, 179-188, 269-286` |
| c | "Not now" | Appended by code after proposals | Code | `turn.rs:541-551` |
| d | Fixed first question of the wizard | Under a fixed helper line | Code: "An idea for something new or better" / "Something isn't working" | `web/chat.rs:22-26, 84-96, 137-139` |
| e | Obeya's own routing lines, no model | Under a fixed helper line | Code: "Send this to the #N chat", "Start a chat about #N", "Continue there", "Keep it here", "Share it with the team" | `web/chat.rs:173-206, 236-261, 315-326` |
| f | Failed turn | Under "The helper could not answer just now. Try again soon." | Code: "Try again" | `turn.rs:47-56` |
| g | After filing | Under the fixed "where it is" line | Code: "Ask for a blueprint" | `web/chat.rs:1533-1579` |
| h | Draft card | On the card | Code: "File the ticket" / "File N tickets" (`fileLabel`), "Change it", "Keep as draft", "Keep it as one ticket" / "Split it again", a tick box per sub-ticket | `assets/obeya-draft.render.js:16-28`, `assets/obeya-text.js:115` |
| i | Change card (`propose_change`) | Card above the buttons | Code: "Change it" on the card; "Change the ticket" + "Not now" under the line | `assets/obeya-edit.render.js:24`, `decide.rs:2077`, D6 `docs/decisions.md:737-756` |
| j | Actions row under the box (D2, D3) | `section.obeya-acts-panel`, heading "Actions" | Code. Labels from `PRESS` | `assets/obeya-chat.render.js:98-119, 279-287`; `assets/obeya-text.js:207-244`; order `assets/obeya-fit.js:6-11` |
| k | Millwright's ask and the frozen band | Over the stream | The ask's options are the millwright's words | `assets/obeya-chat.render.js:74-81`, `assets/obeya-chat.model.js:25-41` |
| l | Start cards of an empty chat | In the greeting | Code | `assets/obeya-chat.render.js:20-22, 38-39` |
| m | Chat head corner | Top of chat | Code: "Show the logbook", "Prioritize #N", "Pin to top"/"Unpin", "Remove chat", copy id | `assets/obeya-chat.render.js:57-70` |

### 1.2 Labels of helper proposals (code, `decide::press_label`, `decide.rs:1042-1057`)

- start: "Approve". retry: "Try again". top: "Move to the front". release:
  "Lift the hold". plan: "Ask for a blueprint". refine: "Refine".
- hold: "Hold, saying: {reason}". The reason is the model's, one line, at
  most 300 characters (`tools.rs:512-517`). B12 (`decisions.md:476`) puts
  the reason on the button on purpose, so the person sees every word that
  is posted.
- answer: the question's choice, word for word, as the factory's planner
  wrote it (`tools.rs:523-528, 578-587`). No length limit in Obeya.
- reply: "Reply to the planner: {words}". The words are the person's own,
  checked against what they typed in this chat (`tools.rs:531-544`,
  `decide::own_words` `decide.rs:1181`), up to `REPLY_MAX` 4000 characters
  (`decide.rs:1131`). The whole of it is the button's label.
- move: "Move it to the current release, as a patch" / "Move it to the
  next release" / "Move it to the backlog" (`tools.rs:638-642`).
- plan (releases): "Open the releases with a plan" (`tools.rs:261`).
- text: "Add to the ticket", with the point shown above as a quote
  (`decide.rs:1340`, `tools.rs:681-692`, `obeya-chat.render.js:140-141`).
- change: "Change the ticket" (`decide.rs:2077`).
- point_to_chat: "Continue there" + "Keep it here" (`tools.rs:287-306`).

Where the model decides words on a button: `offer_choices` (whole label),
the hold's reason, and indirectly an answer's choice (the planner's words).
Everything else is fixed by code. The system prompt repeats the label names
so the helper calls them the same (`system-ticket.md:16`).

### 1.3 Labels of the actions row (code, `obeya-text.js:208`)

`PRESS = { retry: "Try again", start: "Approve", top: "Move to the front",
hold: "Hold", release: "Lift the hold", plan: "Ask for a blueprint",
refine: "Refine", reply: "Reply to the planner", close: "Close ticket" }`.
A pending press reads "Sent, waiting for the factory" and is off
(`obeya-text.js:212, 231-241`). Order: Prioritize, then hold, plan, refine,
top (`FIRST`), the release `<select>`, "Open preview", "Open the pull
request", the question's boxes (each a primary button, the planner's
words), then release, start, retry, any other, close last, then "Debug
output" when experimental. What does not fit goes under "More actions"
(`obeya-fit.js:1-11, 31`). Hold, Reply and Close open a dialog first
(`obeya-chat.render.js:100-101`, `obeya-acts.render.js:538, 568, 634`). An
epic's row: Prioritize, "Ask for a blueprint", "Move to the front", the
release select, "Close epic" (`obeya-chat.render.js:102-106`,
`obeya-chat.model.js:90-102`).

### 1.4 When a button is off or stale

- Proposal: `enabled` and `why` are copied from industry's `actions` entry
  of the same kind at the moment of the proposal (`tools.rs:588-596`) and
  stored in the line. They are not read again later (code:
  `obeya-chat.model.js:168` uses `it.enabled` as stored).
- If the kind is not among industry's `actions`, the button is enabled with
  no reason (`tools.rs:588`: `(true, None)`). Industry lists only start,
  hold or release, top, retry, plan, plus reply on a question, plus close
  (tehas-industry `crates/workshop/src/ticket_chat.rs:320-327, 355-386`;
  `web/obeya.rs` close_press). It never lists `refine` or `answer`. So a
  proposed "Refine" is always drawn enabled (inference from the two files;
  the press itself is still checked by industry when made).
- Once any button of a line is chosen, every button of that line is off
  (`obeya-chat.model.js:168`: `enabled && !ch.chosen`). The page disables
  the siblings at once on a press (`obeya-chat.render.js:150-151`).
- A line with a change card whose state is not "open" shows no buttons
  (`obeya-chat.model.js:158, 167`). A later change replaces an earlier open
  one (`turn.rs:458-473`).
- Proposals are off while the factory cannot be read, title "Cannot read
  the factory now." (`obeya-chat.model.js:166-168`, `obeya-text.js:55`).
- Server side: `choice_now` is Open, Answered, Replaced (the person spoke
  after it, or a later line has choices) or Missing; `choice_press` lets an
  Open one go, and a Replaced one go too when the page had the chat's
  current version (`decide.rs:754-816`). A closed one answers "That choice
  is no longer open." (`web/chat.rs:967`). So an earlier turn's unpressed
  proposals stay pressable in the scrollback (inference from
  `decide.rs:809-815` and the model not greying replaced lines).
- Pending press (D16): not offered again while it waits; said "sent, waits
  for the factory"; stale after 30 minutes and may be offered again
  (`tools.rs:568-577`, `decide.rs:1298`).
- Frozen: hold and release refused; top refused for the helper (D5);
  move, text and change refused (`tools.rs:495-505, 627-629, 670-672,
  714-717`). Blueprint session open: text and change refused, told to use
  reply (`tools.rs:674-677, 718-721`).
- Shaped turn (plugin skill): hold refused (`tools.rs:506-510`,
  `decide.rs:2067-2072`).

### 1.5 Guard rails on the helper's output

- 3 tool rounds (`turn.rs:23`), 3 tool calls a round (`turn.rs:27,
  403-408`), 3 proposals a turn (`tools.rs:17`, each `propose_*`), one
  `propose_text` and one `propose_change` a turn (`tools.rs:658, 702`).
  The last round offers only `propose_*`, `draft_ticket`, `offer_choices`,
  `keep_for_later` (`tools.rs:212-221`).
- Reply cut at 2000 characters with an ellipsis (`turn.rs:28, 506-511`).
- Phantom button (PR #19): when the answer has no tool call, no offer and
  no choice was left, it is not the last round, and
  `decide::speaks_of_press` is true (the word "button", or press/tap/click
  before a capitalised or quoted name), the answer is sent back once with
  `PHANTOM` (`turn.rs:25-26, 342-391`, `decide.rs:173-191`). It does not
  check that the named button is the one offered, and does not fire when
  any offer or choice exists.
- `own_names`: "Ask for a plan" becomes "Ask for a blueprint"
  (`decide.rs:1302-1305`, `turn.rs:494`).
- `says_go_ahead`: the sentence "Adding it changes the ticket's text, which
  ends any earlier go-ahead." (or the change one) is appended unless the
  text holds "go-ahead" (`decide.rs:1347-1369`, `turn.rs:500-505`).
- Catch-up answers are headed "What you asked while it was frozen"
  (`turn.rs:44, 495-499`).
- An empty answer with nothing left becomes the failed line (`turn.rs:572-575`).
- Industry's sentences are reworded: tracker names, timings, "pull
  request" to "change" (`plain.rs:11-48, 150-215`).
- Choices: refused unless 1 to 3 of at most 60 characters (`tools.rs:278-283`).
- Data given to the model per turn: last 24 lines (`turn.rs:29`), other
  chats' titles (30), and the brief `{says, text, actions, question,
  millwright, pending, blueprint, frozen?, progress?, session?, turn?}` cut
  to 8000 bytes (`turn.rs:125-167`).

### 1.6 How choices and proposals mix (code, `turn.rs:512-571`)

- Proposals only: `offer: true`, and "Not now" is appended unless a "Keep
  it here" is among them.
- Choices only: `offer: false`; the chat counts as a decision open and goes
  under "Needs you" (`turn.rs:571`, `decide.rs:726-738`).
- Both in one turn: `offer` is false, so the proposals are drawn in the
  question's style beside the choices, no "Not now" is added, and the line
  counts as an open decision.
- What a press does (`web/chat.rs:1019-1200`): `press`, `text`, `change`,
  `move` act through industry; `plan` opens Milestones with Auto release;
  `open`, `continue`, `sendto`, `share` are Obeya's own; `keep` and `again`
  run a new helper turn; anything else (`reply`: a question choice, and
  "Not now") posts the label as the person's message and runs a new helper
  turn (`web/chat.rs:1184-1199`).

### 1.7 Likely sources of confusing buttons

Each is an inference from the code named.

1. **Two names for one press reach the model.** The brief gives industry's
   `actions` raw, with industry's `text`: "Start", "Hold", "Release", "To
   the top", "Retry", "Blueprint" (tehas-industry `ticket_chat.rs:320-327`;
   Obeya `turn.rs:126`, `tools.rs:374`). Obeya's buttons read "Approve",
   "Lift the hold", "Move to the front", "Try again", "Ask for a
   blueprint". Only "Ask for a plan" is corrected after the fact
   (`decide.rs:1302`). The state has the same split: industry's "Not
   assigned" / "Assigned to be worked on" (`queue/src/ticket.rs` `says`)
   beside Obeya's "waiting for a go-ahead" / "waiting its turn"
   (`decide.rs:100-112`).
2. **Duplicates of the actions row.** The intro turn tells the helper to
   "offer what fits" as soon as a ticket chat is made (`turn.rs:326-327`,
   `web/api.rs:681-687`). The same presses sit under the box
   (`obeya-chat.render.js:107-118`). The prompt never mentions the row.
3. **"Not now" costs a turn.** It posts "Not now" as the person's line and
   the helper answers it (`turn.rs:548-549`, `web/chat.rs:1184-1199`).
4. **A press that acts and a press that only talks look alike** when
   choices and proposals come in one turn (1.6), and differ only by class
   otherwise (`obeya-chat.render.js:147-148`).
5. **Long labels.** "Hold, saying: …" up to 300 characters, "Reply to the
   planner: …" up to 4000, and an answer's choice at the planner's length
   (`decide.rs:1044-1046`).
6. **No "something else" escape** on question choices. Industry's wizard
   adds "No, something new" itself (tehas-industry
   `crates/wizard/src/tools.rs:70-72, 212-214`). Obeya's wizard prompt
   leaves it to the model (`system-wizard.md:9`).
7. **`offer_choices` is unguided in a ticket chat.** The tool is given
   there (`tools.rs:199-208`), but `system-ticket.md` never mentions it.
   `point_to_chat` is mentioned in neither prompt.
8. **Buttons frozen at proposal time.** `enabled` and `why` are not read
   again, and earlier lines' buttons stay pressable (1.4).
9. **"Refine" is always enabled** as a proposal, and is not in the actions
   row at all, since industry does not list it (1.4). `FIRST` names it
   (`obeya-fit.js:6`) but it never arrives.
10. **One press kills its siblings.** After one of up to three proposals
    is pressed, the others go off (`obeya-chat.model.js:168`).
11. **The phantom check is narrow** (1.5). A turn that offers one button
    and speaks of another passes. A turn told to send the person to "the
    actions under the box" (`decide.rs:2069`) and offering nothing would
    trip it, since it says "Hold" after "press" or the word "button".
12. **The start cards go to the wizard's model.** In the prototype "What
    needs me?" and "How is 0.9 going?" run fixed answers
    (`prototype/index.html:2773-2774`). Built, the card only sends its
    text (`assets/obeya-page.js:343`), and only "Start a new ticket" and
    `/commands` are caught before the model (`web/chat.rs:137-142`). I
    found no other interception. The wizard prompt is about filing a
    ticket and has no tool for "what needs me".

### 1.8 States, stages and presses

Obeya's stages (`decide.rs:20-67`): queue = `queued`, `waits`, `blocked`,
`held`; review = `not_ready`, `in_review`; plan = `planning`; build =
`running`, `refreshing`; stop = `needs_person`, `question`; ship = `done`.
Anything else is unreadable. Names shown: "In line", "Blueprint",
"Production", "Review", "Paused", "Shipped", and "Waits on you" for
`question` and `not_ready` (`decide.rs:84-97`). Frozen = planning, running,
refreshing, or a part of an epic that is (`decide.rs:71-81`). Industry's
kinds: tehas-industry `crates/workshop/src/obeya.rs:28-43`.

Presses by state, from industry's rule (tehas-industry
`crates/queue/src/ticket.rs:351-488`, `locked` in the same file) and the
list it sends (`ticket_chat.rs:355-386`):

| State | Allowed | Refused, with industry's words |
|-------|---------|-------------------------------|
| not_ready | start, plan, refine, hold, top | retry "Only a stopped ticket can be tried again." |
| queued | plan, refine, hold, top | start "It is assigned already." |
| waits | hold, top | start, retry, plan, refine "It waits on … once they close." |
| blocked | hold, top | start, retry, plan, refine (blocked) |
| held | release, top | hold "It is held already."; others "It is held. Release it first." |
| question | answer, reply, hold, top | start, plan, refine "A question waits for an answer first." |
| needs_person | retry, hold, top | start, plan, refine "It stopped. Try it again first." |
| in_review | top | hold "Its pull request waits for a merge; it cannot be held."; others "Its pull request waits for a merge." |
| planning, running, refreshing | none (locked) | every press; close by its own rule |
| done | none | "This ticket is done." |

Start, retry, plan, refine, release, answer and reply also need the person
to be allowed (`ticket_chat.rs:254-264`). Close is listed only for a
managed factory, with reasons completed, not_planned, duplicate; the helper
never offers it (`decide.rs:1065-1068`). A factory kept by labels has no
actions (`ticket_chat.rs:356-358`). Obeya adds: no hold or release while
frozen, no top from the helper while frozen (`tools.rs:495-505`).

---

## 2. The empty state, and the decisions on tone and buttons

### 2.1 What shows before the person types

- No chat picked (mode "hello", `obeya-chat.model.js:108-118`): "Good
  morning|afternoon|evening, @login." then "N things need you, and M
  tickets are being worked on." then three cards: "Start a new ticket"
  ("Describe an idea or a problem; it is written up with you."), "What
  needs me?" ("Decisions and approvals waiting for you."), "How is 0.x
  going?" ("How far the next release has come.")
  (`obeya-chat.render.js:20-22, 38-39`). Box placeholder: "Tell me what
  you need, in your own words" (`obeya-composer.model.js:10`).
- "Start a new ticket" gets the fixed question "Is this an idea for
  something new or better, or is something not working?" with two buttons
  (`web/chat.rs:22-26, 84-96`).
- A new ticket or epic chat: no openers. Obeya runs an intro turn with the
  note "the person just opened this chat. Say in one to three sentences
  where it stands and what can be done next, and offer what fits."
  (`turn.rs:326-327`, `web/api.rs:654-689`). Placeholder "Ask anything
  about #N", or "Ask how the work on #N is going" when frozen. The actions
  row is under the box, the progress line above the stream.
- Hint under everything: "Only you see this chat. Nothing is filed or
  changed until you press for it. Type / for commands, # for tickets and
  chats." (`obeya-chat.render.js:288`).
- Built-in commands: /new, /needs, /status, /find, /define, /commands
  (`decide.rs:1574-1581`).
- The tour opens once on first sign-in (D4); its Chats part has three
  steps, one on the actions row (`assets/obeya-tour.js:25-29`).

### 2.2 Decisions that constrain tone and buttons (`docs/decisions.md`, origin/main)

- "What it is", no id, lines 27-29: "Tone: polite and professional, short
  and plain. No exclamation marks, no "glad to help", no apologies or
  praise. No code names, routes or timings in what it says." Also
  AGENTS.md "Style".
- Spec section 8, "The persona" (`docs/specs/2026-11-18-obeya.md:1078-1090`):
  "the name is all the persona it has: no character, no small talk, no
  moods." Carried into `system-voice.md:4-6`.
- `docs/handover.md:438`, the owner's preferences: "Professional, plain
  words; no friendliness for its own sake."
- "The assistant", lines 130-133: "Reads and explains; offers presses as
  buttons the person makes. Writes nothing on its own."
- "The wizard", lines 114-128: asks idea or problem first; nothing filed
  until "File N tickets".
- D2 (596-607): "A chat's actions sit under its message box. The presses
  of what the chat is about are one quiet row of small buttons right under
  the box". D3 (608-633): the row is named "Actions"; "absent when there
  is nothing to press".
- D4 (635-672): the tour, "skippable at once ("Not now", "Leave the
  tour", Escape), and never comes back unasked"; a change to a part of the
  page changes the tour in the same pull request.
- D5 (675): frozen work is the person's to move; the helper does not offer.
- D6 (705-757): the chat talks about the ticket as it stands; the
  estimate; "Change the ticket" with presses "Change the ticket" and "Not
  now".
- D11 (845): the helper sizes a request itself and drafts in one go.
- D12 (881): "Blueprint" names the planning step; never "Ask for a plan".
- D14 (934-975): plugin skills.
- D15 (977-1000): Close is the page's own dialog, never the helper's.
- D16 (1046): a blueprint's question is answered by a tick; reply to the
  planner; pending presses.
- B12 (476): "A hold the helper proposes shows its reason on the button."
- B20 (495): a press on a choice is taken while the choice is open.
- AGENTS.md rule 1: a behaviour change goes into the prototype, its oracle
  scenario and `docs/decisions.md` in the same pull request.

"Friendly" is not in any decision. The tone line, the persona paragraph
and the handover's preference line all read against it, so a change of
tone needs the tone decision (lines 27-29), spec section 8,
`system-voice.md` and AGENTS.md "Style" changed together (inference).

---

## 3. Skills and tools for chats

### 3.1 The spec (tehas `docs/specs/2026-11-21-plugins-v2-chats.md`)

- Capabilities `skill:<id>` and `tool:<id>` (lines 45-50).
- Manifest (56-65): `{"id", "about", "path", "chats"}`. `id` a-z and `-`,
  1 to 16. `about` one line, 1 to 120 characters. `path` a Markdown file
  at the pinned commit, at most 2 KiB. `chats` one or more of `obeya`,
  `wizard`, `assistant`. At most 8 skills and 8 tools a plugin (tehas
  `console/core/src/plugin/manifest.rs:20-21`; file cap
  `console/core/src/plugin/skill.rs:8`).
- File rules (79-83): UTF-8, no control character but newline, no line
  starting `<!--`, no `#` or `##` heading outside a fence, so headings
  start at `###`.
- Grant: `TEHAS_PLUGINS="name=<repo>@<commit>"` and
  `TEHAS_PLUGIN_GRANTS_<NAME>="<commit> skill:a skill:b"` in the factory's
  settings; `tehas plugin review <name>` prints each skill's text and
  sha256 (84-85; the plugin's README shows the two lines).
- Cap (86-88): 8192 bytes of granted text over all plugins; tehas
  `console/ops/src/plugin/skills.rs:17`.
- In the chat (92-122): the host asks `tehas plugin skills --chat <host>
  --json` through industry and appends one section per plugin after its
  own rules. "The host's rules stay first and win. A skill can make the
  chat better at a step; it cannot give the chat a tool, a write or a step
  the host lacks." Selection (120-122): "Picking a skill by name, or the
  model choosing from the `about` lines, is the host's choice."
- Shaped turns (124-155): "Shaped with <label>", whole text shown, links
  not live, a one-press hold refused, nothing shaped in the logbook.
- Tools (157-232): `{"id", "about", "params", "timeout", "chats"}`;
  function name `plugin_<name>_<id>`; `tehas plugin call <name> <tool>
  --args <json> --json` runs a container with no network, 1 to 10 seconds,
  answer one JSON object of at most 16 KiB, given to the model as
  untrusted.

### 3.2 What is built

- tehas: `plugin skills` (`console/ops/src/plugin/skills.rs`) and `plugin
  call` (`console/ops/src/plugin/call.rs:115`) exist. tehas#2760 (open)
  adds `tools[]` to `plugin skills --json`, each with `plugin, label,
  commit, id, about, chats, params, timeout`, outside the 8192-byte cap,
  listed only when `tool:<id>` is granted at the pin.
- industry: `GET /obeya/f/<f>/skills` (`crates/workshop/src/web/obeya.rs:167`,
  `web.rs:1091-1103`), types in `crates/factory-api/src/lib.rs:928-985`
  (`Skill { plugin, label, commit, id, about, chats, text, sha256 }`). No
  route for a tool call yet (the obeya#48 text says industry is to add it).
- Obeya: `turn.rs:428-445` fetches; `decide::skills_hold`
  (`decide.rs:2008-2020`) checks api 1, chat "obeya", sha256, control
  characters; `decide::shaping` (`decide.rs:2025-2060`) takes skills in
  order while they fit 8192 bytes and writes "## From the plugin <label>
  (<name> at <pin>)" with `FROM_A_PLUGIN`. Appended after the voice,
  before "## This chat" (`turn.rs:88-91`).
- Selection today: none. Every granted skill for `obeya` is in every turn
  of every chat, wizard, ticket and epic alike. `about` is not shown to
  the model. No trigger by state or by chat kind (code: `turn.rs:290-291`
  passes the same `shaping` whatever `chat.kind`).
- tehas-obeya#48 (open): offer the tools granted for `obeya`, run a call
  through industry, answer untrusted within `RESULT_BYTES`, a turn holding
  an answer is shaped, an oracle scenario and a sample tool.

### 3.3 Could Obeya ship skills of its own?

Code: there is no built-in skill mechanism. Obeya's own instructions are
three files compiled in (`turn.rs:18-22`). A plugin skill makes the turn
"shaped": labels on drafts and proposals, links not live, hold refused,
left out of the logbook (D14; `tools.rs:506-510, 688-690, 762-764`,
`turn.rs:566-570`). It also needs a grant per factory and is capped.

Inference: text Obeya ships itself is Obeya's own rules, so it could sit
in `crates/obeya/src/` as more included text, picked by chat kind and
ticket state, with none of the shaping. Nothing in D14 or the spec forbids
that; they speak only of plugin text. A plugin ("tehas-plugin-obeya-skills")
would carry the shaping costs and the 2 KiB per file and 8192 total caps,
and "cannot give the chat a tool, a write or a step the host lacks" (spec
114-115), so it cannot add buttons or answer choices beyond what
`offer_choices` and the proposals already allow.

### 3.4 tehas-plugin-mattpocock-skills (`origin/main`)

Manifest `tehas-plugin.json`: `name: "specs"`, `label: "Spec interview"`,
asks `skill:grill skill:spec skill:slice skill:brief`, no tools, no image.
Files `skills/grill.md` (1539 bytes), `spec.md` (1498), `slice.md` (1501),
`brief.md` (1171), 5.7 KiB of the 8192. `grill`, `spec`, `slice` are for
obeya and wizard; `brief` also for assistant. `upstream/` holds the source
skills and `upstream/COMMIT`.

How they are written: one `###` heading, "Use this when …" as the first
line (a trigger the model applies itself), then a short list of bold-led
rules, in the host's plain style. `grill.md` already steers buttons:
"Recommend an answer. One question, your recommendation and why in one
sentence, worded so "yes" takes it. Call `offer_choices` with it first,
then one or two answers that differ in a way that matters." `brief.md` is
a ready-to-build checklist and ends "offer to add it in the way your rules
allow". All four are about shaping a ticket; none is about a ticket's
state.

Other plugins: floorplan (view, product, model, action, hook) and
pageticket (serve, view, chat, …, `needs:specs`) have no skills or tools.
tehas-plugin-console has only docs. The tehas-om-plugin-* repositories use
another manifest (`tehas-om-plugin.json`) and are not chat plugins.

---

## 4. Industry's assistant and wizard beside Obeya's helper

### 4.1 Assistant (tehas-industry `crates/workshop/src/assistant.md`, `assistant.rs`)

Tools: `read_ticket`, `read_entry`, `run_progress`, `propose`,
`propose_change` (`assistant.rs:32-36`). 4 rounds, 3 calls a round, 3
proposals (`:44-48`).

Has, and Obeya lacks:

- `read_entry`: a clipped logbook entry read whole (`assistant.md:18-20`).
  Obeya's helper gets the last 5 comments, cut to fit (`tools.rs:360-370`).
  Industry has the route for Obeya, `GET .../ticket/<n>/entry/<id>`
  (`web/obeya.rs:174, 1175`); Obeya's helper has no tool on it.
- `run_progress` (`assistant.rs:434-498`): `running`, `status`, `step`,
  `minutes_running`, `minutes_since_last_report`, `looks_stuck` ("it may
  be: the cycle has not reported for N minutes", quiet after 20 minutes,
  `:74`), and tokens used. Obeya's `read_progress` gives what it is doing,
  the step, turn, round and an estimate (`decide.rs:1829-1900`), and no
  stuck signal or cost.
- Context (`assistant.rs:620-650`): `lock`, `waits`, `decisions` (the
  presses anyone made), 16 logbook entries, and the presses as `{press,
  can, why_not}`.

Duplicates: `propose` (same kinds less reply) and `propose_change`.
Industry's proposal labels differ: "Start", "Hold: …", "Release the
hold", "To the top", "Retry", "Answer: …" (`ticket_chat.rs:303-317`).

Obeya has, and the assistant lacks: `list_tickets`, memory and other
chats, moves and the release plan, `propose_text`, reply to the planner,
`keep_for_later`, `offer_choices`, `point_to_chat`.

Canned answers for common situations: none in either. The assistant's
prompt has no section per situation (stuck, failed, review findings,
duplicate, approval). Obeya's has sections for an open blueprint session
and for frozen work only (`system-ticket.md:21-34`).

### 4.2 Wizard (tehas-industry `crates/wizard/src/system.md`, `tools.rs`)

Tools: `search_memory` (the team's), `search_code`, `search_docs`,
`read_file`, `search_issues`, `issue`, `propose_ticket`, `offer_choices`
(`tools.rs:27-38`). Obeya's wizard has none of the code and docs reads; it
matches against ticket titles and the person's chats only
(`system-wizard.md:9`, `tools.rs:384-399`).

Steps 3 and 4 of industry's wizard: say what was found in the product
("the part of the project it touches, what that part does today, and any
decision the team made about it"), then shape one question at a time, with
a checklist for a bug (what happened, what was expected, where, since
when) and for a feature (who, what, what not) (`system.md:9-10`). Obeya's
D11 replaced this with "at most one question before the draft"
(`system-wizard.md:19`). `offer_choices` there gets "No, something new"
added by code.

---

## 5. What the factory exposes that the helper has no tool for

Industry's `/obeya/f/<f>/` routes (`crates/workshop/src/web/obeya.rs:160-195`):
tickets, queue (GET, POST), releases, skills, releases/prepare, release,
plan, apply, move, ticket/<n>, ticket/<n>/entry/<id>, ticket/<n>/debug,
report (GET, POST), ticket/<n>/session, ticket/<n>/act, comment, withdraw,
change, text, activity, file, events.

Arrives in Obeya already, not given to the helper:

| Data | Where it arrives | Helper today |
|------|------------------|--------------|
| Hold reason, as a field | `Row.hold` (`answers.rs:104, 143`), `Ticket.hold` | Only inside `says` ("Held: …"); `ticket_json` leaves it out (`tools.rs:234-237`) |
| What it waits on | view `waits {on, epic, text}` | In `read_ticket` only (`tools.rs:375`), not in the turn's brief (`turn.rs:126-127`) |
| `lock` sentence | view `lock` | Not given |
| Pull request link | view `progress.detail.rows` part `kind: "link"` (`obeya-chat.model.js:61, 66`); `Row.pulls` | Not given; the page shows "Open the pull request" |
| Preview | `Row.preview`, view `preview` / `tryIt` (`answers.rs:124-134`, `decide.rs:347-376`) | Not given; the page shows "Open preview" and a status line |
| Stages with a fact each (who, when, ago), the detail rows, tokens | view `progress` (tehas-industry `progress.rs:119-143, 168-189, 274-282`) | Only `doing`, step, turn, round while frozen (`decide.rs:1855-1894`) |
| Place in line and what is ahead | `progress::Place` (`progress.rs:100-105`), the queue route, releases | Not given; `list_tickets` has the release slot only |
| The logbook whole, with entry kinds | view `logbook` | Last 5, who and text (`tools.rs:360-370`) |
| The millwright's acts with times | view `millwright.acts` | `acts` are in the brief; shown in the ticket view too |
| Labels, author, urgent reason, pinned | `Row` (`answers.rs:95-125`) | `ticket_json` gives urgent and frozen only |
| Whether the person may change or withdraw | view `walk` | Used as a check (`tools.rs:740`), not told |
| Release offers: prepare and release presses, changelog, notes, UAT preview, roll state and why it waits | `releases` (`answers.rs:278-320`) | No tool; `/status` gives a fixed sentence (`web/chat.rs:386`) |
| Activity | `GET activity` | No tool |

Industry has it, Obeya's page reads it, the helper cannot:

- The session console of the running or last run:
  `GET ticket/<n>/session?offset=` (`web/obeya.rs:1196-1260`); D7 "View
  session".
- The debug flow of a ticket: `GET ticket/<n>/debug`
  (`crates/workshop/src/flow.rs:7`); D17, behind the experimental setting.
- One logbook entry whole: `GET ticket/<n>/entry/<id>`.
- Withdraw and comment: `POST ticket/<n>/withdraw`, `comment`. B5 says
  Obeya does not call withdraw.
- Close, with reasons: the page's dialog only (D15).

Not on any `/obeya` route that I found: why a run stopped (`needs_person`
says only "Stopped, needs a person"; Obeya's status line says "Nothing is
broken; ask for details." `decide.rs:125`, yet the helper has only the
last comments to answer from), failed checks, review findings as data,
cost per ticket (the assistant has tokens through its own gateway count,
`assistant.rs:196`), and industry's `looks_stuck`.

---

## 6. Gaps, in short

1. No guidance per situation. The ticket prompt covers a blueprint session
   and frozen work; nothing for stopped, held, waits on another ticket,
   blocked, ready for a go-ahead, in review, or done.
2. The helper cannot say why a ticket stopped beyond the last five
   comments, and has no stuck signal, session log, review findings, pull
   request, preview, place in line or cost.
3. Two vocabularies in the model's data (industry's press and state names
   beside Obeya's).
4. `offer_choices` has no rules in a ticket chat, no escape choice, and
   mixes badly with proposals.
5. Proposals duplicate the actions row, are frozen at proposal time, stay
   live in the scrollback, and "Not now" costs a turn.
6. "Refine" is offered always enabled and is missing from the row.
7. Free text on labels (hold reason, reply, the planner's choices).
8. Skills are plugin-only, all loaded always, about shaping tickets only;
   no selection by chat kind or ticket state; no built-in skill mechanism.
9. Plugin tools are specified and half built (tehas call exists; listing
   tehas#2760, industry's route and obeya#48 are open).
10. The start cards "What needs me?" and "How is 0.x going?" go to the
    wizard's model, unlike the prototype.
11. "Friendly" contradicts the tone decision, the persona and the
    handover's preference line as written.
