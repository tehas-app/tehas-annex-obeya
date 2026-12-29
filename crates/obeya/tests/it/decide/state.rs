//! The tests of decide's state: industry's state words and what Obeya makes
//! of them.

use obeya_core::decide::{self, state::Stage};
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
        assert_eq!(decide::state::stage(kind), Some(stage), "{kind}");
    }
    assert_eq!(decide::state::stage("something new"), None);
    assert!(
        decide::state::own_frozen("planning")
            && decide::state::own_frozen("running")
            && decide::state::own_frozen("refreshing")
    );
    assert!(!decide::state::own_frozen("in_review"));
    assert_eq!(decide::state::stage_name("running"), "Production");
    assert_eq!(decide::state::stage_name("question"), "Waits on you");
    // A word Obeya does not know is its own name (D28); what is not a word
    // is unreadable.
    assert_eq!(decide::state::stage_name("bogus"), "bogus");
    assert_eq!(decide::state::stage_name("bo<gus>"), "Unreadable");
}

#[test]
fn a_ticket_not_ready_yet_is_at_idea() {
    // D22: a ticket not in line yet, as one waiting for its go-ahead, is at
    // Idea; its status line still says it waits on the person.
    assert_eq!(decide::state::stage("not_ready"), Some(Stage::Idea));
    assert_eq!(Stage::Idea.word(), "idea");
    assert_eq!(Stage::parse("idea"), Some(Stage::Idea));
    assert_eq!(Stage::ALL[0], Stage::Idea);
    assert_eq!(serde_json::to_value(Stage::Idea).unwrap(), json!("idea"));
    assert_eq!(decide::state::stage_name("not_ready"), "Waits on you");
    assert_eq!(
        decide::state::state_words("not_ready"),
        "waiting for a go-ahead"
    );
    assert_eq!(Stage::parse("proto"), None);
}

#[test]
fn a_frozen_part_says_its_epic_is_being_worked_on() {
    assert_eq!(
        decide::state::frozen_while("planning"),
        "its blueprint is drawn"
    );
    assert_eq!(decide::state::frozen_while("running"), "it is being built");
    assert_eq!(
        decide::state::frozen_while("refreshing"),
        "it is being built"
    );
    assert_eq!(
        decide::state::frozen_while("queued"),
        "its epic is being worked on"
    );
}

#[test]
fn a_session_is_open_while_the_blueprint_is_drawn_or_its_question_waits() {
    assert!(decide::state::blueprint_open("planning"));
    assert!(decide::state::blueprint_open("question"));
    for k in [
        "queued",
        "not_ready",
        "running",
        "in_review",
        "needs_person",
        "done",
    ] {
        assert!(!decide::state::blueprint_open(k), "{k}");
    }
    assert_eq!(
        decide::text::session_text(443),
        "#443's blueprint session is open, and the planner does not read the ticket's text again until it ends, so a change to the text reaches only a later blueprint or build. Reply to the planner sends it your words instead."
    );
}

#[test]
fn frozen_is_read_from_the_view_before_an_older_list() {
    // The person took the label off: the view says the question waits,
    // while a list read before still says planning.
    assert!(!decide::state::frozen_now(
        "question",
        Some((true, "planning"))
    ));
    assert!(decide::state::frozen_now(
        "planning",
        Some((false, "question"))
    ));
    // Frozen through its epic: the list says so, and the view cannot.
    assert!(decide::state::frozen_now("queued", Some((true, "queued"))));
    assert!(!decide::state::frozen_now("queued", None));
    assert_eq!(
        decide::presses::own_names("Press Ask for a plan, or ask for a plan later."),
        "Press Ask for a blueprint, or ask for a blueprint later."
    );
}

#[test]
fn each_stage_word_is_read_back_and_named() {
    let words: Vec<&str> = Stage::ALL.iter().map(|s| s.word()).collect();
    assert_eq!(Stage::WORDS.to_vec(), words);
    for s in Stage::ALL {
        assert_eq!(Stage::parse(s.word()), Some(s));
    }
    assert_eq!(Stage::Review.name(), decide::state::stage_name("in_review"));
    assert_eq!(Stage::Queue.name(), "In line");
    assert_eq!(decide::state::stage_name("question"), "Waits on you");
}

#[test]
fn only_a_held_ticket_keeps_its_says() {
    use decide::state::is_held;
    assert!(is_held("held"));
    for kind in ["queued", "waits", "blocked", "", "HELD"] {
        assert!(!is_held(kind), "{kind}");
    }
}

#[test]
fn a_ticket_waits_on_an_answer_a_person_or_a_go_ahead() {
    use decide::state::{Wait, waits_on};
    assert_eq!(waits_on("question"), Some(Wait::Answer));
    assert_eq!(waits_on("needs_person"), Some(Wait::Person));
    assert_eq!(waits_on("not_ready"), Some(Wait::GoAhead));
    for kind in [
        "queued",
        "planning",
        "running",
        "in_review",
        "done",
        "held",
        "x",
    ] {
        assert_eq!(waits_on(kind), None, "{kind}");
    }
    assert_eq!(Wait::Answer.text(), "A question waits for an answer");
    assert_eq!(Wait::Person.text(), "Stopped, waiting for a person");
    assert_eq!(Wait::GoAhead.text(), "Ready for your go-ahead");
}

#[test]
fn a_state_kind_keeps_its_word() {
    use decide::state::Kind;
    for word in [
        "queued",
        "waits",
        "blocked",
        "held",
        "not_ready",
        "in_review",
        "planning",
        "running",
        "refreshing",
        "needs_person",
        "question",
        "done",
        "phase",
    ] {
        let k = Kind::of(word);
        assert!(!matches!(k, Kind::Other(_) | Kind::Plugin(_)), "{word}");
        assert_eq!(k.word(), word);
    }
    // A plugin's phase and an unknown word are kept as they came (D28, D32).
    assert_eq!(
        Kind::of("tehas:p-audit-review"),
        Kind::Plugin("tehas:p-audit-review".to_owned())
    );
    assert_eq!(
        Kind::of("tehas:p-audit-review").word(),
        "tehas:p-audit-review"
    );
    for word in ["triage", "", "HELD", "tehas:p-"] {
        assert_eq!(Kind::of(word), Kind::Other(word.to_owned()), "{word}");
        assert_eq!(Kind::of(word).word(), word);
    }
}

#[test]
fn a_board_stage_keeps_its_word() {
    use decide::state::BoardStage;
    for word in ["open", "review", "underway", "finished"] {
        assert_eq!(BoardStage::of(word).map(BoardStage::word), Some(word));
    }
    // A word industry's board does not write is never guessed.
    for word in ["", "Finished", "done", "ship", "in_review"] {
        assert_eq!(BoardStage::of(word), None, "{word}");
    }
}
