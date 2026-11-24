//! Where a helper's choice stands in a chat, and what a press on it
//! meets.

/// A line of a chat as a press on a choice sees it.
pub struct LineFacts {
    pub seq: u64,
    /// The person said it.
    pub person: bool,
    /// It offers choices.
    pub choices: bool,
    /// One of them is chosen.
    pub chosen: bool,
}

/// Where a choice stands in the chat as it is now.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ChoiceNow {
    /// Not chosen, and nothing came after it but the same turn's lines.
    Open,
    /// One of the line's choices is chosen already.
    Answered,
    /// The person spoke after it, or the helper asked again.
    Replaced,
    /// No such line, or it offers no choices.
    Missing,
}

/// Where the choices in line `seq` stand among `lines`.
pub fn choice_now(lines: &[LineFacts], seq: u64) -> ChoiceNow {
    let Some(at) = lines.iter().position(|l| l.seq == seq) else {
        return ChoiceNow::Missing;
    };
    let line = &lines[at];
    if !line.choices {
        return ChoiceNow::Missing;
    }
    if line.chosen {
        return ChoiceNow::Answered;
    }
    if lines[at + 1..].iter().any(|l| l.person || l.choices) {
        return ChoiceNow::Replaced;
    }
    ChoiceNow::Open
}

/// What a press on a choice meets.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ChoicePress {
    /// It goes ahead.
    Go,
    /// The page saw the chat as it is, and the choice is not open.
    Closed,
    /// The chat changed since the page saw it, in a way that touches the
    /// choice: the page is told so and shows the chat as it is now.
    Stale,
}

/// Whether a press on a choice goes ahead, given the chat's version the
/// page saw, the version now, and where the choice stands now.
///
/// A chat's version goes up for things a choice does not depend on: the
/// line that brought the choice, the chat marked unread or read, the turn
/// ending. The page can hear of these a moment after it draws the choice,
/// so a press on a choice that is still open goes ahead whatever version
/// the page saw. A choice answered in another window, or replaced by a
/// newer turn, is refused as stale when the page had not seen that.
pub fn choice_press(seen: u32, now: u32, at: ChoiceNow) -> ChoicePress {
    match at {
        ChoiceNow::Open => ChoicePress::Go,
        ChoiceNow::Replaced if seen == now => ChoicePress::Go,
        _ if seen == now => ChoicePress::Closed,
        _ => ChoicePress::Stale,
    }
}
