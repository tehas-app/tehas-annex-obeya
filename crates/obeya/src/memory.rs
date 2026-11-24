//! A person's memory: what was said in their own chats, found again by words
//! and by meaning. Every call names the login, and no call reads across
//! logins. Removing a chat or clearing a history removes it here in the
//! same step (AGENTS rule 3).
//!
//! The local adapter keeps an FTS5 index in the person's own database. The
//! vipune adapter keeps the same index for words and asks `vipune` for
//! meaning, with a store root of the person's own, passed on every call.
//! The words go to `vipune` on standard input, named by `-`, never as
//! arguments, which other local users could read.

use std::path::PathBuf;
use std::process::Stdio;
use std::sync::Arc;
use std::time::Duration;

use serde_json::Value;

use crate::store::{Remembered, Store};
use obeya_core::related;

pub trait Memory: Send + Sync {
    fn add(&self, login: &str, doc: &Doc) -> Result<(), Fail>;
    fn search_words(&self, login: &str, words: &str, limit: usize) -> Result<Vec<Hit>, Fail>;
    fn search_meaning(&self, login: &str, words: &str, limit: usize) -> Result<Vec<Hit>, Fail>;
    fn remove(&self, login: &str, factory: &str, cid: &str) -> Result<(), Fail>;
    fn clear(&self, login: &str) -> Result<(), Fail>;
}

/// Why a call to memory came to nothing, as on the industry port.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fail {
    /// The index or `vipune` could not be reached, or did not answer in
    /// time.
    Down,
    /// `vipune` answered, and said no: it ended without success.
    Refused,
    /// `vipune` answered in a shape memory cannot read: never read as no
    /// hits.
    Unreadable,
}

impl std::fmt::Display for Fail {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Fail::Down => "down",
            Fail::Refused => "refused",
            Fail::Unreadable => "unreadable",
        })
    }
}

impl std::error::Error for Fail {}

/// The store's own failures are memory's index out of reach. The store
/// names its outcomes in O6.13.
fn down(_: String) -> Fail {
    Fail::Down
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Doc {
    pub factory: String,
    pub cid: String,
    pub seq: u64,
    pub at: i64,
    pub who: String,
    pub text: String,
}

/// The store's row as memory's own, and back: the store names nothing of
/// memory's.
impl From<Remembered> for Doc {
    fn from(r: Remembered) -> Doc {
        Doc {
            factory: r.factory,
            cid: r.cid,
            seq: r.seq,
            at: r.at,
            who: r.who,
            text: r.text,
        }
    }
}

impl From<&Doc> for Remembered {
    fn from(d: &Doc) -> Remembered {
        Remembered {
            factory: d.factory.clone(),
            cid: d.cid.clone(),
            seq: d.seq,
            at: d.at,
            who: d.who.clone(),
            text: d.text.clone(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Hit {
    pub factory: String,
    pub cid: String,
    pub seq: u64,
    pub at: i64,
    pub who: String,
    pub snippet: String,
    pub related: bool,
}

/// The words of a query FTS5 can take: letters and digits only, each
/// quoted, so nothing a person types is read as FTS syntax.
fn terms(words: &str) -> Vec<String> {
    words
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .take(12)
        .map(str::to_lowercase)
        .collect()
}

/// Every word as a prefix, all of them.
fn all_prefixes(words: &[String]) -> String {
    words
        .iter()
        .map(|w| format!("\"{w}\"*"))
        .collect::<Vec<_>>()
        .join(" AND ")
}

/// Any of the words, each whole.
fn any_word(words: &[String]) -> String {
    words
        .iter()
        .map(|w| format!("\"{w}\""))
        .collect::<Vec<_>>()
        .join(" OR ")
}

pub struct LocalMemory {
    stores: Arc<dyn Store>,
}

impl LocalMemory {
    pub fn new(stores: Arc<dyn Store>) -> LocalMemory {
        LocalMemory { stores }
    }

    fn query(
        &self,
        login: &str,
        expr: &str,
        limit: usize,
        word: &str,
        related: bool,
    ) -> Result<Vec<Hit>, Fail> {
        if expr.is_empty() {
            return Ok(Vec::new());
        }
        let docs = self
            .stores
            .person(login)
            .and_then(|p| p.recall(expr, limit))
            .map_err(down)?;
        Ok(docs
            .into_iter()
            .map(|d| Hit {
                snippet: obeya_core::decide::search::snippet(&d.text, word),
                factory: d.factory,
                cid: d.cid,
                seq: d.seq,
                at: d.at,
                who: d.who,
                related,
            })
            .collect())
    }

    fn related_words(words: &str) -> Vec<String> {
        if obeya_core::decide::refs::exact_only(words) {
            return Vec::new();
        }
        let mut out: Vec<String> = Vec::new();
        for w in terms(words) {
            for r in related::expand(&w) {
                if !out.contains(&r) && terms(&r).len() == 1 {
                    out.push(r);
                }
            }
        }
        out
    }
}

impl Memory for LocalMemory {
    fn add(&self, login: &str, doc: &Doc) -> Result<(), Fail> {
        if doc.text.trim().is_empty() {
            return Ok(());
        }
        self.stores
            .person(login)
            .and_then(|p| p.remember(&Remembered::from(doc)))
            .map_err(down)
    }

    fn search_words(&self, login: &str, words: &str, limit: usize) -> Result<Vec<Hit>, Fail> {
        let t = terms(words);
        let first = t.first().cloned().unwrap_or_default();
        self.query(login, &all_prefixes(&t), limit, &first, false)
    }

    fn search_meaning(&self, login: &str, words: &str, limit: usize) -> Result<Vec<Hit>, Fail> {
        let near = Self::related_words(words);
        let exact: Vec<(String, u64)> = self
            .search_words(login, words, limit * 4)?
            .into_iter()
            .map(|h| (h.cid, h.seq))
            .collect();
        let mut out = Vec::new();
        for w in &near {
            for h in self.query(login, &any_word(std::slice::from_ref(w)), limit, w, true)? {
                let key = (h.cid.clone(), h.seq);
                if !exact.contains(&key) && !out.iter().any(|o: &Hit| (o.cid.clone(), o.seq) == key)
                {
                    out.push(h);
                }
            }
        }
        out.truncate(limit);
        Ok(out)
    }

    fn remove(&self, login: &str, factory: &str, cid: &str) -> Result<(), Fail> {
        self.stores
            .person(login)
            .and_then(|p| p.forget(factory, cid))
            .map_err(down)
    }

    fn clear(&self, login: &str) -> Result<(), Fail> {
        self.stores
            .person(login)
            .and_then(|p| p.forget_all())
            .map_err(down)
    }
}

/// How long `vipune` gets for one call, and the most it may print.
const VIPUNE_TIMEOUT: Duration = Duration::from_secs(5);
const VIPUNE_OUT_MAX: usize = 1 << 20;
/// Keeps one line, read from standard input.
const ADD: &[&str] = &["add", "--memory-type", "fact", "-"];

/// Memory with meaning from `vipune`. Each person has a store of their own
/// under `<state>/people/<key>/vipune`, set as the program's home on every
/// call, so it never opens the team's store, `mw-mem` or yokoten. Words
/// are searched in the local index, which is also what the store is made
/// again from after a removal: `vipune` is never asked to forget one line,
/// its whole store for the person is dropped and refilled.
pub struct VipuneMemory {
    local: LocalMemory,
    stores: Arc<dyn Store>,
    bin: PathBuf,
    /// Clears the child's environment of industry's keys: the program's
    /// own scrub, handed in.
    scrub: fn(&mut std::process::Command) -> &mut std::process::Command,
}

impl VipuneMemory {
    pub fn new(
        stores: Arc<dyn Store>,
        bin: PathBuf,
        scrub: fn(&mut std::process::Command) -> &mut std::process::Command,
    ) -> VipuneMemory {
        VipuneMemory {
            local: LocalMemory::new(Arc::clone(&stores)),
            stores,
            bin,
            scrub,
        }
    }

    fn root(&self, login: &str) -> Result<PathBuf, Fail> {
        Ok(self
            .stores
            .person(login)
            .map_err(down)?
            .root()
            .join("vipune"))
    }

    /// Runs `vipune` with `args`, which name no words of the person's, and
    /// gives it `input` on standard input. What it printed, if it ended well
    /// in time: `Down` when it did not start or answer in time, `Refused`
    /// when it ended without success, `Unreadable` when it printed more
    /// than memory reads.
    fn run(&self, login: &str, args: &[&str], input: &str) -> Result<Vec<u8>, Fail> {
        let root = self.root(login)?;
        std::fs::create_dir_all(&root).map_err(|_| Fail::Down)?;
        let mut cmd = std::process::Command::new(&self.bin);
        (self.scrub)(&mut cmd)
            .env("HOME", &root)
            .env("XDG_DATA_HOME", root.join("data"))
            .env("XDG_CONFIG_HOME", root.join("config"))
            .current_dir(&root)
            .args(args)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null());
        let mut child = cmd.spawn().map_err(|_| Fail::Down)?;
        // Written and read beside the wait, so neither pipe fills and holds
        // the child; dropping the input closes it, which ends what it reads.
        let mut stdin = child.stdin.take().ok_or(Fail::Down)?;
        let input = input.as_bytes().to_vec();
        std::thread::spawn(move || std::io::Write::write_all(&mut stdin, &input));
        let pipe = child.stdout.take().ok_or(Fail::Down)?;
        let reader = std::thread::spawn(move || {
            let mut out = Vec::new();
            std::io::Read::read_to_end(
                &mut std::io::Read::take(
                    pipe,
                    u64::try_from(VIPUNE_OUT_MAX + 1).unwrap_or(u64::MAX),
                ),
                &mut out,
            )
            .map(|_| out)
        });
        let started = std::time::Instant::now();
        loop {
            match child.try_wait() {
                Ok(Some(status)) => {
                    let out = reader
                        .join()
                        .map_err(|_| Fail::Down)?
                        .map_err(|_| Fail::Down)?;
                    return if !status.success() {
                        Err(Fail::Refused)
                    } else if out.len() > VIPUNE_OUT_MAX {
                        Err(Fail::Unreadable)
                    } else {
                        Ok(out)
                    };
                }
                Ok(None) if started.elapsed() < VIPUNE_TIMEOUT => {
                    std::thread::sleep(Duration::from_millis(10));
                }
                _ => {
                    let _ = child.kill();
                    let _ = child.wait();
                    return Err(Fail::Down);
                }
            }
        }
    }

    /// The text vipune keeps: where it came from first, so a hit leads back
    /// to its line.
    fn tagged(doc: &Doc) -> String {
        format!(
            "[obeya {} {} {} {} {}] {}",
            doc.factory, doc.cid, doc.seq, doc.at, doc.who, doc.text
        )
    }

    fn untag(text: &str) -> Option<(String, String, u64, i64, String, String)> {
        let rest = text.strip_prefix("[obeya ")?;
        let (head, body) = rest.split_once("] ")?;
        let parts: Vec<&str> = head.split(' ').collect();
        let [factory, cid, seq, at, who] = parts.as_slice() else {
            return None;
        };
        Some((
            (*factory).to_owned(),
            (*cid).to_owned(),
            seq.parse().ok()?,
            at.parse().ok()?,
            (*who).to_owned(),
            body.to_owned(),
        ))
    }

    /// The person's vipune store dropped and made again from the local
    /// index, which no longer holds what was removed. The outcome is the
    /// removal's: once the store is dropped, nothing removed is left in
    /// it (AGENTS rule 3). A line that did not go back in misses only
    /// meaning, as a missed add does, and is logged, not made the
    /// removal's failure.
    fn refill(&self, login: &str) -> Result<(), Fail> {
        let root = self.root(login)?;
        if root.exists() {
            std::fs::remove_dir_all(&root).map_err(|_| Fail::Down)?;
        }
        let rows = self
            .stores
            .person(login)
            .and_then(|p| p.remembered())
            .map_err(down)?;
        let mut missed = None;
        for r in rows {
            let text = Self::tagged(&Doc::from(r));
            if let Err(e) = self.run(login, ADD, &text) {
                missed.get_or_insert(e);
            }
        }
        if let Some(e) = missed {
            eprintln!("tehas-obeya: memory: refilling meaning: {e}");
        }
        Ok(())
    }
}

impl Memory for VipuneMemory {
    fn add(&self, login: &str, doc: &Doc) -> Result<(), Fail> {
        self.local.add(login, doc)?;
        let text = Self::tagged(doc);
        // Without vipune the words are still found, as they went into the
        // local index first; the outcome says meaning missed the line.
        self.run(login, ADD, &text).map(drop)
    }

    fn search_words(&self, login: &str, words: &str, limit: usize) -> Result<Vec<Hit>, Fail> {
        self.local.search_words(login, words, limit)
    }

    fn search_meaning(&self, login: &str, words: &str, limit: usize) -> Result<Vec<Hit>, Fail> {
        if obeya_core::decide::refs::exact_only(words) || words.trim().is_empty() {
            return Ok(Vec::new());
        }
        let exact: Vec<(String, u64)> = self
            .local
            .search_words(login, words, limit * 4)?
            .into_iter()
            .map(|h| (h.cid, h.seq))
            .collect();
        let n = limit.to_string();
        let out = self.run(
            login,
            &[
                "search",
                "--no-hybrid",
                "--recency",
                "0.0",
                "--limit",
                &n,
                "--no-touch",
                "--json",
                "-",
            ],
            words,
        )?;
        let v: Value = serde_json::from_slice(&out).map_err(|_| Fail::Unreadable)?;
        let results = v["results"].as_array().ok_or(Fail::Unreadable)?;
        let first = terms(words).first().cloned().unwrap_or_default();
        let mut hits = Vec::new();
        for r in results {
            let Some((factory, cid, seq, at, who, text)) =
                r["content"].as_str().and_then(Self::untag)
            else {
                continue;
            };
            if exact.contains(&(cid.clone(), seq)) {
                continue;
            }
            hits.push(Hit {
                factory,
                cid,
                seq,
                at,
                who,
                snippet: obeya_core::decide::search::snippet(&text, &first),
                related: true,
            });
        }
        hits.truncate(limit);
        Ok(hits)
    }

    fn remove(&self, login: &str, factory: &str, cid: &str) -> Result<(), Fail> {
        self.local.remove(login, factory, cid)?;
        self.refill(login)
    }

    fn clear(&self, login: &str) -> Result<(), Fail> {
        self.local.clear(login)?;
        self.refill(login)
    }
}
