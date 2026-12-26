//! One press at a time for each person, on what more than one step decides.
//! A press on their commands reads their own row, waits for a place and then
//! writes in two files. Two at once would go by a row that the other changes,
//! so each waits for the one before it to end, and the last one holds.

use std::collections::HashMap;
use std::sync::{Arc, Mutex, MutexGuard};

use tokio::sync::OwnedMutexGuard;

use super::file_calls::PLACE_WAIT;
use obeya_port::store::Owner;

/// Whose presses wait or are under way, by the keys of their files: the lock
/// that they take turns at, in the order they came, and how many they are.
type All = HashMap<String, (Arc<tokio::sync::Mutex<()>>, usize)>;

#[derive(Default)]
pub(super) struct OneByOne {
    all: Arc<Mutex<All>>,
    /// Reached by a press that has read and has not yet written.
    #[cfg(test)]
    pub(super) read: Pause,
}

/// The turn of one press: nobody else's of the same person begins until this
/// is dropped. It belongs to the work and not to the request, which may end
/// before it.
pub(super) struct Turn {
    _held: OwnedMutexGuard<()>,
    // After the lock: who is the last one there takes it away.
    _in_line: InLine,
}

/// One of those who wait or have their turn.
struct InLine {
    all: Arc<Mutex<All>>,
    key: String,
}

fn locked(all: &Mutex<All>) -> MutexGuard<'_, All> {
    all.lock().unwrap_or_else(|e| e.into_inner())
}

impl Drop for InLine {
    fn drop(&mut self) {
        let mut all = locked(&self.all);
        if let Some((_, n)) = all.get_mut(&self.key) {
            *n -= 1;
            if *n == 0 {
                all.remove(&self.key);
            }
        }
    }
}

impl OneByOne {
    /// The turn of a press of `owner`'s, taken before it reads anything. It
    /// is waited for as long as a place is. None past that: the press fails,
    /// and does nothing later.
    pub(super) async fn turn(&self, owner: &Owner) -> Option<Turn> {
        let (lock, in_line) = {
            let mut all = locked(&self.all);
            let (lock, n) = all.entry(owner.key().to_owned()).or_default();
            *n += 1;
            let in_line = InLine {
                all: Arc::clone(&self.all),
                key: owner.key().to_owned(),
            };
            (Arc::clone(lock), in_line)
        };
        let held = tokio::time::timeout(PLACE_WAIT, lock.lock_owned()).await;
        Some(Turn {
            _held: held.ok()?,
            _in_line: in_line,
        })
    }

    /// How many presses of `owner`'s wait or are under way.
    #[cfg(test)]
    pub(super) fn count(&self, owner: &Owner) -> usize {
        locked(&self.all).get(owner.key()).map_or(0, |(_, n)| *n)
    }

    /// How many people have a lock.
    #[cfg(test)]
    pub(super) fn people(&self) -> usize {
        locked(&self.all).len()
    }
}

/// What a test does once, where a press has come to.
#[cfg(test)]
#[derive(Default)]
pub(super) struct Pause(Mutex<Option<Box<dyn FnOnce() + Send>>>);

#[cfg(test)]
impl Pause {
    pub(super) fn set(&self, f: impl FnOnce() + Send + 'static) {
        *self.0.lock().unwrap() = Some(Box::new(f));
    }

    pub(super) fn reach(&self) {
        let f = self.0.lock().unwrap().take();
        if let Some(f) = f {
            f();
        }
    }
}
