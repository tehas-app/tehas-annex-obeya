//! A person's chats: each chat's row, its version, its draft and pin, and
//! the turns under way in it.

use obeya_port::store::{Chat, ChatKind, Chats, Draft, Stale, StoredDraft};
use rusqlite::{OptionalExtension as _, params};
use serde_json::json;

use crate::*;

/// The chats part answers its port (OB-77c, R2): the adapter opens the
/// person's own file, as its `Store` does, and keeps and reads
/// the chat rows there.
impl Chats for SqliteStore {
    fn chats(&self, owner: &Owner, factory: &str) -> Result<Vec<Chat>, StoreFail> {
        self.person(owner)?.chats(factory)
    }

    fn chat(&self, owner: &Owner, factory: &str, cid: &str) -> Result<Option<Chat>, StoreFail> {
        self.person(owner)?.chat(factory, cid)
    }

    fn chat_about(&self, owner: &Owner, factory: &str, n: u64) -> Result<Option<Chat>, StoreFail> {
        self.person(owner)?.chat_about(factory, n)
    }

    fn factories(&self, owner: &Owner) -> Result<Vec<String>, StoreFail> {
        let own = self.person(owner)?.factories()?;
        // A watch row that a clearing could not take goes with the next.
        let watched = self.watched_in(owner)?;
        Ok(own
            .into_iter()
            .chain(watched)
            .collect::<std::collections::BTreeSet<_>>()
            .into_iter()
            .collect())
    }

    fn has_cid(&self, owner: &Owner, cid: &str) -> Result<bool, StoreFail> {
        self.person(owner)?.has_cid(cid)
    }

    #[allow(clippy::too_many_arguments)] // the chat's own naming, as a chat is made.
    fn make_chat(
        &self,
        owner: &Owner,
        factory: &str,
        cid: &str,
        kind: ChatKind,
        ticket: Option<u64>,
        title: Option<String>,
        at: i64,
    ) -> Result<Option<Chat>, StoreFail> {
        self.person(owner)?
            .make_chat(factory, cid, kind, ticket, title, at)
    }

    fn add_chat(&self, owner: &Owner, chat: &Chat) -> Result<(), StoreFail> {
        self.person(owner)?.add_chat(chat)
    }

    fn turn_started(&self, owner: &Owner, cid: &str) -> Result<(), StoreFail> {
        self.person(owner)?.turn_started(cid)
    }

    fn turn_ended(&self, owner: &Owner, cid: &str) -> Result<(), StoreFail> {
        self.person(owner)?.turn_ended(cid)
    }

    fn turns_under_way(&self, owner: &Owner) -> Result<Vec<String>, StoreFail> {
        self.person(owner)?.turns_under_way()
    }

    fn bump(&self, owner: &Owner, cid: &str, seen: u32) -> Result<Result<u32, Stale>, StoreFail> {
        self.person(owner)?.bump(cid, seen)
    }

    fn set_title(&self, owner: &Owner, cid: &str, title: &str) -> Result<u32, StoreFail> {
        self.person(owner)?.set_title(cid, title)
    }

    fn set_unread(&self, owner: &Owner, cid: &str, unread: Option<&str>) -> Result<u32, StoreFail> {
        self.person(owner)?.set_unread(cid, unread)
    }

    fn set_draft(&self, owner: &Owner, cid: &str, draft: Option<&Draft>) -> Result<u32, StoreFail> {
        self.person(owner)?.set_draft(cid, draft)
    }

    fn set_kept(&self, owner: &Owner, cid: &str, kept: bool) -> Result<u32, StoreFail> {
        self.person(owner)?.set_kept(cid, kept)
    }

    fn set_filed(&self, owner: &Owner, cid: &str, n: u64) -> Result<u32, StoreFail> {
        self.person(owner)?.set_filed(cid, n)
    }

    fn set_pinned(&self, owner: &Owner, cid: &str, at: Option<i64>) -> Result<u32, StoreFail> {
        self.person(owner)?.set_pinned(cid, at)
    }

    fn pins(&self, owner: &Owner, factory: &str) -> Result<Vec<String>, StoreFail> {
        self.person(owner)?.pins(factory)
    }
}

/// A word in a row that names none of the words its column holds.
fn unknown(column: usize, word: &str) -> rusqlite::Error {
    rusqlite::Error::FromSqlConversionFailure(
        column,
        rusqlite::types::Type::Text,
        format!("no such word {word:?}").into(),
    )
}

fn chat_of(r: &rusqlite::Row) -> rusqlite::Result<Chat> {
    let draft: Option<String> = r.get(6)?;
    let kind: String = r.get(4)?;
    Ok(Chat {
        cid: r.get(0)?,
        factory: r.get(1)?,
        helper: r.get(2)?,
        title: r.get(3)?,
        kind: ChatKind::of(&kind).ok_or_else(|| unknown(4, &kind))?,
        ticket: r
            .get::<_, Option<i64>>(5)?
            .and_then(|n| u64::try_from(n).ok()),
        // A draft that does not parse is kept as it was stored and reads
        // unreadable, never no draft (rule 4).
        draft: draft.map(|t| match serde_json::from_str::<Draft>(&t) {
            Ok(d) => StoredDraft::Draft(d),
            Err(_) => StoredDraft::Unreadable(t),
        }),
        filed: r
            .get::<_, Option<i64>>(7)?
            .and_then(|n| u64::try_from(n).ok()),
        pinned_at: r.get(8)?,
        unread: r.get(9)?,
        at: r.get(10)?,
        version: r.get(11)?,
        kept: r.get::<_, i64>(12)? != 0,
    })
}

const CHAT_COLUMNS: &str =
    "cid, factory, helper, title, kind, ticket, draft, filed, pinned_at, unread, at, version, kept";

impl Person {
    pub fn chats(&self, factory: &str) -> Result<Vec<Chat>, StoreFail> {
        self.read(|db| {
            let mut s = db.prepare(&format!(
                "SELECT {CHAT_COLUMNS} FROM chats WHERE factory = ?1 ORDER BY at DESC, rowid DESC"
            ))?;
            let rows = s.query_map([factory], chat_of)?;
            rows.collect()
        })
    }

    pub fn chat(&self, factory: &str, cid: &str) -> Result<Option<Chat>, StoreFail> {
        self.read(|db| {
            db.query_row(
                &format!("SELECT {CHAT_COLUMNS} FROM chats WHERE factory = ?1 AND cid = ?2"),
                params![factory, cid],
                chat_of,
            )
            .optional()
        })
    }

    /// The person's chat about ticket or epic `n`.
    pub fn chat_about(&self, factory: &str, n: u64) -> Result<Option<Chat>, StoreFail> {
        self.read(|db| {
            db.query_row(
                &format!(
                    "SELECT {CHAT_COLUMNS} FROM chats WHERE factory = ?1 AND ticket = ?2
                     AND kind IN ('ticket', 'epic') ORDER BY at DESC LIMIT 1"
                ),
                params![factory, i(n)],
                chat_of,
            )
            .optional()
        })
    }

    /// The factories a clearing of the person's history would take anything
    /// of, in this file.
    pub fn factories(&self) -> Result<Vec<String>, StoreFail> {
        self.read(|db| {
            db.prepare(
                "SELECT factory FROM chats UNION SELECT factory FROM recent
                 UNION SELECT factory FROM memory",
            )?
            .query_map([], |r| r.get(0))?
            .collect()
        })
    }

    /// Whether a chat id is taken in any of the person's factories.
    pub fn has_cid(&self, cid: &str) -> Result<bool, StoreFail> {
        self.read(|db| {
            db.prepare("SELECT 1 FROM chats WHERE cid = ?1")?
                .exists([cid])
        })
    }

    /// A new chat of `kind` with the id `cid`, which no chat of the
    /// person's has yet, made at `at` (ms), with a helper whose name none
    /// of the person's chats in `factory` uses yet, while any is free.
    /// None when `cid` is no chat id or is taken.
    pub fn make_chat(
        &self,
        factory: &str,
        cid: &str,
        kind: ChatKind,
        ticket: Option<u64>,
        title: Option<String>,
        at: i64,
    ) -> Result<Option<Chat>, StoreFail> {
        if !obeya_core::decide::refs::is_chat_id(cid) || self.has_cid(cid)? {
            return Ok(None);
        }
        let cid = cid.to_owned();
        let chats = self.chats(factory)?;
        let used: Vec<&str> = chats.iter().map(|c| c.helper.as_str()).collect();
        let c = Chat {
            helper: obeya_core::decide::naming::helper_name(&cid, &used).to_owned(),
            cid,
            factory: factory.to_owned(),
            title,
            kind,
            ticket,
            draft: None,
            kept: false,
            filed: None,
            pinned_at: None,
            unread: None,
            at,
            version: 1,
        };
        self.add_chat(&c)?;
        Ok(Some(c))
    }

    pub fn add_chat(&self, c: &Chat) -> Result<(), StoreFail> {
        self.write(|db| {
            db.execute(
                "INSERT INTO chats (cid, factory, helper, title, kind, ticket, draft, filed, pinned_at,
                 unread, at, version, kept) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13)",
                params![
                    c.cid,
                    c.factory,
                    c.helper,
                    c.title,
                    c.kind.as_str(),
                    c.ticket.map(i),
                    c.draft.as_ref().map(|d| match d {
                        StoredDraft::Draft(d) => json!(d).to_string(),
                        StoredDraft::Unreadable(t) => t.clone(),
                    }),
                    c.filed.map(i),
                    c.pinned_at,
                    c.unread,
                    c.at,
                    c.version,
                    i64::from(c.kept)
                ],
            )
            .map(drop)
        })
    }

    /// A turn starts in the chat: kept in the file, so a restart that cuts
    /// it short can say so. Not a change the page draws, so no new version.
    pub fn turn_started(&self, cid: &str) -> Result<(), StoreFail> {
        self.write(|db| {
            db.execute(
                "UPDATE chats SET waiting = waiting + 1 WHERE cid = ?1",
                [cid],
            )
            .map(drop)
        })
    }

    pub fn turn_ended(&self, cid: &str) -> Result<(), StoreFail> {
        self.write(|db| {
            db.execute(
                "UPDATE chats SET waiting = MAX(waiting - 1, 0) WHERE cid = ?1",
                [cid],
            )
            .map(drop)
        })
    }

    /// The chats with a turn under way, as the file says.
    pub fn turns_under_way(&self) -> Result<Vec<String>, StoreFail> {
        self.read(|db| {
            let mut s = db.prepare("SELECT cid FROM chats WHERE waiting > 0 ORDER BY cid")?;
            let rows = s.query_map([], |r| r.get(0))?;
            rows.collect()
        })
    }

    /// The chat's version up, when the caller saw `seen`.
    pub fn bump(&self, cid: &str, seen: u32) -> Result<Result<u32, Stale>, StoreFail> {
        self.write(|db| {
            let now: Option<u32> = db
                .query_row("SELECT version FROM chats WHERE cid = ?1", [cid], |r| {
                    r.get(0)
                })
                .optional()?;
            let Some(now) = now else {
                return Ok(Err(Stale::Gone));
            };
            if now != seen {
                return Ok(Err(Stale::Changed(now)));
            }
            db.execute(
                "UPDATE chats SET version = version + 1 WHERE cid = ?1",
                [cid],
            )?;
            Ok(Ok(now + 1))
        })
    }

    /// One field of a chat set, and its version up.
    fn set(&self, cid: &str, column: &str, value: &dyn rusqlite::ToSql) -> Result<u32, StoreFail> {
        self.write(|db| {
            db.execute(
                &format!("UPDATE chats SET {column} = ?2, version = version + 1 WHERE cid = ?1"),
                params![cid, value],
            )?;
            db.query_row("SELECT version FROM chats WHERE cid = ?1", [cid], |r| {
                r.get(0)
            })
        })
    }

    pub fn set_title(&self, cid: &str, title: &str) -> Result<u32, StoreFail> {
        self.set(cid, "title", &title)
    }

    pub fn set_unread(&self, cid: &str, unread: Option<&str>) -> Result<u32, StoreFail> {
        self.set(cid, "unread", &unread)
    }

    pub fn set_draft(&self, cid: &str, draft: Option<&Draft>) -> Result<u32, StoreFail> {
        self.set(cid, "draft", &draft.map(|d| json!(d).to_string()))
    }

    pub fn set_kept(&self, cid: &str, kept: bool) -> Result<u32, StoreFail> {
        self.set(cid, "kept", &i64::from(kept))
    }

    pub fn set_filed(&self, cid: &str, n: u64) -> Result<u32, StoreFail> {
        self.set(cid, "filed", &i(n))
    }

    pub fn set_pinned(&self, cid: &str, at: Option<i64>) -> Result<u32, StoreFail> {
        self.set(cid, "pinned_at", &at)
    }

    /// Pinned chats of `factory`, in pin order.
    pub fn pins(&self, factory: &str) -> Result<Vec<String>, StoreFail> {
        self.read(|db| {
            let mut s = db.prepare(
                "SELECT cid FROM chats WHERE factory = ?1 AND pinned_at IS NOT NULL ORDER BY pinned_at",
            )?;
            let rows = s.query_map([factory], |r| r.get(0))?;
            rows.collect()
        })
    }
}
