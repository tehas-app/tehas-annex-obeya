//! The person's own commands: one added, shared or unshared, and removed.

use std::sync::Arc;

use hyper::StatusCode;
use serde_json::json;

use super::super::requests::{AddCommandBody, Body, ShareBody};
use super::super::{App, Who, error, json_reply, ok, store_failed};
use super::{NOT_READ, R, asked, bad};
use obeya_core::decide;
use obeya_port::store::Command;

/// What the two command routes say when no command of the person's bears
/// that name.
const NO_COMMAND: &str = "There is no command of yours by that name.";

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
