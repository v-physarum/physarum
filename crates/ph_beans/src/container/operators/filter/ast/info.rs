//! The descriptor of a filter node: [`FilterDesc`] states what `.filter`
//! reads of a filter, through the body of its operator ([`NodeForm`]).

use crate::container::bean::info::EventInfo;
use crate::container::operators::build::built::Valid;
use crate::container::operators::filter::ast::node::On;
use crate::container::operators::filter::ast::shape::{
    Asks, Flag, Here, NestOk, No, NodeForm, PairBody, Pass, Read, Scans, Skip, Yes,
};
use crate::container::operators::filter::event::mask::EventSlot;
use crate::container::operators::resources::info::JoinStatus;

/// The descriptor of a filter: what `.filter` reads of it.
///
/// A body of [`NodeForm`] states the facts once; an operator reads them
/// through its body (the blanket below). One walk: the wait flag, the
/// event path and the scope change come together.
#[doc(hidden)]
pub trait FilterDesc {
    /// [`Yes`] when the filter waits on a `Mut` claim.
    type Mut;
    /// The inverted event path with `O` appended. Innermost event first;
    /// waits are not events. Generics: `O` the tail.
    type With<O>;
    /// The event node at the root, checked with [`NestOk`]: [`NoRoot`]
    /// under a predicate. It also gives the event scope after the filter
    /// ([`RootScope`]): the previous scope under a predicate, the event
    /// path under an event node.
    type Root;
    /// Whether every event named here has an emit bit: [`Valid`], or the
    /// `FilterError<4>` of the first event that has none ([`EventSlot`]).
    type Bits;
}

/// The root of a filter that is not an event node.
#[doc(hidden)]
pub struct NoRoot;

/// The event scope after a filter whose root is `Self`, from the scope
/// `X` before it. Generics: `X` previous scope.
#[doc(hidden)]
pub trait RootScope<X> {
    /// The scope after the filter.
    type Out;
}

// A predicate leaves the scope. Generics: `X` previous scope.
impl<X> RootScope<X> for NoRoot {
    type Out = X;
}

// An event node replaces the scope with its path.
// Generics: `E` event, `I` inner filter, `X` previous scope.
impl<E, I: FilterDesc, X> RootScope<X> for On<E, I> {
    type Out = I::With<E>;
}

impl FilterDesc for Pass {
    type Mut = No;
    type With<O> = O;
    type Root = NoRoot;
    type Bits = Valid;
}

impl FilterDesc for Read {
    type Mut = No;
    type With<O> = O;
    type Root = NoRoot;
    type Bits = Valid;
}

// Generics: `P` the bean asked.
impl<P> FilterDesc for Asks<P> {
    type Mut = No;
    type With<O> = O;
    type Root = NoRoot;
    type Bits = Valid;
}

// A scan of changes waits: the change it looks for is written before it.
// Generics: `P` the bean scanned.
impl<P> FilterDesc for Scans<P> {
    type Mut = Yes;
    type With<O> = O;
    type Root = NoRoot;
    type Bits = Valid;
}

// Generics: `A` left child, `B` right child, `K` join kind.
impl<A, B, K> FilterDesc for PairBody<A, B, K>
where
    A: FilterDesc,
    B: FilterDesc,
    A::Mut: Flag,
    A::Bits: JoinStatus<B::Bits>,
{
    type Mut = <A::Mut as Flag>::If<Yes, B::Mut>;
    type With<O> = A::With<B::With<O>>;
    type Root = NoRoot;
    type Bits = <A::Bits as JoinStatus<B::Bits>>::Out;
}

// Generics: `A` child.
impl<A: FilterDesc> FilterDesc for Skip<A> {
    type Mut = A::Mut;
    type With<O> = A::With<O>;
    type Root = NoRoot;
    type Bits = A::Bits;
}

// An event node replaces the scope with its path.
// Generics: `E` event, `I` inner path, `S` the status of the event's slot.
impl<E, I, S> FilterDesc for Here<E, I>
where
    E: EventInfo<Slot: EventSlot<E::Reg, E, Status = S>>,
    I: FilterDesc,
    S: JoinStatus<I::Bits>,
{
    type Mut = I::Mut;
    type With<O> = I::With<(E, O)>;
    type Root = On<E, I>;
    type Bits = S::Out;
}

// Generics: `T` operator ([`NodeForm`]).
impl<T> FilterDesc for T
where
    T: NodeForm,
    T::Body: FilterDesc,
{
    type Mut = <T::Body as FilterDesc>::Mut;
    type With<O> = <T::Body as FilterDesc>::With<O>;
    type Root = <T::Body as FilterDesc>::Root;
    type Bits = <T::Body as FilterDesc>::Bits;
}

impl NestOk for NoRoot {}
