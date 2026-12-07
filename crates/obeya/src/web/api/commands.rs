//! The person's own commands: one added, shared or unshared, and removed.

use std::sync::Arc;

use hyper::StatusCode;
use serde::Deserialize;
use serde_json::json;

use super::super::requests::{Body, Sent};
use super::super::{App, Who, error, json_reply, ok, store_failed};
use super::{NOT_READ, R, asked, bad};
use obeya_core::decide;
use obeya_port::store::Command;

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

pub(super) fn add_command(app: &Arc<App>, who: &Who, f: &str, body: &Body) -> R {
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
    // The read of the person's own commands opens their file, so an
    // unopenable store is refused here, as the opening gate refused it.
    let Ok(own) = app.stores.commands(&who.login, f) else {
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
        by: Some(who.login.clone()),
        cid: None,
        shared,
        builtin: false,
    };
    if app
        .stores
        .save_command(&who.login, f, &c, app.now())
        .is_err()
    {
        return store_failed();
    }
    if shared
        && app
            .stores
            .share_command(f, name, &who.login, Some(text), app.now())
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

pub(super) fn share_command(app: &Arc<App>, who: &Who, f: &str, name: &str, body: &Body) -> R {
    // The read of the person's own commands opens their file, so an
    // unopenable store is refused here, as the opening gate refused it.
    let Ok(own) = app.stores.commands(&who.login, f) else {
        return store_failed();
    };
    let Some(mut c) = own.into_iter().find(|c| c.name == name) else {
        return error(StatusCode::NOT_FOUND, NO_COMMAND);
    };
    c.shared = match asked::<ShareBody>(body, NOT_READ) {
        Ok(a) => a.shared,
        Err(r) => return r,
    };
    let shared = c.shared.then_some(c.text.as_str());
    if app
        .stores
        .save_command(&who.login, f, &c, app.now())
        .is_err()
        || app
            .stores
            .share_command(f, name, &who.login, shared, app.now())
            .is_err()
    {
        return store_failed();
    }
    ok(&json!({"command": c}))
}

pub(super) fn remove_command(app: &Arc<App>, who: &Who, f: &str, name: &str) -> R {
    // The opening stays ahead of the unsharing, as it was: a store that
    // cannot be opened is refused before the shared copy is taken away,
    // so no command is ever left unshared while its own row still stands.
    let Ok(..) = app.stores.own(&who.login) else {
        return store_failed();
    };
    // Unshared first: a command the person's file no longer has is never
    // left shared, and a press that fails can be pressed again.
    if app
        .stores
        .share_command(f, name, &who.login, None, app.now())
        .is_err()
    {
        return store_failed();
    }
    match app.stores.remove_command(&who.login, f, name) {
        Ok(true) => ok(&json!({"removed": true})),
        Ok(false) => error(StatusCode::NOT_FOUND, NO_COMMAND),
        Err(_) => store_failed(),
    }
}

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
