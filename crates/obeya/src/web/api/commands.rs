//! The person's own commands: one added, shared or unshared, and removed.

use std::sync::Arc;

use hyper::StatusCode;
use serde::Deserialize;
use serde_json::{Value, json};

use super::super::requests::{Body, Sent};
use super::super::{App, Who, error, json_reply, ok, store_failed};
use super::{Gone, NOT_READ, R, asked, bad, once_gone};
use obeya_core::decide;
use obeya_port::store::{Command, Fail as StoreFail, Kept};

/// What the two command routes say when no command of the person's bears
/// that name.
const NO_COMMAND: &str = "There is no command of yours by that name.";

/// A command of the person's own, its name and text read as sent so the
/// route says which one does not hold; left out, `shared` is not shared.
#[derive(Deserialize)]
struct AddCommandBody {
    #[serde(default)]
    name: Sent<String>,
    #[serde(default)]
    text: Sent<String>,
    #[serde(default)]
    shared: bool,
}

pub(super) async fn add_command(app: &Arc<App>, who: &Who, f: &str, body: &Body) -> R {
    let say = format!(
        "A command needs what it does, in at most {} characters.",
        decide::commands::TEXT_CHARS
    );
    let AddCommandBody { name, text, shared } = match asked(body, NOT_READ) {
        Ok(a) => a,
        Err(r) => return r,
    };
    // A name that is not text is refused as a name that does not hold.
    let Some(name) = name
        .given()
        .filter(|n| decide::commands::is_command_name(n.trim()))
    else {
        return error(StatusCode::CONFLICT, decide::commands::NAME_RULE);
    };
    let name = name.trim();
    let Some(text) = text.given() else {
        return bad(&say);
    };
    let text = text.trim();
    if text.is_empty() || text.chars().count() > decide::commands::TEXT_CHARS {
        return bad(&say);
    }
    // From here to the answer nothing is waited for, so a request that goes
    // away does not end it halfway.
    let Some(_turn) = app.command_presses.turn(&who.owner).await else {
        return store_failed();
    };
    // The read of the person's own commands opens their file, so an
    // unopenable store is refused here, as the opening gate refused it.
    let Ok(own) = app.stores.commands(&who.owner, f) else {
        return store_failed();
    };
    if own.iter().any(|c| c.name == name) {
        return error(
            StatusCode::CONFLICT,
            "You have a command of that name already.",
        );
    }
    let c = Command {
        name: name.to_owned(),
        text: text.to_owned(),
        by: Some(who.owner.login().to_owned()),
        cid: None,
        shared,
        builtin: false,
    };
    if app
        .stores
        .save_command(&who.owner, f, &c, app.now())
        .is_err()
    {
        return store_failed();
    }
    if shared
        && app
            .stores
            .share_command(f, name, &who.owner, Some(text), app.now())
            .is_err()
    {
        return store_failed();
    }
    json_reply(StatusCode::CREATED, &json!({"command": c}))
}

/// A command shared or kept to oneself.
#[derive(Deserialize)]
struct ShareBody {
    shared: bool,
}

fn no_command() -> R {
    error(StatusCode::NOT_FOUND, NO_COMMAND)
}

/// A command that is shared no longer, its answer left open.
const UNSHARED: Gone<'static> = Gone {
    done: Value::Null,
    words: "The command is no longer shared.",
    it: "it",
};

/// A command that is deleted.
fn deleted() -> Gone<'static> {
    Gone {
        done: json!({"removed": true}),
        words: "The command is removed.",
        it: "it",
    }
}

/// Runs `work` on a command of `who`'s once the press before it has ended,
/// and where the files' work runs, as it may go through the whole copy of the
/// store: no thread that serves waits for it, and a take-over does. What it
/// goes by it reads itself, in its turn. The turn is the work's: a request
/// that goes away does not let the next one in before the work has ended.
async fn in_turn(
    app: &Arc<App>,
    who: &Who,
    work: impl FnOnce(&App, &Who) -> R + Send + 'static,
) -> R {
    let Some(turn) = app.command_presses.turn(&who.owner).await else {
        return store_failed();
    };
    let Some(place) = app.file_place().await else {
        return store_failed();
    };
    let (who, here) = (who.clone(), app.at_work.enter(&who.owner));
    app.file_task(place, move |app| {
        let (_turn, _here) = (turn, here);
        work(app, &who)
    })
    .await
}

/// Stops sharing the person's command. Whether the copy of the store from
/// before may still hold its text, None when it does not. A failure where
/// it may be shared still.
fn unshares(app: &App, who: &Who, f: &str, name: &str) -> Result<Option<Kept>, R> {
    let ended = app
        .stores
        .share_command(f, name, &who.owner, None, app.now());
    if ended.is_ok() {
        return Ok(None);
    }
    let named = |all: Result<Vec<Command>, _>| {
        all.map(|all| all.iter().filter(|c| c.name == name).count())
            .map_err(|_: StoreFail| store_failed())
    };
    // Told by whose they are: another person's may show the same login.
    let others = named(app.stores.others_commands(&who.owner, f))?;
    let is_shared = named(app.stores.shared_commands(f))? > others;
    match app.stores.left_in_copy_of(&who.owner) {
        Ok(left) if !is_shared => Ok(left),
        _ => Err(store_failed()),
    }
}

pub(super) async fn share_command(
    app: &Arc<App>,
    who: &Who,
    f: &str,
    name: &str,
    body: &Body,
) -> R {
    let (f, name) = (f.to_owned(), name.to_owned());
    match asked::<ShareBody>(body, NOT_READ) {
        Ok(ShareBody { shared }) => {
            in_turn(app, who, move |app, who| {
                shared_as(app, who, &f, &name, shared)
            })
            .await
        }
        // It changes nothing, so it waits for nobody.
        Err(r) => match app.stores.commands(&who.owner, &f) {
            Ok(own) if own.iter().any(|c| c.name == name) => r,
            Ok(_) => no_command(),
            Err(_) => store_failed(),
        },
    }
}

/// Keeps the person's command `name`, as it is now, shared or not.
fn shared_as(app: &App, who: &Who, f: &str, name: &str, shared: bool) -> R {
    // The read of the person's own commands opens their file, so an
    // unopenable store is refused here, as the opening gate refused it.
    let Ok(own) = app.stores.commands(&who.owner, f) else {
        return store_failed();
    };
    #[cfg(test)]
    app.command_presses.read.reach();
    let c = match own.into_iter().find(|c| c.name == name) {
        Some(c) => &Command { shared, ..c },
        None if shared => return no_command(),
        // Its text may be left in the copy from an earlier press.
        None => {
            let done = json!({"command": null});
            return once_gone(app, who, no_command(), Gone { done, ..UNSHARED });
        }
    };
    let is_kept = || {
        let kept = app.stores.save_command(&who.owner, f, c, app.now());
        kept.is_ok()
    };
    let done = json!({"command": c});
    if c.shared {
        if !is_kept() {
            return store_failed();
        }
        let text = Some(c.text.as_str());
        let shared = app
            .stores
            .share_command(f, &c.name, &who.owner, text, app.now());
        return shared.map_or_else(|_| store_failed(), |()| ok(&done));
    }
    // Kept as shared until it is not: the page offers what the person's own
    // row says, so a press that failed is made again, and not turned round.
    match unshares(app, who, f, &c.name) {
        Err(r) => r,
        Ok(_) if !is_kept() => store_failed(),
        Ok(None) => ok(&done),
        Ok(Some(kept)) => Gone { done, ..UNSHARED }.but_for_the_copy(kept),
    }
}

pub(super) async fn remove_command(app: &Arc<App>, who: &Who, f: &str, name: &str) -> R {
    // The opening stays ahead of the unsharing, as it was: a store that
    // cannot be opened is refused before the shared copy is taken away,
    // so no command is ever left unshared while its own row still stands.
    let Ok(..) = app.stores.own(&who.owner) else {
        return store_failed();
    };
    let (f, name) = (f.to_owned(), name.to_owned());
    in_turn(app, who, move |app, who| removed(app, who, &f, &name)).await
}

fn removed(app: &App, who: &Who, f: &str, name: &str) -> R {
    #[cfg(test)]
    app.command_presses.read.reach();
    // Unshared first: a command the person's file no longer has is never
    // left shared, and a press that fails can be pressed again.
    let left = match unshares(app, who, f, name) {
        Ok(left) => left,
        Err(r) => return r,
    };
    match (app.stores.remove_command(&who.owner, f, name), left) {
        (Ok(_), Some(kept)) => deleted().but_for_the_copy(kept),
        (Ok(true), None) => ok(&deleted().done),
        (Ok(false), None) => no_command(),
        (Err(_), _) => store_failed(),
    }
}

#[cfg(test)]
#[path = "commands/tests.rs"]
mod order;

#[cfg(test)]
mod tests {
    use bytes::Bytes;
    use serde::de::DeserializeOwned;

    use super::*;

    /// `raw` read as its route reads it: a body, then the route's type.
    fn read<T: DeserializeOwned>(raw: &str) -> Option<T> {
        Body::of(&Bytes::copy_from_slice(raw.as_bytes())).and_then(|b| b.read())
    }

    #[test]
    fn a_command_keeps_its_name_and_text_as_sent_and_is_not_shared_unless_asked() {
        let AddCommandBody { name, text, shared } =
            read(r#"{"name":"deploy","text":"Ship it.","shared":true}"#).expect("a command");
        assert_eq!(
            (name.given().as_deref(), text.given().as_deref(), shared),
            (Some("deploy"), Some("Ship it."), true)
        );
        let AddCommandBody { name, text, shared } =
            read(r#"{"name":5,"text":null}"#).expect("a command");
        assert!(matches!(
            (name, text, shared),
            (Sent::Other, Sent::Missing, false)
        ));
        assert!(read::<AddCommandBody>(r#"{"name":"deploy","text":"x","shared":"yes"}"#).is_none());
    }

    #[test]
    fn a_share_reads_shared_or_not() {
        let ShareBody { shared } = read(r#"{"shared":true}"#).expect("a share");
        assert!(shared);
        for off in [r#"{}"#, r#"{"shared":"true"}"#, r#"{"shared":null}"#] {
            assert!(read::<ShareBody>(off).is_none(), "{off}");
        }
    }
}
