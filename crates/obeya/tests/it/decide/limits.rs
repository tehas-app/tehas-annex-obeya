//! The tests of decide's limits: what a person may send.

use obeya_core::decide::limits::{self, Refusal};

#[test]
fn limits() {
    assert_eq!(limits::may_send(30, 0, 0, 0), Err(Refusal::Empty));
    assert_eq!(limits::may_send(30, 0, 4001, 0), Err(Refusal::TooLong));
    assert_eq!(limits::may_send(30, 30, 10, 0), Err(Refusal::Rate));
    assert_eq!(limits::may_send(30, 0, 0, 6), Err(Refusal::Files));
    assert_eq!(limits::may_send(30, 29, 10, 1), Ok(()));
    assert_eq!(limits::may_call(100, 100), Err(Refusal::Tokens));
    assert_eq!(limits::may_call(100, 99), Ok(()));
}

#[test]
fn a_limit_says_which_and_names_no_timing() {
    for r in [
        Refusal::Empty,
        Refusal::TooLong,
        Refusal::Rate,
        Refusal::Tokens,
        Refusal::Files,
    ] {
        let t = r.text();
        assert!(!t.contains('!'), "{t}");
        for unit in ["second", "minute", "hour"] {
            assert!(!t.contains(unit), "{t}");
        }
    }
}
