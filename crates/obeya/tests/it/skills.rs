use std::collections::BTreeSet;

use obeya::skills::{
    self, Act, Chat, Fact, Facts, May, ORDER, Open, RetryOff, Shape, Skill, offers, retry_off,
    skills_for,
};

fn facts(pairs: &[(&str, &str)]) -> Facts {
    Facts::of(pairs).expect("the test's facts are facts")
}

fn loaded(pairs: &[(&str, &str)]) -> Vec<String> {
    let catalog = skills::catalog().expect("the skills parse");
    skills_for(Chat::Ticket, &facts(pairs), &catalog)
        .into_iter()
        .map(|s| s.id.clone())
        .collect()
}

/// A state, and the skills it loads, the first first.
type Case = (
    &'static [(&'static str, &'static str)],
    &'static [&'static str],
);

/// For every skill a state where it loads, and for the pairs the
/// specification names, both.
const LOADS: &[Case] = &[
    (&[("state", "running")], &["work-going-on"]),
    (&[("state", "planning")], &["work-going-on"]),
    (&[("state", "refreshing")], &["work-going-on"]),
    (
        &[
            ("state", "question"),
            ("question.for_me", "no"),
            ("question.kind", "open-points"),
        ],
        &["someone-elses-ticket", "planner-open-points"],
    ),
    // Work only on the host comes before the kind of stop.
    (
        &[
            ("state", "needs_person"),
            ("stop.kind", "base-red"),
            ("work.host_only", "yes"),
        ],
        &["work-only-on-host", "stopped-not-its-fault"],
    ),
    (
        &[("stop.kind", "checks"), ("pull.by_person", "yes")],
        &["person-already-on-it", "stopped-checks-failed"],
    ),
    (&[("line.can_start", "no")], &["nothing-starts-now"]),
    (&[("epic.frozen", "yes")], &["nothing-starts-now"]),
    (
        &[("stop.kind", "checks"), ("stop.repeat", "2")],
        &["stopped-again", "stopped-checks-failed"],
    ),
    (
        &[
            ("stop.kind", "no-cause"),
            ("stop.repeat", "1"),
            ("stop.others", "3"),
        ],
        &["stopped-again", "stopped-no-cause"],
    ),
    (
        &[("stop.kind", "refused-start")],
        &["stopped-not-its-fault"],
    ),
    (
        &[
            ("stop.kind", "review"),
            ("pull.open", "yes"),
            ("pull.clean", "yes"),
        ],
        &["stopped-pull-request-open"],
    ),
    // A reviewer's time limit is the pull request's skill, not out of time.
    (
        &[("stop.kind", "time"), ("stop.limit", "reviewer")],
        &["stopped-pull-request-open"],
    ),
    (
        &[
            ("stop.kind", "awaits-merge"),
            ("pull.open", "yes"),
            ("pull.clean", "yes"),
            ("pull.reviewed", "no"),
        ],
        &["finished-never-reviewed"],
    ),
    (
        &[("stop.kind", "awaits-merge"), ("pull.asked", "no")],
        &["finished-never-reviewed"],
    ),
    // A finished change that conflicts loads the conflict and not the wait.
    (
        &[
            ("stop.kind", "awaits-merge"),
            ("pull.open", "yes"),
            ("pull.clean", "no"),
            ("pull.reviewed", "yes"),
        ],
        &["finished-change-conflicts"],
    ),
    (
        &[
            ("stop.kind", "awaits-merge"),
            ("pull.open", "yes"),
            ("pull.clean", "yes"),
            ("pull.reviewed", "yes"),
            ("pull.asked", "yes"),
        ],
        &["stopped-waiting-for-merge"],
    ),
    (
        &[
            ("stop.kind", "checks"),
            ("stop.fault", "host"),
            ("stop.repeat", "1"),
        ],
        &["stopped-checks-failed"],
    ),
    (
        &[("stop.kind", "time"), ("stop.limit", "builder")],
        &["stopped-out-of-time"],
    ),
    (
        &[
            ("stop.kind", "ticket-code"),
            ("stop.reason", "premise"),
            ("text.changed_since_stop", "yes"),
        ],
        &["stopped-ticket-and-code"],
    ),
    (
        &[
            ("stop.kind", "ticket-code"),
            ("text.changed_since_stop", "no"),
        ],
        &["stopped-ticket-and-code", "text-unchanged-since-stop"],
    ),
    (&[("stop.kind", "no-cause")], &["stopped-no-cause"]),
    (&[("asks_forbidden", "yes")], &["not-for-a-run"]),
    (
        &[("approval.older_than_text", "yes")],
        &["approved-then-edited"],
    ),
    (&[("press.refused", "yes")], &["press-did-nothing"]),
    (&[("press.pending", "yes")], &["press-did-nothing"]),
    (
        &[("question.kind", "open-points"), ("question.for_me", "yes")],
        &["planner-open-points"],
    ),
    (
        &[("question.kind", "failed-turn")],
        &["planning-turn-failed"],
    ),
    (
        &[("question.kind", "duplicate")],
        &["planner-says-duplicate"],
    ),
    (
        &[
            ("hold", "yes"),
            ("hold.waits_on", "yes"),
            ("hold.waits_closed", "yes"),
        ],
        &["waits-for-another-ticket"],
    ),
    (&[("hold", "yes"), ("hold.waits_on", "no")], &["on-hold"]),
    (
        &[
            ("state", "not_ready"),
            ("hold", "no"),
            ("epic.frozen", "no"),
            ("line.can_start", "yes"),
            ("text.changed_since_stop", "yes"),
        ],
        &["ready-for-go-ahead"],
    ),
    (&[("kind", "finding")], &["finding-to-sort"]),
    (&[("kind", "epic")], &["epic-stands"]),
    // At most two, the most specific first.
    (
        &[
            ("state", "needs_person"),
            ("stop.kind", "checks"),
            ("stop.repeat", "3"),
            ("work.host_only", "yes"),
            ("press.refused", "yes"),
        ],
        &["work-only-on-host", "stopped-again"],
    ),
];

/// For every skill a near miss: a state close to its own where it does
/// not load.
const NEAR_MISSES: &[(&[(&str, &str)], &str)] = &[
    (&[("state", "queued")], "work-going-on"),
    (&[("question.for_me", "yes")], "someone-elses-ticket"),
    (&[("work.host_only", "no")], "work-only-on-host"),
    (
        &[("pull.by_person", "no"), ("pull.open", "yes")],
        "person-already-on-it",
    ),
    (
        &[("line.can_start", "yes"), ("epic.frozen", "no")],
        "nothing-starts-now",
    ),
    (
        &[("stop.repeat", "1"), ("stop.others", "1")],
        "stopped-again",
    ),
    (
        &[("stop.kind", "checks"), ("stop.fault", "host")],
        "stopped-not-its-fault",
    ),
    // A stop during review whose pull request is not known to exist.
    (&[("stop.kind", "review")], "stopped-pull-request-open"),
    (
        &[("stop.kind", "awaits-merge"), ("pull.open", "yes")],
        "stopped-pull-request-open",
    ),
    (
        &[
            ("stop.kind", "awaits-merge"),
            ("pull.reviewed", "yes"),
            ("pull.asked", "yes"),
        ],
        "finished-never-reviewed",
    ),
    // Never reviewed, but not finished.
    (
        &[("stop.kind", "review"), ("pull.reviewed", "no")],
        "finished-never-reviewed",
    ),
    (
        &[("pull.open", "yes"), ("pull.clean", "yes")],
        "finished-change-conflicts",
    ),
    (&[("pull.clean", "no")], "finished-change-conflicts"),
    // Finished, with nothing known of the pull request: not "nothing is wrong".
    (
        &[("stop.kind", "awaits-merge")],
        "stopped-waiting-for-merge",
    ),
    (
        &[("stop.kind", "review"), ("stop.fault", "change")],
        "stopped-checks-failed",
    ),
    (
        &[("stop.kind", "time"), ("stop.limit", "reviewer")],
        "stopped-out-of-time",
    ),
    (&[("stop.kind", "time")], "stopped-out-of-time"),
    (
        &[("stop.kind", "checks"), ("stop.reason", "vague")],
        "stopped-ticket-and-code",
    ),
    (&[("state", "needs_person")], "stopped-no-cause"),
    (&[("asks_forbidden", "no")], "not-for-a-run"),
    // Failed checks do not refuse the same text.
    (
        &[("stop.kind", "checks"), ("text.changed_since_stop", "no")],
        "text-unchanged-since-stop",
    ),
    (
        &[("approval.older_than_text", "no")],
        "approved-then-edited",
    ),
    (
        &[("press.refused", "no"), ("press.pending", "no")],
        "press-did-nothing",
    ),
    (&[("question.kind", "duplicate")], "planner-open-points"),
    (&[("question.kind", "open-points")], "planning-turn-failed"),
    (
        &[("question.kind", "failed-turn")],
        "planner-says-duplicate",
    ),
    (
        &[("hold", "yes"), ("hold.waits_on", "no")],
        "waits-for-another-ticket",
    ),
    (&[("hold", "yes"), ("hold.waits_on", "yes")], "on-hold"),
    // A hold whose kind is not known.
    (&[("hold", "yes")], "on-hold"),
    // Each thing that would refuse the go-ahead, and one that is unknown.
    (
        &[
            ("state", "not_ready"),
            ("hold", "yes"),
            ("epic.frozen", "no"),
            ("line.can_start", "yes"),
            ("text.changed_since_stop", "yes"),
        ],
        "ready-for-go-ahead",
    ),
    (
        &[
            ("state", "not_ready"),
            ("hold", "no"),
            ("epic.frozen", "no"),
            ("line.can_start", "yes"),
            ("text.changed_since_stop", "no"),
        ],
        "ready-for-go-ahead",
    ),
    (
        &[
            ("state", "not_ready"),
            ("hold", "no"),
            ("epic.frozen", "no"),
            ("line.can_start", "yes"),
        ],
        "ready-for-go-ahead",
    ),
    (
        &[
            ("state", "queued"),
            ("hold", "no"),
            ("epic.frozen", "no"),
            ("line.can_start", "yes"),
            ("text.changed_since_stop", "yes"),
        ],
        "ready-for-go-ahead",
    ),
    (&[("kind", "ticket")], "finding-to-sort"),
    (&[("kind", "ticket")], "epic-stands"),
];

fn wizard(pairs: &[(&str, &str)]) -> Vec<String> {
    let catalog = skills::catalog().expect("the skills parse");
    skills_for(Chat::Wizard, &facts(pairs), &catalog)
        .into_iter()
        .map(|s| s.id.clone())
        .collect()
}

const WIZARD_LOADS: &[Case] = &[
    (&[("opener", "needs-me")], &["what-needs-me"]),
    (
        &[("draft.matches", "yes"), ("draft.kind", "idea")],
        &["wizard-already-there"],
    ),
    (
        &[
            ("draft.matches", "yes"),
            ("draft.kind", "problem"),
            ("draft.large", "yes"),
        ],
        &["wizard-already-there", "wizard-problem-report"],
    ),
    (
        &[("draft.kind", "problem"), ("draft.matches", "no")],
        &["wizard-problem-report"],
    ),
    (
        &[("draft.kind", "idea"), ("draft.large", "yes")],
        &["wizard-one-or-epic"],
    ),
];

const WIZARD_NEAR_MISSES: &[(&[(&str, &str)], &str)] = &[
    (&[("draft.kind", "idea")], "what-needs-me"),
    (&[("draft.matches", "no")], "wizard-already-there"),
    (&[("draft.kind", "idea")], "wizard-problem-report"),
    (&[("draft.large", "no")], "wizard-one-or-epic"),
];

#[test]
fn the_catalog_parses_and_follows_the_one_order() {
    let catalog = skills::catalog().expect("the skills parse");
    let numbers: Vec<u32> = catalog.iter().map(|s| s.n).collect();
    assert_eq!(numbers, ORDER);
    for s in &catalog {
        assert_eq!(s.wizard, [17, 18, 19, 20].contains(&s.n), "{}", s.id);
        assert!(s.version >= 1, "{}", s.id);
        assert!(s.about.len() >= 40, "{}: says when to use it", s.id);
        assert!(!s.reads.is_empty(), "{}", s.id);
        // The product's style: no em dashes, no exclamation marks.
        for text in [&s.about, &s.instruction] {
            assert!(
                !text.contains('\u{2014}') && !text.contains('!'),
                "{}",
                s.id
            );
        }
    }
}

#[test]
fn every_state_in_the_samples_loads_its_skills() {
    for (pairs, want) in LOADS {
        assert_eq!(&loaded(pairs), want, "{pairs:?}");
    }
    for (pairs, want) in WIZARD_LOADS {
        assert_eq!(&wizard(pairs), want, "{pairs:?}");
    }
}

#[test]
fn every_skill_has_a_state_where_it_loads_and_a_near_miss() {
    let catalog = skills::catalog().expect("the skills parse");
    for s in &catalog {
        let loads = LOADS
            .iter()
            .chain(WIZARD_LOADS)
            .any(|(_, want)| want.contains(&s.id.as_str()));
        let misses = NEAR_MISSES
            .iter()
            .chain(WIZARD_NEAR_MISSES)
            .any(|(_, id)| *id == s.id);
        assert!(loads && misses, "{} needs both", s.id);
    }
    for (pairs, id) in NEAR_MISSES {
        assert!(catalog.iter().any(|s| s.id == *id), "{id} is a skill");
        assert!(!loaded(pairs).iter().any(|l| l == id), "{id} on {pairs:?}");
    }
    for (pairs, id) in WIZARD_NEAR_MISSES {
        assert!(catalog.iter().any(|s| s.id == *id), "{id} is a skill");
        assert!(!wizard(pairs).iter().any(|l| l == id), "{id} on {pairs:?}");
        // A wizard's skill never loads in a ticket's chat.
        assert!(loaded(pairs).is_empty(), "{pairs:?}");
    }
}

#[test]
fn nothing_known_loads_nothing_and_the_wizard_loads_no_ticket_skill() {
    let catalog = skills::catalog().expect("the skills parse");
    assert!(skills_for(Chat::Ticket, &Facts::default(), &catalog).is_empty());
    let running = facts(&[("state", "running")]);
    assert!(skills_for(Chat::Wizard, &running, &catalog).is_empty());
    assert_eq!(skills_for(Chat::Epic, &running, &catalog).len(), 1);
}

#[test]
fn a_fact_outside_the_list_is_no_fact() {
    assert!(Facts::of(&[("stop.mood", "yes")]).is_err());
    assert!(Facts::of(&[("stop.kind", "tired")]).is_err());
    assert!(Facts::of(&[("pull.open", "maybe")]).is_err());
    assert!(Facts::of(&[("stop.repeat", "twice")]).is_err());
    for fact in Fact::ALL {
        assert_eq!(Fact::of(fact.name()), Some(fact));
        if let Shape::Words(list) = fact.shape() {
            assert!(!list.is_empty(), "{}", fact.name());
        }
    }
}

fn skill(when: &str, may_offer: &str) -> Result<Skill, String> {
    Skill::parse(&format!(
        "---\nid: sample\nn: 99\nversion: 1\nabout: A sample.\nchat: ticket\n{when}\n\
         may_offer: {may_offer}\nreads: ticket\n---\nSay it plainly.\n"
    ))
}

#[test]
fn a_skill_file_that_is_wrong_does_not_parse() {
    assert!(skill("when: pull.open", "hold").is_ok());
    assert!(skill("when: stop.kind = review, pull.open", "open-pull-request").is_ok());
    assert!(skill("when: stop.repeat >= 2", "none").is_ok());
    for (when, may) in [
        ("", "hold"),
        ("when: pull.opened", "hold"),
        ("when: stop.kind = tired", "hold"),
        ("when: pull.open >= 2", "hold"),
        ("when: stop.repeat >= many", "hold"),
        // There is no "or".
        ("when: pull.open or hold", "hold"),
        ("when: pull.open", "approve"),
        ("when: pull.open\nwhy: because", "hold"),
    ] {
        assert!(skill(when, may).is_err(), "{when} / {may}");
    }
    let long = "x".repeat(skills::INSTRUCTION_BYTES + 1);
    let file = format!(
        "---\nid: sample\nn: 99\nversion: 1\nabout: A.\nchat: ticket\nwhen: hold\n\
         may_offer: any\nreads: ticket\n---\n{long}\n"
    );
    assert!(Skill::parse(&file).is_err());
    assert!(Skill::parse("id: sample\n").is_err());
}

#[test]
fn two_when_lines_are_two_ways_in_and_a_header_may_continue() {
    let s = Skill::parse(
        "---\nid: sample\nn: 99\nversion: 2\nabout: A sample\n  over two lines.\nchat: ticket\n\
         when: pull.open, pull.clean = no\nwhen: stop.repeat >= 2\nmay_offer: hold, open-close\n\
         reads: stop, pull\n---\nSay it plainly.\n",
    )
    .expect("it parses");
    assert_eq!(s.about, "A sample over two lines.");
    assert_eq!(s.reads, ["stop", "pull"]);
    assert_eq!(
        s.may_offer,
        May::Only(BTreeSet::from([Act::Hold]), BTreeSet::from([Open::Close]))
    );
    let applies = |pairs| s.applies(Chat::Ticket, &facts(pairs));
    assert!(applies(&[("pull.open", "yes"), ("pull.clean", "no")]));
    assert!(applies(&[("stop.repeat", "4")]));
    assert!(!applies(&[("pull.open", "yes")]));
    assert!(!applies(&[
        ("pull.open", "yes"),
        ("pull.clean", "yes"),
        ("stop.repeat", "1")
    ]));
}

#[test]
fn every_act_and_open_has_one_name_and_fixed_words() {
    let acts: BTreeSet<&str> = Act::ALL.iter().map(|a| a.word()).collect();
    let opens: BTreeSet<&str> = Open::ALL.iter().map(|o| o.word()).collect();
    assert_eq!(acts.len(), Act::ALL.len());
    assert_eq!(opens.len(), Open::ALL.len());
    assert!(acts.is_disjoint(&opens));
    for a in Act::ALL {
        assert_eq!(Act::of(a.word()), Some(a));
        // The answer shows the factory's option, and a move its release.
        assert_eq!(a.label().is_none(), matches!(a, Act::Answer | Act::Move));
    }
    assert_eq!(Act::Start.label(), Some("Approve"));
    assert_eq!(Act::Retry.label(), Some("Try again"));
    assert_eq!(Act::Top.label(), Some("Move to the front"));
    assert_eq!(Open::Close.label(), Some("Close the ticket..."));
    // The presses industry takes are acts by the same names.
    for kind in obeya::asks::PressKind::WORDS {
        assert!(Act::of(kind).is_some(), "{kind}");
    }
}

fn enabled(words: &[&str]) -> BTreeSet<Act> {
    words.iter().map(|w| Act::of(w).expect("an act")).collect()
}

#[test]
fn try_again_goes_where_it_would_destroy_work_or_cannot_help() {
    for (pairs, why) in [
        (&[("pull.open", "yes")][..], RetryOff::PullOpen),
        (&[("work.host_only", "yes")], RetryOff::HostOnly),
        (&[("stop.kind", "base-red")], RetryOff::BaseRed),
        (&[("line.can_start", "no")], RetryOff::LineStopped),
        (&[("stop.repeat", "2")], RetryOff::SameStopAgain),
        (
            &[
                ("stop.kind", "ticket-code"),
                ("text.changed_since_stop", "no"),
            ],
            RetryOff::TextUnchanged,
        ),
        // Work that would be lost is said before a cause that stands.
        (
            &[("stop.kind", "base-red"), ("work.host_only", "yes")],
            RetryOff::HostOnly,
        ),
    ] {
        let f = facts(pairs);
        assert_eq!(retry_off(&f), Some(why), "{pairs:?}");
        let o = offers(&enabled(&["retry", "hold"]), false, &f, &[]);
        assert_eq!(o.acts, enabled(&["hold"]));
        assert_eq!(o.retry_off, Some(why));
        assert!(!why.says().contains('!') && why.says().ends_with('.'));
    }
    // Where nothing is lost and the cause may have passed, it stays.
    for pairs in [
        &[
            ("stop.kind", "checks"),
            ("stop.fault", "host"),
            ("stop.repeat", "1"),
        ][..],
        &[("stop.kind", "checks"), ("text.changed_since_stop", "no")],
        &[
            ("stop.kind", "ticket-code"),
            ("text.changed_since_stop", "yes"),
        ],
        &[("pull.open", "no"), ("line.can_start", "yes")],
        // Unknown takes nothing out: industry's answer stands.
        &[],
    ] {
        let f = facts(pairs);
        let o = offers(&enabled(&["retry", "hold"]), false, &f, &[]);
        assert!(o.allows(Act::Retry) && o.retry_off.is_none(), "{pairs:?}");
    }
    // Industry's own no is not explained by Obeya.
    let o = offers(
        &enabled(&["hold"]),
        false,
        &facts(&[("pull.open", "yes")]),
        &[],
    );
    assert_eq!(o.retry_off, None);
}

#[test]
fn a_skill_narrows_and_never_widens() {
    let catalog = skills::catalog().expect("the skills parse");
    let by = |id: &str| catalog.iter().find(|s| s.id == id).expect("a skill");
    let all = enabled(&["start", "hold", "top", "retry", "plan", "add", "change"]);

    // Failed checks on the host: Try again, Hold and a point, and no more.
    let f = facts(&[("stop.kind", "checks"), ("stop.fault", "host")]);
    let o = offers(&all, true, &f, &[by("stopped-checks-failed")]);
    assert_eq!(o.acts, enabled(&["retry", "hold", "add"]));
    assert!(o.opens.is_empty());

    // What industry does not allow, no skill offers.
    let o = offers(
        &enabled(&["start"]),
        true,
        &f,
        &[by("stopped-checks-failed")],
    );
    assert!(o.acts.is_empty());

    // No skill can put Try again back.
    let f = facts(&[("stop.kind", "checks"), ("pull.open", "yes")]);
    let o = offers(&all, false, &f, &[by("stopped-checks-failed")]);
    assert!(!o.allows(Act::Retry));
    assert_eq!(o.retry_off, Some(RetryOff::PullOpen));

    // Two skills are taken together.
    let f = facts(&[("stop.kind", "base-red"), ("work.host_only", "yes")]);
    let two = [by("work-only-on-host"), by("stopped-not-its-fault")];
    assert_eq!(offers(&all, true, &f, &two).acts, enabled(&["hold"]));

    // "none acts" offers nothing, not even an open.
    let f = facts(&[("line.can_start", "no"), ("pull.open", "yes")]);
    let o = offers(&all, true, &f, &[by("nothing-starts-now")]);
    assert!(o.acts.is_empty() && o.opens.is_empty());

    // A skill that offers "the press that works" does not narrow.
    let f = facts(&[("press.refused", "yes")]);
    let o = offers(&all, true, &f, &[by("press-did-nothing")]);
    assert_eq!(o.acts, all);
}

#[test]
fn an_open_is_offered_when_its_target_exists() {
    let none = BTreeSet::new();
    let o = offers(&none, false, &Facts::default(), &[]);
    assert_eq!(o.opens, BTreeSet::from([Open::Wizard, Open::Ticket]));
    let f = facts(&[("pull.open", "yes"), ("preview", "yes")]);
    let o = offers(&none, true, &f, &[]);
    assert!(o.opens(Open::PullRequest) && o.opens(Open::Preview) && o.opens(Open::Close));
    let f = facts(&[("pull.open", "no"), ("preview", "no")]);
    let o = offers(&none, false, &f, &[]);
    assert!(!o.opens(Open::PullRequest) && !o.opens(Open::Preview) && !o.opens(Open::Close));
}

fn sample_view(name: &str) -> obeya::answers::View {
    let path = format!(
        "{}/tests/industry-samples/{name}",
        env!("CARGO_MANIFEST_DIR")
    );
    let doc: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(path).expect("the sample")).expect("JSON");
    obeya::answers::read(&doc["body"]).expect("a view")
}

#[test]
fn industrys_samples_load_what_todays_view_can_tell() {
    let catalog = skills::catalog().expect("the skills parse");
    let ids = |name: &str, is_epic: bool| -> Vec<String> {
        let facts = Facts::of_view(&sample_view(name), is_epic);
        skills_for(Chat::Ticket, &facts, &catalog)
            .into_iter()
            .map(|s| s.id.clone())
            .collect()
    };
    assert_eq!(ids("ticket.running.json", false), ["work-going-on"]);
    assert_eq!(
        ids("ticket.running.json", true),
        ["work-going-on", "epic-stands"]
    );
    // A stop's kind is industry's to send. Until it does, no skill for a
    // stop loads, and none is guessed from the state.
    assert!(ids("ticket.stopped.json", false).is_empty());
    assert!(ids("ticket.ready.json", false).is_empty());
    assert_eq!(ids("ticket.ready.json", true), ["epic-stands"]);

    let mut view = sample_view("ticket.stopped.json");
    let facts = Facts::of_view(&view, false);
    assert_eq!(facts, facts_of_stopped());
    // Nothing known takes Try again out.
    assert_eq!(retry_off(&facts), None);
    view.state.kind = "something new".into();
    assert_eq!(Facts::of_view(&view, false), Facts::default());
}

fn facts_of_stopped() -> Facts {
    facts(&[("state", "needs_person"), ("hold", "no")])
}
