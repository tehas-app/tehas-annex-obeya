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

use std::future::Future;
use std::pin::Pin;

pub mod answers;
pub mod asks;
pub mod assets;
pub mod bridge;
pub mod config;
pub mod counts;
pub mod debug;
pub mod decide;
pub mod fixture;
pub mod gateway;
pub mod industry;
pub mod live;
pub mod mask;
pub mod memory;
pub mod model;
pub mod plain;
pub mod related;
pub mod session;
pub mod skills;
pub mod store;
pub mod tools;
pub mod turn;
pub mod web;

/// A future a trait object can hand back.
pub type Fut<'a, T> = Pin<Box<dyn Future<Output = T> + Send + 'a>>;

/// The variable that holds industry's key for Obeya. Read from the
/// environment only, never from a file or a command line.
pub const OBEYA_KEY: &str = "INDUSTRY_OBEYA_KEY";

/// The gateway key Obeya uses: the millwright's, as the wizard does.
pub const GATEWAY_KEY_FILE: &str = "INDUSTRY_GATEWAY_KEY_MILLWRIGHT";

/// The shortest key industry writes.
pub const KEY_MIN: usize = 32;

/// `cmd` without any of industry's keys in its environment.
pub fn scrubbed(cmd: &mut std::process::Command) -> &mut std::process::Command {
    for (name, _) in std::env::vars_os() {
        let Some(name) = name.to_str() else { continue };
        if name.starts_with("INDUSTRY_") && name.contains("KEY") {
            cmd.env_remove(name);
        }
    }
    cmd.env_remove(OBEYA_KEY)
}

/// A key. No `Debug` and no `Display`, so it does not reach a log by
/// accident.
pub struct Secret(String);

impl Secret {
    pub fn new(s: impl Into<String>) -> Secret {
        Secret(s.into())
    }

    pub fn text(&self) -> &str {
        &self.0
    }
}

/// `bytes` as lowercase hex.
pub fn hex(bytes: &[u8]) -> String {
    const DIGITS: &[u8; 16] = b"0123456789abcdef";
    let mut s = String::with_capacity(bytes.len() * 2);
    for b in bytes {
        s.push(char::from(DIGITS[usize::from(b >> 4)]));
        s.push(char::from(DIGITS[usize::from(b & 0xf)]));
    }
    s
}

/// SHA-256 of `bytes`.
pub fn sha256(bytes: &[u8]) -> Vec<u8> {
    ring::digest::digest(&ring::digest::SHA256, bytes)
        .as_ref()
        .to_vec()
}

/// Whether two secrets are equal, in a time that says neither where they
/// differ nor how long either is: their hashes are compared, every byte.
pub fn same(a: &[u8], b: &[u8]) -> bool {
    let (a, b) = (sha256(a), sha256(b));
    let diff = a.iter().zip(&b).fold(0u8, |acc, (x, y)| acc | (x ^ y));
    std::hint::black_box(diff) == 0
}

/// Milliseconds since the epoch, 0 before it.
pub fn now_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| i64::try_from(d.as_millis()).unwrap_or(i64::MAX))
}

/// `N` random bytes from the system's secure source.
pub fn random<const N: usize>() -> Result<[u8; N], String> {
    use ring::rand::SecureRandom as _;
    let mut bytes = [0u8; N];
    ring::rand::SystemRandom::new()
        .fill(&mut bytes)
        .map_err(|_| "the system random source failed".to_owned())?;
    Ok(bytes)
}

/// 32 random bytes as base64url: a session id nobody can guess.
pub fn random_id() -> Result<String, String> {
    use base64::Engine as _;
    random::<32>().map(|b| base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(b))
}

/// `s` as HTML text, safe in an element and in a quoted attribute.
pub fn escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            c => out.push(c),
        }
    }
    out
}

/// A key's file a service reads through its group: mode 600, or 640 and
/// root's, and not empty. The error names the file, never what is in it.
pub fn group_secret(path: &std::path::Path) -> Result<String, String> {
    use std::os::unix::fs::{MetadataExt as _, PermissionsExt as _};
    let at = path.display();
    let meta = std::fs::metadata(path).map_err(|e| format!("{at}: {e}"))?;
    let (mode, uid) = (meta.permissions().mode(), meta.uid());
    if !(mode & 0o077 == 0 || (uid == 0 && mode & 0o037 == 0)) {
        return Err(format!(
            "{at}: a secret's file must be mode 600, or 640 and root's"
        ));
    }
    let text = std::fs::read_to_string(path).map_err(|e| format!("{at}: {e}"))?;
    let value = text.trim();
    if value.is_empty() {
        return Err(format!("{at}: empty"));
    }
    Ok(value.to_owned())
}
