use obeya::config::{self, Config};
use serde_json::json;

use crate::common::{TestDir, good_config};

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
    // The shared memory is a setting like the others now: no problem of
    // its own among the rest (#272).
    v["obeya"]["memory"] = json!("vipune");
    v["workshop"]["url"] = json!("http://user@host");
    v["workshop"]["landing"] = json!("http://industry.tehas/path");
    v["industry_version"] = json!("0.36");
    v["factories"] =
        json!({"Bad_Name": {"dashboard": "http://obeya.tehas:8080"}, "ok": {"dashboard": "nope"}});
    let c = parse(&v).unwrap();
    let p = config::problems(&c);
    for want in [
        "gateway_url",
        "obeya listen",
        "default port",
        "obeya model",
        "obeya pool",
        "limit of 0",
        "workshop url",
        "workshop landing",
        "industry_version",
        "not a factory's name",
        "dashboard is on Obeya's own host",
        "dashboard is not an origin",
    ] {
        assert!(
            p.iter().any(|x| x.contains(want)),
            "missing {want:?} in {p:?}"
        );
    }
    assert_eq!(p.len(), 12, "{p:?}");
    assert!(!p.iter().any(|x| x.contains("vipune")), "{p:?}");
}

/// `obeya.memory = "vipune"` is accepted: it turns on the shared memory
/// beside each person's own (#272). Whether the program answers is asked
/// when Obeya starts, not here (`serve.rs`).
#[test]
fn the_vipune_memory_is_accepted() {
    let mut v = good_config();
    v["obeya"]["memory"] = json!("vipune");
    let c = parse(&v).unwrap();
    assert_eq!(c.obeya.memory, config::MemoryKind::Vipune);
    assert_eq!(config::problems(&c), Vec::<String>::new());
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

#[test]
fn load_names_the_file_with_each_problem() {
    let dir = TestDir::new();
    let path = dir.path().join("config.json");
    let mut v = good_config();
    v["obeya"]["pool"] = json!("Main");
    v["industry_version"] = json!("x");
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
    assert!(config::is_version("0.36.1"));
    assert!(!config::is_version("v0.36.1"));
}

#[test]
fn an_alpha_beta_or_release_candidate_of_industry_is_a_version() {
    assert!(config::is_version("2.0.0-alpha.1"));
    assert!(config::is_version("1.0.0-beta.1"));
    assert!(config::is_version("1.0.0-rc.12"));
    // One rule for the three stage words: each takes and refuses the same.
    for stage in ["alpha", "beta", "rc"] {
        assert!(config::is_version(&format!("2.0.0-{stage}.1")), "{stage}");
        assert!(config::is_version(&format!("2.0.0-{stage}.01")), "{stage}");
        for bad in [
            format!("2.0.0-{stage}"),
            format!("2.0.0-{stage}."),
            format!("2.0.0-{stage}.x"),
            format!("2.0.0-{stage}.1.2"),
            format!("2.0-{stage}.1"),
            format!("v2.0.0-{stage}.1"),
        ] {
            assert!(!config::is_version(&bad), "{bad}");
        }
    }
    for bad in ["1.0.0-", "1.0.0-gamma.1", "1.0.0-Alpha.1", "1.0.0+build.1"] {
        assert!(!config::is_version(bad), "{bad}");
    }
}
