//! The tests of decide's frozen: frozen work: where it stands and how long
//! it takes yet.

use obeya::answers::{Finished, Verbatim};
use obeya::decide;
use serde_json::{Value, json};

/// A ticket's view as industry's answer brings it.
fn doc(v: &Value) -> Verbatim {
    obeya::industry::read::ticket(200, &serde_json::to_vec(v).unwrap())
        .unwrap()
        .doc
}

const SAMPLE: [i64; 6] = [7800, 9900, 11220, 12600, 16800, 19200];

fn hours(past: &[i64], elapsed: Option<i64>, steps: Option<(u32, u32)>) -> u64 {
    decide::frozen::estimate(past, elapsed, steps).hours
}

#[test]
fn with_nothing_to_go_by_the_estimate_is_three_hours() {
    assert_eq!(
        decide::frozen::estimate(&[], None, None),
        decide::frozen::Estimate {
            hours: 3,
            from: 0,
            longer_than_usual: false
        }
    );
    // Spans of nothing or less are not tickets to go by.
    assert_eq!(decide::frozen::estimate(&[0, -5], Some(10), None).from, 0);
}

#[test]
fn the_estimate_is_never_under_three_hours_and_rounds_up() {
    // The owner's example: one ticket of an hour.
    assert_eq!(hours(&[3600], None, None), 3);
    assert_eq!(hours(&[3 * 3600 + 60], None, None), 4);
    for past in [
        &[][..],
        &[1][..],
        &[60, 120][..],
        &SAMPLE[..],
        &[i64::MAX][..],
    ] {
        for elapsed in [None, Some(-10), Some(0), Some(600), Some(1 << 40)] {
            for steps in [
                None,
                Some((1, 1)),
                Some((6, 11)),
                Some((0, 11)),
                Some((3, 0)),
            ] {
                assert!(hours(past, elapsed, steps) >= decide::frozen::ESTIMATE_FLOOR_HOURS);
            }
        }
    }
}

#[test]
fn the_sample_says_at_least_five_hours() {
    assert_eq!(
        decide::frozen::estimate(&SAMPLE, Some(1080), Some((6, 11))),
        decide::frozen::Estimate {
            hours: 5,
            from: 6,
            longer_than_usual: false
        }
    );
    assert_eq!(hours(&SAMPLE, Some(720), None), 5);
}

#[test]
fn the_estimate_goes_by_the_last_ten_and_no_single_outlier() {
    let mut past = vec![100 * 3600; 5];
    past.extend([7200; 10]);
    assert_eq!(decide::frozen::estimate(&past, None, None).from, 10);
    assert_eq!(hours(&past, None, None), 3);
    let mut one = vec![7200; 9];
    one.push(3 * 86_400);
    assert_eq!(hours(&one, None, None), 3);
}

#[test]
fn work_past_the_usual_time_says_so() {
    let e = decide::frozen::estimate(&SAMPLE, Some(30 * 3600), None);
    assert_eq!((e.hours, e.longer_than_usual), (3, true));
    // Not knowing how long it has run counts as nothing run yet.
    assert_eq!(hours(&SAMPLE, None, None), hours(&SAMPLE, Some(0), None));
}

#[test]
fn steps_that_cannot_be_are_ignored() {
    for s in [(0, 11), (12, 11), (3, 0)] {
        assert_eq!(hours(&SAMPLE, Some(16000), Some(s)), 3);
    }
    // The step it is on counts as not yet done: on the first of two, the
    // whole typical span is left, however long it has run.
    assert_eq!(hours(&SAMPLE, Some(16000), Some((1, 2))), 5);
    assert_eq!(hours(&[36000], Some(36000), Some((2, 2))), 5);
}

#[test]
fn the_estimate_in_words() {
    let said = decide::frozen::estimate_said(&decide::frozen::estimate(
        &SAMPLE,
        Some(1080),
        Some((6, 11)),
    ));
    assert_eq!(
        said,
        "Going by the last 6 finished tickets, it takes at least 5 hours more. It may take longer."
    );
    assert!(
        decide::frozen::estimate_said(&decide::frozen::estimate(&[], None, None))
            .starts_with("There is no finished ticket to go by yet")
    );
    assert!(
        decide::frozen::estimate_said(&decide::frozen::estimate(&[60], Some(1 << 30), None))
            .contains("longer than tickets usually do")
    );
}

#[test]
fn a_finished_tickets_span_is_read_from_its_view() {
    let rows = json!([[{"kind": "what", "text": "Shipped"}],
                      [{"kind": "took", "pre": "planning ", "seconds": 2460}, {"kind": "took", "pre": "production ", "seconds": 8760}, {"kind": "tokens", "count": 9}]]);
    let done = json!({"state": {"kind": "done"}, "progress": {"detail": {"rows": rows}}});
    assert_eq!(doc(&done).finished(), Some(Finished { took: Some(11220) }));
    let running = json!({"state": {"kind": "running"}, "progress": {"detail": {"rows": rows}}});
    assert_eq!(doc(&running).finished(), None);
    let none = json!({"state": {"kind": "done"}, "progress": {"detail": {"rows": [[{"kind": "what", "text": "Shipped"}]]}}});
    // Done with no spans is finished all the same, so it is asked once.
    assert_eq!(doc(&none).finished(), Some(Finished { took: None }));
    assert_eq!(
        doc(&json!({"state": {"kind": "done"}, "progress": null})).finished(),
        Some(Finished { took: None })
    );
    assert_eq!(doc(&json!({"state": {"kind": 7}})).finished(), None);
}

#[test]
fn where_the_work_stands_is_read_never_guessed() {
    let v = json!({"progress": {"detail": {"ticks": {"at": 6, "total": 11}, "rows": [[
        {"kind": "what", "text": "Writing the code"}, {"kind": "round", "at": 2, "limit": 3, "stopped": false},
        {"kind": "since", "pre": "this step ", "at": 1_799_998_920}]]}}});
    let p = doc(&v).progress();
    assert_eq!(p.doing.as_deref(), Some("Writing the code"));
    assert_eq!(p.step, Some((6, 11)));
    assert_eq!(p.round, Some((2, Some(3))));
    assert_eq!(p.since, Some(1_799_998_920));
    assert_eq!(
        decide::frozen::progress_said(440, "running", &p),
        format!(
            "#440 is being built: writing the code, at step 6 of 11. {}",
            decide::frozen::FROZEN_CANNOT
        )
    );
    let plan = json!({"progress": {"detail": {"ticks": null, "rows": [[
        {"kind": "what", "text": "Drafting the plan"}, {"kind": "value", "pre": "turn ", "value": "2", "post": ""}]]}}});
    let p = doc(&plan).progress();
    assert_eq!((p.turn, p.step), (Some(2), None));
    assert!(
        decide::frozen::progress_said(429, "planning", &p)
            .starts_with("#429's blueprint is being drawn, on turn 2.")
    );
    assert_eq!(
        doc(&json!({"progress": null})).progress(),
        decide::frozen::Progress::default()
    );
    let odd = json!({"progress": {"detail": {"ticks": {"at": 12, "total": 11}, "rows": [[{"kind": "what", "text": " "}]]}}});
    assert_eq!(doc(&odd).progress(), decide::frozen::Progress::default());
}

#[test]
fn a_kept_line_says_it_is_answered_when_the_work_is_done() {
    assert_eq!(
        decide::frozen::kept_said(440, "running"),
        "Kept. #440 is being built, so its work cannot be paused or changed now. This is answered when the work is done."
    );
    assert_eq!(
        decide::frozen::kept_said(429, "planning"),
        "Kept. #429's blueprint is being drawn, so its work cannot be paused or changed now. This is answered when the work is done."
    );
    assert_eq!(
        decide::frozen::kept_said(428, "queued"),
        "Kept. #428 is frozen while its epic is being worked on, so its text stays as it is until that ends. This is answered when that work is done."
    );
}

// ------------------------------------------------ a change to the text
