use std::sync::Arc;
use std::sync::atomic::Ordering;

use super::data::{AGREED, CARD, SEEDED_427, STATE_SHIP, asks, obeya_kind, short_title};
use super::sent::SHAPED_SAID;
use super::world::World;
use super::{FACTORY, LOGIN};
use serde::Serialize;
use serde_json::{Value, json};

use crate::tools::Tool;
use crate::turn;
use obeya_core::asks::DraftKind;
use obeya_core::decide;
use obeya_core::decide::state::Kind;
use obeya_port::Fut;
use obeya_port::memory::Memory;
use obeya_port::model::{Answer, Args, Failure, Message, Model, ToolCall, ToolSpec};
use obeya_port::store::{
    Action, ChatKind, Choice, Choices, Draft, Filed, LineData, Owner, Speaker, Store,
};

/// Canned helper turns, by the prototype's rules.
pub struct FixtureModel(pub Arc<World>);

pub(super) const NEEDS_ME: &str = "Three things need you:\n\n- **#418** needs a decision on how rate limits count.\n- **#431** paused on a check.\n- **#425** is ready to start once approved.\n\nPick one under **Needs you** to go through it.";

pub(super) const RELEASE: &str = "**0.9 Ripeä Ilves**: 7 of 13 tickets finished.\n\n- Dark mode needs a final review.\n- The ticket wizard has 3 pieces left.\n- Rate limits wait on one decision from you.";

pub(super) fn split_of(text: &str, problem: bool) -> Vec<String> {
    if problem {
        return Vec::new();
    }
    let lower = text.to_lowercase();
    if lower.contains("search") {
        return vec![
            "Search box in the top bar".into(),
            "Find tickets by the words in their text".into(),
            "Show the best matches first".into(),
        ];
    }
    if lower.contains("email") || lower.contains("report") || lower.contains("weekly") {
        return vec![
            "Collect the week's finished work".into(),
            "Write the email".into(),
            "Send it every Friday".into(),
        ];
    }
    let short = decide::naming::title_from(text);
    vec![
        format!("{short}, a first version"),
        "Help text and friendly empty states".into(),
        "Checks that show it works".into(),
    ]
}

/// The line of a sample ticket's text a sample change replaces.
pub(super) const DONE_LINE: &str = "It works the way it is described here.";

/// A sample change asked for: a line that starts with "change", without its
/// lead, as a sentence. None for any other line.
pub(super) fn change_asked(u: &str) -> Option<String> {
    let t = u.trim();
    if !t.to_lowercase().starts_with("change") {
        return None;
    }
    let lower = t.to_lowercase();
    let rest = [
        "change it so that ",
        "change it so ",
        "change the ticket: ",
        "change the ticket so ",
        "change it: ",
        "change ",
    ]
    .iter()
    .find(|p| lower.starts_with(*p))
    .map_or(t, |p| &t[p.len()..])
    .trim();
    let mut c = rest.chars();
    let first: String = c.next()?.to_uppercase().collect();
    let s = format!("{first}{}", c.as_str());
    Some(if s.ends_with(['.', '?', '!']) {
        s
    } else {
        format!("{s}.")
    })
}

/// The ticket's text in the brief the helper is given.
pub(super) fn brief_text(system: &str) -> String {
    system
        .lines()
        .find_map(|l| l.strip_prefix(turn::TICKET_DATA))
        .and_then(|b| serde_json::from_str::<Value>(b).ok())
        .and_then(|v| v["text"].as_str().map(str::to_owned))
        .unwrap_or_default()
}

/// The first line under a heading of a ticket's text.
pub(super) fn under(text: &str, heading: &str) -> Option<String> {
    let mut lines = text
        .lines()
        .skip_while(|l| l.trim() != format!("## {heading}"));
    lines.next()?;
    lines
        .map(str::trim)
        .find(|l| !l.is_empty())
        .filter(|l| !l.starts_with('#'))
        .map(|l| l.trim_start_matches("- ").to_owned())
}

/// A sample answer to a question about a ticket, from its text.
pub(super) fn text_answer(n: u64, text: &str) -> String {
    match (under(text, "What"), under(text, "Done when")) {
        (Some(w), Some(d)) => {
            format!("#{n}'s text says: \u{201c}{w}\u{201d} It is done when \u{201c}{d}\u{201d}")
        }
        (Some(w), None) => {
            format!("#{n}'s text says: \u{201c}{w}\u{201d} It does not say when it is done.")
        }
        _ => format!("#{n}'s text does not say what it does."),
    }
}

/// When a sample draft is done, in the prototype's words.
pub(super) const DRAFT_DONE: &str = "Done when: it works the way you described.";

/// A sample sub-ticket's text: what it is, and when it is done (D11).
pub(super) fn sub_body(title: &str) -> String {
    format!(
        "## What\n\n{title}.\n\n## Done when\n\n- It can be tried on its own, and what was built before it still works."
    )
}

/// A sub-ticket as the helper drafts it.
#[derive(Serialize)]
pub(super) struct SubArg {
    pub(super) title: String,
    pub(super) body: String,
}

pub(super) fn subs_json(titles: &[String]) -> Vec<SubArg> {
    titles
        .iter()
        .map(|t| SubArg {
            title: t.clone(),
            body: sub_body(t),
        })
        .collect()
}

/// A sample rule, as the prototype's: a new chat's first words that ask for
/// something to be built are drafted at once (D11). The words after a colon,
/// split at commas and "and", are its parts: two or more make an epic of
/// them, at most ten, and one stays one ticket. With no colon it stays one
/// ticket, and a fix is a problem, never split. The real helper judges the
/// size itself. Gives the kind, the title and the parts.
pub(super) fn first_draft(text: &str) -> Option<(DraftKind, String, Vec<String>)> {
    let lower = text.to_lowercase();
    let wants = [
        "add ",
        "build ",
        "make ",
        "fix ",
        "we need ",
        "i want ",
        "i would like ",
        "let people ",
    ];
    if !wants.iter().any(|w| lower.starts_with(w)) {
        return None;
    }
    let problem = lower.starts_with("fix ");
    let (head, rest) = text.split_once(':').unwrap_or((text, ""));
    let parts: Vec<String> = rest
        .replace(", and ", ",")
        .replace(" and ", ",")
        .replace(';', ",")
        .split(',')
        .map(|p| p.trim().trim_end_matches('.'))
        .filter(|p| !p.is_empty())
        .map(|p| {
            let mut c = p.chars();
            c.next()
                .map(|f| f.to_uppercase().chain(c).collect())
                .unwrap_or_default()
        })
        .collect();
    let parts = if problem || parts.len() < 2 {
        Vec::new()
    } else {
        parts.into_iter().take(decide::filing::SUBS_MAX).collect()
    };
    let kind = if problem {
        DraftKind::Problem
    } else {
        DraftKind::Idea
    };
    Some((kind, head.trim().trim_end_matches('.').to_owned(), parts))
}

/// A call of `tool`, with an id the fixture knows again in its result,
/// and `args` written as a model writes them.
pub(super) fn call(tool: Tool, args: impl Serialize) -> ToolCall {
    ToolCall {
        id: call_id(tool),
        name: tool.name().to_owned(),
        args: Args::parse(&serde_json::to_string(&args).unwrap_or_default()),
    }
}

pub(super) fn call_id(tool: Tool) -> String {
    format!("fx-{}", tool.name())
}

impl FixtureModel {
    pub(super) fn answer(&self, messages: &[Message]) -> Answer {
        let done = |text: String, calls: Vec<ToolCall>| Answer {
            text: Some(text),
            calls,
            tokens: 100,
            cut: false,
        };
        let system = messages.first().map(Message::text).unwrap_or("");
        // A turn the sample plugin shapes (D14).
        let shaped = system.contains(decide::skills::FROM_THE_PLUGIN);
        // A second round, after the tools ran: the same words again, or,
        // when the point for the text was refused, why; in a shaped turn,
        // also why a press was refused.
        if matches!(messages.last(), Some(Message::Tool { .. })) {
            let results: Vec<(String, Value)> = messages
                .iter()
                .rev()
                .map_while(|m| match m {
                    Message::Tool { call, result } => Some((call, result)),
                    _ => None,
                })
                .filter_map(|(call, result)| {
                    let v: Value = serde_json::from_str(result.as_str()).ok()?;
                    Some((call.clone(), v))
                })
                .collect();
            // A press refused as sent already: what was sent, and that the
            // factory acts on it at its next look (D16).
            if let Some(say) = results
                .iter()
                .find(|(id, v)| *id == call_id(Tool::ProposePress) && v["error"].is_string())
                .and_then(|(_, v)| v["say"].as_str())
            {
                return done(say.to_owned(), vec![]);
            }
            let refused = results.iter().find_map(|(id, v)| {
                ([Tool::ProposeText, Tool::ProposeChange, Tool::ReadProgress]
                    .into_iter()
                    .any(|t| *id == call_id(t))
                    || shaped && *id == call_id(Tool::ProposePress))
                .then(|| v["error"].as_str().map(str::to_owned))
                .flatten()
            });
            if let Some(why) = refused {
                return done(why, vec![]);
            }
            let said = messages
                .iter()
                .rev()
                .find(|m| matches!(m, Message::Assistant { .. }))
                .map(|m| m.text().to_owned())
                .unwrap_or_default();
            if said.trim().is_empty()
                && let Some(say) = results.iter().find_map(|(_, v)| v["say"].as_str())
            {
                return done(say.to_owned(), vec![]);
            }
            return done(said, vec![]);
        }
        let wizard = system.contains("help them file a good ticket");
        let about = system
            .lines()
            .find_map(|l| l.strip_prefix(turn::ABOUT))
            .and_then(|l| l.split('#').nth(1))
            .and_then(|l| l.trim_end_matches('.').parse::<u64>().ok());
        let users: Vec<&Message> = messages
            .iter()
            .filter(|m| matches!(m, Message::User(_)))
            .collect();
        let u = users.last().map(|m| m.text()).unwrap_or("");
        let prev = messages
            .iter()
            .rev()
            .find(|m| matches!(m, Message::Assistant { .. }))
            .map(Message::text)
            .unwrap_or("");
        // A note, in the person's place: its text.
        fn note(t: &str) -> Option<&str> {
            t.strip_prefix(turn::NOTE_LEAD)
        }
        let continued = |t: &str| note(t).is_some_and(|r| r.starts_with("Continued here from"));
        if u.starts_with(turn::INTRO) {
            return self.intro(about.unwrap_or(0));
        }
        if let Some(rest) = u.strip_prefix(turn::CATCH_UP_ASK) {
            let list =
                serde_json::from_str::<Vec<String>>(rest.trim_end_matches(')')).unwrap_or_default();
            let items: Vec<String> = list
                .iter()
                .map(|t| format!("- \u{201c}{t}\u{201d}"))
                .collect();
            let them = if list.len() == 1 { "it" } else { "them" };
            return done(
                format!(
                    "The work on #{} is done. What you asked while it was frozen:\n\n{}\n\nNothing in the work conflicts with {them}. Any of them can become a new ticket.",
                    about.unwrap_or(0),
                    items.join("\n")
                ),
                vec![],
            );
        }
        if let Some(rest) = note(u).and_then(|r| r.strip_prefix("Ran /")) {
            let name = rest.split([' ', '(']).next().unwrap_or("");
            let text = match name {
                "check" => {
                    "- #423 and #424 touch the dashboard's colours; both passed review.\n- #416 changes how requests are counted; the limit itself waits on #418.\n\nNothing that merged looks likely to break the release."
                }
                "standup" => {
                    "- Finished: #424.\n- Started: #429.\n- Stuck: #431, paused on a check."
                }
                "risks" => {
                    "- #419 and #420 wait on the decision in #418.\n- #428 starts only after #427 merges."
                }
                _ => "Done. Ask if anything in it needs a closer look.",
            };
            return done(text.to_owned(), vec![]);
        }
        if continued(u)
            || prev.is_empty()
                && users
                    .iter()
                    .any(|m| m.text().contains("Continued here from"))
        {
            return done(
                match about {
                    Some(n) => format!("Picked up here. Looking into it with #{n} in mind."),
                    None => "Picked up here. Carrying on from where this chat left off.".to_owned(),
                },
                vec![],
            );
        }
        let last_two: Vec<&str> = users.iter().rev().take(2).map(|m| m.text()).collect();
        if last_two.iter().any(|t| continued(t)) {
            return done(
                match about {
                    Some(n) => format!("Picked up here. Looking into it with #{n} in mind."),
                    None => "Picked up here. Carrying on from where this chat left off.".to_owned(),
                },
                vec![],
            );
        }
        if prev.starts_with("This sounds like what you discussed") {
            return done(
                match about {
                    Some(n) => format!("Looking into it here, with #{n} in mind."),
                    None => "Answering here.".to_owned(),
                },
                vec![],
            );
        }
        if u == "Not now" {
            return done("It stays as it is.".to_owned(), vec![]);
        }
        if u == "What needs me?" {
            return done(NEEDS_ME.to_owned(), vec![]);
        }
        if u == "How is 0.9 going?" {
            return done(RELEASE.to_owned(), vec![]);
        }
        // Sample rules, as the prototype's, for a ticket's chat (not an
        // epic's). While its own work goes on, a question is answered from
        // where it stands and a change asked for is kept for later (D6).
        let ticket_chat = !wizard && !system.contains(&format!("{}epic #", turn::ABOUT));
        if ticket_chat && let Some(n) = about {
            // Its own work: being built, or its blueprint drawn; not its epic's.
            let frozen_while = |kind: Kind| {
                system.contains(&format!(
                    "{}{}",
                    turn::FROZEN_WHILE,
                    decide::state::frozen_while(kind.word())
                ))
            };
            if frozen_while(Kind::Running) || frozen_while(Kind::Planning) {
                if asks(u) {
                    return done(
                        String::new(),
                        vec![call(Tool::ReadProgress, json!({"number": n}))],
                    );
                }
                return done(String::new(), vec![call(Tool::KeepForLater, json!({}))]);
            }
            // The blueprint sample's rules (D16), as the prototype's, while
            // the session is open: put into the ticket, the drafted blueprint
            // is filed by its answer; the session is ended by its own; and a
            // point settled goes to the planner in the person's words, since
            // the text is not read again until the session ends.
            if system.contains(turn::SESSION_IS_OPEN) {
                let low = u.to_lowercase();
                let draft = system.contains("\"drafted\":");
                if draft
                    && (low.contains("into the ticket") || low.contains("to the ticket"))
                    && (low.contains("plan") || low.contains("blueprint"))
                {
                    return done(
                        format!(
                            "The drafted blueprint for #{n} is the factory's newest comment on it. Press {} to make it the ticket's text.",
                            decide::blueprint::UPDATE_ISSUE
                        ),
                        vec![call(
                            Tool::ProposePress,
                            json!({"number": n, "kind": "answer", "choice": decide::blueprint::UPDATE_ISSUE}),
                        )],
                    );
                }
                if low.contains("end") && low.contains("session") {
                    return done(
                        format!(
                            "Press {} to end the blueprint's session. No new turn runs for it.",
                            decide::blueprint::END_SESSION
                        ),
                        vec![call(
                            Tool::ProposePress,
                            json!({"number": n, "kind": "answer", "choice": decide::blueprint::END_SESSION}),
                        )],
                    );
                }
                if u.split(|c: char| !c.is_alphanumeric())
                    .any(|w| w.eq_ignore_ascii_case("should"))
                    && let Some(point) = decide::text::point_of(u)
                {
                    return done(
                        String::new(),
                        vec![
                            call(Tool::ProposeText, json!({"number": n, "point": point})),
                            call(
                                Tool::ProposePress,
                                json!({"number": n, "kind": "reply", "words": u.trim()}),
                            ),
                        ],
                    );
                }
            }
            // A sample rule of the plugin's sample: "Hold it: why" asks for a
            // hold with that reason, which a shaped turn does not offer.
            if shaped && let Some(why) = u.strip_prefix("Hold it: ") {
                return done(
                    String::new(),
                    vec![call(
                        Tool::ProposePress,
                        json!({"number": n, "kind": "hold", "reason": why}),
                    )],
                );
            }
            if let Some(ask) = change_asked(u) {
                if system.contains(turn::FROZEN_WHILE) {
                    return done(String::new(), vec![call(Tool::KeepForLater, json!({}))]);
                }
                let text = brief_text(system);
                let body = if text.contains(DONE_LINE) {
                    text.replacen(DONE_LINE, &ask, 1)
                } else {
                    format!("{}\n\n{ask}", text.trim_end())
                };
                return done(
                    format!(
                        "This changes #{n}'s text as shown. Press {} to make the change; nothing is written before.",
                        decide::text::CHANGE_TICKET
                    ),
                    vec![call(
                        Tool::ProposeChange,
                        json!({"number": n, "body": body}),
                    )],
                );
            }
        }
        // A sample rule, as the prototype's: a line with "should" in a
        // ticket's chat settles a point its text does not have.
        if !wizard
            && let Some(n) = about
            && u.split(|c: char| !c.is_alphanumeric())
                .any(|w| w.eq_ignore_ascii_case("should"))
            && let Some(point) = decide::text::point_of(u)
        {
            let point = if point.ends_with(['.', '?', '!']) {
                point
            } else {
                format!("{point}.")
            };
            return done(
                format!(
                    "That is not in #{n}'s text yet, so a blueprint would not see it. Press {} to add it under {}. {}",
                    decide::text::ADD_TO_TICKET,
                    AGREED,
                    decide::text::ENDS_GO_AHEAD
                ),
                vec![call(
                    Tool::ProposeText,
                    json!({"number": n, "point": point}),
                )],
            );
        }
        if ticket_chat
            && let Some(n) = about
            && asks(u)
        {
            return done(text_answer(n, &brief_text(system)), vec![]);
        }
        if !wizard {
            return done(
                format!(
                    "Looking into #{}. The answer will follow here.",
                    about.unwrap_or(0)
                ),
                vec![],
            );
        }
        let idea = "An idea for something new or better";
        let problem = "Something isn't working";
        match u {
            "Yes, please" => {
                return done(
                    "Is this an idea for something new or better, or is something not working?"
                        .to_owned(),
                    vec![call(
                        Tool::OfferChoices,
                        json!({"choices": [idea, problem]}),
                    )],
                );
            }
            "No, just asking" => {
                return done(
                    "Ask anything about how the work is going.".to_owned(),
                    vec![],
                );
            }
            x if x == idea => return done("What should it do?".to_owned(), vec![]),
            x if x == problem => {
                return done(
                    "What happens, and what did you expect instead?".to_owned(),
                    vec![],
                );
            }
            _ => {}
        }
        if prev.starts_with("What should it do?")
            || prev.starts_with("What happens, and what did you expect instead?")
        {
            return done(
                "This looks related to **Rate limits on the ticket API** (#415). Add it there?"
                    .to_owned(),
                vec![call(
                    Tool::OfferChoices,
                    json!({"choices": ["Yes, add it to #415", "No, something new"]}),
                )],
            );
        }
        if u.starts_with("Yes, add it to #") || u == "No, something new" {
            let epic = u
                .strip_prefix("Yes, add it to #")
                .and_then(|n| n.parse::<u64>().ok());
            let is_problem = users.iter().any(|m| m.text() == problem);
            // What the person said: the message before the question about an epic.
            let at = messages
                .iter()
                .rposition(|m| m.text().starts_with("This looks related to"))
                .unwrap_or(0);
            let said = messages[..at]
                .iter()
                .rev()
                .find(|m| matches!(m, Message::User(_)))
                .map(|m| m.text().to_owned())
                .unwrap_or_default();
            let subs = subs_json(&split_of(&said, is_problem));
            let mut text = if subs.is_empty() {
                "Here is the ticket. Review it, change what you need, and file when ready."
                    .to_owned()
            } else {
                format!(
                    "This is more than one piece of work, so it is split into **{} sub-tickets** that can be built one at a time. Review them, untick any you do not want, and file when ready.",
                    subs.len()
                )
            };
            if shaped {
                text.push_str(SHAPED_SAID);
            }
            let mut args = json!({
                "kind": if is_problem {
                    DraftKind::Problem
                } else {
                    DraftKind::Idea
                },
                "title": short_title(&said),
                "body": format!("What: {said}.\n\n{DRAFT_DONE}"),
                "subs": subs,
            });
            if let Some(e) = epic {
                args["epic"] = json!(e);
            }
            return done(text, vec![call(Tool::DraftTicket, args)]);
        }
        if prev.is_empty()
            && let Some((kind, title, parts)) = first_draft(u)
        {
            let mut text = if parts.is_empty() {
                "This is one piece of work, so it stays one ticket. Review it, change what you need, and file when ready.".to_owned()
            } else {
                format!(
                    "This is more than one piece of work, so it is drafted as an epic of **{} tickets**, built in this order. Review them, untick any you do not want, and file when ready.",
                    parts.len()
                )
            };
            if shaped {
                text.push_str(SHAPED_SAID);
            }
            let args = json!({
                "kind": kind,
                "title": short_title(&title),
                "body": format!("What: {}.\n\n{DRAFT_DONE}", u.trim_end_matches('.')),
                "subs": subs_json(&parts),
            });
            return done(text, vec![call(Tool::DraftTicket, args)]);
        }
        done(
            "Write it up as a ticket?".to_owned(),
            vec![call(
                Tool::OfferChoices,
                json!({"choices": ["Yes, please", "No, just asking"]}),
            )],
        )
    }

    pub(super) fn intro(&self, n: u64) -> Answer {
        let w = &self.0;
        let done = |text: String, calls: Vec<ToolCall>| Answer {
            text: Some(text),
            calls,
            tokens: 100,
            cut: false,
        };
        let title = w.title(n).unwrap_or_default();
        let parts = w.parts(n);
        if !parts.is_empty() {
            let finished = parts
                .iter()
                .filter(|p| w.state_of(**p).as_deref() == Some(STATE_SHIP))
                .count();
            let left: Vec<String> = parts
                .iter()
                .filter(|p| w.state_of(**p).as_deref() != Some(STATE_SHIP))
                .map(|p| {
                    let kind = obeya_kind(&w.state_of(*p).unwrap_or_default());
                    format!(
                        "- **#{p}** {}, {}",
                        w.title(*p).unwrap_or_default(),
                        decide::state::state_words(&kind)
                    )
                })
                .collect();
            return done(
                format!(
                    "**{title}**: {finished} of {} pieces are finished. Still to do:\n\n{}",
                    parts.len(),
                    left.join("\n")
                ),
                vec![call(
                    Tool::ProposePress,
                    json!({"number": n, "kind": "top"}),
                )],
            );
        }
        match n {
            418 => done(
                "Rate limits need one decision: should a limit apply to **each account** or to **each internet address**?\n\nPer account is fairer when many people share one network. Per address also limits anyone not signed in.".to_owned(),
                vec![
                    call(Tool::ProposePress, json!({"number": 418, "kind": "answer", "choice": "Per account"})),
                    call(Tool::ProposePress, json!({"number": 418, "kind": "answer", "choice": "Per internet address"})),
                ],
            ),
            431 => done(
                "#431 paused because an automatic check ran longer than allowed. The change itself passed review; nothing is broken.\n\nTrying again is the usual fix.".to_owned(),
                vec![call(Tool::ProposePress, json!({"number": 431, "kind": "retry"}))],
            ),
            425 => done(
                "#425 removes an old version of the ticket wizard that is no longer used. It starts once approved.".to_owned(),
                vec![call(Tool::ProposePress, json!({"number": 425, "kind": "start"}))],
            ),
            _ => {
                let kind = obeya_kind(&w.state_of(n).unwrap_or_default());
                done(format!("**#{n}** {title} is {}.", decide::state::state_words(&kind)), vec![])
            }
        }
    }
}

impl Model for FixtureModel {
    fn ask<'a>(
        &'a self,
        messages: &'a [Message],
        _tools: &'a [ToolSpec],
    ) -> Fut<'a, Result<Answer, Failure>> {
        Box::pin(async move { Ok(self.answer(messages)) })
    }
}

/// The fixture person's store, as the prototype seeds it: their chats, two
/// pins, recently opened tickets and the commands, the shared ones too.
/// A helper's question with `items`, and the one chosen.
pub(super) fn asked(items: Vec<Choice>, chosen: Option<&str>) -> LineData {
    LineData {
        choices: Some(Choices {
            offer: false,
            items,
            chosen: chosen.map(str::to_owned),
        }),
        ..LineData::default()
    }
}

/// The tour was offered already, unless `first`: a first sign-in.
pub fn seed(
    world: &World,
    stores: &dyn Store,
    memory: &dyn Memory,
    first: bool,
    now: i64,
) -> Result<(), String> {
    let (alice, bobby) = (&stores.owner(LOGIN)?, &stores.owner(OTHER)?);
    // The read of the person's own commands opens their file first, so a
    // store that cannot be opened fails the seed here, as it did.
    for c in stores.commands(alice, FACTORY)? {
        stores.remove_command(alice, FACTORY, &c.name)?;
        stores.share_command(FACTORY, &c.name, alice, None, 0)?;
    }
    if let Some(e) = stores.clear(alice, None)?.after {
        return Err(e.into());
    }
    memory.clear(alice, None).map_err(|e| e.to_string())?;
    stores.forget_uses(alice)?;
    stores.set_anchors(alice, FACTORY, &obeya_port::store::Anchors::default())?;
    stores.set_toured(alice, (!first).then_some(now))?;
    let h = |hours: i64| now - hours * 3_600_000;
    let title = |n: u64| world.title(n).unwrap_or_default();

    let line =
        |cid: &str, at: i64, who: Speaker, text: &str, data: LineData| -> Result<(), String> {
            let (l, _) = stores.append(alice, cid, at, who.clone(), text, data)?;
            if who != Speaker::Status {
                memory
                    .add(
                        alice,
                        &obeya_port::memory::Doc {
                            factory: FACTORY.to_owned(),
                            cid: cid.to_owned(),
                            seq: l.seq,
                            at,
                            who: who.as_str().to_owned(),
                            text: text.to_owned(),
                        },
                    )
                    .map_err(|e| e.to_string())?;
            }
            Ok(())
        };
    // The prototype's chat ids, so an address to one holds across resets.
    let chat = |cid: &str, kind: ChatKind, ticket: Option<u64>, t: Option<String>| {
        stores
            .make_chat(alice, FACTORY, cid, kind, ticket, t, now)?
            .ok_or_else(|| format!("the chat id {cid} cannot be used"))
    };
    let ask_kind = "Is this an idea for something new or better, or is something not working?";
    let idea = "An idea for something new or better";

    for (cid, t, hours, ask, filed) in [
        ("sg4nf3e7s", "Sign-in feels slow", 520, false, None),
        ("dvedat2s9", "Can tickets have due dates?", 470, true, None),
        ("sp3x9rt4e", "Spreadsheet export", 400, false, Some(450)),
        ("r3ea5en7s", "Release notes", 210, false, Some(445)),
    ] {
        let c = chat(cid, ChatKind::Wizard, None, Some(t.to_owned()))?;
        if ask {
            line(&c.cid, h(hours), Speaker::Person, t, LineData::default())?;
            line(
                &c.cid,
                h(hours),
                Speaker::Helper,
                "Not yet. It can be written up as an idea for the team.",
                LineData::default(),
            )?;
            // A line of a kind a later plugin adds, with its blocks: it is
            // drawn as its text (D31).
            let blocks = json!({"blocks": [{"type": "table", "rows": [["In line", 3], ["Being built", 2], ["In review", 2]]}]});
            line(
                &c.cid,
                h(hours),
                Speaker::Other("card".to_owned()),
                CARD,
                serde_json::from_value(blocks).map_err(|e| e.to_string())?,
            )?;
        } else {
            line(
                &c.cid,
                h(hours),
                Speaker::Person,
                "Start a new ticket",
                LineData::default(),
            )?;
            line(
                &c.cid,
                h(hours),
                Speaker::Helper,
                ask_kind,
                LineData::default(),
            )?;
        }
        if let Some(n) = filed {
            line(
                &c.cid,
                h(hours),
                Speaker::Note,
                &format!("@{LOGIN} filed #{n}"),
                LineData::default(),
            )?;
            stores.set_filed(alice, &c.cid, n)?;
            stores.watch(alice, FACTORY, n, &c.cid)?;
        }
    }

    let c = chat(
        "wk7r3p2tm",
        ChatKind::Wizard,
        None,
        Some("Weekly report by email".to_owned()),
    )?;
    let at = h(190);
    line(
        &c.cid,
        at,
        Speaker::Person,
        "Start a new ticket",
        LineData::default(),
    )?;
    let items = vec![
        Choice::new(0, idea, Action::Reply),
        Choice::new(1, "Something isn't working", Action::Reply),
    ];
    line(
        &c.cid,
        at,
        Speaker::Helper,
        ask_kind,
        asked(items, Some("c1")),
    )?;
    line(&c.cid, at, Speaker::Person, idea, LineData::default())?;
    line(
        &c.cid,
        at,
        Speaker::Person,
        "A short email every Friday with what merged that week",
        LineData::default(),
    )?;
    line(
        &c.cid,
        at,
        Speaker::Note,
        &format!("@{LOGIN} filed #436"),
        LineData::default(),
    )?;
    let d = Draft {
        kind: DraftKind::Idea,
        title: "Weekly report by email".to_owned(),
        body: "A short email every Friday with what merged that week".to_owned(),
        epic: None,
        split: false,
        subs: Vec::new(),
        filed: Some(Filed {
            number: 436,
            subs: Vec::new(),
        }),
        shaped: None,
    };
    stores.set_draft(alice, &c.cid, Some(&d))?;
    stores.set_filed(alice, &c.cid, 436)?;
    stores.watch(alice, FACTORY, 436, &c.cid)?;

    // A ticket's chat opens with the helper's word on it, as a new one does.
    let c = chat("dk4m6de2h", ChatKind::Epic, Some(421), Some(title(421)))?;
    line(
        &c.cid,
        h(26),
        Speaker::Helper,
        &format!("**{}** has three pieces: #422, #423 and #424.", title(421)),
        LineData::default(),
    )?;
    line(
        &c.cid,
        h(26),
        Speaker::Person,
        "Is dark mode ready for 0.9?",
        LineData::default(),
    )?;
    line(
        &c.cid,
        h(26),
        Speaker::Helper,
        "Two of three pieces are finished; the last is in review. It is on track for 0.9.",
        LineData::default(),
    )?;
    for n in [421, 422, 423, 424] {
        stores.watch(alice, FACTORY, n, &c.cid)?;
    }
    stores.set_pinned(alice, &c.cid, Some(now - 2))?;

    let c = chat("w4z7rdk2a", ChatKind::Ticket, Some(427), Some(title(427)))?;
    line(
        &c.cid,
        h(22),
        Speaker::Helper,
        &format!("**#427** {} is being built.", title(427)),
        LineData::default(),
    )?;
    line(
        &c.cid,
        h(22),
        Speaker::Person,
        "Will #427 be ready this week?",
        LineData::default(),
    )?;
    line(
        &c.cid,
        h(22),
        Speaker::Helper,
        SEEDED_427,
        LineData::default(),
    )?;
    stores.watch(alice, FACTORY, 427, &c.cid)?;
    stores.set_pinned(alice, &c.cid, Some(now - 1))?;

    let c = chat(
        "sb9x4tk3q",
        ChatKind::Wizard,
        None,
        Some("Search box for tickets".to_owned()),
    )?;
    let at = h(2);
    line(
        &c.cid,
        at,
        Speaker::Person,
        "Start a new ticket",
        LineData::default(),
    )?;
    line(&c.cid, at, Speaker::Helper, ask_kind, LineData::default())?;
    line(&c.cid, at, Speaker::Person, idea, LineData::default())?;
    line(
        &c.cid,
        at,
        Speaker::Person,
        "A search box in the top bar that finds tickets by words in them",
        LineData::default(),
    )?;
    let items = vec![
        Choice::new(0, "Yes, add it to #430", Action::Reply),
        Choice::new(1, "No, something new", Action::Reply),
    ];
    line(
        &c.cid,
        at,
        Speaker::Helper,
        "This looks related to **Search across tickets and chats** (#430). Add it there?",
        asked(items, None),
    )?;

    for (n, hours) in [
        (416, 120),
        (419, 96),
        (435, 70),
        (440, 50),
        (418, 26),
        (424, 20),
        (431, 3),
        (427, 1),
    ] {
        stores.opened(alice, FACTORY, n, h(hours))?;
    }
    let standup = obeya_port::store::Command {
        name: "standup".to_owned(),
        text: "Summarise what finished, what started and what is stuck since yesterday.".to_owned(),
        by: Some(LOGIN.to_owned()),
        cid: None,
        shared: false,
        builtin: false,
    };
    stores.save_command(alice, FACTORY, &standup, now)?;
    stores.share_command(
        FACTORY,
        "check",
        bobby,
        Some("Check what merged since the last release for anything that could break, and summarise it."),
        now,
    )?;
    stores.share_command(
        FACTORY,
        "risks",
        &stores.owner("sam")?,
        Some("List the open tickets most likely to slip from the next release, and why."),
        now,
    )?;
    // Another person's own chat about #431, which alice's debug output
    // never shows (D17, AGENTS rule 3).
    if let Some(e) = stores.clear(bobby, None)?.after {
        return Err(e.into());
    }
    let c = stores
        .make_chat(
            bobby,
            FACTORY,
            OTHER_CHAT,
            ChatKind::Ticket,
            Some(431),
            Some(title(431)),
            now,
        )?
        .ok_or_else(|| format!("the chat id {OTHER_CHAT} cannot be used"))?;
    stores.append(
        bobby,
        &c.cid,
        h(5),
        Speaker::Person,
        OTHER_SAID,
        LineData::default(),
    )?;
    Ok(())
}

/// The other person of the fixture, their chat about #431, and their words
/// in it.
pub(super) const OTHER: &str = "bobby";

pub const OTHER_CHAT: &str = "bq7k4m9x2";

pub const OTHER_SAID: &str = "Bobby's own question about the check that paused #431";

/// The fixture's own config, as `config.json` would name it: the world's
/// one factory, served at `at`, bound to `bound` (any free local port when
/// none), on the fixture's own model.
pub fn site(at: &str, bound: Option<std::net::SocketAddr>) -> crate::config::Config {
    use crate::config;
    config::Config {
        obeya: config::Obeya {
            listen: bound.unwrap_or_else(|| std::net::SocketAddr::from(([127, 0, 0, 1], 0))),
            url: format!("http://{at}"),
            model: "fixture".to_owned(),
            pool: "fixture".to_owned(),
            limits: config::Limits::default(),
            attachments: true,
            memory: config::MemoryKind::Local,
            // The fixture's own setting is its world's: off until a reset
            // turns it on (`POST /fixture/reset {"experimental": "on"}`).
            experimental: false,
        },
        gateway_url: "http://gateway.example.org".to_owned(),
        workshop: config::WorkshopReach {
            url: "http://industry.example.org".to_owned(),
            landing: "http://industry.example.org".to_owned(),
        },
        industry_version: (),
        industry_apis: Default::default(),
        factories: [(FACTORY.to_owned(), config::Factory { dashboard: None })]
            .into_iter()
            .collect(),
    }
}

/// The fixture's memory: the local one, whose search by words fails while
/// the world says the person's chats cannot be searched, so the page's
/// unreadable search can be seen.
pub struct FixtureMemory {
    pub inner: obeya_adapters::memory::LocalMemory,
    pub world: Arc<World>,
}

impl Memory for FixtureMemory {
    fn add(
        &self,
        owner: &Owner,
        doc: &obeya_port::memory::Doc,
    ) -> Result<(), obeya_port::memory::Fail> {
        self.inner.add(owner, doc)
    }
    fn search_words(
        &self,
        owner: &Owner,
        words: &str,
        limit: usize,
    ) -> Result<Vec<obeya_port::memory::Hit>, obeya_port::memory::Fail> {
        if self.world.search_down.load(Ordering::Relaxed) {
            return Err(obeya_port::memory::Fail::Unreadable);
        }
        self.inner.search_words(owner, words, limit)
    }
    fn search_meaning(
        &self,
        owner: &Owner,
        words: &str,
        limit: usize,
    ) -> Result<Vec<obeya_port::memory::Hit>, obeya_port::memory::Fail> {
        self.inner.search_meaning(owner, words, limit)
    }
    fn remove(
        &self,
        owner: &Owner,
        factory: &str,
        cid: &str,
    ) -> Result<(), obeya_port::memory::Fail> {
        self.inner.remove(owner, factory, cid)
    }
    fn clear(
        &self,
        owner: &Owner,
        factories: Option<&[&str]>,
    ) -> Result<(), obeya_port::memory::Fail> {
        self.inner.clear(owner, factories)
    }
}
