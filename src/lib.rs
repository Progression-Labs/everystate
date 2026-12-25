//! everystate: a TLA+ model checker (TLC-compatible). The core is free of direct file-system, clock
//! and process access (see `host`), so it also builds for WebAssembly.

/// A hash of the source this build was made from, which changes with any edit to the checker: what a
/// caller that keeps a check's results writes beside them, to know when another checker made them.
pub const SOURCES: &str = env!("EVERYSTATE_SOURCES");

/// The compiler this build was made with, as `rustc -V` names it: the same source built by another
/// one is another checker, so it belongs beside `SOURCES`.
pub const TOOLCHAIN: &str = env!("EVERYSTATE_TOOLCHAIN");

pub mod ast;
pub mod bundled;
pub mod cfg;
pub mod checker;
pub mod cli;
pub mod community;
pub mod compile;
pub mod conform;
pub mod eval;
pub mod host;
pub mod intern;
pub mod lexer;
pub mod liveness;
pub mod model;
pub mod modules;
#[cfg(not(target_arch = "wasm32"))]
pub mod par;
pub mod parser;
pub mod pcal;
pub mod pprint;
pub mod simulate;
pub mod stdlib;
pub mod stepcache;
pub mod stepstats;
pub mod tshash;
pub mod value;
#[cfg(target_arch = "wasm32")]
pub mod wasm;
