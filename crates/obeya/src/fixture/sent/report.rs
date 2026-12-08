// The debug output as industry lets the person file it, and files it.

use serde::Serialize;

/// Whether the person may file a debug output, and where (D17).
#[derive(Serialize)]
pub struct SentMayReport {
    pub can: bool,
    pub repo: &'static str,
    pub private: bool,
}

/// A debug output filed as an issue.
#[derive(Serialize)]
pub struct SentReported {
    pub url: String,
    pub number: u64,
    pub repo: &'static str,
    pub private: bool,
}

/// The one repository a debug output is filed in, as industry names it.
pub const REPORT_REPO: &str = "tehas-app/tehas-annex-obeya";
