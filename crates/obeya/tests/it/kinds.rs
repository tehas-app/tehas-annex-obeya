//! The one file-kind table pins the answers of its three readers: the
//! kinds `build.rs` serves page assets as, the kinds live mode serves an
//! added script or style as, and the kinds an upload is kept as. Every
//! answer here is, byte for byte, what the reader answered before the
//! table gathered the three maps into one (OB-7C). None of these tests
//! may change with the table: they are the behaviour the lane kept.

use obeya::kinds::{live_kind, page_kind, upload_kind};

#[test]
fn the_page_assets_answer_as_build_rs_answered() {
    assert_eq!(page_kind("js"), Some("text/javascript; charset=utf-8"));
    assert_eq!(page_kind("mjs"), Some("text/javascript; charset=utf-8"));
    assert_eq!(page_kind("css"), Some("text/css; charset=utf-8"));
    assert_eq!(page_kind("html"), Some("text/html; charset=utf-8"));
    assert_eq!(page_kind("svg"), Some("image/svg+xml"));
    assert_eq!(page_kind("woff2"), Some("font/woff2"));
    assert_eq!(page_kind("txt"), Some("text/plain; charset=utf-8"));
    assert_eq!(page_kind("png"), Some("image/png"));
    assert_eq!(page_kind("json"), Some("application/json"));
    assert_eq!(page_kind("jpg"), None);
    assert_eq!(page_kind("md"), None);
    assert_eq!(page_kind("JS"), None);
    assert_eq!(page_kind(""), None);
}

#[test]
fn the_plain_answer_says_the_same_bytes_as_the_txt_row() {
    assert_eq!(obeya::kinds::PLAIN, "text/plain; charset=utf-8");
    assert_eq!(page_kind("txt"), Some(obeya::kinds::PLAIN));
}

#[test]
fn the_shell_asks_the_table_which_kinds_are_scripts_and_styles() {
    assert!(obeya::kinds::is_script("text/javascript; charset=utf-8"));
    assert!(!obeya::kinds::is_script("text/css; charset=utf-8"));
    assert!(!obeya::kinds::is_script("text/plain; charset=utf-8"));
    assert!(!obeya::kinds::is_script(""));
    assert!(obeya::kinds::is_style("text/css; charset=utf-8"));
    assert!(!obeya::kinds::is_style("text/javascript; charset=utf-8"));
    // A prefix is not an answer of the table: the shell matches whole.
    assert!(!obeya::kinds::is_style("text/css"));
}

#[test]
fn the_live_reads_answer_as_assets_rs_answered() {
    assert_eq!(live_kind("js"), Some("text/javascript; charset=utf-8"));
    assert_eq!(live_kind("css"), Some("text/css; charset=utf-8"));
    assert_eq!(live_kind("html"), None);
    assert_eq!(live_kind("mjs"), None);
    assert_eq!(live_kind("png"), None);
    assert_eq!(live_kind("txt"), None);
    assert_eq!(live_kind(""), None);
}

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
fn no_row_shadows_another_under_one_reader() {
    // The readers take the first row that matches, so one extension may
    // answer once per reader only.
    for k in obeya::kinds::KINDS {
        for other in obeya::kinds::KINDS {
            if std::ptr::eq(k, other) || k.ext != other.ext {
                continue;
            }
            for flag in [
                k.page && other.page,
                k.live && other.live,
                k.upload && other.upload,
            ] {
                assert!(!flag, "{} answers twice under one reader", k.ext);
            }
        }
    }
}
