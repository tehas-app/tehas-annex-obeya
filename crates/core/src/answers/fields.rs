use crate::decide::blueprint::Pressed;
use crate::decide::frozen::Progress;
use crate::outcomes::Fail;
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::*;

/// A JSON field or document in the order it came, read and written by
/// name: what an industry event holds beyond its named fields, and what a
/// debug event holds. Values stay inside it: a reader never takes one, and
/// what a writer puts back keeps the place it came from, so the JSON the
/// debug output writes is the bytes the answer was. Obeya's Rust reads the
/// named fields beside it, never through here.
#[derive(Clone, Debug, PartialEq)]
pub struct Fields {
    val: Value,
}

impl Default for Fields {
    fn default() -> Fields {
        Fields {
            val: Value::Object(Default::default()),
        }
    }
}

impl Fields {
    /// The text under `name`, when the field is there and a string.
    pub fn text(&self, name: &str) -> Option<&str> {
        self.val.get(name).and_then(Value::as_str)
    }

    /// The field under `name` as the debug output says it: a string as it
    /// is, none or missing as "none", anything else as its JSON.
    pub fn plain(&self, name: &str) -> String {
        self.at(name).plain_it()
    }

    /// This field itself, in the same words: a string as it is, null as
    /// "none", anything else as its JSON.
    pub fn plain_it(&self) -> String {
        match &self.val {
            Value::Null => "none".to_owned(),
            Value::String(s) => s.clone(),
            other => other.to_string(),
        }
    }

    /// Whether `name` is there and not null.
    pub fn present(&self, name: &str) -> bool {
        self.val.get(name).is_some_and(|v| !v.is_null())
    }

    /// Whether `name` is the JSON `true`.
    pub fn truthy(&self, name: &str) -> bool {
        self.val.get(name) == Some(&Value::Bool(true))
    }

    /// Whether `name` holds an object.
    pub fn is_object(&self, name: &str) -> bool {
        self.val.get(name).is_some_and(Value::is_object)
    }

    /// The field under `name`, when it is there.
    pub fn get(&self, name: &str) -> Option<Fields> {
        self.val.get(name).cloned().map(|val| Fields { val })
    }

    /// The items of this field itself, when it is an array.
    pub fn items(&self) -> Option<Vec<Fields>> {
        self.val
            .as_array()
            .map(|a| a.iter().cloned().map(|val| Fields { val }).collect())
    }

    /// The items of `name`, when it is an array.
    pub fn array(&self, name: &str) -> Option<Vec<Fields>> {
        self.val
            .get(name)
            .and_then(Value::as_array)
            .map(|a| a.iter().cloned().map(|val| Fields { val }).collect())
    }

    /// `name` as JSON text, `null` when it is not there: as the debug
    /// output has always printed a value it did not name.
    pub fn json_of(&self, name: &str) -> String {
        self.get(name)
            .map_or_else(|| "null".to_owned(), |v| v.json())
    }

    /// `name` becomes `value`: in place when it was there, last when it
    /// was not, as a set of fields writes.
    pub fn set(&mut self, name: &str, value: &impl Serialize) {
        let written = serde_json::to_value(value).unwrap_or(Value::Null);
        if !self.val.is_object() {
            self.val = Value::Object(Default::default());
        }
        if let Value::Object(map) = &mut self.val {
            map.insert(name.to_owned(), written);
        }
    }

    /// The fields of `other`, in their order: one that was there keeps its
    /// place and takes the new value, a new one comes last.
    pub fn extend(&mut self, other: &Fields) {
        let Value::Object(theirs) = &other.val else {
            return;
        };
        if !self.val.is_object() {
            self.val = Value::Object(Default::default());
        }
        if let Value::Object(mine) = &mut self.val {
            for (k, v) in theirs {
                mine.insert(k.clone(), v.clone());
            }
        }
    }

    /// These fields out of it.
    pub fn drop_keys(&mut self, names: &[&str]) {
        if let Value::Object(map) = &mut self.val {
            for k in names {
                map.remove(*k);
            }
        }
    }

    /// This field as JSON: the bytes the debug output writes.
    pub fn json(&self) -> String {
        self.val.to_string()
    }

    /// A field holding `null`, as a key missing from an answer reads.
    pub fn null() -> Fields {
        Fields { val: Value::Null }
    }

    /// Whether this field itself is an object.
    pub fn is_object_it(&self) -> bool {
        self.val.is_object()
    }

    /// The `i`-th item of this array, `null` when it is not there.
    pub fn item(&self, i: usize) -> Fields {
        Fields {
            val: self.val.get(i).cloned().unwrap_or(Value::Null),
        }
    }

    /// The field under `name`, `null` when it is not there: a key the
    /// reader does not name holds null, as it did under the brackets.
    pub fn at(&self, name: &str) -> Fields {
        Fields {
            val: self.val.get(name).cloned().unwrap_or(Value::Null),
        }
    }

    /// The field under `name` read as `T`, or None: the typed twin of a
    /// field the answer names.
    pub fn read_as<T: DeserializeOwned>(&self, name: &str) -> Option<T> {
        self.val.get(name).and_then(read)
    }

    /// `inner` of the object under `name`, when both are there: the value
    /// keeps its place, as it did under the two keys.
    pub fn set_in(&mut self, name: &str, inner: &str, value: &impl Serialize) {
        let written = serde_json::to_value(value).unwrap_or(Value::Null);
        if let Some(Value::Object(outer)) = self.val.get_mut(name) {
            outer.insert(inner.to_owned(), written);
        }
    }

    /// The fields of a JSON text. Text that is not an object holds none,
    /// as an answer that cannot be read holds none.
    pub fn parse(text: &str) -> Fields {
        match serde_json::from_str(text) {
            Ok(val @ Value::Object(_)) => Fields { val },
            _ => Fields::default(),
        }
    }

    /// Every string in it masked by `mask_text`, and the value of a field
    /// whose name `names` calls a secret hidden whole, with `hidden` in
    /// its place, when it is a string, number or boolean: the rules the
    /// debug output has always kept, the field names left as they are.
    pub fn mask(
        &mut self,
        names: &dyn Fn(&str) -> bool,
        hidden: &str,
        mask_text: &dyn Fn(&str) -> String,
    ) {
        Marker { v: &mut self.val }.keep(names, hidden, mask_text);
    }
}

/// A field of a document, one place deep at a time, while it is masked.
struct Marker<'a> {
    v: &'a mut Value,
}

impl Marker<'_> {
    /// The rules the debug output has always kept, at every depth: every
    /// string masked, the value of a field whose name `names` calls a
    /// secret hidden whole with `hidden` when it is a string, number or
    /// boolean, and its place otherwise gone deeper into.
    fn keep(self, names: &dyn Fn(&str) -> bool, hidden: &str, mask_text: &dyn Fn(&str) -> String) {
        match self.v {
            Value::String(s) => *s = mask_text(s),
            Value::Array(items) => {
                for it in items {
                    Marker { v: it }.keep(names, hidden, mask_text);
                }
            }
            Value::Object(fields) => {
                for (k, f) in fields.iter_mut() {
                    if names(k) && matches!(f, Value::String(_) | Value::Number(_) | Value::Bool(_))
                    {
                        *f = Value::String(hidden.to_owned());
                    } else {
                        Marker { v: f }.keep(names, hidden, mask_text);
                    }
                }
            }
            _ => {}
        }
    }
}

impl Serialize for Fields {
    fn serialize<S: serde::ser::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        self.val.serialize(serializer)
    }
}

impl<'de> Deserialize<'de> for Fields {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        Value::deserialize(deserializer).map(|val| Fields { val })
    }
}

/// Industry's JSON of an answer as it came, for the page and the helper to
/// be shown. Obeya's Rust reads the typed twin beside it and the fields
/// within it by name. Its edits are the ones Obeya makes before showing it.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(transparent)]
pub struct Verbatim {
    doc: Fields,
}

impl Verbatim {
    /// The document in `bytes`, industry's JSON. Bytes that are not JSON
    /// are `Fail::Unreadable`: never read as an empty answer.
    pub fn parse(bytes: &[u8]) -> Result<Verbatim, Fail> {
        serde_json::from_slice(bytes)
            .map(|doc| Verbatim { doc })
            .map_err(|_| Fail::Unreadable)
    }

    /// The document read as `T`, or None.
    pub fn read<T: DeserializeOwned>(&self) -> Option<T> {
        read(&self.doc.val)
    }

    /// Industry's own sentence in it, when it gave one: the title of a
    /// problem, the one shape industry refuses in, its type being
    /// `urn:tehas:industry:<kind>`. Any other body says nothing, though it
    /// has a title of its own, and a member `error` beside the title is
    /// never read.
    pub fn said(&self) -> Option<&str> {
        let v = &self.doc.val;
        v["type"]
            .as_str()
            .is_some_and(|t| t.starts_with("urn:tehas:industry:"))
            .then(|| v["title"].as_str())
            .flatten()
    }

    /// The sentences of a ticket view that are industry's (N6, N7 act),
    /// in Obeya's words: what the state says, the lock, why a press is
    /// greyed out, why a question cannot be answered, what it waits on. A
    /// person's words, as the logbook, the ticket's text and a hold's
    /// reason, are never changed.
    pub fn plain_view(&mut self) {
        use crate::decide::state::{PHASE_PREFIX, is_held};
        use crate::plain::{sentence, unlabelled};
        // An optional sentence at `v[key]`, in Obeya's words.
        let at = |v: &mut Value, key: &str| {
            if let Some(s) = v.get(key).and_then(Value::as_str) {
                let plain = sentence(s);
                v[key] = Value::from(plain);
            }
        };
        let v = &mut self.doc.val;
        // The state's kind read as text: one that does not read decides
        // nothing, and its sentence is left as industry sent it.
        if let Some(state) = v.get_mut("state").filter(|s| {
            s.get("kind")
                .and_then(Value::as_str)
                .is_some_and(|k| !is_held(k))
        }) {
            at(state, "says");
        }
        at(v, "lock");
        if let Some(q) = v.get_mut("question").filter(|q| q.is_object()) {
            at(q, "why");
        }
        if let Some(w) = v.get_mut("waits").filter(|w| w.is_object()) {
            at(w, "text");
        }
        if let Some(list) = v.get_mut("actions").and_then(Value::as_array_mut) {
            for a in list {
                at(a, "why");
            }
        }
        // The progress line's facts name a plugin's phase by its label.
        let unlabel = |text: Option<&mut Value>| {
            if let Some(text) = text
                && let Some(t) = text.as_str().filter(|t| t.contains(PHASE_PREFIX))
            {
                *text = Value::from(unlabelled(t));
            }
        };
        let Some(p) = v.get_mut("progress") else {
            return;
        };
        if let Some(list) = p.get_mut("stages").and_then(Value::as_array_mut) {
            for s in list {
                unlabel(s.get_mut("fact").and_then(|f| f.get_mut("text")));
            }
        }
        let rows = p.get_mut("detail").and_then(|d| d.get_mut("rows"));
        for r in rows.and_then(Value::as_array_mut).into_iter().flatten() {
            for c in r.as_array_mut().into_iter().flatten() {
                unlabel(c.get_mut("text"));
            }
        }
    }

    /// An answer's `said` and `error`, in Obeya's words.
    pub fn plain_answer(&mut self) {
        let v = &mut self.doc.val;
        if v.is_object() {
            for key in ["said", "error"] {
                if let Some(s) = v.get(key).and_then(Value::as_str) {
                    let plain = crate::plain::sentence(s);
                    v[key] = Value::from(plain);
                }
            }
        }
    }

    /// The release presses of a releases answer as the page may read them
    /// (D10), each reason in Obeya's words. A `release` that is left out,
    /// does not read, or does not hang together, is null: the page shows
    /// both presses off and says they cannot be read, never on (D24). A roll
    /// that does not read, or does not hang together, is left out of its
    /// offer: the page then says nothing of it, never that it rolls (D13).
    pub fn plain_presses(&mut self) {
        let body = &mut self.doc.val;
        if let Some(b) = body.as_object_mut() {
            let r = b.entry("release").or_insert(Value::Null);
            if !read::<Offers>(r).is_some_and(|o| o.sound()) {
                *r = Value::Null;
            } else {
                for kind in ["minor", "patch"] {
                    if let Some(o) = r.get_mut(kind).and_then(Value::as_object_mut)
                        && o.get("roll")
                            .is_some_and(|x| !read::<Roll>(x).is_some_and(|x| x.sound()))
                    {
                        o.remove("roll");
                    }
                }
            }
        }
        for kind in ["minor", "patch"] {
            for press in ["prepare", "release", "roll"] {
                if let Some(why) = body["release"][kind][press]["why"].as_str() {
                    body["release"][kind][press]["why"] =
                        Value::String(crate::plain::sentence(why));
                }
            }
        }
    }

    /// An answer's `left_out` as the page may read it: each why in Obeya's
    /// words, as `LeftOut` reads it. A list that does not read is left as
    /// it came, for the answer is unreadable then and never passed on.
    pub fn plain_left_out(&mut self) {
        if let Some(l) = self.doc.val.get("left_out").and_then(read::<Vec<LeftOut>>)
            && let Ok(v) = serde_json::to_value(l)
        {
            self.doc.val["left_out"] = v;
        }
    }

    /// The document's fields, to be read by name and written back as they
    /// came: what the page and the helper show is the JSON of these.
    pub fn fields(&self) -> &Fields {
        &self.doc
    }

    /// The document's fields, taken: for a view the page will carry on
    /// writing, the fields kept in the order they came.
    pub fn into_fields(self) -> Fields {
        self.doc
    }

    /// The ticket finished, when its view says it is done: None when it is
    /// not, or does not say.
    pub fn finished(&self) -> Option<Finished> {
        let kind = self.doc.val["state"]["kind"].as_str()?;
        if crate::decide::state::stage(kind) != Some(crate::decide::state::Stage::Ship) {
            return None;
        }
        let spans: Vec<i64> = self.doc.val["progress"]["detail"]["rows"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_array)
            .flatten()
            .filter(|p| p["kind"] == "took")
            .filter_map(|p| p["seconds"].as_i64())
            .collect();
        Some(Finished {
            took: (!spans.is_empty()).then(|| spans.iter().sum()),
        })
    }

    /// The facts of industry's progress box: what it is doing, the step,
    /// the turn, the round and since when. What cannot be read stays None.
    pub fn progress(&self) -> Progress {
        let d = &self.doc.val["progress"]["detail"];
        let parts: Vec<&Value> = d["rows"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_array)
            .flatten()
            .collect();
        let first = d["rows"][0].as_array();
        let doing = first
            .into_iter()
            .flatten()
            .find(|p| p["kind"] == "what")
            .and_then(|p| p["text"].as_str())
            .map(str::trim)
            .filter(|t| !t.is_empty())
            .map(str::to_owned);
        let step = match (
            small(d["ticks"]["at"].as_u64()),
            small(d["ticks"]["total"].as_u64()),
        ) {
            (Some(at), Some(total)) if at >= 1 && at <= total => Some((at, total)),
            _ => None,
        };
        let turn = parts
            .iter()
            .find(|p| p["kind"] == "value" && p["pre"] == "turn ")
            .and_then(|p| p["value"].as_str())
            .and_then(|v| v.trim().parse().ok());
        let round = parts
            .iter()
            .find(|p| p["kind"] == "round")
            .and_then(|p| Some((small(p["at"].as_u64())?, small(p["limit"].as_u64()))));
        let since = parts
            .iter()
            .find(|p| p["kind"] == "since")
            .and_then(|p| p["at"].as_i64());
        Progress {
            doing,
            step,
            turn,
            round,
            since,
        }
    }

    /// Everyone's presses in a ticket's chat, as industry lists them there,
    /// each with an integer time.
    pub fn presses(&self) -> Vec<Pressed> {
        self.doc.val["chat"]
            .as_array()
            .into_iter()
            .flatten()
            .filter(|r| r["kind"] == "press")
            .filter_map(|r| {
                Some(Pressed {
                    who: r["who"].as_str().map(str::to_owned),
                    at: r["at"].as_i64()?,
                })
            })
            .collect()
    }

    /// A close's answer (D15), as industry sends it: the ticket's view
    /// after it, with industry's sentence beside the view's own fields as
    /// `said`. The sentence and the document without it; None when `said`
    /// is not text, or not there. Whether the rest reads as a view is
    /// `industry::read::close`'s.
    pub fn closed(&self) -> Option<(String, Verbatim)> {
        let mut view = self.doc.val.clone();
        match view.as_object_mut()?.remove("said") {
            Some(Value::String(said)) => Some((
                said,
                Verbatim {
                    doc: Fields { val: view },
                },
            )),
            _ => None,
        }
    }
}

/// A small count in a view, or None.
fn small(x: Option<u64>) -> Option<u32> {
    x.and_then(|x| u32::try_from(x).ok())
}
