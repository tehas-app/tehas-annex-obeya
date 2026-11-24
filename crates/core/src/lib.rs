//! tehas-obeya's core: industry's answers and asks as types, the outcomes
//! of an ask, and the pure decisions (AGENTS rule 5) that read them. No
//! network, clock or files: the program reads, this decides, the program
//! writes.

pub mod answers;
pub mod asks;
pub mod bridge;
pub mod decide;
pub mod digest;
pub mod outcomes;
pub mod plain;
pub mod related;
