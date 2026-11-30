//! The state of a data: [`StateValue`] and the ways to name one.
//!
//! A data names its state in [`DataInfo::State`](crate::DataInfo::State),
//! and every state goes through [`StateValue`]. A state that is kept also
//! implements [`StateValueMut`].
//!
//! - [`Persist`](crate::Persist)`<T>`: the property `T` is kept in the instance.
//! - [`Virtual`]`<T>`: the property `T` is computed on every read; nothing
//!   is kept.
//! - [`NoState`]: the data owns no state.

use crate::container::data::property::{Counts, Primitive, Property, PropertyKind, TrackedState};
use crate::container::operators::build::built::{PipelineError, Valid};
use crate::container::operators::filter::ast::shape::{Flag, Yes};
use crate::container::operators::init::step::ErrorCode;
use crate::container::operators::resources::info::OpOk;
use core::marker::PhantomData;
use core::ops::Deref;

/// The state of a data, read-only: every state.
pub trait StateValue: Sized {
    /// The value: what the init function returns.
    type Value;
    /// The kind of what it holds ([`PropertyKind`]).
    type Kind: PropertyKind;
    /// Whether a filter can scan the changes of this state (`X::MUT`):
    /// `Valid` for a kept state of a tracked property, `PipelineError<10>`
    /// for any other.
    type Scan;
    /// Whether a data with this state can be applied as an operator, which
    /// has no slot to keep a state in: `Valid` for [`NoState`],
    /// `PipelineError<14>` for a kept or a computed state.
    type Slotless;
    /// What a read gives for the borrow `'a` of the state.
    type Read<'a>
    where
        Self: 'a;
    /// Whether an init function that can fail suits this state: `Valid`, or
    /// `PipelineError<9>` for a state that is computed on every read.
    type TryInit;
    /// The state of a new instance. `make` runs the init function.
    ///
    /// # Errors
    /// The code of the init function, when it fails.
    fn new_value<F: FnOnce() -> Result<Self::Value, ErrorCode>>(make: F)
    -> Result<Self, ErrorCode>;
    /// A read of the value: the kept one, or what the init function `make`
    /// computes.
    fn get_value<F: FnOnce() -> Self::Value>(&self, make: F) -> Self::Read<'_>;
}

/// A state that is kept: it can be read in place and written.
pub trait StateValueMut: StateValue {
    /// Borrows the value.
    fn value_ref(&self) -> &Self::Value;
    /// Borrows the value exclusively.
    fn value_mut(&mut self) -> &mut Self::Value;
}

/// A state that is computed, not kept: `type State = Virtual<T>`.
///
/// The init function of the module returns `T`. It does not run when an
/// instance is made. It runs on every read of the value
/// ([`Run::value`](crate::Run::value)), over the claim it was stored
/// with. The state is read-only: it has no [`StateValueMut`], so a system
/// cannot claim it. Using it as a state requires
/// [`PropertyKind::VirtualStatus`] to pass [`OpOk`]; the wrapper itself
/// stores no property and imposes no bound on `T`.
/// Generics: `T` the value.
pub struct Virtual<T> {
    _markers: PhantomData<fn() -> T>,
}

// Generics: `T` the value.
impl<T> Default for Virtual<T> {
    fn default() -> Self {
        Self { _markers: PhantomData }
    }
}

// A computed state holds a primitive: nothing in it is destroyed.
// Generics: `T` the property.
impl<T: Property<Kind: PropertyKind<VirtualStatus: OpOk>>> StateValue for Virtual<T> {
    type Value = T;
    type Kind = Primitive;
    type Scan = PipelineError<10>;
    type Slotless = PipelineError<14>;
    type Read<'a>
        = T
    where
        Self: 'a;

    type TryInit = PipelineError<9>;

    fn new_value<F: FnOnce() -> Result<T, ErrorCode>>(_make: F) -> Result<Self, ErrorCode> {
        Ok(Self::default())
    }

    fn get_value<F: FnOnce() -> T>(&self, make: F) -> T {
        make()
    }
}

/// The state of a data that owns no state: `type State = NoState`.
///
/// It has no public constructor and no `Default`: an init function cannot
/// return it, so such a module takes no `.init_state`.
pub struct NoState {
    _sealed: (),
}

impl NoState {
    /// The one value: what a data with no state is read as.
    pub(crate) const NONE: Self = Self { _sealed: () };
}

impl StateValue for NoState {
    type Value = Self;
    type Kind = Primitive;
    type Scan = PipelineError<10>;
    type Slotless = Valid;
    type Read<'a> = &'a Self;

    type TryInit = Valid;

    fn new_value<F: FnOnce() -> Result<Self, ErrorCode>>(make: F) -> Result<Self, ErrorCode> {
        make()
    }

    fn get_value<F: FnOnce() -> Self>(&self, _make: F) -> &Self {
        self
    }
}

/// A state the library can make without an init function: the start value
/// of a provided data's slot.
#[doc(hidden)]
pub trait Blank {
    /// The start value.
    fn blank() -> Self;
}

// Generics: `T` state with a default.
impl<T: Default> Blank for T {
    fn blank() -> Self {
        Default::default()
    }
}

impl Blank for NoState {
    fn blank() -> Self {
        Self::NONE
    }
}

/// A state kept in the instance: `type State = Persist<T>`, with `T` a
/// [`Property`].
///
/// The init function makes the value once. A system claims it with
/// `*Id::T` / `*Id::MUT` and takes `&T` / `&mut T`. It is written only
/// through [`StateValueMut::value_mut`]; when `T` is tracked, every such
/// borrow counts as a change ([`Counts`]), otherwise the count is
/// zero-sized. A tracked state also keeps the count its last scan saw.
/// `Deref` reads the value. Generics: `T` the property.
pub struct Persist<T: Property> {
    value: T,
    changes: <T::Track as Counts>::Counter,
    seen: <T::Track as Counts>::Counter,
}

// Generics: `T` the property.
impl<T: Property> Persist<T> {
    /// A kept state holding `value`, not written yet.
    pub const fn new(value: T) -> Self {
        Self { value, changes: <T::Track as Counts>::START, seen: <T::Track as Counts>::START }
    }
}

// Generics: `T` the property.
impl<T: Property + Default> Default for Persist<T> {
    fn default() -> Self {
        Self::new(T::default())
    }
}

// Generics: `T` the property.
impl<T: Property> Deref for Persist<T> {
    type Target = T;

    fn deref(&self) -> &T {
        &self.value
    }
}

// Generics: `T` the property.
impl<T: Property> StateValue for Persist<T> {
    type Value = T;
    type Kind = T::Kind;
    type Scan = <T::Track as Flag>::If<Valid, PipelineError<10>>;
    type Slotless = PipelineError<14>;
    type Read<'a>
        = &'a T
    where
        Self: 'a;

    type TryInit = Valid;

    fn new_value<F: FnOnce() -> Result<T, ErrorCode>>(make: F) -> Result<Self, ErrorCode> {
        make().map(Self::new)
    }

    fn get_value<F: FnOnce() -> T>(&self, _make: F) -> &T {
        &self.value
    }
}

// Generics: `T` the property.
impl<T: Property> StateValueMut for Persist<T> {
    #[inline]
    fn value_ref(&self) -> &T {
        &self.value
    }

    // The one way to write the value: a borrow for writing counts as a
    // write.
    #[inline]
    fn value_mut(&mut self) -> &mut T {
        <T::Track as Counts>::bump(&mut self.changes);
        &mut self.value
    }
}

// Only a kept property is written, so only `Persist` is tracked.
// Generics: `T` tracked property.
impl<T: Property<Track = Yes>> TrackedState for Persist<T> {
    #[inline]
    fn scan(&mut self) -> bool {
        let moved = self.seen != self.changes;
        self.seen = self.changes;
        moved
    }
}
