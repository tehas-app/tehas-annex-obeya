//! Memory's index, in each person's own file, answering memory's port.

use std::path::PathBuf;

use obeya_port::memory::{Doc, Fail, Find, Index};
use rusqlite::params;

use crate::shared::{OF, named};
use crate::*;

/// A store's own failures, each named, are memory's index out of reach: a
/// busy, damaged or unreadable file is no index to search or keep in.
fn down(_: StoreFail) -> Fail {
    Fail::Down
}

/// Memory's index in each person's own file.
impl Index for SqliteStore {
    fn keep(&self, owner: &Owner, doc: &Doc) -> Result<(), Fail> {
        self.person(owner)
            .and_then(|p| p.remember(doc))
            .map_err(down)
    }

    fn find(&self, owner: &Owner, find: &Find, limit: usize) -> Result<Vec<Doc>, Fail> {
        self.person(owner)
            .and_then(|p| p.recall(&fts_of(find), limit))
            .map_err(down)
    }

    fn kept(&self, owner: &Owner) -> Result<Vec<Doc>, Fail> {
        self.person(owner)
            .and_then(|p| p.remembered())
            .map_err(down)
    }

    fn forget(&self, owner: &Owner, factory: &str, cid: &str) -> Result<(), Fail> {
        self.person(owner)
            .and_then(|p| p.forget(factory, cid))
            .map_err(down)
    }

    fn forget_all(&self, owner: &Owner, factories: Option<&[&str]>) -> Result<(), Fail> {
        self.person(owner)
            .and_then(|p| p.forget_all(factories))
            .map_err(down)
    }

    fn home(&self, owner: &Owner) -> Result<PathBuf, Fail> {
        Ok(self.person(owner).map_err(down)?.root().to_owned())
    }
}

/// A line of the person's memory index, as memory's port names it.
fn doc_of(r: &rusqlite::Row) -> rusqlite::Result<Doc> {
    Ok(Doc {
        factory: r.get(0)?,
        cid: r.get(1)?,
        seq: u64::try_from(r.get::<_, i64>(2)?).unwrap_or(0),
        at: r.get(3)?,
        who: r.get(4)?,
        text: r.get(5)?,
    })
}

/// FTS5's expression for `find`: each word quoted, its quotes doubled, so
/// no word is read as FTS syntax.
fn fts_of(find: &Find) -> String {
    let quoted = |w: &String| format!("\"{}\"", w.replace('"', "\"\""));
    match find {
        Find::Prefixes(words) => words
            .iter()
            .map(|w| format!("{}*", quoted(w)))
            .collect::<Vec<_>>()
            .join(" AND "),
        Find::AnyWord(words) => words.iter().map(quoted).collect::<Vec<_>>().join(" OR "),
    }
}

impl Person {
    /// Keeps `doc` in the memory index, only while its chat is there: a
    /// line kept just before its chat was removed is not remembered after
    /// the removal (AGENTS rule 3).
    fn remember(&self, doc: &Doc) -> Result<(), StoreFail> {
        self.write(|db| {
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

    /// The lines of the memory index that FTS5's `expr` matches, best
    /// first, at most `limit`.
    pub fn recall(&self, expr: &str, limit: usize) -> Result<Vec<Doc>, StoreFail> {
        let limit = i64::try_from(limit).unwrap_or(50);
        self.read(|db| {
            let mut s = db.prepare(
                "SELECT factory, cid, seq, at, who, text FROM memory WHERE memory MATCH ?1
                 ORDER BY rank LIMIT ?2",
            )?;
            let rows = s.query_map(params![expr, limit], doc_of)?;
            rows.collect()
        })
    }

    /// Every line of the memory index.
    pub fn remembered(&self) -> Result<Vec<Doc>, StoreFail> {
        self.read(|db| {
            let mut s = db.prepare("SELECT factory, cid, seq, at, who, text FROM memory")?;
            let rows = s.query_map([], doc_of)?;
            rows.collect()
        })
    }

    /// The memory index without chat `cid` of `factory`.
    fn forget(&self, factory: &str, cid: &str) -> Result<(), StoreFail> {
        self.write(|db| {
            db.execute(
                "DELETE FROM memory WHERE factory = ?1 AND cid = ?2",
                params![factory, cid],
            )
            .map(drop)
        })
    }

    /// The memory index emptied, or emptied of the lines of `factories`.
    fn forget_all(&self, factories: Option<&[&str]>) -> Result<(), StoreFail> {
        self.write(|db| {
            db.execute(
                &format!("DELETE FROM memory WHERE {OF}"),
                [named(factories)],
            )
            .map(drop)
        })
    }
}
