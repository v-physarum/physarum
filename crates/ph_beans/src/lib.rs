//! Query pipeline for beans.
//!
//! One [`Descriptor`] carries pipeline status. A linear [`Ctx`] holds the
//! bean, the resource args, that status, and the systems. [`Setup::setup`]
//! returns [`Tick`] only when the status is [`PipelineOk`].

#![forbid(unsafe_code)]

extern crate self as ph_beans;

pub mod common;
pub mod container;

pub use common::borrow::{Ix, Off, Take};
pub use container::bean::instance::{Nested, Owned, Slot};
pub use container::bean::{
    At, BeanInfo, Dyn, DynObject, EventInfo, Filter, FromParent, Get, Info, Marker, Module, Mut,
    NoState, OfInject, OfParent, OfProvide, Persist, Primitive, Property, PropertyValue,
    ProvidesDesc, State, StateValue, StateValueMut, Virtual,
};
pub use container::bean::{Buffer, Entry};
pub use container::operators::apply::{Applied, Applies, ApplyStep, Operator};
pub use container::operators::build::{
    Built, ModuleDesc, NeedBuild, NeedInit, PipelineError, PipelineOk, Run, Setup, Tick, Update,
    Valid, WarnUnusedArgs,
};
pub use container::operators::destroy::{Destroy, OnDestroy};
pub use container::operators::filter::FilterError;
pub use container::operators::filter::ast::{And, ApplyFilter, NestOk, No, Not, On, Or, Yes};
pub use container::operators::filter::event::{
    Bit, BitIx, DeferState, EmitBit, EmitIx, EmitMask, EventBuf, EventReg, HostedBy, InReg,
    ScopeHost, SlotOf,
};
pub use container::operators::filter::event::{EventSlot, NoBit};
pub use container::operators::init::ErrorCode;
pub use container::operators::init::{Init, Query, StartDesc};
pub use container::operators::map::{
    CarrierDesc, End, Full, Group, Head, List, MAX_MAP_SYSTEMS, MapEntry, MapList,
};
pub use container::operators::pipeline::{Context, ContextTick, Ctx, Descriptor, NoSystems, Pipe};
pub use container::operators::resources::{
    Claim, ClaimDesc, ClaimError, ClaimShape, Idle, InjectDesc, Live, OpDesc, OpOk,
};
