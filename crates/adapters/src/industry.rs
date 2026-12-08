//! Industry's adapter: `http` asks industry over HTTP, and `read` reads its
//! answers; `link` keeps the stream of hints up, with its retries and
//! waits; `needs` says which of industry's API versions this Obeya needs.
//! The port, its traits and `On`, is obeya-port's.

pub mod http;
pub mod link;
pub mod needs;
pub mod read;
