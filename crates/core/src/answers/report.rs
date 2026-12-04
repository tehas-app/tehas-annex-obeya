use serde::Deserialize;

/// `GET /annex/obeya/f/<f>/report`: whether the person may file a debug
/// output in industry's one repository for it, and whether that is private.
/// What the person cannot see is private.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct ReportCan {
    pub can: bool,
    pub repo: String,
    pub private: bool,
}

/// `POST /annex/obeya/f/<f>/report`: the issue filed, as the person.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct Reported {
    pub url: String,
    pub number: u64,
    pub repo: String,
    pub private: bool,
}

// ------------------------------------------------- answers at the port
