//! A person's chats: each chat's row, its version, its draft and pin, and
//! the turns under way in it.

use rusqlite::{OptionalExtension as _, params};
use serde_json::json;

use crate::*;

impl ChatKind {
    fn as_str(self) -> &'static str {
        match self {
            ChatKind::Wizard => "wizard",
            ChatKind::Ticket => "ticket",
            ChatKind::Epic => "epic",
        }
    }

    fn of(word: &str) -> Option<ChatKind> {
        Some(match word {
            "wizard" => ChatKind::Wizard,
            "ticket" => ChatKind::Ticket,
            "epic" => ChatKind::Epic,
            _ => return None,
        })
    }
}

impl Chat {
    /// The chat as the pages list it.
    pub fn summary(&self, busy: bool, waiting: bool) -> Summary {
        Summary {
            cid: self.cid.clone(),
            helper: self.helper.clone(),
            title: self.title.clone(),
            kind: self.kind,
            ticket: self.ticket,
            draft: self.draft_state(),
            filed: self.filed,
            joined: self.joined(),
            pinned: self.pinned_at.is_some(),
            unread: self.unread.clone(),
            busy,
            waiting,
            at: self.at,
            version: self.version,
        }
    }

    /// `none`, `open`, `kept` or `filed`.
    fn draft_state(&self) -> &'static str {
        match &self.draft {
            None => "none",
            Some(d) if d.filed.is_some() => "filed",
            Some(_) if self.kept => "kept",
            Some(_) => "open",
        }
    }

    /// The draft's sub-tickets were filed into an existing epic, with no
    /// parent of their own: `filed` is then the epic, and the chat is about
    /// it.
    fn joined(&self) -> bool {
        self.draft.as_ref().is_some_and(Draft::joined)
    }
}

impl Draft {
    /// The draft's sub-tickets were filed into an existing epic, with no
    /// parent of their own: `filed` is then the epic.
    fn joined(&self) -> bool {
        self.filed
            .as_ref()
            .is_some_and(|f| Some(f.number) == self.epic && !f.subs.is_empty())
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
        draft: draft.and_then(|d| serde_json::from_str(&d).ok()),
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
                    c.draft.as_ref().map(|d| json!(d).to_string()),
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_summary_writes_the_fields_in_the_order_the_page_has_read_them() {
        let c = Chat {
            cid: "k7m2q9x4a".to_owned(),
            factory: "acme".to_owned(),
            helper: "millwright".to_owned(),
            title: Some("Fix the login".to_owned()),
            kind: ChatKind::Ticket,
            ticket: Some(431),
            draft: None,
            kept: false,
            filed: None,
            pinned_at: Some(5),
            unread: Some("a reply".to_owned()),
            at: 1_700_000_000_000,
            version: 3,
        };
        assert_eq!(
            serde_json::to_string(&c.summary(true, false)).unwrap(),
            concat!(
                r#"{"cid":"k7m2q9x4a","helper":"millwright","title":"Fix the login","kind":"ticket","#,
                r#""ticket":431,"draft":"none","filed":null,"joined":false,"pinned":true,"#,
                r#""unread":"a reply","busy":true,"waiting":false,"at":1700000000000,"version":3}"#
            )
        );
    }

    #[test]
    fn a_chat_kind_reads_as_it_is_written() {
        for k in [ChatKind::Wizard, ChatKind::Ticket, ChatKind::Epic] {
            assert_eq!(ChatKind::of(k.as_str()), Some(k));
            assert_eq!(json!(k), json!(k.as_str()));
        }
        assert_eq!(ChatKind::of("Wizard"), None);
    }

    #[test]
    fn a_draft_joined_an_epic_when_its_subs_were_filed_into_it() {
        let mut d: Draft = serde_json::from_str(
            r#"{"kind":"idea","title":"T","body":"B","epic":421,"split":true,"subs":[],"filed":{"number":421,"subs":[425]}}"#,
        )
        .unwrap();
        assert!(d.joined());
        d.filed = Some(Filed {
            number: 426,
            subs: vec![427],
        });
        assert!(!d.joined());
        d.filed = Some(Filed {
            number: 421,
            subs: vec![],
        });
        assert!(!d.joined());
    }
}
