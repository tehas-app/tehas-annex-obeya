/// The file kinds: which extension is served as which content type, and
/// by whom. One table (R1), read by three: `build.rs` serves page assets
/// (it includes this file by `include!`), live mode serves a js or css
/// added since the build (`assets.rs`), and an upload is kept as itself
/// (`web/api.rs`). Each reader filters the one list by its flag, and its
/// answers are, byte for byte, what its reader answered before OB-7C.
pub struct Kind {
    /// The extension: a file name's part after the last dot, lowercase.
    pub ext: &'static str,
    /// The content type this row answers with.
    pub content: &'static str,
    /// Whether `build.rs` serves a file of this extension as a page asset.
    pub page: bool,
    /// Whether live mode serves a file of this extension added since the
    /// build, beside the built-in ones.
    pub live: bool,
    /// Whether an upload of this extension is kept as itself.
    pub upload: bool,
}

/// The content type the server's own answers carry: the shell, the board,
/// the dialogs. The one HTML the server writes, and the shell row of the
/// table, say the same bytes.
pub const HTML: &str = "text/html; charset=utf-8";
/// The content type of every JSON answer, said or refused, written and raw.
pub const JSON: &str = "application/json";
/// The content type of the live stream, in the header and in the read-back.
pub const STREAM: &str = "text/event-stream";
/// The content type the server's own short plain answers carry: not found,
/// health, the redirect's empty body. The txt row of the table, for a
/// page's text file, says the same bytes.
pub const PLAIN: &str = "text/plain; charset=utf-8";

pub const KINDS: &[Kind] = &[
    Kind {
        ext: "js",
        content: "text/javascript; charset=utf-8",
        page: true,
        live: true,
        upload: false,
    },
    Kind {
        ext: "mjs",
        content: "text/javascript; charset=utf-8",
        page: true,
        live: false,
        upload: false,
    },
    Kind {
        ext: "css",
        content: "text/css; charset=utf-8",
        page: true,
        live: true,
        upload: false,
    },
    Kind {
        ext: "html",
        content: HTML,
        page: true,
        live: false,
        upload: false,
    },
    Kind {
        ext: "svg",
        content: "image/svg+xml",
        page: true,
        live: false,
        upload: false,
    },
    Kind {
        ext: "woff2",
        content: "font/woff2",
        page: true,
        live: false,
        upload: false,
    },
    // A page's text file carries its charset; an upload's answer does
    // not, as it did before the one table (an upload's bytes are served
    // back from their own record).
    Kind {
        ext: "txt",
        content: PLAIN,
        page: true,
        live: false,
        upload: false,
    },
    Kind {
        ext: "png",
        content: "image/png",
        page: true,
        live: false,
        upload: true,
    },
    Kind {
        ext: "json",
        content: JSON,
        page: true,
        live: false,
        upload: true,
    },
    Kind {
        ext: "jpg",
        content: "image/jpeg",
        page: false,
        live: false,
        upload: true,
    },
    Kind {
        ext: "jpeg",
        content: "image/jpeg",
        page: false,
        live: false,
        upload: true,
    },
    Kind {
        ext: "gif",
        content: "image/gif",
        page: false,
        live: false,
        upload: true,
    },
    Kind {
        ext: "webp",
        content: "image/webp",
        page: false,
        live: false,
        upload: true,
    },
    Kind {
        ext: "pdf",
        content: "application/pdf",
        page: false,
        live: false,
        upload: true,
    },
    Kind {
        ext: "txt",
        content: "text/plain",
        page: false,
        live: false,
        upload: true,
    },
    Kind {
        ext: "md",
        content: "text/plain",
        page: false,
        live: false,
        upload: true,
    },
    Kind {
        ext: "log",
        content: "text/plain",
        page: false,
        live: false,
        upload: true,
    },
    Kind {
        ext: "csv",
        content: "text/csv",
        page: false,
        live: false,
        upload: true,
    },
];

fn content(ext: &str, wanted: fn(&Kind) -> bool) -> Option<&'static str> {
    KINDS
        .iter()
        .find(|k| k.ext == ext && wanted(k))
        .map(|k| k.content)
}

/// The kind a page asset of `ext` is served as. `build.rs` asks, and falls
/// back to `application/octet-stream` for the vendored files it must
/// still write.
pub fn page_kind(ext: &str) -> Option<&'static str> {
    content(ext, |k| k.page)
}

/// The kind live mode serves a file of `ext` as, if it serves it at all:
/// only the scripts and styles added since the build.
pub fn live_kind(ext: &str) -> Option<&'static str> {
    content(ext, |k| k.live)
}

/// The kind an upload of `ext` is kept as, if it is kept as itself at all.
pub fn upload_kind(ext: &str) -> Option<&'static str> {
    content(ext, |k| k.upload)
}

/// Whether a served kind is a script: the answer of the js and mjs page
/// rows, asked as a whole string, not a prefix. The shell's script scan
/// asks this.
pub fn is_script(kind: &str) -> bool {
    page_kind("js") == Some(kind) || page_kind("mjs") == Some(kind)
}

/// Whether a served kind is a stylesheet: the answer of the css page row,
/// asked as a whole string, not a prefix. The shell's style scan asks this.
pub fn is_style(kind: &str) -> bool {
    page_kind("css") == Some(kind)
}
