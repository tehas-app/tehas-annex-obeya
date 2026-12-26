//! What a person's own file says of whose it is. The shared file can be put
//! back to an older one, and a person's file is not: so one that an account
//! took over names it itself. Such a file opens for that account and for
//! nobody else, whatever the shared file says.

use std::collections::{BTreeMap, HashMap};
use std::path::Path;

use obeya_port::store::Account;
use rusqlite::{Connection, OpenFlags, params};

use super::{file_of, is_given_up};
use crate::shared::write_shared;
use crate::*;

/// Whose a person's file says it is.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Mark {
    /// The account's, first met under this login.
    Of(Account, String),
    /// It says something that does not read. It is nobody's to open.
    Unclear,
}

/// The files that say whose they are, by their keys.
pub(crate) type Marks = HashMap<String, Mark>;

/// The one row of the mark. It is no step of the file's schema: an earlier
/// Obeya refuses a file at a higher version, and passes over a table that it
/// does not know. A clearing leaves it too.
const TABLE: &str = "CREATE TABLE whose (one INTEGER PRIMARY KEY CHECK (one = 1),
  host TEXT NOT NULL, account TEXT NOT NULL, met TEXT NOT NULL)";

/// Whose the file open in `db` says it is: None when it says nothing. One
/// that cannot be asked is not one that says nothing.
pub(crate) fn mark_in(db: &Connection) -> Option<Mark> {
    let read = || -> rusqlite::Result<Option<Mark>> {
        let has = "SELECT 1 FROM sqlite_master WHERE name = 'whose'";
        if !db.prepare(has)?.exists([])? {
            return Ok(None);
        }
        let row = |r: &rusqlite::Row| Ok((r.get(0)?, r.get(1)?, r.get(2)?));
        let (host, id, met): (String, String, String) =
            db.query_row("SELECT host, account, met FROM whose", [], row)?;
        Ok(Some(
            Account::read(&host, &id).map_or(Mark::Unclear, |a| Mark::Of(a, met)),
        ))
    };
    read().unwrap_or(Some(Mark::Unclear))
}

/// Writes into the file open in `db`, once, that it is `account`'s, first met
/// under `met`. The first mark stands: what the file says from here on.
pub(super) fn mark(db: &Connection, account: &Account, met: &str) -> rusqlite::Result<Mark> {
    if let Some(mark) = mark_in(db) {
        return Ok(mark);
    }
    db.execute_batch(TABLE)?;
    db.execute(
        "INSERT INTO whose (one, host, account, met) VALUES (1, ?1, ?2, ?3)",
        params![account.host(), account.id(), met],
    )?;
    Ok(Mark::Of(account.clone(), met.to_owned()))
}

/// The key of the file at `path`, when it is a person's.
pub(crate) fn key_at(path: &Path) -> Option<&str> {
    let is_file = path.extension().is_some_and(|x| x == "db") && path.is_file();
    path.file_stem()?.to_str().filter(|_| is_file)
}

/// The files that wait: the store was at the schema before this one and
/// they had a mark already, so an earlier Obeya may have opened them for
/// anybody who had their login. Each opens for its account under that login
/// alone, until it has.
const WAITING: &str = "CREATE TABLE IF NOT EXISTS waiting (key TEXT PRIMARY KEY) WITHOUT ROWID";

/// Notes, while the shared file `db` is raised, which of `people` wait. A
/// file that does not read waits as well, and does not stop the start here.
pub(crate) fn note_waiting(db: &Connection, people: &Path) -> Result<(), OpenError> {
    db.execute_batch(WAITING)?;
    let files = std::fs::read_dir(people).map_err(|e| format!("{}: {e}", people.display()))?;
    for f in files {
        let path = f.map_err(|e| format!("{}: {e}", people.display()))?.path();
        let Some(key) = key_at(&path) else {
            continue;
        };
        let has_none = Connection::open_with_flags(&path, OpenFlags::SQLITE_OPEN_READ_WRITE)
            .is_ok_and(|db| mark_in(&db).is_none());
        if !has_none {
            db.execute("INSERT OR IGNORE INTO waiting (key) VALUES (?1)", [key])?;
        }
    }
    Ok(())
}

pub(super) fn waits(db: &Connection, key: &str) -> rusqlite::Result<bool> {
    db.prepare_cached("SELECT 1 FROM waiting WHERE key = ?1")?
        .exists([key])
}

pub(super) fn waits_no_more(db: &Connection, key: &str) -> rusqlite::Result<usize> {
    db.execute("DELETE FROM waiting WHERE key = ?1", [key])
}

/// Whether the shared file says that the file `key` is somebody's.
fn is_taken(db: &Connection, key: &str) -> rusqlite::Result<bool> {
    db.prepare_cached("SELECT 1 FROM people WHERE key = ?1 AND account IS NOT NULL")?
        .exists([key])
}

/// The keys of the files that say they are `account`'s.
fn all_of<'a>(marks: &'a Marks, account: &Account) -> impl Iterator<Item = &'a String> {
    let is_of = move |mark: &Mark| matches!(mark, Mark::Of(a, _) if a == account);
    marks
        .iter()
        .filter(move |(_, mark)| is_of(mark))
        .map(|(key, _)| key)
}

/// The file that says it is `account`'s, and that the shared file gives to
/// nobody: the one of `login`, and else the only one there is, unless it
/// waits.
pub(super) fn theirs(
    db: &Connection,
    marks: &Marks,
    account: &Account,
    login: &str,
) -> rusqlite::Result<Option<String>> {
    let of_login = key_of(login);
    let mut all: Vec<&String> = all_of(marks, account).collect();
    if all.contains(&&of_login) {
        all = vec![&of_login];
    }
    let &[key] = all.as_slice() else {
        return Ok(None);
    };
    let is_shut = is_taken(db, key)? || (*key != of_login && waits(db, key)?);
    Ok((!is_shut).then(|| key.clone()))
}

/// The files that say they are `account`'s, and that the shared file gives
/// to nobody.
pub(super) fn left_of(
    db: &Connection,
    marks: &Marks,
    account: &Account,
) -> rusqlite::Result<Vec<String>> {
    let mut left = Vec::new();
    for key in all_of(marks, account) {
        if !is_taken(db, key)? {
            left.push(key.clone());
        }
    }
    Ok(left)
}

/// Gives each account the file that says it is theirs, where the shared file
/// `db` says nothing of either: a stop came between the two. It leaves alone
/// what waits, and guesses nothing. How many files stay shut for everybody,
/// as they do not read, name an account that another file names too, or are
/// another's by the shared file.
pub(crate) fn settle(db: &Mutex<Connection>, marks: &Marks, now: i64) -> Result<usize, StoreFail> {
    write_shared(db, |db| {
        db.execute_batch(WAITING)?;
        let mut shut = 0;
        let mut of_each = BTreeMap::new();
        for mark in marks.values() {
            if let Mark::Of(a, _) = mark {
                *of_each.entry((a.host(), a.id())).or_insert(0) += 1;
            }
        }
        for (key, mark) in marks {
            let Mark::Of(account, met) = mark else {
                shut += 1;
                continue;
            };
            let own = file_of(db, account)?;
            if own.as_ref() == Some(key) {
                continue;
            }
            if is_taken(db, key)? || of_each[&(account.host(), account.id())] > 1 {
                shut += 1;
            } else if own.is_none() && !waits(db, key)? && !is_given_up(db, key)? {
                db.execute(
                    "INSERT INTO people (key, login, seen, host, account, met)
                     VALUES (?1, ?2, ?3, ?4, ?5, ?2)
                     ON CONFLICT (key) DO UPDATE
                     SET host = excluded.host, account = excluded.account, met = excluded.met",
                    params![key, met, now, account.host(), account.id()],
                )?;
            }
        }
        Ok(shut)
    })
}

#[cfg(test)]
mod tests;
