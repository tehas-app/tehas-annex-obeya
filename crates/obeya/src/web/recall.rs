//! Reads of memory, scoped to who asks (#272). The shared memory is read
//! only here; a person's own memory is still read by the page search and
//! the helper's memory tool under their own route's standing, until #272
//! item 7 moves them here. A read names a [`Reader`]:
//! a person let read one factory, made only from their standing there
//! (Obeya serves the factory, and industry lets them read it). What it
//! finds is the reader's own lines in that factory, from their own
//! memory, and the shared memory's items of that factory alone. No read
//! reaches another person's lines (AGENTS rule 3), and the shared store,
//! which holds the items of every factory any reader opened, answers a
//! reader only with the factory they may read.

use obeya_core::decide::shared;
use obeya_core::decide::standing::Shut;
use obeya_port::memory::Hit;

use super::{App, Who};

/// How many hits the shared store is asked for, per hit a read wants: it
/// holds every factory's items, and only the reader's factory's are kept.
/// With many factories other factories' hits can fill all of them, so a
/// read may come back short; a search that names the factory comes with
/// #272 item 7.
const SHARED_ASKED: usize = 4;

/// A person let read one factory. Only [`App::reader`] makes one, from
/// their standing, so a read that takes it reads only what they may see.
/// The standing is checked when it is made and never again: make one per
/// read, and keep none.
#[derive(Clone, Debug)]
pub struct Reader {
    login: String,
    factory: String,
}

impl Reader {
    pub fn login(&self) -> &str {
        &self.login
    }

    pub fn factory(&self) -> &str {
        &self.factory
    }
}

/// What a read found: the reader's own lines, and the shared items of the
/// factory they read.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Recalled {
    pub own: Vec<Hit>,
    pub shared: Vec<Hit>,
}

impl App {
    /// `who` as a reader of `factory`, if they may read it: Obeya serves
    /// it and industry lets them read it (their standing, kept a minute).
    /// Why not, otherwise.
    pub async fn reader(&self, who: &Who, factory: &str) -> Result<Reader, Shut> {
        self.standing(who, factory).await?;
        Ok(Reader {
            login: who.login.clone(),
            factory: factory.to_owned(),
        })
    }

    /// Whether the shared memory is on.
    pub fn shares(&self) -> bool {
        self.shared_memory.is_some()
    }

    /// What `words` find for `reader`: their own lines in the factory they
    /// read (`search_messages`), and the shared items of that factory, at
    /// most `limit` of each. None when either cannot be read: never
    /// nothing found (AGENTS rule 4). With no shared memory, no shared
    /// items.
    pub fn recall(&self, reader: &Reader, words: &str, limit: usize) -> Option<Recalled> {
        let own = self.search_messages(&reader.login, &reader.factory, words, limit)?;
        let shared = match &self.shared_memory {
            None => Vec::new(),
            Some(m) => {
                // The shared store is no person's: the search names no login.
                let mut hits = m
                    .search_meaning("", words, limit.saturating_mul(SHARED_ASKED))
                    .map_err(|e| self.warn(format_args!("tehas-obeya: shared memory: {e}")))
                    .ok()?;
                hits.retain(|h| shared::readable(&reader.factory, &h.factory, &h.who));
                hits.truncate(limit);
                hits
            }
        };
        Some(Recalled { own, shared })
    }
}
