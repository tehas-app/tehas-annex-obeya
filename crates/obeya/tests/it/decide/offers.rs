//! The tests of decide's offers: what one answer of the helper may offer,
//! from the ticket and the chat as read.

use obeya_core::answers::{self, Pin, Verbatim};
use obeya_core::asks::{DraftKind, PressKind};
use obeya_core::decide::filing::Shape;
use obeya_core::decide::offers::{self, No};
use obeya_core::decide::releases::Slot;
use obeya_core::decide::skills::Shaping;
use obeya_core::decide::tickets::Ticket;
use obeya_core::decide::{self, text};
use serde_json::{Value, json};

/// Ticket `n` of the shared sample: epic 415 and its parts 418 and 419
/// are frozen while 419 is built, 431 waits on a person in the next
/// release, 457 is queued in none.
fn ticket(n: u64) -> Ticket {
    let (list, _) =
        crate::common::tickets_in(&crate::common::tickets(), &crate::common::places()).unwrap();
    list.into_iter().find(|t| t.n == n).unwrap()
}

/// A ticket's view as read, from industry's answer `v`.
fn read(v: &Value) -> answers::Ticket {
    answers::Ticket {
        view: answers::read(v),
        doc: Verbatim::parse(v.to_string().as_bytes()).unwrap(),
    }
}

fn error(r: Result<impl std::fmt::Debug, No>) -> String {
    r.unwrap_err().error
}

#[test]
fn an_answer_makes_three_proposals_one_point_and_one_change() {
    assert!(offers::room(0).is_ok() && offers::room(2).is_ok());
    assert_eq!(
        error(offers::room(3)),
        "three proposals are enough for one answer"
    );
    assert!(offers::one_point(false).is_ok());
    assert_eq!(
        error(offers::one_point(true)),
        "one point for the text is enough for one answer"
    );
    assert!(offers::one_change(false).is_ok());
    assert_eq!(
        error(offers::one_change(true)),
        "one change to the text is enough for one answer"
    );
}

#[test]
fn choices_are_one_to_three_short_lines_trimmed() {
    assert_eq!(
        offers::choices(&[" Yes ", "", "No"]).unwrap(),
        ["Yes", "No"]
    );
    let refused = "give one to three choices of at most 60 characters each";
    assert_eq!(error(offers::choices(&[])), refused);
    assert_eq!(error(offers::choices(&["  "])), refused);
    assert_eq!(error(offers::choices(&["a", "b", "c", "d"])), refused);
    let long = "x".repeat(offers::CHOICE_CHARS + 1);
    assert_eq!(error(offers::choices(&[long.as_str()])), refused);
    let full = "x".repeat(offers::CHOICE_CHARS);
    assert!(offers::choices(&[full.as_str(), "b", "c"]).is_ok());
}

#[test]
fn a_chat_changes_its_own_ticket_or_a_ticket_of_its_epic() {
    assert!(offers::here(Some(418), &ticket(418)));
    // 418 is a part of epic 415: the epic's chat may change it.
    assert!(offers::here(Some(415), &ticket(418)));
    assert!(!offers::here(Some(431), &ticket(418)));
    assert!(!offers::here(None, &ticket(418)));
}

#[test]
fn frozen_work_is_not_held_moved_up_or_held_in_a_shaped_turn() {
    let plain = Shaping::default();
    assert_eq!(
        error(offers::press_on(&ticket(419), PressKind::Hold, &plain)),
        "the ticket is frozen while it or its epic is being blueprinted or built, so it is not held"
    );
    assert_eq!(
        error(offers::press_on(&ticket(419), PressKind::Top, &plain)),
        "work in progress is never pulled from the production line, so it is not offered a move"
    );
    assert!(offers::press_on(&ticket(419), PressKind::Retry, &plain).is_ok());
    assert!(offers::press_on(&ticket(431), PressKind::Hold, &plain).is_ok());
    let shaped = Shaping {
        labels: vec!["Audit".to_owned()],
        ..Shaping::default()
    };
    assert_eq!(
        error(offers::press_on(&ticket(431), PressKind::Hold, &shaped)),
        decide::skills::shaped_refused(431, &shaped.labels)
    );
    assert!(offers::press_on(&ticket(431), PressKind::Top, &shaped).is_ok());
}

#[test]
fn a_press_says_what_it_carries() {
    let one_line = "a hold needs a reason of one line";
    assert_eq!(
        offers::hold_reason(Some("  Waits on legal ")).unwrap(),
        "Waits on legal"
    );
    assert_eq!(error(offers::hold_reason(None)), one_line);
    assert_eq!(error(offers::hold_reason(Some("  "))), one_line);
    let long = "x".repeat(decide::limits::HOLD_REASON_CHARS + 1);
    assert_eq!(error(offers::hold_reason(Some(&long))), one_line);
    assert_eq!(
        offers::answer_choice(Some("Per account")).unwrap(),
        "Per account"
    );
    assert_eq!(
        error(offers::answer_choice(None)),
        "an answer needs one of the question's choices"
    );
    let w = "Count per account.".to_owned();
    assert_eq!(offers::reply_words(Some(&w)).unwrap(), &w);
    assert_eq!(
        error(offers::reply_words(None)),
        "a reply to the planner needs the person's own words"
    );
    assert!(offers::reply_own("Count per account.", &["Count per account."]).is_ok());
    assert_eq!(
        error(offers::reply_own(
            "Count per address.",
            &["Count per account."]
        )),
        "a reply to the planner carries only the person's own words, quoted as they wrote them in this chat"
    );
    assert_eq!(
        offers::press_label(PressKind::Hold, Some("legal"), Some("w"), Some("c")),
        decide::presses::press_label(PressKind::Hold, Some("legal"))
    );
    assert_eq!(
        offers::press_label(PressKind::Reply, Some("legal"), Some("w"), Some("c")),
        decide::presses::press_label(PressKind::Reply, Some("w"))
    );
    assert_eq!(
        offers::press_label(PressKind::Answer, Some("legal"), Some("w"), Some("c")),
        "c"
    );
}

#[test]
fn a_press_is_checked_against_the_view_as_read() {
    let actions = json!([
        {"kind": "retry", "text": "Try again", "enabled": false, "why": "it is running"},
        {"kind": "reply", "text": "Reply to the planner", "enabled": true, "why": null},
    ]);
    let mut v = crate::common::view(418, "question", "Waiting on an answer", actions);
    v["question"] =
        json!({"answers": [{"label": "Per account", "choice": "option:1"}], "why": null});
    let got = read(&v);
    // A press the view lists is offered as the view has it.
    let retry = offers::press_checked(PressKind::Retry, None, Some(&got)).unwrap();
    assert!(!retry.enabled);
    assert_eq!(
        retry.why.as_deref(),
        Some(obeya_core::plain::sentence("it is running").as_str())
    );
    // One it does not list, or none read with no session, is pressable.
    let top = offers::press_checked(PressKind::Top, None, Some(&got)).unwrap();
    assert_eq!((top.enabled, top.why), (true, None));
    assert!(
        offers::press_checked(PressKind::Top, None, None)
            .unwrap()
            .enabled
    );
    // A reply needs the planner's question; an answer one of its labels.
    assert!(offers::press_checked(PressKind::Reply, None, Some(&got)).is_ok());
    assert_eq!(
        error(offers::press_checked(PressKind::Reply, None, None)),
        "no question of the planner waits for a reply"
    );
    assert!(offers::press_checked(PressKind::Answer, Some("Per account"), Some(&got)).is_ok());
    let word_for_word = "give one of the question's choices word for word";
    assert_eq!(
        error(offers::press_checked(
            PressKind::Answer,
            Some("per account"),
            Some(&got)
        )),
        word_for_word
    );
    assert_eq!(
        error(offers::press_checked(
            PressKind::Answer,
            Some("Per account"),
            None
        )),
        word_for_word
    );
    // A press that waits for the factory is not offered again (D16).
    v["pending"] =
        json!({"kind": "answer", "choice": "option:1", "by": "alice", "at": 1, "stale": false});
    let waits = read(&v);
    let no =
        offers::press_checked(PressKind::Answer, Some("Per account"), Some(&waits)).unwrap_err();
    let what = decide::presses::pending_said(PressKind::Answer, Some("Per account"));
    assert_eq!(
        no.error,
        format!("{} {what}", decide::presses::SENT_ALREADY)
    );
    assert_eq!(no.say.as_deref(), Some(what.as_str()));
    assert!(no.next.is_some());
    // One gone stale may be offered again.
    v["pending"]["stale"] = json!(true);
    assert!(offers::press_checked(PressKind::Answer, Some("Per account"), Some(&read(&v))).is_ok());
}

#[test]
fn a_move_takes_the_whole_epic_and_never_work_in_progress() {
    assert_eq!(
        error(offers::move_of(&ticket(419), Slot::Next, false)),
        "work in progress is never pulled from the production line"
    );
    assert_eq!(
        offers::move_of(&ticket(431), Slot::Backlog, false).unwrap(),
        Pin::Issue(431)
    );
    assert_eq!(
        offers::move_of(&ticket(457), Slot::Current, false).unwrap(),
        Pin::Issue(457)
    );
    // A part of an epic moves the epic; an epic goes to the current
    // release only from it.
    let mut part = ticket(457);
    part.epic = Some(415);
    part.release = Some("current".to_owned());
    assert_eq!(
        offers::move_of(&part, Slot::Next, false).unwrap(),
        Pin::Epic(415)
    );
    assert_eq!(
        offers::move_of(&part, Slot::Current, false).unwrap(),
        Pin::Epic(415)
    );
    part.release = Some("next".to_owned());
    assert_eq!(
        error(offers::move_of(&part, Slot::Current, false)),
        decide::releases::epic_refused(Some(415), Some(Slot::Next), Slot::Current).unwrap()
    );
    // With the releases unread, only an epic's move to current waits on
    // them (OB-108): it is refused as unread, never guessed.
    assert_eq!(
        error(offers::move_of(&part, Slot::Current, true)),
        offers::PLACES_UNREAD
    );
    assert_eq!(
        offers::move_of(&part, Slot::Next, true).unwrap(),
        Pin::Epic(415)
    );
    let mut epic = ticket(457);
    epic.is_epic = true;
    assert_eq!(
        offers::move_of(&epic, Slot::Backlog, false).unwrap(),
        Pin::Epic(457)
    );
    assert_eq!(
        offers::move_label(Slot::Current),
        "Move it to the current release, as a patch"
    );
    assert_eq!(
        offers::move_label(Slot::Next),
        "Move it to the next release"
    );
    assert_eq!(offers::move_label(Slot::Backlog), "Move it to the backlog");
}

#[test]
fn a_point_and_a_change_go_to_this_chats_open_ticket() {
    let free = ticket(431);
    assert_eq!(
        offers::point_on(&free, true, Some(" One  point. ")).unwrap(),
        "One point."
    );
    assert_eq!(
        error(offers::point_on(&free, false, Some("One point."))),
        "only this chat's ticket, or a ticket of its epic, takes a point from it"
    );
    assert_eq!(
        error(offers::point_on(&free, true, None)),
        "give the point as one or two plain sentences of at most 500 characters"
    );
    assert!(offers::change_on(&free, true).is_ok());
    assert_eq!(
        error(offers::change_on(&free, false)),
        "only this chat's ticket, or a ticket of its epic, is changed from it"
    );
    // Frozen work keeps its text: a change is kept for later, a point not.
    let frozen = ticket(419);
    let point = offers::point_on(&frozen, true, Some("x")).unwrap_err();
    assert_eq!(point.error, text::text_frozen(419, &frozen.kind));
    assert_eq!(point.next, None);
    let change = offers::change_on(&frozen, true).unwrap_err();
    assert_eq!(change.error, text::text_frozen(419, &frozen.kind));
    assert!(change.next.is_some_and(|n| n.contains("keep_for_later")));
    // An open blueprint session reads the text only when it begins (D16).
    let mut asking = ticket(457);
    asking.kind = "question".to_owned();
    for no in [
        offers::point_on(&asking, true, Some("x")).unwrap_err(),
        offers::change_on(&asking, true).unwrap_err(),
    ] {
        assert_eq!(no.error, text::session_text(457));
        assert_eq!(no.next, Some(offers::ANSWER_THE_PLANNER));
    }
}

#[test]
fn a_change_is_the_persons_to_make_and_changes_something() {
    let mut v = crate::common::view(431, "needs_person", "Stopped, needs a person", json!([]));
    v["text"] = json!("Old text.");
    let view: answers::View = answers::read(&v).unwrap();
    assert_eq!(
        error(offers::change_of(431, &view, None, Some("New text."))),
        text::not_yours(431)
    );
    v["walk"]["may_change"] = json!(true);
    let view: answers::View = answers::read(&v).unwrap();
    let edit = offers::change_of(431, &view, None, Some("New text.")).unwrap();
    assert_eq!(
        (edit.title.as_str(), edit.body.as_str()),
        ("Ticket 431", "New text.")
    );
    assert_eq!(
        error(offers::change_of(431, &view, None, Some("Old text."))),
        text::edit_of("Ticket 431", "Old text.", None, "Old text.").unwrap_err()
    );
}

#[test]
fn a_draft_is_an_idea_or_a_problem_of_a_titled_shape() {
    assert_eq!(
        offers::draft_of("idea", "Faster", "", &[]).unwrap().1,
        Shape::One
    );
    assert_eq!(
        error(offers::draft_of("wish", "Faster", "", &[])),
        "a draft is an idea or a problem"
    );
    assert_eq!(
        error(offers::draft_of("idea", "", "", &[])),
        text::title_refused()
    );
    let long = "x".repeat(text::TEXT_CHARS + 1);
    assert_eq!(
        error(offers::draft_of("idea", "Faster", &long, &[])),
        "the body is too long"
    );
    assert_eq!(
        error(offers::draft_of(
            "idea",
            "Faster",
            "",
            &[("", "b"), ("t", "b")]
        )),
        format!(
            "give each sub-ticket a title of one line, at most {} characters",
            text::TITLE_CHARS
        )
    );
    assert_eq!(
        error(offers::draft_of(
            "idea",
            "Faster",
            "",
            &[("t", &long), ("t", "b")]
        )),
        "a sub-ticket's body is too long"
    );
    let part = "What: one part.\n\nDone when: it is done.";
    assert_eq!(
        offers::draft_of("idea", "Faster", "", &[("a", part), ("b", part)])
            .unwrap()
            .1,
        Shape::Epic(2)
    );
    // The filing's own rules come after the draft's.
    assert_eq!(
        offers::draft_of("problem", "Broken", "", &[("a", part), ("b", part)])
            .map(|(_, s)| s)
            .map_err(|n| n.error),
        decide::filing::draft_shape(DraftKind::Problem, &[("a", part), ("b", part)])
            .map_err(str::to_owned)
    );
    assert_eq!(offers::shape_said(Shape::One), "one ticket");
    assert_eq!(offers::shape_said(Shape::Epic(3)), "an epic of 3 tickets");
}

#[test]
fn a_draft_is_filed_under_an_epic_or_a_ticket_with_parts() {
    assert!(offers::takes_parts(&ticket(415)));
    assert!(!offers::takes_parts(&ticket(418)));
    assert!(!offers::takes_parts(&ticket(431)));
}

#[test]
fn a_pending_that_does_not_read_refuses_the_press() {
    // A view that reads whole until its `pending` arrives off-shape is no
    // view at all: a press the factory may already have is never offered
    // again from a guess (rule 4, OB-46).
    let actions = json!([
        {"kind": "retry", "text": "Try again", "enabled": true, "why": null},
    ]);
    let mut v = crate::common::view(418, "question", "Waiting on an answer", actions);
    v["question"] =
        json!({"answers": [{"label": "Per account", "choice": "option:1"}], "why": null});
    // A pending that is there and does not read: no `stale`.
    v["pending"] = json!({"kind": "answer", "choice": null, "by": "alice", "at": 1});
    let got = read(&v);
    assert!(got.view.is_none());
    let unreadable = "that ticket's view could not be read";
    assert_eq!(
        error(offers::press_checked(PressKind::Retry, None, Some(&got))),
        unreadable
    );
    assert_eq!(
        error(offers::press_checked(
            PressKind::Answer,
            Some("Per account"),
            Some(&got)
        )),
        unreadable
    );
    // A document that reads as no view at all is refused the same way:
    // its actions and its question are not read by key from it anymore.
    let v = json!({
        "actions": [
            {"kind": "retry", "enabled": true, "why": null},
        ],
        "question": {"answers": [{"label": "Per account", "choice": "option:1"}], "why": null},
    });
    let got = read(&v);
    assert!(got.view.is_none());
    assert_eq!(
        error(offers::press_checked(PressKind::Retry, None, Some(&got))),
        unreadable
    );
    assert_eq!(
        error(offers::press_checked(
            PressKind::Answer,
            Some("Per account"),
            Some(&got)
        )),
        unreadable
    );
}
