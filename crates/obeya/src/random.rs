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
