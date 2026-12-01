//! The tests of decide's filing: a draft's shape and what filing it says (D11).

use obeya_core::asks::DraftKind;
use obeya_core::decide;
use obeya_core::decide::releases::Slot;

#[test]
fn names_are_listed_as_a_sentence_lists_them() {
    let n = |xs: &[&str]| xs.iter().map(|x| (*x).to_owned()).collect::<Vec<_>>();
    assert_eq!(decide::filing::listed(&n(&[])), "");
    assert_eq!(decide::filing::listed(&n(&["#450"])), "#450");
    assert_eq!(
        decide::filing::listed(&n(&["#450", "#452"])),
        "#450 and #452"
    );
    assert_eq!(
        decide::filing::listed(&n(&["#450", "#452", "#453"])),
        "#450, #452 and #453"
    );
}

#[test]
fn filing_says_what_was_filed_and_where_as_the_prototype() {
    let one = decide::filing::Filing {
        number: 442,
        subs: &[],
        epic: None,
    };
    assert_eq!(one.note("alice"), "@alice filed #442");
    assert_eq!(one.first(), 442);
    assert!(one.said().contains("The next step is a blueprint"));
    assert!(
        one.place(Some(Slot::Backlog), "0.11 Kirkas Kettu", None)
            .contains("in the backlog, **0.11 Kirkas Kettu**")
    );
    assert_eq!(
        one.place(Some(Slot::Current), "0.8 Hiljainen Hirvi", None),
        "It is in the current release, **0.8 Hiljainen Hirvi**, as a patch."
    );
    assert_eq!(
        one.place(Some(Slot::Next), "0.9 Ripeä Ilves", None),
        "It is in the next release, **0.9 Ripeä Ilves**."
    );
    assert!(
        one.place(Slot::of("live"), "0.8", None)
            .contains("could not be read")
    );
    assert!(
        one.place(Slot::of(""), "", None)
            .contains("could not be read")
    );

    let parent = decide::filing::Filing {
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
    let joined = decide::filing::Filing {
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
        joined.place(Some(Slot::Next), "0.11", Some("Search")),
        "They are part of epic **#405 Search**, in **0.11**. An epic ships as one."
    );

    // One sub-ticket joining an epic reads as one, as the prototype has it.
    let one = decide::filing::Filing {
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
        one.place(Some(Slot::Next), "0.11", Some("Search")),
        "It is part of epic **#405 Search**, in **0.11**. An epic ships as one."
    );

    let into = decide::filing::Filing {
        number: 446,
        subs: &[],
        epic: Some(415),
    };
    assert!(!into.joined());
    assert_eq!(into.note("alice"), "@alice filed #446");
    assert_eq!(
        into.place(Some(Slot::Next), "0.10", None),
        "It is part of epic **#415**, in **0.10**. An epic ships as one."
    );
}

#[test]
fn a_large_idea_is_an_epic_of_its_parts_and_a_small_one_one_ticket() {
    use decide::filing::Shape;
    let part = "## What\n\nThe box.\n\n## Done when\n\n- It finds a ticket by its title.";
    let bold = "**What:** the index.\n**Done when:** a search answers at once.";
    assert_eq!(
        decide::filing::draft_shape(DraftKind::Idea, &[]),
        Ok(Shape::One)
    );
    assert_eq!(
        decide::filing::draft_shape(DraftKind::Problem, &[]),
        Ok(Shape::One)
    );
    assert_eq!(
        decide::filing::draft_shape(
            DraftKind::Idea,
            &[("Box", part), ("Index", bold), ("Rank", part)]
        ),
        Ok(Shape::Epic(3))
    );
    // A problem is never split, and one part alone is the ticket itself.
    assert!(decide::filing::draft_shape(DraftKind::Problem, &[("A", part), ("B", part)]).is_err());
    assert!(decide::filing::draft_shape(DraftKind::Idea, &[("A", part)]).is_err());
    // Each part says what it is and when it is done.
    assert!(decide::filing::draft_shape(DraftKind::Idea, &[("A", part), ("B", "")]).is_err());
    assert!(
        decide::filing::draft_shape(DraftKind::Idea, &[("A", part), ("B", "## What\n\nIt.")])
            .is_err()
    );
    assert!(
        decide::filing::draft_shape(
            DraftKind::Idea,
            &[("A", part), ("B", "Whatever.\n\nDone whenever.")]
        )
        .is_err()
    );
    let many = vec![("A", part); decide::filing::SUBS_MAX + 1];
    assert!(decide::filing::draft_shape(DraftKind::Idea, &many).is_err());
    assert_eq!(
        decide::filing::draft_shape(DraftKind::Idea, &many[..decide::filing::SUBS_MAX]),
        Ok(Shape::Epic(decide::filing::SUBS_MAX))
    );
}
