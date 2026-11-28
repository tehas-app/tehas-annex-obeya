//! The library items tehas-e2e reads through (its `tests/obeya_seam.rs`).
//! Each is named here at its own crate's path and in the shape e2e uses,
//! so a move, a rename or a narrower signature fails this build first, and
//! e2e hears of it before the change lands rather than after. The items
//! live in the crates that own them: e2e names the crates since tehas-e2e
//! #53, and the shell re-exported nothing of them since OB-19.

/// What tehas-e2e names, at the crates themselves (`obeya_core::`,
/// `obeya_port::`, `obeya_adapters::`). A split inside a crate may not
/// move a path out from under that test: what it names is pinned here at
/// its own crate, so the move fails this build first.
#[test]
fn the_crates_themselves_keep_the_paths_tehas_e2e_reads() {
    use std::borrow::Cow;

    use obeya_adapters::industry::http::HttpIndustry;
    use obeya_core::answers::{self, Answered, Tickets, View, ViewState};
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
    let _: fn(u16, &[u8]) -> Result<answers::Ticket, Fail> = obeya_adapters::industry::read::ticket;
    let _: fn(&serde_json::Value) -> Option<Tickets> = obeya_core::answers::read::<Tickets>;
    let _: fn(&serde_json::Value) -> Option<View> = obeya_core::answers::read::<View>;
    let _: fn(&ViewState) -> String = ViewState::obeya_kind;
    let _: fn(&ViewState) -> String = ViewState::stage_name;
    let _: fn(&ViewState) -> bool = ViewState::own_frozen;

    // The ticket answer: its raw document, and the view it reads as.
    fn doc(t: &answers::Ticket) -> Option<serde_json::Value> {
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

    // The decide ticket, as e2e reads its fields.
    fn shape(t: &Ticket) -> (u64, &str, Option<Stage>, bool) {
        (t.n, t.kind.as_str(), t.stage, t.frozen)
    }
    let _ = shape;

    // `tickets_from`'s shape, as e2e calls it.
    type TicketsFrom = fn(&Tickets, &Places) -> (Vec<Ticket>, Option<String>);
    let _: TicketsFrom = tickets::tickets_from;
    let _ = Places::default();
    let _: fn(&str) -> Cow<'_, str> = state::stage_name;
    let _: fn(&str) -> Option<&str> = state::other_stage;
    let _ = Stage::Queue;
}
