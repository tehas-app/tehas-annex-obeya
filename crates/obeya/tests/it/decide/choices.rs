//! The tests of decide's choices: where a helper's choice stands, and a
//! press on it.

use obeya_core::decide::choices;

#[test]
fn a_choice_stands_open_until_chosen_or_replaced() {
    use choices::{ChoiceNow, LineFacts, choice_now};
    let line = |seq, who: &str, choices, chosen| LineFacts {
        seq,
        person: who == "person",
        choices,
        chosen,
    };
    let asked = [
        line(1, "person", false, false),
        line(2, "helper", true, false),
    ];
    assert_eq!(choice_now(&asked, 2), ChoiceNow::Open);
    // The same turn's other lines, a note or a status line leave it open.
    let more = [
        line(1, "person", false, false),
        line(2, "helper", true, false),
        line(3, "helper", false, false),
        line(4, "note", false, false),
        line(5, "status", false, false),
    ];
    assert_eq!(choice_now(&more, 2), ChoiceNow::Open);
    let chosen = [line(2, "helper", true, true)];
    assert_eq!(choice_now(&chosen, 2), ChoiceNow::Answered);
    let spoke = [
        line(2, "helper", true, false),
        line(3, "person", false, false),
    ];
    assert_eq!(choice_now(&spoke, 2), ChoiceNow::Replaced);
    let asked_again = [
        line(2, "helper", true, false),
        line(3, "helper", true, false),
    ];
    assert_eq!(choice_now(&asked_again, 2), ChoiceNow::Replaced);
    assert_eq!(choice_now(&asked, 1), ChoiceNow::Missing);
    assert_eq!(choice_now(&asked, 9), ChoiceNow::Missing);
    assert_eq!(choice_now(&[], 2), ChoiceNow::Missing);
}

#[test]
fn a_press_on_a_choice_depends_on_the_choice_not_the_whole_chat() {
    use choices::{ChoiceNow as N, ChoicePress as P, choice_press};
    // An open choice goes ahead whatever version the page saw: the line
    // that brought it, or the chat marked read, may not have reached the
    // page yet.
    assert_eq!(choice_press(7, 7, N::Open), P::Go);
    assert_eq!(choice_press(5, 7, N::Open), P::Go);
    // Seen as it is: an older question the page still offers may be
    // answered, and one already answered or gone is plainly closed.
    assert_eq!(choice_press(7, 7, N::Replaced), P::Go);
    assert_eq!(choice_press(7, 7, N::Answered), P::Closed);
    assert_eq!(choice_press(7, 7, N::Missing), P::Closed);
    // Changed since: answered in another window, or a newer turn came.
    assert_eq!(choice_press(5, 7, N::Answered), P::Stale);
    assert_eq!(choice_press(5, 7, N::Replaced), P::Stale);
    assert_eq!(choice_press(5, 7, N::Missing), P::Stale);
}
