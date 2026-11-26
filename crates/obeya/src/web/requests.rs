//! The page API's requests, as types. Each route reads its body into its
//! own type, and a body that does not read is refused with a 400 (Q13):
//! no field takes a default in place of what was sent. A key is left out
//! only where the type says what that means. Obeya's pages are the only
//! client (`assets/obeya-routes.js`), and the test below reads every body
//! they send through these types.

use std::collections::HashMap;

use bytes::Bytes;
use serde::Deserialize;
use serde::de::{DeserializeOwned, Deserializer, Error as _, IgnoredAny};
use serde_json::Value;

use obeya_core::asks::{AsCame, Close, PressKind};
use obeya_core::decide::closing::{Asked, Field};

/// The request's body: a JSON object, or nothing, which reads as `{}`.
pub(super) struct Body(Bytes);

impl Body {
    /// `raw` as a body, if it is empty or a JSON object.
    pub(super) fn of(raw: &Bytes) -> Option<Body> {
        if raw.is_empty() {
            return Some(Body(Bytes::from_static(b"{}")));
        }
        serde_json::from_slice::<HashMap<String, IgnoredAny>>(raw)
            .ok()
            .map(|_| Body(raw.clone()))
    }

    /// The body read as `T`, or none when it does not read as one.
    pub(super) fn read<T: DeserializeOwned>(&self) -> Option<T> {
        serde_json::from_slice(&self.0).ok()
    }
}

/// The chat's version a write was made on.
#[derive(Deserialize)]
pub(super) struct Versioned {
    pub(super) version: u32,
}

/// A sign-in's code and the verifier it was asked with.
#[derive(Deserialize)]
pub(super) struct SessionAsk {
    pub(super) code: String,
    pub(super) verifier: String,
}

/// Clearing the person's history, with its confirmation word.
#[derive(Deserialize)]
pub(super) struct ClearAsk {
    pub(super) confirm: String,
}

/// The releases' plan applied: the basis as it came, null when left out
/// (owner's call 4).
#[derive(Deserialize)]
pub(super) struct ApplyBody {
    #[serde(default)]
    pub(super) basis: AsCame,
}

/// A release press: `minor` or `patch`.
#[derive(Deserialize)]
pub(super) struct ReleaseBody {
    pub(super) kind: String,
}

/// A move on the board: the unit's pin as it came, an object (owner's call
/// 3), the slot, where in it (none is its end), and the board it was made
/// on (none when the page has not read one).
#[derive(Deserialize)]
pub(super) struct MoveBody {
    #[serde(deserialize_with = "object")]
    pub(super) pin: AsCame,
    pub(super) to: String,
    pub(super) at: Option<u64>,
    pub(super) basis: Option<String>,
}

/// A JSON object, kept as it came.
fn object<'de, D: Deserializer<'de>>(d: D) -> Result<AsCame, D::Error> {
    let o = serde_json::Map::<String, Value>::deserialize(d)?;
    Ok(AsCame::of(&Value::Object(o)))
}

/// The two anchors of the person's page.
#[derive(Deserialize)]
pub(super) struct AnchorsBody {
    pub(super) tasks: bool,
    pub(super) milestones: bool,
}

/// A message: its words and the ids of the files sent with it.
#[derive(Deserialize)]
pub(super) struct SayBody {
    pub(super) text: String,
    pub(super) files: Vec<String>,
}

/// A choice made in a line.
#[derive(Deserialize)]
pub(super) struct ChooseBody {
    pub(super) seq: u64,
    pub(super) choice: String,
}

/// The press in a line.
#[derive(Deserialize)]
pub(super) struct PressLineBody {
    pub(super) seq: u64,
}

/// A draft split or kept as one, and which sub-tickets are on. A key left
/// out leaves that part of the draft as it is.
#[derive(Deserialize)]
pub(super) struct DraftBody {
    pub(super) split: Option<bool>,
    pub(super) subs: Option<Vec<bool>>,
}

/// A chat pinned or unpinned.
#[derive(Deserialize)]
pub(super) struct PinBody {
    pub(super) on: bool,
}

/// A file sent to a chat: its name and its bytes in base64, each read as
/// sent, so the route says which of the two does not hold.
#[derive(Deserialize)]
pub(super) struct UploadBody {
    #[serde(default)]
    pub(super) name: Sent<String>,
    #[serde(default)]
    pub(super) data: Sent<String>,
}

/// A chat removed: whether it goes to its ticket's logbook first, and
/// whether that entry answers the millwright's ask.
#[derive(Deserialize)]
pub(super) struct RemoveBody {
    pub(super) log: bool,
    pub(super) answers_ask: bool,
}

/// A comment on a ticket, its words read as sent, and whether it answers
/// the millwright's ask.
#[derive(Deserialize)]
pub(super) struct CommentBody {
    #[serde(default)]
    pub(super) text: Sent<String>,
    pub(super) answers_ask: bool,
}

/// A debug output filed as an issue (D17), with the person's two answers.
/// Each field is read as sent, so the route says which one does not hold.
#[derive(Deserialize)]
pub(super) struct ReportBody {
    #[serde(default)]
    pub(super) title: Sent<String>,
    #[serde(default)]
    pub(super) expected: Sent<String>,
    #[serde(default)]
    pub(super) instead: Sent<String>,
    #[serde(default)]
    pub(super) body: Sent<String>,
}

/// A command of the person's own, its name and text read as sent so the
/// route says which one does not hold; left out, `shared` is not shared.
#[derive(Deserialize)]
pub(super) struct AddCommandBody {
    #[serde(default)]
    pub(super) name: Sent<String>,
    #[serde(default)]
    pub(super) text: Sent<String>,
    #[serde(default)]
    pub(super) shared: bool,
}

/// A command shared or kept to oneself.
#[derive(Deserialize)]
pub(super) struct ShareBody {
    pub(super) shared: bool,
}

/// What the page asks of a ticket: a close from its own dialog, or a press.
pub(super) enum TicketAct {
    Close(CloseAsk),
    Press(PressAsk),
}

impl<'de> Deserialize<'de> for TicketAct {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let whole = Value::deserialize(d)?;
        if whole.get("kind").and_then(Value::as_str) == Some(Close::WORD) {
            serde_json::from_value(whole)
                .map(TicketAct::Close)
                .map_err(D::Error::custom)
        } else {
            PressAsk::deserialize(whole)
                .map(TicketAct::Press)
                .map_err(D::Error::custom)
        }
    }
}

/// A field as it was sent: left out or null, of its type, or of another
/// type. The route, or `decide::closing` for a close, says in the field's
/// own sentence what each means.
#[derive(Default)]
pub(super) enum Sent<T> {
    #[default]
    Missing,
    Is(T),
    Other,
}

impl<T> Sent<T> {
    /// The field, when it was sent as its type.
    pub(super) fn given(self) -> Option<T> {
        match self {
            Sent::Is(t) => Some(t),
            Sent::Missing | Sent::Other => None,
        }
    }
}

impl<'de, T: DeserializeOwned> Deserialize<'de> for Sent<T> {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let v = Value::deserialize(d)?;
        if v.is_null() {
            return Ok(Sent::Missing);
        }
        Ok(serde_json::from_value(v).map_or(Sent::Other, Sent::Is))
    }
}

/// A close as the page's dialog sends it (D15). Each field is read as
/// sent, so `decide::closing::close_request` says in the person's words
/// which one does not hold.
#[derive(Deserialize)]
pub(super) struct CloseAsk {
    #[serde(default)]
    reason: Sent<String>,
    #[serde(default)]
    note: Sent<String>,
    #[serde(default)]
    of: Sent<u64>,
}

impl CloseAsk {
    /// The close as `decide::closing` reads it. A reason that is not text
    /// is no reason.
    pub(super) fn asked(&self) -> Asked<'_> {
        Asked {
            reason: match &self.reason {
                Sent::Is(r) => Some(r.as_str()),
                Sent::Missing | Sent::Other => None,
            },
            note: match &self.note {
                Sent::Missing => Field::Missing,
                Sent::Is(t) => Field::Is(t.as_str()),
                Sent::Other => Field::Other,
            },
            of: match self.of {
                Sent::Missing => Field::Missing,
                Sent::Is(m) => Field::Is(m),
                Sent::Other => Field::Other,
            },
        }
    }
}

/// A press on a ticket: its kind, an answer's label, a reply's words, and
/// the press whole, which any other press sends as it came (owner's call 2)
/// and the debug record keeps. A kind whose word names no press is none,
/// so the press is refused as no press, with its record kept.
pub(super) struct PressAsk {
    pub(super) kind: Option<PressKind>,
    pub(super) choice: Option<String>,
    pub(super) text: Option<String>,
    pub(super) whole: AsCame,
}

/// The kind of a press, an answer's label and a reply's words, each read
/// as text; a press's other fields go as they came, unread.
#[derive(Deserialize)]
struct Kind {
    kind: String,
}

#[derive(Deserialize)]
struct Answer {
    choice: String,
}

/// A reply's words as sent: words that are not text are refused in the
/// reply's own sentence, as words of the wrong length are.
#[derive(Deserialize)]
struct Reply {
    #[serde(default)]
    text: Sent<String>,
}

impl<'de> Deserialize<'de> for PressAsk {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let whole = Value::deserialize(d)?;
        let came = AsCame::of(&whole);
        let Kind { kind } = serde_json::from_value(whole.clone()).map_err(D::Error::custom)?;
        let kind = PressKind::of(&kind);
        let (choice, text) = match kind {
            Some(PressKind::Answer) => {
                let a: Answer = serde_json::from_value(whole).map_err(D::Error::custom)?;
                (Some(a.choice), None)
            }
            Some(PressKind::Reply) => {
                let r: Reply = serde_json::from_value(whole).map_err(D::Error::custom)?;
                (None, r.text.given())
            }
            _ => (None, None),
        };
        Ok(PressAsk {
            kind,
            choice,
            text,
            whole: came,
        })
    }
}

/// A press a helper's line offered, stored as industry takes it.
impl From<&obeya_store::Act> for PressAsk {
    fn from(act: &obeya_store::Act) -> PressAsk {
        PressAsk {
            kind: PressKind::of(&act.kind),
            choice: act.choice.clone(),
            text: act.text.clone(),
            whole: AsCame::of(&serde_json::json!(act)),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every body Obeya's pages send, as `test/bodies.test.mjs` holds the
    /// page's own asks to it: the ask's name, its method and path, and the
    /// bytes, or null for none.
    const PAGE_BODIES: &str = include_str!("../../assets/test/page-bodies.json");

    #[derive(Deserialize)]
    struct Sample {
        name: String,
        body: Option<String>,
    }

    fn reads<T: DeserializeOwned>(b: &Body) -> bool {
        b.read::<T>().is_some()
    }

    /// Whether `body` reads as the request of the ask `name`; none for an
    /// ask this test does not know, so a new ask must be added here.
    fn read_as(name: &str, b: &Body) -> Option<bool> {
        Some(match name {
            "signIn" => reads::<SessionAsk>(b),
            "clearHistory" => reads::<ClearAsk>(b),
            "removeChat" => reads::<RemoveBody>(b),
            "say" => reads::<Versioned>(b) && reads::<SayBody>(b),
            "choose" => reads::<Versioned>(b) && reads::<ChooseBody>(b),
            "pressLine" => reads::<Versioned>(b) && reads::<PressLineBody>(b),
            "draft" => reads::<Versioned>(b) && reads::<DraftBody>(b),
            "fileDraft" | "keepDraft" => reads::<Versioned>(b),
            "pin" => reads::<PinBody>(b),
            "upload" => reads::<UploadBody>(b),
            "act" => reads::<TicketAct>(b),
            "comment" => reads::<CommentBody>(b),
            "report" => reads::<ReportBody>(b),
            "apply" => reads::<ApplyBody>(b),
            "moveUnit" => reads::<MoveBody>(b),
            "prepare" | "release" => reads::<ReleaseBody>(b),
            "anchors" => reads::<AnchorsBody>(b),
            "addCommand" => reads::<AddCommandBody>(b),
            "shareCommand" => reads::<ShareBody>(b),
            // Routes that read no field: any object does.
            "signOut" | "newChat" | "markRead" | "plan" | "toured" | "removeCommand" => true,
            _ => return None,
        })
    }

    #[test]
    fn every_body_the_pages_send_reads_as_its_request() {
        let samples: Vec<Sample> = serde_json::from_str(PAGE_BODIES).expect("page-bodies.json");
        assert!(samples.len() > 30, "{}", samples.len());
        for s in samples {
            let raw = Bytes::from(s.body.clone().unwrap_or_default());
            let b = Body::of(&raw).unwrap_or_else(|| panic!("{}: not an object", s.name));
            let read = read_as(&s.name, &b);
            assert_eq!(read, Some(true), "{} {:?}", s.name, s.body);
        }
    }

    #[test]
    fn a_body_that_is_not_an_object_is_no_body() {
        for raw in ["[1]", "\"x\"", "1", "null", "{", "{} {}"] {
            assert!(Body::of(&Bytes::from(raw)).is_none(), "{raw}");
        }
        for raw in ["", "{}", " {\"a\": [1]} "] {
            assert!(Body::of(&Bytes::from(raw)).is_some(), "{raw}");
        }
    }

    #[test]
    fn a_press_reads_its_kind_and_keeps_the_rest_as_it_came() {
        // Each body names its press by `PressKind`'s word, as the pages
        // send it.
        let (start, answer, reply) = (
            PressKind::Start.word(),
            PressKind::Answer.word(),
            PressKind::Reply.word(),
        );
        let sent = format!(r#"{{"kind":"{start}","extra":{{"b":1,"a":2}},"text":5}}"#);
        let raw = Bytes::from(sent.clone());
        let Some(TicketAct::Press(p)) = Body::of(&raw).and_then(|b| b.read()) else {
            panic!("a press");
        };
        assert_eq!(p.kind, Some(PressKind::Start));
        assert_eq!(p.text, None);
        assert_eq!(
            serde_json::to_string(&p.whole).ok().as_deref(),
            Some(sent.as_str())
        );
        for off in [
            r#"{}"#.to_owned(),
            r#"{"kind":5}"#.to_owned(),
            format!(r#"{{"kind":"{answer}"}}"#),
            format!(r#"{{"kind":"{answer}","choice":2}}"#),
        ] {
            let b = Body::of(&Bytes::from(off.clone())).expect("an object");
            assert!(b.read::<TicketAct>().is_none(), "{off}");
        }
        // A word that names no press reads as none, for the route to refuse.
        let b = Body::of(&Bytes::from(r#"{"kind":"nudge"}"#)).expect("an object");
        let Some(TicketAct::Press(p)) = b.read() else {
            panic!("a press of no kind");
        };
        assert_eq!(p.kind, None);
        // A reply whose words are not text reads with none, so the reply's
        // own sentence refuses it.
        for off in [
            format!(r#"{{"kind":"{reply}"}}"#),
            format!(r#"{{"kind":"{reply}","text":null}}"#),
            format!(r#"{{"kind":"{reply}","text":["x"]}}"#),
        ] {
            let b = Body::of(&Bytes::from(off.clone())).expect("an object");
            let Some(TicketAct::Press(p)) = b.read() else {
                panic!("{off}: a press");
            };
            assert_eq!((p.kind, p.text), (Some(PressKind::Reply), None), "{off}");
        }
    }

    #[test]
    fn a_close_keeps_each_field_as_sent_for_its_checks() {
        let close = Close::WORD;
        let raw = Bytes::from(format!(
            r#"{{"kind":"{close}","reason":5,"note":["x"],"of":"431"}}"#
        ));
        let Some(TicketAct::Close(c)) = Body::of(&raw).and_then(|b| b.read()) else {
            panic!("a close");
        };
        let a = c.asked();
        assert_eq!((a.reason, a.note, a.of), (None, Field::Other, Field::Other));
        let raw = Bytes::from(format!(
            r#"{{"kind":"{close}","reason":"duplicate","note":null,"of":431}}"#
        ));
        let Some(TicketAct::Close(c)) = Body::of(&raw).and_then(|b| b.read()) else {
            panic!("a close");
        };
        let a = c.asked();
        assert_eq!(
            (a.reason, a.note, a.of),
            (Some("duplicate"), Field::Missing, Field::Is(431))
        );
    }
}
