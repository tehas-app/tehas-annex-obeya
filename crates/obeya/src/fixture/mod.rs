//! The fixture world (spec section 13): the real program with industry, the
//! model and the person's store replaced by the prototype's sample data, its
//! timings and its canned answers. For the oracle, and for the owner to
//! click through. `tehas-obeya serve --fixture` only; nothing here is
//! reachable in a real Obeya.

use std::time::Duration;

mod data;
mod model;
mod releases;
mod sent;
mod state;
mod world;

pub use self::data::{
    BLUEPRINTED, Blueprint, CHANGES_UNREAD, LEFT_OUT, ROW_UNREAD, Rolling, Sample, append_agreed,
    asks, bp_question, short_title, urgent,
};
pub use self::model::{FixtureMemory, FixtureModel, OTHER_CHAT, OTHER_SAID, seed, site};
pub use self::sent::Plugins;
pub use self::world::{FixtureIndustry, World};

pub const FACTORY: &str = "acme-web";

pub const LOGIN: &str = "alice";

const PRESS: Duration = Duration::from_millis(800);

const FILING: Duration = Duration::from_millis(1100);

const MOVES_AFTER: Duration = Duration::from_millis(1600);

const CHOICE: Duration = Duration::from_millis(350);

/// The prototype proposes a plan at once; a short wait still shows the press
/// is busy, and a reload of a proposed plan shows it within the oracle's look.
const PLAN: Duration = Duration::from_millis(200);

const CAP: usize = 10;

/// The release Auto release fills, the only one with a cap.
const NEXT: usize = 1;
