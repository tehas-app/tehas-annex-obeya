use std::collections::BTreeSet;

use obeya::counts::{self, Outcome, Pressed, Refusal, Replied, Turn, Unlisted, week};
use obeya::skills::{self, Act, Chat, Facts, Open, skills_for};

#[test]
fn a_week_is_the_iso_week_with_no_day() {
    for (day, want) in [
        (0, "1970-W01"),      // Thursday 1970-01-01
        (3, "1970-W01"),      // Sunday
        (4, "1970-W02"),      // Monday
        (-1, "1970-W01"),     // Wednesday 1969-12-31
        (-4, "1969-W52"),     // Sunday 1969-12-28
        (20_779, "2026-W47"), // Sunday 2026-11-22
        (20_780, "2026-W48"), // Monday 2026-11-23
        (20_451, "2026-W01"), // Monday 2025-12-29
        (18_627, "2020-W53"), // Thursday 2020-12-31
        (18_630, "2020-W53"), // Sunday 2021-01-03
        (18_631, "2021-W01"), // Monday 2021-01-04
        (19_723, "2024-W01"), // Monday 2024-01-01
        (11_016, "2000-W09"), // Tuesday 2000-02-29
    ] {
        assert_eq!(week(day), want, "day {day}");
    }
}

#[test]
fn a_row_holds_names_from_fixed_lists_and_numbers() {
    let catalog = skills::catalog().expect("the skills parse");
    let facts = Facts::of(&[
        ("state", "needs_person"),
        ("stop.kind", "checks"),
        ("stop.repeat", "2"),
    ])
    .expect("facts");
    let loaded = skills_for(Chat::Ticket, &facts, &catalog);
    let acts = BTreeSet::from([Act::Hold]);
    let opens = BTreeSet::from([Open::PullRequest]);
    let refused = BTreeSet::from([Act::Retry]);
    let turn = Turn {
        day: 20_780,
        factory: "acme-web",
        factories: &["acme-web", "acme-api"],
        chat: Chat::Ticket,
        facts: &facts,
        loaded: &loaded,
        acts: &acts,
        opens: &opens,
        replies: 3,
        something_else: true,
        learnings: &[204],
        refused: &refused,
    };
    let mut row = counts::row(&turn).expect("a row");
    assert_eq!(row.week, "2026-W48");
    assert_eq!(row.factory, "acme-web");
    assert_eq!(
        (row.state, row.stop),
        (Some("needs_person"), Some("checks"))
    );
    assert_eq!(
        row.skills,
        [
            ("stopped-again".to_owned(), 1),
            ("stopped-checks-failed".to_owned(), 1)
        ]
    );
    assert_eq!((row.replies, row.something_else), (3, true));
    assert_eq!(row.learnings, [204]);
    assert_eq!(row.refused, refused);
    assert!(!row.answered());

    // Only what was offered can be pressed.
    assert!(!row.press(Pressed::Act(Act::Retry)));
    assert!(!row.press(Pressed::Open(Open::Close)));
    assert!(!row.reply(Replied::At(4)) && !row.reply(Replied::At(0)));
    assert!(!row.answered());
    assert!(row.press(Pressed::Act(Act::Hold)));
    assert_eq!(row.pressed, Some(Pressed::Act(Act::Hold)));
    assert!(row.answered());

    row.press_refused = Some(Refusal::Conflict);
    row.followed = Some(Outcome::StoppedSame);
    assert_eq!(Refusal::Conflict.word(), "conflict");
    assert_eq!(Outcome::StoppedSame.word(), "stopped-same");

    // A name outside its list writes no row.
    let other = Turn {
        factory: "someone-elses",
        ..turn.clone()
    };
    assert_eq!(counts::row(&other), Err(Unlisted::Factory));
    let many = Turn {
        replies: 4,
        ..turn.clone()
    };
    assert_eq!(counts::row(&many), Err(Unlisted::Replies));
    let odd = Turn { replies: 0, ..turn };
    assert_eq!(counts::row(&odd), Err(Unlisted::Replies));
}

#[test]
fn a_decline_and_a_reply_complete_a_row() {
    let facts = Facts::default();
    let (acts, opens, none) = (
        BTreeSet::from([Act::Start]),
        BTreeSet::new(),
        BTreeSet::new(),
    );
    let turn = Turn {
        day: 20_780,
        factory: "acme-web",
        factories: &["acme-web"],
        chat: Chat::Wizard,
        facts: &facts,
        loaded: &[],
        acts: &acts,
        opens: &opens,
        replies: 2,
        something_else: false,
        learnings: &[],
        refused: &none,
    };
    let mut row = counts::row(&turn).expect("a row");
    assert_eq!((row.state, row.stop), (None, None));
    assert!(row.decline() && row.declined && row.answered());

    let mut row = counts::row(&turn).expect("a row");
    assert!(row.reply(Replied::TypedPast));
    assert!(row.reply(Replied::At(2)));
    assert_eq!(row.replied, Some(Replied::At(2)));

    let bare = Turn {
        acts: &none,
        replies: 0,
        ..turn
    };
    let mut row = counts::row(&bare).expect("a row");
    assert!(!row.decline() && !row.reply(Replied::TypedPast) && !row.answered());
}
