//! The tests of decide's reach: when a stream that opens counts as out of
//! reach (OB-98).

use std::time::Duration;

use obeya_core::decide::reach::Drops;

const STEADY: Duration = Duration::from_secs(10);
const HANG: Duration = Duration::from_secs(4);

fn s(n: u64) -> Duration {
    Duration::from_secs(n)
}

fn ms(n: u64) -> Duration {
    Duration::from_millis(n)
}

/// The run after each connection, as (opened, dropped), in turn.
fn after(spans: &[(Duration, Duration)]) -> Drops {
    spans
        .iter()
        .fold(Drops::default(), |d, &(o, e)| d.after(o, e, STEADY))
}

#[test]
fn opens_that_drop_at_once_are_told_a_hang_after_the_first() {
    // Dropped at once, asked again after waits of 1, 2 and 4 seconds.
    let d = after(&[(s(0), ms(5)), (s(1), ms(1005)), (s(3), ms(3005))]);
    assert_eq!(d.due(HANG), Some(ms(4005)));
    // The first alone already falls due: the waits after it tell it.
    assert_eq!(after(&[(s(0), ms(5))]).due(HANG), Some(ms(4005)));
}

#[test]
fn a_stream_open_long_enough_is_steady() {
    assert_eq!(after(&[(s(0), STEADY)]).due(HANG), None);
    assert_eq!(after(&[(s(0), s(600))]), Drops::default());
    // Just short of it is a short one.
    assert!(after(&[(s(0), STEADY - ms(1))]).due(HANG).is_some());
}

#[test]
fn one_drop_then_a_steady_stream_is_not_told() {
    let d = after(&[(s(0), ms(5)), (s(1), s(11))]);
    assert_eq!(d.due(HANG), None);
}

#[test]
fn a_steady_stream_that_drops_starts_a_new_run_from_its_next_drop() {
    let d = after(&[(s(0), ms(5)), (s(1), s(30)), (s(30), ms(30_005))]);
    assert_eq!(d.due(HANG), Some(ms(34_005)));
}

#[test]
fn a_run_keeps_its_first_drop() {
    let d = after(&[(s(0), s(2)), (s(3), s(9)), (s(10), s(19))]);
    assert_eq!(d.due(HANG), Some(s(6)));
}

#[test]
fn no_drop_is_no_run() {
    assert_eq!(Drops::default().due(HANG), None);
}
