//! `tehas-obeya`: a factory's big room.
//!
//! `serve` reads its config, its gateway key and industry's key, refuses to
//! start with any of them missing or malformed (78), then serves the API
//! and the bridge fragment. The pages it used to serve were ripped out for
//! the 2.0 alpha line; the shell that shows the work is industry's.

mod older;

use std::collections::BTreeMap;
use std::io::Write as _;
use std::net::SocketAddr;
use std::path::PathBuf;
use std::pin::Pin;
use std::process::ExitCode;
use std::sync::{Arc, mpsc};
use std::task::{Context, Waker};
use std::time::Duration;

use obeya::config::{self, Config, MemoryKind};
use obeya::fixture::{self, FixtureIndustry, FixtureModel, World};
use obeya::secrets::{GATEWAY_KEY_FILE, OBEYA_KEY};
use obeya::web::App;
use obeya_adapters::gateway::Gateway;
use obeya_adapters::industry::http::HttpIndustry;
use obeya_adapters::industry::link::Keeper;
use obeya_adapters::industry::needs::{Declaration, NEEDS};
use obeya_adapters::memory::{LocalMemory, VipuneMemory};
use obeya_core::decide::apis::{ApiVersion, fits};
use obeya_port::Secret;
use obeya_port::memory::Memory;
use obeya_port::model::Model;
use obeya_port::store::Store;
use obeya_store::SqliteStore;
use tokio::signal::unix::{Signal, SignalKind, signal};

/// The usage, built from the names it states, so it cannot drift from them.
fn usage() -> String {
    format!(
        "usage: tehas-obeya serve --config FILE --state DIR --secrets DIR
       tehas-obeya serve --fixture --state DIR [--listen ADDR]
                         [--gateway URL --pool NAME --model ID --secrets DIR]
       tehas-obeya requires --json
  serve   the Obeya API and the bridge fragment
          --config   its config.json, written by industry
          --state    where it keeps the people's chats, mode 0700
          --secrets  the secrets as files: {GATEWAY_KEY_FILE}
          --fixture  the sample world instead of industry, for tests
          --listen   where the fixture listens (default {FIXTURE_LISTEN})
          --gateway  with --fixture: the chats and helpers ask this model
                     gateway, in --pool, for --model, with the key in
                     --secrets, instead of the canned answers
  requires --json
          the industry API versions this Obeya needs and serves, as one
          JSON line: what its release's requires asset holds
  Industry's key for Obeya is {OBEYA_KEY} in the environment, never
  on a command line.
exit: 0 done, 1 failed, 64 bad argument, 78 a setting or secret missing or wrong,
      or a store written by a newer Obeya"
    )
}

/// The state folder: `older` takes it too.
const STATE: &str = "--state";
const FIXTURE_LISTEN: &str = "127.0.0.1:8766";
const FIXTURE_DELAY: Duration = Duration::from_millis(800);
/// How long a stop lets the open requests and the background work finish.
const STOP_GRACE: Duration = Duration::from_secs(9);
/// How long after the watch sees SIGTERM it ends the process, whatever
/// still runs (`watch_stop`). Past the grace, so a stop whose work yields
/// ends by itself. The rest of the 10 s is for the watch to see SIGTERM and
/// for the process to end.
const STOP_LIMIT: Duration = Duration::from_millis(9500);

/// What the command line asks.
#[derive(Debug, PartialEq, Eq)]
enum Verb {
    Serve(Serve),
    /// `requires --json`: print the declaration and exit.
    Requires,
}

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

fn parse(args: &[String]) -> Result<Verb, String> {
    match args {
        [verb, rest @ ..] if verb == "serve" => parse_serve(rest).map(Verb::Serve),
        [verb, flag] if verb == "requires" && flag == "--json" => Ok(Verb::Requires),
        _ => Err(usage()),
    }
}

fn parse_serve(rest: &[String]) -> Result<Serve, String> {
    let mut flags: BTreeMap<&str, &str> = BTreeMap::new();
    let mut fixture = false;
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
            f @ ("--config" | STATE | "--secrets" | "--listen" | "--gateway" | "--pool"
            | "--model") => f,
            _ => return Err(usage()),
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
            gateway,
            state: need(STATE)?,
            listen: flags
                .get("--listen")
                .map_or(FIXTURE_LISTEN, |v| v)
                .to_owned(),
        });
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
        state: need(STATE)?,
        secrets: need("--secrets")?,
    })
}

struct Ready {
    config: Config,
    gateway_key: String,
    obeya_key: String,
}

/// What is wrong with the settings and the secrets, every problem at
/// once: the config's, each API version industry serves that does not fit
/// what this Obeya needs (`NEEDS`), and each secret's.
fn ready(config: &std::path::Path, secrets: &std::path::Path) -> Result<Ready, Vec<String>> {
    let mut problems = Vec::new();
    let at = config.display().to_string();
    let config = config::load(config).map_err(|p| problems.extend(p)).ok();
    if let Some(c) = &config {
        problems.extend(misfits(&at, &c.industry_apis, NEEDS));
    }
    let gateway_key = obeya::secrets::group_secret(&secrets.join(GATEWAY_KEY_FILE))
        .map_err(|e| problems.push(e))
        .unwrap_or_default();
    let obeya_key = obeya::secrets::obeya_key()
        .map_err(|e| problems.push(e))
        .unwrap_or_default();
    match config {
        Some(config) if problems.is_empty() => Ok(Ready {
            config,
            gateway_key,
            obeya_key,
        }),
        _ => Err(problems),
    }
}

/// Each API that `needs` names and industry does not serve as it needs it,
/// by `served`, the config's `industry_apis`, said with the config's path.
fn misfits(
    at: &str,
    served: &BTreeMap<String, ApiVersion>,
    needs: &[(&str, ApiVersion)],
) -> Vec<String> {
    fits(served, needs)
        .err()
        .unwrap_or_default()
        .iter()
        .map(|m| format!("{at}: industry_apis: {m}"))
        .collect()
}

/// The stores, brought to this Obeya's schema, with any turn a restart cut
/// short marked as failed, so no chat stays busy. A store a newer Obeya
/// wrote is a setting to fix (78), not a fault. The state folder is held from
/// before they open until the process ends (`obeya_store::serves`).
fn open_stores(state: &std::path::Path) -> Result<Arc<dyn Store>, ExitCode> {
    let not_open = |e: obeya_store::OpenError| {
        eprintln!("tehas-obeya: {e}");
        ExitCode::from(if e.newer { 78 } else { 1 })
    };
    match obeya_store::serves(state).map_err(not_open)? {
        Some(held) => std::mem::forget(held),
        None => {
            return Err(failed(
                "somebody's older chats are being opened by hand, or looked at: Obeya starts \
                 once that has ended",
            ));
        }
    }
    let stores = SqliteStore::open(state, obeya::clock::now_ms).map_err(not_open)?;
    for note in stores.said() {
        eprintln!("tehas-obeya: {note}");
    }
    if let Err(e) = stores.says_by_hand(|note| eprintln!("tehas-obeya: {note}")) {
        eprintln!("tehas-obeya: what was opened by hand could not be read: {e}");
    }
    match obeya::turn::recover(&stores, obeya::clock::now_ms()) {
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

/// A failure that is not a setting, said: exit 1.
fn failed(e: impl std::fmt::Display) -> ExitCode {
    eprintln!("tehas-obeya: {e}");
    ExitCode::from(1)
}

/// The stop industry's unit sends, SIGTERM, set to be heard before the
/// stores open, so a stop while Obeya starts is a stop, not a kill. One
/// that cannot be set is a failure that is not a setting. Once set it stays
/// set, so a second SIGTERM is heard and ignored.
fn terminated() -> Result<Signal, ExitCode> {
    signal(SignalKind::terminate()).map_err(failed)
}

/// For a stop that the app's runtime can't end. Work that never yields can
/// hold every worker, and then nothing there hears SIGTERM or keeps time.
/// It also holds the runtime's drop, after the serve. So a thread with a
/// runtime of its own, which runs no other work, hears SIGTERM too, sleeps,
/// and ends the process with 0. Work still running is cut off as by a
/// crash. `docs/architecture.md` says what can delay the exit. A stop that
/// ends by itself returns from `main` first. Returns once the watch is
/// listening; a watch that can't be set up is a failure, not a setting.
fn watch_stop() -> Result<(), ExitCode> {
    let (ready, set) = mpsc::channel();
    std::thread::Builder::new()
        .name("stop-watch".into())
        .spawn(move || {
            let runtime = tokio::runtime::Builder::new_current_thread()
                .enable_io() // the signal driver needs it
                .build();
            let failure = runtime.map_err(failed).and_then(|runtime| {
                runtime.block_on(async {
                    let mut term = terminated()?;
                    let _ = ready.send(Ok(()));
                    term.recv().await;
                    // Only the sleep and the exit from here, in this poll:
                    // dropping `term` or the runtime, a lock, an allocation
                    // or another thread could hold the exit up with no
                    // limit.
                    std::thread::sleep(STOP_LIMIT);
                    std::process::exit(0)
                })
            });
            let _ = ready.send(failure);
        })
        .map_err(failed)?;
    set.recv().unwrap_or_else(|e| Err(failed(e)))
}

/// Whether `stop` has come already: polled once, never waited for.
fn come(stop: Pin<&mut impl Future<Output = ()>>) -> bool {
    stop.poll(&mut Context::from_waker(Waker::noop()))
        .is_ready()
}

/// Serves until `stop`, then lets what is open finish within `STOP_GRACE`:
/// done, 0. A stop that came while Obeya started ends the serve at once.
/// `watch_stop` ends the process when this, or the runtime's drop after it,
/// takes too long.
async fn served(
    app: Arc<App>,
    listener: tokio::net::TcpListener,
    stop: impl Future<Output = ()>,
) -> ExitCode {
    app.serve(listener, stop, STOP_GRACE).await;
    ExitCode::SUCCESS
}

async fn serve_real(
    config: PathBuf,
    state: PathBuf,
    secrets: PathBuf,
    stop: impl Future<Output = ()>,
) -> ExitCode {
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
        MemoryKind::Local => Arc::new(LocalMemory::new(stores.clone())),
        MemoryKind::Vipune => Arc::new(VipuneMemory::new(
            stores.clone(),
            PathBuf::from(VipuneMemory::PROGRAM),
            obeya::secrets::scrubbed,
        )),
    };
    let listen = o.listen;
    let app = Arc::new(
        App::new(
            r.config,
            Arc::new(industry),
            |i| Arc::new(Keeper::new(i)),
            Arc::new(model),
            memory,
            stores,
            Some(Secret::new(r.obeya_key)),
        )
        .with_door(obeya::web::Door {
            key: obeya_adapters::industry::http::KEY_HEADER,
            session: obeya_adapters::industry::http::SESSION_HEADER,
            framed: obeya_adapters::industry::http::FRAMED_HEADER,
            relay: obeya_adapters::industry::http::RELAY_HEADER,
        }),
    );
    let listener = match bind(&listen.to_string()).await {
        Ok(l) => l,
        Err(code) => return code,
    };
    served(app, listener, stop).await
}

/// The fixture's own config, served where it was bound. Its model is the
/// fixture's, or the gateway `--gateway` names.
fn fixture_config(at: &str, bound: Option<SocketAddr>, gateway: Option<&RealModel>) -> Config {
    let mut config = fixture::site(at, bound);
    if let Some(g) = gateway {
        config.gateway_url.clone_from(&g.url);
        config.obeya.pool.clone_from(&g.pool);
        config.obeya.model.clone_from(&g.model);
    }
    config
}

async fn serve_fixture(
    state: PathBuf,
    listen: String,
    gateway: Option<RealModel>,
    stop: impl Future<Output = ()>,
) -> ExitCode {
    let world = Arc::new(World::new());
    let model: Arc<dyn Model> = match &gateway {
        None => Arc::new(FixtureModel(Arc::clone(&world))),
        Some(g) => {
            let made = obeya::secrets::group_secret(&g.secrets.join(GATEWAY_KEY_FILE))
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
    // A stop that came while the stores opened ends the start here, before
    // the fixture binds and seeds: its seed is many writes, each its own
    // sync to disk, that would only hold the stop up.
    let mut stop = std::pin::pin!(stop);
    if come(stop.as_mut()) {
        return ExitCode::SUCCESS;
    }
    // Bound first, so a port of 0 names the one the system gave.
    let listener = match bind(&listen).await {
        Ok(l) => l,
        Err(code) => return code,
    };
    let bound = listener.local_addr().ok();
    let at = bound.map_or(listen, |a| a.to_string());
    let config = fixture_config(&at, bound, gateway.as_ref());
    let memory = Arc::new(fixture::FixtureMemory {
        inner: LocalMemory::new(stores.clone()),
        world: Arc::clone(&world),
    });
    let app = Arc::new(
        App::new(
            config,
            Arc::new(FixtureIndustry(Arc::clone(&world))),
            |i| Arc::new(Keeper::new(i)),
            model,
            memory,
            stores,
            None,
        )
        .with_fixture(Arc::clone(&world), FIXTURE_DELAY),
    );
    if let Err(e) = fixture::seed(&world, &*app.stores, &*app.memory, false, app.now()) {
        eprintln!("tehas-obeya: the fixture could not be seeded: {e}");
        return ExitCode::from(1);
    }
    eprintln!("tehas-obeya: the fixture serves http://{at}");
    served(app, listener, stop).await
}

/// `requires --json`: the declaration, one line and its newline, on
/// stdout. It reads no config, secret or environment: `main` answers it
/// before any runtime is built, so not even the runtime's settings reach it.
fn requires() -> ExitCode {
    let written = Declaration::now()
        .line()
        .map_err(|e| e.to_string())
        .and_then(|line| {
            let mut out = std::io::stdout().lock();
            writeln!(out, "{line}")
                .and_then(|()| out.flush())
                .map_err(|e| e.to_string())
        });
    match written {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("tehas-obeya: {e}");
            ExitCode::from(1)
        }
    }
}

/// Reads the verb first: `older`, which has a usage of its own, `requires`
/// and a bad argument are answered before any runtime is built. Only `serve`
/// builds one, the runtime `#[tokio::main]` would give (a thread per core,
/// all its drivers), and drops it after the serve.
fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if let Some((_, rest)) = args.split_first().filter(|(verb, _)| *verb == "older") {
        return match older::run(rest) {
            Ok(()) => ExitCode::SUCCESS,
            Err(older::Ended::Asked) => ExitCode::from(64),
            Err(older::Ended::Refused) => ExitCode::from(1),
        };
    }
    let serve = match parse(&args) {
        Ok(Verb::Serve(s)) => s,
        Ok(Verb::Requires) => return requires(),
        Err(e) => {
            eprintln!("{e}");
            return ExitCode::from(64);
        }
    };
    match tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
    {
        Ok(runtime) => runtime.block_on(serve_until_stopped(serve)),
        Err(e) => failed(e),
    }
}

/// The serve, with the stop watched and SIGTERM heard from the start.
async fn serve_until_stopped(serve: Serve) -> ExitCode {
    // The watch listens first: a SIGTERM that comes before the app's own
    // listener is set up is then still bounded by the watch.
    if let Err(code) = watch_stop() {
        return code;
    }
    let mut term = match terminated() {
        Ok(t) => t,
        Err(code) => return code,
    };
    let stop = async move {
        term.recv().await;
    };
    match serve {
        Serve::Real {
            config,
            state,
            secrets,
        } => serve_real(config, state, secrets, stop).await,
        Serve::Fixture {
            state,
            listen,
            gateway,
        } => serve_fixture(state, listen, gateway, stop).await,
    }
}

#[cfg(test)]
mod tests {
    use super::{ApiVersion, FIXTURE_LISTEN, Serve, Verb, misfits, parse};

    /// Each start case of a version industry serves, against needs with a
    /// minor above 0, as `NEEDS` has for obeya: a lower minor, another
    /// major above or below and an absent API are each one problem, said
    /// with the path; a higher minor and an equal one fit.
    #[test]
    fn each_misfit_is_one_problem_with_the_path() {
        let needs = [
            ("gateway", ApiVersion::new(2, 0)),
            ("obeya", ApiVersion::new(2, 1)),
        ];
        let served = |obeya: Option<ApiVersion>| {
            let mut m: std::collections::BTreeMap<String, ApiVersion> =
                [("gateway".to_owned(), ApiVersion::new(2, 0))].into();
            if let Some(v) = obeya {
                m.insert("obeya".to_owned(), v);
            }
            m
        };
        for fit in [ApiVersion::new(2, 1), ApiVersion::new(2, 7)] {
            assert_eq!(
                misfits("c", &served(Some(fit)), &needs),
                Vec::<String>::new()
            );
        }
        for (got, want) in [
            (
                Some(ApiVersion::new(2, 0)),
                "c: industry_apis: industry serves obeya 2.0, this Obeya needs obeya 2.1",
            ),
            (
                Some(ApiVersion::new(3, 1)),
                "c: industry_apis: industry serves obeya 3.1, this Obeya needs obeya 2.1",
            ),
            (
                Some(ApiVersion::new(1, 9)),
                "c: industry_apis: industry serves obeya 1.9, this Obeya needs obeya 2.1",
            ),
            (
                None,
                "c: industry_apis: industry does not serve obeya, this Obeya needs obeya 2.1",
            ),
        ] {
            assert_eq!(misfits("c", &served(got), &needs), [want], "{got:?}");
        }
    }

    /// `serve --fixture` without `--listen` listens at the stated default,
    /// and the default is the loopback.
    #[test]
    fn the_fixture_without_listen_takes_the_loopback_default() {
        let args = ["serve", "--fixture", "--state", "s"].map(String::from);
        assert_eq!(
            parse(&args),
            Ok(Verb::Serve(Serve::Fixture {
                state: "s".into(),
                listen: FIXTURE_LISTEN.to_owned(),
                gateway: None,
            }))
        );
        let default: std::net::SocketAddr = FIXTURE_LISTEN.parse().unwrap();
        assert!(default.ip().is_loopback(), "{default}");
    }
}
