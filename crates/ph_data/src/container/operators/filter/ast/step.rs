//! `.filter` keeps `E` for predicates and replaces it when the argument is
//! an `On` spine.
//!
//! Each node states that policy on [`FilterDesc`], read through one blanket
//! ([`ApplyFilter`]). The step is the config `SetFilter`.

use crate::container::operators::filter::ast::info::{FilterDesc, RootScope};
use crate::container::operators::filter::ast::shape::{ApplyFilter, NestOk, NodeForm};
use crate::container::operators::filter::event::mask::HostedBy;
use crate::container::operators::init::step::Init;
use crate::container::operators::map::block::Rescope;
use crate::container::operators::pipeline::{ContextTick, Ctx, CtxConfig};
use crate::container::operators::resources::info::OpOk;
use crate::container::operators::resources::resource::{AccSet, Rewait};
use core::marker::PhantomData;

/// Config of `.filter`: opens a block under the filter `F`.
#[doc(hidden)]
pub struct SetFilter<F> {
    pub(crate) _markers: PhantomData<F>,
}

// A filter is an operator of the filter tree ([`NodeForm`]); `Destroy::ON`
// is not one, and has its own config impl (`container/operators/destroy.rs`).
// The filter closes the open block and opens one under itself ([`Rescope`]);
// it decides the next event scope and the args after a wait
// ([`ApplyFilter`]); every event it names has a bit in the registry of the
// module ([`HostedBy`]).
// Generics: `E` event, `B` module, `A` live args, `S` status, `T` tick,
// `F` filter.
impl<E, B, A, S, T, F> CtxConfig<Init<E, Ctx<B, A, S, T>>> for SetFilter<F>
where
    F: NodeForm + HostedBy<B> + ApplyFilter<E, A>,
    A: AccSet,
    T: ContextTick + Rescope<F, B>,
    F::NextArgs: AccSet,
{
    type Out = Init<F::NextE, Ctx<B, F::NextArgs, S, T::Out>>;

    fn apply(self, tip: Init<E, Ctx<B, A, S, T>>) -> Self::Out {
        Init::new(Ctx::new(Rescope::<F, B>::rescope(tip.into_context().tick)))
    }
}

// Generics: `E` event, `C` context.
impl<E, C> Init<E, C> {
    /// Installs a filter. An `On` spine replaces `E`. A predicate leaves `E`.
    ///
    /// A `Mut` marker in the filter clears the live accessor set.
    #[allow(clippy::needless_pass_by_value)]
    pub fn filter<F>(self, filter: F) -> <SetFilter<F> as CtxConfig<Self>>::Out
    where
        SetFilter<F>: CtxConfig<Self>,
    {
        let _ = filter;
        SetFilter { _markers: PhantomData }.apply(self)
    }
}

// Generics: `E` event, `A` live args, `F` operator.
impl<E, A, F> ApplyFilter<E, A> for F
where
    F: FilterDesc<Root: NestOk + RootScope<E>, Bits: OpOk>,
    A: Rewait<F::Mut>,
{
    type NextE = <F::Root as RootScope<E>>::Out;
    type NextArgs = A::Out;
}
