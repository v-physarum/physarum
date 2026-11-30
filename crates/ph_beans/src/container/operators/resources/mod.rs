//! Resource claims: `.inject_resources`, what a claim reads under a module,
//! and the status of a claim list.

pub(crate) mod args;
pub(crate) mod index;
pub(crate) mod info;
pub(crate) mod read;
pub(crate) mod resource;

pub use args::ClaimShape;
pub use info::{ClaimDesc, ClaimError, InjectDesc, JoinStatus, OpDesc, OpOk};
pub use read::Claim;
pub use resource::{AccSet, Idle, Live};
