//! Obeya's sessions, in memory only. A session is a random id in the
//! person's `obeya_session` cookie, standing for their login and the frame
//! session industry gave for them. A restart signs everyone out and keeps
//! every chat. A session idle for 12 hours ends, as industry's do. A call
//! relayed through industry's door carries a frame session instead of the
//! cookie, and is kept the same way, under an id no cookie can name.

use std::collections::HashMap;
use std::sync::Mutex;

use obeya_port::random::Random;
use obeya_port::store::{Account, Owner};

/// How long a session lasts unused, in milliseconds.
pub const IDLE_MS: i64 = 12 * 3_600_000;
/// How long industry's answer about a factory is kept, in milliseconds.
pub const WHO_MS: i64 = 60_000;
/// The most sessions kept; the oldest go first past it.
const SESSIONS_MAX: usize = 10_000;
/// What the id of a session industry's door stands for starts with. A
/// cookie's id is base64url, which holds no space, and [`Sessions::get`]
/// refuses this start, so no cookie names such a session.
const DOOR: &str = "door ";

fn door_id(industry: &str) -> String {
    format!("{DOOR}{industry}")
}

/// What industry said a person may do on a factory.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Standing {
    pub can_read: bool,
    pub can_file: bool,
    /// The login may make presses that need a marker (approve, try again).
    pub allowed: bool,
}

#[derive(Clone)]
pub struct Session {
    pub owner: Owner,
    /// Industry's frame session id: never sent to the page.
    pub industry: String,
    /// The account that industry named at the sign-in, if it named one.
    account: Option<Account>,
    last: i64,
    standing: HashMap<String, (i64, Standing)>,
}

impl std::fmt::Debug for Session {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Session")
            .field("login", &self.owner.login())
            .finish_non_exhaustive()
    }
}

#[derive(Default)]
pub struct Sessions {
    map: Mutex<HashMap<String, Session>>,
}

impl Sessions {
    fn lock(&self) -> std::sync::MutexGuard<'_, HashMap<String, Session>> {
        self.map.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// A new session for `owner`, whom industry names no account for,
    /// holding industry's `industry` session; its id, from the secure source
    /// `from`.
    pub fn start(
        &self,
        from: &dyn Random,
        owner: &Owner,
        industry: &str,
        now: i64,
    ) -> Result<String, String> {
        self.start_as(from, (owner, None), industry, now)
    }

    /// The same for the person of an account.
    pub(crate) fn start_as(
        &self,
        from: &dyn Random,
        person: (&Owner, Option<&Account>),
        industry: &str,
        now: i64,
    ) -> Result<String, String> {
        let id = crate::random::id(from)?;
        self.keep(id.clone(), person, industry, now);
        Ok(id)
    }

    fn keep(
        &self,
        id: String,
        (owner, account): (&Owner, Option<&Account>),
        industry: &str,
        now: i64,
    ) {
        let mut map = self.lock();
        map.retain(|_, s| now - s.last < IDLE_MS);
        if map.len() >= SESSIONS_MAX
            && let Some(oldest) = map
                .iter()
                .min_by_key(|(_, s)| s.last)
                .map(|(k, _)| k.clone())
        {
            map.remove(&oldest);
        }
        map.insert(
            id,
            Session {
                owner: owner.clone(),
                industry: industry.to_owned(),
                account: account.cloned(),
                last: now,
                standing: HashMap::new(),
            },
        );
    }

    /// The live session of `id`, its idle clock moved on. An id is a
    /// cookie's: a session industry's door stands for is never one, so a
    /// cookie cannot name it.
    pub fn get(&self, id: &str, now: i64) -> Option<Session> {
        if id.starts_with(DOOR) {
            return None;
        }
        self.touch(id, now)
    }

    /// The session industry's door stands for with its frame session
    /// `industry`, while it lives, its idle clock moved on: its id, and
    /// the session.
    pub fn at_door(&self, industry: &str, now: i64) -> Option<(String, Session)> {
        let id = door_id(industry);
        self.touch(&id, now).map(|s| (id, s))
    }

    /// Keeps `owner` as the person industry's door stands for with its
    /// frame session `industry`, once industry has said who that is; the
    /// session's id. It ends as a cookie's session does: idle, or when
    /// industry says the frame session is over.
    pub(crate) fn start_at_door(
        &self,
        person: (&Owner, Option<&Account>),
        industry: &str,
        now: i64,
    ) -> String {
        let id = door_id(industry);
        self.keep(id.clone(), person, industry, now);
        id
    }

    fn touch(&self, id: &str, now: i64) -> Option<Session> {
        let mut map = self.lock();
        let alive = map.get(id).is_some_and(|s| now - s.last < IDLE_MS);
        if !alive {
            map.remove(id);
            return None;
        }
        let s = map.get_mut(id)?;
        s.last = now;
        Some(s.clone())
    }

    /// Whether the session of `id` is live, its idle clock left as it is:
    /// an open stream is not a request, so it does not keep a session
    /// alive past its idle time.
    pub fn alive(&self, id: &str, now: i64) -> bool {
        let mut map = self.lock();
        let alive = map.get(id).is_some_and(|s| now - s.last < IDLE_MS);
        if !alive {
            map.remove(id);
        }
        alive
    }

    pub(crate) fn end(&self, id: &str) -> Option<Session> {
        self.lock().remove(id)
    }

    /// Ends every session holding industry's session `industry`: industry
    /// said it is over.
    pub(crate) fn end_industry(&self, industry: &str) {
        self.lock().retain(|_, s| s.industry != industry);
    }

    /// Ends every session of `owner`'s file.
    pub(crate) fn end_of(&self, owner: &Owner) {
        self.lock().retain(|_, s| s.owner != *owner);
    }

    /// Every session of `owner`'s file goes by `owner`'s login from now on.
    pub(crate) fn renew(&self, owner: &Owner) {
        let mut map = self.lock();
        for s in map.values_mut().filter(|s| s.owner == *owner) {
            s.owner = owner.clone();
        }
    }

    /// Who the session of `id` is of, with the login they go by now.
    pub(crate) fn owner_of(&self, id: &str) -> Option<Owner> {
        self.lock().get(id).map(|s| s.owner.clone())
    }

    /// Whether the session of `id` is live and is one of `owner`'s file, its
    /// idle clock left as it is. The id of a session at industry's door comes
    /// back at the next sign-in there, which may meet another file.
    pub(crate) fn is_of(&self, id: &str, owner: &Owner, now: i64) -> bool {
        let map = self.lock();
        map.get(id)
            .is_some_and(|s| s.owner == *owner && now - s.last < IDLE_MS)
    }

    /// The account of each session that holds industry's session `industry`,
    /// none for one that was started without.
    pub(crate) fn accounts_of(&self, industry: &str) -> Vec<Option<Account>> {
        let map = self.lock();
        map.values()
            .filter(|s| s.industry == industry)
            .map(|s| s.account.clone())
            .collect()
    }

    /// Whether a live session of `owner` holds industry's session `industry`.
    pub(crate) fn is_in(&self, owner: &Owner, industry: &str, now: i64) -> bool {
        let map = self.lock();
        map.values()
            .any(|s| s.owner == *owner && s.industry == industry && now - s.last < IDLE_MS)
    }

    /// A live industry session of `owner`, for work done in the background
    /// for them (a turn after a ticket changed).
    pub(crate) fn any_of(&self, owner: &Owner, now: i64) -> Option<String> {
        self.lock()
            .values()
            .filter(|s| s.owner == *owner && now - s.last < IDLE_MS)
            .max_by_key(|s| s.last)
            .map(|s| s.industry.clone())
    }

    /// What industry said about the session's standing on `factory`, while
    /// fresh.
    pub(crate) fn standing(&self, id: &str, factory: &str, now: i64) -> Option<Standing> {
        let map = self.lock();
        let (at, st) = map.get(id)?.standing.get(factory)?;
        (now - at < WHO_MS).then(|| st.clone())
    }

    /// The last thing industry said about the session's standing on
    /// `factory`, however old: what holds while industry cannot be reached.
    pub fn last_standing(&self, id: &str, factory: &str) -> Option<Standing> {
        let map = self.lock();
        map.get(id)?.standing.get(factory).map(|(_, st)| st.clone())
    }

    /// Forgets what industry said about `factory` for every session holding
    /// industry's session `industry`: industry has since refused it a read
    /// of the factory, so the next page asks again.
    pub(crate) fn forget_standing(&self, industry: &str, factory: &str) {
        for s in self.lock().values_mut().filter(|s| s.industry == industry) {
            s.standing.remove(factory);
        }
    }

    /// Forgets what industry said about `factory` for every session of
    /// `owner`, whichever industry session it holds: industry has refused
    /// the person a read of it, so each of their pages asks again and is
    /// refused, rather than let in from what was kept.
    pub(crate) fn forget_standing_of(&self, owner: &Owner, factory: &str) {
        for s in self.lock().values_mut().filter(|s| s.owner == *owner) {
            s.standing.remove(factory);
        }
    }

    pub fn keep_standing(&self, id: &str, factory: &str, st: Standing, now: i64) {
        if let Some(s) = self.lock().get_mut(id) {
            s.standing.insert(factory.to_owned(), (now, st));
        }
    }
}
