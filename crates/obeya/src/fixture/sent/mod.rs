//! Industry's answers as the fixture writes them, split by answer as
//! `crates/core/src/answers/` splits the reader (R5, #456). Each type
//! writes its fields in industry's order, so the bytes the port's
//! decoders read are those industry sends. A field written as `()` is
//! always null here, and `[(); 0]` always an empty list.
//!
//! Each item is reachable by one `sent::` path only: the modules are
//! private and their items are re-exported here, so the files are how
//! this module is kept readable, not paths of their own. Serde does not
//! read paths, so the wire shape is untouched by this.

use serde::Serialize;

/// Industry's `state` for a ticket: a phase carries its label (D32).
/// The list's rows and a ticket's view both write it, and the data
/// module builds it, so it sits at the root.
#[derive(Serialize)]
pub(super) struct StateOf {
    pub(super) kind: String,
    pub(super) says: &'static str,
    pub(super) tone: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(super) phase: Option<&'static str>,
}

mod board;
mod console;
mod flow;
mod list;
mod person;
mod plan;
mod presses;
mod refusals;
mod releases;
mod report;
mod skills;
mod view;

pub(super) use self::board::*;
pub(super) use self::console::*;
pub(super) use self::flow::*;
pub(super) use self::list::*;
pub(super) use self::person::*;
pub(super) use self::plan::*;
pub(super) use self::presses::*;
pub(super) use self::refusals::*;
pub(super) use self::releases::*;
pub(super) use self::report::*;
/// The plugins the sample serves are named by the routes too, so
/// `Plugins` keeps the `pub` it had before the split; the rest of the
/// skills module is re-exported at the module's own width.
pub use self::skills::Plugins;
pub(super) use self::skills::{SHAPED_SAID, SentSkills, sample_skills};
pub(super) use self::view::*;
