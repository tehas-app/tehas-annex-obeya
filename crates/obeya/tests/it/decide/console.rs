//! The tests of decide's console: a piece of a ticket's session console,
//! checked and cleaned.

use obeya_core::decide;

#[test]
fn a_session_piece_is_checked_and_cleaned() {
    use serde_json::json;
    // As the port reads industry's answer: a shape that does not read as
    // a console is none, as a piece that does not hold.
    let piece = |v: serde_json::Value| {
        obeya_core::answers::read::<obeya_core::answers::Console>(&v)
            .and_then(|c| decide::console::session_piece(&c))
            .map(|s| json!(s))
    };
    assert_eq!(piece(json!({"run": null})), Some(json!({"run": null})));
    let p = piece(
        json!({"run": "work-5-2", "live": true, "offset": 10, "next": 20,
        "size": 20, "text": "ok\u{1b}[31m red\tx\n"}),
    )
    .unwrap();
    assert_eq!(p["text"], "ok[31m red\tx\n", "control characters go");
    assert_eq!(p["next"], 20);
    assert!(
        piece(json!({"run": "w", "live": true, "offset": 9, "next": 3, "size": 3, "text": ""}))
            .is_none()
    );
    assert!(
        piece(json!({"run": "w", "live": "yes", "offset": 0, "next": 0, "size": 0, "text": ""}))
            .is_none()
    );
    assert!(piece(json!({"text": "x"})).is_none());
    // Industry 2.0 always says the size; a piece without it does not
    // read, nor does one whose size is not a whole number (A6, OB-46).
    assert!(piece(json!({"run": "w", "live": true, "offset": 0, "next": 0, "text": ""})).is_none());
    assert!(
        piece(json!({"run": "w", "live": true, "offset": 0, "next": 0, "size": "20", "text": ""}))
            .is_none()
    );
    let big = "x".repeat(decide::console::SESSION_PIECE_MAX + 1);
    assert!(
        piece(json!({"run": "w", "live": true, "offset": 0, "next": 1, "size": 1, "text": big}))
            .is_none()
    );
}
