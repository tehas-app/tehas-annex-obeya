//! The model port: what a helper turn asks a model and what comes back,
//! in Obeya's terms. The gateway's wire is written in gateway.rs alone;
//! the fixture and the tests answer these types.

use serde_json::{Map, Value};

use crate::Fut;

/// A model to ask: the gateway, or a script in tests and the fixture.
pub trait Model: Send + Sync {
    /// One answer to `messages`, with `tools` on offer. Never streams.
    fn ask<'a>(
        &'a self,
        messages: &'a [Message],
        tools: &'a [ToolSpec],
    ) -> Fut<'a, Result<Answer, Failure>>;
}

/// One message of a turn, in the order the model reads them.
#[derive(Clone, Debug, PartialEq)]
pub enum Message {
    /// Obeya's instructions and the chat's data. First, once.
    System(String),
    /// The person's words, or Obeya's own words in their place, marked as
    /// such in the text.
    User(String),
    /// What the model said earlier: its words, and the tools it called.
    /// No words (`None`) is a message that only called tools.
    Assistant {
        text: Option<String>,
        calls: Vec<ToolCall>,
    },
    /// What one call answered, for the call with id `call`.
    Tool { call: String, result: Shown },
}

impl Message {
    /// The words of any message; empty for an assistant that only called.
    pub fn text(&self) -> &str {
        match self {
            Message::System(t) | Message::User(t) => t,
            Message::Assistant { text, .. } => text.as_deref().unwrap_or(""),
            Message::Tool { result, .. } => result.as_str(),
        }
    }
}

/// A tool's result as the model reads it: JSON text of at most 24,000
/// bytes, written by tools.rs and fitted by turn.rs.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Shown(String);

impl Shown {
    pub fn new(json: String) -> Shown {
        Shown(json)
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// One tool the model called.
#[derive(Clone, Debug, PartialEq)]
pub struct ToolCall {
    /// Unique in its answer, or `call-<i>`; a result names it.
    pub id: String,
    /// As the model wrote it: untrusted, maybe no tool's name.
    pub name: String,
    pub args: Args,
}

/// A call's arguments as the model gave them: an object of named fields,
/// untrusted. A field missing or of another type reads as absent, so a
/// tool answers a bad call with its own refusal.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Args(Map<String, Value>);

impl Args {
    /// `text` as arguments: a JSON object, or none at all.
    pub fn parse(text: &str) -> Args {
        match serde_json::from_str(text) {
            Ok(Value::Object(fields)) => Args(fields),
            _ => Args::default(),
        }
    }

    /// A whole number at or above zero.
    pub fn number(&self, key: &str) -> Option<u64> {
        self.0.get(key).and_then(Value::as_u64)
    }

    pub fn text(&self, key: &str) -> Option<&str> {
        self.0.get(key).and_then(Value::as_str)
    }

    /// The texts of a list; what is not text is left out.
    pub fn texts(&self, key: &str) -> Vec<&str> {
        self.0
            .get(key)
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
            .collect()
    }

    /// The objects of a list, each as arguments; a non-object is one with
    /// no fields, so it is refused, not skipped.
    pub fn items(&self, key: &str) -> Vec<Args> {
        self.0
            .get(key)
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .map(|v| v.as_object().cloned().map(Args).unwrap_or_default())
            .collect()
    }

    /// The arguments as the model is shown them again: the bytes the JSON
    /// writer gives the same object, keys in the order they came.
    pub fn to_json(&self) -> String {
        serde_json::to_string(&self.0).unwrap_or_default()
    }
}

/// A tool on offer.
#[derive(Clone, Debug, PartialEq)]
pub struct ToolSpec {
    /// The tool's name, as tools.rs names it.
    pub name: &'static str,
    pub about: &'static str,
    pub takes: Fields,
}

/// The fields of an object, in order, and those that must be given. No
/// other field is allowed.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Fields {
    pub fields: Vec<(&'static str, Param)>,
    pub required: &'static [&'static str],
}

/// What one field takes.
#[derive(Clone, Debug, PartialEq)]
pub enum Param {
    /// A whole number.
    Number,
    /// A text, one of `one_of` when given.
    Text {
        one_of: Option<&'static [&'static str]>,
        about: Option<&'static str>,
    },
    /// A list of texts.
    Texts {
        min: Option<usize>,
        max: Option<usize>,
    },
    /// A list of objects of `fields`.
    Objects {
        fields: Fields,
        max: Option<usize>,
        about: Option<&'static str>,
        /// Writes the list's most before its description and its items, the
        /// order v0.6.3 sends for the draft's sub-tickets. Only they set it;
        /// it keeps the gateway's wire byte for byte.
        max_first: bool,
    },
}

impl Param {
    /// Any text.
    pub const fn text() -> Param {
        Param::Text {
            one_of: None,
            about: None,
        }
    }

    /// Any text, described.
    pub const fn about(about: &'static str) -> Param {
        Param::Text {
            one_of: None,
            about: Some(about),
        }
    }

    /// One of `words`.
    pub const fn one_of(words: &'static [&'static str]) -> Param {
        Param::Text {
            one_of: Some(words),
            about: None,
        }
    }
}

/// What came back, as far as it could be read.
#[derive(Clone, Debug, PartialEq)]
pub struct Answer {
    pub text: Option<String>,
    pub calls: Vec<ToolCall>,
    /// What it cost; never zero.
    pub tokens: u64,
    /// The model did not finish.
    pub cut: bool,
}

/// Why there is no answer. No words, so a server's text has no way to a
/// person or to the model.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Failure {
    /// The model is busy: trying again later may help.
    Busy,
    /// The model answered, and the answer cannot be read. It was asked,
    /// so it costs `tokens`, never nothing.
    Unreadable { tokens: u64 },
    /// No answer: the model could not be reached, refused, or did not
    /// answer in time.
    Other,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn arguments_read_as_the_tools_read_them() {
        let a = Args::parse(
            r#"{"number":457,"words":"fast","neg":-1,"half":1.5,"list":["a",2,"b"],"subs":[{"title":"T"},3]}"#,
        );
        assert_eq!(a.number("number"), Some(457));
        assert_eq!(a.number("neg"), None);
        assert_eq!(a.number("half"), None);
        assert_eq!(a.number("words"), None);
        assert_eq!(a.text("words"), Some("fast"));
        assert_eq!(a.text("number"), None);
        assert_eq!(a.text("nothing"), None);
        assert_eq!(a.texts("list"), vec!["a", "b"]);
        assert!(a.texts("words").is_empty());
        let subs = a.items("subs");
        assert_eq!(subs.len(), 2);
        assert_eq!(subs[0].text("title"), Some("T"));
        assert_eq!(subs[1], Args::default());
        assert!(a.items("number").is_empty());
    }

    #[test]
    fn arguments_that_are_not_an_object_are_none() {
        for text in ["", "not json", "[1]", "\"x\"", "null", "3"] {
            assert_eq!(Args::parse(text), Args::default(), "{text}");
        }
        assert_eq!(Args::default().to_json(), "{}");
    }

    #[test]
    fn arguments_are_written_again_as_they_came() {
        for text in [
            r#"{"b":1,"a":2}"#,
            r#"{"number":1.0,"words":"a \"quote\" and é"}"#,
            r#"{"subs":[{"title":"T","body":"B"}],"epic":null}"#,
        ] {
            let v: Value = serde_json::from_str(text).unwrap();
            assert_eq!(Args::parse(text).to_json(), v.to_string());
        }
    }

    #[test]
    fn a_messages_text_is_its_words() {
        assert_eq!(Message::System("s".into()).text(), "s");
        assert_eq!(Message::User("u".into()).text(), "u");
        let calls = vec![ToolCall {
            id: "c".into(),
            name: "a_tool".into(),
            args: Args::default(),
        }];
        assert_eq!(Message::Assistant { text: None, calls }.text(), "");
        let said = Message::Assistant {
            text: Some("a".into()),
            calls: vec![],
        };
        assert_eq!(said.text(), "a");
        let tool = Message::Tool {
            call: "c".into(),
            result: Shown::new("{}".into()),
        };
        assert_eq!(tool.text(), "{}");
    }
}
