//! A draft's shape and what filing it says (D11).

use crate::asks::DraftKind;

use super::releases::{self, Slot};

/// The most sub-tickets one draft holds.
pub const SUBS_MAX: usize = 10;

/// How a draft is filed: one ticket, or an epic of its parts (D11).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shape {
    One,
    Epic(usize),
}

/// A draft's shape from its kind and its sub-tickets, each a title and a
/// body, or why the draft is refused. A problem is one ticket. An idea of
/// two or more separable parts is an epic of them; one part alone is the
/// ticket itself. Each part says what it is and when it is done, so it can
/// be built and reviewed on its own.
pub fn draft_shape(kind: DraftKind, subs: &[(&str, &str)]) -> Result<Shape, &'static str> {
    match subs.len() {
        0 => Ok(Shape::One),
        _ if kind == DraftKind::Problem => Err("a problem is one ticket, with no sub-tickets"),
        1 => Err("one part is one ticket: draft it with no sub-tickets"),
        n if n > SUBS_MAX => Err("at most ten sub-tickets: join the smaller ones"),
        n if subs
            .iter()
            .all(|(_, body)| names_part(body, "what") && names_part(body, "done when")) =>
        {
            Ok(Shape::Epic(n))
        }
        _ => Err("give each sub-ticket a What and a Done when"),
    }
}

/// Whether some line of a text starts with a part's name, as a heading, in
/// bold or before a colon: "## What", "**Done when:**", "What: ...".
fn names_part(text: &str, name: &str) -> bool {
    text.lines().any(|l| {
        let l = l
            .trim_start_matches(|c: char| c == '#' || c == '*' || c == '_' || c.is_whitespace())
            .to_lowercase();
        l.strip_prefix(name)
            .is_some_and(|rest| !rest.starts_with(|c: char| c.is_alphanumeric()))
    })
}

/// Names as a sentence lists them: "#1", "#1 and #2", "#1, #2 and #3".
pub fn listed(names: &[String]) -> String {
    match names {
        [] => String::new(),
        [one] => one.clone(),
        [rest @ .., last] => format!("{} and {last}", rest.join(", ")),
    }
}

/// What was filed, as industry answers it: `number` is the new ticket, or
/// the epic its sub-tickets joined (then no parent is filed), and `subs`
/// the new sub-tickets in order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Filing<'a> {
    pub number: u64,
    pub subs: &'a [u64],
    pub epic: Option<u64>,
}

impl Filing<'_> {
    /// Sub-tickets that joined an existing epic, with no parent of their own.
    pub fn joined(&self) -> bool {
        !self.subs.is_empty() && self.epic == Some(self.number)
    }

    /// The ticket a blueprint is asked for: the new ticket, or the first of the
    /// sub-tickets that joined an epic.
    pub fn first(&self) -> u64 {
        if self.joined() {
            self.subs[0]
        } else {
            self.number
        }
    }

    fn sub_list(&self) -> String {
        self.subs
            .iter()
            .map(|s| format!("#{s}"))
            .collect::<Vec<_>>()
            .join(", ")
    }

    /// The note in the chat that the person filed it.
    pub fn note(&self, login: &str) -> String {
        let (n, k) = (self.number, self.subs.len());
        if self.joined() {
            let s = if k == 1 { "" } else { "s" };
            format!(
                "@{login} filed {k} sub-ticket{s} of epic #{n} ({})",
                self.sub_list()
            )
        } else if k == 0 {
            format!("@{login} filed #{n}")
        } else {
            format!(
                "@{login} filed #{n} and {k} sub-tickets ({})",
                self.sub_list()
            )
        }
    }

    /// The helper's first word once it is filed.
    pub fn said(&self) -> String {
        let (n, k) = (self.number, self.subs.len());
        if self.joined() {
            let names: Vec<String> = self.subs.iter().map(|s| format!("**#{s}**")).collect();
            let next = if k == 1 {
                "The next step is a blueprint. Ask for one?"
            } else {
                "They are taken in order. Ask for a blueprint?"
            };
            format!("Filed as {}. {next}", listed(&names))
        } else if k == 0 {
            format!("Filed as **#{n}**. The next step is a blueprint. Ask for one?")
        } else {
            format!(
                "Filed as **#{n}**, with {k} sub-tickets under it. They are taken in order. Ask for a blueprint?"
            )
        }
    }

    /// Where it went, as the helper says it. `epic_title` is None when the
    /// epic's title cannot be read; the epic is still named.
    pub fn place(&self, slot: Option<Slot>, release: &str, epic_title: Option<&str>) -> String {
        match (self.epic, slot) {
            (Some(e), _) => {
                let who = if self.subs.len() > 1 {
                    "They are"
                } else {
                    "It is"
                };
                let name = epic_title.map_or(format!("#{e}"), |t| format!("#{e} {t}"));
                format!("{who} part of epic **{name}**, in **{release}**. An epic ships as one.")
            }
            (None, _) => releases::where_said(slot, release),
        }
    }
}
