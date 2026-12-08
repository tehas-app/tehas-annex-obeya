use obeya::config::{self, Config};
use serde_json::json;

use crate::common::{KEY, TestDir, good_config};

fn parse(v: &serde_json::Value) -> Result<Config, String> {
    serde_json::from_value(v.clone()).map_err(|e| e.to_string())
}

#[test]
fn a_good_config_has_no_problem() {
    let c = parse(&good_config()).unwrap();
    assert_eq!(config::problems(&c), Vec::<String>::new());
    assert_eq!(c.obeya.limits.messages_per_10_minutes, 30);
}

#[test]
fn the_limits_names_are_the_keys() {
    let v = serde_json::to_value(config::Limits::default()).unwrap();
    let mut keys: Vec<&str> = v.as_object().unwrap().keys().map(String::as_str).collect();
    keys.sort_unstable();
    assert_eq!(keys, [config::Limits::MESSAGES, config::Limits::TOKENS]);
}

#[test]
fn attachments_and_memory_may_be_left_out() {
    let mut v = good_config();
    v["obeya"].as_object_mut().unwrap().remove("attachments");
    v["obeya"].as_object_mut().unwrap().remove("memory");
    let c = parse(&v).unwrap();
    assert!(!c.obeya.attachments);
    assert_eq!(c.obeya.memory, config::MemoryKind::Local);
}

#[test]
fn experimental_is_off_unless_it_is_true() {
    let c = parse(&good_config()).unwrap();
    assert!(!c.obeya.experimental);
    let mut v = good_config();
    v["obeya"]["experimental"] = json!(true);
    assert!(parse(&v).unwrap().obeya.experimental);
    v["obeya"]["experimental"] = json!(false);
    assert!(!parse(&v).unwrap().obeya.experimental);
    // Fail closed: a value that is not a boolean stops Obeya.
    for bad in [json!("yes"), json!("experimental"), json!(1), json!(null)] {
        v["obeya"]["experimental"] = bad.clone();
        assert!(parse(&v).is_err(), "{bad}");
    }
}

#[test]
fn every_problem_is_listed_at_once() {
    let mut v = good_config();
    v["gateway_url"] = json!("ftp://x");
    v["obeya"]["listen"] = json!("0.0.0.0:0");
    v["obeya"]["url"] = json!("http://obeya.tehas:80");
    v["obeya"]["model"] = json!("a model");
    v["obeya"]["pool"] = json!("Main");
    v["obeya"]["limits"]["messages_per_10_minutes"] = json!(0);
    v["obeya"]["memory"] = json!("vipune");
    v["workshop"]["url"] = json!("http://user@host");
    v["workshop"]["landing"] = json!("http://industry.tehas/path");
    v["factories"] = json!({"Bad_Name": {"dashboard": null}, "ok": {"dashboard": null}});
    let c = parse(&v).unwrap();
    let p = config::problems(&c);
    for want in [
        "gateway_url",
        "obeya listen",
        "default port",
        "obeya model",
        "obeya pool",
        "limit of 0",
        "vipune memory is not built yet",
        "workshop url",
        "workshop landing",
        "not a factory's name",
    ] {
        assert!(
            p.iter().any(|x| x.contains(want)),
            "missing {want:?} in {p:?}"
        );
    }
    assert_eq!(p.len(), 10, "{p:?}");
}

/// The settings removed in 2.0 stay accepted and ignored through 2.x (owner
/// rule): a file without industry_version starts.
#[test]
fn a_config_without_industry_version_starts() {
    let dir = TestDir::new();
    let path = dir.path().join("config.json");
    let mut v = good_config();
    v.as_object_mut().unwrap().remove("industry_version");
    v["factories"] = json!({"acme-web": {}, "beta": {}});
    std::fs::write(&path, v.to_string()).unwrap();
    assert!(config::load(&path).is_ok());
}

/// A file with industry_version and a factory's dashboard starts, whatever
/// they hold, and neither changes anything: the config read is the one read
/// without them, apart from the dashboard nothing reads, and industry_version
/// is not written back.
#[test]
fn the_removed_settings_still_load_and_change_nothing() {
    let dir = TestDir::new();
    let path = dir.path().join("config.json");
    let mut without = good_config();
    without.as_object_mut().unwrap().remove("industry_version");
    without["factories"] = json!({"acme-web": {}, "beta": {}});
    std::fs::write(&path, without.to_string()).unwrap();
    let plain = config::load(&path).unwrap();
    for (version, dashboard) in [
        (json!("0.36"), json!("http://obeya.tehas:8080")),
        (json!("2.0.0-alpha.1"), json!("nope")),
        (json!(7), json!(null)),
        (json!(null), json!(null)),
        (json!(true), json!(null)),
        (json!(["0.36", 2]), json!(null)),
        (json!({"any": ["shape"]}), json!(null)),
    ] {
        let mut v = without.clone();
        v["industry_version"] = version.clone();
        v["factories"]["acme-web"]["dashboard"] = dashboard.clone();
        std::fs::write(&path, v.to_string()).unwrap();
        let mut read =
            config::load(&path).unwrap_or_else(|e| panic!("{version} {dashboard}: {e:?}"));
        assert!(
            serde_json::to_value(&read)
                .unwrap()
                .get("industry_version")
                .is_none()
        );
        for f in read.factories.values_mut() {
            f.dashboard = None;
        }
        assert_eq!(read, plain, "{version} {dashboard}");
    }
}

/// An unknown key beside the removed settings is still refused: serve
/// stops with 78 and names it, on secrets that are good.
#[test]
fn an_unknown_key_is_still_refused_with_78() {
    use std::os::unix::fs::PermissionsExt as _;
    let dir = TestDir::new();
    let cfg = dir.path().join("config.json");
    let mut v = good_config();
    v["colour"] = json!("blue");
    std::fs::write(&cfg, v.to_string()).unwrap();
    let key = dir.path().join("INDUSTRY_GATEWAY_KEY_MILLWRIGHT");
    std::fs::write(&key, "gateway-secret-value").unwrap();
    std::fs::set_permissions(&key, std::fs::Permissions::from_mode(0o600)).unwrap();
    let state = dir.path().join("s");
    // Bounded: a refusal that broke would serve, and the deadline kills it
    // and fails the test rather than hang it.
    let child = std::process::Command::new(env!("CARGO_BIN_EXE_tehas-obeya"))
        .args(["serve", "--config"])
        .arg(&cfg)
        .arg("--state")
        .arg(&state)
        .arg("--secrets")
        .arg(dir.path())
        .env("INDUSTRY_ANNEX_OBEYA_KEY", KEY)
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .unwrap();
    let (status, err) = crate::serve::ended(child);
    assert_eq!(status.code(), Some(78), "{err}");
    let lines: Vec<&str> = err.lines().collect();
    assert_eq!(lines.len(), 1, "{err}");
    assert!(lines[0].contains("unknown field `colour`"), "{err}");
    assert!(!state.exists());
}

/// The industry client speaks http only: an https workshop address would
/// pass the shape check and then answer every call Unreachable, so the
/// config refuses it before a page is served (AGENTS rule 4).
#[test]
fn an_https_workshop_url_is_refused() {
    let dir = TestDir::new();
    let path = dir.path().join("config.json");
    let mut v = good_config();
    v["workshop"]["url"] = json!("https://workshop.tehas");
    std::fs::write(&path, v.to_string()).unwrap();
    let e = config::load(&path).unwrap_err();
    assert_eq!(
        e,
        vec![format!(
            "{}: workshop url is https, which is not supported yet: the workshop address must be http",
            path.display()
        )]
    );
}

#[test]
fn an_http_workshop_url_still_loads() {
    let dir = TestDir::new();
    let path = dir.path().join("config.json");
    let mut v = good_config();
    v["workshop"]["url"] = json!("http://10.0.3.1:8481");
    std::fs::write(&path, v.to_string()).unwrap();
    assert!(config::load(&path).is_ok());
}

#[test]
fn no_factory_is_a_problem() {
    let mut v = good_config();
    v["factories"] = json!({});
    let p = config::problems(&parse(&v).unwrap());
    assert!(p.iter().any(|x| x.contains("no factory")));
}

#[test]
fn unknown_fields_are_refused_and_no_key_is_taken() {
    for (at, field) in [
        ("", "token"),
        ("obeya", "key"),
        ("workshop", "key"),
        ("obeya", "gateway_key"),
    ] {
        let mut v = good_config();
        let target = if at.is_empty() { &mut v } else { &mut v[at] };
        target[field] = json!("secret");
        assert!(parse(&v).is_err(), "{at}.{field} was taken");
    }
    let mut v = good_config();
    v["factories"]["beta"]["repo"] = json!("acme/beta");
    assert!(parse(&v).is_err());
    // Every table refuses a key it does not know, the limits' too: the
    // annex era's names (a grant list, the annex key) are industry's, and
    // none is taken here.
    let mut v = good_config();
    v["obeya"]["limits"]["grants"] = json!(["person"]);
    assert!(parse(&v).is_err(), "obeya.limits.grants was taken");
    for (at, field) in [("", "annex"), ("obeya", "grants"), ("obeya", "annex_key")] {
        let mut v = good_config();
        let target = if at.is_empty() { &mut v } else { &mut v[at] };
        target[field] = json!("x");
        assert!(parse(&v).is_err(), "{at}.{field} was taken");
    }
}

/// Industry says which API versions it serves in `industry_apis` (issue
/// #559): a config with the key starts and the map reads back, names
/// Obeya does not know among them.
#[test]
fn a_config_with_industry_apis_starts() {
    let dir = TestDir::new();
    let path = dir.path().join("config.json");
    let mut v = good_config();
    v["industry_apis"] = json!({"obeya": "1.0", "workshop": "2.13", "later": "0.0"});
    std::fs::write(&path, v.to_string()).unwrap();
    let c = config::load(&path).unwrap();
    let read: Vec<(&str, u32, u32)> = c
        .industry_apis
        .iter()
        .map(|(name, version)| (name.as_str(), version.major, version.minor))
        .collect();
    assert_eq!(
        read,
        [("later", 0, 0), ("obeya", 1, 0), ("workshop", 2, 13)]
    );
    assert_eq!(
        serde_json::to_value(&c).unwrap()["industry_apis"],
        v["industry_apis"]
    );
}

/// The key is required: a file without it is refused, and the message
/// names the file and the key. An empty map is no stand in for it.
#[test]
fn a_config_without_industry_apis_is_refused_and_named() {
    let dir = TestDir::new();
    let path = dir.path().join("config.json");
    let mut v = good_config();
    v.as_object_mut().unwrap().remove("industry_apis");
    std::fs::write(&path, v.to_string()).unwrap();
    let e = config::load(&path).unwrap_err();
    assert_eq!(e.len(), 1, "{e:?}");
    assert!(e[0].starts_with(&path.display().to_string()), "{e:?}");
    assert!(e[0].contains("missing field `industry_apis`"), "{e:?}");
    // An empty map reads, and is written back as it came: what it lacks is
    // the start check's to say.
    v["industry_apis"] = json!({});
    std::fs::write(&path, v.to_string()).unwrap();
    let c = config::load(&path).unwrap();
    assert!(c.industry_apis.is_empty());
    assert_eq!(
        serde_json::to_value(&c).unwrap()["industry_apis"],
        json!({})
    );
}

/// A malformed `industry_apis` is refused with the rest of the file, and the
/// message names the key. A leading zero is refused, so what is written back
/// is what was read, and so is a number too big for a `u32`.
#[test]
fn a_malformed_industry_apis_is_refused_and_named() {
    let dir = TestDir::new();
    let path = dir.path().join("config.json");
    let mut bad: Vec<serde_json::Value> = [json!("1.0"), json!(["1.0"]), json!(1), json!(null)]
        .into_iter()
        .collect();
    for version in [
        "",
        "1",
        "1.2.3",
        "a.b",
        "-1.0",
        " 1.0",
        "01.0",
        "1.00",
        "4294967296.0",
        "1.4294967296",
    ] {
        bad.push(json!({ "obeya": version }));
    }
    bad.push(json!({ "obeya": 1.0 }));
    for value in bad {
        let mut v = good_config();
        v["industry_apis"] = value.clone();
        std::fs::write(&path, v.to_string()).unwrap();
        let e = config::load(&path).unwrap_err();
        assert_eq!(e.len(), 1, "{value}: {e:?}");
        assert!(e[0].contains("industry_apis"), "{value}: {e:?}");
    }
}

/// Every bad version is named at once.
#[test]
fn every_bad_industry_api_version_is_named() {
    let mut v = good_config();
    v["industry_apis"] = json!({"obeya": "1", "ok": "1.0", "workshop": "1.2.3"});
    let e = parse(&v).unwrap_err();
    assert!(e.contains("industry_apis"), "{e}");
    assert!(e.contains(r#""obeya" is "1""#), "{e}");
    assert!(e.contains(r#""workshop" is "1.2.3""#), "{e}");
    assert!(!e.contains(r#""ok""#), "{e}");
}

#[test]
fn load_names_the_file_with_each_problem() {
    let dir = TestDir::new();
    let path = dir.path().join("config.json");
    let mut v = good_config();
    v["obeya"]["pool"] = json!("Main");
    v["obeya"]["model"] = json!("a model");
    std::fs::write(&path, v.to_string()).unwrap();
    let e = config::load(&path).unwrap_err();
    assert_eq!(e.len(), 2);
    assert!(e.iter().all(|p| p.starts_with(&path.display().to_string())));
    std::fs::write(&path, "{").unwrap();
    assert_eq!(config::load(&path).unwrap_err().len(), 1);
    std::fs::write(&path, good_config().to_string()).unwrap();
    assert!(config::load(&path).is_ok());
}

#[test]
fn origins_and_urls() {
    assert!(config::is_origin("http://obeya.tehas"));
    assert!(config::is_origin("https://a.b:8443"));
    assert!(!config::is_origin("http://a.b/"));
    assert!(!config::is_origin("http://A.b"));
    assert!(!config::is_origin("http://a.b:0"));
    assert!(config::is_server_url("http://10.0.3.1:8480"));
    assert!(!config::is_server_url("http://u:p@h"));
    assert_eq!(
        obeya_adapters::origin::authority("http://industry.tehas:8080"),
        Some("industry.tehas:8080")
    );
}
