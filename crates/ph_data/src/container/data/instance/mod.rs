//! The instance of a module: its state, the slot of a data, what a data
//! owns for its provides, and the borrows of one call.

pub(crate) mod lend;
pub(crate) mod owned;
pub(crate) mod slot;

pub use owned::{Nested, Owned};
pub use slot::Slot;
