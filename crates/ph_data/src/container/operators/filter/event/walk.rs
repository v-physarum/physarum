//! How one walk of the map list decides what runs ([`WalkStrategy`]), the
//! walks a parent hands down to a child ([`Pass`]), and the strategy of a
//! direct emit ([`ConstEmit`]).
//!
//! The scope an emit belongs to: its outermost event.

use crate::container::operators::build::info::ModuleDesc;
use crate::container::operators::filter::ast::ask::Passes;
use crate::container::operators::filter::ast::node::On;
use crate::container::operators::filter::event::eval::ConstMatch;
use crate::container::operators::filter::event::forward::Child;
use crate::container::operators::filter::event::mask::When;
use crate::container::operators::filter::event::mask::{Collect, EmitBit, EmitIx, EmitMask};
use core::marker::PhantomData;

/// How one walk decides what runs.
///
/// A pipeline keeps its systems in blocks: the walk tests the filter of a
/// block once ([`open`](Self::open)) and gives the walk of its entries.
/// The const emit is a struct here; the queued path is in
/// `filter/event/deferred.rs`, the life walks in `build/life.rs`.
/// Tuple fan-out is one [`Hand::hand`] (rule 8) — not a method per mode.
pub trait WalkStrategy {
    /// What one walk of this strategy carries at run time. An emit
    /// carries nothing.
    type Walk;

    /// When this walk runs: what it opens and runs is read from it at build
    /// time ([`When::opens`], [`When::maps`]).
    const WHEN: When;

    /// Whether a system this walk reaches runs. Outside a block it is the
    /// walk's own answer; inside one, the answer of the block. A walk over
    /// the children alone runs none.
    fn maps(&self) -> bool {
        const { Self::WHEN.maps() }
    }

    /// Tests the filter `F` of a block once. `Some` is the walk of its
    /// entries; `None` skips the block. `inside` describes the entries.
    ///
    /// Generics: `F` filter, `B` module, `R` its borrows.
    /// Decided at build time: a block of another moment is not in the code.
    fn open<F, B, R>(
        &self,
        _res: &mut R,
        _walk: &mut Self::Walk,
        _inside: ModuleDesc,
    ) -> Option<Self>
    where
        Self: Sized + Copy,
        F: Collect + Passes<B, R>,
    {
        const { Self::WHEN.opens(F::WHEN) }.then_some(*self)
    }

    /// Reaches child `P`: its filter has passed, or it stands under none.
    /// An emit runs it; a walk over the init part makes or destroys it.
    ///
    /// Generics: `P` child, `B` its parent module, `R` borrows.
    fn enter<P: Child<B, R>, B, R>(&self, res: &mut R, walk: &mut Self::Walk);
}

/// A walk that runs one event through a module and, by `.forward`, through
/// its children: the direct emit ([`ConstEmit`]) or one deferred path
/// (`Queued`). One method takes either (rule 8): there is no method per mode.
pub trait Pass: WalkStrategy<Walk = ()> + Copy {
    /// The emit this walk belongs to.
    type Emit: Collect + ScopeHost;
    /// Whether the events deferred into [`Emit`](Self::Emit) run after this
    /// walk. The direct emit runs them; a deferred path is one of them.
    const DRAINS: bool;
}

/// Const plan: `F::Against::<E>::MATCHES`.
/// Generics: `E` emit event.
pub struct ConstEmit<E> {
    _markers: PhantomData<E>,
}

// Generics: `E` emit event.
impl<E> ConstEmit<E> {
    pub(crate) const fn new() -> Self {
        Self { _markers: PhantomData }
    }
}

// Generics: `E` emit event.
impl<E> Copy for ConstEmit<E> {}

// Generics: `E` emit event.
impl<E> Clone for ConstEmit<E> {
    fn clone(&self) -> Self {
        *self
    }
}

// Generics: `E` emit tree ([`Collect`]).
impl<E: Collect + ScopeHost> WalkStrategy for ConstEmit<E> {
    type Walk = ();
    const WHEN: When = When::Emit;

    // A filter that asks no data is decided here, at build time: a miss
    // deletes the block, a hit leaves direct calls. One that asks a data is
    // read whole at run time, over the constant mask of the emit.
    fn open<F, B, R>(&self, res: &mut R, (): &mut (), _inside: ModuleDesc) -> Option<Self>
    where
        F: Collect + Passes<B, R>,
    {
        let passes = if const { <F as Passes<B, R>>::ASKS } {
            F::passes(const { E::MASK }, res)
        } else {
            const { F::Against::<E>::MATCHES }
        };
        passes.then_some(*self)
    }

    // The child runs for the same emit: its own filters decide at build time.
    fn enter<P: Child<B, R>, B, R>(&self, res: &mut R, (): &mut ()) {
        P::run(res, *self);
    }
}

// Generics: `E` emit tree ([`Collect`]).
impl<E: Collect + ScopeHost> Pass for ConstEmit<E> {
    type Emit = E;
    const DRAINS: bool = true;
}

/// Outermost event of an emit tree. `()` has no scope.
#[doc(hidden)]
pub trait ScopeHost {
    /// The bit of the scope event; [`EmitMask::EMPTY`] when there is none.
    const SCOPE: EmitMask;
}

impl ScopeHost for () {
    const SCOPE: EmitMask = EmitMask::EMPTY;
}

// Generics: `E` scope event, `I` nested emit tree.
impl<E, I> ScopeHost for On<E, I>
where
    E: EmitBit,
{
    const SCOPE: EmitMask = EmitMask::from_bit(<E as EmitIx>::BIT);
}
