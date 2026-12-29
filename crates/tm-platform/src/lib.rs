//! Windows collectors and process actions.
//!
//! All `unsafe` FFI lives in this crate. The public API exposes plain Rust
//! types from `tm-core` so the UI never links to Windows APIs directly.

#[cfg(not(windows))]
compile_error!("tm-platform currently targets Windows only");

pub mod actions;
pub mod autostart;
pub mod disk;
pub mod gpu;
pub mod network;
pub mod nt;
pub mod pdh;
pub mod process;
pub mod sampler;
pub mod services;
pub mod startup;
pub mod system;
pub mod win;

pub use sampler::SystemSampler;
