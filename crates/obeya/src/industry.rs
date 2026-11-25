//! tehas-e2e's face (its paths `obeya::industry::{Fail, Industry, On,
//! HttpIndustry, read}`), while the crates split: the outcomes are
//! obeya-core's, the port obeya-port's and the adapter obeya-adapters'.
//! Obeya's own code names them by their crates.

pub use obeya_adapters::industry::{http::HttpIndustry, read};
pub use obeya_core::outcomes::Fail;
pub use obeya_port::industry::{Industry, On};
