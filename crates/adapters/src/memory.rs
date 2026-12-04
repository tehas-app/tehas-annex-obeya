//! Obeya's memory, of both kinds the port names. A person's memory: what
//! was said in their own chats, found again by words and by meaning. Every
//! call names the login, and no call reads across logins. Removing a chat
//! or clearing a history removes it here in the same step (AGENTS rule 3).
//! The shared memory: shared, non-personal items, in a store that is no
//! person's, with no person's index in its reach.
//!
//! The local adapter keeps an FTS5 index in the person's own database. The
//! vipune adapter, for a person, keeps the same index for words and asks
//! `vipune` for meaning, with a store root of the person's own, passed on
//! every call; shared, it asks `vipune` alone, in the shared store's root.
//! The words go to `vipune` on standard input, named by `-`, never as
//! arguments, which other local users could read. The shared store holds
//! each item once, by its factory, cid and seq: a record beside it says
//! what it holds, so an item written again (after a restart) is not added
//! twice, and a changed text takes the older one's place.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use serde_json::Value;

use obeya_core::decide::shared::{self, Keep};
use obeya_core::related;
use obeya_port::memory::{Doc, Fail, Find, Hit, Index, Kind, Memory};

/// The words of a query the index takes: letters and digits only, at most
/// twelve, so what a person types is only words.
fn terms(words: &str) -> Vec<String> {
    words
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .take(12)
        .map(str::to_lowercase)
        .collect()
}

pub struct LocalMemory {
    index: Arc<dyn Index>,
}

impl LocalMemory {
    pub fn new(index: Arc<dyn Index>) -> LocalMemory {
        LocalMemory { index }
    }

    fn query(
        &self,
        login: &str,
        find: &Find,
        limit: usize,
        word: &str,
        related: bool,
    ) -> Result<Vec<Hit>, Fail> {
        let (Find::Prefixes(words) | Find::AnyWord(words)) = find;
        if words.is_empty() {
            return Ok(Vec::new());
        }
        let docs = self.index.find(login, find, limit)?;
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
    fn kind(&self) -> Kind {
        Kind::Personal
    }

    fn add(&self, login: &str, doc: &Doc) -> Result<(), Fail> {
        if doc.text.trim().is_empty() {
            return Ok(());
        }
        self.index.keep(login, doc).map(drop)
    }

    fn search_words(&self, login: &str, words: &str, limit: usize) -> Result<Vec<Hit>, Fail> {
        let t = terms(words);
        let first = t.first().cloned().unwrap_or_default();
        self.query(login, &Find::Prefixes(t), limit, &first, false)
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
            for h in self.query(login, &Find::AnyWord(vec![w.clone()]), limit, w, true)? {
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
        self.index.forget(login, factory, cid)
    }

    fn clear(&self, login: &str) -> Result<(), Fail> {
        self.index.forget_all(login)
    }
}

/// How long `vipune` gets for one call, and the most it may print.
const VIPUNE_TIMEOUT: Duration = Duration::from_secs(5);
const VIPUNE_OUT_MAX: usize = 1 << 20;
/// Keeps one line, read from standard input.
const ADD: &[&str] = &["add", "--memory-type", "fact", "-"];
/// What the shared memory's first search asks, before Obeya serves: a
/// word of no one's.
const PROBE: &str = "obeya";
/// The shared store's record of what its `vipune` store holds, in the
/// shared folder beside the store: each item's line, by item.
const RECORD: &str = "items.json";
/// Set in the shared folder while the store changes, and cleared once the
/// record says what the store holds. Found set (a crash, a write that
/// failed), it makes the store again from the record, so no copy the
/// record does not know of outlives it.
const CHANGING: &str = "changing";

/// One item the shared store holds, as its record keeps it: the line
/// `vipune` was given.
#[derive(serde::Serialize, serde::Deserialize)]
struct Held {
    factory: String,
    cid: String,
    seq: u64,
    line: String,
}

/// An item of the shared store: its factory, cid and seq.
type Item = (String, String, u64);

/// One turn a person: a line's keeping and its write to `vipune` are one
/// step, and so is a removal's forgetting and refill, so no write lands
/// in a store a refill has just made again without it.
#[derive(Default)]
struct Turns(Mutex<BTreeMap<String, Arc<Mutex<()>>>>);

impl Turns {
    /// The turn of `login`, held until the guard it gives is dropped.
    fn take(&self, login: &str) -> Arc<Mutex<()>> {
        let mut turns = self.0.lock().unwrap_or_else(|e| e.into_inner());
        Arc::clone(turns.entry(login.to_lowercase()).or_default())
    }
}

/// The shared store's record, by item.
type Record = BTreeMap<Item, String>;

/// Memory with meaning from `vipune`, of either kind. A person's has a
/// store of their own under `<state>/people/<key>/vipune`; the shared
/// one has one store, under the folder it is made with
/// (`<state>/shared/vipune`). The store is set as the program's home on
/// every call, so it never opens the team's store, `mw-mem` or yokoten.
/// A person's words are searched in the local index, which is also what
/// their store is made again from after a removal: `vipune` is never
/// asked to forget one line, the whole store for the person is dropped
/// and refilled. A line goes to `vipune` only once the index kept it,
/// and a person's write and refill take turns (the refill race of #262's
/// review): a line under way when a removal refills is dropped with it.
pub struct VipuneMemory {
    home: Home,
    bin: PathBuf,
    /// Clears the child's environment of industry's keys: the program's
    /// own scrub, handed in.
    scrub: fn(&mut std::process::Command) -> &mut std::process::Command,
}

/// Whose store a [`VipuneMemory`] keeps, and so what is in its reach.
enum Home {
    /// Each person's own, beside their index, which words are searched in,
    /// and the turn each person's writes and refills take, by login.
    Person {
        local: LocalMemory,
        index: Arc<dyn Index>,
        turns: Turns,
    },
    /// The shared store's folder, and the lock its writes take one at a
    /// time. No index is held: no person's lines are in reach.
    Shared { home: PathBuf, one: Mutex<()> },
}

impl VipuneMemory {
    /// The program's name: the binary the composition root runs, and the
    /// folder of each store, a person's or the shared one.
    pub const PROGRAM: &'static str = "vipune";

    /// A person's memory, over their index.
    pub fn new(
        index: Arc<dyn Index>,
        bin: PathBuf,
        scrub: fn(&mut std::process::Command) -> &mut std::process::Command,
    ) -> VipuneMemory {
        VipuneMemory {
            home: Home::Person {
                local: LocalMemory::new(Arc::clone(&index)),
                index,
                turns: Turns::default(),
            },
            bin,
            scrub,
        }
    }

    /// The shared memory, its store under `home`, once the program has
    /// answered a first search there: a program that is missing or fails
    /// is its outcome, so Obeya can stop before it serves a page (AGENTS
    /// rule 4). `home` must be no person's folder. A store left changing
    /// (a crash, a write that failed), or kept with no record, is made
    /// again from its record first, once the program answers; while it
    /// does not, the store, its record and the mark stay as they are.
    pub fn shared(
        home: PathBuf,
        bin: PathBuf,
        scrub: fn(&mut std::process::Command) -> &mut std::process::Command,
    ) -> Result<VipuneMemory, Fail> {
        // A store with no record beside it was kept before the record
        // was: what it holds is not known, so it is made again.
        let unrecorded = home.join(Self::PROGRAM).exists() && !home.join(RECORD).exists();
        let shared = VipuneMemory {
            home: Home::Shared {
                home: home.clone(),
                one: Mutex::new(()),
            },
            bin,
            scrub,
        };
        // Making the store again asks `vipune` first, as the probe does.
        let (record, whole) = Self::record(&home);
        if unrecorded || !whole {
            shared.remake(&home, record, None)?;
        }
        // The shared root names no login, so the probe names none.
        shared.asked("", PROBE, 1, &[])?;
        Ok(shared)
    }

    /// The shared store's record, and whether the store is known to be
    /// what it says: no change was left unfinished, and the record reads.
    /// A record that is not there is empty.
    fn record(home: &Path) -> (Record, bool) {
        let changing = home.join(CHANGING).exists();
        let held: Vec<Held> = match std::fs::read(home.join(RECORD)) {
            Ok(bytes) => match serde_json::from_slice(&bytes) {
                Ok(held) => held,
                Err(_) => return (Record::new(), false),
            },
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Vec::new(),
            Err(_) => return (Record::new(), false),
        };
        let record = held
            .into_iter()
            .map(|h| ((h.factory, h.cid, h.seq), h.line))
            .collect();
        (record, !changing)
    }

    /// The record written whole, in place of the old one in one step, and
    /// on the disk before the step and after it.
    fn save(home: &Path, record: &Record) -> Result<(), Fail> {
        let held: Vec<Held> = record
            .iter()
            .map(|((factory, cid, seq), line)| Held {
                factory: factory.clone(),
                cid: cid.clone(),
                seq: *seq,
                line: line.clone(),
            })
            .collect();
        let bytes = serde_json::to_vec(&held).map_err(|_| Fail::Down)?;
        let next = home.join(format!("{RECORD}.next"));
        let mut file = std::fs::File::create(&next).map_err(|_| Fail::Down)?;
        std::io::Write::write_all(&mut file, &bytes).map_err(|_| Fail::Down)?;
        file.sync_all().map_err(|_| Fail::Down)?;
        drop(file);
        std::fs::rename(&next, home.join(RECORD)).map_err(|_| Fail::Down)?;
        std::fs::File::open(home)
            .and_then(|dir| dir.sync_all())
            .map_err(|_| Fail::Down)
    }

    /// The store marked as changing, until [`VipuneMemory::changed`].
    fn changing(home: &Path) -> Result<(), Fail> {
        std::fs::create_dir_all(home).map_err(|_| Fail::Down)?;
        std::fs::write(home.join(CHANGING), b"").map_err(|_| Fail::Down)
    }

    fn changed(home: &Path) -> Result<(), Fail> {
        match std::fs::remove_file(home.join(CHANGING)) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(Fail::Down),
            _ => Ok(()),
        }
    }

    /// One shared item kept once (`decide::shared::keep`): nothing run
    /// when the store holds its line already, added when it holds nothing
    /// of it, and the store made again with it in its place when it holds
    /// an older line, or a change was left unfinished.
    fn add_shared(&self, home: &Path, one: &Mutex<()>, doc: &Doc) -> Result<(), Fail> {
        let _one = one.lock().unwrap_or_else(|e| e.into_inner());
        let (mut record, whole) = Self::record(home);
        let item = (doc.factory.clone(), doc.cid.clone(), doc.seq);
        let line = Self::tagged(doc);
        match shared::keep(record.get(&item).map(String::as_str), &line, whole) {
            Keep::Kept => Ok(()),
            Keep::Add => {
                // A line `vipune` took, or may have, while the record does
                // not say so yet leaves the mark set: the next write makes
                // the store again.
                Self::changing(home)?;
                self.run("", ADD, &line)?;
                record.insert(item, line);
                Self::save(home, &record)?;
                Self::changed(home)
            }
            Keep::Remake => {
                record.insert(item.clone(), line);
                self.remake(home, record, Some(&item))
            }
        }
    }

    /// The shared store dropped and made again from `record`, which then
    /// says what the store holds. An item other than `asked` that did not
    /// go back in is out of both, said in the log as a missed add is, and
    /// is written again only after a restart or when its text changes,
    /// since the writer holds it as written. The outcome is that of
    /// `asked`, the item it was made again for. A `vipune` that does not
    /// answer, or that took none of the lines back, leaves the record as
    /// it was and the mark set, so nothing the record knows is lost and
    /// the next write, or the next start, makes the store again.
    fn remake(&self, home: &Path, record: Record, asked: Option<&Item>) -> Result<(), Fail> {
        Self::changing(home)?;
        // Asked before the store is dropped, so a `vipune` that is gone
        // leaves the store as well as its record.
        let _answers = self.asked("", PROBE, 1, &[])?;
        let root = home.join(Self::PROGRAM);
        if root.exists() {
            std::fs::remove_dir_all(&root).map_err(|_| Fail::Down)?;
        }
        let mut kept = Record::new();
        let mut missed = None;
        let mut outcome = Ok(());
        let tried = record.len();
        for (item, line) in record {
            match self.run("", ADD, &line) {
                Ok(_) => {
                    kept.insert(item, line);
                }
                Err(e) if Some(&item) == asked => outcome = Err(e),
                Err(e) => {
                    missed.get_or_insert(e);
                }
            }
        }
        if tried > 0 && kept.is_empty() {
            return outcome.and(missed.map_or(Ok(()), Err));
        }
        Self::save(home, &kept)?;
        Self::changed(home)?;
        if let Some(e) = missed {
            eprintln!("tehas-obeya: shared memory: making the store again: {e}");
        }
        outcome
    }

    fn root(&self, login: &str) -> Result<PathBuf, Fail> {
        match &self.home {
            Home::Person { index, .. } => Ok(index.home(login)?.join(Self::PROGRAM)),
            Home::Shared { home, .. } => Ok(home.join(Self::PROGRAM)),
        }
    }

    /// Runs `vipune` with `args`, which name no words of the person's, and
    /// gives it `input` on standard input. What it printed, if it ended well
    /// in time: `Down` when it did not start or answer in time, `Refused`
    /// when it ended without success, `Unreadable` when it printed more
    /// than memory reads. The shared store's root names no login.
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
    fn refill(&self, login: &str, index: &dyn Index) -> Result<(), Fail> {
        let root = self.root(login)?;
        if root.exists() {
            std::fs::remove_dir_all(&root).map_err(|_| Fail::Down)?;
        }
        let rows = index.kept(login)?;
        let mut missed = None;
        for r in &rows {
            let text = Self::tagged(r);
            if let Err(e) = self.run(login, ADD, &text) {
                missed.get_or_insert(e);
            }
        }
        if let Some(e) = missed {
            eprintln!("tehas-obeya: memory: refilling meaning: {e}");
        }
        Ok(())
    }

    /// What `vipune` finds for `words` in the store of `login`, at most
    /// `limit`, leaving out the lines `exact` already found by words.
    fn asked(
        &self,
        login: &str,
        words: &str,
        limit: usize,
        exact: &[(String, u64)],
    ) -> Result<Vec<Hit>, Fail> {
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
}

/// The shared store does not forget one item yet: a later change of #272
/// builds it. Refused, never done in silence. A person's removal or
/// clearing never needs it, as it holds no person's lines.
const SHARED_FORGETS_NOTHING: Fail = Fail::Refused;

impl Memory for VipuneMemory {
    fn kind(&self) -> Kind {
        match self.home {
            Home::Person { .. } => Kind::Personal,
            Home::Shared { .. } => Kind::Shared,
        }
    }

    fn add(&self, login: &str, doc: &Doc) -> Result<(), Fail> {
        let (index, turns) = match &self.home {
            Home::Person { index, turns, .. } => (index, turns),
            Home::Shared { home, one } if !doc.text.trim().is_empty() => {
                return self.add_shared(home, one, doc);
            }
            Home::Shared { .. } => return Ok(()),
        };
        if doc.text.trim().is_empty() {
            return Ok(());
        }
        let turn = turns.take(login);
        let _turn = turn.lock().unwrap_or_else(|e| e.into_inner());
        // A line the index did not keep, as its chat is gone, is not
        // given to `vipune` either.
        if !index.keep(login, doc)? {
            return Ok(());
        }
        // Without vipune a person's words are still found, as they went
        // into the local index first; the outcome says meaning missed the
        // line.
        self.run(login, ADD, &Self::tagged(doc)).map(drop)
    }

    /// A person's words, in their index. The shared store has no index of
    /// words: it is found by meaning alone, so a search by words finds
    /// nothing there, by design and not by a failure.
    fn search_words(&self, login: &str, words: &str, limit: usize) -> Result<Vec<Hit>, Fail> {
        match &self.home {
            Home::Person { local, .. } => local.search_words(login, words, limit),
            Home::Shared { .. } => Ok(Vec::new()),
        }
    }

    fn search_meaning(&self, login: &str, words: &str, limit: usize) -> Result<Vec<Hit>, Fail> {
        if obeya_core::decide::refs::exact_only(words) || words.trim().is_empty() {
            return Ok(Vec::new());
        }
        let exact: Vec<(String, u64)> = match &self.home {
            Home::Person { local, .. } => local
                .search_words(login, words, limit * 4)?
                .into_iter()
                .map(|h| (h.cid, h.seq))
                .collect(),
            Home::Shared { .. } => Vec::new(),
        };
        self.asked(login, words, limit, &exact)
    }

    fn remove(&self, login: &str, factory: &str, cid: &str) -> Result<(), Fail> {
        match &self.home {
            Home::Person {
                local,
                index,
                turns,
            } => {
                let turn = turns.take(login);
                let _turn = turn.lock().unwrap_or_else(|e| e.into_inner());
                local.remove(login, factory, cid)?;
                self.refill(login, index.as_ref())
            }
            Home::Shared { .. } => Err(SHARED_FORGETS_NOTHING),
        }
    }

    fn clear(&self, login: &str) -> Result<(), Fail> {
        match &self.home {
            Home::Person {
                local,
                index,
                turns,
            } => {
                let turn = turns.take(login);
                let _turn = turn.lock().unwrap_or_else(|e| e.into_inner());
                local.clear(login)?;
                self.refill(login, index.as_ref())
            }
            Home::Shared { .. } => Err(SHARED_FORGETS_NOTHING),
        }
    }
}
