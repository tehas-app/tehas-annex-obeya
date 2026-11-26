//! The tests of decide's blueprint: the blueprint's question and session (D16).

use obeya_core::asks::PressKind;
use obeya_core::decide::blueprint::{self, Pressed};

#[test]
fn the_turn_the_persons_own_press_started_is_theirs() {
    let now = 1_793_781_600_000_i64;
    let s = Some(now / 1000 + 60);
    assert!(blueprint::own_turn(
        "planning",
        Some((PressKind::Reply, None, now)),
        s,
        &[]
    ));
    assert!(blueprint::own_turn(
        "planning",
        Some((PressKind::Answer, Some(blueprint::UPDATE_ISSUE), now)),
        s,
        &[]
    ));
    // When the turn began is not known, it is not said to be theirs.
    assert!(!blueprint::own_turn(
        "planning",
        Some((PressKind::Reply, None, now)),
        None,
        &[]
    ));
    // The end of the session runs no turn, and a turn is only while planning.
    assert!(!blueprint::own_turn(
        "planning",
        Some((PressKind::Answer, Some(blueprint::END_SESSION), now)),
        s,
        &[]
    ));
    assert!(!blueprint::own_turn(
        "question",
        Some((PressKind::Reply, None, now)),
        s,
        &[]
    ));
    assert!(!blueprint::own_turn(
        "planning",
        Some((PressKind::Retry, None, now)),
        s,
        &[]
    ));
    assert!(!blueprint::own_turn("planning", None, s, &[]));
    // A turn that began before the press, or long after it, is not its.
    assert!(!blueprint::own_turn(
        "planning",
        Some((PressKind::Reply, None, now)),
        Some(now / 1000 - 300),
        &[]
    ));
    assert!(!blueprint::own_turn(
        "planning",
        Some((PressKind::Reply, None, now)),
        Some(now / 1000 + 3600),
        &[]
    ));
    // Someone else pressed after the person and before the turn: it is
    // theirs to start, not the person's. A press before the person's, or
    // after the turn began, does not count.
    assert!(!blueprint::own_turn(
        "planning",
        Some((PressKind::Reply, None, now)),
        s,
        &[now / 1000 + 30]
    ));
    assert!(blueprint::own_turn(
        "planning",
        Some((PressKind::Reply, None, now)),
        s,
        &[now / 1000 - 600, now / 1000 + 600]
    ));
    let presses = [
        Pressed {
            who: Some("bea".into()),
            at: 5,
        },
        Pressed {
            who: Some("alice".into()),
            at: 6,
        },
        Pressed { who: None, at: 8 },
    ];
    // A press that names no one is someone else's.
    assert_eq!(blueprint::others_pressed(&presses, "alice"), [5, 8]);
    assert!(blueprint::others_pressed(&[], "alice").is_empty());
}
