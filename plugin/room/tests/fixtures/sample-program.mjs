#!/usr/bin/env node
// The stand-in sample program of tests/serve.test.mjs: it answers like
// `tehas-obeya serve --fixture` enough for the relay's serving tests. It
// says where it serves on stderr, as the program does, answers /api/* and
// /fixture/reset with the address it was called on, so a test can see what
// the proxy forwarded, and an address ending in /live with an event stream
// that says hello and stays open. OBEYA_STUB_RECORD names a file it writes
// its pid, its parent's pid (the serve.mjs that started it) and arguments
// to; OBEYA_STUB_DOWN=1 makes it name a port on its stderr and then never
// listen, as a program that would not answer.

import http from "node:http";
import fs from "node:fs";

const argv = process.argv.slice(2);
const stateAt = argv.indexOf("--state");
const state = stateAt >= 0 ? argv[stateAt + 1] : "";

if (process.env.OBEYA_STUB_RECORD) {
  fs.writeFileSync(process.env.OBEYA_STUB_RECORD, JSON.stringify({ pid: process.pid, ppid: process.ppid, argv, state }));
}

function freePort() {
  return new Promise((done, fail) => {
    const s = http.createServer();
    s.listen(0, "127.0.0.1", () => {
      const { port } = s.address();
      s.close(() => done(port));
    });
    s.on("error", fail);
  });
}

const port = await freePort();

if (process.env.OBEYA_STUB_DOWN === "1") {
  // The ready line named a port it never opens: calls to it fail to connect.
  console.error(`the fixture serves http://127.0.0.1:${port}`);
  await new Promise(() => {});
}

http
  .createServer((req, res) => {
    const body = [];
    req.on("data", (c) => body.push(c));
    req.on("end", () => {
      if (/\/live$/.test(req.url)) {
        // The live stream: one event at once, then open until the caller goes.
        res.writeHead(200, { "content-type": "text/event-stream" });
        res.write('event: hello\ndata: {"kind":"hello","at":1}\n\n');
        return;
      }
      res.writeHead(200, { "content-type": "application/json" });
      res.end(JSON.stringify({ url: req.url, method: req.method, body: Buffer.concat(body).toString() }));
    });
  })
  // The ready line waits for the listen: the relay takes it as the word
  // that the port is open, and forwards its first call on hearing it.
  .listen(port, "127.0.0.1", () => {
    console.error(`the fixture serves http://127.0.0.1:${port}`);
  });
