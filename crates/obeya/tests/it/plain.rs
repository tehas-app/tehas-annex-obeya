//! Industry's sentences in Obeya's words (`obeya_core::plain`): no tracker named,
//! no timing given, the meaning kept.

use obeya_core::answers::Verbatim;
use obeya_core::plain;
use serde_json::{Value, json};

/// The document as industry sends it.
fn doc(v: &Value) -> Verbatim {
    Verbatim::parse(v.to_string().as_bytes()).expect("JSON")
}

#[test]
fn sentences_industry_is_known_to_write_have_obeyas_own() {
    for (theirs, ours) in [
        (
            "This factory's tickets are kept on GitHub alone. Change it there.",
            "This factory's tickets are kept in the tracker alone. Change it there.",
        ),
        (
            "Wait a few minutes, then press File again.",
            "The last press may still be filing this ticket. Look for it before pressing File again.",
        ),
        (
            "The queue has not been read from GitHub yet. Try again in a minute.",
            "The work order has not been read yet. Try again later.",
        ),
    ] {
        assert_eq!(plain::sentence(theirs), ours);
    }
}

#[test]
fn the_tracker_is_never_named() {
    for (theirs, ours) in [
        (
            "GitHub answered 502 to the comment on #432",
            "The tracker refused the comment on #432.",
        ),
        (
            "#431 could not be moved: GitHub answered 422 to the milestone of #431",
            "#431 could not be moved: the tracker refused the release of #431.",
        ),
        (
            "GitHub does not let you open issues",
            "The tracker does not let you open issues.",
        ),
        (
            "GitHub's history of the issue could not be read",
            "The tracker's history of the issue could not be read.",
        ),
        (
            "GitHub answered 500 when asked to close the issue",
            "The tracker would not close the issue.",
        ),
        (
            "Its pull request is being refreshed",
            "Its change is being refreshed.",
        ),
    ] {
        let got = plain::sentence(theirs);
        assert_eq!(got, ours, "{theirs}");
        assert!(!got.contains("GitHub"));
    }
}

#[test]
fn timings_are_taken_out_and_the_rest_kept() {
    for (theirs, ours) in [
        ("Try again in 5 minutes.", "Try again later."),
        (
            "The factory is busy. Try again in a minute.",
            "The factory is busy. Try again later.",
        ),
        (
            "It waits for 30 seconds, then asks again.",
            "It waits, then asks again.",
        ),
        ("Wait a few minutes, then press Plan.", "Later, press Plan."),
        (
            "The stream sends a keep every 15 s.",
            "The stream sends a keep.",
        ),
        ("Kept for 2 hours", "Kept."),
        ("Paused after 10min.", "Paused."),
    ] {
        assert_eq!(plain::sentence(theirs), ours, "{theirs}");
    }
}

#[test]
fn a_plain_sentence_comes_back_as_it_is() {
    for s in [
        "A cycle runs on it. Nothing can be added to the logbook until it stops.",
        "#406 is being worked on, so epic #405 stays where it is.",
        "The releases changed since the plan was made. Look at the new plan.",
        "Waits on #406",
        "1 ticket moved to their releases.",
        "Press it a second time.",
        "A few tickets are left in the backlog.",
        "#431 is in the next release, 0.11 Yöllinen Varpuspöllö.",
    ] {
        assert_eq!(plain::sentence(s), s);
    }
}

#[test]
fn a_view_changes_industrys_sentences_and_no_persons_words() {
    let v = json!({
        "state": {"kind": "refreshing", "says": "Its pull request is being refreshed", "tone": "wait"},
        "lock": "Nothing can be added for 5 minutes.",
        "question": {"answers": [{"label": "A", "choice": "option:1"}], "why": "Kept on GitHub alone."},
        "waits": {"on": [1], "text": "Waits on #1"},
        "actions": [{"kind": "hold", "enabled": false, "why": "Try again in a minute."}],
        "logbook": [{"who": "bea", "text": "See it on GitHub in 5 minutes."}],
        "text": "Open it on GitHub.",
    });
    let mut d = doc(&v);
    d.plain_view();
    let v = d.fields();
    assert_eq!(
        v.at("state").text("says"),
        Some("Its change is being refreshed.")
    );
    assert_eq!(v.text("lock"), Some("Nothing can be added."));
    assert_eq!(
        v.at("question").text("why"),
        Some("Kept in the tracker alone.")
    );
    assert_eq!(v.at("waits").text("text"), Some("Waits on #1"));
    assert_eq!(
        v.at("actions").item(0).text("why"),
        Some("Try again later.")
    );
    assert_eq!(
        v.at("logbook").item(0).text("text"),
        Some("See it on GitHub in 5 minutes.")
    );
    assert_eq!(v.text("text"), Some("Open it on GitHub."));
    // A hold's reason is the person's, in what the state says.
    let mut held =
        doc(&json!({"state": {"kind": "held", "says": "Held: back in a minute, on GitHub"}}));
    held.plain_view();
    assert_eq!(
        held.fields().at("state").text("says"),
        Some("Held: back in a minute, on GitHub")
    );
    assert_eq!(
        plain::says("held", "Held: back in a minute"),
        "Held: back in a minute"
    );
    assert_eq!(
        plain::says("refreshing", "Its pull request is being refreshed"),
        "Its change is being refreshed."
    );
    let mut a = doc(&json!({"ok": true, "said": "Moved on GitHub."}));
    a.plain_answer();
    assert_eq!(a.fields().text("said"), Some("Moved in the tracker."));
}
