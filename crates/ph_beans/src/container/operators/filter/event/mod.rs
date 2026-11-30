//! Events: emit bits and masks, the walk of an emit, deferred events, and
//! `.forward` to the pipeline of a child.

pub(crate) mod deferred;
pub(crate) mod emit;
pub(crate) mod eval;
pub(crate) mod forward;
pub(crate) mod mask;
pub(crate) mod walk;

pub use deferred::{DeferState, EventBuf};
pub use eval::{Collect, ConstMatch, EmitMask, UnionEmit};
pub use mask::{Bit, BitIx, EmitBit, EmitIx, EventReg, EventSlot, HostedBy, InReg, NoBit, SlotOf};
#[doc(hidden)]
pub use walk::ScopeHost;
