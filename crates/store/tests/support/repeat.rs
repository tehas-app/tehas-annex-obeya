//! Repeats a test program's own tests, so one `cargo test` can run them
//! many times, with each repeat in a process of its own. The store's unit
//! tests and Obeya's integration tests share this file.

use std::process::{Command, Stdio};

/// Runs this program again with `args`, once for each number in
/// `OBEYA_REPEAT` ("from-to"), one after another. Each one's output goes to
/// a new file, `OBEYA_REPEAT_LOGS/<number>.log`, with how it ended as its
/// last line. Every repeat runs, whatever the others do, and then the test
/// fails if any of them did. Without `OBEYA_REPEAT`, it does nothing.
pub fn repeat(args: &[&str]) {
    use std::io::Write as _;
    let Ok(range) = std::env::var("OBEYA_REPEAT") else {
        return;
    };
    let logs = std::env::var("OBEYA_REPEAT_LOGS").expect("OBEYA_REPEAT_LOGS names a folder");
    let (from, to) = range.split_once('-').expect("OBEYA_REPEAT is from-to");
    let number = |n: &str| n.parse::<u32>().expect("OBEYA_REPEAT has whole numbers");
    let program = std::env::current_exe().expect("this program is known");
    let mut failed = Vec::new();
    for k in number(from)..=number(to) {
        let path = std::path::Path::new(&logs).join(format!("{k:03}.log"));
        let mut log = std::fs::File::create_new(&path).expect("a new log is made");
        let same = || log.try_clone().expect("the log is shared");
        let ended = Command::new(&program)
            .args(args)
            .env_remove("OBEYA_REPEAT")
            .stdin(Stdio::null())
            .stdout(same())
            .stderr(same())
            .status()
            .expect("the repeat starts");
        writeln!(log, "repeat {k}: {ended}").expect("how it ended is kept");
        if !ended.success() {
            failed.push(k);
        }
    }
    assert!(failed.is_empty(), "these repeats failed: {failed:?}");
}
