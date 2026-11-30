//! Match of a filter against the emitted event mask.
//!
//! Build-time: each filter/emit AST folds to [`Collect::NEED`] /
//! [`Collect::MASK`]. Const leaves use [`Collect::Against`]`<M>::MATCHES`.
//! A filter read at run time, over a live [`EmitMask`] and the beans it
//! asks, is `Passes` (`container/operators/filter/ast/ask.rs`).

pub use crate::container::operators::filter::event::mask::{Collect, EmitMask, UnionEmit};
use crate::container::operators::filter::event::mask::{EmitBit, EmitIx};
use core::marker::PhantomData;

/// Const bool for [`Collect::Against`].
#[doc(hidden)]
pub trait ConstMatch {
    /// Whether the filter passes for that emit tree.
    const MATCHES: bool;
}

/// Always matches (no emit bits required).
#[doc(hidden)]
pub struct AlwaysMatch;

impl ConstMatch for AlwaysMatch {
    const MATCHES: bool = true;
}

/// Never matches: the filter of a block that no emit opens.
#[doc(hidden)]
pub struct NeverMatch;

impl ConstMatch for NeverMatch {
    const MATCHES: bool = false;
}

/// Const match of `On<E, I>` against emit tree `M`.
/// Generics: `E` event, `I` inner, `M` emit mask const.
#[doc(hidden)]
pub struct OnMatch<E, I, M> {
    _markers: PhantomData<(E, I, M)>,
}

// Generics: `E` event, `I` inner, `M` emit mask const.
impl<E, I, M> ConstMatch for OnMatch<E, I, M>
where
    E: EmitBit,
    I: Collect,
    M: Collect,
{
    const MATCHES: bool = M::MASK.contains(EmitMask::from_bit(<E as EmitIx>::BIT).or(I::NEED))
        && I::Against::<M>::MATCHES;
}

/// Const match of `And<A, B>` against emit tree `M`.
/// Generics: `A` left, `B` right, `M` emit mask const.
#[doc(hidden)]
pub struct AndMatch<A, B, M> {
    _markers: PhantomData<(A, B, M)>,
}

// Generics: `A` left, `B` right, `M` emit mask const.
impl<A, B, M> ConstMatch for AndMatch<A, B, M>
where
    A: Collect,
    B: Collect,
    M: Collect,
{
    const MATCHES: bool = A::Against::<M>::MATCHES && B::Against::<M>::MATCHES;
}

/// Const match of `Or<A, B>` against emit tree `M`.
/// Generics: `A` left, `B` right, `M` emit mask const.
#[doc(hidden)]
pub struct OrMatch<A, B, M> {
    _markers: PhantomData<(A, B, M)>,
}

// Generics: `A` left, `B` right, `M` emit mask const.
impl<A, B, M> ConstMatch for OrMatch<A, B, M>
where
    A: Collect,
    B: Collect,
    M: Collect,
{
    const MATCHES: bool = A::Against::<M>::MATCHES || B::Against::<M>::MATCHES;
}

/// Const match of `Not<A>` against emit tree `M`.
/// Generics: `A` left, `M` emit mask const.
#[doc(hidden)]
pub struct NotMatch<A, M> {
    _markers: PhantomData<(A, M)>,
}

// Generics: `A` left, `M` emit mask const.
impl<A, M> ConstMatch for NotMatch<A, M>
where
    A: Collect,
    M: Collect,
{
    const MATCHES: bool = !A::Against::<M>::MATCHES;
}
