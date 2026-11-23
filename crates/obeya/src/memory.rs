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

use rusqlite::params;
use serde_json::Value;

use crate::related;
use crate::store::Stores;

pub trait Memory: Send + Sync {
    fn add(&self, login: &str, doc: &Doc) -> Result<(), String>;
    fn search_words(&self, login: &str, words: &str, limit: usize) -> Result<Vec<Hit>, String>;
    fn search_meaning(&self, login: &str, words: &str, limit: usize) -> Result<Vec<Hit>, String>;
    fn remove(&self, login: &str, factory: &str, cid: &str) -> Result<(), String>;
    fn clear(&self, login: &str) -> Result<(), String>;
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
    stores: Arc<Stores>,
}

impl LocalMemory {
    pub fn new(stores: Arc<Stores>) -> LocalMemory {
        LocalMemory { stores }
    }

    fn query(
        &self,
        login: &str,
        expr: &str,
        limit: usize,
        word: &str,
        related: bool,
    ) -> Result<Vec<Hit>, String> {
        if expr.is_empty() {
            return Ok(Vec::new());
        }
        let p = self.stores.person(login)?;
        let limit = i64::try_from(limit).unwrap_or(50);
        let rows: Vec<(String, String, i64, i64, String, String)> = p.with(|db| {
            let mut s = db.prepare(
                "SELECT factory, cid, seq, at, who, text FROM memory WHERE memory MATCH ?1
                 ORDER BY rank LIMIT ?2",
            )?;
            let rows = s.query_map(params![expr, limit], |r| {
                Ok((
                    r.get(0)?,
                    r.get(1)?,
                    r.get(2)?,
                    r.get(3)?,
                    r.get(4)?,
                    r.get(5)?,
                ))
            })?;
            rows.collect()
        })?;
        Ok(rows
            .into_iter()
            .map(|(factory, cid, seq, at, who, text)| Hit {
                factory,
                cid,
                seq: u64::try_from(seq).unwrap_or(0),
                at,
                who,
                snippet: crate::decide::search::snippet(&text, word),
                related,
            })
            .collect())
    }

    fn related_words(words: &str) -> Vec<String> {
        if crate::decide::refs::exact_only(words) {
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
    fn add(&self, login: &str, doc: &Doc) -> Result<(), String> {
        if doc.text.trim().is_empty() {
            return Ok(());
        }
        let p = self.stores.person(login)?;
        // Only while the chat is there: a line kept just before its chat
        // was removed is not remembered after the removal (AGENTS rule 3).
        p.with(|db| {
            db.execute(
                "INSERT INTO memory (text, factory, cid, seq, at, who)
                 SELECT ?1, ?2, ?3, ?4, ?5, ?6
                 WHERE EXISTS (SELECT 1 FROM chats WHERE factory = ?2 AND cid = ?3)",
                params![
                    doc.text,
                    doc.factory,
                    doc.cid,
                    i64::try_from(doc.seq).unwrap_or(0),
                    doc.at,
                    doc.who
                ],
            )
            .map(drop)
        })
    }

    fn search_words(&self, login: &str, words: &str, limit: usize) -> Result<Vec<Hit>, String> {
        let t = terms(words);
        let first = t.first().cloned().unwrap_or_default();
        self.query(login, &all_prefixes(&t), limit, &first, false)
    }

    fn search_meaning(&self, login: &str, words: &str, limit: usize) -> Result<Vec<Hit>, String> {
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

    fn remove(&self, login: &str, factory: &str, cid: &str) -> Result<(), String> {
        let p = self.stores.person(login)?;
        p.with(|db| {
            db.execute(
                "DELETE FROM memory WHERE factory = ?1 AND cid = ?2",
                params![factory, cid],
            )
            .map(drop)
        })
    }

    fn clear(&self, login: &str) -> Result<(), String> {
        let p = self.stores.person(login)?;
        p.with(|db| db.execute("DELETE FROM memory", []).map(drop))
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
    stores: Arc<Stores>,
    bin: PathBuf,
}

impl VipuneMemory {
    pub fn new(stores: Arc<Stores>, bin: PathBuf) -> VipuneMemory {
        VipuneMemory {
            local: LocalMemory::new(Arc::clone(&stores)),
            stores,
            bin,
        }
    }

    fn root(&self, login: &str) -> Result<PathBuf, String> {
        Ok(self.stores.person(login)?.root().join("vipune"))
    }

    /// Runs `vipune` with `args`, which name no words of the person's, and
    /// gives it `input` on standard input. What it printed, if it ended well
    /// in time.
    fn run(&self, login: &str, args: &[&str], input: &str) -> Option<Vec<u8>> {
        let root = self.root(login).ok()?;
        std::fs::create_dir_all(&root).ok()?;
        let mut cmd = std::process::Command::new(&self.bin);
        crate::scrubbed(&mut cmd)
            .env("HOME", &root)
            .env("XDG_DATA_HOME", root.join("data"))
            .env("XDG_CONFIG_HOME", root.join("config"))
            .current_dir(&root)
            .args(args)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null());
        let mut child = cmd.spawn().ok()?;
        // Written and read beside the wait, so neither pipe fills and holds
        // the child; dropping the input closes it, which ends what it reads.
        let mut stdin = child.stdin.take()?;
        let input = input.as_bytes().to_vec();
        std::thread::spawn(move || std::io::Write::write_all(&mut stdin, &input));
        let pipe = child.stdout.take()?;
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
                    let out = reader.join().ok()?.ok()?;
                    return (status.success() && out.len() <= VIPUNE_OUT_MAX).then_some(out);
                }
                Ok(None) if started.elapsed() < VIPUNE_TIMEOUT => {
                    std::thread::sleep(Duration::from_millis(10));
                }
                _ => {
                    let _ = child.kill();
                    let _ = child.wait();
                    return None;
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
    /// index, which no longer holds what was removed.
    fn refill(&self, login: &str) -> Result<(), String> {
        let root = self.root(login)?;
        if root.exists() {
            std::fs::remove_dir_all(&root).map_err(|e| format!("vipune store: {:?}", e.kind()))?;
        }
        let p = self.stores.person(login)?;
        let docs: Vec<Doc> = p.with(|db| {
            let mut s = db.prepare("SELECT factory, cid, seq, at, who, text FROM memory")?;
            let rows = s.query_map([], |r| {
                Ok(Doc {
                    factory: r.get(0)?,
                    cid: r.get(1)?,
                    seq: u64::try_from(r.get::<_, i64>(2)?).unwrap_or(0),
                    at: r.get(3)?,
                    who: r.get(4)?,
                    text: r.get(5)?,
                })
            })?;
            rows.collect()
        })?;
        for d in docs {
            let text = Self::tagged(&d);
            self.run(login, ADD, &text);
        }
        Ok(())
    }
}

impl Memory for VipuneMemory {
    fn add(&self, login: &str, doc: &Doc) -> Result<(), String> {
        self.local.add(login, doc)?;
        let text = Self::tagged(doc);
        // Without vipune the words are still found; meaning is then empty.
        self.run(login, ADD, &text);
        Ok(())
    }

    fn search_words(&self, login: &str, words: &str, limit: usize) -> Result<Vec<Hit>, String> {
        self.local.search_words(login, words, limit)
    }

    fn search_meaning(&self, login: &str, words: &str, limit: usize) -> Result<Vec<Hit>, String> {
        if crate::decide::refs::exact_only(words) || words.trim().is_empty() {
            return Ok(Vec::new());
        }
        let exact: Vec<(String, u64)> = self
            .local
            .search_words(login, words, limit * 4)?
            .into_iter()
            .map(|h| (h.cid, h.seq))
            .collect();
        let n = limit.to_string();
        let Some(out) = self.run(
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
        ) else {
            return Ok(Vec::new());
        };
        let v: Value = serde_json::from_slice(&out).unwrap_or(Value::Null);
        let first = terms(words).first().cloned().unwrap_or_default();
        let mut hits = Vec::new();
        for r in v["results"].as_array().into_iter().flatten() {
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
                snippet: crate::decide::search::snippet(&text, &first),
                related: true,
            });
        }
        hits.truncate(limit);
        Ok(hits)
    }

    fn remove(&self, login: &str, factory: &str, cid: &str) -> Result<(), String> {
        self.local.remove(login, factory, cid)?;
        self.refill(login)
    }

    fn clear(&self, login: &str) -> Result<(), String> {
        self.local.clear(login)?;
        self.refill(login)
    }
}
