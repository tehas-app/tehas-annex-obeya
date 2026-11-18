//! The page's files, put into the binary by `build.rs` from `assets/` and
//! `vendor/tehas/`, and the page shell built from `assets/obeya.html`.
//!
//! The shell is the same for every view; the server fills these in, each
//! escaped for HTML:
//!
//! - `{{factory}}`, `{{landing}}`, `{{version}}`, `{{attachments}}`: the
//!   values `<body>` carries as `data-obeya-*`.
//! - `{{importmap}}`: the one inline `<script type="importmap">`, mapping
//!   each script's plain path under `/assets/` to its hashed one, so modules
//!   import each other by relative path.
//! - `{{preloads}}`: a `modulepreload` link for each script.
//! - `{{styles}}`: the stylesheets in their order: the theme, the business
//!   rules, then `obeya.css`.
//! - `{{asset:NAME}}`: the path NAME is served at (hashed for scripts and
//!   styles).
//!
//! Without an `obeya.html` a plain shell stands in, which loads
//! `obeya-boot.js`.

/// One file the page may ask for.
pub struct Asset {
    /// Where it is served under `/assets/`.
    pub path: &'static str,
    /// The name with its hash, for scripts and styles.
    pub hashed: Option<&'static str>,
    pub kind: &'static str,
    pub bytes: &'static [u8],
}

include!(concat!(env!("OUT_DIR"), "/assets_gen.rs"));

const FALLBACK_SHELL: &str = "<!doctype html>
<html lang=\"en\">
<head>
<meta charset=\"utf-8\">
<meta name=\"viewport\" content=\"width=device-width, initial-scale=1\">
<title>Tehas obeya</title>
<link rel=\"icon\" href=\"{{asset:favicon.svg}}\">
{{styles}}
{{importmap}}
{{preloads}}
<script type=\"module\" src=\"{{asset:obeya-boot.js}}\"></script>
</head>
<body data-obeya-factory=\"{{factory}}\" data-obeya-landing=\"{{landing}}\" data-obeya-version=\"{{version}}\" data-obeya-attachments=\"{{attachments}}\">
<main id=\"obeya-main\"></main>
<footer class=\"foot slim\">tehas industry v{{version}}</footer>
</body>
</html>
";

/// A file by the path asked for under `/assets/`, and whether that path
/// was the hashed one, which never changes.
pub fn find(path: &str) -> Option<(&'static Asset, bool)> {
    FILES.iter().find_map(|a| {
        if a.hashed == Some(path) {
            Some((a, true))
        } else if a.path == path && a.path != "obeya.html" {
            Some((a, false))
        } else {
            None
        }
    })
}

/// The path a file is served at.
pub fn href(name: &str) -> String {
    match FILES.iter().find(|a| a.path == name) {
        Some(a) => format!("/assets/{}", a.hashed.unwrap_or(a.path)),
        None => format!("/assets/{name}"),
    }
}

fn scripts() -> impl Iterator<Item = &'static Asset> {
    FILES
        .iter()
        .filter(|a| a.kind.starts_with("text/javascript"))
}

/// The import map's JSON: each script's plain path to its hashed path. No
/// `<` in it, so it stays inside its script element.
pub fn import_map() -> String {
    let map: serde_json::Map<String, serde_json::Value> = scripts()
        .filter_map(|a| {
            Some((
                format!("/assets/{}", a.path),
                format!("/assets/{}", a.hashed?).into(),
            ))
        })
        .collect();
    serde_json::json!({ "imports": map })
        .to_string()
        .replace('<', "\\u003c")
}

/// The policy source that allows one inline script by its text.
pub fn hash_source(text: &str) -> String {
    use base64::Engine as _;
    format!(
        "'sha256-{}'",
        base64::engine::general_purpose::STANDARD.encode(crate::sha256(text.as_bytes()))
    )
}

/// The page shell for `factory`, and the hash source of its import map.
pub fn shell(factory: &str, landing: &str, version: &str, attachments: bool) -> (String, String) {
    let template = FILES
        .iter()
        .find(|a| a.path == "obeya.html")
        .and_then(|a| std::str::from_utf8(a.bytes).ok())
        .unwrap_or(FALLBACK_SHELL);
    let map = import_map();
    let preloads: String = scripts()
        .map(|a| {
            format!(
                "<link rel=\"modulepreload\" href=\"{}\">\n",
                crate::escape(&format!("/assets/{}", a.hashed.unwrap_or(a.path)))
            )
        })
        .collect();
    let styles: String = ["theme-beesknees26.css", "business.css", "obeya.css"]
        .iter()
        .filter(|n| FILES.iter().any(|a| a.path == **n))
        .map(|n| {
            format!(
                "<link rel=\"stylesheet\" href=\"{}\">\n",
                crate::escape(&href(n))
            )
        })
        .collect();
    let mut out = template
        .replace("{{factory}}", &crate::escape(factory))
        .replace("{{landing}}", &crate::escape(landing))
        .replace("{{version}}", &crate::escape(version))
        .replace(
            "{{attachments}}",
            if attachments { "true" } else { "false" },
        )
        .replace(
            "{{importmap}}",
            &format!("<script type=\"importmap\">{map}</script>"),
        )
        .replace("{{preloads}}", &preloads)
        .replace("{{styles}}", &styles);
    while let Some(start) = out.find("{{asset:") {
        let Some(len) = out[start..].find("}}") else {
            break;
        };
        let name = out[start + 8..start + len].to_owned();
        out.replace_range(start..start + len + 2, &crate::escape(&href(&name)));
    }
    let source = hash_source(&map);
    (out, source)
}
