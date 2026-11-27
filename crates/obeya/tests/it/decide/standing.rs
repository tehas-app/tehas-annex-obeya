//! The tests of decide's standing: what industry's answer on a person's
//! access means, and who is let in.

use obeya_core::answers::{Access, Standing};
use obeya_core::decide::standing::{self, Heard, Shut};
use obeya_core::outcomes::{Down, Fail, Refusal, Why};

fn reader(can_read: bool) -> Standing {
    Standing {
        login: "alice".to_owned(),
        can_read,
        can_file: true,
        visibility: "private".to_owned(),
        allowed: false,
    }
}

fn refused(why: Why) -> Result<Access, Fail> {
    Err(Fail::Refused(Refusal::new(why, None)))
}

#[test]
fn industrys_answer_on_access_is_a_standing_the_last_one_or_a_reason() {
    assert_eq!(
        standing::heard(Ok(Access::Granted(reader(true)))),
        Heard::Granted(reader(true))
    );
    assert_eq!(
        standing::heard(Ok(Access::NotServed)),
        Heard::Shut(Shut::NoObeya)
    );
    assert_eq!(standing::heard(Ok(Access::Hidden)), Heard::Hidden);
    // Out of reach, or failing for now: what industry last said stands.
    for d in [Down::Unreachable, Down::Unheard] {
        assert_eq!(standing::heard(Err(Fail::Down(d))), Heard::Last);
    }
    for why in [Why::Failed, Why::Late] {
        assert_eq!(standing::heard(refused(why)), Heard::Last);
    }
    assert_eq!(
        standing::heard(Err(Fail::Down(Down::SignIn))),
        Heard::Shut(Shut::SignIn)
    );
    assert_eq!(
        standing::heard(Err(Fail::Down(Down::NotReader))),
        Heard::Shut(Shut::NotReader)
    );
    // An answer that cannot be read, or any other no, lets no one in.
    assert_eq!(
        standing::heard(Err(Fail::Unreadable)),
        Heard::Shut(Shut::Down)
    );
    for why in [
        Why::Invalid,
        Why::Forbidden,
        Why::Missing,
        Why::Conflict,
        Why::Other,
    ] {
        assert_eq!(standing::heard(refused(why)), Heard::Shut(Shut::Down));
    }
}

#[test]
fn only_a_person_who_may_read_is_let_in() {
    assert_eq!(standing::gate(true), Ok(()));
    assert_eq!(standing::gate(false), Err(Shut::NotReader));
}
