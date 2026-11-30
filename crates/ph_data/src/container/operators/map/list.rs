//! Map walk over the shared list in [`crate::common::tuple::list`].
//!
//! [`Hand`] is the one walk. A tuple list (`()` and lengths 1..=8) hands each
//! child on. Every walk carries `&mut R`, the resources one call lends to each
//! map in turn.
//!
//! [`Hand`] for flat tuples of one to eight slots: one impl per length
//! (rules 11–12). Each hands its children on, in order.

pub use crate::common::tuple::list::{End, Full, Group, Head, List};
use crate::container::operators::filter::ast::ask::Passes;
use crate::container::operators::filter::event::forward::Child;
use crate::container::operators::filter::event::mask::Collect;
pub(crate) use crate::container::operators::filter::event::walk::WalkStrategy;
use crate::container::operators::map::block::Block;
use crate::container::operators::map::entries::{Forward, MapEntry};
use crate::container::operators::map::info::Steps;
use crate::container::operators::map::step::MapSys;

/// Presents a node to a walk ([`WalkStrategy`]).
///
/// A tuple calls [`hand`](Self::hand) on each child, in order. Only `()` and
/// flat lengths 1..=8 do that: one impl per length (rules 11–12). Carriers
/// forward to [`CarrierDesc::Inner`](crate::CarrierDesc::Inner). A leaf keeps its own policy and asks
/// the walk what to do (rule 8).
/// Generics: `R` resources.
pub(crate) trait Hand<R> {
    /// Presents this node to `op`.
    fn hand<V>(&self, op: V, res: &mut R, walk: &mut V::Walk)
    where
        V: Copy + WalkStrategy;
}

// Generics: `R` resources, `P` child data, `B` its parent.
impl<R, P, B> Hand<R> for Forward<P, B>
where
    P: Child<B, R>,
{
    fn hand<V>(&self, op: V, res: &mut R, walk: &mut V::Walk)
    where
        V: Copy + WalkStrategy,
    {
        op.enter::<P, B, R>(res, walk);
    }
}

// The filter of the block is tested once; its entries then run with no
// test of their own.
// Generics: `R` resources, `F` filter, `B` module, `C` entries.
impl<R, F, B, C> Hand<R> for Block<F, B, C>
where
    F: Collect + Passes<B, R>,
    C: Hand<R> + Steps,
{
    fn hand<V>(&self, op: V, res: &mut R, walk: &mut V::Walk)
    where
        V: Copy + WalkStrategy,
    {
        if let Some(inside) = op.open::<F, B, R>(res, walk, const { C::DESC }) {
            self.children.hand(inside, res, walk);
        }
    }
}

// Generics: `R` resources, `H` handler.
impl<R, H> Hand<R> for MapEntry<H>
where
    H: MapSys<R>,
{
    fn hand<V>(&self, op: V, res: &mut R, _walk: &mut V::Walk)
    where
        V: Copy + WalkStrategy,
    {
        if op.maps() {
            self.handler.run(res);
        }
    }
}

// Carriers are not the tuple list. They open [`CarrierDesc::Inner`].
// Generics: `R` resources, `I` inner payload.
impl<R, I: Hand<R>> Hand<R> for List<I> {
    fn hand<V>(&self, op: V, res: &mut R, walk: &mut V::Walk)
    where
        V: Copy + WalkStrategy,
    {
        self.inner().hand(op, res, walk);
    }
}

// Generics: `R` resources.
impl<R> Hand<R> for End {
    fn hand<V>(&self, _op: V, _res: &mut R, _walk: &mut V::Walk)
    where
        V: Copy + WalkStrategy,
    {
    }
}

// Generics: `R` resources, `I` items.
impl<R, I: Hand<R>> Hand<R> for Group<I> {
    fn hand<V>(&self, op: V, res: &mut R, walk: &mut V::Walk)
    where
        V: Copy + WalkStrategy,
    {
        self.inner().hand(op, res, walk);
    }
}

// Generics: `R` resources, `I` items.
impl<R, I: Hand<R>> Hand<R> for Full<I> {
    fn hand<V>(&self, op: V, res: &mut R, walk: &mut V::Walk)
    where
        V: Copy + WalkStrategy,
    {
        self.inner().hand(op, res, walk);
    }
}

// Generics: `R` resources, `I` closed groups.
impl<R, I: Hand<R>> Hand<R> for Head<I> {
    fn hand<V>(&self, op: V, res: &mut R, walk: &mut V::Walk)
    where
        V: Copy + WalkStrategy,
    {
        self.inner().hand(op, res, walk);
    }
}

// Generics: `R` resources.
impl<R> Hand<R> for () {
    fn hand<V>(&self, _op: V, _res: &mut R, _walk: &mut V::Walk)
    where
        V: Copy + WalkStrategy,
    {
    }
}

// Generics: `R` resources, `E0` child slot.
impl<R, E0> Hand<R> for (E0,)
where
    E0: Hand<R>,
{
    fn hand<V>(&self, op: V, res: &mut R, walk: &mut V::Walk)
    where
        V: Copy + WalkStrategy,
    {
        self.0.hand(op, res, walk);
    }
}

// Generics: `R` resources, `E0`…`E1` child slots.
impl<R, E0, E1> Hand<R> for (E0, E1)
where
    E0: Hand<R>,
    E1: Hand<R>,
{
    fn hand<V>(&self, op: V, res: &mut R, walk: &mut V::Walk)
    where
        V: Copy + WalkStrategy,
    {
        self.0.hand(op, res, walk);
        self.1.hand(op, res, walk);
    }
}

// Generics: `R` resources, `E0`…`E2` child slots.
impl<R, E0, E1, E2> Hand<R> for (E0, E1, E2)
where
    E0: Hand<R>,
    E1: Hand<R>,
    E2: Hand<R>,
{
    fn hand<V>(&self, op: V, res: &mut R, walk: &mut V::Walk)
    where
        V: Copy + WalkStrategy,
    {
        self.0.hand(op, res, walk);
        self.1.hand(op, res, walk);
        self.2.hand(op, res, walk);
    }
}

// Generics: `R` resources, `E0`…`E3` child slots.
impl<R, E0, E1, E2, E3> Hand<R> for (E0, E1, E2, E3)
where
    E0: Hand<R>,
    E1: Hand<R>,
    E2: Hand<R>,
    E3: Hand<R>,
{
    fn hand<V>(&self, op: V, res: &mut R, walk: &mut V::Walk)
    where
        V: Copy + WalkStrategy,
    {
        self.0.hand(op, res, walk);
        self.1.hand(op, res, walk);
        self.2.hand(op, res, walk);
        self.3.hand(op, res, walk);
    }
}

// Generics: `R` resources, `E0`…`E4` child slots.
impl<R, E0, E1, E2, E3, E4> Hand<R> for (E0, E1, E2, E3, E4)
where
    E0: Hand<R>,
    E1: Hand<R>,
    E2: Hand<R>,
    E3: Hand<R>,
    E4: Hand<R>,
{
    fn hand<V>(&self, op: V, res: &mut R, walk: &mut V::Walk)
    where
        V: Copy + WalkStrategy,
    {
        self.0.hand(op, res, walk);
        self.1.hand(op, res, walk);
        self.2.hand(op, res, walk);
        self.3.hand(op, res, walk);
        self.4.hand(op, res, walk);
    }
}

// Generics: `R` resources, `E0`…`E5` child slots.
impl<R, E0, E1, E2, E3, E4, E5> Hand<R> for (E0, E1, E2, E3, E4, E5)
where
    E0: Hand<R>,
    E1: Hand<R>,
    E2: Hand<R>,
    E3: Hand<R>,
    E4: Hand<R>,
    E5: Hand<R>,
{
    fn hand<V>(&self, op: V, res: &mut R, walk: &mut V::Walk)
    where
        V: Copy + WalkStrategy,
    {
        self.0.hand(op, res, walk);
        self.1.hand(op, res, walk);
        self.2.hand(op, res, walk);
        self.3.hand(op, res, walk);
        self.4.hand(op, res, walk);
        self.5.hand(op, res, walk);
    }
}

// Generics: `R` resources, `E0`…`E6` child slots.
impl<R, E0, E1, E2, E3, E4, E5, E6> Hand<R> for (E0, E1, E2, E3, E4, E5, E6)
where
    E0: Hand<R>,
    E1: Hand<R>,
    E2: Hand<R>,
    E3: Hand<R>,
    E4: Hand<R>,
    E5: Hand<R>,
    E6: Hand<R>,
{
    fn hand<V>(&self, op: V, res: &mut R, walk: &mut V::Walk)
    where
        V: Copy + WalkStrategy,
    {
        self.0.hand(op, res, walk);
        self.1.hand(op, res, walk);
        self.2.hand(op, res, walk);
        self.3.hand(op, res, walk);
        self.4.hand(op, res, walk);
        self.5.hand(op, res, walk);
        self.6.hand(op, res, walk);
    }
}

// Generics: `R` resources, `E0`…`E7` child slots.
impl<R, E0, E1, E2, E3, E4, E5, E6, E7> Hand<R> for (E0, E1, E2, E3, E4, E5, E6, E7)
where
    E0: Hand<R>,
    E1: Hand<R>,
    E2: Hand<R>,
    E3: Hand<R>,
    E4: Hand<R>,
    E5: Hand<R>,
    E6: Hand<R>,
    E7: Hand<R>,
{
    fn hand<V>(&self, op: V, res: &mut R, walk: &mut V::Walk)
    where
        V: Copy + WalkStrategy,
    {
        self.0.hand(op, res, walk);
        self.1.hand(op, res, walk);
        self.2.hand(op, res, walk);
        self.3.hand(op, res, walk);
        self.4.hand(op, res, walk);
        self.5.hand(op, res, walk);
        self.6.hand(op, res, walk);
        self.7.hand(op, res, walk);
    }
}
