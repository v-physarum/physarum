//! The run-time part of a filter: the beans it asks.
//!
//! A bean named in a filter (`Alive::T`) is a filter bean: the value of its
//! state holds a `Filter` property, and it is read when the walk reaches
//! the system.
//!
//! A filter that asks no bean is decided at build time, as before
//! ([`Collect`](crate::container::operators::filter::event::mask::Collect)). One that asks a bean is evaluated
//! whole by [`Passes`], events and beans together: a `!` over a bean cannot
//! be folded at build time. [`Passes::ASKS`] says which of the two it is.
//!
//! The beans a filter asks, admitted to the init part.
//!
//! A filter bean is made by `Run::init` like a forwarded child, once, at
//! its first naming. [`Admits`] folds a filter over the bodies of
//! [`NodeForm`], as [`Passes`] does (rule 23).
//!
//! `X::MUT` in a filter: a scan of the changes of `X`.
//!
//! The state of `X` counts its writes: a tracked property
//! ([`Property::Track`](crate::Property::Track)). It also keeps the count
//! its last scan saw: one cursor per bean, beside the count. A scan passes
//! when the count moved, and moves the cursor. So a change is seen once, by
//! the first scan that reaches it; an instance keeps no cursors apart from
//! the states of its beans.

use crate::container::bean::info::{BeanInfo, ProvidesDesc};
use crate::container::bean::instance::slot::Slot;
use crate::container::bean::property::{Filter, TrackedState};
use crate::container::bean::state::StateValue;
use crate::container::bean::view::Mut;
use crate::container::operators::build::built::Valid;
use crate::container::operators::filter::ast::shape::{
    Asks, Here, JoinBoth, JoinEither, No, NodeForm, PairBody, Pass, Read, Scans, Skip,
};
use crate::container::operators::filter::event::forward::Lends;
use crate::container::operators::filter::event::forward::{Child, ChildDesc};
use crate::container::operators::filter::event::mask::{Collect, EmitBit, EmitIx, EmitMask};
use crate::container::operators::map::entries::Enlist;
use crate::container::operators::resources::info::{OpDesc, OpOk};
use crate::container::operators::resources::read::{Claim, Lease};
use core::borrow::Borrow;

/// Filter `Self` of module `B` passes over the borrows `R`.
///
/// Generics: `B` module, `R` its borrows.
#[doc(hidden)]
pub trait Passes<B, R> {
    /// Whether the filter has a run-time part: it asks a bean or scans a
    /// change.
    const ASKS: bool;
    /// Whether the filter passes for the events in `mask`, the beans it
    /// asks and the changes it scans. A scan moves the cursor of the bean
    /// it scans.
    fn passes(mask: EmitMask, res: &mut R) -> bool;
}

// Generics: `T` operator ([`NodeForm`]), `B` module, `R` its borrows.
impl<T, B, R> Passes<B, R> for T
where
    T: NodeForm,
    T::Body: AsPass<B, R>,
{
    const ASKS: bool = <T::Body as AsPass<B, R>>::ASKS;

    #[inline]
    fn passes(mask: EmitMask, res: &mut R) -> bool {
        <T::Body as AsPass<B, R>>::passes(mask, res)
    }
}

/// [`Passes`] of a [`NodeForm::Body`].
///
/// Two bodies can fail. A bean that is asked ([`Asks`]): it is not
/// provided by `B`, has no pipeline, its value is not `bool`, or it is not
/// read-only. A bean that is scanned ([`Scans`]): `B` does not hold it
/// under `Mut`, or its state is not tracked.
#[doc(hidden)]
#[diagnostic::on_unimplemented(
    message = "pipeline not ready: Descriptor::Status = `PipelineError<10>` (filter `{Self}`)",
    label = "fix Descriptor::Status",
    note = "a bean named in a filter with `T` is provided by `{B}`, has a pipeline, is read-only, and its state holds a `Filter` property; one named with `MUT` is held by `{B}` under `Mut` and its state is tracked; PipelineError<10> — docs/errors.md"
)]
pub trait AsPass<B, R> {
    /// Whether this body asks a bean or scans a change.
    const ASKS: bool;
    /// Whether this body passes.
    fn passes(mask: EmitMask, res: &mut R) -> bool;
}

/// Leaves that ask no bean.
pub(crate) trait AsksNone {}

impl AsksNone for Pass {}

impl AsksNone for Read {}

// Generics: `T` leaf, `B` module, `R` its borrows.
impl<T: AsksNone, B, R> AsPass<B, R> for T {
    const ASKS: bool = false;

    fn passes(_mask: EmitMask, _res: &mut R) -> bool {
        true
    }
}

// A filter bean named with `T`: a bean of `B` with a pipeline, whose state
// holds a `Filter` property. `T` is read-only, as for `.forward(P::T)`: the bean
// provides only shared entries ([`ProvidesDesc`]) and its injects take nothing
// for writing, so reading it changes nothing. It is read through the
// mechanism of `.forward` ([`Child::ask`]).
// Generics: `P` filter bean, `B` module, `R` its borrows, `V` its property.
impl<P, B, R, V> AsPass<B, R> for Asks<P>
where
    P: Child<B, R> + ProvidesDesc<ReadStatus = Valid>,
    P::Injects: OpDesc<B, Writes = No>,
    P::State: StateValue<Value = V>,
    V: Filter,
    for<'a> <P::State as StateValue>::Read<'a>: Borrow<V>,
{
    const ASKS: bool = true;

    fn passes(_mask: EmitMask, res: &mut R) -> bool {
        *P::ask(res).borrow().get_value()
    }
}

// Generics: `X` left child, `Y` right child, `B` module, `R` its borrows.
impl<X, Y, B, R> AsPass<B, R> for PairBody<X, Y, JoinBoth>
where
    X: Passes<B, R> + Collect,
    Y: Passes<B, R>,
{
    const ASKS: bool = X::ASKS || Y::ASKS;

    // Both sides are read: every scan on either side moves its cursor, so
    // its read does not depend on the value of the filter beside it.
    fn passes(mask: EmitMask, res: &mut R) -> bool {
        let left = X::passes(mask, res);
        let right = Y::passes(mask, res);
        left && right
    }
}

// Generics: `X` left child, `Y` right child, `B` module, `R` its borrows.
impl<X, Y, B, R> AsPass<B, R> for PairBody<X, Y, JoinEither>
where
    X: Passes<B, R> + Collect,
    Y: Passes<B, R>,
{
    const ASKS: bool = X::ASKS || Y::ASKS;

    fn passes(mask: EmitMask, res: &mut R) -> bool {
        let left = X::passes(mask, res);
        let right = Y::passes(mask, res);
        left || right
    }
}

// Generics: `X` child, `B` module, `R` its borrows.
impl<X: Passes<B, R>, B, R> AsPass<B, R> for Skip<X> {
    const ASKS: bool = X::ASKS;

    fn passes(mask: EmitMask, res: &mut R) -> bool {
        !X::passes(mask, res)
    }
}

// The event must be in the emit, then the inner path passes.
// Generics: `E` event, `I` inner path, `B` module, `R` its borrows.
impl<E, I, B, R> AsPass<B, R> for Here<E, I>
where
    E: EmitBit,
    I: Collect + Passes<B, R>,
{
    const ASKS: bool = I::ASKS;

    // A scan under an event that is not in the emit keeps its cursor: it
    // sees the change at the next emit that reaches it.
    fn passes(mask: EmitMask, res: &mut R) -> bool {
        mask.contains(const { EmitMask::from_bit(<E as EmitIx>::BIT).or(I::NEED) })
            && I::passes(mask, res)
    }
}

/// Admits the beans filter `Self` asks to the init part of the entries `N`
/// of module `B`: a filter bean is made by `Run::init` like a forwarded
/// child, once, at its first naming.
///
/// Generics: `N` entries, `B` module.
#[doc(hidden)]
pub trait Admits<N, B> {
    /// The entries with the beans in the init part.
    type Entries;
    /// Admits the beans.
    fn admit(entries: N) -> Self::Entries;
}

// Generics: `T` operator ([`NodeForm`]), `N` entries, `B` module.
impl<T, N, B> Admits<N, B> for T
where
    T: NodeForm,
    T::Body: BodyAdmits<N, B>,
{
    type Entries = <T::Body as BodyAdmits<N, B>>::Entries;

    fn admit(entries: N) -> Self::Entries {
        <T::Body as BodyAdmits<N, B>>::admit(entries)
    }
}

/// [`Admits`] of a [`NodeForm::Body`]. Generics: `N` entries, `B` module.
///
/// The bodies that can fail are a bean that is asked ([`Asks`]), which the
/// module does not provide, and a bean that is scanned ([`Scans`]), which
/// is not a bean of the module or does not count its writes.
#[doc(hidden)]
#[diagnostic::on_unimplemented(
    message = "pipeline not ready: Descriptor::Status = `PipelineError<10>` (filter `{Self}`)",
    label = "fix Descriptor::Status",
    note = "a bean named in a filter with `T` is provided by `{B}`; one named with `MUT` is a bean of `{B}` and its state is `Persist<P>` of a tracked property; PipelineError<10> — docs/errors.md"
)]
pub trait BodyAdmits<N, B> {
    /// The entries with the beans in the init part.
    type Entries;
    /// Admits the beans.
    fn admit(entries: N) -> Self::Entries;
}

// Generics: `T` leaf, `N` entries, `B` module.
impl<T: AsksNone, N, B> BodyAdmits<N, B> for T {
    type Entries = N;

    fn admit(entries: N) -> N {
        entries
    }
}

// A filter bean is made by `init`, so `B` must be able to run it: its
// descriptor as a child says so here, at `.filter`. Whether it is read-only
// and holds a `Filter` is asked where the block runs: an empty block asks
// nothing.
// Generics: `P` filter bean, `N` entries, `B` module.
impl<P, N, B> BodyAdmits<N, B> for Asks<P>
where
    N: Enlist<P, B>,
    P: ChildDesc<B>,
{
    type Entries = N::Out;

    fn admit(entries: N) -> Self::Entries {
        entries.enlist()
    }
}

// A scanned bean is one of `B`'s beans, held under `Mut`, and counts its
// writes. It is not made by `init`: a scan takes the slot as it is and
// moves its cursor.
// Generics: `P` scanned bean, `N` entries, `B` module.
impl<P, N, B> BodyAdmits<N, B> for Scans<P>
where
    P: BeanInfo<State: StateValue<Scan: OpOk>>,
    Mut<P>: Claim<B>,
{
    type Entries = N;

    fn admit(entries: N) -> N {
        entries
    }
}

// Generics: `X` left child, `Y` right child, `K` join kind, `N` entries,
// `B` module, `M` the entries after `X`.
impl<X, Y, K, N, B, M> BodyAdmits<N, B> for PairBody<X, Y, K>
where
    X: Admits<N, B, Entries = M>,
    Y: Admits<M, B>,
{
    type Entries = Y::Entries;

    fn admit(entries: N) -> Self::Entries {
        Y::admit(X::admit(entries))
    }
}

// Generics: `X` child, `N` entries, `B` module.
impl<X: Admits<N, B>, N, B> BodyAdmits<N, B> for Skip<X> {
    type Entries = X::Entries;

    fn admit(entries: N) -> Self::Entries {
        X::admit(entries)
    }
}

// Generics: `E` event, `I` inner path, `N` entries, `B` module.
impl<E, I: Admits<N, B>, N, B> BodyAdmits<N, B> for Here<E, I> {
    type Entries = I::Entries;

    fn admit(entries: N) -> Self::Entries {
        I::admit(entries)
    }
}

// The bean is taken through its slot for writing, as a child's inject is:
// the scan moves its cursor. It is one of `B`'s beans, held under `Mut`.
// Generics: `P` bean, `B` module, `R` its borrows.
impl<P, B, R> AsPass<B, R> for Scans<P>
where
    P: BeanInfo<State: TrackedState>,
    Mut<P>: Lends<B>,
    for<'a> &'a mut R: Lease<<Mut<P> as Lends<B>>::Slots, &'a mut Slot<P>>,
{
    const ASKS: bool = true;

    #[inline]
    fn passes(_mask: EmitMask, res: &mut R) -> bool {
        let slot: &mut Slot<P> = res.lease();
        slot.state.scan()
    }
}
