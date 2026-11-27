use serde::Deserialize;

/// Any refusal: industry's sentence, which says why.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct Refused {
    pub error: String,
}

/// N1 `POST /obeya/take`.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct Taken {
    pub session: String,
}

/// N1 `GET /obeya/who`.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct Me {
    pub login: String,
}

/// N1 `GET /obeya/who?factory=<f>`: what the person may do there.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct Standing {
    pub login: String,
    pub can_read: bool,
    pub can_file: bool,
    pub visibility: String,
    pub allowed: bool,
}

/// N1 `POST /obeya/signout`.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct SignedOut {
    pub signed_out: bool,
}

/// N2 `GET /obeya/serves`.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct Serves {
    pub factories: Vec<String>,
}
