//! The wall clock, read here and in main.rs only. Everything else is handed
//! a clock, so tests can set the time.

/// Milliseconds since the epoch, 0 before it.
pub fn now_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| i64::try_from(d.as_millis()).unwrap_or(i64::MAX))
}
