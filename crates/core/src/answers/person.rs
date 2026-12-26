use serde::de::IgnoredAny;
use serde::{Deserialize, Deserializer};

/// N1 `POST /annex/obeya/take`.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct Taken {
    pub session: String,
}

/// N1 `GET /annex/obeya/who`.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct Me {
    pub login: String,
    #[serde(flatten)]
    pub said: AccountSaid,
}

/// The account whose session it is, as every yes of `who` names it since
/// `obeya` 2.2: its id at the code host, and that host. A name that is not
/// there is none, as in an older industry's answer. One that is no text is
/// kept as an empty one, so it is never taken for one that is not there.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
pub struct AccountSaid {
    #[serde(default, deserialize_with = "there")]
    pub account: Option<String>,
    #[serde(default, deserialize_with = "there")]
    pub code_host: Option<String>,
}

fn there<'de, D: Deserializer<'de>>(d: D) -> Result<Option<String>, D::Error> {
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum Name {
        Text(String),
        Odd(IgnoredAny),
    }
    Ok(Some(match Name::deserialize(d)? {
        Name::Text(name) => name,
        Name::Odd(_) => String::new(),
    }))
}

/// N1 `GET /annex/obeya/who?factory=<f>`: what the person may do there.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct Standing {
    pub login: String,
    pub can_read: bool,
    pub can_file: bool,
    pub visibility: String,
    pub allowed: bool,
}

/// N1 `POST /annex/obeya/signout`.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct SignedOut {
    pub signed_out: bool,
}
