//! tehas-obeya's ports: what Obeya asks of industry, the model, a person's
//! memory and the secure random source, in Obeya's terms, with the future
//! each call hands back and a key. The port holds no parsing. The adapters
//! and the program are above it; the answer types and the pure decisions
//! are obeya-core's, below it.

use std::future::Future;
use std::pin::Pin;

pub mod industry;
pub mod memory;
pub mod model;
pub mod random;
pub mod store;

/// A future a trait object can hand back.
pub type Fut<'a, T> = Pin<Box<dyn Future<Output = T> + Send + 'a>>;

/// A key. No `Debug` and no `Display`, so it does not reach a log by
/// accident.
pub struct Secret(String);

impl Secret {
    pub fn new(s: impl Into<String>) -> Secret {
        Secret(s.into())
    }

    /// The key's text, for the adapter that sends it and the check that
    /// compares it.
    pub fn text(&self) -> &str {
        &self.0
    }
}
