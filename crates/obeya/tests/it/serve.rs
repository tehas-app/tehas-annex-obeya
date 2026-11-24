//! The program as industry starts it: fail closed before a port is bound.

use std::os::unix::fs::PermissionsExt as _;
use std::process::Command;

use crate::common::{TestDir, good_config};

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
    assert_eq!(obeya::OBEYA_KEY, "INDUSTRY_OBEYA_KEY");
    assert_eq!(obeya::GATEWAY_KEY_FILE, "INDUSTRY_GATEWAY_KEY_MILLWRIGHT");
    assert_eq!(obeya::KEY_MIN, 32);
}

/// The scrub removes the Obeya key from a child's environment, even one set
/// on the command, and leaves what is not a key. (The inherited
/// `INDUSTRY_*KEY*` variables go too; the tests do not set the process's.)
#[test]
fn the_scrub_leaves_no_key_of_industrys() {
    let mut cmd = Command::new("env");
    cmd.env("INDUSTRY_OBEYA_KEY", "k")
        .env("INDUSTRY_VERSION", "v");
    let out = obeya::scrubbed(&mut cmd).output().unwrap();
    let env = String::from_utf8_lossy(&out.stdout);
    assert!(!env.contains("INDUSTRY_OBEYA_KEY="));
    assert!(env.contains("INDUSTRY_VERSION=v"));
}
