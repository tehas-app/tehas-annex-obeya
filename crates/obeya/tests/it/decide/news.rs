//! The tests of decide's news: what a chat is told about its tickets, each
//! thing once.

use std::collections::BTreeSet;

use obeya::decide;
use serde_json::json;

use super::tickets::link;
use crate::common::tickets;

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

#[test]
fn a_ticket_ready_to_merge_says_so_and_where_to_try_it() {
    assert_eq!(
        decide::state::said("in_review", 431, "alice"),
        "#431 is ready to merge."
    );
    assert_eq!(decide::ready_said(431, None), "#431 is ready to merge.");
    assert_eq!(
        decide::ready_said(431, Some(&link("https://uat-512.acme.tehas/"))),
        "#431 is ready to merge. Try it: uat-512.acme.tehas"
    );
    for words in [
        decide::ready_said(431, Some(&link("https://uat-512.acme.tehas/"))),
        decide::state::said("in_review", 431, "alice"),
    ] {
        assert!(
            !words.contains("UAT") && !words.to_lowercase().contains("preview"),
            "{words}"
        );
    }
    assert!(decide::state::is_ready("in_review"));
    assert!(
        !decide::state::is_ready("not_ready")
            && !decide::state::is_ready("running")
            && !decide::state::is_ready("done")
    );
}

#[test]
fn a_preview_is_told_when_it_comes_up_on_a_ready_ticket() {
    let (mut before, _) = crate::common::tickets_in(&tickets(), &crate::common::places()).unwrap();
    let at = |list: &mut Vec<decide::tickets::Ticket>, n: u64| {
        list.iter_mut().position(|t| t.n == n).unwrap()
    };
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
