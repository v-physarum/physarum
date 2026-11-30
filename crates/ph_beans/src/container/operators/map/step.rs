//! `.map` appends one handler, up to [`MAX_MAP_SYSTEMS`](crate::MAX_MAP_SYSTEMS).
//!
//! Systems a list walk can run.

use crate::container::operators::init::step::Init;
use crate::container::operators::map::entries::{MapEntry, PushLeaf};
use crate::container::operators::pipeline::{ContextTick, Ctx, CtxConfig};
use crate::container::operators::resources::read::{Claim, Sees};
use crate::container::operators::resources::resource::AccSet;
use core::marker::PhantomData;

/// Config of `.map`: stores the system `H`.
#[doc(hidden)]
pub struct SetMap<H>(pub(crate) H);

// The system reads the claim that is live at this `.map` ([`AccSet::Set`]).
// Generics: `E` event, `B` bean, `A` args, `S` status, `T` tick, `H` handler.
impl<E, B, A, S, T, H> CtxConfig<Init<E, Ctx<B, A, S, T>>> for SetMap<H>
where
    A: AccSet<Set: Claim<B>>,
    T: ContextTick + PushLeaf<MapEntry<Sys<B, A::Set, H>>>,
    H: for<'a> Fn(<A::Set as Claim<B>>::Arg<'a>),
{
    type Out = Init<E, Ctx<B, A, S, T::Out>>;

    fn apply(self, tip: Init<E, Ctx<B, A, S, T>>) -> Self::Out {
        let tick = tip.into_context().tick;
        Init::new(Ctx::new(tick.push_leaf(MapEntry::new(Sys::new(self.0)))))
    }
}

// Generics: `E` event, `C` context.
impl<E, C> Init<E, C> {
    /// Stores a pure map `fn` (rule 18). Prefer a function item over a closure.
    /// Its argument is the view of the claim that is live here, `()` when none is.
    /// The 17th call is [`PipelineError`](crate::PipelineError)`<2>` (see `docs/errors.md`).
    pub fn map<H>(self, handler: H) -> <SetMap<H> as CtxConfig<Self>>::Out
    where
        SetMap<H>: CtxConfig<Self>,
    {
        SetMap(handler).apply(self)
    }
}

/// A system the walk can run with the borrows `R` of one call.
///
/// Generics: `R` borrows lent by the running call.
pub trait MapSys<R> {
    /// Runs the system once.
    fn run(&self, res: &mut R);
}

/// A system of module `B` and the claim it reads: a `.map` handler, the
/// init handler that [`Run::init`](crate::Run::init) runs, or the destroy
/// system `.release_state` stores beside it.
///
/// Generics: `B` module, `A` claim, `H` handler.
pub struct Sys<B, A, H> {
    pub(crate) handler: H,
    _markers: PhantomData<(B, A)>,
}

// The init slot of a tick holds the init system.
// Generics: `B` module, `A` claim, `H` handler.
impl<B, A, H> ContextTick for Sys<B, A, H> {}

// Generics: `B` module, `A` claim, `H` handler.
impl<B, A, H> Sys<B, A, H> {
    pub(crate) const fn new(handler: H) -> Self {
        Self { handler, _markers: PhantomData }
    }
}

// Generics: `R` borrows, `B` module, `A` claim, `H` handler.
impl<R, B, A, H> MapSys<R> for Sys<B, A, H>
where
    A: Sees<B, R>,
    H: for<'a> Fn(A::Arg<'a>),
{
    fn run(&self, res: &mut R) {
        A::call(res, &self.handler);
    }
}
