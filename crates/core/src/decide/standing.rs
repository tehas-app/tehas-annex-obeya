//! A person's standing on a factory, from industry's answer on their
//! access: what it lets them do, or why they are not let in. The page and
//! the API each say a refusal their own way.

use crate::answers::{Access, Standing};
use crate::outcomes::{Down, Fail, Why};

/// Why a person is not let into a factory.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shut {
    /// Industry said the session is over: they sign in again.
    SignIn,
    /// They may not read the factory.
    NotReader,
    /// Obeya is not on for the factory.
    NoObeya,
    /// Industry cannot say now, and nothing was kept to go on.
    Down,
}

/// What industry's answer on a person's access means for their standing.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Heard {
    /// Industry said what they may do: kept, and let in by it.
    Granted(Standing),
    /// Industry out of reach, or failing for now: what it last said in this
    /// session stands, so the person's own chats stay readable and
    /// writable. A person it never answered for is not let in.
    Last,
    /// The tracker hides the factory from them: what was kept is forgotten.
    Hidden,
    /// Not let in, for this reason.
    Shut(Shut),
}

/// What industry's answer on a person's access means (fail closed: an
/// answer that cannot be read lets no one in).
pub fn heard(answer: Result<Access, Fail>) -> Heard {
    match answer {
        Ok(Access::Granted(read)) => Heard::Granted(read),
        Ok(Access::NotServed) => Heard::Shut(Shut::NoObeya),
        Ok(Access::Hidden) => Heard::Hidden,
        Err(Fail::Refused(r)) if matches!(r.why, Why::Failed | Why::Late) => Heard::Last,
        Err(Fail::Down(Down::Unreachable | Down::Unheard)) => Heard::Last,
        Err(Fail::Down(Down::SignIn)) => Heard::Shut(Shut::SignIn),
        Err(Fail::Down(Down::NotReader)) => Heard::Shut(Shut::NotReader),
        Err(Fail::Unreadable | Fail::Refused(_)) => Heard::Shut(Shut::Down),
    }
}

/// Whether a standing lets the person in: only one that may read.
pub fn gate(can_read: bool) -> Result<(), Shut> {
    if can_read {
        Ok(())
    } else {
        Err(Shut::NotReader)
    }
}

#[cfg(kani)]
mod proofs {
    use super::*;

    /// The gate opens exactly for those who may read, and the refusal
    /// for the rest names reading.
    #[kani::proof]
    fn gate_lets_in_readers_only() {
        let can_read: bool = kani::any();
        assert_eq!(gate(can_read).is_ok(), can_read);
        if !can_read {
            assert_eq!(gate(can_read), Err(Shut::NotReader));
        }
    }
}
