//! The life cycle of GPU resources: a device, then a buffer on it.
//!
//! TODO: the owner has not defined the purpose of this crate past the life
//! cycle. Submitting work and reading it back wait for systems that take
//! arguments.
//!
//! A platform crate implements [`Backend`]: it declares the handles and
//! the calls that make and destroy them. This crate declares the resource
//! beans that keep the handles, so a buffer is made after its device and
//! destroyed before it, when the session is destroyed.

#![forbid(unsafe_code)]

mod api;
mod modules;
mod session;
mod size;

pub use api::{
    BUFFER_CREATION_FAILED, Backend, DEVICE_UNAVAILABLE, INVALID_HANDLE, INVALID_LENGTH,
};
pub use modules::{Buffer, Device, Gpu};
pub use ph_beans::ErrorCode;
pub use session::Session;
pub use size::{MAX_WORDS, MIN_WORDS, Size, Words};
