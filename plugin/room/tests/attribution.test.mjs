// Which message a host error answers (src/view/source.ts). The error
// names none; the host refuses each message as it hears it, in the order
// the view sent them, while the replies, events and ends of the messages
// it took come whenever the relay has them: before the errors, between
// them or after. A subscribe a host refused must end, with the why of its
// own error, once the messages show whose each error is, and a stream the
// host took must never be ended by an error. A table of named orders
// first, then every order a few messages can arrive in.
import test from "node:test";
import assert from "node:assert/strict";

const source = await import(new URL("../dist/view/source.js", import.meta.url).href);

/** The view's source on a port the test plays the host of, in step. */
function bench() {
  const sent = [];
  const port = { onmessage: null, postMessage: (m) => sent.push(m) };
  const src = source.createSource(port, "acme");
  const ends = new Map();
  const host = (m) => port.onmessage({ data: { v: 1, ...m } });
  return {
    sent,
    ends,
    src,
    send(kind) {
      if (kind === "get") void src.get("/state");
      else {
        const key = sent.length;
        ends.set(key, []);
        src.subscribe("live", () => {}, (w) => ends.get(key).push(w));
      }
    },
    error: (code) => host({ type: "error", code, text: "no" }),
    took(i) {
      const m = sent[i];
      if (m.type === "request") host({ type: "response", id: m.id, status: 200, body: {} });
      else host({ type: "event", id: m.id, name: "hello", data: "{}" });
    },
    end: (i, why) => host({ type: "end", id: sent[i].id, why }),
  };
}

/** Lets the microtasks of a step run. */
const turn = () => new Promise((r) => setImmediate(r));

const why = (code) => (code === "too-many" || code === "busy" ? "down" : "refused");

// Each row: the messages the view sends ("get", "sub"), then what the host
// says ("E:code" an error, "T:i" message i taken, "X:i:why" its end), and
// the ends each subscribe hears, by the index of its message.
const table = [
  ["errors first, then the earlier ask's reply", "get sub get | E:too-many E:too-many T:0", { 1: ["down"] }],
  ["two asks answered after both errors", "get get sub get | E:unknown E:unknown T:1 T:0", { 2: ["refused"] }],
  ["the reply between the errors", "get sub get | E:unknown T:0 E:unknown", { 1: ["refused"] }],
  ["an error before a later message is sent, the later subscribe its own", "get sub | E:unknown get sub | E:unknown T:0 T:2", { 1: ["refused"], 3: ["refused"] }],
  ["the reply before the errors", "get sub get | T:0 E:unknown E:unknown", { 1: ["refused"] }],
  ["the later ask's reply settles the earlier error", "sub get get | E:unknown E:unknown T:2", { 0: ["refused"] }],
  ["a doubt left open ends nothing", "get sub get | E:unknown", { 1: [] }],
  ["a refused ask beside a stream taken late", "get sub | E:unknown T:1", { 1: [] }],
  ["a stream taken after the error that was the ask's", "sub get | E:unknown T:0 T:1", { 0: [] }],
  ["two subscribes, the codes in turn", "sub get sub | E:unknown E:busy T:1", { 0: ["refused"], 2: ["down"] }],
  ["an end of its own after the errors", "get sub sub | E:unknown E:unknown X:2:closed T:0", { 1: ["refused"], 2: ["closed"] }],
  ["an error before a later message is sent", "get sub | E:unknown get sub | E:unknown T:0 T:3", { 1: ["refused"], 3: [] }],
];

test("an error ends the subscribe it answers in each order of the table, and no other", async () => {
  for (const [name, script, want] of table) {
    const b = bench();
    for (const step of script.split(" ")) {
      if (step === "|") continue;
      const [op, a, c] = step.split(":");
      if (op === "get" || op === "sub") b.send(op);
      else if (op === "E") b.error(a);
      else if (op === "T") b.took(Number(a));
      else if (op === "X") b.end(Number(a), c);
      await turn();
    }
    for (const [i, ends] of Object.entries(want)) assert.deepEqual(b.ends.get(Number(i)), ends, name);
  }
});

/** Every order of `items` that keeps each item after the ones it needs. */
function* orders(items, after, done = new Set(), path = []) {
  if (path.length === items.length) {
    yield path;
    return;
  }
  for (let i = 0; i < items.length; i++) {
    if (done.has(i) || !after[i].every((j) => done.has(j))) continue;
    done.add(i);
    path.push(i);
    yield* orders(items, after, done, path);
    path.pop();
    done.delete(i);
  }
}

test("in every order the relay may answer up to four messages in, each refused subscribe ends with its own why and no taken one is ended", () => {
  // "mixed" gives each message's error a code of its own (by its index), so
  // an error put on the wrong refused subscribe shows as a wrong why.
  const codeOf = (code, i) => (code === "mixed" ? (i % 2 ? "too-many" : "unknown") : code);
  let runs = 0;
  for (let n = 1; n <= 4; n++) {
    for (let kinds = 0; kinds < 1 << n; kinds++) {
      for (let refused = 0; refused < 1 << n; refused++) {
        for (const code of ["unknown", "too-many", "mixed"]) {
          // Items: send i is i; the host's answer to i is n + i.
          const items = [];
          const after = [];
          for (let i = 0; i < n; i++) {
            items.push({ send: i });
            after.push(i > 0 ? [i - 1] : []);
          }
          let lastError = -1;
          for (let i = 0; i < n; i++) {
            const err = (refused >> i) & 1;
            items.push({ answer: i, err });
            after.push(err && lastError >= 0 ? [i, n + lastError] : [i]);
            if (err) lastError = i;
          }
          for (const order of orders(items, after)) {
            runs += 1;
            const b = bench();
            const kindOf = (i) => ((kinds >> i) & 1 ? "sub" : "get");
            const label = () => `${n} ${kinds} ${refused} ${code} ${order.join(",")}`;
            for (const at of order) {
              const it = items[at];
              if (it.send !== undefined) b.send(kindOf(it.send));
              else if (it.err) b.error(codeOf(code, it.answer));
              else b.took(it.answer);
              // A stream the host took is never ended by an error.
              for (let i = 0; i < n; i++) {
                if (kindOf(i) === "sub" && !((refused >> i) & 1) && b.ends.has(i)) {
                  assert.deepEqual(b.ends.get(i), [], label());
                }
              }
            }
            for (let i = 0; i < n; i++) {
              if (kindOf(i) !== "sub") continue;
              assert.deepEqual(b.ends.get(i), (refused >> i) & 1 ? [why(codeOf(code, i))] : [], label());
            }
          }
        }
      }
    }
  }
  assert.ok(runs > 1000, "the orders were walked: " + runs);
});
