//! Industry's answers to Obeya, as types (spec section 7). Each route Obeya
//! calls has its answer here, with every field Obeya reads required, so an
//! answer industry renames or drops a field of fails to parse and is shown
//! as unreadable, never guessed. Fields Obeya does not read are left out;
//! industry may add fields freely.
//!
//! The samples in `tests/industry-samples/` are industry's own answers, made
//! by its tests; Obeya's tests parse every one of them through these types.

// Each answer item is reachable by one public path only: the flat
// `answers::X` face the whole codebase already uses (OB-77g, R1 and R5).
// The modules are private and their items are re-exported here; the files
// are how this module is kept readable, not paths of their own. Serde
// does not read paths, so the wire shape is untouched by this.
mod console;
mod fields;
mod flow;
mod hints;
mod list;
mod moves;
mod offers;
mod person;
mod plan;
mod presses;
mod releases;
mod report;
mod skills;
mod ticket;
mod view;
mod wire;

pub use console::*;
pub use fields::*;
pub use flow::*;
pub use hints::*;
pub use list::*;
pub use moves::*;
pub use offers::*;
pub use person::*;
pub use plan::*;
pub use presses::*;
pub use releases::*;
pub use report::*;
pub use skills::*;
pub use ticket::*;
pub use view::*;
pub use wire::*;

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::Value;

    #[test]
    fn set_writes_a_field_and_keeps_the_others() {
        let mut f = Fields::parse(r#"{"b":1,"a":2}"#);
        f.set("c", &3);
        assert_eq!(f.json(), r#"{"b":1,"a":2,"c":3}"#);
        // One that was there keeps its place and takes the new value.
        f.set("b", &"x");
        assert_eq!(f.json(), r#"{"b":"x","a":2,"c":3}"#);
    }

    #[test]
    fn a_document_that_is_not_an_object_holds_none_and_takes_writes_as_a_new_object() {
        // `Fields::parse` only ever holds an object; a document that came
        // from bytes may be anything, and the page passes it through as it
        // came. A write turns it into an object of its one field: the page
        // is served what the server can vouch for.
        let s = Verbatim::parse(r#""as it came""#.as_bytes())
            .unwrap()
            .into_fields();
        assert_eq!(s.json(), r#""as it came""#);
        assert!(!s.is_object_it());
        let mut f = Verbatim::parse(b"[1,2]").unwrap().into_fields();
        assert_eq!(f.json(), "[1,2]", "a list is left as it came");
        f.drop_keys(&["a"]);
        assert_eq!(f.json(), "[1,2]", "a named key of a list removes nothing");
        f.set("tryIt", &true);
        assert_eq!(f.json(), r#"{"tryIt":true}"#);
    }

    #[test]
    fn set_in_writes_only_when_the_outer_field_is_an_object() {
        let mut f = Fields::parse(r#"{"state":{"kind":"built"},"lock":null,"n":3}"#);
        f.set_in("state", "kind", &"running");
        assert_eq!(
            f.json(),
            r#"{"state":{"kind":"running"},"lock":null,"n":3}"#
        );
        // A null, a number, a string or no field at all: nothing is written
        // into them, and none is made of them.
        f.set_in("lock", "kind", &"x");
        f.set_in("n", "kind", &"x");
        f.set_in("text", "kind", &"x");
        f.set_in("missing", "kind", &"x");
        assert_eq!(
            f.json(),
            r#"{"state":{"kind":"running"},"lock":null,"n":3}"#
        );
    }

    #[test]
    fn drop_keys_removes_only_named_fields_of_an_object() {
        let mut f = Fields::parse(r#"{"preview":1,"a":2,"previewz":3}"#);
        f.drop_keys(&["preview", "missing"]);
        // The named keys go, the rest stay with their values: a key of a
        // like name is never dropped with them.
        assert_eq!(
            serde_json::from_str::<serde_json::Map<String, Value>>(&f.json()).unwrap(),
            serde_json::from_str::<serde_json::Map<String, Value>>(r#"{"a":2,"previewz":3}"#)
                .unwrap()
        );
    }

    #[test]
    fn a_field_that_must_be_there_fails_the_answer_when_it_does_not_read() {
        use serde_json::json;
        let view = |v: Value| read::<View>(&v);
        let base = json!({
            "issue": 7, "title": "t", "url": null,
            "state": {"kind": "built", "says": "Building.", "phase": null},
            "lock": null, "question": null, "actions": [], "logbook": [],
            "text": "", "walk": {"may_withdraw": false, "may_change": false},
            "millwright": {"ask": null, "acts": []}, "pending": null,
        });
        assert!(view(base.clone()).is_some(), "the whole view reads");
        // A state without what it must say is unreadable, never a state
        // with a blank to say (A6, OB-46).
        let mut no_says = base.clone();
        no_says["state"].as_object_mut().unwrap().remove("says");
        assert!(view(no_says).is_none());
        let mut says_5 = base.clone();
        says_5["state"]["says"] = json!(5);
        assert!(view(says_5).is_none());
        // A pending that does not read is unreadable with the view: the
        // press is never offered again on a guess (D16, A6).
        let mut odd_pending = base.clone();
        odd_pending["pending"] = json!({"kind": 3});
        assert!(view(odd_pending).is_none());
        let mut null_pending = base.clone();
        null_pending["pending"] = json!(null);
        assert_eq!(
            view(null_pending).map(|v| v.pending),
            Some(None),
            "null waits nothing"
        );
        // A press rule without its enabled does not read: no enabled is
        // made of it, so no press can be offered from it.
        let mut rule = base.clone();
        rule["actions"] = json!([{"kind": crate::asks::PressKind::Hold.word(), "why": null}]);
        assert!(view(rule).is_none());
    }

    #[test]
    fn read_as_reads_a_field_as_its_own_type_or_none() {
        let f = Fields::parse(r#"{"state":{"kind":"built","says":"Building."},"n":3}"#);
        #[derive(serde::Deserialize, PartialEq, Debug)]
        struct St {
            kind: String,
        }
        assert_eq!(
            f.read_as::<St>("state"),
            Some(St {
                kind: "built".to_owned()
            })
        );
        // A field that is there and does not read is none, as a missing
        // one is: the reader says its own unreadable, never a guess.
        assert_eq!(f.read_as::<St>("n"), None);
        assert_eq!(f.read_as::<St>("missing"), None);
    }

    #[test]
    fn present_asks_only_whether_a_field_is_there_and_not_null() {
        let f = Fields::parse(r#"{"a":1,"b":null}"#);
        assert!(f.present("a"));
        assert!(!f.present("b"), "a null is not there");
        assert!(!f.present("missing"));
    }

    #[test]
    fn mask_hides_named_secrets_whole_and_masks_every_string() {
        let mut f = Fields::parse(
            r#"{"token":"abc","port":80,"on":true,"deep":{"token":"x","note":"a Bearer key","keep":{"token":{"object":1}}}}"#,
        );
        f.mask(
            &|k| matches!(k, "token" | "port" | "on"),
            "[hidden]",
            &|s| s.replace("Bearer", "[gone]"),
        );
        // A secret's string, number and boolean go whole, and only a
        // secret's; an object under a secret name keeps its place and is
        // gone deeper into, and every string is masked, secret-named or
        // not.
        assert_eq!(
            f.json(),
            r#"{"token":"[hidden]","port":"[hidden]","on":"[hidden]","deep":{"token":"[hidden]","note":"a [gone] key","keep":{"token":{"object":1}}}}"#
        );
    }

    #[test]
    fn plain_says_a_field_as_the_debug_output_says_it() {
        let f = Fields::parse(r#"{"s":"word","n":3,"list":[1],"nul":null}"#);
        assert_eq!(f.plain("s"), "word", "a string as it is");
        assert_eq!(f.plain("n"), "3", "a number as its JSON");
        assert_eq!(f.plain("list"), "[1]", "anything else as its JSON");
        assert_eq!(f.plain("nul"), "none");
        assert_eq!(f.plain("missing"), "none");
    }

    #[test]
    fn a_flow_kinds_parts_are_read_from_the_fields_handed_in() {
        let mut f = Fields::parse(
            r#"{"press_kind":"answer","choice":null,"words":["raw"],"wrote":{"what":"comment"},"refused":7}"#,
        );
        let press = |words: &str| {
            Some(FlowParts::Press {
                press_kind: Some(NamedPart {
                    name: "press_kind",
                    says: "answer".to_owned(),
                }),
                choice: None,
                words: words.to_owned(),
                wrote: Some(WrotePart {
                    what: "comment".to_owned(),
                    url: "none".to_owned(),
                }),
                refused: Some("7".to_owned()),
            })
        };
        assert_eq!(FlowKind::Press.parts(&f), press(r#"["raw"]"#));
        // Read again each time, so masked fields give masked parts.
        f.mask(&|_| false, "", &|s| s.replace("raw", "x"));
        assert_eq!(FlowKind::Press.parts(&f), press(r#"["x"]"#));
        // Fields of another kind are not read, and none of an unknown one.
        assert_eq!(
            FlowKind::StateNow.parts(&f),
            Some(FlowParts::StateNow {
                state: "none".to_owned()
            })
        );
        assert_eq!(FlowKind::of("moved").parts(&f), None);
    }
}
