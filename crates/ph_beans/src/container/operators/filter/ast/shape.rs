//! Spine, wait, and parent checks over the filter AST.
//!
//! [`NodeForm`] names each operator once. The filter descriptor and
//! [`Under`] are blankets over that body (rule 23).
//!
//! [`Yes`] / [`No`] are the wait markers these checks use, and the
//! type-level flags of one selector ([`Flag`]).

use crate::container::bean::info::{BeanInfo, EventInfo};
use crate::container::bean::view::{Dyn, Get, Mut, State};
use crate::container::operators::filter::ast::node::{And, Not, On, Or};
use core::marker::PhantomData;

/// One description of a filter operator. Walks read [`Body`](NodeForm::Body).
#[doc(hidden)]
pub trait NodeForm {
    /// Leaf flag, pair, or the node that carries this operator's children.
    type Body;
}

/// `()` — no wait, not an operand.
#[doc(hidden)]
pub struct Pass;

/// [`Get`](crate::Get) — no wait, is an operand.
#[doc(hidden)]
pub struct Read;

/// [`Get`](crate::Get) of a bean in a filter: the bean is asked. It is a
/// filter: the value of its state is `bool`. No wait, is an operand.
/// Generics: `P` the bean.
#[doc(hidden)]
pub struct Asks<P> {
    _markers: PhantomData<P>,
}

/// [`Mut`](crate::Mut) of a bean in a filter: a scan of its changes. It
/// passes when the bean changed since a scan of it last looked (the bean
/// keeps one cursor), and it waits: it releases a live exclusive claim. Generics: `P` the bean.
#[doc(hidden)]
pub struct Scans<P> {
    _markers: PhantomData<P>,
}

/// Join kind for [`PairBody`]: both children ([`And`](crate::And)).
#[doc(hidden)]
pub struct JoinBoth;

/// Join kind for [`PairBody`]: either child ([`Or`](crate::Or)).
#[doc(hidden)]
pub struct JoinEither;

/// Pair of children. `K` is [`JoinBoth`] or [`JoinEither`].
/// Generics: `A` left child, `B` right child, `K` join kind.
#[doc(hidden)]
pub struct PairBody<A, B, K> {
    _markers: PhantomData<(A, B, K)>,
}

/// Child negated. [`Not`](crate::Not).
#[doc(hidden)]
pub struct Skip<A> {
    _markers: PhantomData<A>,
}

/// Event `E` around inner path `I`. [`On`](crate::On).
/// Generics: `E` event, `I` inner path.
#[doc(hidden)]
pub struct Here<E, I> {
    _markers: PhantomData<(E, I)>,
}

impl NodeForm for () {
    type Body = Pass;
}

// Generics: `T` bean ([`BeanInfo`]).
impl<T: BeanInfo> NodeForm for Get<T> {
    type Body = Asks<T>;
}

// Generics: `T` bean ([`BeanInfo`]).
impl<T: BeanInfo> NodeForm for Mut<T> {
    type Body = Scans<T>;
}

// Generics: `T` bean. `*T::T` is [`Get`]`<`[`State`]`<T>>`: the state in `T`'s slot.
impl<T: BeanInfo> NodeForm for Get<State<T>> {
    type Body = Read;
}

// Generics: `T` bean. `*T::MUT` is [`Mut`]`<`[`State`]`<T>>`: the state in `T`'s slot.
impl<T: BeanInfo> NodeForm for Mut<State<T>> {
    type Body = Scans<T>;
}

// Generics: `P` bean, `V` view.
impl<P, V: ?Sized> NodeForm for Get<Dyn<P, V>> {
    type Body = Read;
}

// Generics: `P` bean, `V` view.
impl<P, V: ?Sized> NodeForm for Mut<Dyn<P, V>> {
    type Body = Scans<P>;
}

// Generics: `A` left child, `B` right child.
impl<A, B> NodeForm for And<A, B> {
    type Body = PairBody<A, B, JoinBoth>;
}

// Generics: `A` left child, `B` right child.
impl<A, B> NodeForm for Or<A, B> {
    type Body = PairBody<A, B, JoinEither>;
}

// Generics: `A` child.
impl<A> NodeForm for Not<A> {
    type Body = Skip<A>;
}

// Generics: `E` event, `I` inner path.
impl<E, I> NodeForm for On<E, I> {
    type Body = Here<E, I>;
}

/// Leaves whose mask, spine, and parent check are empty.
#[doc(hidden)]
pub trait IdleEmit {}

impl IdleEmit for Pass {}

impl IdleEmit for Read {}

// Generics: `P` the bean asked.
impl<P> IdleEmit for Asks<P> {}

// Generics: `P` the bean scanned.
impl<P> IdleEmit for Scans<P> {}

/// [`Under`] projection of a [`NodeForm::Body`].
trait AsUnder<P> {}

// Generics: `P` parent event, `T` idle body ([`IdleEmit`]).
impl<P, T: IdleEmit> AsUnder<P> for T {}

// Generics: `P` parent event, `A` left child, `B` right child, `K` join kind.
impl<P, A, B, K> AsUnder<P> for PairBody<A, B, K>
where
    A: Under<P>,
    B: Under<P>,
{
}

// Generics: `P` parent event, `A` child.
impl<P, A: Under<P>> AsUnder<P> for Skip<A> {}

// Generics: `P` parent event, `C` child event, `I` inner path.
impl<P, C, I> AsUnder<P> for Here<C, I>
where
    C: EventInfo<Parents = P>,
    I: Under<C>,
{
}

/// Nested `On<C, _>` lists `P` in `C::Parents`.
#[diagnostic::on_unimplemented(
    message = "pipeline not ready: Descriptor::Status = `FilterError<1>` (tip `{Self}`)",
    label = "fix Descriptor::Status",
    note = "a nested event must list the outer event in Parents; FilterError<1> — docs/errors.md"
)]
// Generics: `P` parent.
pub trait Under<P> {}

// Generics: `P` parent event, `T` operator ([`NodeForm`]).
impl<P, T> Under<P> for T
where
    T: NodeForm,
    T::Body: AsUnder<P>,
{
}

/// The event node is well formed.
#[diagnostic::on_unimplemented(
    message = "pipeline not ready: Descriptor::Status = `FilterError<1>` (tip `{Self}`)",
    label = "fix Descriptor::Status",
    note = "one Status for the whole chain; FilterError<1> — docs/errors.md"
)]
pub trait NestOk {}

// Generics: `E` event, `I` inner / index.
impl<E, I> NestOk for On<E, I>
where
    E: EventInfo,
    I: Under<E>,
{
}

/// What `.filter` does to `E` and the live args.
/// Generics: `E` event, `A` live args.
pub trait ApplyFilter<E, A> {
    /// Event scope after the filter.
    type NextE;
    /// Args after a wait, or the same args.
    type NextArgs;
}

/// The filter contains a `Mut` wait marker.
pub struct Yes;

/// The filter does not wait.
pub struct No;

/// A type-level choice on [`Yes`] / [`No`]: one selector for every
/// "if the flag is set" rule, not a trait per rule.
#[doc(hidden)]
pub trait Flag {
    /// `T` for [`Yes`], `E` for [`No`]. `A::If<Yes, B>` is `A | B`.
    /// Generics: `T` the type when set, `E` the type otherwise.
    type If<T, E>;
}

impl Flag for Yes {
    type If<T, E> = T;
}

impl Flag for No {
    type If<T, E> = E;
}
