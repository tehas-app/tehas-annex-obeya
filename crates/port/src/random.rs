//! The secure random source, as Obeya asks it: bytes nobody can guess, for
//! a session id, a chat id or a file's id. The program answers it with the
//! system's source; a test can pin what it gives.

/// Bytes from a secure source.
pub trait Random: Send + Sync {
    /// Fills `bytes`, or fails: a source that cannot answer is never stood
    /// in for by a weaker one.
    fn fill(&self, bytes: &mut [u8]) -> Result<(), Failed>;
}

/// The source could not give its bytes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Failed;
