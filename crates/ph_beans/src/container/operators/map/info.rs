//! The descriptors of a map list: [`Steps`] folds its entries into the
//! constant [`ModuleDesc`]; [`MapsDesc`], [`SysDesc`] and [`CarrierDesc`]
//! describe the list, one system and a list carrier. Nothing is stored in
//! the pipeline value.
//!
//! The fold follows the carriers of [`crate::common::tuple::list`]: a tuple
//! joins its children (one impl per length a carrier holds, rules 11–12), a
//! leaf names its own step.
//!
//! This is a second table beside `Hand`: a constant cannot be folded by a
//! walk over values. The owner allowed it as an exception to rule 23.

use crate::common::tuple::list::{End, Full, Group, Head, List};
use crate::container::operators::build::info::ModuleDesc;
use crate::container::operators::filter::event::mask::Collect;
use crate::container::operators::filter::event::mask::When;
use crate::container::operators::map::block::Block;
use crate::container::operators::map::entries::{Forward, MapEntry, MapList, Stages};
use crate::container::operators::map::step::Sys;

/// What a map list holds. An `impl` names the list of a tick through this
/// descriptor and does not unpack [`MapList`] in its head (rule 9).
#[doc(hidden)]
pub trait MapsDesc {
    /// The entries: the children to initialise and the systems.
    type Entries;
    /// The emit tree recorded so far.
    type Emit;
    /// Borrows the entries.
    fn maps_entries(&self) -> &Self::Entries;
}

// Generics: `N` entries, `E` emit tree, `S` filter scope.
impl<N, E, S> MapsDesc for MapList<N, E, S> {
    type Entries = N;
    type Emit = E;

    fn maps_entries(&self) -> &N {
        &self.entries
    }
}

/// A node of a map list, described at build time.
#[doc(hidden)]
pub trait Steps {
    /// What the steps under this node hold.
    const DESC: ModuleDesc;
}

// Generics: `H` handler.
impl<H> Steps for MapEntry<H> {
    const DESC: ModuleDesc = ModuleDesc::EMPTY.system();
}

// Generics: `P` child bean, `B` its parent.
impl<P, B> Steps for Forward<P, B> {
    const DESC: ModuleDesc = ModuleDesc::EMPTY.forward();
}

// The filter of a block is the filter of each entry in it. A block of
// `Destroy` listens to no event: its entries run when the instance is
// destroyed.
// Generics: `F` filter, `B` module, `C` entries.
impl<F: Collect, B, C: Steps> Steps for Block<F, B, C> {
    const DESC: ModuleDesc = match F::WHEN {
        When::Destroy => C::DESC.ending(),
        When::Emit | When::Init => C::DESC.listening(F::MASK),
    };
}

// The children are the entries of the init part: one per child.
// Generics: `K` marks, `I` init part, `L` systems.
impl<K, I: Steps, L: Steps> Steps for Stages<K, I, L> {
    const DESC: ModuleDesc = L::DESC.making(I::DESC);
}

// A carrier holds the steps of its payload: one impl for every carrier.
// Generics: `C` carrier.
impl<C: CarrierDesc<Inner: Steps>> Steps for C {
    const DESC: ModuleDesc = <C::Inner as Steps>::DESC;
}

impl Steps for () {
    const DESC: ModuleDesc = ModuleDesc::EMPTY;
}

// Generics: `E0` child slot.
impl<E0: Steps> Steps for (E0,) {
    const DESC: ModuleDesc = E0::DESC;
}

// Generics: `E0`…`E1` child slots.
impl<E0: Steps, E1: Steps> Steps for (E0, E1) {
    const DESC: ModuleDesc = E0::DESC.join(E1::DESC);
}

// Generics: `E0`…`E2` child slots.
impl<E0: Steps, E1: Steps, E2: Steps> Steps for (E0, E1, E2) {
    const DESC: ModuleDesc = E0::DESC.join(E1::DESC).join(E2::DESC);
}

// Generics: `E0`…`E3` child slots.
impl<E0: Steps, E1: Steps, E2: Steps, E3: Steps> Steps for (E0, E1, E2, E3) {
    const DESC: ModuleDesc = E0::DESC.join(E1::DESC).join(E2::DESC).join(E3::DESC);
}

/// What a stored system is made of. An `impl` names the init slot of a tick
/// through this descriptor and does not unpack [`Sys`] in its head (rule 9).
#[doc(hidden)]
pub trait SysDesc {
    /// The module the system belongs to.
    type Bean;
    /// The claim it reads.
    type Claim;
    /// The handler it runs.
    type Handler;
    /// Borrows the handler.
    fn sys_handler(&self) -> &Self::Handler;
}

// Generics: `B` module, `A` claim, `H` handler.
impl<B, A, H> SysDesc for Sys<B, A, H> {
    type Bean = B;
    type Claim = A;
    type Handler = H;

    fn sys_handler(&self) -> &H {
        &self.handler
    }
}

/// Newtype list carrier: payload is [`Inner`](CarrierDesc::Inner).
///
/// [`List`], [`Head`], [`Group`], [`Full`], and [`End`] set this once
/// ([`ClaimDesc`](crate::ClaimDesc) style).
/// `Steps` reads [`Inner`](Self::Inner) with one blanket impl. `Hand` keeps one
/// impl per carrier: a blanket over every type would hide the coded error of
/// a leaf behind the unmet bound of its tuple.
#[doc(hidden)]
pub trait CarrierDesc {
    /// Inner payload.
    type Inner: ?Sized;
}

// Generics: `I` inner payload.
impl<I> CarrierDesc for List<I> {
    type Inner = I;
}

// An open slot with no items holds the empty tuple.
impl CarrierDesc for End {
    type Inner = ();
}

// Generics: `I` items.
impl<I> CarrierDesc for Group<I> {
    type Inner = I;
}

// Generics: `I` items.
impl<I> CarrierDesc for Full<I> {
    type Inner = I;
}

// Generics: `I` closed groups.
impl<I> CarrierDesc for Head<I> {
    type Inner = I;
}
