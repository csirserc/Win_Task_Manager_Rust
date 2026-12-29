//! Pure-Rust domain model and metrics logic for Rust Task Manager.
//!
//! This crate deliberately has no Windows dependencies so that snapshot
//! math, history buffers, formatting, sorting, and tree building can be
//! unit-tested anywhere.

pub mod history;
pub mod process_tree;
pub mod types;
pub mod units;

pub use history::{GlobalHistory, GlobalSample, ProcHistory, ProcPoint};
pub use process_tree::{ProcessTree, build_process_tree};
pub use types::*;
