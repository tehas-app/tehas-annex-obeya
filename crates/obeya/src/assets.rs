//! The page's files, put into the binary by `build.rs` from `assets/` and
//! `vendor/tehas/`, and the page shell built from `assets/obeya.html`.
//!
//! The shell is the same for every view; the server fills these in, each
//! escaped for HTML:
//!
//! - `{{factory}}`, `{{landing}}`, `{{version}}`, `{{attachments}}`: the
//!   values `<body>` carries as `data-obeya-*`.
//! - `{{css}}`: the stylesheets of the parts loaded later, as JSON from
//!   each name (`obeya-board`) to its hashed path, which `<body>` carries
//!   as `data-obeya-css`, so a part links the hashed file a browser keeps.
//! - `{{preloads}}`: a `modulepreload` link for each module of the first
//!   view ([`FIRST`]), never for one loaded later.
//! - `{{styles}}`: the stylesheets in their order: the theme, the business
//!   rules, then `obeya.css`.
//! - `{{asset:NAME}}`: the path NAME is served at (hashed for styles).
//!
//! There is no import map and no inline script: the policy is
//! `script-src 'self'`. Scripts are served by their plain names, revalidated,
//! so a module's relative imports, the tehas kit's among them, find the
//! files a browser fetched.
//!
//! Without an `obeya.html` a plain shell stands in, which loads
//! `obeya-boot.js`.

/// One file the page may ask for.
pub struct Asset {
    /// Where it is served under `/assets/`.
    pub path: &'static str,
    /// The name with its hash, for styles.
    pub hashed: Option<&'static str>,
    pub kind: &'static str,
    pub bytes: &'static [u8],
    /// The file the bytes were read from when the program was built.
    pub source: &'static str,
}

/// Live pages, for building them: the fixture reads each page file from
/// its source on every request, so a change to a script or a style shows
/// on a reload, with no new build. Never on in a real Obeya.
static LIVE: std::sync::OnceLock<()> = std::sync::OnceLock::new();

/// Turns live pages on, for the fixture's `--live`.
pub fn set_live() {
    let _ = LIVE.set(());
}

/// Whether the pages are read live from their sources.
pub(crate) fn live() -> bool {
    LIVE.get().is_some()
}

/// The bytes to serve for a file: as built, or as its source is now when
/// the pages are live. A source that cannot be read serves the built bytes.
pub(crate) fn bytes_now(a: &Asset) -> std::borrow::Cow<'static, [u8]> {
    read(a, live())
}

/// The bytes of `a`: as its source is now when `live`, else as built.
fn read(a: &Asset, live: bool) -> std::borrow::Cow<'static, [u8]> {
    if live && let Ok(b) = std::fs::read(a.source) {
        return std::borrow::Cow::Owned(b);
    }
    std::borrow::Cow::Borrowed(a.bytes)
}

/// With live pages, a script or style added since the build, read from the
/// page folder this program was built from: its bytes and its kind.
pub(crate) fn new_file(path: &str) -> Option<(Vec<u8>, &'static str)> {
    if !live()
        || path
            .split('/')
            .any(|p| p.is_empty() || p == "." || p == "..")
    {
        return None;
    }
    let kind = if path.ends_with(".js") {
        "text/javascript; charset=utf-8"
    } else if path.ends_with(".css") {
        "text/css; charset=utf-8"
    } else {
        return None;
    };
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("assets");
    std::fs::read(root.join(path)).ok().map(|b| (b, kind))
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
{{preloads}}
<script type=\"module\" src=\"{{asset:obeya-boot.js}}\"></script>
</head>
<body data-obeya-factory=\"{{factory}}\" data-obeya-landing=\"{{landing}}\" data-obeya-version=\"{{version}}\" data-obeya-attachments=\"{{attachments}}\" data-obeya-css=\"{{css}}\">
<main id=\"obeya-main\"></main>
<footer class=\"foot slim\">tehas industry v{{version}}</footer>
</body>
</html>
";

/// A file by the path asked for under `/assets/`, and whether that path
/// was the hashed one, which never changes.
pub(crate) fn find(path: &str) -> Option<(&'static Asset, bool)> {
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
fn href(name: &str) -> String {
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

/// The stylesheets the shell links, in their order.
const STYLES: [&str; 3] = ["theme-beesknees26.css", "business.css", "obeya.css"];

/// Each later part's stylesheet by name, to its hashed path, as JSON.
fn css_map() -> String {
    let map: serde_json::Map<String, serde_json::Value> = FILES
        .iter()
        .filter(|a| a.kind.starts_with("text/css") && !STYLES.contains(&a.path))
        .filter_map(|a| {
            Some((
                a.path.strip_suffix(".css")?.to_owned(),
                format!("/assets/{}", a.hashed?).into(),
            ))
        })
        .collect();
    serde_json::Value::Object(map).to_string()
}

/// The page shell for `factory`.
pub(crate) fn shell(factory: &str, landing: &str, version: &str, attachments: bool) -> String {
    fill(&template(live()), factory, landing, version, attachments)
}

/// The shell's template: `obeya.html` as built, or as its source is now
/// when `live`, so an edit to it shows on a reload as a script's does.
fn template(live: bool) -> String {
    FILES
        .iter()
        .find(|a| a.path == "obeya.html")
        .and_then(|a| String::from_utf8(read(a, live).into_owned()).ok())
        .unwrap_or_else(|| FALLBACK_SHELL.to_owned())
}

/// The shell from `template`, filled in for `factory`.
fn fill(template: &str, factory: &str, landing: &str, version: &str, attachments: bool) -> String {
    let preloads: String = scripts()
        .filter(|a| FIRST.contains(&a.path))
        .map(|a| {
            format!(
                "<link rel=\"modulepreload\" href=\"{}\">\n",
                crate::html::escape(&format!("/assets/{}", a.hashed.unwrap_or(a.path)))
            )
        })
        .collect();
    let styles: String = STYLES
        .iter()
        .filter(|n| FILES.iter().any(|a| a.path == **n))
        .map(|n| {
            format!(
                "<link rel=\"stylesheet\" href=\"{}\">\n",
                crate::html::escape(&href(n))
            )
        })
        .collect();
    let mut out = template
        .replace("{{factory}}", &crate::html::escape(factory))
        .replace("{{landing}}", &crate::html::escape(landing))
        .replace("{{version}}", &crate::html::escape(version))
        .replace(
            "{{attachments}}",
            if attachments { "true" } else { "false" },
        )
        .replace("{{css}}", &crate::html::escape(&css_map()))
        .replace("{{preloads}}", &preloads)
        .replace("{{styles}}", &styles);
    while let Some(start) = out.find("{{asset:") {
        let Some(len) = out[start..].find("}}") else {
            break;
        };
        let name = out[start + 8..start + len].to_owned();
        out.replace_range(start..start + len + 2, &crate::html::escape(&href(&name)));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_shell_preloads_only_the_first_view_and_maps_the_later_styles() {
        let html = shell("acme", "http://i.test", "1.0.0", false);
        let preloaded =
            |name: &str| html.contains(&format!("rel=\"modulepreload\" href=\"{}\"", href(name)));
        assert!(FIRST.contains(&"obeya-boot.js") && FIRST.contains(&"obeya-kit.js"));
        assert!(preloaded("obeya-boot.js") && preloaded("obeya-kit.js"));
        assert_eq!(href("obeya-boot.js"), "/assets/obeya-boot.js");
        assert!(!html.contains("importmap") && !html.contains("<script>"));
        // The first view's islands draw at once: their render modules and
        // the library are preloaded too, never a later part's.
        for now in [
            "obeya-chat.render.js",
            "obeya-composer.render.js",
            "obeya-side.render.js",
            "kit/vendor/solid.js",
            "kit/island.js",
        ] {
            assert!(FIRST.contains(&now) && preloaded(now), "{now}");
        }
        for later in [
            "obeya-acts.render.js",
            "obeya-board.js",
            "obeya-board.render.js",
            "obeya-draft.render.js",
            "obeya-ticket.js",
            "obeya-signin.js",
        ] {
            assert!(!FIRST.contains(&later), "{later}");
            assert!(!preloaded(later), "{later}");
        }
        let map: serde_json::Value = serde_json::from_str(&css_map()).unwrap();
        let board = map["obeya-board"].as_str().unwrap();
        assert_eq!(board, href("obeya-board.css"));
        assert!(board != "/assets/obeya-board.css");
        assert!(map.get("obeya").is_none() && map.get("business").is_none());
        assert!(html.contains(&format!(
            "data-obeya-css=\"{}\"",
            crate::html::escape(&css_map())
        )));
        assert!(matches!(
            find(board.trim_start_matches("/assets/")),
            Some((_, true))
        ));
    }

    #[test]
    fn live_pages_read_the_shell_and_the_files_from_their_sources() {
        let dir = std::env::temp_dir().join(format!("obeya-live-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("obeya.html");
        std::fs::write(&path, "<p>edited</p>").unwrap();
        let source: &'static str = Box::leak(path.to_string_lossy().into_owned().into_boxed_str());
        let a = Asset {
            path: "obeya.html",
            hashed: None,
            kind: "text/html; charset=utf-8",
            bytes: b"<p>built</p>",
            source,
        };
        assert_eq!(&*read(&a, false), b"<p>built</p>");
        assert_eq!(&*read(&a, true), b"<p>edited</p>");
        std::fs::remove_dir_all(&dir).unwrap();
        // A source that is gone serves the built bytes.
        assert_eq!(&*read(&a, true), b"<p>built</p>");
        // The shell's template is obeya.html: as built, or live from its
        // source, which is the file in assets/.
        let built = FILES.iter().find(|a| a.path == "obeya.html").unwrap();
        assert_eq!(template(false).as_bytes(), built.bytes);
        assert_eq!(
            template(true),
            std::fs::read_to_string(built.source).unwrap()
        );
        assert!(built.source.ends_with("assets/obeya.html"));
        // And the shell is filled in from the template it is given.
        assert_eq!(
            fill("<b>{{factory}}</b> v{{version}}", "a&b", "", "1.2.3", false),
            "<b>a&amp;b</b> v1.2.3"
        );
    }

    #[test]
    fn the_tehas_kit_is_served_by_the_paths_the_modules_import() {
        for name in [
            "kit/vendor/solid.js",
            "kit/island.js",
            "kit/feed.js",
            "kit/stream.js",
            "kit/press.js",
            "kit/request.js",
            "kit/state.js",
            "kit/parts.js",
            "kit/vendor/LICENSES",
        ] {
            let Some((a, hashed)) = find(name) else {
                panic!("{name} is not served")
            };
            assert!(!hashed && a.hashed.is_none(), "{name}");
        }
        assert!(find("kit/MANIFEST").is_none());
        // Types are for tsc only: no .d.ts reaches a browser.
        assert!(FILES.iter().all(|a| !a.path.ends_with(".d.ts")));
        assert!(find("kit/vendor/solid.d.ts").is_none() && find("obeya-types.d.ts").is_none());
        let solid = FILES
            .iter()
            .find(|a| a.path == "kit/vendor/solid.js")
            .unwrap();
        assert!(solid.bytes.starts_with(b"/*! The kit's Solid 2"));
    }

    #[test]
    fn business_css_is_only_the_picked_rules_in_the_base_layer() {
        let a = FILES.iter().find(|a| a.path == "business.css").unwrap();
        let text = std::str::from_utf8(a.bytes).unwrap();
        assert!(text.starts_with("@layer theme, base, kit, page;\n@layer base {\n"));
        assert!(text.contains("\n.topbar {") && text.contains("\n.foot {"));
        assert!(
            !text.contains("@media"),
            "rules inside an at-rule are not taken"
        );
        let whole = include_str!("../../../vendor/tehas/host/fun/pages.css");
        assert!(text.len() < whole.len());
    }
}
