//! A chat's helper's name and its title.

/// Finnish flora, one word in the basic form, none a first name or a
/// surname, nothing poisonous or unpleasant to say. A stand-in until the
/// list is checked against the name registers by hand (spec, "Left open").
pub const FLORA: [&str; 15] = [
    "Puolukka",
    "Mustikka",
    "Juolukka",
    "Karpalo",
    "Lillukka",
    "Mesimarja",
    "Vadelma",
    "Horsma",
    "Apila",
    "Voikukka",
    "Kissankello",
    "Käenkaali",
    "Sananjalka",
    "Mesiangervo",
    "Harakankello",
];

/// The helper's name for chat `cid`: a pure function of the id, avoiding a
/// name already used by one of the person's chats while any is free.
pub fn helper_name(cid: &str, used: &[&str]) -> &'static str {
    let free: Vec<&'static str> = FLORA.into_iter().filter(|w| !used.contains(w)).collect();
    let from: &[&'static str] = if free.is_empty() { &FLORA } else { &free };
    let h = cid
        .chars()
        .fold(0u32, |h, c| h.wrapping_mul(31).wrapping_add(u32::from(c)));
    from[usize::try_from(h).unwrap_or(0) % from.len()]
}

/// A new chat's title from its first words.
pub fn title_from(text: &str) -> String {
    let one: String = text.split_whitespace().collect::<Vec<_>>().join(" ");
    if one.chars().count() > 40 {
        format!("{}...", one.chars().take(38).collect::<String>())
    } else {
        one
    }
}
