//! What whoever runs Obeya may do by hand while it is stopped: see the older
//! files that no sign-in opened, and give one to an account. The look reads
//! alone. Whether a file may be given is asked of what it saw, and the giving
//! is a sign-in's own (`handed_over`).

use std::fs::File;

use rusqlite::{OpenFlags, config::DbConfig, params};

use super::*;

/// What was opened by hand: the file, for whom and when, and whether the log
/// said so. It is no step of the shared file's schema, as `waiting` is none.
/// A row is there before the file is touched, so it counts only once `people`
/// says the same (`DONE`).
const BY_HAND: &str = "CREATE TABLE IF NOT EXISTS by_hand (key TEXT PRIMARY KEY,
  login TEXT NOT NULL, host TEXT NOT NULL, account TEXT NOT NULL, at INTEGER NOT NULL,
  said INTEGER NOT NULL DEFAULT 0) WITHOUT ROWID";

const DONE: &str = "FROM by_hand h JOIN people p
  ON p.key = h.key AND p.host = h.host AND p.account = h.account";

/// Why nothing was opened. Nothing is changed by any of them but `Failed`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum No {
    NoFolder(String),
    /// The folder is another user's than the one that runs this.
    NotTheOwner,
    Runs,
    /// This Obeya has not brought the store to its own version yet.
    NotYet,
    Newer,
    Unreadable(String),
    NoFile,
    Empty,
    /// It was given up for another file of the same person's.
    GivenUp,
    Unclear,
    /// This other file does not say clearly whose it is.
    OtherUnclear(String),
    Anothers(Account),
    Already,
    Two,
    HasOwn,
    /// The account was made on a later day than this, the file's first.
    MadeLater(String),
    /// The opening began and did not come to its end.
    Failed(String),
}

/// A person's file as the look found it, without a word of what is in it.
#[derive(Clone, Debug)]
pub struct Older {
    pub key: String,
    /// The login it goes by, None where the store does not know it.
    pub login: Option<String>,
    pub chats: i64,
    pub commands: i64,
    /// The times of its first and its last line, in milliseconds.
    pub lines: Option<(i64, i64)>,
    /// The time of the oldest thing in it.
    pub oldest: Option<i64>,
    /// The account that has it.
    pub owner: Option<Account>,
    /// The account that it names itself.
    pub names: Option<Account>,
    pub is_unclear: bool,
    pub is_given_up: bool,
    /// An earlier Obeya may have opened it for others after it was taken over.
    pub waits: bool,
    pub is_empty: bool,
}

/// An account that has a file.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Here {
    pub account: Account,
    /// The login it goes by here, and the one it was first met under.
    pub login: String,
    pub met: Option<String>,
}

/// The state folder of an Obeya that is stopped, and stays so while this is
/// held.
pub struct Stopped {
    root: PathBuf,
    shared: Connection,
    pub files: Vec<Older>,
    /// Each account that has a file.
    pub accounts: Vec<Here>,
    /// What was opened by hand: the login of the file, the account and when.
    pub opened: Vec<(String, Account, i64)>,
    /// Since when the files wait that do, where that is still known.
    pub waits_since: Option<i64>,
    /// The folder, locked for this alone.
    alone: File,
}

/// The state folder, held for an Obeya that serves until this is dropped or
/// the process ends in any way: the lock is the system's and leaves nothing
/// behind. Others may serve beside it. None while a file is opened by hand.
pub fn serves(root: &Path) -> Result<Option<File>, OpenError> {
    dir(root)?;
    let folder = File::open(root).map_err(|e| format!("{}: {e}", root.display()))?;
    match folder.try_lock_shared() {
        Err(TryLockError::WouldBlock) => return Ok(None),
        // No start is lost by it: a folder that takes no lock takes none from
        // `Stopped::look` either, which then opens nothing.
        Err(TryLockError::Error(e)) => eprintln!(
            "tehas-obeya: {} takes no lock, so no older chats can be opened by hand: {e}",
            root.display()
        ),
        Ok(()) => {}
    }
    Ok(Some(folder))
}

/// The database at `path`, to be read as it is, with no byte changed in it or
/// beside it. What a stop left in its log is read too.
fn seen(path: &Path) -> rusqlite::Result<Connection> {
    let has_log = std::fs::metadata(path.with_extension("db-wal")).is_ok_and(|m| m.len() > 0);
    if !has_log {
        let name = path.as_os_str().as_encoded_bytes().iter();
        let name: String = name.map(|b| format!("%{b:02x}")).collect();
        let flags = OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_URI;
        return Connection::open_with_flags(format!("file:{name}?immutable=1"), flags);
    }
    let db = Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_WRITE)?;
    // Held alone, SQLite keeps the log's index in its own memory, and with
    // this setting it leaves the log as it is when it closes the file.
    db.set_db_config(DbConfig::SQLITE_DBCONFIG_NO_CKPT_ON_CLOSE, true)?;
    db.pragma_update(None, "locking_mode", "EXCLUSIVE")?;
    db.pragma_update(None, "query_only", "ON")?;
    Ok(db)
}

/// [`seen`], refused where it is not at the version `want`.
fn seen_at(path: &Path, want: i64) -> Result<Connection, No> {
    let db = seen(path).map_err(|e| unreadable(path, e))?;
    let have = db.query_row("PRAGMA user_version", [], |r| r.get::<_, i64>(0));
    match have.map_err(|e| unreadable(path, e))? {
        have if have > want => Err(No::Newer),
        have if have < want => Err(No::NotYet),
        _ => Ok(db),
    }
}

fn unreadable(path: &Path, why: impl std::fmt::Display) -> No {
    No::Unreadable(format!("{}: {why}", path.display()))
}

fn has_table(db: &Connection, name: &str) -> rusqlite::Result<bool> {
    db.prepare("SELECT 1 FROM sqlite_master WHERE type = 'table' AND name = ?1")?
        .exists([name])
}

fn account_at(r: &rusqlite::Row, host: usize) -> rusqlite::Result<Option<Account>> {
    let (host, id): (Option<String>, Option<String>) = (r.get(host)?, r.get(host + 1)?);
    Ok(host.zip(id).and_then(|(h, i)| Account::read(&h, &i)))
}

/// What the file `key`, open in `own`, is by itself and by the shared file.
fn older(shared: &Connection, own: &Connection, key: &str) -> rusqlite::Result<Older> {
    let mark = mark::mark_in(own);
    let row = shared
        .query_row(
            "SELECT login, host, account FROM people WHERE key = ?1",
            [key],
            |r| {
                let has_owner = r.get::<_, Option<String>>(2)?.is_some();
                Ok((r.get::<_, String>(0)?, account_at(r, 1)?, has_owner))
            },
        )
        .optional()?;
    // An owner that does not read is somebody all the same.
    let is_half = row
        .as_ref()
        .is_some_and(|(_, of, has)| *has && of.is_none());
    let (login, owner) = row.map_or((None, None), |(login, of, _)| (Some(login), of));
    let (names, met) = match mark.clone() {
        Some(Mark::Of(of, met)) => (Some(of), Some(met)),
        _ => (None, None),
    };
    let one = |sql: &str| own.query_row(sql, [], |r| r.get::<_, Option<i64>>(0));
    Ok(Older {
        key: key.to_owned(),
        login: login.or(met),
        chats: one("SELECT count(*) FROM chats")?.unwrap_or(0),
        commands: one("SELECT count(*) FROM commands")?.unwrap_or(0),
        lines: one("SELECT min(at) FROM lines")?.zip(one("SELECT max(at) FROM lines")?),
        oldest: one(
            "SELECT min(at) FROM (SELECT at FROM lines UNION ALL SELECT at FROM chats
             UNION ALL SELECT at FROM commands UNION ALL SELECT at FROM files)",
        )?,
        owner,
        names,
        is_unclear: is_half || mark == Some(Mark::Unclear),
        is_given_up: is_given_up(shared, key)?,
        waits: mark::waits(shared, key)?,
        is_empty: holds_nothing(own)?,
    })
}

impl Stopped {
    /// Reads the store in `root`, once nobody serves from it. It changes
    /// nothing there.
    pub fn look(root: &Path) -> Result<Stopped, No> {
        let at = |p: &Path| std::fs::metadata(p).map_err(|e| No::NoFolder(e.to_string()));
        // The user of this process, as the system shows it.
        if at(root)?.uid() != at(Path::new("/proc/self"))?.uid() {
            return Err(No::NotTheOwner);
        }
        let alone = File::open(root).map_err(|e| unreadable(root, e))?;
        match alone.try_lock() {
            Ok(()) => {}
            Err(TryLockError::WouldBlock) => return Err(No::Runs),
            Err(TryLockError::Error(e)) => return Err(unreadable(root, e)),
        }
        let path = root.join("obeya.db");
        if !path.is_file() {
            return Err(No::NotYet);
        }
        let shared = seen_at(&path, SHARED_VERSION)?;
        let folder = root.join("people");
        let mut files = Vec::new();
        for f in std::fs::read_dir(&folder).map_err(|e| unreadable(&folder, e))? {
            let file = f.map_err(|e| unreadable(&folder, e))?.path();
            if let Some(key) = mark::key_at(&file) {
                let own = seen_at(&file, PERSON_VERSION)?;
                files.push(older(&shared, &own, key).map_err(|e| unreadable(&file, e))?);
            }
        }
        files.sort_by(|a, b| (&a.login, &a.key).cmp(&(&b.login, &b.key)));
        let read = || -> rusqlite::Result<_> {
            let accounts = shared
                .prepare("SELECT host, account, login, met FROM people WHERE account IS NOT NULL")?
                .query_map([], |r| {
                    let (login, met) = (r.get(2)?, r.get(3)?);
                    let here = |account| Here {
                        account,
                        login,
                        met,
                    };
                    Ok(account_at(r, 0)?.map(here))
                })?
                .filter_map(Result::transpose)
                .collect::<rusqlite::Result<_>>()?;
            let mut opened = Vec::new();
            if has_table(&shared, "by_hand")? {
                opened = shared
                    .prepare(&format!(
                        "SELECT h.host, h.account, h.login, h.at {DONE} ORDER BY h.at"
                    ))?
                    .query_map([], |r| Ok((r.get(2)?, account_at(r, 0)?, r.get(3)?)))?
                    .map(|row| row.map(|(login, of, at)| of.map(|of| (login, of, at))))
                    .filter_map(Result::transpose)
                    .collect::<rusqlite::Result<_>>()?;
            }
            let since = shared.query_row("SELECT max(at) FROM copied", [], |r| r.get(0))?;
            Ok((accounts, opened, since))
        };
        let (accounts, opened, waits_since) = read().map_err(|e| unreadable(&path, e))?;
        Ok(Stopped {
            root: root.to_owned(),
            shared,
            files,
            accounts,
            opened,
            waits_since,
            alone,
        })
    }

    /// The file that goes by `login`.
    pub fn of(&self, login: &str) -> Result<&Older, No> {
        let key = key_of(login);
        self.files.iter().find(|f| f.key == key).ok_or(No::NoFile)
    }

    /// The login that `account` was first met under, where `file` goes by
    /// another, and the other accounts that were first met under the one it
    /// goes by: that login may have changed hands. Neither is a refusal.
    pub fn first_met(&self, file: &Older, account: &Account) -> (Option<&str>, Vec<&Account>) {
        let by_file = |h: &&Here| h.met.as_deref().map(key_of).as_deref() == Some(&*file.key);
        let own = self.accounts.iter().find(|h| h.account == *account);
        let own = own.filter(|h| !by_file(h)).and_then(|h| h.met.as_deref());
        let others = self.accounts.iter().filter(by_file).map(|h| &h.account);
        let mut others: Vec<&Account> = others.filter(|a| *a != account).collect();
        others.sort_by_key(|a| (a.host(), a.id().len(), a.id()));
        (own, others)
    }

    /// Whether the file of `login` may be given to `account`, which was made
    /// at `made`: the file, if so.
    pub fn may(&self, login: &str, account: &Account, made: i64) -> Result<&Older, No> {
        let file = self.of(login)?;
        if file.owner.as_ref() == Some(account) {
            return Err(No::Already);
        }
        if let Some(other) = file.owner.iter().chain(&file.names).find(|a| *a != account) {
            return Err(No::Anothers(other.clone()));
        }
        if file.is_unclear {
            return Err(No::Unclear);
        }
        if file.is_given_up {
            return Err(No::GivenUp);
        }
        if file.is_empty {
            return Err(No::Empty);
        }
        for other in self.files.iter().filter(|f| f.key != file.key) {
            if other.is_unclear {
                return Err(No::OtherUnclear(other.key.clone()));
            }
            if other.names.as_ref() == Some(account) {
                return Err(No::Two);
            }
        }
        // Its own file may be there without a row, from before the shared
        // file was put back: a sign-in finds it by this key too.
        let own = || -> rusqlite::Result<bool> {
            let own = file_of(&self.shared, account)?.unwrap_or_else(|| key_for(account));
            let is_full = self.files.iter().any(|f| f.key == own && !f.is_empty);
            Ok(is_full || !shares_nothing(&self.shared, &own)?)
        };
        if own().map_err(|e| unreadable(&self.root, e))? {
            return Err(No::HasOwn);
        }
        let first = file.oldest.map(day).ok_or(No::Empty)?;
        if day(made) > first {
            return Err(No::MadeLater(first));
        }
        Ok(file)
    }

    /// Gives the file of `login` to `account`, if it may. The answer is what
    /// the store's start says, and the folder, which stays locked until that
    /// is dropped.
    pub fn open(
        self,
        login: &str,
        account: &Account,
        made: i64,
        clock: impl Fn() -> i64 + Send + Sync + 'static,
    ) -> Result<(Vec<String>, File), No> {
        self.may(login, account, made)?;
        // Let go of before the store opens it: this reads it held alone.
        drop(self.shared);
        let failed = |e: &dyn std::fmt::Display| No::Failed(e.to_string());
        let store = SqliteStore::open(&self.root, clock).map_err(|e| failed(&e))?;
        match store
            .given_by_hand(login, account)
            .map_err(|e| failed(&e))?
        {
            true => Ok((store.said(), self.alone)),
            false => Err(failed(&"the store found it taken")),
        }
    }
}

impl SqliteStore {
    /// Gives the file of `login` to `account`, for whoever runs Obeya, who
    /// has asked whether it may (`Stopped::may`), and notes it. False when
    /// something stands against it by now.
    fn given_by_hand(&self, login: &str, account: &Account) -> Result<bool, StoreFail> {
        let (key, until) = (key_of(login), Instant::now() + FILES_WAIT);
        // First of all: from its mark on the file may come to its account
        // without this, by the next start or a sign-in.
        write_shared(&self.shared, |db| {
            db.execute_batch(BY_HAND)?;
            db.execute(
                "INSERT INTO by_hand (key, login, host, account, at) VALUES (?1, ?2, ?3, ?4, ?5)
                 ON CONFLICT (key) DO UPDATE SET login = excluded.login, host = excluded.host,
                   account = excluded.account, at = excluded.at, said = 0",
                params![
                    key,
                    login.to_lowercase(),
                    account.host(),
                    account.id(),
                    (self.clock)()
                ],
            )
        })?;
        let own = read_shared(&self.shared, |db| {
            db.query_row(
                "SELECT key, login FROM people WHERE host = ?1 AND account = ?2",
                [account.host(), account.id()],
                |r| Ok(Owner::new(r.get::<_, String>(0)?, r.get::<_, String>(1)?)),
            )
            .optional()
        })?;
        // The start has ended what a stop left of an earlier try.
        if own.as_ref().is_some_and(|own| own.key() == key) {
            return Ok(true);
        }
        let shown = own.as_ref().map_or(login, Owner::login).to_lowercase();
        let taken = Owner::new(key, shown);
        // As before a sign-in's take-over.
        if let Some(own) = &own {
            self.finish(own, until)?;
            self.taken_again(&*self.person_by(own, until)?, until)?;
        }
        self.taken_again(&*self.person_by(&taken, until)?, until)?;
        let own = own.map(|own| own.key().to_owned());
        let given = self.handed_over(&taken, own, account, By::Hand, until)?;
        Ok(given.is_some())
    }

    /// Says once, by `say`, for each file that was opened by hand on which
    /// day that was, and nothing of whose it is.
    pub fn says_by_hand(&self, say: impl Fn(&str)) -> Result<(), StoreFail> {
        write_shared(&self.shared, |db| {
            if !has_table(db, "by_hand")? {
                return Ok(0);
            }
            let left = db
                .prepare(&format!(
                    "SELECT h.key, h.at {DONE} WHERE h.said = 0 ORDER BY h.at"
                ))?
                .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?
                .collect::<rusqlite::Result<Vec<(String, i64)>>>()?;
            for (key, at) in &left {
                say(&format!(
                    "a file was opened by hand for an account on {}",
                    day(*at)
                ));
                db.execute("UPDATE by_hand SET said = 1 WHERE key = ?1", [key])?;
            }
            Ok(left.len())
        })
        .map(drop)
    }
}

#[cfg(test)]
mod tests;
