//! The tests of decide's presses: presses on a ticket: their words and
//! labels, a press that waits (D16), the helper's names for them.

use obeya_core::asks::PressKind;
use obeya_core::decide::{blueprint, presses};

#[test]
fn words() {
    assert_eq!(presses::press_words(PressKind::Retry), "try again");
    assert_eq!(
        presses::press_label(PressKind::Answer, Some("Per account")),
        "Per account"
    );
    assert_eq!(
        presses::press_label(PressKind::Hold, Some("Waiting for the vendor")),
        "Hold, saying: Waiting for the vendor"
    );
    // The helper's buttons read as the ticket view's own presses.
    assert_eq!(presses::press_label(PressKind::Refine, None), "Refine");
    assert_eq!(
        presses::press_label(PressKind::Release, None),
        "Lift the hold"
    );
    assert!(presses::frozen_refuses(PressKind::Hold) && !presses::frozen_refuses(PressKind::Retry));
}

#[test]
fn an_answer_speaks_of_a_press_only_by_a_button_or_a_named_press() {
    use obeya_core::decide::presses::speaks_of_press;
    for yes in [
        "Press \"Lift the hold\" to put #431 back in the line.",
        "Press Refine to have #94 rewritten.",
        "The buttons are underneath.",
        "You can click Approve when ready.",
        "Tap \u{201c}Try again\u{201d} below.",
    ] {
        assert!(speaks_of_press(yes), "{yes}");
    }
    for no in [
        "The press release went out on Monday.",
        "Under pressure the check took longer.",
        "#431 is paused; a person needs to look at it.",
        "Pressing matters first: the review waits.",
    ] {
        assert!(!speaks_of_press(no), "{no}");
    }
}

// ------------------------------------- frozen work: where it is, how long

#[test]
fn the_rules_of_a_press_that_waits_and_of_a_reply() {
    let p = |kind: PressKind, label: Option<&'static str>, stale: bool| presses::Waiting {
        kind,
        label,
        stale,
    };
    let end = p(PressKind::Answer, Some(blueprint::END_SESSION), false);
    assert!(presses::waits_already(
        Some(&end),
        PressKind::Answer,
        Some(blueprint::END_SESSION)
    ));
    assert!(!presses::waits_already(
        Some(&end),
        PressKind::Answer,
        Some(blueprint::UPDATE_ISSUE)
    ));
    assert!(!presses::waits_already(Some(&end), PressKind::Reply, None));
    // An answer whose word the question no longer offers is no label's.
    assert!(!presses::waits_already(
        Some(&p(PressKind::Answer, None, false)),
        PressKind::Answer,
        None
    ));
    assert!(!presses::waits_already(
        None,
        PressKind::Answer,
        Some(blueprint::END_SESSION)
    ));
    // A stale press may be made again; a second reply is the same press.
    let stale = p(PressKind::Answer, Some(blueprint::END_SESSION), true);
    assert!(!presses::waits_already(
        Some(&stale),
        PressKind::Answer,
        Some(blueprint::END_SESSION)
    ));
    assert!(presses::waits_already(
        Some(&p(PressKind::Reply, None, false)),
        PressKind::Reply,
        None
    ));
    assert_eq!(
        presses::pending_said(PressKind::Answer, Some(blueprint::END_SESSION)),
        "The answer \u{201c}End this planning session\u{201d} is sent. The factory acts on it at its next look."
    );
    assert_eq!(
        presses::pending_said(PressKind::Answer, None),
        "Your answer is sent. The factory acts on it at its next look."
    );
    assert_eq!(
        presses::pending_said(PressKind::Reply, None),
        "Your reply to the planner is sent. The factory acts on it at its next look."
    );
    assert_eq!(
        presses::stale_said(PressKind::Reply, None),
        "The factory has not acted on your reply to the planner yet. It can be sent again."
    );
    assert_eq!(
        blueprint::reply_of("  Per account.  ").as_deref(),
        Some("Per account.")
    );
    assert_eq!(blueprint::reply_of(" \n "), None);
    assert!(blueprint::reply_of(&"a".repeat(4000)).is_some());
    assert_eq!(blueprint::reply_of(&"a".repeat(4001)), None);
    assert!(blueprint::own_words(
        "A look  and\nconfirm by eye, please.",
        &["Hm. A look and confirm by eye, please."]
    ));
    assert!(blueprint::own_words(
        "Hm. A look and confirm by eye, please.",
        &["Hm.  A look and\nconfirm by eye, please."]
    ));
    // A part of a sentence is not their words: it may say the opposite.
    assert!(!blueprint::own_words(
        "drop the cache layer",
        &["Do not drop the cache layer"]
    ));
    assert!(!blueprint::own_words(
        "A look and confirm by eye",
        &["Hm. A look and confirm by eye, please."]
    ));
    assert!(!blueprint::own_words(
        "A look and confirm",
        &["Count it by eye"]
    ));
    assert!(!blueprint::own_words(" ", &["anything"]));
    assert_eq!(
        presses::press_label(PressKind::Reply, Some("By eye")),
        "Reply to the planner: By eye"
    );
    assert_eq!(
        presses::press_label(PressKind::Reply, None),
        "Reply to the planner"
    );
    assert_eq!(
        presses::press_words(PressKind::Reply),
        "reply to the planner"
    );
    assert!(PressKind::of("reply").is_some());
}
