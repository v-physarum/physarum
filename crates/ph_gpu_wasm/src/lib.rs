//! The WASM platform of `ph_gpu`: the resources and the calls that make
//! and release them.
//!
//! TODO: the owner has not defined the purpose of this crate past the life
//! cycle of a device and a buffer.
//!
//! A handle is a pair of numbers, the state of a resource bean of
//! `ph_gpu`: no pointer is kept. On `wasm32` the host is the browser,
//! reached through the imports in `web`: they take serials and counts, no
//! memory. On any other target the host is a reference that keeps the
//! resources in memory and records the calls, for tests.

mod backend;
mod resources;
mod serial;

#[cfg(not(target_arch = "wasm32"))]
mod native;
#[cfg(target_arch = "wasm32")]
mod web;

#[cfg(not(target_arch = "wasm32"))]
use native as host;
#[cfg(target_arch = "wasm32")]
use web as host;

#[cfg(not(target_arch = "wasm32"))]
pub use backend::ReferenceBackend;
#[cfg(target_arch = "wasm32")]
pub use backend::WasmBackend;
pub use resources::{Buffer, Device};

/// The session of the browser platform.
#[cfg(target_arch = "wasm32")]
pub type Session = ph_gpu::Session<WasmBackend>;

/// The session of the reference platform.
#[cfg(not(target_arch = "wasm32"))]
pub type Session = ph_gpu::Session<ReferenceBackend>;

/// What the reference platform recorded, for tests.
#[cfg(not(target_arch = "wasm32"))]
pub mod reference {
    pub use crate::native::{Call, Live, calls, fail_next_buffer, live, reset};
}
