use serde::Deserialize;

/// `GET /annex/obeya/f/<f>/skills`: the plugin skills the factory's people
/// granted for Obeya's chat, in order. An empty list for a factory without
/// plugins.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct Skills {
    pub api: u64,
    pub chat: String,
    pub skills: Vec<Skill>,
}

impl Skills {
    /// The answer version this reads, and the only chat Obeya takes skills for.
    pub const API: u64 = 1;
    pub const CHAT: &str = "obeya";
}

/// One plugin skill: instruction text, named by its plugin and pin.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct Skill {
    pub plugin: String,
    pub label: String,
    pub commit: String,
    pub id: String,
    pub chats: Vec<String>,
    pub text: String,
    pub sha256: String,
}
