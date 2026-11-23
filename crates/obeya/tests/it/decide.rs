use std::collections::BTreeSet;

use obeya::asks::{Close, CloseReason};
use obeya::decide::{self, Need, Stage, Subject};
use serde_json::{Value, json};

use crate::common::tickets;

#[test]
fn stages_follow_industry_kinds() {
    for (kind, stage) in [
        ("queued", Stage::Queue),
        ("waits", Stage::Queue),
        ("blocked", Stage::Queue),
        ("held", Stage::Queue),
        ("not_ready", Stage::Idea),
        ("planning", Stage::Plan),
        ("running", Stage::Build),
        ("refreshing", Stage::Build),
        ("in_review", Stage::Review),
        ("needs_person", Stage::Stop),
        ("question", Stage::Stop),
        ("done", Stage::Ship),
    ] {
        assert_eq!(decide::stage(kind), Some(stage), "{kind}");
    }
    assert_eq!(decide::stage("something new"), None);
    assert!(
        decide::own_frozen("planning")
            && decide::own_frozen("running")
            && decide::own_frozen("refreshing")
    );
    assert!(!decide::own_frozen("in_review"));
    assert_eq!(decide::stage_name("running"), "Production");
    assert_eq!(decide::stage_name("question"), "Waits on you");
    // A word Obeya does not know is its own name (D28); what is not a word
    // is unreadable.
    assert_eq!(decide::stage_name("bogus"), "bogus");
    assert_eq!(decide::stage_name("bo<gus>"), "Unreadable");
}

#[test]
fn a_ticket_not_ready_yet_is_at_idea() {
    // D22: a ticket not in line yet, as one waiting for its go-ahead, is at
    // Idea; its status line still says it waits on the person.
    assert_eq!(decide::stage("not_ready"), Some(Stage::Idea));
    assert_eq!(Stage::Idea.word(), "idea");
    assert_eq!(Stage::parse("idea"), Some(Stage::Idea));
    assert_eq!(Stage::ALL[0], Stage::Idea);
    assert_eq!(serde_json::to_value(Stage::Idea).unwrap(), json!("idea"));
    assert_eq!(decide::stage_name("not_ready"), "Waits on you");
    assert_eq!(decide::state_words("not_ready"), "waiting for a go-ahead");
    assert_eq!(Stage::parse("proto"), None);
}

#[test]
fn tickets_read_from_industry_with_frozen_epics() {
    let (list, at) = crate::common::tickets_in(&tickets(), &crate::common::places()).unwrap();
    assert_eq!(at.as_deref(), Some("2026-11-18T12:00:00Z"));
    let get = |n: u64| list.iter().find(|t| t.n == n).unwrap().clone();
    // 419 is built, so its epic 415 and the epic's other part 418 are frozen.
    assert!(get(419).frozen);
    assert!(get(418).frozen);
    assert!(get(415).frozen);
    assert!(!get(431).frozen);
    assert!(get(440).frozen);
    assert_eq!(get(431).stage, Some(Stage::Stop));
    assert_eq!(get(418).release.as_deref(), Some("current"));
    assert!(get(418).urgent && get(418).asked);
    // The issue's labels as industry's row has them, for the logbook.
    assert_eq!(get(415).labels, ["epic"]);
    assert!(get(431).labels.is_empty());
    assert!(crate::common::tickets_in(&json!({"no": 1}), &crate::common::places()).is_none());
}

#[test]
fn urgent_is_a_problem_a_stop_a_question_or_the_label() {
    assert!(decide::urgent("queued", &["bug".to_owned()]));
    assert!(decide::urgent("queued", &["urgent".to_owned()]));
    assert!(decide::urgent("needs_person", &[]));
    assert!(decide::urgent("question", &[]));
    assert!(!decide::urgent("not_ready", &[]));
    assert!(!decide::urgent("queued", &[]));
}

#[test]
fn changes_are_only_of_stage_names() {
    let (before, _) = crate::common::tickets_in(&tickets(), &crate::common::places()).unwrap();
    let mut now = before.clone();
    now.iter_mut().find(|t| t.n == 440).unwrap().kind = "in_review".into();
    now.iter_mut().find(|t| t.n == 457).unwrap().kind = "waits".into();
    assert_eq!(
        decide::changes(&before, &now),
        vec![(440, "running".to_owned(), "in_review".to_owned())]
    );
    assert!(decide::changes(&[], &now).is_empty());
}

fn preview(url: Option<&str>, state: &str) -> obeya::answers::Preview {
    obeya::answers::Preview {
        url: url.map(str::to_owned),
        state: state.to_owned(),
    }
}

fn link(url: &str) -> decide::TryIt {
    decide::try_it(Some(&preview(Some(url), "serving"))).unwrap()
}

#[test]
fn a_link_to_try_is_only_a_serving_preview_at_a_web_address() {
    let up = preview(Some("https://uat-512.acme.tehas/"), "serving");
    assert_eq!(
        decide::try_it(Some(&up)),
        Some(decide::TryIt {
            url: "https://uat-512.acme.tehas/".into(),
            host: "uat-512.acme.tehas".into()
        })
    );
    // As reported: http stays http, a port is part of the host shown.
    assert_eq!(
        link("http://Preview.Example:8443/a?b#c").host,
        "preview.example:8443"
    );
    assert_eq!(link("https://[::1]:9000/").host, "[::1]:9000");
    // No preview, not serving, or no address: no link.
    assert_eq!(decide::try_it(None), None);
    assert_eq!(
        decide::try_it(Some(&preview(Some("https://a.example/"), "building"))),
        None
    );
    assert_eq!(decide::try_it(Some(&preview(None, "serving"))), None);
    for bad in [
        "",
        "uat-512.acme.tehas",
        "//uat-512.acme.tehas/",
        "ftp://uat.example/",
        "javascript:alert(1)",
        "https://",
        "https:///path",
        "https://user@uat.example/",
        "https://uat.example/a b",
        "https://uat.example/\"x",
        "https://uat.example/<x>",
        "https://uat.example\\x/",
        "https://uat.example/`",
        "https://-uat.example/",
        "https://uat..example/",
        "https://uat.example:/",
        "https://uat.example:99999999/",
        "https://uat_1.example/",
        "https://[zz]/",
    ] {
        assert_eq!(decide::web_host(bad), None, "{bad}");
    }
}

#[test]
fn a_ticket_ready_to_merge_says_so_and_where_to_try_it() {
    assert_eq!(
        decide::said("in_review", 431, "alice"),
        "#431 is ready to merge."
    );
    assert_eq!(decide::ready_said(431, None), "#431 is ready to merge.");
    assert_eq!(
        decide::ready_said(431, Some(&link("https://uat-512.acme.tehas/"))),
        "#431 is ready to merge. Try it: uat-512.acme.tehas"
    );
    for words in [
        decide::ready_said(431, Some(&link("https://uat-512.acme.tehas/"))),
        decide::said("in_review", 431, "alice"),
    ] {
        assert!(
            !words.contains("UAT") && !words.to_lowercase().contains("preview"),
            "{words}"
        );
    }
    assert!(decide::is_ready("in_review"));
    assert!(
        !decide::is_ready("not_ready") && !decide::is_ready("running") && !decide::is_ready("done")
    );
}

#[test]
fn a_preview_is_told_when_it_comes_up_on_a_ready_ticket() {
    let (mut before, _) = crate::common::tickets_in(&tickets(), &crate::common::places()).unwrap();
    let at =
        |list: &mut Vec<decide::Ticket>, n: u64| list.iter_mut().position(|t| t.n == n).unwrap();
    let k = at(&mut before, 440);
    before[k].kind = "in_review".into();
    let mut now = before.clone();
    // Nothing changed: nothing to tell.
    assert!(decide::previews_up(&before, &now).is_empty());
    // The preview came up while it was ready.
    now[k].try_it = Some(link("https://uat-470.acme.tehas/"));
    assert_eq!(
        decide::previews_up(&before, &now),
        vec![(440, link("https://uat-470.acme.tehas/"))]
    );
    // The same address again: not new between these reads.
    let same = now.clone();
    assert!(decide::previews_up(&same, &now).is_empty());
    // A new pull request with a new address is.
    let mut newer = now.clone();
    newer[k].try_it = Some(link("https://uat-471.acme.tehas/"));
    assert_eq!(decide::previews_up(&now, &newer).len(), 1);
    // Reaching the ready stage is told by the stage line, not here; a
    // ticket not ready is never told; the first read tells nothing.
    let mut building = before.clone();
    building[k].kind = "running".into();
    assert!(decide::previews_up(&building, &now).is_empty());
    let mut not_ready = now.clone();
    not_ready[k].kind = "running".into();
    assert!(decide::previews_up(&before, &not_ready).is_empty());
    assert!(decide::previews_up(&[], &now).is_empty());
    // Gone down: nothing to tell.
    assert!(decide::previews_up(&now, &before).is_empty());
}

#[test]
fn each_address_is_told_once_while_the_ticket_stays_ready() {
    const A: &str = "https://uat-470.acme.tehas/";
    const B: &str = "https://uat-471.acme.tehas/";
    let (a, b) = (link(A), link(B));
    let stage = |n: u64, url: Option<&'static str>| decide::Told {
        n,
        url,
        preview_up: false,
    };
    let up = |n: u64, url: &'static str| decide::Told {
        n,
        url: Some(url),
        preview_up: true,
    };
    // Told when it became ready, with the link: a refreshed preview at the
    // same address is not told again; a new pull request's is.
    let lines = vec![stage(440, Some(A))];
    let told = decide::told_since_ready(&lines, 440);
    assert_eq!(told, std::slice::from_ref(&a.url));
    assert!(!decide::tell_try(&a, &told));
    assert!(decide::tell_try(&b, &told));
    // Became ready with no preview, then it came up: told once.
    let mut lines = vec![stage(440, None)];
    assert!(decide::tell_try(&a, &decide::told_since_ready(&lines, 440)));
    lines.push(up(440, A));
    lines.push(up(427, B));
    assert!(!decide::tell_try(
        &a,
        &decide::told_since_ready(&lines, 440)
    ));
    assert!(decide::tell_try(&b, &decide::told_since_ready(&lines, 440)));
    // Left the ready stage and came back: told again.
    let lines = vec![stage(440, Some(A)), stage(440, None), stage(440, None)];
    assert!(decide::tell_try(&a, &decide::told_since_ready(&lines, 440)));
    assert!(decide::told_since_ready(&[], 440).is_empty());
}

#[test]
fn chat_ids_have_a_letter_and_no_look_alikes() {
    // A source that gives digits first: the id is made again until it has a letter.
    let mut n = 0u32;
    let id = decide::chat_id(|| {
        n += 1;
        if n <= 9 { 23 } else { n }
    });
    assert!(decide::is_chat_id(&id), "{id}");
    assert!(id.bytes().any(|b| b.is_ascii_lowercase()));
    assert!(!decide::is_chat_id("234567892"));
    assert!(!decide::is_chat_id("k7m2q9x4i"));
    assert!(!decide::is_chat_id("k7m2q9x4"));
    assert!(decide::is_chat_id("k7m2q9x4a"));
}

#[test]
fn ticket_numbers_in_paths() {
    assert_eq!(decide::ticket_number("431"), Some(431));
    assert_eq!(decide::ticket_number("0431"), None);
    assert_eq!(decide::ticket_number("1234567890"), None);
    assert_eq!(decide::ticket_number("4a"), None);
}

#[test]
fn helper_names_are_a_pure_pick_avoiding_used_ones() {
    let a = decide::helper_name("k7m2q9x4a", &[]);
    assert_eq!(a, decide::helper_name("k7m2q9x4a", &[]));
    assert!(decide::FLORA.contains(&a));
    let b = decide::helper_name("k7m2q9x4a", &[a]);
    assert_ne!(a, b);
    let all: Vec<&str> = decide::FLORA.to_vec();
    assert!(decide::FLORA.contains(&decide::helper_name("k7m2q9x4a", &all)));
    for name in decide::FLORA {
        assert!(name.chars().next().unwrap().is_uppercase());
        assert!(!["Kanerva", "Lilja", "Ruusu", "Vuokko", "Kielo", "Suopursu"].contains(&name));
    }
}

#[test]
fn refs_in_a_message() {
    assert_eq!(
        decide::ticket_refs("see #427 and #9 and #427, #1234567890"),
        vec![427]
    );
    assert_eq!(
        decide::chat_refs("Compare with #j1i2j3123 and Kissankello#k7m2q9x4a and #432"),
        vec!["j1i2j3123".to_owned(), "k7m2q9x4a".to_owned()]
    );
    assert!(decide::chat_refs("#123456789").is_empty());
}

#[test]
fn a_better_chat_needs_two_words_and_more_than_here() {
    let chats = [
        Subject {
            cid: "here00000",
            text: String::new(),
        },
        Subject {
            cid: "dark00000",
            text: "Dark mode for the dashboard Tokens for the dark set Charts read in dark".into(),
        },
        Subject {
            cid: "srch00000",
            text: "Search box for tickets".into(),
        },
    ];
    assert_eq!(
        decide::better_chat(
            "here00000",
            "Can the dark theme charts use softer colours?",
            &chats
        ),
        Some("dark00000")
    );
    assert_eq!(
        decide::better_chat("here00000", "How is the weather", &chats),
        None
    );
    assert_eq!(
        decide::better_chat(
            "dark00000",
            "Can the dark theme charts use softer colours?",
            &chats
        ),
        None
    );
    assert_eq!(
        decide::better_chat("here00000", "dark", &chats),
        Some("dark00000")
    );
    assert_eq!(
        decide::better_chat("here00000", "the and for", &chats),
        None
    );
}

#[test]
fn needs_of_a_person() {
    let (list, _) = crate::common::tickets_in(&tickets(), &crate::common::places()).unwrap();
    let watched: BTreeSet<u64> = [431].into();
    let chats = [
        decide::ChatFacts {
            cid: "aaaaaaaa1",
            title: "Left",
            open_choice: true,
            unread: false,
            at: 5,
        },
        decide::ChatFacts {
            cid: "aaaaaaaa2",
            title: "Waiting",
            open_choice: true,
            unread: true,
            at: 6,
        },
        decide::ChatFacts {
            cid: "aaaaaaaa3",
            title: "Done",
            open_choice: false,
            unread: true,
            at: 7,
        },
    ];
    let needs = decide::needs("alice", &list, &watched, &chats);
    let kinds: Vec<&str> = needs
        .iter()
        .map(|n| match n {
            Need::Ticket { kind, .. } | Need::Chat { kind, .. } => *kind,
        })
        .collect();
    assert_eq!(kinds, vec!["ask", "stop", "left", "decision"]);
    // Another person sees neither 418 (alice's) nor 431 (alice's chat).
    assert!(decide::needs("bob", &list, &BTreeSet::new(), &[]).is_empty());
}

#[test]
fn limits() {
    assert_eq!(decide::may_send(30, 0, 0, 0), Err(decide::Refusal::Empty));
    assert_eq!(
        decide::may_send(30, 0, 4001, 0),
        Err(decide::Refusal::TooLong)
    );
    assert_eq!(decide::may_send(30, 30, 10, 0), Err(decide::Refusal::Rate));
    assert_eq!(decide::may_send(30, 0, 0, 6), Err(decide::Refusal::Files));
    assert_eq!(decide::may_send(30, 29, 10, 1), Ok(()));
    assert_eq!(decide::may_call(100, 100), Err(decide::Refusal::Tokens));
    assert_eq!(decide::may_call(100, 99), Ok(()));
}

#[test]
fn search_finds_words_first_then_meaning() {
    let (list, _) = crate::common::tickets_in(&tickets(), &crate::common::places()).unwrap();
    let found = decide::search_tickets("slow", &list);
    assert_eq!(
        found,
        vec![decide::Found {
            n: 457,
            related: true,
            pull: None
        }]
    );
    let found = decide::search_tickets("limit", &list);
    assert_eq!(
        found[0],
        decide::Found {
            n: 418,
            related: false,
            pull: None
        }
    );
    assert!(found.iter().any(|f| f.n == 415 && !f.related));
    assert!(found.iter().any(|f| f.n == 419 && f.related));
    assert_eq!(
        decide::search_tickets("#43", &list),
        vec![decide::Found {
            n: 431,
            related: false,
            pull: None
        }]
    );
    let mut by_pull = list.clone();
    by_pull[0].pulls = vec![38];
    assert_eq!(
        decide::search_tickets("38", &by_pull),
        vec![decide::Found {
            n: by_pull[0].n,
            related: false,
            pull: Some(38)
        }],
        "a pull request's number finds its ticket"
    );
    assert!(
        decide::search_tickets("3", &by_pull)
            .iter()
            .all(|f| f.pull.is_none()),
        "a pull request matches whole"
    );
    assert!(decide::exact_only("#431"));
    assert!(decide::exact_only("k7m2q9x4a"));
}

#[test]
fn snippets_cut_around_the_word() {
    let text = format!("{}track{}", "a".repeat(60), "b".repeat(100));
    let s = decide::snippet(&text, "TRACK");
    assert!(s.starts_with("...") && s.ends_with("..."));
    assert!(s.contains("track"));
    assert_eq!(decide::snippet("short text", "none"), "short text");
}

#[test]
fn words() {
    assert_eq!(decide::title_from("  A   search box  "), "A search box");
    assert_eq!(decide::title_from(&"x".repeat(50)).chars().count(), 41);
    assert_eq!(decide::press_words("retry"), "try again");
    assert_eq!(
        decide::press_label("answer", Some("Per account")),
        "Per account"
    );
    assert_eq!(
        decide::press_label("hold", Some("Waiting for the vendor")),
        "Hold, saying: Waiting for the vendor"
    );
    // The helper's buttons read as the ticket view's own presses.
    assert_eq!(decide::press_label("refine", None), "Refine");
    assert_eq!(decide::press_label("release", None), "Lift the hold");
    assert!(decide::frozen_refuses("hold") && !decide::frozen_refuses("retry"));
}

#[test]
fn an_epic_never_goes_into_the_current_release() {
    assert_eq!(
        decide::epic_refused(Some(415), Some("next"), "current").as_deref(),
        Some(
            "Epic #415 goes to the next release or later: the current release takes bugs and chores only."
        )
    );
    assert!(decide::epic_refused(Some(415), None, "current").is_some());
    // One already there moves within it or out; elsewhere an epic goes anywhere.
    assert_eq!(
        decide::epic_refused(Some(415), Some("current"), "current"),
        None
    );
    assert_eq!(
        decide::epic_refused(Some(415), Some("current"), "next"),
        None
    );
    assert_eq!(
        decide::epic_refused(Some(415), Some("backlog"), "next"),
        None
    );
    // A loose ticket keeps current.
    assert_eq!(decide::epic_refused(None, Some("next"), "current"), None);
}

#[test]
fn commands() {
    assert_eq!(
        decide::command_of("/define weekly: x"),
        Some(("define", "weekly: x"))
    );
    assert_eq!(decide::command_of("/check"), Some(("check", "")));
    assert_eq!(decide::command_of("no"), None);
    assert_eq!(decide::command_of("/9"), None);
    assert_eq!(
        decide::definition("weekly: Summarise the week"),
        Some(("weekly", "Summarise the week"))
    );
    assert_eq!(decide::definition("Weekly: x"), None);
    assert!(decide::is_command_name("weekly-2"));
    assert!(!decide::is_command_name("new"));
    assert!(!decide::is_command_name("2x"));
}

#[test]
fn the_millwrights_actions_are_told_once_each() {
    let view = json!({"millwright": {"ask": null, "acts": [
        {"what": "The millwright asked the factory to try again.", "at": "2026-11-18T10:00:00Z"},
        {"what": "The millwright put a hold on this.", "at": null},
        {"what": "The millwright put a hold on this.", "at": null},
        {"what": "  ", "at": null},
    ]}});
    let news = decide::millwright_news(&view, &BTreeSet::new());
    assert_eq!(
        news.iter().map(|(_, t)| t.as_str()).collect::<Vec<_>>(),
        [
            "The millwright asked the factory to try again.",
            "The millwright put a hold on this."
        ]
    );
    let told: BTreeSet<String> = news.into_iter().map(|(k, _)| k).take(1).collect();
    let news = decide::millwright_news(&view, &told);
    assert_eq!(news.len(), 1);
    assert_eq!(news[0].1, "The millwright put a hold on this.");
    // The same words at another time are another action.
    let again = json!({"millwright": {"acts": [
        {"what": "The millwright asked the factory to try again.", "at": "2026-11-19T10:00:00Z"},
    ]}});
    assert_eq!(decide::millwright_news(&again, &told).len(), 1);
    assert!(decide::millwright_news(&json!({}), &BTreeSet::new()).is_empty());
}

#[test]
fn names_are_listed_as_a_sentence_lists_them() {
    let n = |xs: &[&str]| xs.iter().map(|x| (*x).to_owned()).collect::<Vec<_>>();
    assert_eq!(decide::listed(&n(&[])), "");
    assert_eq!(decide::listed(&n(&["#450"])), "#450");
    assert_eq!(decide::listed(&n(&["#450", "#452"])), "#450 and #452");
    assert_eq!(
        decide::listed(&n(&["#450", "#452", "#453"])),
        "#450, #452 and #453"
    );
}

#[test]
fn a_frozen_part_says_its_epic_is_being_worked_on() {
    assert_eq!(decide::frozen_while("planning"), "its blueprint is drawn");
    assert_eq!(decide::frozen_while("running"), "it is being built");
    assert_eq!(decide::frozen_while("refreshing"), "it is being built");
    assert_eq!(
        decide::frozen_while("queued"),
        "its epic is being worked on"
    );
}

#[test]
fn a_limit_says_which_and_names_no_timing() {
    use decide::Refusal;
    for r in [
        Refusal::Empty,
        Refusal::TooLong,
        Refusal::Rate,
        Refusal::Tokens,
        Refusal::Files,
    ] {
        let t = r.text();
        assert!(!t.contains('!'), "{t}");
        for unit in ["second", "minute", "hour"] {
            assert!(!t.contains(unit), "{t}");
        }
    }
}

#[test]
fn a_logbook_comment_always_fits_and_keeps_the_newest_lines() {
    let short = vec![
        ("@alice".to_owned(), "Is it slow?".to_owned()),
        ("Mustikka".to_owned(), "  ".to_owned()),
        ("Mustikka".to_owned(), "Yes, on big lists.".to_owned()),
    ];
    assert_eq!(
        decide::logbook("alice", &short),
        "A chat about this ticket, added by @alice:\n\n**@alice**: Is it slow?\n\n**Mustikka**: Yes, on big lists.\n"
    );
    // Quotes and line breaks take two bytes each once sent: the limit counts
    // them so.
    let long: Vec<(String, String)> = (0..200)
        .map(|i| {
            (
                "Mustikka".to_owned(),
                format!("line {i} \"{}\"\n", "\u{e4}x\"".repeat(150)),
            )
        })
        .collect();
    let text = decide::logbook("alice", &long);
    assert!(decide::comment_fits(&text));
    assert!(serde_json::to_string(&text).unwrap().len() <= decide::COMMENT_BYTES + 2);
    assert!(text.contains("(The earlier lines are left out.)"));
    assert!(text.contains("line 199 "));
    assert!(!text.contains("line 0 "));
    // One line too long alone keeps its start.
    let one = vec![("@alice".to_owned(), "\"".repeat(80_000))];
    let text = decide::logbook("alice", &one);
    assert!(decide::comment_fits(&text));
    assert!(text.ends_with("\u{2026}\n"));
    assert!(text.len() > 25_000);
}

#[test]
fn filing_says_what_was_filed_and_where_as_the_prototype() {
    let one = decide::Filing {
        number: 442,
        subs: &[],
        epic: None,
    };
    assert_eq!(one.note("alice"), "@alice filed #442");
    assert_eq!(one.first(), 442);
    assert!(one.said().contains("The next step is a blueprint"));
    assert!(
        one.place("backlog", "0.11 Kirkas Kettu", None)
            .contains("in the backlog, **0.11 Kirkas Kettu**")
    );
    assert_eq!(
        one.place("current", "0.8 Hiljainen Hirvi", None),
        "It is in the current release, **0.8 Hiljainen Hirvi**, as a patch."
    );
    assert_eq!(
        one.place("next", "0.9 Ripeä Ilves", None),
        "It is in the next release, **0.9 Ripeä Ilves**."
    );
    assert!(one.place("live", "0.8", None).contains("could not be read"));
    assert!(one.place("", "", None).contains("could not be read"));

    let parent = decide::Filing {
        number: 442,
        subs: &[443, 444],
        epic: None,
    };
    assert!(!parent.joined());
    assert_eq!(
        parent.note("alice"),
        "@alice filed #442 and 2 sub-tickets (#443, #444)"
    );
    assert!(parent.said().contains("with 2 sub-tickets under it"));

    // Sub-tickets filed into an epic join it; no parent is filed.
    let joined = decide::Filing {
        number: 405,
        subs: &[42, 43],
        epic: Some(405),
    };
    assert!(joined.joined());
    assert_eq!(joined.first(), 42);
    assert_eq!(
        joined.note("alice"),
        "@alice filed 2 sub-tickets of epic #405 (#42, #43)"
    );
    assert_eq!(
        joined.said(),
        "Filed as **#42** and **#43**. They are taken in order. Ask for a blueprint?"
    );
    assert_eq!(
        joined.place("next", "0.11", Some("Search")),
        "They are part of epic **#405 Search**, in **0.11**. An epic ships as one."
    );

    // One sub-ticket joining an epic reads as one, as the prototype has it.
    let one = decide::Filing {
        number: 405,
        subs: &[42],
        epic: Some(405),
    };
    assert_eq!(
        one.note("alice"),
        "@alice filed 1 sub-ticket of epic #405 (#42)"
    );
    assert_eq!(
        one.said(),
        "Filed as **#42**. The next step is a blueprint. Ask for one?"
    );
    assert_eq!(
        one.place("next", "0.11", Some("Search")),
        "It is part of epic **#405 Search**, in **0.11**. An epic ships as one."
    );

    let into = decide::Filing {
        number: 446,
        subs: &[],
        epic: Some(415),
    };
    assert!(!into.joined());
    assert_eq!(into.note("alice"), "@alice filed #446");
    assert_eq!(
        into.place("next", "0.10", None),
        "It is part of epic **#415**, in **0.10**. An epic ships as one."
    );
}

#[test]
fn a_choice_stands_open_until_chosen_or_replaced() {
    use decide::{ChoiceNow, LineFacts, choice_now};
    let line = |seq, who: &str, choices, chosen| LineFacts {
        seq,
        person: who == "person",
        choices,
        chosen,
    };
    let asked = [
        line(1, "person", false, false),
        line(2, "helper", true, false),
    ];
    assert_eq!(choice_now(&asked, 2), ChoiceNow::Open);
    // The same turn's other lines, a note or a status line leave it open.
    let more = [
        line(1, "person", false, false),
        line(2, "helper", true, false),
        line(3, "helper", false, false),
        line(4, "note", false, false),
        line(5, "status", false, false),
    ];
    assert_eq!(choice_now(&more, 2), ChoiceNow::Open);
    let chosen = [line(2, "helper", true, true)];
    assert_eq!(choice_now(&chosen, 2), ChoiceNow::Answered);
    let spoke = [
        line(2, "helper", true, false),
        line(3, "person", false, false),
    ];
    assert_eq!(choice_now(&spoke, 2), ChoiceNow::Replaced);
    let asked_again = [
        line(2, "helper", true, false),
        line(3, "helper", true, false),
    ];
    assert_eq!(choice_now(&asked_again, 2), ChoiceNow::Replaced);
    assert_eq!(choice_now(&asked, 1), ChoiceNow::Missing);
    assert_eq!(choice_now(&asked, 9), ChoiceNow::Missing);
    assert_eq!(choice_now(&[], 2), ChoiceNow::Missing);
}

#[test]
fn a_press_on_a_choice_depends_on_the_choice_not_the_whole_chat() {
    use decide::{ChoiceNow as N, ChoicePress as P, choice_press};
    // An open choice goes ahead whatever version the page saw: the line
    // that brought it, or the chat marked read, may not have reached the
    // page yet.
    assert_eq!(choice_press(7, 7, N::Open), P::Go);
    assert_eq!(choice_press(5, 7, N::Open), P::Go);
    // Seen as it is: an older question the page still offers may be
    // answered, and one already answered or gone is plainly closed.
    assert_eq!(choice_press(7, 7, N::Replaced), P::Go);
    assert_eq!(choice_press(7, 7, N::Answered), P::Closed);
    assert_eq!(choice_press(7, 7, N::Missing), P::Closed);
    // Changed since: answered in another window, or a newer turn came.
    assert_eq!(choice_press(5, 7, N::Answered), P::Stale);
    assert_eq!(choice_press(5, 7, N::Replaced), P::Stale);
    assert_eq!(choice_press(5, 7, N::Missing), P::Stale);
}

#[test]
fn a_point_for_the_text_is_one_line_of_at_most_500_characters() {
    assert_eq!(
        decide::point_of("  Keep the first load\n\tunder one second.  ").as_deref(),
        Some("Keep the first load under one second.")
    );
    assert_eq!(decide::point_of(" \n "), None);
    assert!(decide::point_of(&"é".repeat(500)).is_some());
    assert_eq!(decide::point_of(&"é".repeat(501)), None);
    assert_eq!(decide::ADD_TO_TICKET, "Add to the ticket");
    assert!(decide::ENDS_GO_AHEAD.contains("ends any earlier go-ahead"));
}

#[test]
fn a_frozen_tickets_text_says_why_it_stays() {
    assert_eq!(
        decide::text_frozen(440, "running"),
        "#440 is frozen while it is being built, so its text stays as it is until that ends."
    );
    assert_eq!(
        decide::text_frozen(429, "planning"),
        "#429 is frozen while its blueprint is drawn, so its text stays as it is until that ends."
    );
    assert_eq!(
        decide::text_frozen(428, "queued"),
        "#428 is frozen while its epic is being worked on, so its text stays as it is until that ends."
    );
}

#[test]
fn a_point_goes_under_one_heading_and_changes_nothing_else() {
    let body = "## What\n\nA box.\n\n## Done when\n\nIt finds tickets.";
    let once = decide::append_agreed(body, "Keep the last words.");
    assert_eq!(
        once,
        "## What\n\nA box.\n\n## Done when\n\nIt finds tickets.\n\n## Agreed in the chat\n\n- Keep the last words.\n"
    );
    let twice = decide::append_agreed(&once, "Show ten at most.");
    assert_eq!(
        twice,
        "## What\n\nA box.\n\n## Done when\n\nIt finds tickets.\n\n## Agreed in the chat\n\n- Keep the last words.\n- Show ten at most.\n"
    );
    assert_eq!(twice.matches("## Agreed in the chat").count(), 1);
    // A section in the middle: the bullet ends it, the rest stays.
    let middle = "## Agreed in the chat\n\n- One.\n\n## Notes\n\nKept.\n";
    assert_eq!(
        decide::append_agreed(middle, "Two."),
        "## Agreed in the chat\n\n- One.\n- Two.\n\n## Notes\n\nKept.\n"
    );
    // A heading with nothing under it yet.
    assert_eq!(
        decide::append_agreed("## Agreed in the chat\n", "One."),
        "## Agreed in the chat\n\n- One.\n"
    );
    assert_eq!(
        decide::append_agreed("", "One."),
        "## Agreed in the chat\n\n- One.\n"
    );
    // A heading inside a code block is not the section.
    let code = "```\n## Agreed in the chat\n```";
    assert_eq!(
        decide::append_agreed(code, "One."),
        "```\n## Agreed in the chat\n```\n\n## Agreed in the chat\n\n- One.\n"
    );
    // A code block inside the section does not end it.
    let inside = "## Agreed in the chat\n\n- One.\n```\n## Not a heading\n```\n";
    assert_eq!(
        decide::append_agreed(inside, "Two."),
        "## Agreed in the chat\n\n- One.\n```\n## Not a heading\n```\n- Two.\n"
    );
}

#[test]
fn an_offer_to_add_to_the_text_always_says_it_ends_a_go_ahead() {
    let said = "That is not in #444's text yet. Adding it changes the ticket's text, which ends any earlier go-ahead.";
    assert_eq!(decide::says_go_ahead(said), said);
    assert_eq!(
        decide::says_go_ahead("That is not in #444's text yet.\n"),
        "That is not in #444's text yet. Adding it changes the ticket's text, which ends any earlier go-ahead."
    );
    assert_eq!(decide::says_go_ahead("  "), decide::ENDS_GO_AHEAD);
}

#[test]
fn the_places_are_industrys_three_releases_and_no_live_one() {
    // Current is the latest release's minor, which takes patches. A ticket
    // the board does not hold is placed by its version among the three,
    // and a version of none of them is in no release Obeya names.
    let r = json!({"slots": [
        {"slot": "current", "number": 4, "title": "0.8 Hiljainen Hirvi", "version": "0.8", "open": 0, "cap": null, "units": []},
        {"slot": "next", "number": 5, "title": "0.9 Ripeä Ilves", "version": "0.9", "open": 0, "cap": 10, "units": []},
        {"slot": "backlog", "number": 7, "title": "0.10 Kirkas Kettu", "version": "0.10", "open": 0, "cap": null, "units": []}],
        "basis": "b", "generatedAt": "2026-11-19T12:00:00Z"});
    let places = crate::common::places_in(&r);
    assert_eq!(places.of(1, Some("0.8.1")).as_deref(), Some("current"));
    assert_eq!(places.of(1, Some("0.9.0")).as_deref(), Some("next"));
    assert_eq!(places.of(1, Some("0.10.0")).as_deref(), Some("backlog"));
    assert_eq!(places.of(1, Some("0.7.0")), None);
    // Before the first release current has no version, and still reads.
    let mut first = r.clone();
    first["slots"][0]["number"] = Value::Null;
    first["slots"][0]["title"] = Value::Null;
    first["slots"][0]["version"] = Value::Null;
    let places = crate::common::places_in(&first);
    assert_eq!(places.of(1, Some("0.9.0")).as_deref(), Some("next"));
    assert_eq!(places.of(1, Some("0.8.0")), None);
}

#[test]
fn an_answer_speaks_of_a_press_only_by_a_button_or_a_named_press() {
    use obeya::decide::speaks_of_press;
    for yes in [
        "Press \"Lift the hold\" to put #431 back in the line.",
        "Press Refine to have #94 rewritten.",
        "The buttons are underneath.",
        "You can click Approve when ready.",
        "Tap \u{201c}Try again\u{201d} below.",
    ] {
        assert!(speaks_of_press(yes), "{yes}");
    }
    for no in [
        "The press release went out on Monday.",
        "Under pressure the check took longer.",
        "#431 is paused; a person needs to look at it.",
        "Pressing matters first: the review waits.",
    ] {
        assert!(!speaks_of_press(no), "{no}");
    }
}

// ------------------------------------- frozen work: where it is, how long

const SAMPLE: [i64; 6] = [7800, 9900, 11220, 12600, 16800, 19200];

fn hours(past: &[i64], elapsed: Option<i64>, steps: Option<(u32, u32)>) -> u64 {
    decide::estimate(past, elapsed, steps).hours
}

#[test]
fn with_nothing_to_go_by_the_estimate_is_three_hours() {
    assert_eq!(
        decide::estimate(&[], None, None),
        decide::Estimate {
            hours: 3,
            from: 0,
            longer_than_usual: false
        }
    );
    // Spans of nothing or less are not tickets to go by.
    assert_eq!(decide::estimate(&[0, -5], Some(10), None).from, 0);
}

#[test]
fn the_estimate_is_never_under_three_hours_and_rounds_up() {
    // The owner's example: one ticket of an hour.
    assert_eq!(hours(&[3600], None, None), 3);
    assert_eq!(hours(&[3 * 3600 + 60], None, None), 4);
    for past in [
        &[][..],
        &[1][..],
        &[60, 120][..],
        &SAMPLE[..],
        &[i64::MAX][..],
    ] {
        for elapsed in [None, Some(-10), Some(0), Some(600), Some(1 << 40)] {
            for steps in [
                None,
                Some((1, 1)),
                Some((6, 11)),
                Some((0, 11)),
                Some((3, 0)),
            ] {
                assert!(hours(past, elapsed, steps) >= decide::ESTIMATE_FLOOR_HOURS);
            }
        }
    }
}

#[test]
fn the_sample_says_at_least_five_hours() {
    assert_eq!(
        decide::estimate(&SAMPLE, Some(1080), Some((6, 11))),
        decide::Estimate {
            hours: 5,
            from: 6,
            longer_than_usual: false
        }
    );
    assert_eq!(hours(&SAMPLE, Some(720), None), 5);
}

#[test]
fn the_estimate_goes_by_the_last_ten_and_no_single_outlier() {
    let mut past = vec![100 * 3600; 5];
    past.extend([7200; 10]);
    assert_eq!(decide::estimate(&past, None, None).from, 10);
    assert_eq!(hours(&past, None, None), 3);
    let mut one = vec![7200; 9];
    one.push(3 * 86_400);
    assert_eq!(hours(&one, None, None), 3);
}

#[test]
fn work_past_the_usual_time_says_so() {
    let e = decide::estimate(&SAMPLE, Some(30 * 3600), None);
    assert_eq!((e.hours, e.longer_than_usual), (3, true));
    // Not knowing how long it has run counts as nothing run yet.
    assert_eq!(hours(&SAMPLE, None, None), hours(&SAMPLE, Some(0), None));
}

#[test]
fn steps_that_cannot_be_are_ignored() {
    for s in [(0, 11), (12, 11), (3, 0)] {
        assert_eq!(hours(&SAMPLE, Some(16000), Some(s)), 3);
    }
    // The step it is on counts as not yet done: on the first of two, the
    // whole typical span is left, however long it has run.
    assert_eq!(hours(&SAMPLE, Some(16000), Some((1, 2))), 5);
    assert_eq!(hours(&[36000], Some(36000), Some((2, 2))), 5);
}

#[test]
fn the_estimate_in_words() {
    let said = decide::estimate_said(&decide::estimate(&SAMPLE, Some(1080), Some((6, 11))));
    assert_eq!(
        said,
        "Going by the last 6 finished tickets, it takes at least 5 hours more. It may take longer."
    );
    assert!(
        decide::estimate_said(&decide::estimate(&[], None, None))
            .starts_with("There is no finished ticket to go by yet")
    );
    assert!(
        decide::estimate_said(&decide::estimate(&[60], Some(1 << 30), None))
            .contains("longer than tickets usually do")
    );
}

#[test]
fn a_finished_tickets_span_is_read_from_its_view() {
    let rows = json!([[{"kind": "what", "text": "Shipped"}],
                      [{"kind": "took", "pre": "planning ", "seconds": 2460}, {"kind": "took", "pre": "production ", "seconds": 8760}, {"kind": "tokens", "count": 9}]]);
    let done = json!({"state": {"kind": "done"}, "progress": {"detail": {"rows": rows}}});
    assert_eq!(decide::took(&done), Some(11220));
    let running = json!({"state": {"kind": "running"}, "progress": {"detail": {"rows": rows}}});
    assert_eq!(decide::took(&running), None);
    let none = json!({"state": {"kind": "done"}, "progress": {"detail": {"rows": [[{"kind": "what", "text": "Shipped"}]]}}});
    assert_eq!(decide::took(&none), None);
    assert_eq!(
        decide::took(&json!({"state": {"kind": "done"}, "progress": null})),
        None
    );
}

#[test]
fn where_the_work_stands_is_read_never_guessed() {
    let v = json!({"progress": {"detail": {"ticks": {"at": 6, "total": 11}, "rows": [[
        {"kind": "what", "text": "Writing the code"}, {"kind": "round", "at": 2, "limit": 3, "stopped": false},
        {"kind": "since", "pre": "this step ", "at": 1_799_998_920}]]}}});
    let p = decide::progress_facts(&v);
    assert_eq!(p.doing.as_deref(), Some("Writing the code"));
    assert_eq!(p.step, Some((6, 11)));
    assert_eq!(p.round, Some((2, Some(3))));
    assert_eq!(p.since, Some(1_799_998_920));
    assert_eq!(
        decide::progress_said(440, "running", &p),
        format!(
            "#440 is being built: writing the code, at step 6 of 11. {}",
            decide::FROZEN_CANNOT
        )
    );
    let plan = json!({"progress": {"detail": {"ticks": null, "rows": [[
        {"kind": "what", "text": "Drafting the plan"}, {"kind": "value", "pre": "turn ", "value": "2", "post": ""}]]}}});
    let p = decide::progress_facts(&plan);
    assert_eq!((p.turn, p.step), (Some(2), None));
    assert!(
        decide::progress_said(429, "planning", &p)
            .starts_with("#429's blueprint is being drawn, on turn 2.")
    );
    assert_eq!(
        decide::progress_facts(&json!({"progress": null})),
        decide::Progress::default()
    );
    let odd = json!({"progress": {"detail": {"ticks": {"at": 12, "total": 11}, "rows": [[{"kind": "what", "text": " "}]]}}});
    assert_eq!(decide::progress_facts(&odd), decide::Progress::default());
}

#[test]
fn a_question_is_told_from_a_request() {
    for q in [
        "How far along is it?",
        "when will it be done",
        "Is it close",
        "ready yet?",
    ] {
        assert!(decide::asks(q), "{q}");
    }
    for r in [
        "Please keep the footer small",
        "Change it so it is red",
        "Make it blue.",
    ] {
        assert!(!decide::asks(r), "{r}");
    }
}

#[test]
fn a_kept_line_says_it_is_answered_when_the_work_is_done() {
    assert_eq!(
        decide::kept_said(440, "running"),
        "Kept. #440 is being built, so its work cannot be paused or changed now. This is answered when the work is done."
    );
    assert_eq!(
        decide::kept_said(429, "planning"),
        "Kept. #429's blueprint is being drawn, so its work cannot be paused or changed now. This is answered when the work is done."
    );
    assert_eq!(
        decide::kept_said(428, "queued"),
        "Kept. #428 is frozen while its epic is being worked on, so its text stays as it is until that ends. This is answered when that work is done."
    );
}

// ------------------------------------------------ a change to the text

#[test]
fn a_change_is_checked_before_it_is_offered() {
    let e = decide::edit_of("Title", "Old.", None, "  New.  ").unwrap();
    assert_eq!(
        e,
        decide::Edit {
            title: "Title".into(),
            body: "New.".into()
        }
    );
    assert_eq!(
        decide::edit_of("Title", "Old.", Some("Better"), "Old.")
            .unwrap()
            .title,
        "Better"
    );
    assert_eq!(
        decide::edit_of("Title", "Old.", None, "Old. "),
        Err("that is the text as it is")
    );
    assert!(decide::edit_of("Title", "Old.", Some("Two\nlines"), "New.").is_err());
    assert!(decide::edit_of("Title", "Old.", Some(&"t".repeat(257)), "New.").is_err());
    assert!(decide::edit_of("Title", "Old.", None, &"x".repeat(decide::CHANGE_CHARS + 1)).is_err());
    assert!(decide::edit_of("Title", "Old.", None, "  ").is_err());
}

#[test]
fn the_text_a_change_was_made_from_is_known_again() {
    let a = decide::text_base("Title", "Text.");
    assert_eq!(a, decide::text_base(" Title ", "Text.\n"));
    assert_ne!(a, decide::text_base("Title", "Text, changed."));
    assert_ne!(a, decide::text_base("Other", "Text."));
    assert_eq!(a.len(), 64);
}

#[test]
fn a_change_says_it_ends_a_go_ahead() {
    assert_eq!(
        decide::says_go_ahead_for("Press Change the ticket.", decide::CHANGE_ENDS_GO_AHEAD),
        "Press Change the ticket. Changing the ticket's text ends any earlier go-ahead."
    );
    assert_eq!(
        decide::says_go_ahead_for("It ends the go-ahead.", "x"),
        "It ends the go-ahead."
    );
}

#[test]
fn a_session_piece_is_checked_and_cleaned() {
    use serde_json::json;
    // As the port reads industry's answer: a shape that does not read as
    // a console is none, as a piece that does not hold.
    let piece = |v: serde_json::Value| {
        obeya::answers::read::<obeya::answers::Console>(&v).and_then(|c| decide::session_piece(&c))
    };
    assert_eq!(piece(json!({"run": null})), Some(json!({"run": null})));
    let p = piece(
        json!({"run": "work-5-2", "live": true, "offset": 10, "next": 20,
        "size": 20, "text": "ok\u{1b}[31m red\tx\n"}),
    )
    .unwrap();
    assert_eq!(p["text"], "ok[31m red\tx\n", "control characters go");
    assert_eq!(p["next"], 20);
    assert!(
        piece(json!({"run": "w", "live": true, "offset": 9, "next": 3, "size": 3, "text": ""}))
            .is_none()
    );
    assert!(
        piece(json!({"run": "w", "live": "yes", "offset": 0, "next": 0, "size": 0, "text": ""}))
            .is_none()
    );
    assert!(piece(json!({"text": "x"})).is_none());
    // Industry 2.0 always says the size; a piece without it does not read.
    assert!(piece(json!({"run": "w", "live": true, "offset": 0, "next": 0, "text": ""})).is_none());
    let big = "x".repeat(decide::SESSION_PIECE_MAX + 1);
    assert!(
        piece(json!({"run": "w", "live": true, "offset": 0, "next": 1, "size": 1, "text": big}))
            .is_none()
    );
}

#[test]
fn a_large_idea_is_an_epic_of_its_parts_and_a_small_one_one_ticket() {
    use decide::Shape;
    let part = "## What\n\nThe box.\n\n## Done when\n\n- It finds a ticket by its title.";
    let bold = "**What:** the index.\n**Done when:** a search answers at once.";
    assert_eq!(decide::draft_shape("idea", &[]), Ok(Shape::One));
    assert_eq!(decide::draft_shape("problem", &[]), Ok(Shape::One));
    assert_eq!(
        decide::draft_shape("idea", &[("Box", part), ("Index", bold), ("Rank", part)]),
        Ok(Shape::Epic(3))
    );
    // A problem is never split, and one part alone is the ticket itself.
    assert!(decide::draft_shape("problem", &[("A", part), ("B", part)]).is_err());
    assert!(decide::draft_shape("idea", &[("A", part)]).is_err());
    // Each part says what it is and when it is done.
    assert!(decide::draft_shape("idea", &[("A", part), ("B", "")]).is_err());
    assert!(decide::draft_shape("idea", &[("A", part), ("B", "## What\n\nIt.")]).is_err());
    assert!(
        decide::draft_shape("idea", &[("A", part), ("B", "Whatever.\n\nDone whenever.")]).is_err()
    );
    let many = vec![("A", part); decide::SUBS_MAX + 1];
    assert!(decide::draft_shape("idea", &many).is_err());
    assert_eq!(
        decide::draft_shape("idea", &many[..decide::SUBS_MAX]),
        Ok(Shape::Epic(decide::SUBS_MAX))
    );
}

#[test]
fn a_close_is_held_to_industrys_shape_before_it_goes_out() {
    let ok = |v: Value| decide::close_request(446, &v);
    assert_eq!(
        ok(
            json!({"kind": "close", "reason": "completed", "note": "  Done in #445.  ", "extra": 1})
        ),
        Ok(Close {
            reason: CloseReason::Completed,
            of: None,
            note: Some("Done in #445.".to_owned()),
        })
    );
    // An empty note is none, and so is a null one.
    assert_eq!(
        ok(json!({"kind": "close", "reason": "not_planned", "note": "   ", "of": null})),
        Ok(Close {
            reason: CloseReason::NotPlanned,
            of: None,
            note: None,
        })
    );
    assert_eq!(
        ok(json!({"kind": "close", "reason": "duplicate", "of": 432})),
        Ok(Close {
            reason: CloseReason::Duplicate,
            of: Some(432),
            note: None,
        })
    );
    for (bad, why) in [
        (
            json!({"kind": "close"}),
            "Choose how it is closed: done, not planned or a duplicate.",
        ),
        (
            json!({"kind": "close", "reason": "wontfix"}),
            "Choose how it is closed: done, not planned or a duplicate.",
        ),
        (
            json!({"kind": "close", "reason": "duplicate"}),
            "Name the ticket it duplicates.",
        ),
        (
            json!({"kind": "close", "reason": "duplicate", "of": "#432"}),
            "Name the ticket it duplicates.",
        ),
        (
            json!({"kind": "close", "reason": "duplicate", "of": 0}),
            "Name the ticket it duplicates.",
        ),
        (
            json!({"kind": "close", "reason": "duplicate", "of": 446}),
            "#446 cannot duplicate itself.",
        ),
        (
            json!({"kind": "close", "reason": "completed", "of": 432}),
            "Only a duplicate names another ticket.",
        ),
        (
            json!({"kind": "close", "reason": "completed", "note": 5}),
            "A note is text.",
        ),
    ] {
        assert_eq!(ok(bad.clone()), Err(why.to_owned()), "{bad}");
    }
    let long = "x".repeat(decide::CLOSE_NOTE_CHARS);
    assert!(ok(json!({"reason": "completed", "note": long})).is_ok());
    assert_eq!(
        ok(json!({"reason": "completed", "note": format!("{long}x")})),
        Err("A note is at most 2000 characters.".to_owned())
    );
    // Characters are counted, not bytes.
    assert!(ok(json!({"reason": "completed", "note": "ä".repeat(2000)})).is_ok());
    assert_eq!(decide::close_words("completed", None), "done");
    assert_eq!(decide::close_words("not_planned", None), "not planned");
    assert_eq!(
        decide::close_words("duplicate", Some(432)),
        "a duplicate of #432"
    );
    assert_eq!(
        decide::close_said("#433 is closed as completed. Its pull request #512 stays open."),
        "#433 is closed as done. Its pull request #512 stays open."
    );
    assert_eq!(
        decide::close_said("#433 is closed as not planned."),
        "#433 is closed as not planned."
    );
    // The helper never offers a close: it is not among its presses.
    assert!(!decide::PRESS_KINDS.contains(&"close"));
}

fn skill(plugin: &str, label: &str, id: &str, text: &str) -> obeya::answers::Skill {
    obeya::answers::Skill {
        plugin: plugin.to_owned(),
        label: label.to_owned(),
        commit: format!("{plugin:a<40}"),
        id: id.to_owned(),
        chats: vec!["obeya".to_owned()],
        text: text.to_owned(),
        sha256: obeya::hex(&obeya::sha256(text.as_bytes())),
    }
}

#[test]
fn plugin_skills_are_one_section_per_plugin_in_order_within_the_cap() {
    let list = [
        skill("specs", "Spec interview", "grill", "Ask.\n"),
        skill("docs", "Docs", "find", "Find."),
        skill("specs", "Spec interview", "spec", "Write."),
    ];
    let s = decide::shaping(&list, decide::SKILL_BYTES);
    assert_eq!(
        s.section,
        format!(
            "\n## From the plugin Spec interview (specs at specsaaaaaaa)\n\n{0}\n\nAsk.\n\nWrite.\n\n## From the plugin Docs (docs at docsaaaaaaaa)\n\n{0}\n\nFind.\n",
            decide::FROM_A_PLUGIN
        )
    );
    assert_eq!(s.labels, ["Spec interview", "Docs"]);
    assert_eq!(s.skills[1], format!("docs@{:a<40}:find", "docs"));
    assert!(s.shaped());
    // The first skill that does not fit ends the list; none is cut.
    let s = decide::shaping(&list, 9);
    assert_eq!(s.skills.len(), 2);
    assert!(!s.section.contains("Write."));
    let s = decide::shaping(&list, 3);
    assert_eq!(s, decide::Shaping::default());
    assert!(!s.shaped());
    // Exactly at the cap still fits.
    assert_eq!(decide::shaping(&list[..1], 4).skills.len(), 1);
    assert_eq!(
        decide::shaping(&[], decide::SKILL_BYTES),
        decide::Shaping::default()
    );
}

#[test]
fn a_plugin_skills_answer_is_used_only_when_it_holds_together() {
    let good = || obeya::answers::Skills {
        api: 1,
        chat: "obeya".to_owned(),
        skills: vec![skill(
            "specs",
            "Spec interview",
            "grill",
            "## Ask\n\nOne at a time.\n",
        )],
    };
    assert!(decide::skills_hold(&good()));
    let broken: [fn(&mut obeya::answers::Skills); 9] = [
        |a| a.api = 2,
        |a| a.chat = "wizard".to_owned(),
        |a| a.skills[0].chats = vec!["wizard".to_owned()],
        |a| a.skills[0].sha256 = "0".repeat(64),
        |a| a.skills[0].sha256 = a.skills[0].sha256.to_uppercase(),
        |a| {
            a.skills[0].text = "Ask.\r\n".to_owned();
            a.skills[0].sha256 = obeya::hex(&obeya::sha256(b"Ask.\r\n"));
        },
        // A name that could start a heading of its own.
        |a| a.skills[0].label = "Spec\n## Your voice".to_owned(),
        |a| a.skills[0].plugin = " ".to_owned(),
        |a| a.skills[0].id = "grill\t".to_owned(),
    ];
    for (i, f) in broken.iter().enumerate() {
        let mut a = good();
        f(&mut a);
        assert!(!decide::skills_hold(&a), "case {i}");
    }
    let mut empty = good();
    empty.skills.clear();
    assert!(decide::skills_hold(&empty));
}
