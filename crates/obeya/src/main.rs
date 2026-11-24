//! `tehas-obeya`: a factory's big room.
//!
//! `serve` reads its config, its gateway key and industry's key, refuses to
//! start with any of them missing or malformed (78), then serves the pages,
//! the API and the bridge fragment.

use std::collections::BTreeMap;
use std::net::SocketAddr;
use std::path::PathBuf;
use std::process::ExitCode;
use std::sync::Arc;
use std::time::Duration;

use obeya::config::{self, Config, MemoryKind};
use obeya::fixture::{self, FixtureIndustry, FixtureModel, World};
use obeya::gateway::Gateway;
use obeya::industry::HttpIndustry;
use obeya::memory::{LocalMemory, Memory, VipuneMemory};
use obeya::model::Model;
use obeya::store::{SqliteStore, Store};
use obeya::web::App;
use obeya::{GATEWAY_KEY_FILE, KEY_MIN, OBEYA_KEY, Secret};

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
      or a store written by a newer Obeya";

const FIXTURE_LISTEN: &str = "0.0.0.0:8766";
const FIXTURE_DELAY: Duration = Duration::from_millis(800);

#[derive(Debug, PartialEq, Eq)]
enum Serve {
    Real {
        config: PathBuf,
        state: PathBuf,
        secrets: PathBuf,
    },
    Fixture {
        state: PathBuf,
        listen: String,
        gateway: Option<RealModel>,
        live: bool,
    },
}

/// The real model for the fixture: where it is, and the secrets folder.
#[derive(Debug, PartialEq, Eq)]
struct RealModel {
    url: String,
    pool: String,
    model: String,
    secrets: PathBuf,
}

fn parse(args: &[String]) -> Result<Serve, String> {
    let [verb, rest @ ..] = args else {
        return Err(USAGE.into());
    };
    if verb != "serve" {
        return Err(USAGE.into());
    }
    let mut flags: BTreeMap<&str, &str> = BTreeMap::new();
    let mut fixture = false;
    let mut live = false;
    let mut it = rest.iter();
    while let Some(flag) = it.next() {
        let name = match flag.as_str() {
            "--fixture" => {
                if fixture {
                    return Err("--fixture is given twice".into());
                }
                fixture = true;
                continue;
            }
            "--live" => {
                if live {
                    return Err("--live is given twice".into());
                }
                live = true;
                continue;
            }
            f @ ("--config" | "--state" | "--secrets" | "--listen" | "--gateway" | "--pool"
            | "--model") => f,
            _ => return Err(USAGE.into()),
        };
        let value = it
            .next()
            .filter(|v| !v.is_empty())
            .ok_or_else(|| format!("{name} needs a value"))?;
        if flags.insert(name, value).is_some() {
            return Err(format!("{name} is given twice"));
        }
    }
    let need = |n: &str| {
        flags
            .get(n)
            .map(PathBuf::from)
            .ok_or_else(|| format!("serve needs {n}"))
    };
    let real_model = ["--gateway", "--pool", "--model"];
    if fixture {
        if flags.contains_key("--config") {
            return Err("--fixture takes no --config".into());
        }
        let given = real_model
            .iter()
            .chain(&["--secrets"])
            .filter(|n| flags.contains_key(*n))
            .count();
        let gateway = match given {
            0 => None,
            4 => Some(RealModel {
                url: flags["--gateway"].to_owned(),
                pool: flags["--pool"].to_owned(),
                model: flags["--model"].to_owned(),
                secrets: need("--secrets")?,
            }),
            _ => {
                return Err(
                    "--fixture takes --gateway, --pool, --model and --secrets together or none"
                        .into(),
                );
            }
        };
        return Ok(Serve::Fixture {
            live,
            gateway,
            state: need("--state")?,
            listen: flags
                .get("--listen")
                .map_or(FIXTURE_LISTEN, |v| v)
                .to_owned(),
        });
    }
    if live {
        return Err("--live is for --fixture".into());
    }
    if let Some(n) = real_model.iter().find(|n| flags.contains_key(*n)) {
        return Err(format!(
            "{n} is for --fixture; the config names the gateway"
        ));
    }
    if flags.contains_key("--listen") {
        return Err("--listen is for --fixture; the config names where Obeya listens".into());
    }
    Ok(Serve::Real {
        config: need("--config")?,
        state: need("--state")?,
        secrets: need("--secrets")?,
    })
}

struct Ready {
    config: Config,
    gateway_key: String,
    obeya_key: String,
}

fn ready(config: &std::path::Path, secrets: &std::path::Path) -> Result<Ready, Vec<String>> {
    let mut problems = Vec::new();
    let config = config::load(config).map_err(|p| problems.extend(p)).ok();
    let gateway_key = obeya::group_secret(&secrets.join(GATEWAY_KEY_FILE))
        .map_err(|e| problems.push(e))
        .unwrap_or_default();
    // From the environment only, as industry gives it: never a file or an argument.
    let obeya_key = match std::env::var(OBEYA_KEY).map(|k| k.trim().to_owned()) {
        Ok(k) if k.chars().count() >= KEY_MIN && !k.contains(char::is_whitespace) => k,
        Ok(k) if !k.is_empty() => {
            problems.push(format!(
                "{OBEYA_KEY} is not one word of {KEY_MIN} characters or more"
            ));
            String::new()
        }
        _ => {
            problems.push(format!("{OBEYA_KEY} is not set"));
            String::new()
        }
    };
    match config {
        Some(config) if problems.is_empty() => Ok(Ready {
            config,
            gateway_key,
            obeya_key,
        }),
        _ => Err(problems),
    }
}

/// The stores, brought to this Obeya's schema, with any turn a restart cut
/// short marked as failed, so no chat stays busy. A store a newer Obeya
/// wrote is a setting to fix (78), not a fault.
fn open_stores(state: &std::path::Path) -> Result<Arc<dyn Store>, ExitCode> {
    let stores = SqliteStore::open(state).map_err(|e| {
        eprintln!("tehas-obeya: {e}");
        ExitCode::from(if e.newer { 78 } else { 1 })
    })?;
    match obeya::turn::recover(&stores, obeya::now_ms()) {
        Ok(0) => {}
        Ok(n) => eprintln!("tehas-obeya: {n} turns cut short by a restart are marked failed"),
        Err(e) => {
            eprintln!("tehas-obeya: {e}");
            return Err(ExitCode::from(1));
        }
    }
    Ok(Arc::new(stores))
}

async fn bind(listen: &str) -> Result<tokio::net::TcpListener, ExitCode> {
    tokio::net::TcpListener::bind(listen).await.map_err(|e| {
        eprintln!("tehas-obeya: {listen}: {e}");
        ExitCode::from(1)
    })
}

async fn serve_real(config: PathBuf, state: PathBuf, secrets: PathBuf) -> ExitCode {
    let r = match ready(&config, &secrets) {
        Ok(r) => r,
        Err(problems) => {
            for p in problems {
                eprintln!("tehas-obeya: {p}");
            }
            return ExitCode::from(78);
        }
    };
    let c = &r.config;
    let o = &c.obeya;
    let industry = match HttpIndustry::new(
        &c.workshop.url,
        &c.workshop.landing,
        Secret::new(r.obeya_key.clone()),
    ) {
        Ok(i) => i,
        Err(e) => {
            eprintln!("tehas-obeya: {e}");
            return ExitCode::from(78);
        }
    };
    let model = match Gateway::new(
        &c.gateway_url,
        &o.pool,
        Secret::new(r.gateway_key),
        &o.model,
    ) {
        Ok(m) => m,
        Err(e) => {
            eprintln!("tehas-obeya: {e}");
            return ExitCode::from(78);
        }
    };
    let stores = match open_stores(&state) {
        Ok(s) => s,
        Err(code) => return code,
    };
    let memory: Arc<dyn Memory> = match o.memory {
        MemoryKind::Local => Arc::new(LocalMemory::new(Arc::clone(&stores))),
        MemoryKind::Vipune => Arc::new(VipuneMemory::new(
            Arc::clone(&stores),
            PathBuf::from("vipune"),
        )),
    };
    let listen = o.listen;
    let app = Arc::new(
        App::new(
            r.config,
            Arc::new(industry),
            Arc::new(model),
            memory,
            stores,
            Some(Secret::new(r.obeya_key)),
        )
        .with_bridge_header(obeya::industry::http::KEY_HEADER),
    );
    let listener = match bind(&listen.to_string()).await {
        Ok(l) => l,
        Err(code) => return code,
    };
    app.serve(listener).await;
    ExitCode::SUCCESS
}

/// The fixture's own config, as `config.json` would name it: the world's
/// one factory, served where it was bound. Its model is the fixture's, or
/// the gateway `--gateway` names.
fn fixture_config(at: &str, bound: Option<SocketAddr>, gateway: Option<&RealModel>) -> Config {
    let (gateway_url, pool, model) = gateway.map_or_else(
        || {
            (
                "http://gateway.example.org".to_owned(),
                "fixture".to_owned(),
                "fixture".to_owned(),
            )
        },
        |g| (g.url.clone(), g.pool.clone(), g.model.clone()),
    );
    Config {
        obeya: config::Obeya {
            listen: bound.unwrap_or_else(|| SocketAddr::from(([127, 0, 0, 1], 0))),
            url: format!("http://{at}"),
            model,
            pool,
            limits: config::Limits::default(),
            attachments: true,
            memory: MemoryKind::Local,
            // The fixture's own setting is its world's: off until a reset
            // turns it on (`POST /fixture/reset {"experimental": "on"}`).
            experimental: false,
        },
        gateway_url,
        workshop: config::WorkshopReach {
            url: "http://industry.example.org".to_owned(),
            landing: "http://industry.example.org".to_owned(),
        },
        industry_version: "0.36.1".to_owned(),
        factories: [(
            fixture::FACTORY.to_owned(),
            config::Factory { dashboard: None },
        )]
        .into_iter()
        .collect(),
    }
}

async fn serve_fixture(state: PathBuf, listen: String, gateway: Option<RealModel>) -> ExitCode {
    let world = Arc::new(World::new());
    let model: Arc<dyn Model> = match &gateway {
        None => Arc::new(FixtureModel(Arc::clone(&world))),
        Some(g) => {
            let made = obeya::group_secret(&g.secrets.join(GATEWAY_KEY_FILE))
                .and_then(|key| Gateway::new(&g.url, &g.pool, Secret::new(key), &g.model));
            match made {
                Ok(m) => {
                    eprintln!(
                        "tehas-obeya: the fixture asks the model {} at {}",
                        g.model, g.url
                    );
                    Arc::new(m)
                }
                Err(e) => {
                    eprintln!("tehas-obeya: {e}");
                    return ExitCode::from(78);
                }
            }
        }
    };
    let stores = match open_stores(&state) {
        Ok(s) => s,
        Err(code) => return code,
    };
    // Bound first, so a port of 0 names the one the system gave.
    let listener = match bind(&listen).await {
        Ok(l) => l,
        Err(code) => return code,
    };
    let bound = listener.local_addr().ok();
    let at = bound.map_or(listen, |a| a.to_string());
    let config = fixture_config(&at, bound, gateway.as_ref());
    let memory = Arc::new(fixture::FixtureMemory {
        inner: LocalMemory::new(Arc::clone(&stores)),
        world: Arc::clone(&world),
    });
    let app = Arc::new(
        App::new(
            config,
            Arc::new(FixtureIndustry(Arc::clone(&world))),
            model,
            memory,
            stores,
            None,
        )
        .with_fixture(world, FIXTURE_DELAY),
    );
    if let Err(e) = fixture::seed(&app, false) {
        eprintln!("tehas-obeya: the fixture could not be seeded: {e}");
        return ExitCode::from(1);
    }
    eprintln!(
        "tehas-obeya: the fixture serves http://{at}/f/{}/",
        fixture::FACTORY
    );
    app.serve(listener).await;
    ExitCode::SUCCESS
}

#[tokio::main]
async fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match parse(&args) {
        Ok(Serve::Real {
            config,
            state,
            secrets,
        }) => serve_real(config, state, secrets).await,
        Ok(Serve::Fixture {
            state,
            listen,
            gateway,
            live,
        }) => {
            if live {
                obeya::assets::set_live();
                eprintln!(
                    "tehas-obeya: the pages are read live from {}",
                    env!("CARGO_MANIFEST_DIR")
                );
            }
            serve_fixture(state, listen, gateway).await
        }
        Err(e) => {
            eprintln!("{e}");
            ExitCode::from(64)
        }
    }
}
