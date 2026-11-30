//! Data and event descriptors.
//!
//! `impl_data!` and `impl_property!` write the impls, and the derives of
//! `ph_derive` expand to them. A derive emits **only** [`DataInfo`],
//! [`At`] (per `Entries` slot), [`Property`], and later `ProxyInfo` for
//! `#[config(type = proxy)]` — never `Query` / `Setup` /
//! `StartDesc` / `Module` / steps (design: Derive + Proxy).
//!
//! [`DataInfo`] / [`EventInfo`] (and later `ProxyInfo`) are **meta** traits
//! (rule 14): do not add methods or associated types without owner approval.
//! Entry points such as [`Query`](crate::container::operators::init::Query) stay on separate
//! traits.

mod declare;
pub(crate) mod info;
pub mod instance;
pub(crate) mod property;
pub(crate) mod provide;
pub(crate) mod state;
pub(crate) mod view;

pub use info::{DataInfo, EventInfo, Info, ProvidesDesc};
pub use property::{
    Buffer, Counts, Filter, Primitive, Property, PropertyKind, PropertyValue, TrackedState, Version,
};
pub use provide::{
    At, Exclusive, FromParent, Module, OfInject, OfParent, OfProvide, Provided, Shared, Unmarked,
};
pub use state::{Blank, NoState, Persist, StateValue, StateValueMut, Virtual};
pub use view::{Dyn, DynObject, Entry, Get, Marker, Mut, State};
