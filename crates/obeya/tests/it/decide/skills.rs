//! The tests of decide's skills: plugin skills in a turn (D14).

use obeya_core::decide;

fn skill(plugin: &str, label: &str, id: &str, text: &str) -> obeya_core::answers::Skill {
    obeya_core::answers::Skill {
        plugin: plugin.to_owned(),
        label: label.to_owned(),
        commit: format!("{plugin:a<40}"),
        id: id.to_owned(),
        chats: vec!["obeya".to_owned()],
        text: text.to_owned(),
        sha256: obeya_core::digest::hex(&obeya_core::digest::sha256(text.as_bytes())),
    }
}

#[test]
fn plugin_skills_are_one_section_per_plugin_in_order_within_the_cap() {
    let list = [
        skill("specs", "Spec interview", "grill", "Ask.\n"),
        skill("docs", "Docs", "find", "Find."),
        skill("specs", "Spec interview", "spec", "Write."),
    ];
    let s = decide::skills::shaping(&list, decide::skills::SKILL_BYTES);
    assert_eq!(
        s.section,
        format!(
            "\n## From the plugin Spec interview (specs at specsaaaaaaa)\n\n{0}\n\nAsk.\n\nWrite.\n\n## From the plugin Docs (docs at docsaaaaaaaa)\n\n{0}\n\nFind.\n",
            decide::skills::FROM_A_PLUGIN
        )
    );
    assert_eq!(s.labels, ["Spec interview", "Docs"]);
    assert_eq!(s.skills[1], format!("docs@{:a<40}:find", "docs"));
    assert!(s.shaped());
    // The first skill that does not fit ends the list; none is cut.
    let s = decide::skills::shaping(&list, 9);
    assert_eq!(s.skills.len(), 2);
    assert!(!s.section.contains("Write."));
    let s = decide::skills::shaping(&list, 3);
    assert_eq!(s, decide::skills::Shaping::default());
    assert!(!s.shaped());
    // Exactly at the cap still fits.
    assert_eq!(decide::skills::shaping(&list[..1], 4).skills.len(), 1);
    assert_eq!(
        decide::skills::shaping(&[], decide::skills::SKILL_BYTES),
        decide::skills::Shaping::default()
    );
}

#[test]
fn a_plugin_skills_answer_is_used_only_when_it_holds_together() {
    let good = || obeya_core::answers::Skills {
        api: 1,
        chat: "obeya".to_owned(),
        skills: vec![skill(
            "specs",
            "Spec interview",
            "grill",
            "## Ask\n\nOne at a time.\n",
        )],
    };
    assert!(decide::skills::skills_hold(&good()));
    let broken: [fn(&mut obeya_core::answers::Skills); 9] = [
        |a| a.api = 2,
        |a| a.chat = "wizard".to_owned(),
        |a| a.skills[0].chats = vec!["wizard".to_owned()],
        |a| a.skills[0].sha256 = "0".repeat(64),
        |a| a.skills[0].sha256 = a.skills[0].sha256.to_uppercase(),
        |a| {
            a.skills[0].text = "Ask.\r\n".to_owned();
            a.skills[0].sha256 = obeya_core::digest::hex(&obeya_core::digest::sha256(b"Ask.\r\n"));
        },
        // A name that could start a heading of its own.
        |a| a.skills[0].label = "Spec\n## Your voice".to_owned(),
        |a| a.skills[0].plugin = " ".to_owned(),
        |a| a.skills[0].id = "grill\t".to_owned(),
    ];
    for (i, f) in broken.iter().enumerate() {
        let mut a = good();
        f(&mut a);
        assert!(!decide::skills::skills_hold(&a), "case {i}");
    }
    let mut empty = good();
    empty.skills.clear();
    assert!(decide::skills::skills_hold(&empty));
}
