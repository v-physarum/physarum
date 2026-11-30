//! Starting a pipeline: `query()`, the empty tip, and the init system.

pub(crate) mod info;
pub(crate) mod start;
pub(crate) mod step;

pub use info::StartDesc;
pub use start::Query;
pub use step::{ErrorCode, Init};
