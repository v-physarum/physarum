//! Local operator status and write effect.
//!
//! Status and write effect of one claim list, computed in one walk.
//!
//! A claim's [`Claim::Indexes`](crate::Claim::Indexes) names a slot of the
//! module, an access and a bean per leaf. [`Marks`] walks that tree over a
//! tuple of slot marks, reports the first clash as a [`ClaimError`], and
//! records whether any leaf requests a write. [`OpDesc`] exposes both:
//! `.inject_resources` checks the status through [`OpOk`](crate::OpOk),
//! and a filter checks that its injects do not write.
//!
//! [`ClaimDesc`] names the claim a wrapper forwards to, and [`IndexDesc`] what
//! an index of a claim names.
//! [`InjectDesc`] is the status of replacing the active resource claims.
//! [`ClaimError`] is the error of a claim list: a named ZST with a numeric
//! code.

use crate::common::borrow::Take;
use crate::container::bean::instance::owned::Keeps;
use crate::container::bean::provide::{Exclusive, Shared};
use crate::container::operators::build::built::{PipelineError, Valid};
use crate::container::operators::filter::FilterError;
use crate::container::operators::filter::ast::node::And;
use crate::container::operators::filter::ast::shape::{Flag, No, Yes};
use crate::container::operators::resources::index::{Lent, Pick};
use crate::container::operators::resources::read::Claim;
use crate::container::operators::resources::resource::{AccSet, Idle, Live};
use core::marker::PhantomData;

/// Per-operator lens: the status and write effect under module `B`.
///
/// Pipeline [`crate::Descriptor`] stays the tip status. Claim lists compute both
/// facts in one walk over `B`'s slots; [`crate::InjectDesc`] combines the incoming
/// claim status with the replacement check.
/// Generics: `B` module.
pub trait OpDesc<B> {
    /// `Valid`, or the first blocking status (`ClaimError` or `FilterError<2>`).
    type Status;
    /// Whether any claim requests exclusive access: [`Yes`](crate::Yes) or
    /// [`No`](crate::No). This fact is independent of validity: a conflicting
    /// claim list can still request a write.
    type Writes;
}

/// A computed status permits a state or the next gated step.
#[diagnostic::on_unimplemented(
    message = "pipeline not ready: Descriptor::Status = `{Self}`",
    label = "fix Descriptor::Status",
    note = "`ClaimError<T, 1>` — same bean claimed twice; \
            `ClaimError<T, 2>` — `T` and `Mut` on one bean; \
            `FilterError<2>` — a live Mut is still held; wait before the next .inject_resources; \
            `PipelineError<13>` — a computed state (`Virtual<T>`) holds a primitive; keep an event buffer in `Persist<T>`; \
            codes: docs/errors.md"
)]
pub trait OpOk {}

impl OpOk for Valid {}

/// Left operator status combined with right. Generics: `R` right status.
#[doc(hidden)]
pub trait JoinStatus<R> {
    /// Combined status (first error wins).
    type Out;
}

impl<R> JoinStatus<R> for Valid {
    type Out = R;
}

// Generics: `N` error code, `R` right status.
impl<const N: usize, R> JoinStatus<R> for PipelineError<N> {
    type Out = Self;
}

// Generics: `N` error code, `R` right status.
impl<const N: usize, R> JoinStatus<R> for FilterError<N> {
    type Out = Self;
}

// Generics: `T` bean on the left error, `N` error code, `R` right status.
impl<T, const N: usize, R> JoinStatus<R> for ClaimError<T, N> {
    type Out = Self;
}

/// No claim names this slot yet.
pub struct Free;

/// A claim names this slot with access `A`. Generics: `A` access.
pub struct Taken<A> {
    _markers: core::marker::PhantomData<A>,
}

/// The marks of a module before a claim list is read.
pub struct Fresh;

/// The tuple of marks [`Fresh`] stands for.
#[doc(hidden)]
pub trait Start {
    /// Every slot [`Free`]: one per bean a module can hold (the widest
    /// tuple [`Take`] reads).
    type Marks;
}

impl Start for Fresh {
    type Marks = (Free, Free, Free, Free);
}

/// One slot mark meets a claim with access `A` on bean `P`.
///
/// Generics: `A` access asked for, `P` bean.
#[doc(hidden)]
pub trait Meets<A, P> {
    /// The mark after the claim.
    type Mark;
    /// `Valid`, or the clash.
    type Status;
}

// Generics: `A` access, `P` bean.
impl<A, P> Meets<A, P> for Free {
    type Mark = Taken<A>;
    type Status = Valid;
}

// The same access twice is a duplicate. Generics: `A` access, `P` bean.
impl<A, P> Meets<A, P> for Taken<A> {
    type Mark = Self;
    type Status = ClaimError<P, 1>;
}

// Shared after exclusive is a conflict. Generics: `P` bean.
impl<P> Meets<Shared, P> for Taken<Exclusive> {
    type Mark = Self;
    type Status = ClaimError<P, 2>;
}

// Exclusive after shared is a conflict. Generics: `P` bean.
impl<P> Meets<Exclusive, P> for Taken<Shared> {
    type Mark = Self;
    type Status = ClaimError<P, 2>;
}

/// An index tree read over the slot marks `S`.
///
/// Generics: `S` tuple of slot marks.
#[doc(hidden)]
pub trait Marks<S> {
    /// The marks after this tree.
    type Next;
    /// `Valid`, or the first clash.
    type Status;
    /// Whether any leaf in this tree requests exclusive access.
    type Writes;
}

// Generics: `S` marks.
impl<S> Marks<S> for () {
    type Next = S;
    type Status = Valid;
    type Writes = No;
}

// One leaf, of a slot or of a trait object: read through its descriptor.
// Generics: `S` marks, `T` leaf, `I` slot index, `A` access, `P` bean,
// `M` the mark in that slot.
impl<S, T, I, A, P, M> Marks<S> for T
where
    T: IndexDesc<Slot = I, Access = A, Bean = P>,
    S: Take<I, Out = M>,
    M: Meets<A, P>,
    A: Keeps,
{
    type Next = S::With<M::Mark>;
    type Status = M::Status;
    // Read the requested access, not the retained mark: a clash keeps the
    // first mark, but a later exclusive claim still requests a write.
    type Writes = A::Writes;
}

// Generics: `S` marks, `X` left tree, `Y` right tree.
impl<S, X, Y> Marks<S> for (X, Y)
where
    X: Marks<S>,
    Y: Marks<X::Next>,
    X::Status: JoinStatus<Y::Status>,
    X::Writes: Flag,
{
    type Next = Y::Next;
    type Status = <X::Status as JoinStatus<Y::Status>>::Out;
    type Writes = <X::Writes as Flag>::If<Yes, Y::Writes>;
}

// The status and write effect of a claim list, read over the module's slots.
// What the module cannot lend comes first ([`Claim::Reach`]), then a clash.
// Generics: `B` module, `R` claim, `I` its index tree, `S`/`W` the status and
// write flag of the marks.
impl<B, R, I, S, W> OpDesc<B> for R
where
    R: Claim<B, Indexes = I>,
    I: Marks<<Fresh as Start>::Marks, Status = S, Writes = W>,
    R::Reach: JoinStatus<S>,
{
    type Status = <R::Reach as JoinStatus<S>>::Out;
    type Writes = W;
}

/// Descriptor of `.inject_resources(R)` with previous args `A` under module `B`.
///
/// [`OpDesc::Status`] reports the first error in `R`, then [`FilterError<2>`]
/// if a previous mutable claim is still live. [`OpDesc::Writes`] describes `R`.
/// [`AccSet`] excludes claims cleared by a wait, so remembered idle claims
/// cannot block replacement.
/// Generics: `A` previous args, `R` replacement claims.
pub struct InjectDesc<A, R> {
    _markers: PhantomData<(A, R)>,
}

// Read both sets through their descriptors; do not walk the claim shape again.
// A live write blocks the replacement: `FilterError<2>`.
// Generics: `B` module, `A` previous args, `R` replacement claims, `W` the
// write flag of the live claims.
impl<B, A, R, W> OpDesc<B> for InjectDesc<A, R>
where
    A: AccSet,
    A::Set: OpDesc<B, Writes = W>,
    W: Flag,
    R: OpDesc<B>,
    R::Status: JoinStatus<W::If<FilterError<2>, Valid>>,
{
    type Status = <R::Status as JoinStatus<W::If<FilterError<2>, Valid>>>::Out;
    type Writes = R::Writes;
}

/// Claim-list failure for bean `T`.
///
/// Generics: `T` bean, `V` code — see [`docs/errors.md`](../../../../docs/errors.md).
pub struct ClaimError<T, const V: usize> {
    _markers: PhantomData<T>,
}

/// Wrapper whose claim shape / indexes are those of [`Inner`](ClaimDesc::Inner).
///
/// [`Live`] / [`Idle`] (and later similar carriers) implement this once;
/// [`ClaimShape`](crate::ClaimShape) / [`Claim`](crate::Claim) blanket over it
/// instead of per-wrapper walks.
pub trait ClaimDesc {
    /// Inner claim node (view + status + indexes).
    type Inner: ?Sized;
}

// `A & C` claims what the pair `(A, C)` claims.
// Generics: `A` left claim, `C` right claim.
impl<A, C> ClaimDesc for And<A, C> {
    type Inner = (A, C);
}

// Generics: `C` claim.
impl<C> ClaimDesc for Live<C> {
    type Inner = C;
}

// Generics: `C` claim set.
impl<C> ClaimDesc for Idle<C> {
    type Inner = C;
}

/// What an index leaf names: a slot of the module, the access a claim
/// takes on it, and the bean. [`Marks`] reads every leaf through this
/// descriptor (rule 23).
#[doc(hidden)]
pub trait IndexDesc {
    /// The slot index.
    type Slot;
    /// The access of the claim.
    type Access;
    /// The bean claimed.
    type Bean;
}

// Generics: `K` part, `I` slot index, `A` access, `P` bean.
impl<K, I, A, P> IndexDesc for Pick<K, I, A, P> {
    type Slot = I;
    type Access = A;
    type Bean = P;
}

// Generics: `I` slot index, `A` access, `P` bean.
impl<I, A, P> IndexDesc for Lent<I, A, P> {
    type Slot = I;
    type Access = A;
    type Bean = P;
}
