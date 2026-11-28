//! When industry's live stream counts as out of reach though it opens
//! (OB-98). A connection counts as steady only once it has stayed open for
//! the steady time; one that drops before that is a short one. A run of
//! short ones, one after another, is out of reach once it has gone on for
//! the hang, as an ask that goes unanswered is (OB-68). A single short one
//! followed by a steady one is not.
//!
//! A hint heard on a connection does not make it steady: industry sends the
//! queue as each connection opens, so a stream that opens and drops at once
//! still says something every time.
//!
//! The times are passed in, on the caller's clock, and so are the steady
//! time and the hang, which the caller keeps.

use std::time::Duration;

/// The short connections since the last steady one: when the first of
/// them dropped. None while there is no run.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Drops {
    first: Option<Duration>,
}

impl Drops {
    /// After a connection that opened at `opened` dropped at `dropped`: one
    /// open for `steady` or longer ends the run, a shorter one starts it or
    /// goes on with it.
    #[must_use]
    pub fn after(self, opened: Duration, dropped: Duration, steady: Duration) -> Drops {
        if dropped.saturating_sub(opened) >= steady {
            Drops::default()
        } else {
            Drops {
                first: Some(self.first.unwrap_or(dropped)),
            }
        }
    }

    /// When the run is told as out of reach: `hang` after its first drop.
    /// None while there is no run.
    pub fn due(self, hang: Duration) -> Option<Duration> {
        self.first.map(|f| f + hang)
    }
}
