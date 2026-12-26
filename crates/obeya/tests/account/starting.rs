//! What the program says of its store as it starts.

use std::process::Command;

use crate::world::World;

/// The program started on the store of `w`, at an address that is taken, so
/// that it ends once its store is open: what it said.
fn started(w: &World) -> String {
    let taken = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let at = taken.local_addr().unwrap().to_string();
    let out = Command::new(env!("CARGO_BIN_EXE_tehas-obeya"))
        .args(["serve", "--fixture", "--listen", &at, "--state"])
        .arg(w.state())
        .output()
        .unwrap();
    assert!(!out.status.success());
    String::from_utf8(out.stderr).unwrap()
}

/// Whoever keeps the machine sees in the log that a copy went, and by which
/// clock.
#[test]
fn a_start_says_what_it_did_with_the_copy() {
    let w = World::new();
    let copy = w.state().join("obeya.db.before-2");
    std::fs::write(&copy, b"a copy").unwrap();
    w.shared("INSERT INTO copied (at) VALUES (86400000000);");
    let said = started(&w);
    let line = "tehas-obeya: the copy obeya.db.before-2, made on 1972-09-27, is removed: \
                this machine's clock shows 20";
    assert_eq!(said.matches(line).count(), 1, "{said}");
    assert!(!copy.exists());
    assert!(!started(&w).contains("obeya.db.before-2"));
}
