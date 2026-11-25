//! A piece of a ticket's session console, checked and cleaned.

use serde::Serialize;

use crate::answers::Console;

/// The most of a console piece passed on to a page, in bytes.
pub const SESSION_PIECE_MAX: usize = 64 * 1024;

/// What a page is given of a console: `{"run": null}` when nothing has one,
/// else the piece, its keys in this order.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(untagged)]
pub enum Shown {
    NoRun {
        run: (),
    },
    Piece {
        run: String,
        live: bool,
        offset: u64,
        next: u64,
        size: u64,
        text: String,
    },
}

/// A piece of a ticket's session console as industry answers it, checked and
/// cleaned: `{"run": null}` when nothing has a console, else the run, whether
/// it is live, where the piece starts and where the next one does, and its
/// text with control characters but newline and tab taken out. None when the
/// piece does not hold.
pub fn session_piece(answer: &Console) -> Option<Shown> {
    let p = match answer {
        Console::NoRun(_) => return Some(Shown::NoRun { run: () }),
        Console::Piece(p) => p,
    };
    let run = Some(p.run.as_str()).filter(|r| !r.is_empty() && r.len() <= 100)?;
    let (live, offset, next, text) = (p.live, p.offset, p.next, p.text.as_str());
    if next < offset || text.len() > SESSION_PIECE_MAX {
        return None;
    }
    let size = p.size.unwrap_or(next);
    let clean: String = text
        .chars()
        .filter(|c| *c == '\n' || *c == '\t' || !c.is_control())
        .collect();
    Some(Shown::Piece {
        run: run.to_owned(),
        live,
        offset,
        next,
        size: size.max(next),
        text: clean,
    })
}
