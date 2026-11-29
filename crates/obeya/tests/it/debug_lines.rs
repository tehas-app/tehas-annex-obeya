//! The debug output's lines (D17), byte for byte: the whole line of every
//! kind of event, with each field as it should be, missing, null and of
//! the wrong type, and the same event in all four forms.

use obeya::debug::{self, Chat, Output};
use obeya_core::answers::{self, Flow};
use obeya_core::asks::AsCame;
use obeya_port::store::{Given, Line, Record, RecordData, RecordKind, Refused, Sent, Speaker};
use serde_json::{Value, json};

/// An event of each kind with every field there, and its whole line.
const WHOLE: [(&str, &str); 6] = [
    (
        r#"{"at":"2026-11-20T10:00:00Z","who":"jules","kind":"label","action":"added","label":"tehas:ready"}"#,
        "2026-11-20T10:00:00Z jules label added tehas:ready",
    ),
    (
        r#"{"at":"2026-11-20T10:00:00Z","who":"jules","kind":"state","from":"Not ready","to":"Queued","says":"jules added tehas:ready","read_from":"person"}"#,
        "2026-11-20T10:00:00Z jules state from Not ready to Queued, read from person\n    jules added tehas:ready",
    ),
    (
        r#"{"at":"2026-11-20T10:00:00Z","who":null,"kind":"state_now","state":"Queued"}"#,
        "2026-11-20T10:00:00Z factory state now Queued",
    ),
    (
        r#"{"at":"2026-11-20T10:00:00Z","who":"acme-bot","kind":"comment","id":101,"url":"https://t.example/431#c101","body":"**The question**\n\n- Per account\n  - Per address\n","by_bot":true}"#,
        "2026-11-20T10:00:00Z acme-bot comment 101 (bot) https://t.example/431#c101\n    **The question**\n\n    - Per account\n      - Per address",
    ),
    (
        r#"{"at":"2026-11-20T10:00:00Z","who":"jules","kind":"press","press_kind":"answer","choice":"Per address","words":"jules answered","wrote":{"what":"comment","url":"https://t.example/431#c103"},"refused":"It is not asked."}"#,
        "2026-11-20T10:00:00Z jules press press_kind answer choice Per address\n    jules answered\n    wrote comment https://t.example/431#c103\n    refused: It is not asked.",
    ),
    (
        r#"{"at":"2026-11-20T10:00:00Z","who":null,"kind":"factory","from":"factory_sessions","plan_line":{"id":"plan-1","issue":431,"ok":[true,null]},"turn":1,"started":"S","ended":"E","input":"Per address"}"#,
        "2026-11-20T10:00:00Z factory factory turn 1 (factory_sessions), started S, ended E\n    input: Per address\n    plan line: {\"id\":\"plan-1\",\"issue\":431,\"ok\":[true,null]}",
    ),
];

/// Values no text field should hold, and how the output says each.
const ODD: [(&str, &str); 6] = [
    ("7", "7"),
    ("1.5", "1.5"),
    ("true", "true"),
    (r#"[1,"a",null]"#, r#"[1,"a",null]"#),
    ("{}", "{}"),
    (r#"{"k":"v","a":[]}"#, r#"{"k":"v","a":[]}"#),
];

fn parsed(text: &str) -> Value {
    serde_json::from_str(text).unwrap()
}

/// The event of `kind` with every field there.
fn whole(kind: &str) -> Value {
    WHOLE
        .iter()
        .map(|(e, _)| parsed(e))
        .find(|e| e["kind"] == kind)
        .unwrap()
}

/// `event` with `field` as the JSON text `value`, or without it.
fn with(mut event: Value, field: &str, value: Option<&str>) -> Value {
    let fields = event.as_object_mut().unwrap();
    match value {
        Some(v) => {
            fields.insert(field.to_owned(), parsed(v));
        }
        None => {
            fields.shift_remove(field).unwrap();
        }
    }
    event
}

/// The output of #431 with `events`, as the route makes it.
fn output(events: &[Value], own: Vec<debug::Event>) -> Output {
    let flow: Flow = answers::read(&json!({
        "api": 1, "issue": 431, "events": events, "capped": false, "unread": []
    }))
    .unwrap();
    debug::output("acme-web", 431, &flow, own, 0)
}

/// Asserts all four forms of `event` alone, whole: its line is `line`, and
/// its JSON is as it came, with the source last. The Markdown leaves out
/// the spaces its last line ends with.
#[track_caller]
fn says(event: &Value, line: &str) {
    let out = output(std::slice::from_ref(event), Vec::new());
    let read = "Read at 1970-01-01T00:00:00Z. Times are UTC.";
    let from = "The ticket's flow is industry's record of #431, from 2026-11-20T10:00:00Z.";
    let none = "Obeya keeps no chat of yours about #431.";
    let title = "Debug output of acme-web #431";
    assert_eq!(
        out.text,
        format!("{title}\n{read}\n{from}\n{none}\n\n{line}\n"),
        "{event}"
    );
    assert_eq!(
        out.flow,
        format!("{title}\n{read}\n{from}\nYour chat log is left out.\n\n{line}\n"),
        "{event}"
    );
    assert_eq!(
        out.markdown,
        format!(
            "# {title}\n\n{read}\n\n{from}\n\n{none}\n\n```text\n{}\n```\n",
            line.trim_end()
        ),
        "{event}"
    );
    let json = event.to_string();
    let json = json.strip_suffix('}').unwrap();
    assert_eq!(out.jsonl, format!("{json},\"source\":\"industry\"}}\n"));
}

#[test]
fn each_kind_says_its_whole_line_with_every_field_there() {
    for (event, line) in WHOLE {
        // The JSON the forms are checked against is the text above.
        assert_eq!(parsed(event).to_string(), event);
        says(&parsed(event), line);
    }
}

#[test]
fn each_kind_says_its_whole_line_with_its_optional_fields_left_out() {
    for (event, line) in [
        (
            r#"{"at":"2026-11-20T10:00:00Z","who":null,"kind":"state","from":"Queued","to":"Question","read_from":"factory"}"#,
            "2026-11-20T10:00:00Z factory state from Queued to Question, read from factory",
        ),
        (
            r#"{"at":"2026-11-20T10:00:00Z","who":"jules","kind":"comment","id":102,"url":"u","body":"b"}"#,
            "2026-11-20T10:00:00Z jules comment 102 u\n    b",
        ),
        (
            r#"{"at":"2026-11-20T10:00:00Z","who":"jules","kind":"press","words":"jules pressed"}"#,
            "2026-11-20T10:00:00Z jules press\n    jules pressed",
        ),
        (
            r#"{"at":"2026-11-20T10:00:00Z","who":null,"kind":"factory","from":"f","turn":2,"started":"S","ended":null,"plan_line":{"id":"p"}}"#,
            "2026-11-20T10:00:00Z factory factory turn 2 (f), started S, ended none\n    plan line: {\"id\":\"p\"}",
        ),
    ] {
        says(&parsed(event), line);
    }
}

#[test]
fn each_kind_says_its_whole_line_with_no_field_at_all() {
    for (kind, line) in [
        ("label", "label none none"),
        ("state", "state from none to none, read from none"),
        ("state_now", "state now none"),
        ("comment", "comment none none\n    none"),
        ("press", "press\n    none"),
        (
            "factory",
            "factory turn none (none), started none, ended none\n    plan line: null",
        ),
        ("odd", "odd\n    {}"),
    ] {
        says(
            &json!({"at": "2026-11-20T10:00:00Z", "who": "jules", "kind": kind}),
            &format!("2026-11-20T10:00:00Z jules {line}"),
        );
    }
}

/// A field always said: missing and null as "none", a text as it is, and
/// anything else as its JSON. `<>` stands where the line says it.
#[test]
fn a_field_always_said_is_said_whatever_it_holds() {
    for (kind, field, line) in [
        ("label", "action", "jules label <> tehas:ready"),
        ("label", "label", "jules label added <>"),
        (
            "state",
            "from",
            "jules state from <> to Queued, read from person\n    jules added tehas:ready",
        ),
        (
            "state",
            "to",
            "jules state from Not ready to <>, read from person\n    jules added tehas:ready",
        ),
        (
            "state",
            "read_from",
            "jules state from Not ready to Queued, read from <>\n    jules added tehas:ready",
        ),
        ("state_now", "state", "factory state now <>"),
        (
            "comment",
            "id",
            "acme-bot comment <> (bot) https://t.example/431#c101\n    **The question**\n\n    - Per account\n      - Per address",
        ),
        (
            "comment",
            "url",
            "acme-bot comment 101 (bot) <>\n    **The question**\n\n    - Per account\n      - Per address",
        ),
        (
            "comment",
            "body",
            "acme-bot comment 101 (bot) https://t.example/431#c101\n    <>",
        ),
        (
            "press",
            "words",
            "jules press press_kind answer choice Per address\n    <>\n    wrote comment https://t.example/431#c103\n    refused: It is not asked.",
        ),
        (
            "factory",
            "turn",
            "factory factory turn <> (factory_sessions), started S, ended E\n    input: Per address\n    plan line: {\"id\":\"plan-1\",\"issue\":431,\"ok\":[true,null]}",
        ),
        (
            "factory",
            "from",
            "factory factory turn 1 (<>), started S, ended E\n    input: Per address\n    plan line: {\"id\":\"plan-1\",\"issue\":431,\"ok\":[true,null]}",
        ),
        (
            "factory",
            "started",
            "factory factory turn 1 (factory_sessions), started <>, ended E\n    input: Per address\n    plan line: {\"id\":\"plan-1\",\"issue\":431,\"ok\":[true,null]}",
        ),
        (
            "factory",
            "ended",
            "factory factory turn 1 (factory_sessions), started S, ended <>\n    input: Per address\n    plan line: {\"id\":\"plan-1\",\"issue\":431,\"ok\":[true,null]}",
        ),
    ] {
        let line = format!("2026-11-20T10:00:00Z {line}");
        says(&with(whole(kind), field, None), &line.replace("<>", "none"));
        for (value, said) in [("null", "none"), (r#""x y""#, "x y")]
            .into_iter()
            .chain(ODD)
        {
            says(
                &with(whole(kind), field, Some(value)),
                &line.replace("<>", said),
            );
        }
    }
}

/// A field said only when it is there: missing and null say nothing.
/// Between `<` and `>` stands what is left out then, with `@` for the value.
#[test]
fn a_field_said_only_when_there_is_left_out_when_missing_or_null() {
    for (kind, field, line) in [
        (
            "press",
            "press_kind",
            "jules press< press_kind @> choice Per address\n    jules answered\n    wrote comment https://t.example/431#c103\n    refused: It is not asked.",
        ),
        (
            "press",
            "choice",
            "jules press press_kind answer< choice @>\n    jules answered\n    wrote comment https://t.example/431#c103\n    refused: It is not asked.",
        ),
        (
            "press",
            "refused",
            "jules press press_kind answer choice Per address\n    jules answered\n    wrote comment https://t.example/431#c103<\n    refused: @>",
        ),
        (
            "factory",
            "input",
            "factory factory turn 1 (factory_sessions), started S, ended E<\n    input: @>\n    plan line: {\"id\":\"plan-1\",\"issue\":431,\"ok\":[true,null]}",
        ),
    ] {
        let (before, rest) = line.split_once('<').unwrap();
        let (shown, after) = rest.split_once('>').unwrap();
        let without = format!("2026-11-20T10:00:00Z {before}{after}");
        says(&with(whole(kind), field, None), &without);
        says(&with(whole(kind), field, Some("null")), &without);
        for (value, said) in [(r#""x y""#, "x y"), (r#""""#, ""), ("false", "false")]
            .into_iter()
            .chain(ODD)
        {
            says(
                &with(whole(kind), field, Some(value)),
                &format!(
                    "2026-11-20T10:00:00Z {before}{}{after}",
                    shown.replace('@', said)
                ),
            );
        }
    }
}

#[test]
fn what_a_state_says_is_said_only_when_it_is_a_text() {
    let head = "2026-11-20T10:00:00Z jules state from Not ready to Queued, read from person";
    says(&with(whole("state"), "says", None), head);
    for value in ["null", r#""""#].into_iter().chain(ODD.map(|(v, _)| v)) {
        says(&with(whole("state"), "says", Some(value)), head);
    }
    says(
        &with(whole("state"), "says", Some(r#""one\n\ntwo""#)),
        &format!("{head}\n    one\n\n    two"),
    );
}

#[test]
fn a_comment_is_a_bots_only_when_it_says_true() {
    let line = |bot: &str| {
        format!(
            "2026-11-20T10:00:00Z acme-bot comment 101{bot} https://t.example/431#c101\n    **The question**\n\n    - Per account\n      - Per address"
        )
    };
    says(&with(whole("comment"), "by_bot", None), &line(""));
    says(
        &with(whole("comment"), "by_bot", Some("true")),
        &line(" (bot)"),
    );
    for value in [
        "null",
        "false",
        "0",
        "1",
        r#""true""#,
        r#""""#,
        "[true]",
        "[]",
        r#"{"k":true}"#,
        "{}",
    ] {
        says(&with(whole("comment"), "by_bot", Some(value)), &line(""));
    }
}

#[test]
fn what_a_press_wrote_is_said_only_when_it_is_an_object() {
    let line = |wrote: &str| {
        format!(
            "2026-11-20T10:00:00Z jules press press_kind answer choice Per address\n    jules answered{wrote}\n    refused: It is not asked."
        )
    };
    let wrote = |value: Option<&str>| with(whole("press"), "wrote", value);
    says(&wrote(None), &line(""));
    for value in [
        "null",
        "7",
        "true",
        r#""comment""#,
        "[]",
        r#"[{"what":"comment","url":"u"}]"#,
    ] {
        says(&wrote(Some(value)), &line(""));
    }
    for (value, said) in [
        ("{}", "none none"),
        (r#"{"url":"u"}"#, "none u"),
        (r#"{"what":"comment"}"#, "comment none"),
        (r#"{"k":"v"}"#, "none none"),
        (r#"{"what":"","url":""}"#, " "),
    ] {
        says(&wrote(Some(value)), &line(&format!("\n    wrote {said}")));
    }
    for (value, said) in [("null", "none")].into_iter().chain(ODD) {
        says(
            &wrote(Some(&format!(r#"{{"what":{value},"url":"u"}}"#))),
            &line(&format!("\n    wrote {said} u")),
        );
        says(
            &wrote(Some(&format!(r#"{{"what":"comment","url":{value}}}"#))),
            &line(&format!("\n    wrote comment {said}")),
        );
    }
}

#[test]
fn a_plan_line_is_said_as_its_json_whatever_it_holds() {
    let line = |plan: &str| {
        format!(
            "2026-11-20T10:00:00Z factory factory turn 1 (factory_sessions), started S, ended E\n    input: Per address\n    plan line: {plan}"
        )
    };
    let plan = |value: Option<&str>| with(whole("factory"), "plan_line", value);
    says(&plan(None), &line("null"));
    for value in ["null", "false", r#""""#, r#""a \"b\"\nc""#] {
        says(&plan(Some(value)), &line(value));
    }
    for (value, said) in ODD {
        says(&plan(Some(value)), &line(said));
    }
}

#[test]
fn an_empty_text_below_the_line_is_left_out() {
    says(
        &with(whole("comment"), "body", Some(r#""""#)),
        "2026-11-20T10:00:00Z acme-bot comment 101 (bot) https://t.example/431#c101",
    );
    says(
        &json!({"at": "2026-11-20T10:00:00Z", "who": "jules", "kind": "press", "words": ""}),
        "2026-11-20T10:00:00Z jules press",
    );
    // A field of the line itself keeps its place, empty or of many lines.
    says(
        &with(whole("label"), "action", Some(r#""""#)),
        "2026-11-20T10:00:00Z jules label  tehas:ready",
    );
    says(
        &with(whole("label"), "action", Some(r#""a\nb""#)),
        "2026-11-20T10:00:00Z jules label a\nb tehas:ready",
    );
}

#[test]
fn a_kind_obeya_does_not_know_says_its_fields_as_json() {
    // The names the known kinds read mean nothing here. The order is the
    // one the output gives today, which is not the one they came in.
    says(
        &parsed(
            r#"{"at":"2026-11-20T10:00:00Z","who":null,"kind":"moved","action":"a","says":null,"wrote":{"what":1},"by_bot":true}"#,
        ),
        "2026-11-20T10:00:00Z factory moved\n    {\"says\":null,\"by_bot\":true,\"wrote\":{\"what\":1},\"action\":\"a\"}",
    );
    says(
        &parsed(r#"{"at":"2026-11-20T10:00:00Z","who":"jules","kind":"","x":[1]}"#),
        "2026-11-20T10:00:00Z jules \n    {\"x\":[1]}",
    );
}

/// A kind of industry's that Obeya does not know, spelled as one of
/// Obeya's own records, says the line that record does.
#[test]
fn an_unknown_kind_spelled_as_obeyas_own_says_its_line() {
    for (rest, line) in [
        (
            r#""kind":"message","chat":"c#1","text":"Hi","files":[{"name":"a.png","size":3},{}]"#,
            "message in c#1\n    Hi\n    file a.png (3 bytes)\n    file none (none bytes)",
        ),
        (
            r#""kind":"reply","text":"Hi","offered":["a",1],"chosen":null"#,
            "reply\n    Hi\n    offered: a / 1\n    chosen: none",
        ),
        (
            r#""kind":"note","chat":"c#1","text":"Hi""#,
            "note in c#1\n    Hi",
        ),
        (
            r#""kind":"status","text":7,"status":{"n":1}"#,
            "status\n    7\n    status: {\"n\":1}",
        ),
        (
            r#""kind":"given","chat":"c#1","n":7,"state":{"says":"x"},"row":[]"#,
            "given to the helper in c#1, about #7\n    {\"says\":\"x\"}\n    row: []",
        ),
        (
            r#""kind":"sent","n":7,"press":{"a":1},"answer":"accepted","refused":"No.","unread":true"#,
            "press sent, on #7\n    {\"a\":1}\n    answer: accepted\n    refused: No.\n    This record could not be read.",
        ),
    ] {
        says(
            &parsed(&format!(
                r#"{{"at":"2026-11-20T10:00:00Z","who":"jules",{rest}}}"#
            )),
            &format!("2026-11-20T10:00:00Z jules {line}"),
        );
    }
}

/// `unread` is Obeya's own field, and the line reads it for every kind.
#[test]
fn a_true_unread_is_said_for_every_kind() {
    for (event, line) in WHOLE {
        says(
            &with(parsed(event), "unread", Some("true")),
            &format!("{line}\n    This record could not be read."),
        );
        for value in ["false", "null", "0", "1", r#""true""#, "[true]", "{}"] {
            says(&with(parsed(event), "unread", Some(value)), line);
        }
    }
    let odd = json!({"at": "2026-11-20T10:00:00Z", "who": "jules", "kind": "moved"});
    says(
        &with(odd.clone(), "unread", Some("true")),
        "2026-11-20T10:00:00Z jules moved\n    {\"unread\":true}\n    This record could not be read.",
    );
    for value in ["false", "null", "0", "1", r#""true""#, "[true]", "{}"] {
        says(
            &with(odd.clone(), "unread", Some(value)),
            &format!("2026-11-20T10:00:00Z jules moved\n    {{\"unread\":{value}}}"),
        );
    }
}

/// `chat` is Obeya's own field: a known kind of industry's never says it,
/// and an unknown one says it when it is a text, and never in its JSON.
#[test]
fn a_chat_is_said_only_for_a_kind_obeya_does_not_know() {
    for (event, line) in WHOLE {
        for value in [r#""Mustikka#s6""#, r#""""#, "null", "7", "[]", "{}"] {
            says(&with(parsed(event), "chat", Some(value)), line);
        }
        says(
            &with(
                with(parsed(event), "chat", Some(r#""Mustikka#s6""#)),
                "unread",
                Some("true"),
            ),
            &format!("{line}\n    This record could not be read."),
        );
    }
    let odd = json!({"at": "2026-11-20T10:00:00Z", "who": "jules", "kind": "moved"});
    for (value, head) in [
        (r#""Mustikka#s6""#, "moved in Mustikka#s6"),
        (r#""""#, "moved in "),
        ("null", "moved"),
        ("7", "moved"),
        ("[]", "moved"),
        ("{}", "moved"),
    ] {
        says(
            &with(odd.clone(), "chat", Some(value)),
            &format!("2026-11-20T10:00:00Z jules {head}\n    {{}}"),
        );
    }
}

/// The JSON keeps the time, who and kind first, then the fields in the
/// order they came, wherever industry put them, and the source last.
#[test]
fn the_json_keeps_its_order_and_the_source_is_industrys() {
    let out = output(
        &[
            parsed(
                r#"{"label":"l","kind":"label","z":1,"who":null,"action":"added","at":"2026-11-20T10:00:00Z","b":{"z":1,"a":2}}"#,
            ),
            parsed(
                r#"{"source":"obeya","x":1,"kind":"moved","who":"jules","at":"2026-11-20T10:00:00Z"}"#,
            ),
        ],
        Vec::new(),
    );
    assert_eq!(
        out.jsonl,
        concat!(
            r#"{"at":"2026-11-20T10:00:00Z","who":null,"kind":"label","label":"l","z":1,"action":"added","b":{"z":1,"a":2},"source":"industry"}"#,
            "\n",
            r#"{"at":"2026-11-20T10:00:00Z","who":"jules","kind":"moved","source":"industry","x":1}"#,
            "\n",
        )
    );
    assert!(
        out.flow.ends_with(
            "\n\n2026-11-20T10:00:00Z factory label added l\n2026-11-20T10:00:00Z jules moved\n    {\"x\":1}\n"
        ),
        "{}",
        out.flow
    );
}

/// Obeya's own events, whose fields are the shell's to read.
#[test]
fn obeyas_own_events_say_their_whole_lines() {
    let line = |who, text: &str, data: Value| Line {
        seq: 1,
        at: 1000,
        who,
        text: text.to_owned(),
        data: serde_json::from_value(data).unwrap(),
    };
    let lines = [
        line(
            Speaker::Person,
            "Hi\n\nthere",
            json!({"files": [{"id": "f1", "name": "a.png", "kind": "image", "size": 3}]}),
        ),
        line(
            Speaker::Helper,
            "Which?",
            json!({"choices": {"offer": false, "chosen": "c2", "items": [
                {"id": "c1", "label": "One", "enabled": true, "why": null, "action": {"kind": "reply"}},
                {"id": "c2", "label": "Two", "enabled": true, "why": null, "action": {"kind": "reply"}}]}}),
        ),
        line(Speaker::Note, "A note", json!({})),
        line(Speaker::Status, "Moved", json!({})),
    ];
    let record = |kind, data| Record {
        at: 2000,
        kind,
        data,
    };
    let sent = |refused| {
        Some(RecordData::Sent(Sent {
            n: 431,
            press: AsCame::of(json!({"kind": "hold"})),
            answer: "said".to_owned(),
            refused,
        }))
    };
    let records = [
        record(
            RecordKind::Given,
            Some(RecordData::Given(Given::new(
                431,
                None,
                Some(r#"{"says":"x"}"#),
            ))),
        ),
        record(RecordKind::Sent, sent(None)),
        record(
            RecordKind::Sent,
            sent(Some(Refused::of_sentence("Not now."))),
        ),
        record(RecordKind::Sent, sent(Some(Refused::carried_null()))),
        record(RecordKind::Given, None),
        record(RecordKind::Other("later".to_owned()), None),
    ];
    let own = debug::own_events(
        "jules",
        &[Chat {
            name: "Mustikka#s6".to_owned(),
            helper: "Mustikka",
            lines: &lines,
            records: &records,
        }],
    );
    let out = output(&[], own);
    let body = r#"1970-01-01T00:00:01Z jules message in Mustikka#s6
    Hi

    there
    file a.png (3 bytes)
1970-01-01T00:00:01Z Mustikka reply in Mustikka#s6
    Which?
    offered: One / Two
    chosen: Two
1970-01-01T00:00:01Z Obeya note in Mustikka#s6
    A note
1970-01-01T00:00:01Z Obeya status in Mustikka#s6
    Moved
1970-01-01T00:00:02Z Obeya given to the helper in Mustikka#s6, about #431
    {"says":"x"}
1970-01-01T00:00:02Z jules press sent in Mustikka#s6, on #431
    {"kind":"hold"}
    answer: said
1970-01-01T00:00:02Z jules press sent in Mustikka#s6, on #431
    {"kind":"hold"}
    answer: said
    refused: Not now.
1970-01-01T00:00:02Z jules press sent in Mustikka#s6, on #431
    {"kind":"hold"}
    answer: said
1970-01-01T00:00:02Z Obeya given to the helper in Mustikka#s6, about #none
    null
    This record could not be read.
1970-01-01T00:00:02Z Obeya later in Mustikka#s6
    {"unread":true}
    This record could not be read."#;
    assert_eq!(out.text.split_once("\n\n").unwrap().1, format!("{body}\n"));
    assert!(
        out.markdown
            .ends_with(&format!("\n\n```text\n{body}\n```\n")),
        "{}",
        out.markdown
    );
    assert!(!out.flow.contains("Mustikka"), "{}", out.flow);
    assert_eq!(
        out.jsonl,
        r#"{"chat":"Mustikka#s6","text":"Hi\n\nthere","files":[{"name":"a.png","size":3}],"at":"1970-01-01T00:00:01Z","who":"jules","kind":"message","source":"obeya"}
{"chat":"Mustikka#s6","text":"Which?","offered":["One","Two"],"chosen":"Two","at":"1970-01-01T00:00:01Z","who":"Mustikka","kind":"reply","source":"obeya"}
{"chat":"Mustikka#s6","text":"A note","at":"1970-01-01T00:00:01Z","who":"Obeya","kind":"note","source":"obeya"}
{"chat":"Mustikka#s6","text":"Moved","at":"1970-01-01T00:00:01Z","who":"Obeya","kind":"status","source":"obeya"}
{"chat":"Mustikka#s6","n":431,"row":null,"state":{"says":"x"},"at":"1970-01-01T00:00:02Z","who":"Obeya","kind":"given","source":"obeya"}
{"chat":"Mustikka#s6","n":431,"press":{"kind":"hold"},"answer":"said","at":"1970-01-01T00:00:02Z","who":"jules","kind":"sent","source":"obeya"}
{"chat":"Mustikka#s6","n":431,"press":{"kind":"hold"},"answer":"said","refused":"Not now.","at":"1970-01-01T00:00:02Z","who":"jules","kind":"sent","source":"obeya"}
{"chat":"Mustikka#s6","n":431,"press":{"kind":"hold"},"answer":"said","refused":null,"at":"1970-01-01T00:00:02Z","who":"jules","kind":"sent","source":"obeya"}
{"chat":"Mustikka#s6","unread":true,"at":"1970-01-01T00:00:02Z","who":"Obeya","kind":"given","source":"obeya"}
{"chat":"Mustikka#s6","unread":true,"at":"1970-01-01T00:00:02Z","who":"Obeya","kind":"later","source":"obeya"}
"#
    );
}
