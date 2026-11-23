//! The tests of decide's state: industry's state words and what Obeya makes
//! of them.

use obeya::decide::{self, Stage};
use serde_json::json;

#[test]
fn stages_follow_industry_kinds() {
    for (kind, stage) in [
        ("queued", Stage::Queue),
        ("waits", Stage::Queue),
        ("blocked", Stage::Queue),
        ("held", Stage::Queue),
        ("not_ready", Stage::Idea),
        ("planning", Stage::Plan),
        ("running", Stage::Build),
        ("refreshing", Stage::Build),
        ("in_review", Stage::Review),
        ("needs_person", Stage::Stop),
        ("question", Stage::Stop),
        ("done", Stage::Ship),
    ] {
        assert_eq!(decide::stage(kind), Some(stage), "{kind}");
    }
    assert_eq!(decide::stage("something new"), None);
    assert!(
        decide::own_frozen("planning")
            && decide::own_frozen("running")
            && decide::own_frozen("refreshing")
    );
    assert!(!decide::own_frozen("in_review"));
    assert_eq!(decide::stage_name("running"), "Production");
    assert_eq!(decide::stage_name("question"), "Waits on you");
    // A word Obeya does not know is its own name (D28); what is not a word
    // is unreadable.
    assert_eq!(decide::stage_name("bogus"), "bogus");
    assert_eq!(decide::stage_name("bo<gus>"), "Unreadable");
}

#[test]
fn a_ticket_not_ready_yet_is_at_idea() {
    // D22: a ticket not in line yet, as one waiting for its go-ahead, is at
    // Idea; its status line still says it waits on the person.
    assert_eq!(decide::stage("not_ready"), Some(Stage::Idea));
    assert_eq!(Stage::Idea.word(), "idea");
    assert_eq!(Stage::parse("idea"), Some(Stage::Idea));
    assert_eq!(Stage::ALL[0], Stage::Idea);
    assert_eq!(serde_json::to_value(Stage::Idea).unwrap(), json!("idea"));
    assert_eq!(decide::stage_name("not_ready"), "Waits on you");
    assert_eq!(decide::state_words("not_ready"), "waiting for a go-ahead");
    assert_eq!(Stage::parse("proto"), None);
}

#[test]
fn a_frozen_part_says_its_epic_is_being_worked_on() {
    assert_eq!(decide::frozen_while("planning"), "its blueprint is drawn");
    assert_eq!(decide::frozen_while("running"), "it is being built");
    assert_eq!(decide::frozen_while("refreshing"), "it is being built");
    assert_eq!(
        decide::frozen_while("queued"),
        "its epic is being worked on"
    );
}

#[test]
fn a_session_is_open_while_the_blueprint_is_drawn_or_its_question_waits() {
    assert!(decide::blueprint_open("planning"));
    assert!(decide::blueprint_open("question"));
    for k in [
        "queued",
        "not_ready",
        "running",
        "in_review",
        "needs_person",
        "done",
    ] {
        assert!(!decide::blueprint_open(k), "{k}");
    }
    assert_eq!(
        decide::session_text(443),
        "#443's blueprint session is open, and the planner does not read the ticket's text again until it ends, so a change to the text reaches only a later refine or build. Reply to the planner sends it your words instead."
    );
}

#[test]
fn frozen_is_read_from_the_view_before_an_older_list() {
    // The person took the label off: the view says the question waits,
    // while a list read before still says planning.
    assert!(!decide::frozen_now("question", Some((true, "planning"))));
    assert!(decide::frozen_now("planning", Some((false, "question"))));
    // Frozen through its epic: the list says so, and the view cannot.
    assert!(decide::frozen_now("queued", Some((true, "queued"))));
    assert!(!decide::frozen_now("queued", None));
    assert_eq!(
        decide::own_names("Press Ask for a plan, or ask for a plan later."),
        "Press Ask for a blueprint, or ask for a blueprint later."
    );
}
