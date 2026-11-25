//! The workspace's crates, as the release and the checks build them: a
//! virtual root that names every member, each member on the workspace's
//! lints and its serde_json (preserve_order, so stored JSON keeps its
//! order), and the program's binary in obeya alone.

use std::path::{Path, PathBuf};

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn read(path: &Path) -> String {
    std::fs::read_to_string(path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

/// The root's `members`, as written.
fn members() -> Vec<String> {
    let text = read(&root().join("Cargo.toml"));
    let line = text
        .lines()
        .find(|l| l.trim_start().starts_with("members"))
        .expect("the root names its members");
    let list = line
        .split_once('[')
        .and_then(|(_, r)| r.split_once(']'))
        .expect("one line")
        .0;
    list.split(',')
        .map(|m| m.trim().trim_matches('"').to_owned())
        .filter(|m| !m.is_empty())
        .collect()
}

/// The lines of a manifest's `[name]` table, up to the next table.
fn table<'a>(text: &'a str, name: &str) -> Vec<&'a str> {
    let head = format!("[{name}]");
    text.lines()
        .skip_while(|l| l.trim() != head)
        .skip(1)
        .take_while(|l| !l.trim_start().starts_with('['))
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
        .collect()
}

#[test]
fn the_root_is_virtual_and_lists_every_member() {
    let text = read(&root().join("Cargo.toml"));
    assert!(!text.contains("[package]"), "the root is a workspace only");
    assert!(
        !text.contains("default-members"),
        "every member builds by default"
    );
    let members = members();
    assert!(
        members.contains(&"crates/adapters".to_owned()),
        "{members:?}"
    );
    assert!(members.contains(&"crates/obeya".to_owned()), "{members:?}");
    assert!(members.contains(&"crates/core".to_owned()), "{members:?}");
    assert!(members.contains(&"crates/port".to_owned()), "{members:?}");
    assert!(members.contains(&"crates/store".to_owned()), "{members:?}");
    for m in &members {
        assert!(!m.contains('*'), "{m}: members are named, not globbed");
    }
    let mut dirs: Vec<String> = std::fs::read_dir(root().join("crates"))
        .unwrap()
        .filter_map(|e| e.ok())
        .filter(|e| e.path().join("Cargo.toml").is_file())
        .map(|e| format!("crates/{}", e.file_name().to_string_lossy()))
        .collect();
    dirs.sort();
    let mut listed = members.clone();
    listed.sort();
    assert_eq!(listed, dirs, "every crate under crates/ is a member");
}

#[test]
fn every_crate_takes_the_workspace_lints_and_serde_json() {
    for m in members() {
        let text = read(&root().join(&m).join("Cargo.toml"));
        assert_eq!(table(&text, "lints"), ["workspace = true"], "{m}");
        assert!(
            table(&text, "dependencies").contains(&"serde_json.workspace = true"),
            "{m}: serde_json.workspace = true"
        );
    }
}

#[test]
fn the_program_is_built_from_obeya_alone() {
    for m in members() {
        let text = read(&root().join(&m).join("Cargo.toml"));
        let bins = text.lines().filter(|l| l.trim() == "[[bin]]").count();
        if m == "crates/obeya" {
            assert_eq!(bins, 1, "{m}");
            assert!(text.contains("name = \"tehas-obeya\""), "{m}");
        } else {
            assert_eq!(bins, 0, "{m}: a library only");
            assert!(!text.contains("tehas-obeya\""), "{m}");
            assert!(
                !Path::new(&root().join(&m).join("src/main.rs")).exists(),
                "{m}"
            );
        }
    }
}
