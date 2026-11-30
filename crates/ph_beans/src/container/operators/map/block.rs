//! Blocks: the systems placed under one `.filter`, behind one test.
//!
//! A pipeline always has one open block ([`Open`]): `.filter(F)` opens the
//! block of `F`, and before the first `.filter` the block has no filter.
//! `.map` and `.forward` push their entries into it, with the push of the
//! list ([`PushEntry`]). The next `.filter` and `.build()` close it
//! ([`Shut`], through [`Rescope`]): the [`Block`] goes to the map list. A walk tests the filter
//! of a block once, then runs its entries with no further test. This holds
//! for any filter: events are decided at build time for the whole block,
//! and a filter that asks a bean is read once.

use crate::common::config::OfConfig;
use crate::common::tuple::list::{EmptySlots, List, PushEntry, Room};
use crate::container::operators::build::built::Valid;
use crate::container::operators::filter::ast::ask::Admits;
use crate::container::operators::map::entries::MapList;
use crate::container::operators::pipeline::{ContextTick, Pipe};
use core::marker::PhantomData;

/// The entries placed under filter `F` in module `B`, closed.
///
/// Generics: `F` filter, `B` module, `C` entries.
pub struct Block<F, B, C> {
    pub(crate) children: C,
    _markers: PhantomData<(F, B)>,
}

/// The block that the next `.map` writes to, under filter `F`. `C` is
/// [`Empty`] while it holds no entry.
///
/// Generics: `F` filter, `C` entries so far.
pub struct Open<F, C> {
    children: C,
    _markers: PhantomData<F>,
}

/// The entries of an open block that holds none.
pub struct Empty;

// Generics: `F` filter.
impl<F> Open<F, Empty> {
    pub(crate) const fn new() -> Self {
        Self { children: Empty, _markers: PhantomData }
    }
}

// The first entry of a block: `.map` and `.forward` fill the open block
// with the list's own push. Generics: `F` filter, `N` entry.
impl<F, N> PushEntry<N> for Open<F, Empty>
where
    OfConfig<EmptySlots>: PushEntry<N>,
{
    type Out = Open<F, <OfConfig<EmptySlots> as PushEntry<N>>::Out>;

    fn push(self, entry: N) -> Self::Out {
        Open { children: EmptySlots::empty().push(entry), _markers: PhantomData }
    }
}

// Generics: `F` filter, `I` entries, `N` entry.
impl<F, I, N> PushEntry<N> for Open<F, List<I>>
where
    List<I>: PushEntry<N>,
{
    type Out = Open<F, <List<I> as PushEntry<N>>::Out>;

    fn push(self, entry: N) -> Self::Out {
        Open { children: self.children.push(entry), _markers: PhantomData }
    }
}

/// Closes the open block of module `B` into the entries `N` of its
/// pipeline.
///
/// Generics: `N` entries of the pipeline, `B` module.
#[doc(hidden)]
pub trait Shut<N, B> {
    /// The entries with the block, when it held an entry.
    type Entries;
    /// Moves the block to the entries.
    fn shut(self, entries: N) -> Self::Entries;
}

// An empty block is not stored: nothing would run, and reading its filter
// is not needed (a filter bean is read-only, and a scan with no system under
// it would take the change from the scans that have one). Generics: `F` filter, `N` entries, `B` module.
impl<F, N, B> Shut<N, B> for Open<F, Empty> {
    type Entries = N;

    fn shut(self, entries: N) -> N {
        entries
    }
}

// Generics: `F` filter, `I` entries of the block, `N` entries, `B` module.
impl<F, I, N, B> Shut<N, B> for Open<F, List<I>>
where
    N: PushEntry<Block<F, B, List<I>>>,
{
    type Entries = N::Out;

    fn shut(self, entries: N) -> Self::Entries {
        entries.push(Block { children: self.children, _markers: PhantomData })
    }
}

/// Closes the open block and opens one under filter `F` of module `B`.
/// `.filter(F)` does it for `F`, `.build()` for no filter.
/// Generics: `F` filter, `B` module.
#[doc(hidden)]
pub trait Rescope<F, B> {
    /// Tick after the scope change.
    type Out: ContextTick;
    /// Opens the block of `F`.
    fn rescope(self) -> Self::Out;
}

// Generics: `F` filter, `B` module, `I` init slot, `N` entries, `E` event,
// `S` open block, `M` the entries with the closed block.
impl<F, B, I, N, E, S, M> Rescope<F, B> for Pipe<I, MapList<N, E, S>>
where
    I: ContextTick,
    S: Shut<N, B, Entries = M>,
    F: Admits<M, B>,
{
    type Out = Pipe<I, MapList<F::Entries, E, Open<F, Empty>>>;

    fn rescope(self) -> Self::Out {
        Pipe::new(self.init, self.list.rescope::<F, B>())
    }
}

impl Room for Empty {
    type Status = Valid;
}

// The room of an open block is the room of its entries.
// Generics: `F` filter, `C` entries so far.
impl<F, C: Room> Room for Open<F, C> {
    type Status = C::Status;
}
