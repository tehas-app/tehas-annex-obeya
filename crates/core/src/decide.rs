//! Obeya's pure decisions (AGENTS rule 5): no network, clock or files. The
//! caller reads, this decides, the caller writes. Each has its own tests in
//! `tests/it/decide.rs`.
//!
//! The release rules (Auto release, the refill, epics as one, the cap of
//! ten) are not here: they are industry's, in its `queue` crate.

pub mod apis;
pub mod blueprint;
pub mod choices;
pub mod closing;
pub mod commands;
pub mod console;
pub mod filing;
pub mod framed;
pub mod frozen;
pub mod limits;
pub mod logbook;
pub mod naming;
pub mod needs;
pub mod news;
pub mod offers;
pub mod presses;
pub mod reach;
pub mod refs;
pub mod releases;
pub mod search;
pub mod skills;
pub mod standing;
pub mod state;
pub mod text;
pub mod tickets;
