//! Map entries of a pipeline, kept in [`Stages`]. At most [`MAX_MAP_SYSTEMS`] handlers.
//!
//! The parts of a map list: the children to initialise and the systems.
//!
//! [`Stages`] is the first parameter of [`MapList`]. `.map`
//! appends to the systems. `.forward` appends to the systems and, the first
//! time it names a child, to the init part ([`Enlist`]). The init part keeps
//! the order of those first `.forward` steps: `Run::init` makes the
//! children in that order.

use crate::common::borrow::Take;
use crate::common::config::{Config, OfConfig};
use crate::common::tuple::list::{EmptySlots, PushEntry, Room};
use crate::container::bean::provide::At;
use crate::container::operators::filter::ast::ask::Admits;
use crate::container::operators::filter::event::forward::Made;
use crate::container::operators::filter::event::walk::WalkStrategy;
use crate::container::operators::map::block::{Empty, Open, Shut};
use crate::container::operators::map::list::Hand;
use crate::container::operators::pipeline::{ContextTick, Pipe};
use crate::container::operators::resources::info::{Free, Fresh, OpOk, Start};
use core::marker::PhantomData;

/// Hard cap on `.map` handlers in one pipeline.
pub const MAX_MAP_SYSTEMS: usize = 16;

/// One `.map` handler.
///
/// In a pipeline it stands in a block, and the filter is the block's.
/// Generics: `H` handler.
pub struct MapEntry<H> {
    pub(crate) handler: H,
}

// Generics: `H` handler.
impl<H> MapEntry<H> {
    /// Builds a map leaf (handler `H`).
    ///
    /// Used by `.map`.
    #[must_use]
    pub const fn new(handler: H) -> Self {
        Self { handler }
    }
}

/// One `.forward`: the pipeline of bean `P` runs for the event module `B`
/// was emitted with. The filter is the block's.
///
/// Generics: `P` provided bean, `B` the module that provides it.
pub struct Forward<P, B> {
    _markers: PhantomData<(P, B)>,
}

// Generics: `P` provided bean, `B` module.
impl<P, B> Forward<P, B> {
    pub(crate) const fn new() -> Self {
        Self { _markers: PhantomData }
    }
}

/// The entries of a pipeline, the emit tree, and the open block.
///
/// `N` is [`Stages`]: the children `Run::init`
/// makes, and the closed blocks. The blocks are a
/// [`List`](crate::List): a [`Head`](crate::Head) of closed
/// [`Full`](crate::Full) groups plus one open slot. It is not a cons
/// spine. `S` is the block the next `.map` writes to
/// ([`Open`]).
/// Generics: `N` entries, `E` event tip, `S` open block.
pub struct MapList<N, E, S> {
    pub(crate) entries: N,
    pub(crate) scope: S,
    _markers: PhantomData<E>,
}

// Generics: `L` entries ([`Config::Type`](crate::common::config::Config::Type)).
impl<L> MapList<L, (), Open<(), Empty>>
where
    EmptyStages: Config<Type = L>,
{
    pub(crate) fn empty() -> Self {
        Self { entries: EmptyStages::empty(), scope: Open::new(), _markers: PhantomData }
    }
}

// Generics: `N` entries, `E` event, `S` open block.
impl<N, E, S> MapList<N, E, S> {
    // Generics: `L` the entry: a system, or an applied operator.
    pub(crate) fn push<L>(self, entry: L) -> MapList<N, E, S::Out>
    where
        S: PushEntry<L>,
    {
        let scope = self.scope.push(entry);
        MapList { entries: self.entries, scope, _markers: PhantomData }
    }

    // Generics: `P` child, `B` its parent.
    pub(crate) fn push_forward<P, B>(self) -> MapList<N::Out, E, S::Out>
    where
        N: Enlist<P, B>,
        S: PushEntry<Forward<P, B>>,
    {
        let scope = self.scope.push(Forward::new());
        MapList { entries: self.entries.enlist(), scope, _markers: PhantomData }
    }

    /// Closes the open block and opens one under `F`; the beans `F` asks
    /// join the init part. Generics: `F` filter, `B` module, `M` the
    /// entries with the closed block.
    pub(crate) fn rescope<F, B>(self) -> MapList<F::Entries, E, Open<F, Empty>>
    where
        S: Shut<N, B>,
        F: Admits<S::Entries, B>,
    {
        let entries = F::admit(self.scope.shut(self.entries));
        MapList { entries, scope: Open::new(), _markers: PhantomData }
    }

    pub(crate) fn reemit<T>(self) -> MapList<N, T, S> {
        MapList { entries: self.entries, scope: self.scope, _markers: PhantomData }
    }
}

// Generics: `N` entries, `E` event, `S` open block.
impl<N, E, S> ContextTick for MapList<N, E, S> {}

/// Appends one entry that needs no init part under the list's current
/// filter: a system ([`MapEntry`]), or an applied operator.
///
/// It only stores the entry. Whether one more fits is asked of the open
/// block ([`Room`]): the seventeenth reads `PipelineError<2>` there.
#[doc(hidden)]
// Generics: `L` the entry.
pub trait PushLeaf<L> {
    /// Tick after the push.
    type Out: ContextTick;
    /// Stores `entry` in the open block.
    fn push_leaf(self, entry: L) -> Self::Out;
}

// Generics: `L` entry, `I` init slot, `N` entries, `E` event, `S` open block.
impl<L, I, N, E, S> PushLeaf<L> for Pipe<I, MapList<N, E, S>>
where
    S: Room<Status: OpOk>,
    I: ContextTick,
    S: PushEntry<L>,
{
    type Out = Pipe<I, MapList<N, E, S::Out>>;

    fn push_leaf(self, entry: L) -> Self::Out {
        Pipe::new(self.init, self.list.push(entry))
    }
}

/// Init part and systems of one pipeline.
///
/// Generics: `K` one mark per provide slot: the children in `I`, `I` init
/// part: the children in init order, `L` blocks.
pub struct Stages<K, I, L> {
    pub(crate) init: I,
    pub(crate) maps: L,
    _markers: PhantomData<K>,
}

/// Empty stages: no child to initialise, no system.
pub struct EmptyStages;

impl EmptyStages {
    /// Builds [`OfConfig`]`<Self>`.
    #[must_use]
    #[inline]
    pub fn empty() -> OfConfig<Self> {
        Stages { init: EmptySlots::empty(), maps: EmptySlots::empty(), _markers: PhantomData }
    }
}

impl Config for EmptyStages {
    type Type = Stages<<Fresh as Start>::Marks, OfConfig<EmptySlots>, OfConfig<EmptySlots>>;
}

// A system goes to the blocks. Generics: `K` marks, `I` init part,
// `L` systems, `N` new entry.
impl<K, I, L, N> PushEntry<N> for Stages<K, I, L>
where
    L: PushEntry<N>,
{
    type Out = Stages<K, I, L::Out>;

    fn push(self, entry: N) -> Self::Out {
        Stages { init: self.init, maps: self.maps.push(entry), _markers: PhantomData }
    }
}

/// The mark of a provide slot meets a `.forward` of child `P`.
///
/// Generics: `P` child bean, `B` its parent module, `Q` init part.
#[doc(hidden)]
pub trait Admit<P, B, Q> {
    /// The init part after the step.
    type Queue;
    /// Appends `P` unless the init part already holds it.
    fn admit(queue: Q) -> Self::Queue;
}

// The first `.forward` of `P`: it joins the init part, last.
// Generics: `P` child, `B` parent, `Q` init part.
impl<P, B, Q> Admit<P, B, Q> for Free
where
    Q: PushEntry<Forward<P, B>>,
{
    type Queue = Q::Out;

    fn admit(queue: Q) -> Self::Queue {
        queue.push(Forward::new())
    }
}

// A later `.forward` of `P`: the init part keeps its place.
// Generics: `P` child, `B` parent, `Q` init part.
impl<P, B, Q> Admit<P, B, Q> for Made<P> {
    type Queue = Q;

    fn admit(queue: Q) -> Self::Queue {
        queue
    }
}

/// Admits child `P` of module `B` to the init part, at its first `.forward`.
/// The entry of the `.forward` itself goes to the open block.
///
/// Generics: `P` child bean, `B` its parent module.
#[doc(hidden)]
pub trait Enlist<P, B> {
    /// Stages with `P` in the init part.
    type Out;
    /// Admits the child.
    fn enlist(self) -> Self::Out;
}

// Generics: `K` marks, `I` init part, `L` blocks, `P` child, `B` parent,
// `M` the mark of `P`'s slot.
impl<K, I, L, P, B, M> Enlist<P, B> for Stages<K, I, L>
where
    B: At<P>,
    K: Take<B::Ix, Out = M>,
    M: Admit<P, B, I>,
{
    type Out = Stages<K::With<Made<P>>, M::Queue, L>;

    fn enlist(self) -> Self::Out {
        Stages { init: M::admit(self.init), maps: self.maps, _markers: PhantomData }
    }
}

// A walk visits the blocks. Generics: `R` resources, `K` marks, `I` init
// part, `L` blocks.
impl<R, K, I, L: Hand<R>> Hand<R> for Stages<K, I, L> {
    fn hand<V>(&self, op: V, res: &mut R, walk: &mut V::Walk)
    where
        V: Copy + WalkStrategy,
    {
        self.maps.hand(op, res, walk);
    }
}

/// Entries whose init part can be run over the borrows `R`.
///
/// Generics: `R` borrows.
#[doc(hidden)]
pub trait Makes<R> {
    /// Walks every child in init order under scenario `V`: makes it, or
    /// notes it for a rollback. Generics: `V` the walk.
    fn each_child<V: Copy + WalkStrategy>(&self, walk: V, res: &mut R, carried: &mut V::Walk);
}

// Generics: `R` borrows, `K` marks, `I` init part, `L` blocks.
impl<R, K, I: Hand<R>, L> Makes<R> for Stages<K, I, L> {
    fn each_child<V: Copy + WalkStrategy>(&self, walk: V, res: &mut R, carried: &mut V::Walk) {
        self.init.hand(walk, res, carried);
    }
}
