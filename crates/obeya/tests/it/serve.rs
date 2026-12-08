//! The program as industry starts it: fail closed before a port is bound.

use std::io::{BufRead as _, BufReader, Read as _, Write as _};
use std::net::TcpStream;
use std::os::unix::fs::{OpenOptionsExt as _, PermissionsExt as _};
use std::os::unix::process::ExitStatusExt as _;
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStderr, Command, ExitStatus, Stdio};
use std::sync::mpsc::{self, RecvTimeoutError};
use std::time::{Duration, Instant};

use crate::common::{KEY, TestDir, good_config};
use crate::store::{newer_store, toured_rows, write_locked};
use obeya_store::SqliteStore;

const BIN: &str = env!("CARGO_BIN_EXE_tehas-obeya");

fn run(args: &[&str], key: Option<&str>) -> (i32, String) {
    let mut cmd = Command::new(BIN);
    cmd.args(args).env_remove("INDUSTRY_ANNEX_OBEYA_KEY");
    if let Some(k) = key {
        cmd.env("INDUSTRY_ANNEX_OBEYA_KEY", k);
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
                         [--gateway URL --pool NAME --model ID --secrets DIR]
       tehas-obeya requires --json
  serve   the Obeya API and the bridge fragment
          --config   its config.json, written by industry
          --state    where it keeps the people's chats, mode 0700
          --secrets  the secrets as files: INDUSTRY_GATEWAY_KEY_MILLWRIGHT
          --fixture  the sample world instead of industry, for tests
          --listen   where the fixture listens (default 127.0.0.1:8766)
          --gateway  with --fixture: the chats and helpers ask this model
                     gateway, in --pool, for --model, with the key in
                     --secrets, instead of the canned answers
  requires --json
          the industry API versions this Obeya needs and serves, as one
          JSON line: what its release's requires asset holds
  Industry's key for Obeya is INDUSTRY_ANNEX_OBEYA_KEY in the environment, never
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

/// What `requires --json` prints, byte for byte.
const DECLARATION: &str =
    "{\"requires\":1,\"apis\":{\"gateway\":\"2.0\",\"obeya\":\"2.0\"},\"serves\":{}}\n";

/// `requires --json` prints the declaration, one line and its newline, and
/// exits 0. It reads no config, secret or environment: with none of them,
/// and with a working folder that holds nothing, it says the same bytes.
#[test]
fn requires_json_prints_the_declaration_and_is_0() {
    let dir = TestDir::new();
    let out = Command::new(BIN)
        .args(["requires", "--json"])
        .env_clear()
        .current_dir(dir.path())
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(0), "{out:?}");
    assert_eq!(String::from_utf8(out.stdout).unwrap(), DECLARATION);
    assert!(
        out.stderr.is_empty(),
        "{:?}",
        String::from_utf8_lossy(&out.stderr)
    );
}

/// Not even the runtime's settings reach `requires --json`: it is answered
/// before any runtime is built, so a thread count that is no number, which
/// would stop a runtime from starting, changes nothing it says.
#[test]
fn requires_json_starts_no_runtime() {
    let out = Command::new(BIN)
        .args(["requires", "--json"])
        .env("TOKIO_WORKER_THREADS", "abc")
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(0), "{out:?}");
    assert_eq!(String::from_utf8(out.stdout).unwrap(), DECLARATION);
    assert!(
        out.stderr.is_empty(),
        "{:?}",
        String::from_utf8_lossy(&out.stderr)
    );
}

/// Any other form of `requires` is a bad argument: 64 with the usage, and
/// nothing on stdout.
#[test]
fn requires_in_any_other_form_is_64_with_the_usage() {
    for args in [
        &["requires"][..],
        &["requires", "--json", "--json"],
        &["requires", "--json", "x"],
        &["requires", "json"],
        &["requires", "--JSON"],
        &["requires", "--json="],
        &["requires", ""],
        &["--json", "requires"],
        &["serve", "requires", "--json"],
    ] {
        let out = Command::new(BIN).args(args).output().unwrap();
        assert_eq!(out.status.code(), Some(64), "{args:?}");
        assert!(out.stdout.is_empty(), "{args:?}");
        assert_eq!(String::from_utf8_lossy(&out.stderr), USAGE, "{args:?}");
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
    assert!(err.contains("INDUSTRY_ANNEX_OBEYA_KEY is not one word"));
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
    assert!(err.contains("INDUSTRY_ANNEX_OBEYA_KEY is not set"));
    assert!(!err.contains("gateway-secret-value"));
}

/// The names industry's install writes, held byte for byte: industry sets
/// the variable and the file by these names, and a key is never shorter.
#[test]
fn the_secrets_keep_industrys_names() {
    assert_eq!(obeya::secrets::OBEYA_KEY, "INDUSTRY_ANNEX_OBEYA_KEY");
    assert_eq!(
        obeya::secrets::GATEWAY_KEY_FILE,
        "INDUSTRY_GATEWAY_KEY_MILLWRIGHT"
    );
    assert_eq!(obeya::secrets::KEY_MIN, 32);
}

/// Industry 2.0's variable for the key is read nowhere: set alone, with a
/// key that would do, Obeya stops on the annex key's variable, and the
/// sentence names it and not 2.0's.
#[test]
fn the_20_key_variable_alone_is_no_key() {
    let dir = TestDir::new();
    let cfg = dir.path().join("config.json");
    std::fs::write(&cfg, good_config().to_string()).unwrap();
    let key = dir.path().join("INDUSTRY_GATEWAY_KEY_MILLWRIGHT");
    std::fs::write(&key, "gateway-secret-value").unwrap();
    std::fs::set_permissions(&key, std::fs::Permissions::from_mode(0o600)).unwrap();
    // Bounded: an Obeya that took 2.0's variable would serve, not stop.
    let child = Command::new(BIN)
        .args(["serve", "--config"])
        .arg(&cfg)
        .arg("--state")
        .arg(dir.path().join("s"))
        .arg("--secrets")
        .arg(dir.path())
        .env_remove("INDUSTRY_ANNEX_OBEYA_KEY")
        .env("INDUSTRY_OBEYA_KEY", KEY)
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let (status, err) = ended(child);
    assert_eq!(status.code(), Some(78), "{err}");
    let lines: Vec<&str> = err.lines().collect();
    assert_eq!(
        lines,
        ["tehas-obeya: INDUSTRY_ANNEX_OBEYA_KEY is not set"],
        "{err}"
    );
    assert!(!dir.path().join("s").exists());
}

/// `serve` as industry starts it on the good config with `industry_apis`
/// set to `apis`, or left out when none, and good secrets: its exit code,
/// its lines, and whether it made its state.
fn started_with_apis(apis: Option<serde_json::Value>) -> (Option<i32>, Vec<String>, bool) {
    let dir = TestDir::new();
    let cfg = dir.path().join("config.json");
    let mut v = good_config();
    match apis {
        Some(a) => v["industry_apis"] = a,
        None => {
            v.as_object_mut().unwrap().remove("industry_apis");
        }
    }
    std::fs::write(&cfg, v.to_string()).unwrap();
    let key = dir.path().join("INDUSTRY_GATEWAY_KEY_MILLWRIGHT");
    std::fs::write(&key, "gateway-secret-value").unwrap();
    std::fs::set_permissions(&key, std::fs::Permissions::from_mode(0o600)).unwrap();
    let state = dir.path().join("s");
    // Bounded: an Obeya that let the versions pass would serve, not stop.
    let child = Command::new(BIN)
        .args(["serve", "--config"])
        .arg(&cfg)
        .arg("--state")
        .arg(&state)
        .arg("--secrets")
        .arg(dir.path())
        .env("INDUSTRY_ANNEX_OBEYA_KEY", KEY)
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let (status, err) = ended(child);
    let at = format!("{}: ", cfg.display());
    let lines = err.lines().map(|l| l.replace(&at, "CONFIG: ")).collect();
    (status.code(), lines, state.exists())
}

/// Each start case of the API versions industry serves stops `serve` with
/// 78 before it opens a store or serves a page, and names each problem:
/// no `industry_apis`, one that is malformed, a needed API absent, at
/// another major above or below, or at a minor below the need. Two
/// misfits are both named. A minor below a need of minor 0 cannot be
/// written, so that case runs for each need above minor 0; while every
/// need is at minor 0, main.rs's unit test holds it with needs of its own.
#[test]
fn each_api_version_problem_at_start_is_named_and_is_78() {
    use obeya_adapters::industry::needs::NEEDS;
    use serde_json::json;
    let all = |obeya: &str, gateway: &str| json!({"obeya": obeya, "view-list": "2.0", "a2ui": "2.0", "gateway": gateway});
    let mut cases: Vec<(Option<serde_json::Value>, Vec<String>)> = vec![
        (
            None,
            vec!["missing field `industry_apis` at line 1 column".to_owned()],
        ),
        (
            Some(json!("obeya=2.0,gateway=2.0")),
            vec!["industry_apis is not a map of API names to versions".to_owned()],
        ),
        (
            Some(json!({"obeya": "2", "gateway": "2.0"})),
            vec![r#"industry_apis: a version is not major.minor: "obeya" is "2""#.to_owned()],
        ),
        (
            Some(json!({"gateway": "2.0", "view-list": "2.0"})),
            vec![
                "CONFIG: industry_apis: industry does not serve obeya, this Obeya needs obeya 2.0"
                    .to_owned(),
            ],
        ),
        (
            Some(all("3.0", "2.0")),
            vec![
                "CONFIG: industry_apis: industry serves obeya 3.0, this Obeya needs obeya 2.0"
                    .to_owned(),
            ],
        ),
        (
            Some(all("1.9", "2.0")),
            vec![
                "CONFIG: industry_apis: industry serves obeya 1.9, this Obeya needs obeya 2.0"
                    .to_owned(),
            ],
        ),
        (
            Some(json!({"gateway": "3.0"})),
            vec![
                "CONFIG: industry_apis: industry serves gateway 3.0, this Obeya needs gateway 2.0"
                    .to_owned(),
                "CONFIG: industry_apis: industry does not serve obeya, this Obeya needs obeya 2.0"
                    .to_owned(),
            ],
        ),
    ];
    for &(api, need) in NEEDS.iter().filter(|(_, v)| v.minor > 0) {
        let mut apis = all("2.0", "2.0");
        apis[api] = json!(format!("{}.{}", need.major, need.minor - 1));
        cases.push((
            Some(apis),
            vec![format!(
                "CONFIG: industry_apis: industry serves {api} {}.{}, this Obeya needs {api} {need}",
                need.major,
                need.minor - 1
            )],
        ));
    }
    for (apis, want) in cases {
        let case = format!("{apis:?}");
        let (code, lines, made) = started_with_apis(apis);
        assert_eq!(code, Some(78), "{case}: {lines:?}");
        assert_eq!(lines.len(), want.len(), "{case}: {lines:?}");
        for (line, want) in lines.iter().zip(&want) {
            assert!(line.starts_with("tehas-obeya: "), "{case}: {line}");
            assert!(line.contains(want.as_str()), "{case}: {line} lacks {want}");
        }
        assert!(!made, "{case}: nothing is made before the versions fit");
    }
}

/// The scrub removes the Obeya key from a child's environment, even one set
/// on the command, and leaves what is not a key. (The inherited
/// `INDUSTRY_*KEY*` variables go too; the tests do not set the process's.)
#[test]
fn the_scrub_leaves_no_key_of_industrys() {
    let mut cmd = Command::new("env");
    cmd.env("INDUSTRY_ANNEX_OBEYA_KEY", "k")
        .env("INDUSTRY_VERSION", "v");
    let out = obeya::secrets::scrubbed(&mut cmd).output().unwrap();
    let env = String::from_utf8_lossy(&out.stdout);
    assert!(!env.contains("INDUSTRY_ANNEX_OBEYA_KEY="));
    assert!(env.contains("INDUSTRY_VERSION=v"));
}

/// The program's end, or a panic if it is still serving after a while: the
/// cases below stop before they serve a page.
pub(crate) fn ended(mut child: Child) -> (ExitStatus, String) {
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
        .env("INDUSTRY_ANNEX_OBEYA_KEY", KEY)
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap()
}

/// `serve --fixture` on `state`, listening at `listen`.
fn serve_fixture(state: &Path, listen: &str) -> Child {
    fixture_command(state, listen).spawn().unwrap()
}

fn fixture_command(state: &Path, listen: &str) -> Command {
    let mut cmd = Command::new(BIN);
    cmd.args(["serve", "--fixture", "--state"])
        .arg(state)
        .args(["--listen", listen])
        .env_remove("INDUSTRY_ANNEX_OBEYA_KEY")
        .stdout(Stdio::null())
        .stderr(Stdio::piped());
    cmd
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

/// `serve --fixture` started on a port of the system's, once it says
/// where it serves: the child and its address.
fn serving(state: &Path) -> (Killed, String) {
    address_of(serve_fixture(state, "127.0.0.1:0"))
}

/// Once the fixture says where it serves: the child and its address. What
/// else it says is read and dropped, so its stderr never fills or closes.
fn address_of(child: Child) -> (Killed, String) {
    let (child, at, mut err) = said_where(child);
    std::thread::spawn(move || std::io::copy(&mut err, &mut std::io::sink()));
    (child, at)
}

/// Once the fixture says where it serves: the child, its address, and its
/// stderr, read no further.
fn said_where(child: Child) -> (Killed, String, BufReader<ChildStderr>) {
    let mut child = Killed(child);
    // A read blocks, so stderr is read on a thread and the deadline is
    // kept here, where a start that stalls still fails.
    let mut err = BufReader::new(child.0.stderr.take().unwrap());
    let (found, said) = mpsc::channel();
    std::thread::spawn(move || {
        let mut line = String::new();
        while matches!(err.read_line(&mut line), Ok(n) if n > 0) {
            if let Some(at) = line.split("the fixture serves http://").nth(1) {
                let at = at.trim().split('/').next().unwrap().to_owned();
                let _ = found.send((at, err));
                return;
            }
            line.clear();
        }
    });
    match said.recv_timeout(Duration::from_secs(20)) {
        Ok((at, err)) => (child, at, err),
        Err(RecvTimeoutError::Timeout) => panic!("the fixture did not start in 20 s"),
        Err(RecvTimeoutError::Disconnected) => panic!("the fixture ended before it served"),
    }
}

/// SIGTERM to `child`.
fn terminate(child: &Killed) {
    let killed = Command::new("kill")
        .args(["-TERM", &child.0.id().to_string()])
        .status()
        .unwrap();
    assert!(killed.success());
}

/// The fixture keeps to itself: the address it serves from by default is
/// the loopback, and the binding itself keeps to the loopback and answers
/// there, never on every address of the host. The fixed default port is
/// never bound here, so a stray process holding it cannot decide the test.
#[test]
fn the_fixture_listens_on_the_loopback_by_default() {
    // The default, as the program states it in its usage, which is what
    // the fixture binds when `--listen` is absent: a loopback address.
    let (code, usage) = run(&["--help"], None);
    assert_eq!(code, 64);
    let default = usage
        .split("(default ")
        .nth(1)
        .and_then(|s| s.split(')').next())
        .unwrap_or_default()
        .parse::<std::net::SocketAddr>()
        .unwrap_or_else(|e| panic!("the default address is not an address: {e}"));
    assert!(
        default.ip().is_loopback() && default.port() != 0,
        "the default address is not the loopback: {default}"
    );
    // The binding itself, on a port of the system's: the address the
    // fixture names is the loopback, and it answers there.
    let dir = TestDir::new();
    let state = dir.path().join("state");
    let (child, at) = serving(&state);
    let bound = at
        .parse::<std::net::SocketAddr>()
        .unwrap_or_else(|e| panic!("the fixture serves {at}, not an address: {e}"));
    assert!(
        bound.ip().is_loopback() && bound.port() != 0,
        "the fixture bound {at}, not the loopback"
    );
    let mut conn = TcpStream::connect(&at).expect("the fixture answers on the loopback");
    conn.write_all(format!("GET / HTTP/1.1\r\nHost: {at}\r\nConnection: close\r\n\r\n").as_bytes())
        .unwrap();
    let got = read_until(&mut conn, "HTTP/");
    assert!(got.starts_with("HTTP/1.1"), "{got}");
    terminate(&child);
}

/// Reads from `conn` until what it has read holds `want`, or panics after
/// 20 s: all it has read.
fn read_until(conn: &mut TcpStream, want: &str) -> String {
    conn.set_read_timeout(Some(Duration::from_secs(20)))
        .unwrap();
    let mut got = Vec::new();
    let mut buf = [0u8; 4096];
    while !String::from_utf8_lossy(&got).contains(want) {
        let n = conn.read(&mut buf).expect("an answer within 20 s");
        assert!(
            n > 0,
            "ended before {want:?}: {}",
            String::from_utf8_lossy(&got)
        );
        got.extend_from_slice(&buf[..n]);
    }
    String::from_utf8_lossy(&got).into_owned()
}

/// Waits until `at` takes no more connections: the stop has come.
fn refused(at: &str) {
    let deadline = Instant::now() + Duration::from_secs(20);
    while TcpStream::connect(at).is_ok() {
        assert!(
            Instant::now() < deadline,
            "still listening 20 s after the stop"
        );
        std::thread::sleep(Duration::from_millis(10));
    }
}

/// The program's end, waited for at most 20 s.
fn exited(child: &mut Killed) -> ExitStatus {
    let deadline = Instant::now() + Duration::from_secs(20);
    loop {
        if let Some(s) = child.0.try_wait().unwrap() {
            return s;
        }
        assert!(
            Instant::now() < deadline,
            "still running 20 s after the stop"
        );
        std::thread::sleep(Duration::from_millis(10));
    }
}

/// Exit 0 is "done", and a serve is never done by itself: it serves until
/// it is stopped. A stop by SIGTERM is graceful and exits 0 (decided by
/// the owner, 2026-11-25).
#[test]
fn a_serve_runs_until_it_is_stopped_and_a_stop_by_sigterm_is_0() {
    let dir = TestDir::new();
    let state: PathBuf = dir.path().join("state");
    let (mut child, at) = serving(&state);
    // It answers once it serves: it has not ended by itself.
    let mut conn = TcpStream::connect(&at).unwrap();
    write!(
        conn,
        "GET /health HTTP/1.1\r\nhost: {at}\r\nconnection: close\r\n\r\n"
    )
    .unwrap();
    let answer = read_until(&mut conn, "\r\n\r\nok");
    assert!(answer.starts_with("HTTP/1.1 200"), "{answer}");
    assert!(child.0.try_wait().unwrap().is_none(), "it ended by itself");
    terminate(&child);
    let status = exited(&mut child);
    assert_eq!(status.code(), Some(0), "{status}");
    assert_eq!(status.signal(), None, "{status}");
}

/// A page's live stream never ends by itself, so the stop ends it at once:
/// an open stream does not hold the exit to the grace the other requests
/// have (9 s).
#[test]
fn an_open_live_stream_does_not_delay_the_stop() {
    let dir = TestDir::new();
    let state: PathBuf = dir.path().join("state");
    let (mut child, at) = serving(&state);
    let mut live = TcpStream::connect(&at).unwrap();
    write!(
        live,
        "GET /api/f/{}/live HTTP/1.1\r\nhost: {at}\r\n\r\n",
        obeya::fixture::FACTORY
    )
    .unwrap();
    let opened = read_until(&mut live, "event: hello");
    assert!(opened.starts_with("HTTP/1.1 200"), "{opened}");
    let asked = Instant::now();
    terminate(&child);
    let status = exited(&mut child);
    assert_eq!(status.code(), Some(0), "{status}");
    let took = asked.elapsed();
    assert!(took < Duration::from_secs(5), "the stop took {took:?}");
}

/// A request open when the stop comes is answered in full before the exit,
/// a second SIGTERM notwithstanding.
/// `expect: 100-continue` shows the request has begun: the program asks
/// for the body only once it reads it.
#[test]
fn a_request_open_at_the_stop_is_answered_before_the_exit() {
    let dir = TestDir::new();
    let state: PathBuf = dir.path().join("state");
    let (mut child, at) = serving(&state);
    let mut conn = TcpStream::connect(&at).unwrap();
    write!(
        conn,
        "POST /fixture/reset HTTP/1.1\r\nhost: {at}\r\ncontent-type: application/json\r\n\
         content-length: 2\r\nexpect: 100-continue\r\n\r\n"
    )
    .unwrap();
    read_until(&mut conn, "100 Continue\r\n\r\n");
    terminate(&child);
    refused(&at);
    // A second SIGTERM is heard and ignored: the stop goes on.
    terminate(&child);
    assert!(
        child.0.try_wait().unwrap().is_none(),
        "it left a request open"
    );
    conn.write_all(b"{}").unwrap();
    let answer = read_until(&mut conn, "\"reset\":true");
    assert!(answer.contains("HTTP/1.1 200"), "{answer}");
    let status = exited(&mut child);
    assert_eq!(status.code(), Some(0), "{status}");
}

/// A request still open when the grace ends is cut, and the serve returns
/// all the same: however a client holds on, the stop ends well inside
/// systemd's 90 s. In process, since the program's grace is fixed at 9 s
/// and its command line is a frozen contract.
#[tokio::test]
async fn a_request_still_open_at_the_grace_is_cut_and_the_serve_returns() {
    use tokio::io::{AsyncReadExt as _, AsyncWriteExt as _};
    let w = crate::common::World::new();
    let grace = Duration::from_millis(200);
    let (stop, serving, at) = w.serving(grace).await;
    let mut conn = tokio::net::TcpStream::connect(at).await.unwrap();
    // The body is asked for and never sent: the request stays open. It is
    // the sign-in's ask, the route that reads a body with no person yet,
    // the one a stalled client can still hold open.
    conn.write_all(
        b"POST /api/session HTTP/1.1\r\nhost: obeya.example.org\r\n\
          origin: http://obeya.example.org\r\ncontent-type: application/json\r\n\
          content-length: 2\r\nexpect: 100-continue\r\n\r\n",
    )
    .await
    .unwrap();
    let mut got = Vec::new();
    let mut buf = [0u8; 1024];
    while !String::from_utf8_lossy(&got).contains("100 Continue\r\n\r\n") {
        let n = tokio::time::timeout(Duration::from_secs(20), conn.read(&mut buf))
            .await
            .expect("a 100 Continue within 20 s")
            .unwrap();
        assert!(n > 0, "ended before it began");
        got.extend_from_slice(&buf[..n]);
    }
    let asked = Instant::now();
    stop.send(()).unwrap();
    tokio::time::timeout(Duration::from_secs(20), serving)
        .await
        .expect("the serve returned within 20 s of the stop")
        .unwrap();
    let took = asked.elapsed();
    assert!(took >= grace, "it returned before the grace: {took:?}");
    // Cut: the connection ends with no answer.
    let mut rest = Vec::new();
    tokio::time::timeout(Duration::from_secs(20), conn.read_to_end(&mut rest))
        .await
        .expect("the connection ended within 20 s")
        .unwrap();
    assert!(rest.is_empty(), "{}", String::from_utf8_lossy(&rest));
}

/// The kernel function each of the child's threads named `name` waits in.
fn waits_in(child: &Killed, name: &str) -> Vec<String> {
    let of = |task: &Path, what: &str| {
        std::fs::read_to_string(task.join(what))
            .unwrap_or_default()
            .trim()
            .to_owned()
    };
    std::fs::read_dir(format!("/proc/{}/task", child.0.id()))
        .unwrap()
        .map(|task| task.unwrap().path())
        .filter(|task| of(task, "comm") == name)
        .map(|task| of(&task, "wchan"))
        .collect()
}

/// Waits until a thread of the child named `name` sleeps on a timer, as
/// SQLite's busy wait does: all the threads of that name then.
fn asleep(child: &Killed, name: &str) -> Vec<String> {
    let deadline = Instant::now() + Duration::from_secs(4);
    loop {
        let waits = waits_in(child, name);
        if waits.iter().any(|w| w == "hrtimer_nanosleep") {
            return waits;
        }
        assert!(Instant::now() < deadline, "no {name} sleeps: {waits:?}");
        std::thread::sleep(Duration::from_millis(1));
    }
}

/// A fixture whose store work is stuck, and what is held to keep it so.
struct Stuck {
    child: Killed,
    err: BufReader<ChildStderr>,
    at: String,
    /// When the tour was offered, before the writes.
    toured: Vec<i64>,
    lock: Box<dyn std::any::Any>,
    state: PathBuf,
    _conns: Vec<TcpStream>,
    _dir: TestDir,
}

/// Four writes to one person's file, whose write lock the test holds. Each
/// waits 5 s for it, and they take turns on the file's one connection: 20 s
/// in all. Each request is in its handler before any may write, and a
/// worker sleeps in its write, none answered, when this returns. With
/// `one` worker, it is the only worker that sleeps.
fn stuck(one: bool) -> Stuck {
    let dir = TestDir::new();
    let state = dir.path().join("state");
    let mut cmd = fixture_command(&state, "127.0.0.1:0");
    cmd.env_remove("TOKIO_WORKER_THREADS");
    if one {
        cmd.env("TOKIO_WORKER_THREADS", "1");
    }
    let (child, at, err) = said_where(cmd.spawn().unwrap());
    let toured = toured_rows(&state, obeya::fixture::LOGIN);
    let lock = Box::new(write_locked(&state, obeya::fixture::LOGIN));
    let mut conns: Vec<TcpStream> = (0..4)
        .map(|_| {
            let mut conn = TcpStream::connect(&at).unwrap();
            write!(
                conn,
                "POST /api/f/{}/toured HTTP/1.1\r\nhost: {at}\r\norigin: http://{at}\r\n\
                 content-type: application/json\r\ncontent-length: 2\r\n\
                 expect: 100-continue\r\n\r\n",
                obeya::fixture::FACTORY
            )
            .unwrap();
            read_until(&mut conn, "100 Continue\r\n\r\n");
            conn
        })
        .collect();
    for conn in &mut conns {
        conn.write_all(b"{}").unwrap();
    }
    let workers = asleep(&child, "tokio-rt-worker");
    if one {
        assert_eq!(workers, ["hrtimer_nanosleep"], "the only worker sleeps");
    }
    for conn in &mut conns {
        conn.set_nonblocking(true).unwrap();
        let answer = conn.read(&mut [0; 64]);
        let none = answer.expect_err("a write was answered").kind();
        assert_eq!(none, std::io::ErrorKind::WouldBlock);
    }
    Stuck {
        child,
        err,
        at,
        toured,
        lock,
        state,
        _conns: conns,
        _dir: dir,
    }
}

/// A stop of stuck work exits 0 within 10.0 s of just before its SIGTERM,
/// and not before the grace is over. It is waited for far longer than that,
/// so one that takes too long fails by its time.
fn stopped_in_time(child: &mut Killed, and_then: impl FnOnce(&Killed)) {
    let asked = Instant::now();
    terminate(child);
    and_then(child);
    let status = loop {
        if let Some(status) = child.0.try_wait().unwrap() {
            break status;
        }
        let waited = asked.elapsed();
        assert!(waited < Duration::from_secs(90), "no exit in 90 s");
        std::thread::sleep(Duration::from_millis(5));
    };
    let took = asked.elapsed();
    println!("the stop took {took:?}: {status}");
    assert_eq!(status.code(), Some(0), "{status}");
    assert!(took <= Duration::from_secs(10), "the stop took {took:?}");
    assert!(took >= Duration::from_secs(9), "the stop took {took:?}");
}

/// A stop whose work never yields ends within 10 s, and a second SIGTERM
/// does not move its end. It says nothing.
#[test]
fn a_stop_with_its_work_stuck_is_0_within_10_s() {
    let mut s = stuck(false);
    let at = s.at.clone();
    stopped_in_time(&mut s.child, |child| {
        refused(&at);
        terminate(child);
    });
    let mut said = String::new();
    s.err.read_to_string(&mut said).unwrap();
    assert_eq!(said, "");
}

/// The same with one worker, stuck before the SIGTERM: then nothing of the
/// app's own runtime hears it or keeps its time. The stores are left as a
/// crash leaves them, and open again: the file is whole, and a write that
/// waited has changed nothing.
#[test]
fn a_stop_with_its_only_worker_stuck_is_0_within_10_s() {
    let mut s = stuck(true);
    stopped_in_time(&mut s.child, |_| {});
    let wal = s.state.join("obeya.db-wal");
    assert!(wal.exists(), "the shared file was closed");
    drop(s.lock);
    assert_eq!(toured_rows(&s.state, obeya::fixture::LOGIN), s.toured);
    let (mut child, _) = serving(&s.state);
    terminate(&child);
    assert_eq!(exited(&mut child).code(), Some(0));
    assert!(!wal.exists(), "the next stop closed the shared file");
}

/// The same with the program's own stderr a full pipe that nobody reads:
/// the stop does not wait for it.
#[test]
fn a_full_stderr_does_not_hold_up_a_stuck_stop() {
    let mut s = stuck(true);
    // The same pipe, opened again so that this end alone never blocks
    // (O_NONBLOCK): when it takes not one more byte, it is full.
    let mut end = std::fs::OpenOptions::new()
        .write(true)
        .custom_flags(0o4000)
        .open(format!("/proc/{}/fd/2", s.child.0.id()))
        .unwrap();
    let full = |end: &mut std::fs::File| {
        end.write(b"x").map_err(|e| e.kind()) == Err(std::io::ErrorKind::WouldBlock)
    };
    while !full(&mut end) {}
    stopped_in_time(&mut s.child, |_| {});
    assert!(full(&mut end), "the pipe was read");
    drop(s.err);
}

/// A stop while Obeya starts, its stores not yet open, is a stop too: once
/// they open, the start ends there, with 0. The main thread waits for a
/// lock on a person's file, after its SIGTERM handler is set, and is let go
/// once the process has heard the SIGTERM (the watch sleeps). What proves
/// the start's own end is what it leaves, not its time: it never said it
/// serves, so it neither bound nor seeded, and the shared file was closed,
/// which the watch's forced exit never does.
#[test]
fn a_stop_while_it_starts_is_0() {
    let dir = TestDir::new();
    let state = dir.path().join("state");
    drop(
        SqliteStore::open(&state, obeya::clock::now_ms)
            .unwrap()
            .person(obeya::fixture::LOGIN)
            .unwrap(),
    );
    let lock = write_locked(&state, obeya::fixture::LOGIN);
    let mut child = Killed(serve_fixture(&state, "127.0.0.1:0"));
    let mut err = child.0.stderr.take().unwrap();
    asleep(&child, "tehas-obeya");
    terminate(&child);
    asleep(&child, "stop-watch");
    drop(lock);
    let status = exited(&mut child);
    assert_eq!(status.code(), Some(0), "{status}");
    let mut said = String::new();
    err.read_to_string(&mut said).unwrap();
    assert_eq!(said, "");
    let wal = state.join("obeya.db-wal");
    assert!(
        !wal.exists(),
        "the shared file was left open: a forced stop"
    );
}
