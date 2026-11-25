//! tehas-obeya's adapters: industry asked over HTTP and its answers read,
//! the model through industry's gateway, and a person's memory, local or
//! through vipune. Each answers its port in obeya-port; the program composes
//! them in its main.rs, and its fixture reads industry's answers and keeps
//! a local memory as they do. `origin` reads an origin's parts, for
//! industry's adapter and the config's check alike.

pub mod gateway;
pub mod industry;
pub mod memory;
pub mod origin;
