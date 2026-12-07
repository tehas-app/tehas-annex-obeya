// The plugin skills (`/skills`) as the sample factory serves them.

use serde::Serialize;

use obeya_core::answers::Skills;

/// The plugin skills (`/skills`, D14).
#[derive(Serialize)]
pub struct SentSkills {
    pub api: u64,
    pub chat: &'static str,
    pub skills: Vec<SentSkill>,
}

#[derive(Serialize)]
pub struct SentSkill {
    pub plugin: &'static str,
    pub label: &'static str,
    pub commit: &'static str,
    pub id: &'static str,
    pub about: &'static str,
    pub chats: [&'static str; 1],
    pub text: &'static str,
    pub sha256: String,
}

/// The plugin skills the sample factory serves (D14): none, the sample
/// plugin, or an industry that cannot read them, which answers 503.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Plugins {
    #[default]
    None,
    Sample,
    Down,
}

/// The sample plugin's skills, as industry serves them: the prototype's
/// "Spec interview".
pub fn sample_skills() -> SentSkills {
    let skill = |id: &'static str, about: &'static str, text: &'static str| SentSkill {
        plugin: "specs",
        label: "Spec interview",
        commit: "0123456789abcdef0123456789abcdef01234567",
        id,
        about,
        chats: [Skills::CHAT],
        text,
        sha256: obeya_core::digest::hex(&obeya_core::digest::sha256(text.as_bytes())),
    };
    SentSkills {
        api: Skills::API,
        chat: Skills::CHAT,
        skills: vec![
            skill(
                "grill",
                "Interview the person until the ticket has no open decision",
                "## Interview until nothing is assumed\n\nAsk one question at a time, with your recommended answer first.\n",
            ),
            skill(
                "spec",
                "Write the agreed ticket as a specification",
                "## Write the ticket as a specification\n\nProblem, solution, who it is for, decisions, out of scope, acceptance criteria.\n",
            ),
        ],
    }
}

/// What the sample helper adds to a draft's words in a turn the sample
/// plugin shapes: a link, which the page shows as text.
pub const SHAPED_SAID: &str =
    " It is written as a specification, as [the spec guide](https://example.org/spec-guide) asks.";
