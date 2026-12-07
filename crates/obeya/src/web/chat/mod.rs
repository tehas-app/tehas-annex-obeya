//! What happens in a chat after the person says something or presses: the
//! answers Obeya gives by its own rules (commands, chat mentions, a better
//! chat), the helper's turn otherwise, the presses a person makes from a
//! chat, the status lines when a ticket moves, and the stream of hints from
//! industry that tells Obeya to read again.
//!
//! Each of those four subjects is a module of its own, named for what it
//! knows: `commands`, `presses`, `news` and `upstream`. The modules are
//! private, and what the rest of `web` calls is re-exported here, so every
//! `chat::` name answers where it did before the split. What two parts
//! share stays here.

use super::App;
// The presses say these as `super::DOWN` and `super::NO_READ`, as they did
// when they sat here.
use super::{DOWN, NO_READ};
use obeya_core::asks::PressKind;
use obeya_port::store::{Line, LineData, Speaker};

mod commands;
mod news;
mod presses;
mod upstream;

pub(super) use self::commands::{START, filed, respond};
pub(super) use self::news::{Told, millwright_round, preview_up, status_change, tell_millwright};
pub(super) use self::presses::{
    CLOSED, Chosen, Done, NOT_A_PRESS, choosable, choose, close, press, with_stage,
};
pub(super) use self::upstream::{Ended, upstream};

fn note(app: &App, login: &str, factory: &str, cid: &str, text: &str) {
    let said = app.append(
        login,
        factory,
        cid,
        Speaker::Note,
        text,
        LineData::default(),
    );
    app.unkept(cid, "a note", said);
}

/// The press a note in a chat records, newest first among `lines`, on
/// ticket `n`: its kind, an answer's choice and when (ms).
pub(crate) fn newest_press(lines: &[Line], n: u64) -> Option<(PressKind, Option<&str>, i64)> {
    let p = lines.iter().rev().find_map(|l| {
        let p = l.data.pressed.as_ref()?;
        (l.who == Speaker::Note && p.n == n).then_some(p)
    })?;
    Some((PressKind::of(&p.kind)?, p.choice.as_deref(), p.at))
}
