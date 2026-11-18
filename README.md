# Tehas obeya

A factory's big room. A person sits in, asks how the work stands, talks it
through, and decides where it goes next: new tickets, the order of the work,
the releases. The chat is the ticket wizard and the ticket assistant in one
place.

Obeya is a pluggable piece of tehas and tehas-industry. Industry runs it and
turns it on per factory; it reaches factories only through industry. See
`docs/architecture.md`.

## Status

A clickable prototype, the decisions behind it, and its behaviour as an
oracle. Nothing is built yet. Start with `docs/handover.md`.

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
