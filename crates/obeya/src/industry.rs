//! Industry's adapters: `http` asks industry over HTTP, and `read` reads
//! its answers. The port, the trait and `On`, is obeya-port's. The `pub use`
//! lines of the port and the outcomes are tehas-e2e's face (its paths
//! `obeya::industry::{Fail, Industry, On}`); Obeya's own code names them by
//! their crates.

pub mod http;
pub mod read;

pub use http::HttpIndustry;

pub use obeya_core::outcomes::Fail;
pub use obeya_port::industry::{Industry, On};
