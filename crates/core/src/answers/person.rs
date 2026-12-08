use serde::Deserialize;

/// N1 `POST /annex/obeya/take`.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct Taken {
    pub session: String,
}

/// N1 `GET /annex/obeya/who`.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct Me {
    pub login: String,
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
