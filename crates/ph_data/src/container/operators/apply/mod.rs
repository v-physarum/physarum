//! Operators: a data with a pipeline of its own that a module runs as one
//! entry of the module's pipeline (`.apply`), with no slot kept for it.

pub(crate) mod info;
pub(crate) mod operator;
pub(crate) mod step;

pub use info::Applies;
pub use operator::{Applied, Operator};
pub use step::ApplyStep;
