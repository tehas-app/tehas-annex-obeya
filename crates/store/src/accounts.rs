//! Whose file is whose. The shared file decides it: a row of `people` names
//! the account a file belongs to, and the login its person goes by is only
//! shown. A file without an account has the key of its login. One that an
//! account took over says so itself too (`mark`), and what it says shuts it
//! for everybody else.

use obeya_port::store::{Account, Against, Known};
use rusqlite::{OptionalExtension as _, Transaction, params};

use self::mark::{Mark, mark};
use crate::copy::day;
use crate::shared::{checkpoint, read_shared, write_shared};
use crate::*;

pub(crate) mod by_hand;
pub(crate) mod mark;

/// SQLite's `application_id` of a person's file that was given up for
/// another file of theirs. It is written in the transaction that empties the
/// file, and is no change of the schema.
pub(crate) const GIVEN_UP: i64 = 0x6f62_6775;

/// How many days an earlier file still goes to an account, from the day of
/// the first sign-in that names one.
pub const OPEN_DAYS: i64 = 30;

const DAY_MS: i64 = 86_400_000;

/// What the log says of a file that names an account and does not open for it.
const WAITS: &str = "a file waits for whoever runs Obeya: it does not open by itself for the \
                     account that it names, as an earlier Obeya ran since, or the account has \
                     another file. Nothing is lost: its chats and commands wait for whoever runs \
                     Obeya";

/// Who gives a file to an account.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum By {
    /// Its person, who signs in: the days begin with the first of them.
    SignIn,
    /// Whoever runs Obeya (`by_hand`). It begins no days.
    Hand,
}

/// A use as the ledger keeps it: when, what and how much.
type Used = (i64, String, i64);

/// The key of the file made for `account`.
fn key_for(account: &Account) -> String {
    hashed(&format!("account:{}:{}", account.host(), account.id()))
}

/// Whether a file of somebody who goes, or went, by `login` belongs to an
/// account: the file with the login's own key, or any that shows it.
pub(crate) fn is_numbered(db: &Connection, login: &str) -> rusqlite::Result<bool> {
    let login = login.to_lowercase();
    db.prepare("SELECT 1 FROM people WHERE (key = ?1 OR login = ?2) AND account IS NOT NULL")?
        .exists([key_of(&login), login])
}

/// The key of the file that belongs to `account`.
fn file_of(db: &Connection, account: &Account) -> rusqlite::Result<Option<String>> {
    db.query_row(
        "SELECT key FROM people WHERE host = ?1 AND account = ?2",
        [account.host(), account.id()],
        |r| r.get(0),
    )
    .optional()
}

/// The login that `account` was first met under, None when it is not here.
/// A row that does not say it has none.
fn met_as(db: &Connection, account: &Account) -> rusqlite::Result<Option<Option<String>>> {
    db.query_row(
        "SELECT met FROM people WHERE host = ?1 AND account = ?2",
        [account.host(), account.id()],
        |r| r.get(0),
    )
    .optional()
}

/// Whether an account first met as `met` was met under `login`. Two logins
/// are one as their files are: in any case of letters.
fn is_met_as(met: Option<&str>, login: &str) -> bool {
    met.is_some_and(|met| key_of(met) == key_of(login))
}

/// Notes, at the first sign-in with an account, that it is `today`: the day
/// itself, the one from which no earlier file goes to an account any more,
/// and whether there is a file that belongs to none. All as days since 1970,
/// so that no later Obeya moves them. The caller writes the account's row in
/// the same transaction.
fn begin(db: &Connection, today: i64) -> rusqlite::Result<()> {
    db.execute(
        "INSERT INTO begun (day, last, held)
         SELECT ?1, ?1 + ?2, EXISTS (SELECT 1 FROM people WHERE account IS NULL)
         WHERE NOT EXISTS (SELECT 1 FROM begun)",
        [today, OPEN_DAYS],
    )
    .map(drop)
}

/// The day from which no earlier file goes to an account, and whether that
/// was noted as reached. None before the first sign-in with an account.
fn last_day(db: &Connection) -> rusqlite::Result<Option<(i64, bool)>> {
    db.query_row("SELECT last, over FROM begun", [], |r| {
        Ok((r.get(0)?, r.get(1)?))
    })
    .optional()
}

/// Whether the file with `key` is there and belongs to no account.
fn is_free(db: &Connection, key: &str) -> rusqlite::Result<bool> {
    db.prepare("SELECT 1 FROM people WHERE key = ?1 AND account IS NULL")?
        .exists([key])
}

/// Whether the file with `key` was given up for another one.
fn is_given_up(db: &Connection, key: &str) -> rusqlite::Result<bool> {
    db.prepare("SELECT 1 FROM given_up WHERE key = ?1")?
        .exists([key])
}

/// Whether the shared file holds nothing of `key`: no watch row and no
/// shared command.
fn shares_nothing(db: &Connection, key: &str) -> rusqlite::Result<bool> {
    db.query_row(
        "SELECT NOT EXISTS (SELECT 1 FROM watch WHERE key = ?1)
            AND NOT EXISTS (SELECT 1 FROM commands WHERE key = ?1)",
        [key],
        |r| r.get(0),
    )
}

/// Whether a person's own file holds nothing that is theirs to keep: no chat
/// and no command. The anchors, the tour's mark, the tickets opened lately
/// and the counted uses do not make it full.
pub(crate) fn holds_nothing(db: &Connection) -> rusqlite::Result<bool> {
    db.query_row(
        "SELECT NOT EXISTS (SELECT 1 FROM chats) AND NOT EXISTS (SELECT 1 FROM commands)",
        [],
        |r| r.get(0),
    )
}

/// The keys of the files that were given up and are not noted as closed.
pub(crate) fn not_done(db: &Connection) -> rusqlite::Result<Vec<String>> {
    db.prepare("SELECT key FROM given_up WHERE done = 0")?
        .query_map([], |r| r.get(0))?
        .collect()
}

/// The shared commands of the file `key` show `login` from now on.
fn show(db: &Connection, key: &str, login: &str) -> rusqlite::Result<()> {
    db.execute(
        "UPDATE commands SET by = ?2 WHERE key = ?1 AND by <> ?2",
        [key, login],
    )
    .map(drop)
}

/// A write of the shared file in one transaction. None from `f` changes
/// nothing.
fn decide<T>(
    db: &Mutex<Connection>,
    f: impl FnOnce(&Connection) -> rusqlite::Result<Option<T>>,
) -> Result<Option<T>, StoreFail> {
    let whole = |db: &mut Connection| {
        let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
        let done = f(&tx)?;
        if done.is_some() {
            tx.commit()?;
        }
        Ok(done)
    };
    whole(&mut lock(db)).map_err(|e: rusqlite::Error| StoreFail::of_write(&e))
}

impl SqliteStore {
    /// `Shared::known`: the shared file is read once, for one moment, and
    /// the account's own file after it, for the hint alone.
    pub(crate) fn known_of(
        &self,
        login: &str,
        account: Option<&Account>,
    ) -> Result<Known, StoreFail> {
        let (mut known, shares_nothing) = self.shared_known(login, account)?;
        if let Some(own) = known.own.as_ref().filter(|_| shares_nothing) {
            known.is_own_empty = self.person(own)?.read(|db| holds_nothing(db))?;
        }
        Ok(known)
    }

    /// What the shared file alone says, read at one moment, and whether it
    /// holds nothing of the account's own file.
    pub(crate) fn shared_known(
        &self,
        login: &str,
        account: Option<&Account>,
    ) -> Result<(Known, bool), StoreFail> {
        let login = login.to_lowercase();
        let of_login = key_of(&login);
        let (own, shares_nothing, theirs, is_earlier, is_numbered) = {
            let marks = self.marks();
            let says = marks.get(&of_login);
            let read = |db: &mut Connection| {
                let tx = db.transaction()?;
                let own = match account {
                    Some(a) => file_of(&tx, a)?,
                    None => None,
                };
                let nothing = match &own {
                    Some(key) => shares_nothing(&tx, key)?,
                    None => false,
                };
                let theirs = match account {
                    Some(a) => mark::theirs(&tx, &marks, a, &login)?,
                    None => None,
                };
                let is_earlier = says.is_none() && is_free(&tx, &of_login)?;
                let is_numbered = says.is_some() || is_numbered(&tx, &login)?;
                Ok((own, nothing, theirs, is_earlier, is_numbered))
            };
            read(&mut lock(&self.shared)).map_err(|e: rusqlite::Error| StoreFail::of(&e))?
        };
        if let (Some(own), Some(account)) = (&own, account) {
            self.is_not_anothers(own, account)?;
        }
        let is_theirs = theirs.is_some();
        let earlier = theirs.or(is_earlier.then_some(of_login));
        let known = Known {
            own: own.map(|key| Owner::new(key, login.clone())),
            is_own_empty: false,
            earlier: earlier.map(|key| Owner::new(key, login)),
            is_theirs,
            is_numbered,
        };
        Ok((known, shares_nothing))
    }

    pub(crate) fn marks(&self) -> MutexGuard<'_, mark::Marks> {
        self.marks.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Refuses the file `key`, which the shared file gives to `account`,
    /// where the file itself says anything else.
    fn is_not_anothers(&self, key: &str, account: &Account) -> Result<(), StoreFail> {
        match self.marks().get(key) {
            None => Ok(()),
            Some(Mark::Of(of, _)) if of == account => Ok(()),
            Some(_) => Err(StoreFail::Unreadable),
        }
    }

    /// Writes into `file`, held for it until `until`, that it is `account`'s,
    /// first met under `met`, unless it says something already. The login it
    /// says, None where it is not this account's.
    fn marked(
        &self,
        file: &Person,
        account: &Account,
        met: &str,
        until: Instant,
    ) -> Result<Option<String>, StoreFail> {
        let mut db = file.conn_by(until)?;
        let mut write = || {
            let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
            let says = mark(&tx, account, met)?;
            tx.commit().map(|()| says)
        };
        let says = write().map_err(|e| StoreFail::of_write(&e))?;
        let key = file.owner.key().to_owned();
        self.marks().insert(key, says.clone());
        drop(db);
        #[cfg(test)]
        file.points.marked.reach();
        Ok(match says {
            Mark::Of(of, met) if of == *account => Some(met),
            _ => None,
        })
    }

    /// Says to the log, once for each, that a file which names `account`
    /// waits: `known` is what their sign-in found.
    fn says_what_waits(&self, account: &Account, known: &Known) -> Result<(), StoreFail> {
        let left = {
            let marks = self.marks();
            read_shared(&self.shared, |db| mark::left_of(db, &marks, account))?
        };
        let is_full = known.own.is_some() && !known.is_own_empty;
        let opens = known.earlier.as_ref().filter(|_| !is_full);
        for key in left {
            if opens.is_some_and(|f| f.key() == key) {
                continue;
            }
            let mut said = self.said.lock().unwrap_or_else(|e| e.into_inner());
            if said.insert(key) {
                self.to_log
                    .lock()
                    .unwrap_or_else(|e| e.into_inner())
                    .push(WAITS.to_owned());
            }
        }
        Ok(())
    }

    /// The day the store's clock shows, since 1970.
    fn today(&self) -> i64 {
        (self.clock)().div_euclid(DAY_MS)
    }

    /// `Shared::against`.
    pub(crate) fn stands_against(
        &self,
        login: &str,
        account: Option<&Account>,
    ) -> Result<Against, StoreFail> {
        let Some(account) = account else {
            return Ok(Against::default());
        };
        let (met, last) =
            read_shared(&self.shared, |db| Ok((met_as(db, account)?, last_day(db)?)))?;
        let today = self.today();
        let is_over = last.is_some_and(|(last, over)| over || last <= today);
        if let Some((last, false)) = last.filter(|_| is_over) {
            write_shared(&self.shared, |db| {
                db.execute("UPDATE begun SET over = 1", [])
            })?;
            eprintln!(
                "tehas-obeya: from now on no file from before accounts opens at a first \
                 sign-in: the last day was {}, and this machine's clock shows {}",
                day(last.saturating_mul(DAY_MS)),
                day(today.saturating_mul(DAY_MS)),
            );
        }
        Ok(Against {
            is_over,
            is_met_elsewhere: met.is_some_and(|met| !is_met_as(met.as_deref(), login)),
        })
    }

    /// `Shared::no_longer_opens`. An account whose file is the one of the
    /// login it was first met under lost nothing: that one had to be free,
    /// so it opened for them.
    pub(crate) fn said_to(&self, owner: &Owner) -> Result<Option<i64>, StoreFail> {
        let today = self.today();
        let read = |db: &Connection| {
            db.query_row(
                "SELECT b.day, b.over OR b.last <= ?2, p.met, p.login
                 FROM people p, begun b WHERE p.key = ?1 AND p.account IS NOT NULL AND b.held",
                params![owner.key(), today],
                |r| {
                    let (day, is_over): (i64, bool) = (r.get(0)?, r.get(1)?);
                    let (met, login): (Option<String>, String) = (r.get(2)?, r.get(3)?);
                    let has_theirs = met.as_deref().map(key_of).as_deref() == Some(owner.key());
                    let is_late = is_over || !is_met_as(met.as_deref(), &login);
                    Ok((day, is_late && !has_theirs))
                },
            )
            .optional()
        };
        let Some((day, true)) = read_shared(&self.shared, read)? else {
            return Ok(None);
        };
        let has_chat = self
            .person(owner)?
            .read(|db| db.prepare("SELECT 1 FROM chats LIMIT 1")?.exists([]))?;
        Ok((!has_chat).then(|| day.saturating_mul(DAY_MS)))
    }

    /// `Shared::ready`: all that waits for a file of this sign-in's, before
    /// the step that everybody's sign-in takes one after the other.
    pub(crate) fn made_ready(
        &self,
        login: &str,
        account: Option<&Account>,
        earlier: Option<&Owner>,
        until: Instant,
    ) -> Result<Known, StoreFail> {
        let known = self.files_ready(login, account, earlier, until)?;
        if let Some(account) = account {
            self.says_what_waits(account, &known)?;
        }
        Ok(known)
    }

    fn files_ready(
        &self,
        login: &str,
        account: Option<&Account>,
        earlier: Option<&Owner>,
        until: Instant,
    ) -> Result<Known, StoreFail> {
        let (mut known, shares_nothing) = self.shared_known(login, account)?;
        if let Some(own) = &known.own {
            let file = self.person_by(own, until)?;
            self.finish(own, until)?;
            self.taken_again(&file, until)?;
            if shares_nothing {
                known.is_own_empty = is_empty(&file, until)?;
            }
            if let Some(account) = account {
                self.is_marked(&file, account, until)?;
            }
        } else if let Some(account) = account {
            // The file that this account is about to get may be there, from
            // before the shared file was put back. Its key is made from the
            // account, so with something in it it is theirs and nobody
            // else's: it gets its row again, and they meet it.
            let new = Owner::new(key_for(account), login.to_lowercase());
            let path = self.root.join("people").join(new.key());
            if path.with_extension("db").exists() {
                if until <= Instant::now() {
                    return Err(StoreFail::Busy);
                }
                let file = self.file_of(&new)?;
                // One that was given up was empty then, so this call does not
                // take it for theirs. Its mark is off from here on: if it
                // holds something all the same, the next call of the same
                // sign-in notes it as theirs, and the earlier one stays shut.
                let was_given_up = self.taken_again(&file, until)?;
                if !was_given_up && !is_empty(&file, until)? {
                    self.noted_as(login, account)?;
                    let of_login = known.earlier.as_ref().filter(|_| !known.is_theirs);
                    if of_login.is_some_and(|f| !self.is_known_empty(f, until)) {
                        self.is_left_shut();
                    }
                    return Ok(self.shared_known(login, Some(account))?.0);
                }
            }
        }
        let found = known.earlier.as_ref();
        if let Some(earlier) = found.filter(|e| known.is_theirs || earlier == Some(*e)) {
            self.taken_again(&*self.person_by(earlier, until)?, until)?;
        }
        Ok(known)
    }

    /// A file that was taken over says whose it is. One from before files
    /// did gets that at its account's next sign-in.
    fn is_marked(&self, file: &Person, account: &Account, until: Instant) -> Result<(), StoreFail> {
        let key = file.owner.key();
        if key == key_for(account) || self.marks().contains_key(key) {
            return Ok(());
        }
        let met = read_shared(&self.shared, |db| met_as(db, account))?.flatten();
        let met = met.as_deref().unwrap_or(file.owner.login());
        self.marked(file, account, met, until).map(drop)
    }

    /// Whether the file `of` a login is known to hold nothing.
    fn is_known_empty(&self, of: &Owner, until: Instant) -> bool {
        let file = self.person_by(of, until);
        file.and_then(|f| is_empty(&f, until)) == Ok(true)
    }

    /// An account met its own file from before the shared file was put back,
    /// and the one of its login, which it does not get beside it, may hold
    /// something. That file stays as it is, in the hands of nobody.
    fn is_left_shut(&self) {
        let mut log = self.to_log.lock().unwrap_or_else(|e| e.into_inner());
        log.push(
            "chats or commands written while an earlier Obeya ran, after the store was put \
             back, are in a file that no sign-in opens now: nothing is lost, they wait for \
             whoever runs Obeya"
                .to_owned(),
        );
    }

    /// `Shared::about`.
    pub(crate) fn things_in(
        &self,
        owner: &Owner,
        until: Instant,
    ) -> Result<Vec<String>, StoreFail> {
        let file = self.person_by(owner, until)?;
        let mut all = {
            let db = file.conn_by(until)?;
            let read = |db: &Connection| {
                db.prepare(
                    "SELECT factory FROM chats UNION SELECT factory FROM recent
                     UNION SELECT factory FROM memory UNION SELECT factory FROM commands",
                )?
                .query_map([], |r| r.get(0))?
                .collect::<rusqlite::Result<Vec<String>>>()
            };
            read(&db).map_err(|e| StoreFail::of(&e))?
        };
        // A watch row that a clearing could not take goes with the next.
        all.extend(self.watched_in(owner)?);
        all.sort();
        all.dedup();
        Ok(all)
    }

    /// `Shared::sign_in`, and what a stop left of an earlier take-over.
    pub(crate) fn signed_in(&self, login: &str, account: &Account) -> Result<Owner, StoreFail> {
        let owner = self.noted_as(login, account)?;
        let until = Instant::now() + FILES_WAIT;
        self.finish(&owner, until)?;
        self.taken_again(&*self.person(&owner)?, until)?;
        Ok(owner)
    }

    /// `Shared::sign_in_now`: the account's row, and nothing of its file.
    pub(crate) fn noted_as(&self, login: &str, account: &Account) -> Result<Owner, StoreFail> {
        let _giving = self.giving.lock().unwrap_or_else(|e| e.into_inner());
        let _all = ForAll::held();
        let login = login.to_lowercase();
        let (now, today) = ((self.clock)(), self.today());
        let key = decide(&self.shared, |db| {
            begin(db, today)?;
            let key = file_of(db, account)?.unwrap_or_else(|| key_for(account));
            // A row with this key that is not this account's stays as it is.
            // The login it was first met under is written here once.
            let noted = db.execute(
                "INSERT INTO people (key, login, seen, host, account, met)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?2)
                 ON CONFLICT (key) DO UPDATE SET login = excluded.login, seen = excluded.seen
                 WHERE people.host = excluded.host AND people.account = excluded.account",
                params![key, login, now, account.host(), account.id()],
            )?;
            show(db, &key, &login)?;
            Ok((noted == 1).then_some(key))
        })?;
        Ok(Owner::new(key.ok_or(StoreFail::Unreadable)?, login))
    }

    /// `Shared::take_over`: whether `earlier` is there for them to take, and
    /// then the taking (`handed_over`).
    pub(crate) fn taken_over(
        &self,
        earlier: &Owner,
        login: &str,
        account: &Account,
        until: Instant,
    ) -> Result<Option<Owner>, StoreFail> {
        let login = login.to_lowercase();
        let (known, _) = self.shared_known(&login, Some(account))?;
        if known.earlier.is_none_or(|e| e.key() != earlier.key()) {
            return Ok(None);
        }
        let own = known.own.map(|own| own.key().to_owned());
        let taken = Owner::new(earlier.key(), login);
        self.handed_over(&taken, own, account, By::SignIn, until)
    }

    /// Gives the file `taken`, shown under its login from then on, to
    /// `account`, whose own file has the key `own`. The caller has asked
    /// whether it may. Whether the account's own file is empty stands
    /// in that file, and whose a file is in the shared one, and no
    /// transaction spans the two. So the own file is held first and looked
    /// at, then the shared file decides (`give`), and then the own file is
    /// closed. A stop before the commit in the middle has changed nothing.
    /// After it, only an empty file is left that no row names, and the next
    /// sign-in does the rest (`finish`).
    ///
    /// Before the shared file decides, `taken` itself says whose it is, for
    /// good. A stop between the two leaves it to nobody else, and to its
    /// account at a later sign-in.
    ///
    /// What waits for a file waits until `until`, and before `giving`: that
    /// one is held for the decision alone.
    fn handed_over(
        &self,
        taken: &Owner,
        own: Option<String>,
        account: &Account,
        by: By,
        until: Instant,
    ) -> Result<Option<Owner>, StoreFail> {
        let met = read_shared(&self.shared, |db| met_as(db, account))?.flatten();
        let met = met.as_deref().unwrap_or(taken.login());
        // Opened before anything changes: a file that does not open is
        // given to nobody.
        let theirs = self.person_by(taken, until)?;
        let Some(own) = own else {
            return match self.marked(&theirs, account, met, until)? {
                Some(met) => self.give(taken, account, &met, None, by),
                None => Ok(None),
            };
        };
        let own = self.person_by(&Owner::new(own, taken.login()), until)?;
        // From here on nothing is written to the account's own file: no
        // upload's bytes, and no row.
        let _files = own.lock_files_by(until)?;
        let mut db = own.conn_by(until)?;
        let tx = db
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(|e| StoreFail::of_write(&e))?;
        own.is_open(&tx)?;
        if !holds_nothing(&tx).map_err(|e| StoreFail::of(&e))? {
            return Ok(None);
        }
        #[cfg(test)]
        own.points.found_empty.reach();
        let is_unshared = |db: &Connection| shares_nothing(db, own.owner.key());
        if !read_shared(&self.shared, is_unshared)? {
            return Ok(None);
        }
        let Some(met) = self.marked(&theirs, account, met, until)? else {
            return Ok(None);
        };
        let given = self.give(taken, account, &met, Some(&own), by)?;
        if given.is_none() {
            return Ok(None);
        }
        // It is decided: a part that fails from here on is left to `finish`.
        let closed = close(tx, &theirs, false, until);
        if let Err(e) = closed.and_then(|()| self.is_done(&own, &db)) {
            eprintln!(
                "tehas-obeya: a file was given to an account, and closing the one it had \
                 waits for their next sign-in: {e}"
            );
        }
        Ok(given)
    }

    /// The one step that decides whose a file is: `taken` belongs to
    /// `account`, first met under `met`, from its commit on, and
    /// `instead_of`, the empty file the account had, to nobody. None, with
    /// nothing changed, when somebody was quicker, or something of
    /// `instead_of` is shared or watched by now.
    fn give(
        &self,
        taken: &Owner,
        account: &Account,
        met: &str,
        instead_of: Option<&Person>,
        by: By,
    ) -> Result<Option<Owner>, StoreFail> {
        let _giving = self.giving.lock().unwrap_or_else(|e| e.into_inner());
        let _all = ForAll::held();
        let (now, today) = ((self.clock)(), self.today());
        let own = instead_of.map(|p| p.owner.key());
        let given = decide(&self.shared, |db| {
            if by == By::SignIn {
                begin(db, today)?;
            }
            if file_of(db, account)?.as_deref() != own {
                return Ok(None);
            }
            if let Some(own) = own {
                if !shares_nothing(db, own)? {
                    return Ok(None);
                }
                db.execute("DELETE FROM people WHERE key = ?1", [own])?;
                db.execute(
                    "INSERT INTO given_up (key, instead) VALUES (?1, ?2)",
                    [own, taken.key()],
                )?;
            }
            // The shared file may have no row of it, put back to a time before
            // the file was there.
            let given = db.execute(
                "INSERT INTO people (key, host, account, login, seen, met)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6)
                 ON CONFLICT (key) DO UPDATE SET host = excluded.host, account = excluded.account,
                   login = excluded.login, seen = excluded.seen, met = excluded.met
                 WHERE people.account IS NULL",
                params![
                    taken.key(),
                    account.host(),
                    account.id(),
                    taken.login(),
                    now,
                    met
                ],
            )?;
            mark::waits_no_more(db, taken.key())?;
            show(db, taken.key(), taken.login())?;
            Ok((given == 1).then(|| taken.clone()))
        })?;
        if let Some(own) = instead_of.filter(|_| given.is_some()) {
            // What waited for the own file is refused, whatever becomes of
            // the rest.
            own.given_up.store(true, Ordering::SeqCst);
            #[cfg(test)]
            own.points.given.reach();
            self.people
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .remove(own.owner.key());
        }
        Ok(given)
    }

    /// Does what a stop or a failure left undone after a file was given up
    /// for `owner`'s: its uses are counted there and it is closed.
    fn finish(&self, owner: &Owner, until: Instant) -> Result<(), StoreFail> {
        let left: Vec<String> = read_shared(&self.shared, |db| {
            db.prepare("SELECT key FROM given_up WHERE instead = ?1 AND done = 0")?
                .query_map([owner.key()], |r| r.get(0))?
                .collect()
        })?;
        if !left.is_empty() && until <= Instant::now() {
            return Err(StoreFail::Busy);
        }
        for key in left {
            let old = self.file_of(&Owner::new(key, owner.login()))?;
            let _files = old.lock_files_by(until)?;
            let mut db = old.conn_by(until)?;
            let tx = db
                .transaction_with_behavior(TransactionBehavior::Immediate)
                .map_err(|e| StoreFail::of_write(&e))?;
            // Another process that had the file open may have kept something
            // there before the mark came.
            let is_empty = holds_nothing(&tx).map_err(|e| StoreFail::of(&e))?;
            // A file that is marked was closed whole.
            if old.is_open(&tx).is_ok() {
                close(tx, &*self.person(owner)?, true, until)?;
            } else {
                drop(tx);
            }
            // What it holds stays there, and each start says that it does.
            if is_empty {
                self.is_done(&old, &db)?;
            }
        }
        Ok(())
    }

    /// Notes that nothing is left to do for `old`, a file that was given up.
    /// `db` is its connection.
    fn is_done(&self, old: &Person, db: &Connection) -> Result<(), StoreFail> {
        checkpoint(db).map_err(|e| StoreFail::of_write(&e))?;
        write_shared(&self.shared, |db| {
            db.execute(
                "UPDATE given_up SET done = 1 WHERE key = ?1",
                [old.owner.key()],
            )
        })
        .map(drop)
    }

    /// Takes the mark off `file` where the shared file does not say that it
    /// was given up. The two differ once the shared file was put back from
    /// its copy: it alone decides, and a marked file holds nothing. It is
    /// asked with the file held, so no take-over comes between. Whether the
    /// file had the mark.
    fn taken_again(&self, file: &Person, until: Instant) -> Result<bool, StoreFail> {
        let mut db = file.conn_by(until)?;
        let mark = |db: &Connection| db.query_row("PRAGMA application_id", [], |r| r.get(0));
        let marked: i64 = mark(&db).map_err(|e| StoreFail::of(&e))?;
        if marked != GIVEN_UP {
            return Ok(false);
        }
        let tx = db
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(|e| StoreFail::of_write(&e))?;
        let is_given_up = read_shared(&self.shared, |db| is_given_up(db, file.owner.key()))?;
        if is_given_up {
            return Ok(true);
        }
        tx.pragma_update(None, "application_id", 0)
            .and_then(|()| tx.commit())
            .map_err(|e| StoreFail::of_write(&e))?;
        Ok(true)
    }
}

/// [`holds_nothing`] of a person's file, waited for until `until`.
fn is_empty(file: &Person, until: Instant) -> Result<bool, StoreFail> {
    let db = file.conn_by(until)?;
    holds_nothing(&db).map_err(|e| StoreFail::of(&e))
}

fn uses_of(db: &Connection) -> rusqlite::Result<Vec<Used>> {
    db.prepare("SELECT at, what, amount FROM uses")?
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?
        .collect()
}

/// Counts the uses of a file that was given up, open in `tx`, in `theirs`,
/// then empties and marks it. `is_again` says that a stop may have come
/// between the two, so a use that is there already is not counted twice.
/// It waits for `theirs` until `until`.
fn close(
    tx: Transaction<'_>,
    theirs: &Person,
    is_again: bool,
    until: Instant,
) -> Result<(), StoreFail> {
    let uses = uses_of(&tx).map_err(|e| StoreFail::of(&e))?;
    let count = |db: &Connection| {
        let there = if is_again { uses_of(db)? } else { Vec::new() };
        for (at, what, amount) in missing(&uses, there) {
            db.execute(
                "INSERT INTO uses (at, what, amount) VALUES (?1, ?2, ?3)",
                params![at, what, amount],
            )?;
        }
        Ok(())
    };
    {
        let mut db = theirs.conn_by(until)?;
        let into = db
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(|e| StoreFail::of_write(&e))?;
        theirs.is_open(&into)?;
        count(&into)
            .and_then(|()| into.commit())
            .map_err(|e| StoreFail::of_write(&e))?;
    }
    #[cfg(test)]
    theirs.points.uses_counted.reach();
    let closed = || {
        tx.execute_batch(
            "DELETE FROM uses; DELETE FROM recent; DELETE FROM anchors; DELETE FROM toured;",
        )?;
        tx.pragma_update(None, "application_id", GIVEN_UP)?;
        tx.commit()
    };
    closed().map_err(|e| StoreFail::of_write(&e))
}

/// The uses of `all` that `there` does not hold, each of `there` taken for
/// one of `all` at most.
fn missing(all: &[Used], mut there: Vec<Used>) -> Vec<&Used> {
    all.iter()
        .filter(|one| match there.iter().position(|t| t == *one) {
            Some(at) => {
                there.swap_remove(at);
                false
            }
            None => true,
        })
        .collect()
}

#[cfg(test)]
mod tests;
