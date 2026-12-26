//! The calls that change a person's files (an upload, a chat's removal and
//! a clearing), run off the runtime's own threads. They can be slow, and
//! they wait for the person's files lock.
//!
//! tokio's blocking threads are shared: the connectors to industry and the
//! gateway look names up on them. So only so many file calls use one at
//! once, and the rest wait without a thread.

use std::future::Future;
use std::sync::Arc;
use std::time::Duration;

use tokio::sync::{OwnedSemaphorePermit, oneshot};

use super::{App, FilingKey, Out, Response, store_failed};

/// How many file calls use a blocking thread at once, across all of Obeya.
/// tokio allows 512 such threads by default, so the rest are never theirs.
/// A judgement, not a measurement.
pub(super) const PLACES: usize = 64;

/// How long a file call waits for its place. Its wait for the files lock,
/// in the store, comes after this one. A judgement, not a measurement.
pub(super) const PLACE_WAIT: Duration = Duration::from_secs(5);

impl App {
    /// A place for one file call, waited for without a thread and before
    /// anything is forgotten or changed. None when there is none in time,
    /// or no more are given: the call fails (hard rule 4).
    pub(super) async fn file_place(&self) -> Option<OwnedSemaphorePermit> {
        let place = Arc::clone(&self.file_calls).acquire_owned();
        tokio::time::timeout(PLACE_WAIT, place).await.ok()?.ok()
    }

    /// Runs `work` whole, as one background task ([`App::spawn`]): once
    /// this has been polled, it goes on when its caller goes away. Its
    /// answer, or the store's failure when it panics.
    pub(super) async fn file_task(
        self: &Arc<Self>,
        place: OwnedSemaphorePermit,
        work: impl FnOnce(&Arc<App>) -> Response<Out> + Send + 'static,
    ) -> Response<Out> {
        let (say, said) = oneshot::channel();
        let app = Arc::clone(self);
        self.spawn(async move {
            let _ = say.send(blocking(place, move || work(&app)).await);
        });
        said.await.ok().flatten().unwrap_or_else(store_failed)
    }

    /// Runs `work` whole as one background task ([`App::spawn`]), as
    /// [`App::file_task`] does, for the filing of a draft: once this has
    /// been polled, the filing goes on when its caller goes away. The
    /// task owns `key` and releases it when the task ends, on every
    /// path. None when the task died before it answered. It takes no
    /// blocking place: its wait is on Industry's answer, which needs no
    /// blocking thread, so a place would only make filings wait behind
    /// the file calls.
    ///
    /// The window between Industry's answer and the writes: a filing that
    /// dies there leaves the draft unfilled and releases `key`, and the
    /// next press asks Industry again. Industry dedups by the draft id,
    /// so the blast radius is one filed item. The test
    /// `a_filing_that_dies_after_industrys_answer_leaves_the_draft_unfiled`
    /// in `tests/it/web.rs` shows the window.
    ///
    /// One call site today, where `file_task` has two. The trigger that
    /// would collapse this to the one reply type: a second caller of
    /// the same reply type appears, and none of a different one.
    pub(super) async fn filing_task<F, R>(
        self: &Arc<Self>,
        key: FilingKey,
        work: impl FnOnce(Arc<App>) -> F + Send + 'static,
    ) -> Option<R>
    where
        F: Future<Output = R> + Send + 'static,
        R: Send + 'static,
    {
        let (say, said) = oneshot::channel();
        let app = Arc::clone(self);
        self.spawn(async move {
            let _key = key;
            let r = work(app).await;
            let _ = say.send(r);
        });
        said.await.ok()
    }
}

/// Runs `f` on a blocking thread, which keeps `place` until `f` ends,
/// whether or not its caller stays. None when `f` panics, or when the
/// runtime ends before it starts.
pub(super) async fn blocking<T: Send + 'static>(
    place: OwnedSemaphorePermit,
    f: impl FnOnce() -> T + Send + 'static,
) -> Option<T> {
    tokio::task::spawn_blocking(move || {
        let _place = place;
        f()
    })
    .await
    .ok()
}

#[cfg(test)]
mod tests;
