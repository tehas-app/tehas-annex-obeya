//! The helper's offer rules (spec section 8): what one answer may offer,
//! from the ticket and the chat as read. The tools read and keep; these
//! decide. One point, one change and three proposals to an answer; a press
//! as the ticket allows it now; a move, a point, a change and a draft's
//! shape.

use crate::answers::{self, Pin, View};
use crate::asks::{DraftKind, PressKind};
use crate::decide::{blueprint, filing, presses, releases, skills, state, text, tickets::Ticket};

use super::filing::Shape;
use super::releases::Slot;

/// The most proposals one answer makes.
const PROPOSALS_MAX: usize = 3;
/// The most choices one answer offers.
const CHOICES_MAX: usize = 3;
/// The longest choice, in characters.
pub const CHOICE_CHARS: usize = 60;
/// What the helper does instead of a point or a change while a blueprint
/// session is open (D16).
pub const ANSWER_THE_PLANNER: &str = "when the person asked to answer the planner, offer their own words with propose_press, kind reply";
/// What the helper is told of the releases when they cannot be read
/// (OB-108).
pub const PLACES_UNREAD: &str = "the releases cannot be read just now";

/// Why an offer is not made: the reason for the helper, and what it says
/// or does instead, when the rule says.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct No {
    pub error: String,
    pub say: Option<String>,
    pub next: Option<&'static str>,
}

impl No {
    fn why(error: impl Into<String>) -> No {
        No {
            error: error.into(),
            say: None,
            next: None,
        }
    }

    fn then(error: impl Into<String>, next: &'static str) -> No {
        No {
            error: error.into(),
            say: None,
            next: Some(next),
        }
    }
}

/// Room for one more proposal, after `made`.
pub fn room(made: usize) -> Result<(), No> {
    if made >= PROPOSALS_MAX {
        return Err(No::why("three proposals are enough for one answer"));
    }
    Ok(())
}

/// Room for a point for the text: one to an answer.
pub fn one_point(made: bool) -> Result<(), No> {
    if made {
        return Err(No::why("one point for the text is enough for one answer"));
    }
    Ok(())
}

/// Room for a change to the text: one to an answer.
pub fn one_change(made: bool) -> Result<(), No> {
    if made {
        return Err(No::why("one change to the text is enough for one answer"));
    }
    Ok(())
}

/// The choices an answer offers, each trimmed, the empty left out: one to
/// three of at most 60 characters each.
pub fn choices(given: &[&str]) -> Result<Vec<String>, No> {
    let list: Vec<String> = given
        .iter()
        .map(|c| c.trim().to_owned())
        .filter(|c| !c.is_empty())
        .collect();
    if list.is_empty()
        || list.len() > CHOICES_MAX
        || list.iter().any(|c| c.chars().count() > CHOICE_CHARS)
    {
        return Err(No::why(
            "give one to three choices of at most 60 characters each",
        ));
    }
    Ok(list)
}

/// Whether ticket `t` is the chat's to change: the chat's own ticket
/// (`chat_ticket`), or a ticket of its epic.
pub fn here(chat_ticket: Option<u64>, t: &Ticket) -> bool {
    chat_ticket.is_some_and(|a| a == t.n || t.epic == Some(a))
}

/// Whether a press of `kind` may be offered on ticket `t` as listed, in a
/// turn shaped as `shaping` says, before the ticket's view is read.
pub fn press_on(t: &Ticket, kind: PressKind, shaping: &skills::Shaping) -> Result<(), No> {
    if t.frozen && presses::frozen_refuses(kind) {
        return Err(No::why(
            "the ticket is frozen while it or its epic is being blueprinted or built, so it is not held",
        ));
    }
    // D5: the person may move frozen work, but the helper does not offer to.
    if t.frozen && kind == PressKind::Top {
        return Err(No::why(
            "work in progress is never pulled from the production line, so it is not offered a move",
        ));
    }
    // D14: a hold posts its reason in one press, with no label to say what
    // shaped it.
    if shaping.shaped() && kind == PressKind::Hold {
        return Err(No::why(skills::shaped_refused(t.n, &shaping.labels)));
    }
    Ok(())
}

/// A hold's reason: one line.
pub fn hold_reason(given: Option<&str>) -> Result<String, No> {
    let reason = given.unwrap_or("").trim();
    if reason.is_empty() || reason.chars().count() > super::limits::HOLD_REASON_CHARS {
        return Err(No::why("a hold needs a reason of one line"));
    }
    Ok(reason.to_owned())
}

/// An answer's choice, as given.
pub fn answer_choice(choice: Option<&str>) -> Result<&str, No> {
    choice.ok_or_else(|| No::why("an answer needs one of the question's choices"))
}

/// A reply's words, as given.
pub fn reply_words(words: Option<&String>) -> Result<&String, No> {
    words.ok_or_else(|| No::why("a reply to the planner needs the person's own words"))
}

/// A reply carries only what the person wrote in the chat (`said`), quoted
/// as they wrote it, never the helper's words.
pub fn reply_own(words: &str, said: &[&str]) -> Result<(), No> {
    if !blueprint::own_words(words, said) {
        return Err(No::why(
            "a reply to the planner carries only the person's own words, quoted as they wrote them in this chat",
        ));
    }
    Ok(())
}

/// Whether a press is offered pressable, and why not when it is not.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Pressable {
    pub enabled: bool,
    pub why: Option<String>,
}

/// A press of `kind` checked against what the ticket allows now, from its
/// view read whole (`got`, none with no live session). A view that does
/// not read at all refuses the press as unreadable: what cannot be checked
/// is never offered (rule 4, the beta boss's F1 of 2026-11-26). A list
/// that reads and does not name this kind offers it enabled, as before,
/// for industry to keep or refuse. An answer is one the question offers,
/// by its label word for word (D26); a press the factory has not acted on
/// yet is not offered again (D16).
pub fn press_checked(
    kind: PressKind,
    choice: Option<&str>,
    got: Option<&answers::Ticket>,
) -> Result<Pressable, No> {
    let read: Option<&View> = match got {
        None => None,
        Some(t) => Some(
            t.view
                .as_ref()
                .ok_or_else(|| No::why("that ticket's view could not be read"))?,
        ),
    };
    // A press as the view lists it among its actions, each read as an
    // `Action` by its word.
    let action_of = |k: PressKind| {
        read.and_then(|r| r.actions.iter().find(|a| PressKind::of(&a.kind) == Some(k)))
    };
    if kind == PressKind::Reply && action_of(PressKind::Reply).is_none() {
        return Err(No::why("no question of the planner waits for a reply"));
    }
    let waiting = read.and_then(View::waiting);
    let answered = choice.filter(|_| kind == PressKind::Answer);
    if presses::waits_already(waiting.as_ref(), kind, answered) {
        let what = presses::pending_said(kind, answered);
        return Err(No {
            error: format!("{} {what}", presses::SENT_ALREADY),
            say: Some(what),
            next: Some("say it is sent and waits for the factory; offer nothing for it"),
        });
    }
    if kind == PressKind::Answer {
        let ok = read.is_some_and(|r| {
            r.question
                .as_ref()
                .is_some_and(|q| choice.is_some_and(|c| q.choice_of(c).is_some()))
        });
        if !ok {
            return Err(No::why("give one of the question's choices word for word"));
        }
    }
    let mut out = Pressable {
        enabled: true,
        why: None,
    };
    if let Some(rule) = action_of(kind) {
        out.enabled = rule.enabled;
        out.why = rule.why.as_deref().map(crate::plain::sentence);
    }
    Ok(out)
}

/// A press's label: a hold says its reason, a reply its words, any other
/// press its choice.
pub fn press_label(
    kind: PressKind,
    reason: Option<&str>,
    words: Option<&str>,
    choice: Option<&str>,
) -> String {
    presses::press_label(
        kind,
        match kind {
            PressKind::Hold => reason,
            PressKind::Reply => words,
            _ => choice,
        },
    )
}

/// A move of ticket `t` to `to`: what moves (the ticket, or its whole
/// epic), or why it is not offered. Work in progress never moves, and an
/// epic goes to the current release only from it, so with the releases
/// unread (`places_unread`) that move is refused as unread (OB-108).
pub fn move_of(t: &Ticket, to: Slot, places_unread: bool) -> Result<Pin, No> {
    if t.frozen {
        return Err(No::why(
            "work in progress is never pulled from the production line",
        ));
    }
    let pin = match (t.is_epic, t.epic) {
        (true, _) => Pin::Epic(t.n),
        (false, Some(e)) => Pin::Epic(e),
        (false, None) => Pin::Issue(t.n),
    };
    let epic = match pin {
        Pin::Epic(e) => Some(e),
        Pin::Issue(_) => None,
    };
    if places_unread && releases::needs_place(epic, to) {
        return Err(No::why(PLACES_UNREAD));
    }
    if let Some(why) = releases::epic_refused(epic, t.release.as_deref().and_then(Slot::of), to) {
        return Err(No::why(why));
    }
    Ok(pin)
}

/// A move's label, by where it goes.
pub fn move_label(to: Slot) -> &'static str {
    match to {
        Slot::Current => "Move it to the current release, as a patch",
        Slot::Next => "Move it to the next release",
        Slot::Backlog => "Move it to the backlog",
    }
}

/// Whether ticket `t`'s text is open to the helper's offers: frozen work
/// keeps its text (a change is kept for later, `kept_for_later`), and the
/// planner reads the text only when its session begins (D16).
fn text_open(t: &Ticket, kept_for_later: Option<&'static str>) -> Result<(), No> {
    if t.frozen {
        let why = text::text_frozen(t.n, &t.kind);
        return Err(match kept_for_later {
            Some(next) => No::then(why, next),
            None => No::why(why),
        });
    }
    if state::blueprint_open(&t.kind) {
        return Err(No::then(text::session_text(t.n), ANSWER_THE_PLANNER));
    }
    Ok(())
}

/// A point for ticket `t`'s text, offered from a chat whose ticket it is
/// or not (`here`): one or two plain sentences.
pub fn point_on(t: &Ticket, here: bool, point: Option<&str>) -> Result<String, No> {
    if !here {
        return Err(No::why(
            "only this chat's ticket, or a ticket of its epic, takes a point from it",
        ));
    }
    text_open(t, None)?;
    point.and_then(text::point_of).ok_or_else(|| {
        No::why(format!(
            "give the point as one or two plain sentences of at most {} characters",
            text::POINT_CHARS
        ))
    })
}

/// Whether ticket `t`'s text may be changed from a chat whose ticket it is
/// or not (`here`), before the ticket is read.
pub fn change_on(t: &Ticket, here: bool) -> Result<(), No> {
    if !here {
        return Err(No::why(
            "only this chat's ticket, or a ticket of its epic, is changed from it",
        ));
    }
    text_open(
        t,
        Some("keep the request for when that work is done, with keep_for_later"),
    )
}

/// The change to ticket `n`'s text, from its view as read: the person may
/// change it, and the title and body given make a change.
pub fn change_of(
    n: u64,
    view: &View,
    title: Option<&str>,
    body: Option<&str>,
) -> Result<text::Edit, No> {
    if !view.walk.may_change {
        return Err(No::why(text::not_yours(n)));
    }
    text::edit_of(&view.title, &view.text, title, body.unwrap_or("")).map_err(No::why)
}

/// A draft of the kind the word names, with its title, body and
/// sub-tickets, each a title and a body as given, trimmed: the kind and
/// its shape, or why it is refused. The words are the core's
/// [`DraftKind`]'s; a word outside them is refused, not guessed.
pub fn draft_of(
    kind: &str,
    title: &str,
    body: &str,
    subs: &[(&str, &str)],
) -> Result<(DraftKind, Shape), No> {
    let Some(kind) = DraftKind::of(kind) else {
        return Err(No::why("a draft is an idea or a problem"));
    };
    if !text::is_title(title) {
        return Err(No::why(text::title_refused()));
    }
    if body.chars().count() > text::TEXT_CHARS {
        return Err(No::why("the body is too long"));
    }
    for (t, b) in subs {
        if !text::is_title(t) {
            return Err(No::why(format!(
                "give each sub-ticket a title of one line, at most {} characters",
                text::TITLE_CHARS
            )));
        }
        if b.chars().count() > text::TEXT_CHARS {
            return Err(No::why("a sub-ticket's body is too long"));
        }
    }
    filing::draft_shape(kind, subs)
        .map(|s| (kind, s))
        .map_err(No::why)
}

/// A draft's shape as the helper is told it.
pub fn shape_said(shape: Shape) -> String {
    match shape {
        Shape::One => "one ticket".to_owned(),
        Shape::Epic(n) => format!("an epic of {n} tickets"),
    }
}

/// Whether ticket `t` may be the epic a draft is filed under: an epic, or a
/// ticket with parts.
pub fn takes_parts(t: &Ticket) -> bool {
    t.is_epic || !t.parts.is_empty()
}
