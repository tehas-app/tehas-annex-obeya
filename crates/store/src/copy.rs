//! The copy of the shared file from before its last change of schema, with
//! which an earlier Obeya can be gone back to. It is made by SQLite and
//! checked before the change is made, lies beside the shared file for 30
//! days, and holds nothing that a person cleared or no longer shares since.

use std::collections::BTreeSet;

use obeya_port::store::Kept;
use rusqlite::{OpenFlags, params};

use crate::*;

/// How long the copy is kept, in milliseconds.
const KEPT_MS: i64 = 30 * 86_400_000;

/// The schema version the copy is from before.
const RAISED_TO: i64 = 2;

/// What may stand beside a database: SQLite's own files.
const BESIDE: [&str; 3] = ["-journal", "-wal", "-shm"];

/// What a start did with the copy.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Note {
    /// A copy was made at this start, and is kept until this time, in
    /// milliseconds.
    Made { until: i64 },
    /// The copy's time was over, and it is gone.
    Removed,
    /// The copy, or the start of one, could not be removed or cleared: why.
    Left(StoreFail),
    /// So many files that a person gave up for another hold a chat or a
    /// command all the same. Nobody meets it, and nothing removes it.
    Held(usize),
    /// So many files do not say whose they are in a way that goes with the
    /// store, and stay shut.
    Shut(usize),
}

/// The two times by which a copy was too old, in milliseconds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Went {
    pub made: i64,
    pub now: i64,
}

/// The day of a time in milliseconds.
pub(crate) fn day(ms: i64) -> String {
    let at = obeya_core::bridge::rfc3339(ms);
    at.split('T').next().unwrap_or(&at).to_owned()
}

/// The copy's name, as the log says it.
const NAME: &str = "obeya.db.before-2";

impl std::fmt::Display for Note {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Note::Made { until } => write!(
                f,
                "the store as it was before this start is kept as {NAME} until {}",
                day(*until)
            ),
            Note::Removed => write!(f, "the copy {NAME} has reached its day and is removed"),
            Note::Left(why) => write!(
                f,
                "the copy {NAME} was not reached, and something that is gone from the store may \
                 still be in it: {why}"
            ),
            Note::Held(n) => write!(
                f,
                "{n} of the files that were given up for another hold a chat or a command, which \
                 nobody meets"
            ),
            Note::Shut(n) => write!(
                f,
                "{n} of the persons' files do not open by themselves, as what they say of whose \
                 they are does not read, or does not go with the store or with another file: \
                 nothing is lost, they wait for whoever runs Obeya"
            ),
        }
    }
}

impl std::fmt::Display for Went {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "the copy {NAME}, made on {}, is removed: this machine's clock shows {}",
            day(self.made),
            day(self.now)
        )
    }
}

/// The copy, by its place.
pub(crate) struct Copy {
    live: PathBuf,
    path: PathBuf,
    last: Mutex<Last>,
    /// Whether somebody looks through the copy, or removes it, beside the
    /// common lock.
    is_looked: AtomicBool,
    /// Told when that one has ended, for who waits with `last`.
    ended: Condvar,
    /// What became of the copy on its day, for the log.
    to_log: Mutex<Vec<String>>,
    /// How often it was gone through.
    #[cfg(test)]
    looks: std::sync::atomic::AtomicUsize,
    /// A look has compared a piece and holds nothing.
    #[cfg(test)]
    compared: Pause,
    /// The copy's file is removed on its day, and nothing says so yet.
    #[cfg(test)]
    ending: Pause,
    /// How long a press waits for a look, when not `LOOK_WAIT`.
    #[cfg(test)]
    waits: Mutex<Option<Duration>>,
}

/// How long the copy is not gone through again after that failed, in
/// milliseconds.
const AGAIN_MS: i64 = 60_000;

/// What going through the copy left in it that is gone from the shared file.
#[derive(Debug, PartialEq, Eq)]
enum Left {
    Nothing,
    /// Rows of the files with these keys.
    Of(BTreeSet<String>),
    /// It could not be read, so it may be anybody's.
    Unknown,
}

impl Left {
    /// Rows of the files with these keys are left in it too.
    fn adds(&mut self, keys: BTreeSet<String>) {
        match self {
            Left::Of(whose) => whose.extend(keys),
            Left::Nothing if !keys.is_empty() => *self = Left::Of(keys),
            Left::Nothing | Left::Unknown => {}
        }
    }

    fn is_of(&self, key: &str) -> bool {
        match self {
            Left::Nothing => false,
            Left::Of(whose) => whose.contains(key),
            Left::Unknown => true,
        }
    }
}

/// The last time the copy was gone through, and what it left. Before the
/// first time nothing is known.
struct Last {
    left: Left,
    /// The files whose rows went from the shared one since the last look
    /// began: it may have passed them, so one more is due at once.
    since: BTreeSet<String>,
    at: i64,
    /// The copy as that time left it.
    was: Option<Seen>,
    /// When the copy was made, None when there is none.
    made: Option<i64>,
    /// The last time its removal was begun, and whether the log says that it
    /// could not be removed.
    tried: i64,
    is_said: bool,
}

/// What is due at the copy: its removal, a look through it, or the look once
/// the removal has failed.
struct Due {
    goes: bool,
    looks: bool,
}

/// What tells without a look inside that a file is as it was: its number,
/// rights, length, and the time of its last change of any kind.
type Seen = (u64, u32, u64, i64, i64);

/// What the shared file and the copy have in common and a person can take
/// back: the watch rows as (key, factory, issue, chat id), and the shared
/// commands as (factory, name, whose, text).
struct Rows {
    watch: BTreeSet<(String, String, i64, String)>,
    commands: BTreeSet<(String, String, String, String)>,
}

impl Rows {
    /// The rows of a file whose commands go by the column `whose`: the key
    /// in the shared file, the login in the copy.
    fn of(db: &Connection, whose: &str) -> rusqlite::Result<Rows> {
        Ok(Rows {
            watch: db
                .prepare("SELECT key, factory, issue, cid FROM watch")?
                .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))?
                .collect::<rusqlite::Result<_>>()?,
            commands: db
                .prepare(&format!(
                    "SELECT factory, name, {whose}, text FROM commands"
                ))?
                .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))?
                .collect::<rusqlite::Result<_>>()?,
        })
    }

    /// The rows of the copy that the shared file, `live`, no longer has.
    fn gone(copy: &Connection, live: &Rows) -> rusqlite::Result<Rows> {
        let mut rows = Rows::of(copy, "by")?;
        rows.watch.retain(|row| !live.watch.contains(row));
        rows.commands.retain(|(factory, name, by, text)| {
            let row = (factory.clone(), name.clone(), key_of(by), text.clone());
            !live.commands.contains(&row)
        });
        Ok(rows)
    }
}

impl Rows {
    /// Takes them out of the copy.
    fn taken_out(&self, copy: &Connection) -> rusqlite::Result<usize> {
        let mut n = 0;
        for (key, factory, issue, cid) in &self.watch {
            n += copy.execute(
                "DELETE FROM watch WHERE key = ?1 AND factory = ?2 AND issue = ?3 AND cid = ?4",
                params![key, factory, issue, cid],
            )?;
        }
        for (factory, name, by, _) in &self.commands {
            n += copy.execute(
                "DELETE FROM commands WHERE factory = ?1 AND name = ?2 AND by = ?3",
                [factory, name, by],
            )?;
        }
        Ok(n)
    }

    /// The next rows of the copy after `last`, `PIECE` of each table at most.
    fn after(copy: &Connection, last: &After) -> rusqlite::Result<Rows> {
        let (key, factory, issue, cid) = &last.watch;
        let watch = copy
            .prepare_cached(
                "SELECT key, factory, issue, cid FROM watch
                 WHERE (key, factory, issue, cid) > (?1, ?2, ?3, ?4)
                 ORDER BY key, factory, issue, cid LIMIT ?5",
            )?
            .query_map(params![key, factory, issue, cid, PIECE], |r| {
                Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?))
            })?
            .collect::<rusqlite::Result<_>>()?;
        let (factory, name, by) = &last.commands;
        let commands = copy
            .prepare_cached(
                "SELECT factory, name, by, text FROM commands
                 WHERE (factory, name, by) > (?1, ?2, ?3)
                 ORDER BY factory, name, by LIMIT ?4",
            )?
            .query_map(params![factory, name, by, PIECE], |r| {
                Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?))
            })?
            .collect::<rusqlite::Result<_>>()?;
        Ok(Rows { watch, commands })
    }

    /// Leaves those that the shared file `live` does not have.
    fn not_in(&mut self, live: &Connection) -> rusqlite::Result<()> {
        let mut q = live.prepare_cached(
            "SELECT 1 FROM watch WHERE key = ?1 AND factory = ?2 AND issue = ?3 AND cid = ?4",
        )?;
        let mut gone = BTreeSet::new();
        for row in std::mem::take(&mut self.watch) {
            if !q.exists(params![row.0, row.1, row.2, row.3])? {
                gone.insert(row);
            }
        }
        self.watch = gone;
        let mut q = live.prepare_cached(
            "SELECT 1 FROM commands WHERE factory = ?1 AND name = ?2 AND key = ?3 AND text = ?4",
        )?;
        let mut gone = BTreeSet::new();
        for row in std::mem::take(&mut self.commands) {
            if !q.exists([&row.0, &row.1, &key_of(&row.2), &row.3])? {
                gone.insert(row);
            }
        }
        self.commands = gone;
        Ok(())
    }

    fn is_empty(&self) -> bool {
        self.watch.is_empty() && self.commands.is_empty()
    }

    /// The keys of whose they are, for the rows of the copy.
    fn whose(&self) -> BTreeSet<String> {
        let watch = self.watch.iter().map(|(key, ..)| key.clone());
        let commands = self.commands.iter().map(|(_, _, by, _)| key_of(by));
        watch.chain(commands).collect()
    }
}

/// How many rows of a table a look compares in one hold of the common lock.
const PIECE: i64 = 200;

/// How long the press that finds a look due waits for it.
const LOOK_WAIT: Duration = Duration::from_secs(5);

/// The one that looks through the copy or removes it, until it ends in any
/// way.
struct Looking(Arc<Copy>);

impl Drop for Looking {
    fn drop(&mut self) {
        let _last = self.0.last();
        self.0.is_looked.store(false, Ordering::SeqCst);
        self.0.ended.notify_all();
    }
}

/// How far a look has come in the copy's two tables, by their keys.
struct After {
    watch: (String, String, i64, String),
    commands: (String, String, String),
}

impl After {
    /// Moves on past `rows`. False when there was none.
    fn moves(&mut self, rows: &Rows) -> bool {
        if let Some(row) = rows.watch.last() {
            self.watch.clone_from(row);
        }
        if let Some((factory, name, by, _)) = rows.commands.last() {
            self.commands = (factory.clone(), name.clone(), by.clone());
        }
        !rows.is_empty()
    }
}

/// Sets `copy` so that what goes from it is readable nowhere.
fn to_clear(copy: &Connection) -> rusqlite::Result<()> {
    // No log beside it: what goes would stay readable there.
    copy.pragma_update(None, "journal_mode", "DELETE")?;
    copy.pragma_update(None, "secure_delete", "ON")?;
    copy.pragma_update(None, "temp_store", "MEMORY")
}

/// Takes the chat that a command was made in out of the copy.
fn no_chats(copy: &Connection) -> rusqlite::Result<usize> {
    copy.execute("UPDATE commands SET cid = NULL WHERE cid IS NOT NULL", [])
}

/// Why no copy could be made, as the start says it.
fn no_copy(why: impl std::fmt::Display) -> OpenError {
    OpenError {
        newer: false,
        why: format!(
            "no copy of the store could be made or opened: {why}; nothing was changed and Obeya does not start"
        ),
        fail: StoreFail::Unwritable,
    }
}

/// Every row of every table, in order, so two files compare.
fn everything(db: &Connection) -> rusqlite::Result<Vec<(String, Vec<String>)>> {
    let mut out = Vec::new();
    let tables: Vec<String> = db
        .prepare("SELECT name FROM sqlite_master WHERE type = 'table'")?
        .query_map([], |r| r.get(0))?
        .collect::<rusqlite::Result<_>>()?;
    for table in tables {
        let mut s = db.prepare(&format!("SELECT * FROM \"{table}\""))?;
        let width = s.column_count();
        let mut rows = s.query([])?;
        while let Some(r) = rows.next()? {
            let row = (0..width).map(|c| Ok(format!("{:?}", r.get_ref(c)?)));
            out.push((table.clone(), row.collect::<rusqlite::Result<_>>()?));
        }
    }
    out.sort();
    Ok(out)
}

/// SQLite's own check of a file.
fn check(db: &Connection) -> Result<(), String> {
    match db.query_row("PRAGMA integrity_check", [], |r| r.get::<_, String>(0)) {
        Ok(said) if said == "ok" => Ok(()),
        Ok(_) => Err("it is damaged".to_owned()),
        Err(e) => Err(e.to_string()),
    }
}

/// The path with `end` after its whole name.
fn with_end(path: &Path, end: &str) -> PathBuf {
    let mut name = path.as_os_str().to_owned();
    name.push(end);
    PathBuf::from(name)
}

/// Removes a file; one that is not there is removed.
fn removed(path: &Path) -> std::io::Result<()> {
    match std::fs::remove_file(path) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e),
        _ => Ok(()),
    }
}

/// Removes a database and what stands beside it, the database last, so a
/// removal that was cut is found again.
fn removed_whole(path: &Path) -> std::io::Result<()> {
    for end in BESIDE {
        removed(&with_end(path, end))?;
    }
    removed(path)
}

impl Copy {
    /// The copy that lies beside the shared file `live`.
    pub(crate) fn beside(live: &Path) -> Copy {
        Copy {
            live: live.to_owned(),
            path: with_end(live, &format!(".before-{RAISED_TO}")),
            last: Mutex::new(Last {
                left: Left::Unknown,
                since: BTreeSet::new(),
                at: i64::MIN,
                was: None,
                made: None,
                tried: i64::MIN,
                is_said: false,
            }),
            is_looked: AtomicBool::new(false),
            ended: Condvar::new(),
            to_log: Mutex::default(),
            #[cfg(test)]
            looks: Default::default(),
            #[cfg(test)]
            compared: Pause::default(),
            #[cfg(test)]
            ending: Pause::default(),
            #[cfg(test)]
            waits: Mutex::default(),
        }
    }

    /// Refuses a start that finds the copy and no shared file, or an empty
    /// one: as it is halfway back to an earlier Obeya. A new shared file
    /// would have none of the copy's rows, and the copy would lose them all.
    /// A copy that may not be looked at counts as not there: the folder is
    /// Obeya's own, so only a hand can have taken its rights away.
    pub(crate) fn is_not_alone(&self) -> Result<(), OpenError> {
        let is_there = std::fs::metadata(&self.live).is_ok_and(|live| live.len() > 0);
        if is_there || !self.path.exists() {
            return Ok(());
        }
        Err(OpenError {
            newer: false,
            why: format!(
                "{live} is missing or empty and its copy {copy} is there: put {live} back to go on with this Obeya, or move {copy} to {live} and start the earlier Obeya; nothing was changed and Obeya does not start",
                live = self.live.display(),
                copy = self.path.display(),
            ),
            fail: StoreFail::Unreadable,
        })
    }

    /// The name a copy has while it is made. It is never read as the copy.
    fn unfinished(&self) -> PathBuf {
        with_end(&self.path, ".new")
    }

    fn sync_folder(&self) -> std::io::Result<()> {
        match self.path.parent() {
            Some(folder) => std::fs::File::open(folder)?.sync_all(),
            None => Ok(()),
        }
    }

    /// Makes the copy of the shared file at the version `have`, before it is
    /// raised in `raising`, a transaction that keeps every other writer out,
    /// and notes there that it was made `now`. A store with nothing in it
    /// yet needs none. A file from `RAISED_TO` on is never copied.
    ///
    /// The shared file at an older version is the newer truth than any copy
    /// from before: an earlier Obeya may have written to it since. So a copy
    /// that is there is replaced, in one rename, by one that is whole; when
    /// none can be made it stays as it was.
    pub(crate) fn make(
        &self,
        raising: &Connection,
        have: i64,
        now: i64,
    ) -> Result<Option<Note>, OpenError> {
        if have >= RAISED_TO {
            return Ok(None);
        }
        let is_there = raising
            .prepare("SELECT 1 FROM sqlite_master")
            .and_then(|mut s| s.exists([]))
            .map_err(no_copy)?;
        if !is_there {
            return Ok(None);
        }
        let made = self.made(have);
        if made.is_err() {
            let _ = removed_whole(&self.unfinished());
        }
        made.map_err(no_copy)?;
        raising
            .execute_batch("CREATE TABLE IF NOT EXISTS copied (at INTEGER NOT NULL);")
            .and_then(|()| raising.execute("INSERT INTO copied (at) VALUES (?1)", [now]))
            .map_err(no_copy)?;
        Ok(Some(Note::Made {
            until: now.saturating_add(KEPT_MS),
        }))
    }

    fn made(&self, have: i64) -> Result<(), String> {
        let io = |e: std::io::Error| e.to_string();
        let sql = |e: rusqlite::Error| e.to_string();
        // SQLite makes a copy outside a transaction alone, so on a
        // connection of its own.
        let live = Connection::open_with_flags(&self.live, OpenFlags::SQLITE_OPEN_READ_WRITE)
            .map_err(sql)?;
        live.busy_timeout(Duration::from_secs(5)).map_err(sql)?;
        check(&live)?;
        let new = self.unfinished();
        removed_whole(&new).map_err(io)?;
        // Made before SQLite writes a byte, so its rights are never wider.
        std::fs::OpenOptions::new()
            .create_new(true)
            .write(true)
            .mode(0o600)
            .open(&new)
            .map_err(io)?;
        #[cfg(test)]
        tests::reach(tests::Stop::HalfWritten, &new)?;
        let place = new.to_str().ok_or("the state folder's name is not text")?;
        live.execute("VACUUM INTO ?1", [place]).map_err(sql)?;
        #[cfg(test)]
        tests::reach(tests::Stop::Written, &new)?;
        {
            let copy =
                Connection::open_with_flags(&new, OpenFlags::SQLITE_OPEN_READ_ONLY).map_err(sql)?;
            check(&copy)?;
            let at: i64 = copy
                .query_row("PRAGMA user_version", [], |r| r.get(0))
                .map_err(sql)?;
            if at != have || everything(&copy).map_err(sql)? != everything(&live).map_err(sql)? {
                return Err("it is not what the store holds".to_owned());
            }
        }
        std::fs::File::open(&new)
            .and_then(|f| f.sync_all())
            .map_err(io)?;
        #[cfg(test)]
        tests::reach(tests::Stop::BeforeRename, &new)?;
        self.settle_old().map_err(io)?;
        std::fs::rename(&new, &self.path).map_err(io)?;
        #[cfg(test)]
        tests::reach(tests::Stop::AfterRename, &new)?;
        self.sync_folder().map_err(io)?;
        #[cfg(test)]
        tests::reach(tests::Stop::BeforeRaise, &new)?;
        Ok(())
    }

    /// Leaves nothing beside a copy that is to be replaced, which SQLite
    /// would read into the new one. SQLite ends a change that was cut
    /// itself, so until the rename the old copy is whole.
    fn settle_old(&self) -> std::io::Result<()> {
        if let Ok(Some(old)) = self.open(OpenFlags::SQLITE_OPEN_READ_WRITE) {
            let _ = check(&old);
        }
        for end in BESIDE {
            removed(&with_end(&self.path, end))?;
        }
        Ok(())
    }

    /// What a start does with the copy, once the shared file `live` is at
    /// its schema: it removes what is left of one that was not finished and
    /// a copy whose time is over, and takes out of another what is gone from
    /// the shared file. It never makes one.
    pub(crate) fn at_start(&self, live: &Connection, now: i64) -> Result<Vec<Note>, OpenError> {
        let mut notes = Vec::new();
        if removed_whole(&self.unfinished()).is_err() {
            notes.push(Note::Left(StoreFail::Unwritable));
        }
        if !self.path.exists() {
            self.last().left = Left::Nothing;
            live.execute("DELETE FROM copied", [])?;
            return Ok(notes);
        }
        let at = match self.at(live)? {
            Some(at) => at,
            // Put there by somebody: its time counts from now.
            None => {
                live.execute("INSERT INTO copied (at) VALUES (?1)", [now])?;
                now
            }
        };
        self.last().made = Some(at);
        if now.saturating_sub(at) < KEPT_MS {
            if let Err(e) = self.bring_down(live, now) {
                notes.push(Note::Left(e));
            }
            return Ok(notes);
        }
        if removed_whole(&self.path)
            .and_then(|()| self.sync_folder())
            .is_err()
        {
            notes.push(Note::Left(StoreFail::Unwritable));
            self.last().is_said = true;
            return Ok(notes);
        }
        live.execute("DELETE FROM copied", [])?;
        let mut last = self.last();
        (last.left, last.made) = (Left::Nothing, None);
        notes.push(Note::Removed);
        Ok(notes)
    }

    /// When the copy was made. The file's own time is no answer: a clearing
    /// writes the copy too.
    pub(crate) fn at(&self, live: &Connection) -> rusqlite::Result<Option<i64>> {
        live.query_row("SELECT MAX(at) FROM copied", [], |r| r.get(0))
    }

    /// The copy, opened as `flags` say, or None when there is none.
    fn open(&self, flags: OpenFlags) -> Result<Option<Connection>, StoreFail> {
        match std::fs::symlink_metadata(&self.path) {
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
            Err(_) => return Err(StoreFail::Unreadable),
            Ok(_) => {}
        }
        let of = |e: rusqlite::Error| StoreFail::of(&e);
        let db = Connection::open_with_flags(&self.path, flags).map_err(of)?;
        db.busy_timeout(Duration::from_secs(5)).map_err(of)?;
        Ok(Some(db))
    }

    /// Takes out of the copy, free pages included, every watch row and every
    /// shared command that the shared file `live` no longer has, and the
    /// chat a command was made in. What an earlier call could not take goes
    /// with it, and what this one cannot is known from here on (`Last`). Only
    /// a start does this, as it takes one hold of the shared file.
    fn bring_down(&self, live: &Connection, now: i64) -> Result<(), StoreFail> {
        #[cfg(test)]
        self.looks.fetch_add(1, Ordering::SeqCst);
        let mut left = Left::Unknown;
        let done = self.brought_down(live, &mut left);
        if done.is_ok() {
            left = Left::Nothing;
        }
        let was = self.seen();
        let mut last = self.last();
        (last.left, last.at, last.was) = (left, now, was);
        done
    }

    /// Rows of the file `key` went from the shared file just now, and are in
    /// the copy until a look has taken them out. Said with the shared file held, in
    /// one step with the removal, so that nobody hears otherwise between.
    pub(crate) fn has_more_of(&self, key: &str) {
        let mut last = self.last();
        if last.made.is_none() {
            return;
        }
        last.since.insert(key.to_owned());
        last.left.adds(BTreeSet::from([key.to_owned()]));
    }

    fn seen(&self) -> Option<Seen> {
        let m = std::fs::symlink_metadata(&self.path).ok()?;
        Some((m.ino(), m.mode(), m.len(), m.ctime(), m.ctime_nsec()))
    }

    fn last(&self) -> MutexGuard<'_, Last> {
        self.last.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn brought_down(&self, live: &Connection, left: &mut Left) -> Result<(), StoreFail> {
        // SQLite reads one that may not be written, too: then it is known at
        // least whose rows are left in it.
        let Some(mut copy) = self.open(OpenFlags::SQLITE_OPEN_READ_WRITE)? else {
            return Ok(());
        };
        let have = Rows::of(live, "key").map_err(|e| StoreFail::of(&e))?;
        let gone = Rows::gone(&copy, &have).map_err(|e| StoreFail::of(&e))?;
        *left = Left::Of(gone.whose());
        let down = |copy: &mut Connection| {
            to_clear(copy)?;
            let tx = copy.transaction_with_behavior(TransactionBehavior::Immediate)?;
            let n = no_chats(&tx)? + gone.taken_out(&tx)?;
            tx.commit()?;
            if n > 0 || has_free_pages(copy)? {
                copy.execute_batch("VACUUM")?;
            }
            Ok(())
        };
        down(&mut copy).map_err(|e: rusqlite::Error| StoreFail::of_write(&e))
    }

    /// Whether something of the person with `key` is kept in the copy that is
    /// gone from the shared file `live`, or may be, and until when. The copy tells a
    /// command by its login, whose key is the one its person's file had then
    /// and has still.
    ///
    /// The answer is what is known. Whatever goes from the shared file is
    /// noted in one step with that ([`Copy::has_more_of`]), so nothing is
    /// left that is not known, and a look is due at once. Where something is
    /// left after a look, the next is due after `AGAIN_MS` for the whole
    /// program, or when somebody has changed the copy since, as who gives it
    /// its rights back does. The one who finds a look due waits for it, and
    /// so does who has just taken something out (`has_gone`), whoever began
    /// it: for `LOOK_WAIT` at most, and nobody else does. Past that it goes
    /// on, and they hear what was known before. Once
    /// the copy's day has come it is removed there instead, and looked
    /// through only where it cannot be. This is called with the shared file
    /// not held.
    pub(crate) fn left_of(
        self: &Arc<Copy>,
        live: &Arc<Mutex<Connection>>,
        key: &str,
        now: i64,
        has_gone: bool,
    ) -> Result<Option<Kept>, StoreFail> {
        let until = Instant::now() + self.look_wait();
        let time = || until.saturating_duration_since(Instant::now());
        loop {
            if let Some((one, due)) = self.begins(now, true) {
                let live = Arc::clone(live);
                let (ended, end) = std::sync::mpsc::channel::<()>();
                let looks = move || {
                    // Dropped when the look ends, or dies, after its place.
                    let _ended = ended;
                    let one = one;
                    one.0.goes_on(&live, now, &due);
                };
                // Where there is no thread to be had, a later one looks.
                if std::thread::Builder::new().spawn(looks).is_err() {
                    break;
                }
                let _ = end.recv_timeout(time());
            }
            let last = self.last();
            let is_looked = self.is_looked.load(Ordering::SeqCst);
            let is_to_come = is_looked || last.since.contains(key);
            if !(has_gone && last.left.is_of(key) && is_to_come) || time().is_zero() {
                break;
            }
            if is_looked {
                drop(self.ended.wait_timeout(last, time()));
            }
        }
        // What is known is read with the shared file held, as it is written:
        // so nobody hears of what has just gone from there that it is
        // nowhere.
        let live = lock(live);
        if !self.last().left.is_of(key) {
            return Ok(None);
        }
        let until = self.until(&live)?;
        Ok(Some(Kept {
            until: (until > now).then_some(until),
        }))
    }

    fn look_wait(&self) -> Duration {
        #[cfg(test)]
        if let Some(wait) = *self.waits.lock().unwrap() {
            return wait;
        }
        LOOK_WAIT
    }

    /// The place of the one that removes the copy or looks through it, and
    /// which, if one is due and nobody is at either. A look is due only for
    /// who `asks`. Whatever becomes of it, the next is due after `AGAIN_MS`,
    /// or once more goes from the shared file.
    fn begins(self: &Arc<Copy>, now: i64, asks: bool) -> Option<(Looking, Due)> {
        let mut last = self.last();
        let was = self.seen();
        // A clock that went back is no reason to wait longer.
        let is_long_ago = |at: i64| !(0..AGAIN_MS).contains(&now.saturating_sub(at));
        let is_over = last
            .made
            .is_some_and(|at| now.saturating_sub(at) >= KEPT_MS);
        let due = Due {
            goes: is_over && is_long_ago(last.tried),
            looks: asks
                && last.left != Left::Nothing
                && (!last.since.is_empty() || last.was != was || is_long_ago(last.at)),
        };
        if !(due.goes || due.looks) || self.is_looked.swap(true, Ordering::SeqCst) {
            return None;
        }
        if due.goes {
            last.tried = now;
        }
        if due.looks {
            (last.at, last.was) = (now, was);
        }
        Some((Looking(Arc::clone(self)), due))
    }

    /// Does what is `due`. What went from the shared file during a look is
    /// taken out by one more, however much it was.
    fn goes_on(&self, live: &Mutex<Connection>, now: i64, due: &Due) {
        if (due.goes && self.goes(live, now)) || !due.looks {
            return;
        }
        loop {
            self.look(live, now);
            if self.last().since.is_empty() {
                break;
            }
        }
    }

    /// Removes the copy if its day has come and nobody is at it, and waits
    /// for that. This is called with the shared file `live` not held.
    pub(crate) fn days_pass(self: &Arc<Copy>, live: &Mutex<Connection>, now: i64) {
        if let Some((one, due)) = self.begins(now, false) {
            one.0.goes_on(live, now, &due);
        }
    }

    /// Removes the copy, whose day has come, and says so to the log. Where it
    /// cannot the log says that once, and the answer is false.
    fn goes(&self, live: &Mutex<Connection>, now: i64) -> bool {
        let done = self.gone(live);
        let line = match done {
            Ok(made) => Some(Went { made, now }.to_string()),
            Err(why) => {
                let is_said = std::mem::replace(&mut self.last().is_said, true);
                (!is_said).then(|| Note::Left(why).to_string())
            }
        };
        self.log().extend(line);
        done.is_ok()
    }

    /// Removes the copy and what the shared file `live` notes of it: when it
    /// was made. A stop on the way leaves that note, and the next start goes
    /// on.
    ///
    /// The file goes with the shared one held, and nobody looks through it
    /// then, as `Looking` is one at a time. It is kept open meanwhile, so its
    /// room, which takes time to give back, is
    /// given back once nobody waits.
    fn gone(&self, live: &Mutex<Connection>) -> Result<i64, StoreFail> {
        let is_open = std::fs::File::open(&self.path);
        let removed = {
            let _live = lock(live);
            removed_whole(&self.path)
        };
        drop(is_open);
        #[cfg(test)]
        self.ending.reach();
        removed
            .and_then(|()| self.sync_folder())
            .map_err(|_| StoreFail::Unwritable)?;
        let db = lock(live);
        db.execute("DELETE FROM copied", [])
            .map_err(|e| StoreFail::of_write(&e))?;
        let mut last = self.last();
        last.since.clear();
        last.left = Left::Nothing;
        last.made.take().ok_or(StoreFail::Unreadable)
    }

    fn log(&self) -> MutexGuard<'_, Vec<String>> {
        self.to_log.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// What is to be said to the log since this was last asked.
    pub(crate) fn to_log(&self) -> Vec<String> {
        std::mem::take(&mut self.log())
    }

    /// Goes through the copy as [`Copy::bring_down`] does, with the shared
    /// file held for the few rows of one piece at a time. Whose rows went
    /// from there meanwhile are said to be left, as they may have been passed.
    fn look(&self, live: &Mutex<Connection>, now: i64) {
        #[cfg(test)]
        self.looks.fetch_add(1, Ordering::SeqCst);
        self.last().since.clear();
        let mut left = self.looked(live).unwrap_or(Left::Unknown);
        let was = self.seen();
        let mut last = self.last();
        left.adds(last.since.clone());
        (last.left, last.at, last.was) = (left, now, was);
    }

    /// What is left in the copy after all was taken out of it that can be.
    /// Fails where it cannot be read to its end.
    ///
    /// A row that comes back into the shared file once it was found gone is
    /// taken out all the same: it had gone, and the copy takes no new ones.
    fn looked(&self, live: &Mutex<Connection>) -> Result<Left, StoreFail> {
        let Some(mut copy) = self.open(OpenFlags::SQLITE_OPEN_READ_WRITE)? else {
            return Ok(Left::Nothing);
        };
        let of = |e: rusqlite::Error| StoreFail::of(&e);
        let mut n = 0;
        let mut is_clear = match to_clear(&copy).and_then(|()| no_chats(&copy)) {
            Ok(some) => {
                n += some;
                true
            }
            Err(_) => false,
        };
        let mut whose = BTreeSet::new();
        let mut after = After {
            watch: (String::new(), String::new(), i64::MIN, String::new()),
            commands: Default::default(),
        };
        loop {
            let mut rows = Rows::after(&copy, &after).map_err(of)?;
            if !after.moves(&rows) {
                break;
            }
            rows.not_in(&lock(live)).map_err(of)?;
            #[cfg(test)]
            self.compared.reach();
            if rows.is_empty() {
                continue;
            }
            let taken = |copy: &mut Connection| {
                let tx = copy.transaction_with_behavior(TransactionBehavior::Immediate)?;
                let n = rows.taken_out(&tx)?;
                tx.commit().map(|()| n)
            };
            // Where one piece does not go the rest is only read, to know
            // whose is left.
            match is_clear.then(|| taken(&mut copy)) {
                Some(Ok(some)) => n += some,
                _ => {
                    is_clear = false;
                    whose.append(&mut rows.whose());
                }
            }
        }
        if is_clear && (n > 0 || has_free_pages(&copy).map_err(of)?) {
            is_clear = copy.execute_batch("VACUUM").is_ok();
        }
        Ok(if is_clear {
            Left::Nothing
        } else {
            Left::Of(whose)
        })
    }

    /// Until when the copy is kept.
    fn until(&self, live: &Connection) -> Result<i64, StoreFail> {
        let at = self.at(live).map_err(|e| StoreFail::of(&e))?;
        let at = at.ok_or(StoreFail::Unreadable)?;
        Ok(at.saturating_add(KEPT_MS))
    }

    /// Until when the copy is kept, when it holds, or may hold, what is gone
    /// from the shared file `live`.
    pub(crate) fn left(&self, live: &Connection) -> Result<Option<i64>, StoreFail> {
        let of = |e: rusqlite::Error| StoreFail::of(&e);
        let copy = match self.open(OpenFlags::SQLITE_OPEN_READ_ONLY) {
            Ok(None) => return Ok(None),
            Ok(copy) => copy,
            Err(_) => None,
        };
        if let Some(copy) = copy {
            let have = Rows::of(live, "key").map_err(of)?;
            let gone = Rows::gone(&copy, &have);
            if gone.is_ok_and(|g| g.watch.is_empty() && g.commands.is_empty())
                && has_free_pages(&copy).is_ok_and(|has| !has)
            {
                return Ok(None);
            }
        }
        self.until(live).map(Some)
    }
}

/// Whether a file has pages that hold no row any more.
fn has_free_pages(db: &Connection) -> rusqlite::Result<bool> {
    db.query_row("PRAGMA freelist_count", [], |r| r.get::<_, i64>(0))
        .map(|n| n > 0)
}

#[cfg(test)]
pub(crate) mod tests;
