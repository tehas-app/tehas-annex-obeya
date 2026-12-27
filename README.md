# Obeya Annex (tehas-annex-obeya)

A factory's big room. A person sits in, asks how the work stands, talks it
through, and decides where it goes next: new tickets, the order of the work,
the releases. The chat is the ticket wizard and the ticket assistant in one
place.

Obeya is a pluggable piece of tehas and tehas-industry. Industry runs it and
turns it on per factory; it reaches factories only through industry. See
`docs/architecture.md`.

The repository is tehas-app/tehas-annex-obeya, the first annex on the factory
and industry core; the program keeps the name `tehas-obeya`.

## Status

A clickable prototype, the decisions behind it, its behaviour as an
oracle, and the program that answers for it: `tehas-obeya`, a Rust server
that keeps the chats, the store, each person's memory and the JSON API. The
pages the built program served were ripped out for the 2.0 alpha line: the
shell that shows the work is industry's. Issue 476 carries the live
stream's retirement, the one thing left of that side. Start with
`docs/handover.md`.

- `plugin/room/prototype/index.html`: the prototype, one file with sample data. It is
  the oracle: the reference for how Obeya behaves and looks.
- `plugin/room/prototype/oracle/`: the prototype's behaviour as named scenarios with
  checks, run headless.
- `docs/decisions.md`: what was decided with the owner, and what is open.
- `docs/architecture.md`: how it plugs into tehas and industry.
- `docs/handover.md`: where things stand and how to plan and build next.
- `AGENTS.md`: the rules for working here.

## Viewing the prototype

Open `plugin/room/prototype/index.html` in a browser, or serve the folder:

```sh
python3 -m http.server 8765 --bind 0.0.0.0 --directory plugin/room/prototype
```

Run the oracle:

```sh
cd plugin/room/prototype/oracle && npm install && npm test
```

`npm run test:both` runs the same scenarios on the prototype and on the
built room view under its fake host; build the plugin first with `npm ci
&& npm run build` in `plugin/room`. A scenario the built view cannot pass
yet is marked designed with its reason, and the run lists each.

The name: Obeya is the Toyota "big room", where people see the state of
the work, talk it through and decide its direction. It sits beside
yokoten, from the same vocabulary.

## What the program answers

The program serves no pages of its own. It answers:

- `/api/...`: the JSON API, the chat and the wizard, the store, each
  person's memory, uploads, and the live stream (issue 476 retires the
  stream);
- `/bridge/<factory>.json`: the fragment industry's host bridge shows;
- `/health`, and, in fixture mode, `POST /fixture/reset`.

The sample world runs the same API for the tests and for looking around:

```sh
cargo run -- serve --fixture --state /tmp/obeya-fixture --listen 0.0.0.0:8766
curl -s http://127.0.0.1:8766/health
```

The pages' own files are gone with the pages; `crates/obeya/assets/` keeps
only commented stubs while the architecture checks of that folder hold at
zero, and issue 476 takes them with the stream.

The program's own checks:

```sh
cargo fmt --all --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
```

The tehas files the repository carries (the kit, the beesknees26 theme, the
business rules, the logo, the logotype and the fonts) are in
`vendor/tehas/`, written only by `scripts/tehas.py pull <tag>` and checked
against their `MANIFEST` by `scripts/tehas.py check`.
