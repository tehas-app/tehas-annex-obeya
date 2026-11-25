//! The program as industry starts it: fail closed before a port is bound.

use std::io::{BufRead as _, BufReader, Read as _};
use std::os::unix::fs::PermissionsExt as _;
use std::os::unix::process::ExitStatusExt as _;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, ExitStatus, Stdio};
use std::sync::mpsc::{self, RecvTimeoutError};
use std::time::{Duration, Instant};

use crate::common::{KEY, TestDir, good_config};
use crate::store::newer_store;

const BIN: &str = env!("CARGO_BIN_EXE_tehas-obeya");

fn run(args: &[&str], key: Option<&str>) -> (i32, String) {
    let mut cmd = Command::new(BIN);
    cmd.args(args).env_remove("INDUSTRY_OBEYA_KEY");
    if let Some(k) = key {
        cmd.env("INDUSTRY_OBEYA_KEY", k);
    }
    let out = cmd.output().unwrap();
    (
        out.status.code().unwrap_or(-1),
        String::from_utf8_lossy(&out.stderr).into_owned(),
    )
}

#[test]
fn bad_arguments_are_64() {
    assert_eq!(run(&[], None).0, 64);
    assert_eq!(run(&["start"], None).0, 64);
    assert_eq!(run(&["serve", "--config", "a"], None).0, 64);
    assert_eq!(
        run(
            &[
                "serve",
                "--config",
                "a",
                "--config",
                "b",
                "--state",
                "s",
                "--secrets",
                "x"
            ],
            None
        )
        .0,
        64
    );
    assert_eq!(
        run(
            &["serve", "--fixture", "--config", "a", "--state", "s"],
            None
        )
        .0,
        64
    );
    assert_eq!(run(&["serve", "--fixture"], None).0, 64);
    assert_eq!(
        run(
            &["serve", "--config", "", "--state", "s", "--secrets", "x"],
            None
        )
        .0,
        64
    );
}

/// The usage as it was a written-out constant, byte for byte: built now from
/// the names it states, it must still say the same.
const USAGE: &str = "usage: tehas-obeya serve --config FILE --state DIR --secrets DIR
       tehas-obeya serve --fixture --state DIR [--listen ADDR]
                         [--gateway URL --pool NAME --model ID --secrets DIR] [--live]
  serve   the Obeya pages, their API and the bridge fragment
          --config   its config.json, written by industry
          --state    where it keeps the people's chats, mode 0700
          --secrets  the secrets as files: INDUSTRY_GATEWAY_KEY_MILLWRIGHT
          --fixture  the sample world instead of industry, for the oracle
          --listen   where the fixture listens (default 0.0.0.0:8766)
          --gateway  with --fixture: the chats and helpers ask this model
                     gateway, in --pool, for --model, with the key in
                     --secrets, instead of the canned answers
          --live     with --fixture: each page file is read from its source
                     on every request, so a reload shows a change unbuilt
  Industry's key for Obeya is INDUSTRY_OBEYA_KEY in the environment, never
  on a command line.
exit: 0 done, 1 failed, 64 bad argument, 78 a setting or secret missing or wrong,
      or a store written by a newer Obeya
";

#[test]
fn help_is_64_with_the_same_usage() {
    for args in [&["--help"][..], &[], &["start"]] {
        assert_eq!(run(args, None), (64, USAGE.to_owned()), "{args:?}");
    }
}

#[test]
fn every_missing_setting_is_named_and_is_78() {
    let dir = TestDir::new();
    let cfg = dir.path().join("config.json");
    let mut v = good_config();
    v["obeya"]["pool"] = serde_json::json!("Main");
    std::fs::write(&cfg, v.to_string()).unwrap();
    let state = dir.path().join("state");
    let (code, err) = run(
        &[
            "serve",
            "--config",
            cfg.to_str().unwrap(),
            "--state",
            state.to_str().unwrap(),
            "--secrets",
            dir.path().to_str().unwrap(),
        ],
        Some("short"),
    );
    assert_eq!(code, 78, "{err}");
    let lines: Vec<&str> = err.lines().collect();
    assert!(
        lines.iter().all(|l| l.starts_with("tehas-obeya: ")),
        "{err}"
    );
    assert!(err.contains("obeya pool is not a name"));
    assert!(err.contains("INDUSTRY_GATEWAY_KEY_MILLWRIGHT"));
    assert!(err.contains("INDUSTRY_OBEYA_KEY is not one word"));
    assert!(!err.contains("short"));
    assert!(
        !state.exists(),
        "nothing is made before the settings are good"
    );
}

#[test]
fn a_secret_readable_by_others_is_refused_without_its_value() {
    let dir = TestDir::new();
    let cfg = dir.path().join("config.json");
    std::fs::write(&cfg, good_config().to_string()).unwrap();
    let key = dir.path().join("INDUSTRY_GATEWAY_KEY_MILLWRIGHT");
    std::fs::write(&key, "gateway-secret-value").unwrap();
    std::fs::set_permissions(&key, std::fs::Permissions::from_mode(0o644)).unwrap();
    let (code, err) = run(
        &[
            "serve",
            "--config",
            cfg.to_str().unwrap(),
            "--state",
            dir.path().join("s").to_str().unwrap(),
            "--secrets",
            dir.path().to_str().unwrap(),
        ],
        None,
    );
    assert_eq!(code, 78);
    assert!(err.contains("mode 600"));
    assert!(err.contains("INDUSTRY_OBEYA_KEY is not set"));
    assert!(!err.contains("gateway-secret-value"));
}

/// The names industry's install writes, held byte for byte: industry sets
/// the variable and the file by these names, and a key is never shorter.
#[test]
fn the_secrets_keep_industrys_names() {
    assert_eq!(obeya::secrets::OBEYA_KEY, "INDUSTRY_OBEYA_KEY");
    assert_eq!(
        obeya::secrets::GATEWAY_KEY_FILE,
        "INDUSTRY_GATEWAY_KEY_MILLWRIGHT"
    );
    assert_eq!(obeya::secrets::KEY_MIN, 32);
}

/// The scrub removes the Obeya key from a child's environment, even one set
/// on the command, and leaves what is not a key. (The inherited
/// `INDUSTRY_*KEY*` variables go too; the tests do not set the process's.)
#[test]
fn the_scrub_leaves_no_key_of_industrys() {
    let mut cmd = Command::new("env");
    cmd.env("INDUSTRY_OBEYA_KEY", "k")
        .env("INDUSTRY_VERSION", "v");
    let out = obeya::secrets::scrubbed(&mut cmd).output().unwrap();
    let env = String::from_utf8_lossy(&out.stdout);
    assert!(!env.contains("INDUSTRY_OBEYA_KEY="));
    assert!(env.contains("INDUSTRY_VERSION=v"));
}

/// The program's end, or a panic if it is still serving after a while: the
/// cases below stop before they serve a page.
fn ended(mut child: Child) -> (ExitStatus, String) {
    let started = Instant::now();
    let status = loop {
        if let Some(s) = child.try_wait().unwrap() {
            break s;
        }
        if started.elapsed() > Duration::from_secs(20) {
            let _ = child.kill();
            panic!("it served where it should have stopped");
        }
        std::thread::sleep(Duration::from_millis(20));
    };
    let mut err = String::new();
    child
        .stderr
        .take()
        .unwrap()
        .read_to_string(&mut err)
        .unwrap();
    (status, err)
}

/// `serve` as industry starts it, on settings that are good, with `state`
/// as its state, listening at `listen` or the good config's address. The
/// config takes no port 0, and the cases that keep it stop before they
/// bind.
fn serve_real(dir: &Path, state: &Path, listen: Option<&str>) -> Child {
    let cfg = dir.join("config.json");
    let mut v = good_config();
    if let Some(at) = listen {
        v["obeya"]["listen"] = serde_json::json!(at);
    }
    std::fs::write(&cfg, v.to_string()).unwrap();
    let key = dir.join("INDUSTRY_GATEWAY_KEY_MILLWRIGHT");
    std::fs::write(&key, "gateway-key").unwrap();
    std::fs::set_permissions(&key, std::fs::Permissions::from_mode(0o600)).unwrap();
    Command::new(BIN)
        .args(["serve", "--config"])
        .arg(&cfg)
        .arg("--state")
        .arg(state)
        .arg("--secrets")
        .arg(dir)
        .env("INDUSTRY_OBEYA_KEY", KEY)
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap()
}

/// `serve --fixture` on `state`, listening at `listen`.
fn serve_fixture(state: &Path, listen: &str) -> Child {
    Command::new(BIN)
        .args(["serve", "--fixture", "--state"])
        .arg(state)
        .args(["--listen", listen])
        .env_remove("INDUSTRY_OBEYA_KEY")
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap()
}

/// Exit 78 for a store a newer Obeya wrote, shared or a person's, from
/// `serve` and the fixture alike: a setting to fix, never a fault (the
/// contract's exit codes, `open_stores` in main.rs). The file is left as
/// it was.
#[test]
fn a_store_a_newer_obeya_wrote_is_78() {
    for shared in [true, false] {
        for real in [true, false] {
            let dir = TestDir::new();
            let state = dir.path().join("state");
            newer_store(&state, shared);
            let child = if real {
                serve_real(dir.path(), &state, None)
            } else {
                serve_fixture(&state, "127.0.0.1:0")
            };
            let (status, err) = ended(child);
            let case = format!("shared {shared}, serve {real}");
            assert_eq!(status.code(), Some(78), "{case}: {err}");
            assert!(err.contains("newer"), "{case}: {err}");
            assert!(
                err.lines().all(|l| l.starts_with("tehas-obeya: ")),
                "{case}: {err}"
            );
        }
    }
}

/// Exit 1 for a failure that is not a setting: a store that cannot be
/// opened, though no newer Obeya wrote it, and a listen address already
/// taken.
#[test]
fn a_failure_that_is_not_a_setting_is_1() {
    for real in [true, false] {
        let dir = TestDir::new();
        // A file where the state folder should be.
        let state = dir.path().join("state");
        std::fs::write(&state, "not a folder").unwrap();
        let child = if real {
            serve_real(dir.path(), &state, None)
        } else {
            serve_fixture(&state, "127.0.0.1:0")
        };
        let (status, err) = ended(child);
        assert_eq!(status.code(), Some(1), "serve {real}: {err}");
        assert!(!err.contains("newer"), "{err}");

        let dir = TestDir::new();
        let taken = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let at = taken.local_addr().unwrap().to_string();
        let state = dir.path().join("state");
        let child = if real {
            serve_real(dir.path(), &state, Some(&at))
        } else {
            serve_fixture(&state, &at)
        };
        let (status, err) = ended(child);
        assert_eq!(status.code(), Some(1), "serve {real}: {err}");
        assert!(err.contains(&at), "{err}");
        drop(taken);
    }
}

/// A child that is killed and waited for when the test leaves, so a
/// failed assert does not leave a fixture serving.
struct Killed(Child);

impl Drop for Killed {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

/// Exit 0 is "done", and a serve is never done by itself: it serves until
/// it is stopped, and a stop is the signal's, with no exit code (no signal
/// is handled, so `ExitCode::SUCCESS` after `serve` is not reached). A
/// graceful stop that exits 0 changes this test on purpose.
#[test]
fn a_serve_runs_until_it_is_stopped_and_the_stop_is_the_signals() {
    let dir = TestDir::new();
    let state: PathBuf = dir.path().join("state");
    let mut child = Killed(serve_fixture(&state, "127.0.0.1:0"));
    // A read blocks, so stderr is read on a thread and the deadline is
    // kept here, where a start that stalls still fails.
    let err = BufReader::new(child.0.stderr.take().unwrap());
    let (lines, said) = mpsc::channel();
    std::thread::spawn(move || {
        for line in err.lines() {
            let Ok(line) = line else { break };
            if lines.send(line).is_err() {
                break;
            }
        }
    });
    let deadline = Instant::now() + Duration::from_secs(20);
    loop {
        let left = deadline.saturating_duration_since(Instant::now());
        match said.recv_timeout(left) {
            Ok(line) if line.contains("the fixture serves http://") => break,
            Ok(_) => {}
            Err(RecvTimeoutError::Timeout) => panic!("the fixture did not start in 20 s"),
            Err(RecvTimeoutError::Disconnected) => panic!("the fixture ended before it served"),
        }
    }
    std::thread::sleep(Duration::from_millis(200));
    assert!(child.0.try_wait().unwrap().is_none(), "it ended by itself");
    let killed = Command::new("kill")
        .args(["-TERM", &child.0.id().to_string()])
        .status()
        .unwrap();
    assert!(killed.success());
    let status = child.0.wait().unwrap();
    assert_eq!(status.code(), None, "{status}");
    assert_eq!(status.signal(), Some(15), "{status}");
}
