//! Puts the page's files into the binary: everything under `assets/` (but
//! tests and notes), and the vendored tehas files when `vendor/tehas` holds
//! them. Scripts and styles get a name with the hash of the bytes served,
//! so a browser may keep them for good. The theme is served with its font
//! paths under `/assets/fonts/`, and the business rules wrapped in the
//! `base` layer, so those bytes are written here and hashed as served.

use std::fmt::Write as _;
use std::fs;
use std::path::{Path, PathBuf};

use sha2::{Digest as _, Sha256};

struct File {
    /// Where it is served under `/assets/`.
    path: String,
    hashed: Option<String>,
    kind: &'static str,
    source: PathBuf,
}

fn kind(name: &str) -> Option<&'static str> {
    let ext = name.rsplit_once('.').map(|(_, e)| e)?;
    Some(match ext {
        "js" | "mjs" => "text/javascript; charset=utf-8",
        "css" => "text/css; charset=utf-8",
        "html" => "text/html; charset=utf-8",
        "svg" => "image/svg+xml",
        "woff2" => "font/woff2",
        "txt" => "text/plain; charset=utf-8",
        "png" => "image/png",
        "json" => "application/json",
        _ => return None,
    })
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
        let script_or_style =
            name.ends_with(".js") || name.ends_with(".mjs") || name.ends_with(".css");
        out.push(File {
            hashed: script_or_style.then(|| hashed(&rel, &bytes)),
            path: rel,
            kind: k,
            source: path,
        });
    }
}

fn main() {
    let dir = PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").unwrap_or_default());
    let out_dir = PathBuf::from(std::env::var("OUT_DIR").unwrap_or_default());
    let assets = dir.join("assets");
    let vendor = dir.join("../../vendor/tehas/host/fun");
    println!("cargo:rerun-if-changed=assets");
    println!("cargo:rerun-if-changed=../../vendor/tehas");
    println!("cargo:rerun-if-changed=build.rs");

    let mut files = Vec::new();
    walk(&assets, &assets, &mut files);

    if let Ok(theme) = fs::read_to_string(vendor.join("theme-beesknees26.css")) {
        let served = theme.replace("url(\"/fun/", "url(\"/assets/fonts/");
        let at = out_dir.join("theme-beesknees26.css");
        let _ = fs::write(&at, &served);
        files.push(File {
            path: "theme-beesknees26.css".into(),
            hashed: Some(hashed("theme-beesknees26.css", served.as_bytes())),
            kind: "text/css; charset=utf-8",
            source: at,
        });
    }
    if let Ok(business) = fs::read_to_string(vendor.join("business.css")) {
        let served = format!("@layer theme, base, kit, page;\n@layer base {{\n{business}\n}}\n");
        let at = out_dir.join("business.css");
        let _ = fs::write(&at, &served);
        files.push(File {
            path: "business.css".into(),
            hashed: Some(hashed("business.css", served.as_bytes())),
            kind: "text/css; charset=utf-8",
            source: at,
        });
    }
    for name in ["favicon.svg", "tehas-logotype.svg"] {
        let at = vendor.join(name);
        if at.is_file() && !files.iter().any(|f| f.path == name) {
            files.push(File {
                path: name.into(),
                hashed: None,
                kind: "image/svg+xml",
                source: at,
            });
        }
    }
    if let Ok(entries) = fs::read_dir(&vendor) {
        let mut names: Vec<String> = entries
            .filter_map(Result::ok)
            .map(|e| e.file_name().to_string_lossy().into_owned())
            .filter(|n| {
                (n.starts_with("IBMPlex") && n.ends_with(".woff2")) || n == "IBMPlex-OFL.txt"
            })
            .collect();
        names.sort();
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
            "    Asset {{ path: {:?}, hashed: {:?}, kind: {:?}, bytes: include_bytes!({:?}) }},",
            f.path,
            f.hashed,
            f.kind,
            source.to_string_lossy()
        );
    }
    code.push_str("];\n");
    let _ = fs::write(out_dir.join("assets_gen.rs"), code);
}
