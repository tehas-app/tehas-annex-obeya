//! The rest of a person's own file: the anchors, the tour, the tickets
//! opened lately, the person's own commands and the uses the limits
//! count.

use obeya_port::store::{Anchors, Ledger, Use};
use rusqlite::{OptionalExtension as _, params};

use crate::*;

/// Uses are kept two days: enough for a day's count.
const USES_KEPT_MS: i64 = 2 * 86_400_000;

/// The ledger part answers its port (OB-77e, R2): the adapter opens the
/// person's own file, as its `Store` does, and keeps and reads
/// the anchors, the tour mark, the recents, the person's own commands and
/// the uses there. The SQL stays with the part's own internals below.
impl Ledger for SqliteStore {
    fn anchors(&self, owner: &Owner, factory: &str) -> Result<Anchors, StoreFail> {
        let (tasks, milestones) = self.person(owner)?.anchors(factory)?;
        Ok(Anchors { tasks, milestones })
    }

    fn set_anchors(
        &self,
        owner: &Owner,
        factory: &str,
        anchors: &Anchors,
    ) -> Result<(), StoreFail> {
        self.person(owner)?
            .set_anchors(factory, anchors.tasks, anchors.milestones)
    }

    fn toured(&self, owner: &Owner) -> Result<bool, StoreFail> {
        self.person(owner)?.toured()
    }

    fn set_toured(&self, owner: &Owner, at: Option<i64>) -> Result<(), StoreFail> {
        self.person(owner)?.set_toured(at)
    }

    fn recent(&self, owner: &Owner, factory: &str) -> Result<Vec<(u64, i64)>, StoreFail> {
        self.person(owner)?.recent(factory)
    }

    fn opened(&self, owner: &Owner, factory: &str, issue: u64, at: i64) -> Result<(), StoreFail> {
        self.person(owner)?.opened(factory, issue, at)
    }

    fn commands(&self, owner: &Owner, factory: &str) -> Result<Vec<Command>, StoreFail> {
        let mut all = self.person(owner)?.commands(factory)?;
        // The login the caller goes by now, which the file's first opening
        // may not have known.
        for c in &mut all {
            c.by = Some(owner.login().to_owned());
        }
        Ok(all)
    }

    fn save_command(
        &self,
        owner: &Owner,
        factory: &str,
        command: &Command,
        at: i64,
    ) -> Result<(), StoreFail> {
        self.person(owner)?.save_command(factory, command, at)
    }

    fn remove_command(&self, owner: &Owner, factory: &str, name: &str) -> Result<bool, StoreFail> {
        self.person(owner)?.remove_command(factory, name)
    }

    fn used(&self, owner: &Owner, what: Use, amount: u64, at: i64) -> Result<(), StoreFail> {
        self.person(owner)?.used(what, amount, at)
    }

    fn forget_uses(&self, owner: &Owner) -> Result<(), StoreFail> {
        self.person(owner)?.forget_uses()
    }

    fn uses_since(&self, owner: &Owner, what: Use, since: i64) -> Result<u64, StoreFail> {
        self.person(owner)?.uses_since(what, since)
    }
}

impl Person {
    pub fn anchors(&self, factory: &str) -> Result<(bool, bool), StoreFail> {
        self.read(|db| {
            db.query_row(
                "SELECT tasks, milestones FROM anchors WHERE factory = ?1",
                [factory],
                |r| Ok((r.get::<_, i64>(0)? != 0, r.get::<_, i64>(1)? != 0)),
            )
            .optional()
            .map(Option::unwrap_or_default)
        })
    }

    pub fn set_anchors(
        &self,
        factory: &str,
        tasks: bool,
        milestones: bool,
    ) -> Result<(), StoreFail> {
        self.write(|db| {
            db.execute(
                "INSERT INTO anchors (factory, tasks, milestones) VALUES (?1, ?2, ?3)
                 ON CONFLICT (factory) DO UPDATE SET tasks = excluded.tasks, milestones = excluded.milestones",
                params![factory, i64::from(tasks), i64::from(milestones)],
            )
            .map(drop)
        })
    }

    /// Whether the tour was offered to the person.
    pub fn toured(&self) -> Result<bool, StoreFail> {
        self.read(|db| db.query_row("SELECT EXISTS (SELECT 1 FROM toured)", [], |r| r.get(0)))
    }

    /// Marks the tour offered at `at`, or, with `None`, not yet offered.
    pub fn set_toured(&self, at: Option<i64>) -> Result<(), StoreFail> {
        self.write(|db| {
            db.execute("DELETE FROM toured", [])?;
            if let Some(at) = at {
                db.execute("INSERT INTO toured (at) VALUES (?1)", [at])?;
            }
            Ok(())
        })
    }

    /// Recently opened tickets, newest first, at most 50.
    pub fn recent(&self, factory: &str) -> Result<Vec<(u64, i64)>, StoreFail> {
        self.read(|db| {
            let mut s = db.prepare(
                "SELECT issue, at FROM recent WHERE factory = ?1 ORDER BY at DESC LIMIT 50",
            )?;
            let rows = s.query_map([factory], |r| {
                Ok((u64::try_from(r.get::<_, i64>(0)?).unwrap_or(0), r.get(1)?))
            })?;
            rows.collect()
        })
    }

    pub fn opened(&self, factory: &str, issue: u64, at: i64) -> Result<(), StoreFail> {
        self.write(|db| {
            db.execute(
                "INSERT INTO recent (factory, issue, at) VALUES (?1, ?2, ?3)
                 ON CONFLICT (factory, issue) DO UPDATE SET at = excluded.at",
                params![factory, i(issue), at],
            )?;
            db.execute(
                "DELETE FROM recent WHERE factory = ?1 AND issue NOT IN
                 (SELECT issue FROM recent WHERE factory = ?1 ORDER BY at DESC LIMIT 50)",
                [factory],
            )
            .map(drop)
        })
    }

    /// The person's own commands in `factory`.
    pub fn commands(&self, factory: &str) -> Result<Vec<Command>, StoreFail> {
        let login = self.owner.login().to_owned();
        self.read(|db| {
            let mut s = db.prepare(
                "SELECT name, text, shared, cid FROM commands WHERE factory = ?1 ORDER BY at",
            )?;
            let rows = s.query_map([factory], |r| {
                Ok(Command {
                    name: r.get(0)?,
                    text: r.get(1)?,
                    shared: r.get::<_, i64>(2)? != 0,
                    cid: r.get(3)?,
                    by: Some(login.clone()),
                    builtin: false,
                })
            })?;
            rows.collect()
        })
    }

    pub fn save_command(&self, factory: &str, c: &Command, at: i64) -> Result<(), StoreFail> {
        self.write(|db| {
            db.execute(
                "INSERT INTO commands (factory, name, text, shared, cid, at) VALUES (?1, ?2, ?3, ?4, ?5, ?6)
                 ON CONFLICT (factory, name) DO UPDATE SET text = excluded.text, shared = excluded.shared,
                 cid = excluded.cid",
                params![factory, c.name, c.text, i64::from(c.shared), c.cid, at],
            )
            .map(drop)
        })
    }

    pub fn remove_command(&self, factory: &str, name: &str) -> Result<bool, StoreFail> {
        self.write(|db| {
            db.execute(
                "DELETE FROM commands WHERE factory = ?1 AND name = ?2",
                params![factory, name],
            )
            .map(|n| n > 0)
        })
    }

    /// Records a use and forgets old ones.
    pub fn used(&self, what: Use, amount: u64, at: i64) -> Result<(), StoreFail> {
        self.write(|db| {
            db.execute(
                "INSERT INTO uses (at, what, amount) VALUES (?1, ?2, ?3)",
                params![at, what.word(), i(amount)],
            )?;
            db.execute("DELETE FROM uses WHERE at < ?1", [at - USES_KEPT_MS])
                .map(drop)
        })
    }

    /// Forgets every use, so the limits count from now. Only the fixture's
    /// reset does this.
    pub fn forget_uses(&self) -> Result<(), StoreFail> {
        self.write(|db| db.execute("DELETE FROM uses", []).map(drop))
    }

    /// The sum of `what` since `since`. A count that cannot be read is a
    /// failure, never 0: the caller decides what it means.
    pub fn uses_since(&self, what: Use, since: i64) -> Result<u64, StoreFail> {
        self.read(|db| {
            db.query_row(
                "SELECT COALESCE(SUM(amount), 0) FROM uses WHERE what = ?1 AND at >= ?2",
                params![what.word(), since],
                |r| r.get::<_, i64>(0),
            )
        })
        .map(|n| u64::try_from(n).unwrap_or(u64::MAX))
    }
}
