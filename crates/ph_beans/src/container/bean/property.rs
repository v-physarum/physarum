//! Properties: the named values a state holds.
//!
//! A state does not hold a raw value. It holds a property: a named type,
//! often a newtype (`struct Fuel(u32);`), that says what it holds
//! ([`Property::Value`], a [`PropertyValue`]), what kind of value it is
//! ([`Primitive`]), and whether its writes are counted
//! ([`Yes`] / [`No`]). A filter bean holds a property that is a
//! [`Filter`]. A state that owns something outside itself holds a
//! resource bean: the property is its handle, and its pipeline releases it
//! (`.release_state`).
//!
//! A property says whether its writes are counted ([`Property::Track`]).
//! `Persist<T>` keeps the count beside the value ([`Counts`]): a
//! [`Version`] for a tracked property, nothing for another. A filter names
//! a bean with a tracked state with `X::MUT` to pass when it changed since
//! a filter last looked: the state keeps the count that scan saw, too.

use crate::container::bean::state::StateValue;
use crate::container::operators::build::built::{PipelineError, Valid};
use crate::container::operators::filter::FilterError;
use crate::container::operators::filter::ast::shape::{Flag, No, Yes};
use crate::container::operators::filter::event::deferred::EventBuf;

/// What a property may hold: the primitives, and arrays of one to four of
/// them, nested. A vector is `[f32; 3]`, a matrix `[[f32; 4]; 4]`.
///
/// The library implements it; a type outside cannot.
pub trait PropertyValue: sealed::Sealed {}

// Generics: `T` a sealed value.
impl<T: sealed::Sealed> PropertyValue for T {}

mod sealed {
    use crate::container::operators::filter::event::EventBuf;

    /// The values a property may hold.
    pub trait Sealed {}

    impl Sealed for bool {}
    impl Sealed for char {}
    impl Sealed for u8 {}
    impl Sealed for u16 {}
    impl Sealed for u32 {}
    impl Sealed for u64 {}
    impl Sealed for u128 {}
    impl Sealed for usize {}
    impl Sealed for i8 {}
    impl Sealed for i16 {}
    impl Sealed for i32 {}
    impl Sealed for i64 {}
    impl Sealed for i128 {}
    impl Sealed for isize {}
    impl Sealed for f32 {}
    impl Sealed for f64 {}

    // The buffer of deferred events: the state of an event.
    impl Sealed for EventBuf {}

    // Generics: `T` element.
    impl<T: Sealed> Sealed for [T; 1] {}

    // Generics: `T` element.
    impl<T: Sealed> Sealed for [T; 2] {}

    // Generics: `T` element.
    impl<T: Sealed> Sealed for [T; 3] {}

    // Generics: `T` element.
    impl<T: Sealed> Sealed for [T; 4] {}
}

/// The kind of a property that is plain data: it owns nothing outside
/// itself.
pub struct Primitive;

/// The kind of the property that holds deferred events: [`EventBuf`]. The
/// state of an event that takes `Run::defer` holds it.
pub struct Buffer;

/// The state rules of a property kind:
/// whether it can be computed without storage.
#[doc(hidden)]
pub trait PropertyKind {
    /// Whether [`Virtual`](crate::Virtual) can use this kind as a state:
    /// [`Valid`] for a primitive, [`PipelineError<13>`] for a buffer of
    /// events.
    type VirtualStatus;
    /// Whether a state of this kind takes deferred events: [`Valid`] for
    /// a [`Buffer`], `FilterError<7>` for any other.
    type Defer;
}

impl PropertyKind for Primitive {
    type VirtualStatus = Valid;
    type Defer = FilterError<7>;
}

// A buffer is kept: a computed state has nowhere to hold the events.
impl PropertyKind for Buffer {
    type VirtualStatus = PipelineError<13>;
    type Defer = Valid;
}

/// A named value of a state: `type State = Persist<Fuel>`.
///
/// A newtype `struct Fuel(u32);` gets its impl from [`impl_property!`](crate::impl_property).
/// `#[derive(Property)]` with `#[primitive(tracked = …)]` expands to that
/// macro.
#[diagnostic::on_unimplemented(
    message = "pipeline not ready: Descriptor::Status = `PipelineError<11>` (state value `{Self}`)",
    label = "fix Descriptor::Status",
    note = "a state holds a property: a named type with `Property`, not a raw value; PipelineError<11> — docs/errors.md"
)]
pub trait Property: Sized {
    /// What the property holds.
    type Value: PropertyValue;
    /// [`Primitive`] for plain data.
    type Kind: PropertyKind;
    /// Whether its writes are counted, so a filter can scan them: `Yes` or
    /// `No`.
    type Track: Counts;
    /// The value.
    fn get_value(&self) -> &Self::Value;
    /// Replaces the value.
    fn set_value(&mut self, value: Self::Value);
}

/// A property a filter can stand on: its value says whether the filter
/// passes.
pub trait Filter: Property<Value = bool> {}

// The event buffer is the property of an event's state.
impl Property for EventBuf {
    type Value = Self;
    type Kind = Buffer;
    type Track = No;

    fn get_value(&self) -> &Self {
        self
    }

    fn set_value(&mut self, value: Self) {
        *self = value;
    }
}

/// Implements [`Property`] for a newtype: a tuple struct whose one field is
/// the value.
///
/// Arguments are passed by name: the newtype, the value it holds, and
/// whether its writes are counted (`Yes` or `No`).
///
/// ```
/// use ph_beans::{No, impl_property};
///
/// #[derive(Default)]
/// struct Fuel(u32);
///
/// impl_property!(name = Fuel, value = u32, track = No);
/// ```
#[macro_export]
macro_rules! impl_property {
    (name = $name:ty, value = $value:ty, track = $track:ty $(,)?) => {
        impl $crate::Property for $name {
            type Value = $value;
            type Kind = $crate::Primitive;
            type Track = $track;

            fn get_value(&self) -> &$value {
                &self.0
            }

            fn set_value(&mut self, value: $value) {
                self.0 = value;
            }
        }
    };
}

/// How many times a tracked state was lent for writing. It wraps: a filter
/// compares two versions for equality only.
#[doc(hidden)]
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Version(u32);

impl Version {
    /// No write yet.
    pub(crate) const START: Self = Self(0);

    /// The version after one more write.
    #[inline]
    #[must_use]
    pub(crate) const fn next(self) -> Self {
        Self(self.0.wrapping_add(1))
    }
}

/// What `Persist` keeps for [`Property::Track`] `Self`: a [`Version`] for
/// [`Yes`], nothing for [`No`], so an untracked state costs nothing.
#[doc(hidden)]
pub trait Counts: Flag {
    /// The count kept beside the value.
    type Counter: Copy + PartialEq;
    /// The count of a new state.
    const START: Self::Counter;
    /// Counts one write.
    fn bump(counter: &mut Self::Counter);
}

impl Counts for Yes {
    type Counter = Version;
    const START: Version = Version::START;

    #[inline]
    fn bump(counter: &mut Version) {
        *counter = counter.next();
    }
}

impl Counts for No {
    type Counter = ();
    const START: () = ();

    #[inline]
    fn bump(_counter: &mut ()) {}
}

/// A state that counts its writes: what `X::MUT` in a filter reads. Whether
/// a state can be scanned is a status ([`StateValue::Scan`]); this trait
/// compares the count with the cursor and moves the cursor.
#[doc(hidden)]
pub trait TrackedState: StateValue {
    /// Whether the state was written since the last scan. The scan then
    /// sees the writes counted so far: one cursor per state, kept beside
    /// the count.
    fn scan(&mut self) -> bool;
}
