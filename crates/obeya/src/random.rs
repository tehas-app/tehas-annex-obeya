//! The system's secure random source, read here only. Everything else is
//! handed an `obeya_port::random::Random`, so a test can pin what it gives.

use obeya_port::random::{Failed, Random};

/// `ring`'s system source: the operating system's secure random bytes.
pub struct System;

impl Random for System {
    fn fill(&self, bytes: &mut [u8]) -> Result<(), Failed> {
        use ring::rand::SecureRandom as _;
        ring::rand::SystemRandom::new()
            .fill(bytes)
            .map_err(|_| Failed)
    }
}

/// `N` random bytes from the secure source `from`.
pub(crate) fn bytes<const N: usize>(from: &dyn Random) -> Result<[u8; N], String> {
    let mut bytes = [0u8; N];
    from.fill(&mut bytes)
        .map_err(|_| "the secure random source failed".to_owned())?;
    Ok(bytes)
}

/// 32 random bytes from `from` as base64url: a session id nobody can guess.
pub(crate) fn id(from: &dyn Random) -> Result<String, String> {
    use base64::Engine as _;
    bytes::<32>(from).map(|b| base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(b))
}
