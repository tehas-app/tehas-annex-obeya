//! The tests of decide's blueprint: the blueprint's question and session (D16).

use obeya::answers::Verbatim;
use obeya::decide::blueprint::{self, Pressed};

/// A ticket's view as industry's answer brings it.
fn doc(v: &serde_json::Value) -> Verbatim {
    obeya::industry::read::ticket(200, &serde_json::to_vec(v).unwrap())
        .unwrap()
        .doc
}

#[test]
fn the_turn_the_persons_own_press_started_is_theirs() {
    let now = 1_793_781_600_000_i64;
    let s = Some(now / 1000 + 60);
    assert!(blueprint::own_turn(
        "planning",
        Some(("reply", None, now)),
        s,
        &[]
    ));
    assert!(blueprint::own_turn(
        "planning",
        Some(("answer", Some(blueprint::UPDATE_ISSUE), now)),
        s,
        &[]
    ));
    // When the turn began is not known, it is not said to be theirs.
    assert!(!blueprint::own_turn(
        "planning",
        Some(("reply", None, now)),
        None,
        &[]
    ));
    // The end of the session runs no turn, and a turn is only while planning.
    assert!(!blueprint::own_turn(
        "planning",
        Some(("answer", Some(blueprint::END_SESSION), now)),
        s,
        &[]
    ));
    assert!(!blueprint::own_turn(
        "question",
        Some(("reply", None, now)),
        s,
        &[]
    ));
    assert!(!blueprint::own_turn(
        "planning",
        Some(("retry", None, now)),
        s,
        &[]
    ));
    assert!(!blueprint::own_turn("planning", None, s, &[]));
    // A turn that began before the press, or long after it, is not its.
    assert!(!blueprint::own_turn(
        "planning",
        Some(("reply", None, now)),
        Some(now / 1000 - 300),
        &[]
    ));
    assert!(!blueprint::own_turn(
        "planning",
        Some(("reply", None, now)),
        Some(now / 1000 + 3600),
        &[]
    ));
    // Someone else pressed after the person and before the turn: it is
    // theirs to start, not the person's. A press before the person's, or
    // after the turn began, does not count.
    assert!(!blueprint::own_turn(
        "planning",
        Some(("reply", None, now)),
        s,
        &[now / 1000 + 30]
    ));
    assert!(blueprint::own_turn(
        "planning",
        Some(("reply", None, now)),
        s,
        &[now / 1000 - 600, now / 1000 + 600]
    ));
    let view = serde_json::json!({"chat": [
        {"kind": "press", "who": "bea", "at": 5},
        {"kind": "press", "who": "alice", "at": 6},
        {"kind": "press", "at": 8},
        {"kind": "press", "who": "dan", "at": "9"},
        {"kind": "say", "who": "carol", "at": 7}
    ]});
    let presses = doc(&view).presses();
    assert_eq!(
        presses,
        [
            Pressed {
                who: Some("bea".into()),
                at: 5
            },
            Pressed {
                who: Some("alice".into()),
                at: 6
            },
            Pressed { who: None, at: 8 },
        ]
    );
    // A press that names no one is someone else's.
    assert_eq!(blueprint::others_pressed(&presses, "alice"), [5, 8]);
    assert!(doc(&serde_json::json!({})).presses().is_empty());
}
