//! `.inject_resources` replaces the claim set.
//!
//! Live resource set carried in the context args.

use crate::container::bean::info::BeanInfo;
use crate::container::operators::filter::ast::shape::{
    Flag, IdleEmit, JoinBoth, NodeForm, PairBody,
};
use crate::container::operators::init::step::Init;
use crate::container::operators::pipeline::{ContextTick, Ctx, CtxConfig};
use crate::container::operators::resources::info::{InjectDesc, OpDesc, OpOk};
use crate::container::operators::resources::read::Claim;
use core::marker::PhantomData;

/// A claim `.inject_resources` accepts: leaves (`X::T`, `*X::MUT`, …) joined by `&`.
pub trait StateGate<E> {}

/// [`NodeForm::Body`](NodeForm::Body) is allowed under scope `E`.
#[doc(hidden)]
pub trait GateParts<E> {}

// Every leaf of a filter can stand in a claim.
// Generics: `E` scope, `T` leaf ([`IdleEmit`]).
impl<E, T: IdleEmit> GateParts<E> for T {}

// Generics: `E` scope, `A` left operator, `B` right operator — And only ([`JoinBoth`]).
impl<E, A, B> GateParts<E> for PairBody<A, B, JoinBoth>
where
    A: StateGate<E>,
    B: StateGate<E>,
{
}

// Generics: `E` scope, `T` operator ([`NodeForm`]).
impl<E, T> StateGate<E> for T
where
    T: NodeForm,
    T::Body: GateParts<E>,
{
}

/// Config of `.inject_resources`: the claim `R` becomes the live claim.
#[doc(hidden)]
pub struct SetArgs<R> {
    pub(crate) _markers: PhantomData<R>,
}

// The claim replaces the args; the tick is not touched. The module can lend
// it ([`Claim`]), its leaves may stand under the scope ([`StateGate`]), and
// it may replace the live claim ([`InjectDesc`]).
// Generics: `E` event scope, `B` module, `A` args, `S` status, `T` tick,
// `R` claim.
impl<E, B, A, S, T, R> CtxConfig<Init<E, Ctx<B, A, S, T>>> for SetArgs<R>
where
    A: AccSet,
    T: ContextTick,
    B: BeanInfo,
    R: Claim<B> + StateGate<E>,
    InjectDesc<A, R>: OpDesc<B, Status: OpOk>,
    Live<R>: AccSet,
{
    type Out = Init<E, Ctx<B, Live<R>, S, T>>;

    fn apply(self, tip: Init<E, Ctx<B, A, S, T>>) -> Self::Out {
        Init::new(Ctx::new(tip.into_context().tick))
    }
}

// Generics: `E` event, `C` context.
impl<E, C> Init<E, C> {
    /// Replaces the claim set. `*E::MUT` needs `E` in scope.
    #[allow(clippy::needless_pass_by_value)]
    pub fn inject_resources<R>(self, resources: R) -> <SetArgs<R> as CtxConfig<Self>>::Out
    where
        SetArgs<R>: CtxConfig<Self>,
    {
        let _ = resources;
        SetArgs { _markers: PhantomData }.apply(self)
    }
}

/// The claim `C` is live.
/// Generics: `C` claim set.
pub struct Live<C> {
    _markers: PhantomData<C>,
}

/// A wait cleared the live claim. `C` is remembered for the init function.
pub struct Idle<C> {
    _markers: PhantomData<C>,
}

/// Projects the live accessor set.
pub trait AccSet {
    /// Markers still live for the next `.inject_resources`.
    type Set;
}

// Generics: `C` claim set.
impl<C> AccSet for Live<C> {
    type Set = C;
}

// Generics: `C` claim.
impl<C> AccSet for Idle<C> {
    type Set = ();
}

/// Applies a wait flag to the current args.
///
/// One blanket for [`Live`] (a wait makes it [`Idle`]), one for [`Idle`]
/// (always idle).
/// Generics: `F` wait flag.
#[doc(hidden)]
pub trait Rewait<F> {
    /// Args after the filter.
    type Out;
}

// Generics: `C` claim set, `F` wait flag.
impl<C, F> Rewait<F> for Live<C>
where
    F: Flag,
{
    type Out = F::If<Idle<C>, Live<C>>;
}

// Generics: `C` claim set, `F` wait flag.
impl<C, F> Rewait<F> for Idle<C> {
    type Out = Idle<C>;
}
