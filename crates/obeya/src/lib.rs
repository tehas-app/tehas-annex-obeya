//! tehas-obeya: a factory's big room (spec `docs/specs/2026-11-18-obeya.md`).
//!
//! A person signs in through industry, asks how the work stands, talks it
//! through with a helper and makes the presses that move the work. Obeya
//! never touches a factory or the tracker: every read and write of a ticket
//! goes to industry's `/obeya/*` routes as the person, and every model call
//! goes through industry's gateway. What a person says stays in their own
//! store, one database per login.

// A handler's refusal is the HTTP answer itself, made once and sent as it
// is, so it rides in the Err of a Result however large it is.
#![allow(clippy::result_large_err)]

pub mod assets;
pub mod clock;
pub mod config;
pub mod debug;
pub mod fixture;
mod html;
pub mod industry;
pub mod live;
pub mod mask;
pub mod random;
pub mod secrets;
pub mod session;
pub mod tools;
pub mod turn;
pub mod web;

pub use obeya_core::{answers, decide};
pub use obeya_port::Secret;
