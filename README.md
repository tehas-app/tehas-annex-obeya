# Tehas obeya

A factory's big room. A person sits in, asks how the work stands, talks it
through, and decides where it goes next: new tickets, the order of the work,
the releases. The chat is the ticket wizard and the ticket assistant in one
place.

Obeya is a pluggable piece of tehas and tehas-industry. Industry runs it and
turns it on per factory; it reaches factories only through industry. See
`docs/architecture.md`.

## Status

A clickable prototype, the decisions behind it, its behaviour as an
oracle, and the program that builds it: `tehas-obeya`, a Rust server with
its pages, which replays the oracle in fixture mode. Start with
`docs/handover.md`.

- `prototype/index.html`: the prototype, one file with sample data. It is
  the oracle: the reference for how Obeya behaves and looks.
- `prototype/oracle/`: the prototype's behaviour as named scenarios with
  checks, run headless. The built Obeya replays them.
- `docs/decisions.md`: what was decided with the owner, and what is open.
- `docs/architecture.md`: how it plugs into tehas and industry.
- `docs/handover.md`: where things stand and how to plan and build next.
- `AGENTS.md`: the rules for working here.

## Viewing the prototype

Open `prototype/index.html` in a browser, or serve the folder:

```sh
python3 -m http.server 8765 --bind 0.0.0.0 --directory prototype
```

Run the oracle:

```sh
cd prototype/oracle && npm install && npm test
```

The name: Obeya is the Toyota "big room", where people see the state of
the work, talk it through and decide its direction. It sits beside
yokoten, from the same vocabulary.

## The pages

`crates/obeya/assets/` holds the page the program serves: native ES
modules with JSDoc types, served as they are, with no build step. The
islands are drawn in Solid 2 on the tehas kit (`assets/kit`, a link to
`vendor/tehas/host/fun/kit`). Check the types and run the tests of the pure
parts:

```sh
cd crates/obeya/assets
node test/tsc.mjs
node --test test/*.test.mjs
```

`test/tsc.mjs` runs `typescript@7.0.2` strict over every module, with the
kit read as it is vendored: its modules carry JSDoc types, and its Solid
bundle has a `.d.ts` beside it. The pages are served as written, so a type
with a body is declared in `obeya-types.d.ts`, which tsc reads and nothing
serves; a module names it with `@import`, and tsc infers what it can.

Replay the oracle against the built Obeya. This builds `tehas-obeya`,
starts it in fixture mode on a free port with a state folder of its own,
and runs the prototype's scenarios against the served pages. Then it
starts the program for real, with a config, secrets and key, against a
stand-in for industry, and checks signing in end to end:

```sh
cd prototype/oracle && npm install && npm run test:built
```

The same fixture in a real browser, every view at 390 px and 1280 px
(skipped when no Chromium is installed; `OBEYA_SHOTS=<dir>` keeps a
screenshot of each view):

```sh
npx playwright@1.49.1 install chromium
cd prototype/oracle && npm run test:browser
```

To click through the sample world, or to replay against a fixture that is
already serving:

```sh
cargo run -- serve --fixture --state /tmp/obeya-fixture --listen 0.0.0.0:8766
cd prototype/oracle && OBEYA_BASE_URL=http://127.0.0.1:8766 npm test
```

The program's own checks:

```sh
cargo fmt --all --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
```

The tehas files the page wears (the beesknees26 theme, the business rules,
the logo, the logotype and the fonts) are in `vendor/tehas/`, written only
by `scripts/tehas.py pull <tag>` and checked against their `MANIFEST` by
`scripts/tehas.py check`.
