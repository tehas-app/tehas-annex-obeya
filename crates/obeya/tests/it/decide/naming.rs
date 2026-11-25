//! The tests of decide's naming: a chat's helper's name and its title.

use obeya_core::decide;

#[test]
fn helper_names_are_a_pure_pick_avoiding_used_ones() {
    let a = decide::naming::helper_name("k7m2q9x4a", &[]);
    assert_eq!(a, decide::naming::helper_name("k7m2q9x4a", &[]));
    assert!(decide::naming::FLORA.contains(&a));
    let b = decide::naming::helper_name("k7m2q9x4a", &[a]);
    assert_ne!(a, b);
    let all: Vec<&str> = decide::naming::FLORA.to_vec();
    assert!(decide::naming::FLORA.contains(&decide::naming::helper_name("k7m2q9x4a", &all)));
    for name in decide::naming::FLORA {
        assert!(name.chars().next().unwrap().is_uppercase());
        assert!(!["Kanerva", "Lilja", "Ruusu", "Vuokko", "Kielo", "Suopursu"].contains(&name));
    }
}

#[test]
fn words() {
    assert_eq!(
        decide::naming::title_from("  A   search box  "),
        "A search box"
    );
    assert_eq!(
        decide::naming::title_from(&"x".repeat(50)).chars().count(),
        41
    );
}
