#!/usr/bin/env node
// A stand-in program that refuses every reset (422) and otherwise answers
// as tests/fixtures/sample-program.mjs does: /api/* with the address it was
// called on, and an address ending in /live with an event stream that says
// hello and stays open. tests/serve-live.test.mjs reads through it that the
// serving side takes a reset's annex time only once the program took the
// reset.

import http from "node:http";

const server = http.createServer((req, res) => {
  req.resume();
  req.on("end", () => {
    if (req.url === "/fixture/reset") {
      res.writeHead(422, { "content-type": "application/json" });
      res.end('{"error":"no reset here"}');
      return;
    }
    if (/\/live$/.test(req.url)) {
      res.writeHead(200, { "content-type": "text/event-stream" });
      res.write('event: hello\ndata: {"kind":"hello","at":1}\n\n');
      return;
    }
    res.writeHead(200, { "content-type": "application/json" });
    res.end(JSON.stringify({ url: req.url, method: req.method }));
  });
});
server.listen(0, "127.0.0.1", () => {
  console.error(`the fixture serves http://127.0.0.1:${server.address().port}`);
});
