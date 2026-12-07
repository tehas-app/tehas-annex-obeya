//! The one file-kind table pins the answers of its reader: the kinds an
//! upload is kept as. Every answer here is, byte for byte, what the reader
//! answered before the table gathered the maps into one (OB-7C). None of
//! these tests may change with the table: they are the behaviour kept.
//! The page and live readers went with the pages.

use obeya::kinds::{JSON, KINDS, STREAM, TXT, upload_kind};

#[test]
fn the_uploads_answer_as_web_api_rs_answered() {
    assert_eq!(upload_kind("png"), Some("image/png"));
    assert_eq!(upload_kind("jpg"), Some("image/jpeg"));
    assert_eq!(upload_kind("jpeg"), Some("image/jpeg"));
    assert_eq!(upload_kind("gif"), Some("image/gif"));
    assert_eq!(upload_kind("webp"), Some("image/webp"));
    assert_eq!(upload_kind("pdf"), Some("application/pdf"));
    // An upload's plain text names no charset, as the old map answered.
    assert_eq!(upload_kind("txt"), Some("text/plain"));
    assert_eq!(upload_kind("md"), Some("text/plain"));
    assert_eq!(upload_kind("log"), Some("text/plain"));
    assert_eq!(upload_kind("csv"), Some("text/csv"));
    assert_eq!(upload_kind("json"), Some("application/json"));
    assert_eq!(upload_kind("js"), None);
    assert_eq!(upload_kind("css"), None);
    assert_eq!(upload_kind("html"), None);
    assert_eq!(upload_kind("woff2"), None);
    assert_eq!(upload_kind("svg"), None);
    assert_eq!(upload_kind("exe"), None);
    assert_eq!(upload_kind(""), None);
}

#[test]
fn the_server_answers_say_their_kinds() {
    assert_eq!(JSON, "application/json");
    assert_eq!(STREAM, "text/event-stream");
    assert_eq!(TXT, "text/plain; charset=utf-8");
}

#[test]
fn no_row_shadows_another() {
    // The reader takes the first row that matches, so one extension may
    // answer once only.
    for k in KINDS {
        for other in KINDS {
            if std::ptr::eq(k, other) {
                continue;
            }
            assert!(k.ext != other.ext, "{} answers twice", k.ext);
        }
    }
}
