//! Index nodes: what a claim names in the borrows of one call, and how
//! that borrow is narrowed ([`Project`]).
//!
//! A claim on a slot reads a part of it ([`Pick`]); a claim on the view an
//! inject `P::T as Trait` lends reads it whole ([`Lent`]). Both name the
//! slot, the access and the bean (`IndexDesc`, in `info.rs`).

use core::marker::PhantomData;

use crate::common::borrow::{Ix, Lend, Shares, Take, TakeView};
use crate::container::bean::BeanInfo;
use crate::container::bean::instance::lend::Cold;
use crate::container::bean::instance::owned::{Keeps, Nested, Stored};
use crate::container::bean::instance::slot::{Part, Slot};

/// A borrow of a slot narrowed to part `K`. It keeps the borrow's strength.
///
/// Generics: `K` part ([`Part`]).
#[doc(hidden)]
pub trait Project<K> {
    /// The narrowed borrow.
    type Out;
    /// Narrows the borrow.
    fn project(self) -> Self::Out;
}

// Generics: `P` bean, `K` part.
impl<'a, P: BeanInfo, K: Part<P>> Project<K> for &'a Slot<P>
where
    K::Of: 'a,
{
    type Out = &'a K::Of;

    fn project(self) -> Self::Out {
        K::get(self)
    }
}

// Generics: `P` bean, `K` part.
impl<'a, P: BeanInfo, K: Part<P>> Project<K> for &'a mut Slot<P>
where
    K::Of: 'a,
{
    type Out = &'a mut K::Of;

    fn project(self) -> Self::Out {
        K::get_mut(self)
    }
}

// A provided bean is kept as a [`Nested`]: the claim reads its slot. Under
// `Get` the node is lent [`Cold`], and a claim reads it shared.
// Generics: `P` bean, `K` part.
impl<'a, P: Stored, K: Part<P>> Project<K> for Cold<'a, Nested<P>>
where
    K::Of: 'a,
{
    type Out = &'a K::Of;

    fn project(self) -> Self::Out {
        <&Nested<P> as Project<K>>::project(self.read())
    }
}

// A node read shared: the slot of a bean provided under `Mut`, claimed
// for reading.
// Generics: `P` bean, `K` part.
impl<'a, P: Stored, K: Part<P>> Project<K> for &'a Nested<P>
where
    K::Of: 'a,
{
    type Out = &'a K::Of;

    fn project(self) -> Self::Out {
        K::get(&self.slot)
    }
}

// Generics: `P` bean, `K` part.
impl<'a, P: Stored, K: Part<P>> Project<K> for &'a mut Nested<P>
where
    K::Of: 'a,
{
    type Out = &'a mut K::Of;

    fn project(self) -> Self::Out {
        K::get_mut(&mut self.slot)
    }
}

/// Index node: part `K` of the slot index `I` names, claimed with access
/// `A` on bean `P`.
///
/// Generics: `K` part ([`Part`]), `I` slot index, `A` access, `P` bean.
#[doc(hidden)]
pub struct Pick<K, I, A, P> {
    _markers: PhantomData<(K, I, A, P)>,
}

// The access of the claim decides how the slot is reached
// ([`Keeps::Taken`]): a claim for reading does not go through the write
// path of the state.
// Generics: `R` tuple of borrows, `V` view, `K` part, `N` slot index,
// `A` access, `P` bean, `S` the borrow of the slot.
impl<R, V, K, A, P, S, const N: usize> TakeView<R, V> for Pick<K, Ix<N>, A, P>
where
    R: Take<Ix<N>, Out = S>,
    S: Shares,
    A: Keeps<Taken<S>: Project<K, Out: Lend<V>>>,
{
    type Rest = R::Rest;

    fn take_view(refs: R) -> (V, Self::Rest) {
        let (slot, rest) = refs.take();
        (A::take(slot).project().lend(), rest)
    }
}

/// Index node: the trait object the slot index `I` names, claimed with
/// access `A` on bean `P`. The object is lent whole: no part is read.
///
/// Generics: `I` slot index, `A` access, `P` bean.
#[doc(hidden)]
pub struct Lent<I, A, P> {
    _markers: PhantomData<(I, A, P)>,
}

// The view is taken by the bare slot: the object is lent as it is.
// Generics: `R` tuple of borrows, `V` view, `I` slot index, `A` access,
// `P` bean.
impl<R, V, I, A, P> TakeView<R, V> for Lent<I, A, P>
where
    I: TakeView<R, V>,
{
    type Rest = I::Rest;

    fn take_view(refs: R) -> (V, Self::Rest) {
        I::take_view(refs)
    }
}
