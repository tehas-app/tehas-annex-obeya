//! One talk with `vipune mcp` over standard input and output: the
//! program's MCP server, which takes a line's words inside a JSON message
//! and never on its command line, where other local users could read them.
//! A talk is one child: it starts, says hello, makes its calls in turn and
//! ends, each answer awaited for at most a bounded time and read up to a
//! bounded size, and the child is killed if it is still there when the
//! talk is dropped.

use std::io::{BufRead as _, BufReader, Read as _, Write as _};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError};
use std::time::{Duration, Instant};

use serde::de::{DeserializeOwned, IgnoredAny};
use serde::{Deserialize, Serialize};

use obeya_port::memory::Fail;

/// How long `vipune` gets for each answer: its hello, which waits while it
/// loads its model, and each call.
const ANSWER_TIME: Duration = Duration::from_secs(15);
/// How long it gets to end once its input is closed.
const END_TIME: Duration = Duration::from_secs(5);
/// The most one line the child prints may hold, its newline counted: each
/// answer is bounded by itself, so a talk that refills a whole store may
/// print any number of them.
const OUT_MAX: usize = 1 << 20;
/// How many lines read ahead wait for a call to take them: a child that
/// prints what nobody asked for is held by its full pipe, not kept in
/// memory.
const OUT_AHEAD: usize = 2;
/// The MCP version Obeya speaks, one `vipune` 0.20.3 answers with.
const PROTOCOL: &str = "2025-06-18";

/// A request, its fields in the order the recorded samples show.
#[derive(Serialize)]
struct Request<'a, P> {
    jsonrpc: &'static str,
    id: u64,
    method: &'a str,
    params: &'a P,
}

/// The one note Obeya sends: its hello was heard.
#[derive(Serialize)]
struct Note {
    jsonrpc: &'static str,
    method: &'static str,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Hello {
    protocol_version: &'static str,
    capabilities: Nothing,
    client_info: Client,
}

#[derive(Serialize)]
struct Nothing {}

#[derive(Serialize)]
struct Client {
    name: &'static str,
    version: &'static str,
}

/// The server's hello: read so an answer without its version is not
/// taken for MCP's.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Greeted {
    #[serde(rename = "protocolVersion")]
    _version: String,
}

#[derive(Serialize)]
struct Call<'a, A> {
    name: &'a str,
    arguments: &'a A,
}

/// A tool's answer: its text, and whether the tool failed.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Called {
    content: Vec<Content>,
    #[serde(default)]
    is_error: bool,
}

#[derive(Deserialize)]
struct Content {
    text: Option<String>,
}

/// A message from the child: an answer to a request (`id`, and `result`
/// or `error`), or a note of its own (`method`, no `id`).
#[derive(Deserialize)]
struct Message<R> {
    id: Option<u64>,
    method: Option<IgnoredAny>,
    error: Option<IgnoredAny>,
    result: Option<R>,
}

/// What the child printed: a line, or a line longer than one may be.
enum Out {
    Line(Vec<u8>),
    TooMuch,
}

/// One child of `vipune mcp`, started with `cmd` (its program, its home and
/// its arguments set by the caller), greeted and ready for calls.
pub(super) struct Talk {
    child: Child,
    input: Option<ChildStdin>,
    out: Receiver<Out>,
    next: u64,
    /// Set once a call failed in a way that leaves the talk unusable: a
    /// later call answers the same, and starts nothing.
    broken: Option<Fail>,
}

impl Talk {
    /// The child started and greeted: `Down` when it did not start or
    /// answer in time, `Refused` when it ended without success before its
    /// hello, `Unreadable` when its hello is not MCP's.
    pub(super) fn open(mut cmd: Command) -> Result<Talk, Fail> {
        cmd.stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null());
        let mut child = cmd.spawn().map_err(|_| Fail::Down)?;
        let input = child.stdin.take();
        let pipe = child.stdout.take();
        let (Some(input), Some(pipe)) = (input, pipe) else {
            let _ = child.kill();
            let _ = child.wait();
            return Err(Fail::Down);
        };
        let (tx, out) = mpsc::sync_channel(OUT_AHEAD);
        // Read beside the calls, so an answer is awaited in time, and
        // bounded: each line by itself, so a line without end is cut off,
        // and the lines read ahead, so a child that prints without end
        // waits on its pipe.
        std::thread::spawn(move || {
            let limit = u64::try_from(OUT_MAX).unwrap_or(u64::MAX);
            let mut lines = BufReader::new(pipe);
            loop {
                let mut line = Vec::new();
                match (&mut lines).take(limit + 1).read_until(b'\n', &mut line) {
                    Ok(0) | Err(_) => return,
                    Ok(_) if line.len() > OUT_MAX => {
                        let _ = tx.send(Out::TooMuch);
                        return;
                    }
                    Ok(_) => {
                        if tx.send(Out::Line(line)).is_err() {
                            return;
                        }
                    }
                }
            }
        });
        let mut talk = Talk {
            child,
            input: Some(input),
            out,
            next: 0,
            broken: None,
        };
        let _: Greeted = talk.ask(
            "initialize",
            &Hello {
                protocol_version: PROTOCOL,
                capabilities: Nothing {},
                client_info: Client {
                    name: "tehas-obeya",
                    version: "1",
                },
            },
        )?;
        talk.send(&Note {
            jsonrpc: "2.0",
            method: "notifications/initialized",
        })?;
        Ok(talk)
    }

    /// The text a tool answered with, `arguments` given as they are. An
    /// answer of an error, or a tool's own failure, is `Refused`; one with
    /// no text `Unreadable`.
    pub(super) fn call<A: Serialize>(&mut self, tool: &str, arguments: &A) -> Result<String, Fail> {
        let called: Called = self.ask(
            "tools/call",
            &Call {
                name: tool,
                arguments,
            },
        )?;
        if called.is_error {
            return Err(Fail::Refused);
        }
        called
            .content
            .into_iter()
            .next()
            .and_then(|c| c.text)
            .ok_or(Fail::Unreadable)
    }

    /// The talk ended: input closed, and the child given a moment to end
    /// before it is killed. What it answered stands either way.
    pub(super) fn end(mut self) {
        self.input = None;
        let started = Instant::now();
        while started.elapsed() < END_TIME {
            if let Ok(Some(_)) | Err(_) = self.child.try_wait() {
                return;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
    }

    fn send<M: Serialize>(&mut self, message: &M) -> Result<(), Fail> {
        if let Some(fail) = self.broken {
            return Err(fail);
        }
        let mut line = serde_json::to_vec(message).map_err(|_| Fail::Down)?;
        line.push(b'\n');
        let wrote = match self.input.as_mut() {
            Some(input) => input.write_all(&line).and_then(|()| input.flush()),
            None => Err(std::io::ErrorKind::BrokenPipe.into()),
        };
        if wrote.is_err() {
            // The child is gone or not reading: what it says of it, if
            // anything, is the outcome.
            let fail = self.ended();
            return Err(self.broken(fail));
        }
        Ok(())
    }

    /// The result of one request, awaited in time. A message that is not
    /// an answer (a note of the server's) is passed over; an answer with
    /// another id, or one that is not JSON, is `Unreadable`.
    fn ask<P: Serialize, R: DeserializeOwned>(
        &mut self,
        method: &str,
        params: &P,
    ) -> Result<R, Fail> {
        let id = self.next;
        self.next += 1;
        self.send(&Request {
            jsonrpc: "2.0",
            id,
            method,
            params,
        })?;
        let deadline = Instant::now() + ANSWER_TIME;
        loop {
            let left = deadline.saturating_duration_since(Instant::now());
            let line = match self.out.recv_timeout(left) {
                Ok(Out::Line(line)) => line,
                Ok(Out::TooMuch) => return Err(self.broken(Fail::Unreadable)),
                Err(RecvTimeoutError::Timeout) => return Err(self.broken(Fail::Down)),
                Err(RecvTimeoutError::Disconnected) => {
                    let fail = self.ended();
                    return Err(self.broken(fail));
                }
            };
            let Ok(message) = serde_json::from_slice::<Message<R>>(&line) else {
                return Err(self.broken(Fail::Unreadable));
            };
            if message.id.is_none() && message.method.is_some() {
                continue;
            }
            if message.id != Some(id) {
                return Err(self.broken(Fail::Unreadable));
            }
            if message.error.is_some() {
                // `vipune` said no (a conflict, a line too long): the talk
                // goes on, and this call's outcome is the refusal.
                return Err(Fail::Refused);
            }
            return match message.result {
                Some(result) => Ok(result),
                None => Err(self.broken(Fail::Unreadable)),
            };
        }
    }

    fn broken(&mut self, fail: Fail) -> Fail {
        self.broken = Some(fail);
        fail
    }

    /// Why a child whose output ended said nothing more: `Refused` when it
    /// ended without success, `Unreadable` when it ended well with no
    /// answer, `Down` when it is still there after a moment.
    fn ended(&mut self) -> Fail {
        let started = Instant::now();
        loop {
            match self.child.try_wait() {
                Ok(Some(status)) if status.success() => return Fail::Unreadable,
                Ok(Some(_)) => return Fail::Refused,
                Ok(None) if started.elapsed() < END_TIME => {
                    std::thread::sleep(Duration::from_millis(10));
                }
                _ => return Fail::Down,
            }
        }
    }
}

impl Drop for Talk {
    fn drop(&mut self) {
        self.input = None;
        if let Ok(None) = self.child.try_wait() {
            let _ = self.child.kill();
        }
        let _ = self.child.wait();
    }
}
