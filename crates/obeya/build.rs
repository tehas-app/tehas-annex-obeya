//! Puts the page's files into the binary: everything under `assets/` (but
//! tests and notes), and the vendored tehas files, which must all be there:
//! a build without them stops, so no binary ships without its look. The
//! tehas kit (`assets/kit`, a link to `vendor/tehas/host/fun/kit`) is served
//! under `/assets/kit/` at the paths the modules import it by. Styles get a
//! name with the hash of the bytes served, so a browser may keep them for
//! good. Scripts keep their names, revalidated: they import each other by
//! relative path, and the page has no import map (no inline script). The
//! theme is served with its font
//! paths under `/assets/fonts/`, and only the business rules
//! `assets/pages.rules` names, from tehas's `pages.css`, wrapped in the
//! `base` layer and served as `business.css`, so those bytes are written
//! here and hashed as served. It also lists the modules
//! `obeya-boot.js` reaches by static import, with the render module of each
//! island it defines (`<name>.js` beside `<name>.render.js`, which it loads
//! at once), the only ones the shell preloads; any other module loaded by
//! `import()` is fetched on first use.

use std::fmt::Write as _;
use std::fs;
use std::path::{Path, PathBuf};

use sha2::{Digest as _, Sha256};

// The one file-kind table, shared with the crate (R1): this script reads
// the page rows, the crate reads the live and upload rows. It is read at
// compile time here and there, so a row change rebuilds both.
include!("src/kinds.rs");

struct File {
    /// Where it is served under `/assets/`.
    path: String,
    hashed: Option<String>,
    kind: &'static str,
    source: PathBuf,
}

fn kind(name: &str) -> Option<&'static str> {
    let ext = name.rsplit_once('.').map(|(_, e)| e)?;
    page_kind(ext)
}

fn hashed(name: &str, bytes: &[u8]) -> String {
    let digest = Sha256::digest(bytes);
    let hex: String = digest.iter().take(4).map(|b| format!("{b:02x}")).collect();
    match name.rsplit_once('.') {
        Some((stem, ext)) => format!("{stem}.{hex}.{ext}"),
        None => format!("{name}.{hex}"),
    }
}

fn walk(root: &Path, dir: &Path, out: &mut Vec<File>) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    let mut entries: Vec<_> = entries.filter_map(Result::ok).collect();
    entries.sort_by_key(|e| e.file_name());
    for e in entries {
        let name = e.file_name().to_string_lossy().into_owned();
        let path = e.path();
        if name.starts_with('.') || name == "test" || name == "node_modules" {
            continue;
        }
        if path.is_dir() {
            walk(root, &path, out);
            continue;
        }
        if name.contains(".test.") || name.ends_with(".md") {
            continue;
        }
        let Some(k) = kind(&name) else { continue };
        let rel = path
            .strip_prefix(root)
            .unwrap_or(&path)
            .to_string_lossy()
            .replace('\\', "/");
        let bytes = fs::read(&path).unwrap_or_default();
        out.push(File {
            hashed: name.ends_with(".css").then(|| hashed(&rel, &bytes)),
            path: rel,
            kind: k,
            source: path,
        });
    }
}

/// The relative modules `src` imports statically: `import ... from "./x"`,
/// `export ... from "./x"` and `import "./x"`, never `import("./x")`.
/// Comments are left out first, so an example in one is not taken.
fn static_imports(src: &str) -> Vec<String> {
    let mut code = String::with_capacity(src.len());
    let mut rest = src;
    while let Some(i) = rest.find("/*") {
        code.push_str(&rest[..i]);
        rest = rest[i + 2..]
            .find("*/")
            .map_or("", |j| &rest[i + 2 + j + 2..]);
    }
    code.push_str(rest);
    let code: String = code
        .lines()
        .filter(|l| !l.trim_start().starts_with("//"))
        .collect::<Vec<_>>()
        .join("\n");
    let mut out = Vec::new();
    for lead in ["from \"./", "import \"./"] {
        for (i, _) in code.match_indices(lead) {
            let name = &code[i + lead.len()..];
            if let Some(end) = name.find('"') {
                out.push(name[..end].to_owned());
            }
        }
    }
    out
}

/// The relative modules `src` loads by `import("./x")`.
fn dynamic_imports(src: &str) -> Vec<String> {
    let lead = "import(\"./";
    src.match_indices(lead)
        .filter_map(|(i, _)| {
            let name = &src[i + lead.len()..];
            name.find('"').map(|end| name[..end].to_owned())
        })
        .collect()
}

/// `root` and every module it reaches by static import, sorted, each by its
/// path under `assets/`: an import is relative to the module that makes it.
/// An island's element file brings its render module, and what that imports.
fn first_view(assets: &Path, root: &str) -> Vec<String> {
    let mut seen: Vec<String> = Vec::new();
    let mut todo = vec![root.to_owned()];
    while let Some(name) = todo.pop() {
        if seen.contains(&name) {
            continue;
        }
        let src = fs::read_to_string(assets.join(&name))
            .unwrap_or_else(|_| panic!("assets/{name} is imported but not there"));
        let dir = name.rsplit_once('/').map_or("", |(d, _)| d);
        let mut next = static_imports(&src);
        let render = name.strip_suffix(".js").map(|s| format!("{s}.render.js"));
        if !name.ends_with(".render.js") && render.is_some_and(|r| assets.join(r).is_file()) {
            next.extend(
                dynamic_imports(&src)
                    .into_iter()
                    .filter(|i| i.ends_with(".render.js")),
            );
        }
        todo.extend(next.into_iter().map(|i| {
            if dir.is_empty() {
                i
            } else {
                format!("{dir}/{i}")
            }
        }));
        seen.push(name);
    }
    seen.sort();
    seen
}

/// The top-level rules of `css`, comments and at-rules left out, each from
/// its selector to its closing brace, as industry's web_kit::theme reads
/// the dashboard's stylesheet and test/pages.test.mjs counts it.
fn top_level_rules(css: &str) -> Vec<&str> {
    let bytes = css.as_bytes();
    let (mut rules, mut depth, mut start, mut at) = (Vec::new(), 0usize, None, false);
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i..].starts_with(b"/*") {
            i = css[i + 2..].find("*/").map_or_else(
                || panic!("pages.css: a comment that does not end"),
                |j| i + 2 + j + 2,
            );
            continue;
        }
        match bytes[i] {
            b'{' => {
                if depth == 0 {
                    at = css[start.unwrap_or(i)..i].trim_start().starts_with('@');
                }
                depth += 1;
            }
            b'}' => {
                depth = depth
                    .checked_sub(1)
                    .unwrap_or_else(|| panic!("pages.css: a brace that closes nothing"));
                if depth == 0
                    && let Some(from) = start.take()
                    && !at
                {
                    rules.push(&css[from..=i]);
                }
            }
            b';' if depth == 0 => start = None,
            b if depth == 0 && start.is_none() && !b.is_ascii_whitespace() => start = Some(i),
            _ => {}
        }
        i += 1;
    }
    rules
}

/// The rules `selectors` name, in the order `css` has them, one to a line,
/// wrapped in the base layer as they are served.
fn picked(css: &str, selectors: &[&str]) -> String {
    let mut found = vec![false; selectors.len()];
    let mut body = String::new();
    for rule in top_level_rules(css) {
        let head = rule[..rule.find('{').unwrap_or(0)]
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ");
        if let Some(k) = selectors.iter().position(|s| *s == head) {
            assert!(!found[k], "pages.css: {head}: two rules");
            found[k] = true;
            body.push_str(rule.trim());
            body.push('\n');
        }
    }
    let missing: Vec<&str> = selectors
        .iter()
        .zip(&found)
        .filter(|(_, f)| !**f)
        .map(|(s, _)| *s)
        .collect();
    assert!(
        missing.is_empty(),
        "pages.css has no rule for {}",
        missing.join(" | ")
    );
    format!("@layer theme, base, kit, page;\n@layer base {{\n{body}\n}}\n")
}

/// Stops the build: the vendored tehas files are pulled, never optional.
fn missing(what: &str) -> ! {
    panic!(
        "vendor/tehas: {what} is missing; run `scripts/tehas.py check`, \
         and `scripts/tehas.py pull <tag>` if it fails"
    )
}

fn vendored_text(vendor: &Path, name: &str) -> String {
    fs::read_to_string(vendor.join(name)).unwrap_or_else(|_| missing(name))
}

/// The files the kit's own MANIFEST names, so the list has one owner: a
/// `kit 1` line, then `file <sha256> <bytes> <path>` for each. A MANIFEST
/// that says anything else stops the build.
fn kit_files(manifest: &str) -> Vec<String> {
    let bad = |line: &str| -> ! {
        panic!(
            "vendor/tehas: host/fun/kit/MANIFEST has a line it cannot read: {line:?}; \
             run `scripts/tehas.py check`"
        )
    };
    let mut lines = manifest.lines();
    match lines.next() {
        Some("kit 1") => {}
        line => bad(line.unwrap_or_default()),
    }
    let mut names = Vec::new();
    for line in lines {
        let parts: Vec<&str> = line.split(' ').collect();
        let ["file", sha, bytes, name] = parts[..] else {
            bad(line)
        };
        let sha_ok = sha.len() == 64 && sha.bytes().all(|b| b.is_ascii_hexdigit());
        let bytes_ok = !bytes.is_empty() && bytes.bytes().all(|b| b.is_ascii_digit());
        // A path inside the kit: no empty, `.` or `..` part, so none from `/`.
        let name_ok = name
            .split('/')
            .all(|p| !p.is_empty() && p != "." && p != "..");
        if !(sha_ok && bytes_ok && name_ok) {
            bad(line);
        }
        names.push(name.to_owned());
    }
    if names.is_empty() {
        bad("");
    }
    names
}

fn main() {
    let dir = PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").unwrap_or_default());
    let out_dir = PathBuf::from(std::env::var("OUT_DIR").unwrap_or_default());
    let assets = dir.join("assets");
    let vendor = dir.join("../../vendor/tehas/host/fun");
    println!("cargo:rerun-if-changed=assets");
    println!("cargo:rerun-if-changed=../../vendor/tehas");
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=src/kinds.rs");
    // The table is shared with the crate, which reads the live and the
    // upload rows. A row either side needs must not go missing quietly:
    // the build stops here, where the table is read.
    // The rows' answers are pinned as values by tests/it/kinds.rs; here
    // the build asks only whether each row it needs is in the table, so a
    // row may not go missing quietly and no answer is restated twice.
    assert!(
        live_kind("js").is_some(),
        "the live js row went from the kind table"
    );
    assert!(
        live_kind("css").is_some(),
        "the live css row went from the kind table"
    );
    assert!(
        upload_kind("png").is_some(),
        "the upload png row went from the kind table"
    );
    assert!(
        upload_kind("txt").is_some(),
        "the upload txt row went from the kind table"
    );

    let mut files = Vec::new();
    walk(&assets, &assets, &mut files);
    for name in kit_files(&vendored_text(&vendor, "kit/MANIFEST")) {
        if !assets.join("kit").join(&name).is_file() {
            missing(&format!("host/fun/kit/{name}"));
        }
    }
    {
        // The licences of the library the pages carry, served beside it.
        let at = assets.join("kit/vendor/LICENSES");
        files.push(File {
            path: "kit/vendor/LICENSES".into(),
            hashed: None,
            kind: page_kind("txt").expect("the page txt row went from the kind table"),
            source: at,
        });
    }

    {
        let theme = vendored_text(&vendor, "theme-beesknees26.css");
        let served = theme.replace("url(\"/fun/", "url(\"/assets/fonts/");
        let at = out_dir.join("theme-beesknees26.css");
        let _ = fs::write(&at, &served);
        files.push(File {
            path: "theme-beesknees26.css".into(),
            hashed: Some(hashed("theme-beesknees26.css", served.as_bytes())),
            kind: page_kind("css").expect("the page css row went from the kind table"),
            source: at,
        });
    }
    {
        let pages = vendored_text(&vendor, "pages.css");
        let names = fs::read_to_string(assets.join("pages.rules"))
            .unwrap_or_else(|_| panic!("assets/pages.rules is missing"));
        let selectors: Vec<&str> = names
            .lines()
            .map(str::trim)
            .filter(|l| !l.is_empty() && !l.starts_with('#'))
            .collect();
        let served = picked(&pages, &selectors);
        let at = out_dir.join("business.css");
        let _ = fs::write(&at, &served);
        files.push(File {
            path: "business.css".into(),
            hashed: Some(hashed("business.css", served.as_bytes())),
            kind: page_kind("css").expect("the page css row went from the kind table"),
            source: at,
        });
    }
    for name in ["favicon.svg", "tehas-logotype.svg"] {
        let at = vendor.join(name);
        if !at.is_file() {
            missing(name);
        }
        if !files.iter().any(|f| f.path == name) {
            files.push(File {
                path: name.into(),
                hashed: None,
                kind: page_kind("svg").expect("the page svg row went from the kind table"),
                source: at,
            });
        }
    }
    {
        let entries = fs::read_dir(&vendor).unwrap_or_else(|_| missing("host/fun"));
        let mut names: Vec<String> = entries
            .filter_map(Result::ok)
            .map(|e| e.file_name().to_string_lossy().into_owned())
            .filter(|n| {
                (n.starts_with("IBMPlex") && n.ends_with(".woff2")) || n == "IBMPlex-OFL.txt"
            })
            .collect();
        names.sort();
        if !names.iter().any(|n| n.ends_with(".woff2"))
            || !names.iter().any(|n| n == "IBMPlex-OFL.txt")
        {
            missing("the IBM Plex fonts and their licence");
        }
        for name in names {
            files.push(File {
                path: format!("fonts/{name}"),
                hashed: None,
                kind: kind(&name).unwrap_or("application/octet-stream"),
                source: vendor.join(&name),
            });
        }
    }

    let mut code = String::from(
        "/// The page's files, as `build.rs` found them.\npub static FILES: &[Asset] = &[\n",
    );
    for f in &files {
        let source = f.source.canonicalize().unwrap_or_else(|_| f.source.clone());
        let _ = writeln!(
            code,
            "    Asset {{ path: {:?}, hashed: {:?}, kind: {:?}, bytes: include_bytes!({:?}), source: {:?} }},",
            f.path,
            f.hashed,
            f.kind,
            source.to_string_lossy(),
            source.to_string_lossy()
        );
    }
    code.push_str("];\n\n/// The modules the first view loads, `obeya-boot.js` and every module it\n/// imports statically.\npub static FIRST: &[&str] = &[\n");
    for name in first_view(&assets, "obeya-boot.js") {
        let _ = writeln!(code, "    {name:?},");
    }
    code.push_str("];\n");
    let _ = fs::write(out_dir.join("assets_gen.rs"), code);
}
