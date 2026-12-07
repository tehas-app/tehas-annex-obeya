// Who the person is, as industry answers: the session taken, the login,
// the sign-out and the standing on the factory.

use serde::Serialize;

#[derive(Serialize)]
pub struct SentSession {
    pub session: &'static str,
}

#[derive(Serialize)]
pub struct SentLogin {
    pub login: &'static str,
}

#[derive(Serialize)]
pub struct SentSignedOut {
    pub signed_out: bool,
}

#[derive(Serialize)]
pub struct SentAccess {
    pub login: &'static str,
    pub can_read: bool,
    pub can_file: bool,
    pub visibility: &'static str,
    pub allowed: bool,
}
