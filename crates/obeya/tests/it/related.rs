use obeya_core::related;

#[test]
fn slow_means_fast_and_load_too() {
    let r = related::expand("slow");
    assert!(r.contains(&"fast".to_owned()) && r.contains(&"load".to_owned()));
    assert!(!r.contains(&"slow".to_owned()));
}

#[test]
fn stems_take_one_ending() {
    assert_eq!(related::stem("loading"), "load");
    assert_eq!(related::stem("talossa"), "talo");
    assert_eq!(related::stem("bus"), "bus");
    assert!(related::expand("colours").contains(&"dark".to_owned()));
    assert!(related::expand("searching").contains(&"find".to_owned()));
}

#[test]
fn short_words_and_numbers_relate_to_nothing() {
    assert!(related::expand("ab").is_empty());
    assert!(related::expand("429").is_empty());
    assert!(related::expand("weather").is_empty());
}
