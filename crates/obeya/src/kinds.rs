/// The file kinds: which extension of an upload is kept as itself, and as
/// which content type. One table (R1), read by one: an upload is kept as
/// itself (`kind_of`, `web/api/files.rs`). Its answers are, byte for
/// byte, what that reader answered before OB-7C. The page and live
/// readers went with the pages, which were ripped out for the 2.0 alpha
/// line; the issue that retires the live stream beside them is 476.
pub struct Kind {
    /// The extension: a file name's part after the last dot, lowercase.
    pub ext: &'static str,
    /// The content type this row answers with.
    pub content: &'static str,
}

/// The content type of every JSON answer, said or refused, written and raw.
pub const JSON: &str = "application/json";
/// The content type of the live stream, in the header and in the read-back.
pub const STREAM: &str = "text/event-stream";
/// The content type the server's own plain answers carry: the health read
/// and an address that names nothing here.
pub const TXT: &str = "text/plain; charset=utf-8";

pub const KINDS: &[Kind] = &[
    Kind {
        ext: "png",
        content: "image/png",
    },
    Kind {
        ext: "json",
        content: JSON,
    },
    Kind {
        ext: "jpg",
        content: "image/jpeg",
    },
    Kind {
        ext: "jpeg",
        content: "image/jpeg",
    },
    Kind {
        ext: "gif",
        content: "image/gif",
    },
    Kind {
        ext: "webp",
        content: "image/webp",
    },
    Kind {
        ext: "pdf",
        content: "application/pdf",
    },
    // An upload's plain text names no charset, as it did before the one
    // table gathered the maps into one (an upload's bytes are served back
    // from their own record).
    Kind {
        ext: "txt",
        content: "text/plain",
    },
    Kind {
        ext: "md",
        content: "text/plain",
    },
    Kind {
        ext: "log",
        content: "text/plain",
    },
    Kind {
        ext: "csv",
        content: "text/csv",
    },
];

fn content(ext: &str) -> Option<&'static str> {
    KINDS.iter().find(|k| k.ext == ext).map(|k| k.content)
}

/// The kind an upload of `ext` is kept as, if it is kept as itself at all.
pub fn upload_kind(ext: &str) -> Option<&'static str> {
    content(ext)
}
