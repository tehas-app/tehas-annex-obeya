//! The library items tehas-e2e reads Obeya through (its `tests/obeya_seam.rs`).
//! Each is named here by the path and the shape e2e uses, so a move, a
//! rename or a narrower signature fails this build first, and e2e hears of
//! it before the change lands rather than after.

use std::borrow::Cow;

use obeya::answers::{self, Answered, Tickets, View, ViewState};
use obeya::decide::releases::Places;
use obeya::decide::state::{self, Stage};
use obeya::decide::tickets::{self, Ticket};
use obeya::industry::{self, Fail, HttpIndustry, Industry, On};
use serde_json::Value;

/// `tickets_from`'s shape, as e2e calls it.
type TicketsFrom = fn(&Tickets, &Places) -> (Vec<Ticket>, Option<String>);

#[test]
fn the_items_tehas_e2e_reads_keep_their_paths_and_shapes() {
    let _: fn(&str, &str, obeya::Secret) -> Result<HttpIndustry, String> = HttpIndustry::new;
    let _ = obeya::Secret::new("k");
    let _ = <HttpIndustry as Industry>::take;
    let _ = <HttpIndustry as Industry>::me;
    let _ = <HttpIndustry as Industry>::tickets;
    let _ = <HttpIndustry as Industry>::ticket;
    let _ = On {
        session: "s",
        factory: "f",
    };

    let _: fn(u16, &[u8]) -> Result<Tickets, Fail> = industry::read::tickets;
    let _ = industry::read::ticket;
    let _: fn(&Value) -> Option<Tickets> = answers::read::<Tickets>;
    let _: fn(&Value) -> Option<View> = answers::read::<View>;
    let _: fn(&ViewState) -> String = ViewState::obeya_kind;
    let _: fn(&ViewState) -> String = ViewState::stage_name;
    let _: fn(&ViewState) -> bool = ViewState::own_frozen;

    let _: TicketsFrom = tickets::tickets_from;
    let _ = Places::default();
    let _: fn(&str) -> Cow<'_, str> = state::stage_name;
    let _: fn(&str) -> Option<&str> = state::other_stage;
    let _ = Stage::Queue;

    // The ticket answer: its raw document, and the view it reads as.
    fn doc(t: &answers::Ticket) -> Option<Value> {
        t.doc.read()
    }
    let _ = doc;
    let _: fn(answers::Ticket) -> Result<Answered<View>, Fail> = answers::Ticket::read;
    fn view(a: &Answered<View>) -> &ViewState {
        &a.read.state
    }
    let _ = view;
    // The issue numbers e2e matches on: a listed row's and the view's.
    fn issues(t: &Tickets, v: &View) -> (Vec<u64>, u64) {
        (t.tickets.iter().map(|r| r.issue).collect(), v.issue)
    }
    let _ = issues;

    fn shape(t: &Ticket) -> (u64, &str, Option<Stage>, bool) {
        (t.n, t.kind.as_str(), t.stage, t.frozen)
    }
    let _ = shape;
}

/// The same items at the crates themselves, as tehas-e2e pull request 53
/// reads them (`obeya_core::`, `obeya_port::`, `obeya_adapters::`), not
/// through the shell's re-exports. A split inside a crate may not move a
/// path out from under that test: what it names is pinned here at its own
/// crate, so the move fails this build first.
#[test]
fn the_crates_themselves_keep_the_paths_tehas_e2e_reads() {
    use std::borrow::Cow;

    use obeya_adapters::industry::http::HttpIndustry;
    use obeya_core::answers::{Tickets, View};
    use obeya_core::decide::releases::Places;
    use obeya_core::decide::state::{self, Stage};
    use obeya_core::decide::tickets::{self, Ticket};
    use obeya_core::outcomes::Fail;
    use obeya_port::industry::{Industry, On};

    let _: fn(&str, &str, obeya_port::Secret) -> Result<HttpIndustry, String> = HttpIndustry::new;
    let _ = obeya_port::Secret::new("k");
    let _ = <HttpIndustry as Industry>::take;
    let _ = <HttpIndustry as Industry>::me;
    let _ = <HttpIndustry as Industry>::tickets;
    let _ = <HttpIndustry as Industry>::ticket;
    let _ = On {
        session: "s",
        factory: "f",
    };
    let _: fn(u16, &[u8]) -> Result<Tickets, Fail> = obeya_adapters::industry::read::tickets;
    let _: fn(u16, &[u8]) -> Result<obeya_core::answers::Ticket, Fail> =
        obeya_adapters::industry::read::ticket;
    let _: fn(&serde_json::Value) -> Option<Tickets> = obeya_core::answers::read::<Tickets>;
    let _: fn(&serde_json::Value) -> Option<View> = obeya_core::answers::read::<View>;
    // The module's alias above names the shell's re-exports; this test
    // holds the same shape to the crate's own path, hence its own alias.
    type TicketsFrom = fn(&Tickets, &Places) -> (Vec<Ticket>, Option<String>);
    let _: TicketsFrom = tickets::tickets_from;
    let _ = Places::default();
    let _: fn(&str) -> Cow<'_, str> = state::stage_name;
    let _: fn(&str) -> Option<&str> = state::other_stage;
    let _ = Stage::Queue;
}
