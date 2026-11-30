//! Claim shape: what a claim lends when it is a module's `Injects`
//! ([`ClaimShape::Lent`]), and what a claim leaf names ([`ClaimLeaf`]).
//!
//! What a system takes for a claim is module-aware: see
//! [`Claim`](crate::Claim) in `container/operators/resources/read.rs`. The status of a claim list is
//! [`OpDesc`](crate::OpDesc) in `container/operators/resources/info.rs`.

use crate::container::data::instance::slot::{DataPart, Part, Slot, StatePart};
use crate::container::data::{DataInfo, Dyn, DynObject, Get, Mut, State, StateValueMut};
use crate::container::operators::resources::info::ClaimDesc;

/// Structural claim node.
pub trait ClaimShape {
    /// What a caller lends when this claim is a module's `Injects`: the
    /// slots of the injected data (`&Slot<P>` / `&mut Slot<P>`).
    type Lent<'a>
    where
        Self: 'a;
}

impl ClaimShape for () {
    type Lent<'a>
        = ()
    where
        Self: 'a;
}

/// What a claim leaf names: a data and the part of its [`Slot`] it reads.
///
/// `P` reads the data, [`State`]`<P>` (`*P::T`) reads its state.
#[doc(hidden)]
pub trait ClaimLeaf {
    /// The data whose slot is read.
    type Data: DataInfo;
    /// The part of that slot.
    type Part: Part<Self::Data>;
}

// Generics: `P` data. `Id::T` reads the data itself.
impl<P: DataInfo> ClaimLeaf for P {
    type Data = P;
    type Part = DataPart;
}

// Generics: `P` data. `*Id::T` reads the value of the data's state: the
// state is kept ([`StateValueMut`]).
impl<P: DataInfo<State: StateValueMut>> ClaimLeaf for State<P> {
    type Data = P;
    type Part = StatePart;
}

// Generics: `P` claim leaf ([`ClaimLeaf`]).
impl<P: ClaimLeaf> ClaimShape for Get<P> {
    type Lent<'a>
        = &'a Slot<P::Data>
    where
        Self: 'a;
}

// Generics: `P` claim leaf ([`ClaimLeaf`]).
impl<P: ClaimLeaf> ClaimShape for Mut<P> {
    type Lent<'a>
        = &'a mut Slot<P::Data>
    where
        Self: 'a;
}

// Generics: `A` left claim, `C` right claim.
impl<A, C> ClaimShape for (A, C)
where
    A: ClaimShape,
    C: ClaimShape,
{
    type Lent<'a>
        = (A::Lent<'a>, C::Lent<'a>)
    where
        Self: 'a;
}

// Generics: `T` wrapper ([`ClaimDesc`]).
impl<T> ClaimShape for T
where
    T: ClaimDesc,
    T::Inner: ClaimShape,
{
    type Lent<'a>
        = <T::Inner as ClaimShape>::Lent<'a>
    where
        Self: 'a;
}

// As a module's inject, `Get<Dyn<P, V>>` is lent as `&V`: the caller passes
// its concrete value and the call coerces it.
// Generics: `P` data, `V` view ([`DynObject`]).
impl<P, V: ?Sized> ClaimShape for Get<Dyn<P, V>>
where
    V: DynObject<'static>,
{
    type Lent<'a>
        = &'a V
    where
        Self: 'a;
}

// Generics: `P` data, `V` view ([`DynObject`]).
impl<P, V: ?Sized> ClaimShape for Mut<Dyn<P, V>>
where
    V: DynObject<'static>,
{
    type Lent<'a>
        = &'a mut V
    where
        Self: 'a;
}
