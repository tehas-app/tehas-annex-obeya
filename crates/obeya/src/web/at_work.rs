//! Who works for a person's file now: the calls being answered, the live
//! streams, the helper's work, a draft's filing and industry's stream. A file that goes to
//! somebody's account goes with nobody at work on it.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use tokio::sync::watch;

use obeya_port::store::Owner;

/// One file: how many wait for the work on it to end. Whoever is at work
/// holds a receiver.
type File = Arc<watch::Sender<usize>>;

/// The files by their keys.
#[derive(Default)]
pub(super) struct AtWork(Mutex<HashMap<String, File>>);

/// Work on one file, for as long as this is held.
pub(super) struct Here(watch::Receiver<usize>);

impl Here {
    /// Done when somebody waits for the work on this file to end. The work
    /// is then let go, and this after it.
    pub(super) async fn over(&mut self) {
        let _ = self.0.wait_for(|waiting| *waiting > 0).await;
    }
}

/// The work on some files being ended: until this is dropped, whatever
/// enters there is over at once. Dropped with the sign-in that holds it, so
/// one that is given up keeps nobody out.
pub(super) struct Ending(Vec<File>);

impl Ending {
    /// Done when nobody is at work on the files.
    pub(super) async fn left(&self) {
        for file in &self.0 {
            file.closed().await;
        }
    }
}

impl Drop for Ending {
    fn drop(&mut self) {
        for file in &self.0 {
            file.send_modify(|waiting| *waiting -= 1);
        }
    }
}

impl AtWork {
    fn of(&self, owner: &Owner) -> File {
        let mut map = self.0.lock().unwrap_or_else(|e| e.into_inner());
        Arc::clone(map.entry(owner.key().to_owned()).or_default())
    }

    pub(super) fn enter(&self, owner: &Owner) -> Here {
        Here(self.of(owner).subscribe())
    }

    /// Tells all who work on the files of `owners` that it is over.
    pub(super) fn end(&self, owners: &[&Owner]) -> Ending {
        let files: Vec<File> = owners.iter().map(|o| self.of(o)).collect();
        for file in &files {
            file.send_modify(|waiting| *waiting += 1);
        }
        Ending(files)
    }

    /// Whether `ending` ended the work on the files of `owners`, and nobody
    /// is at work on them.
    pub(super) fn is_over(&self, ending: &Ending, owners: &[&Owner]) -> bool {
        owners.iter().map(|o| self.of(o)).all(|file| {
            file.receiver_count() == 0 && ending.0.iter().any(|f| Arc::ptr_eq(f, &file))
        })
    }

    /// The files of `owners` are another's now: whoever still waits for the
    /// work that was there keeps nobody out of them.
    pub(super) fn forget(&self, owners: &[&Owner]) {
        let mut map = self.0.lock().unwrap_or_else(|e| e.into_inner());
        for o in owners {
            map.remove(o.key());
        }
    }
}
