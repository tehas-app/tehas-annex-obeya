# Tehas obeya

A factory's big room. A person sits in, asks how the work stands, talks it
through, and decides where it goes next: new tickets, the order of the work,
the releases. The chat is the ticket wizard and the ticket assistant in one
place.

Obeya is a pluggable piece of tehas and tehas-industry. Industry runs it and
turns it on per factory; it reaches factories only through industry. See
`docs/architecture.md`.

## Status

A clickable prototype and the decisions behind it. Nothing is built yet.

- `prototype/index.html`: the prototype, one file with sample data.
- `docs/decisions.md`: what was decided with the owner, and what is open.
- `docs/architecture.md`: how it plugs into tehas and industry.

## Viewing the prototype

Open `prototype/index.html` in a browser, or serve the folder:

```sh
python3 -m http.server 8765 --bind 0.0.0.0 --directory prototype
```

The name: Obeya is the Toyota "big room", where people see the state of
the work, talk it through and decide its direction. It sits beside
yokoten, from the same vocabulary.
