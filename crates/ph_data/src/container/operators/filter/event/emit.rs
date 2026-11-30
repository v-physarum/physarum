//! `.emit` records which events this pipeline activates.
//!
//! `.emit_providers` records the event of a module that provides one.

use core::marker::PhantomData;

use crate::container::data::{DataInfo, EventInfo, Provided};
use crate::container::operators::filter::ast::{NestOk, On};
use crate::container::operators::filter::event::HostedBy;
use crate::container::operators::filter::event::eval::UnionEmit;
use crate::container::operators::init::step::Init;
use crate::container::operators::map::entries::MapList;
use crate::container::operators::pipeline::{ContextTick, Ctx, CtxConfig, Pipe};
use crate::container::operators::resources::resource::AccSet;

/// Unions `T` into the emit parameter and stores the resulting tree on the tick.
/// Generics: `T` emit tree.
pub trait EmitUnion<T>: Sized {
    /// Tick after the union.
    type Out: ContextTick;
    /// Stores the unioned tree.
    fn union_emit(self) -> Self::Out;
}

// Generics: `T` emit tree, `I` inner path, `N` new entry, `E` event tip, `S` strategy.
impl<T, I, N, E, S> EmitUnion<T> for Pipe<I, MapList<N, E, S>>
where
    I: ContextTick,
    E: UnionEmit<T>,
{
    type Out = Pipe<I, MapList<N, E::Out, S>>;

    fn union_emit(self) -> Self::Out {
        Pipe::new(self.init, self.list.reemit())
    }
}

/// Config of `.emit`: declares the emit tree `X`.
#[doc(hidden)]
pub struct SetEmit<X> {
    _markers: PhantomData<X>,
}

// The tree is well nested and every event of it has a bit in the registry
// of the module; it joins the tree already declared ([`EmitUnion`]).
// Generics: `E` event tip, `B` module, `A` args, `S` status, `T` tick, `X`
// emit tree.
impl<E, B, A, S, T, X> CtxConfig<Init<E, Ctx<B, A, S, T>>> for SetEmit<X>
where
    X: NestOk + HostedBy<B>,
    A: AccSet,
    T: ContextTick + EmitUnion<X>,
{
    type Out = Init<E, Ctx<B, A, S, T::Out>>;

    fn apply(self, tip: Init<E, Ctx<B, A, S, T>>) -> Self::Out {
        let tick = tip.into_context().tick;
        Init::new(Ctx::new(EmitUnion::<X>::union_emit(tick)))
    }
}

// Generics: `E` event tip, `C` context.
impl<E, C> Init<E, C> {
    /// Declares the events this pipeline may emit.
    #[allow(clippy::needless_pass_by_value)]
    pub fn emit<X>(self, tree: X) -> <SetEmit<X> as CtxConfig<Self>>::Out
    where
        SetEmit<X>: CtxConfig<Self>,
    {
        let _ = tree;
        SetEmit { _markers: PhantomData }.apply(self)
    }
}

/// The `On` node for this data's provider event.
#[doc(hidden)]
pub trait ProviderEvent {
    /// `On<E, ()>` for the one event in `Provides`.
    type Tree: NestOk;
}

// `Provides` is always a list. A module with one provided event names it
// as a list of one entry. Generics: `B` data, `X` its one entry, `E` the
// provided event.
impl<B, X, E> ProviderEvent for B
where
    B: DataInfo<Provides = (X,)>,
    X: Provided<Data = E>,
    E: EventInfo,
    On<E, ()>: NestOk,
{
    type Tree = On<E, ()>;
}

/// Config of `.emit_providers`: declares the event the module provides.
#[doc(hidden)]
pub struct SetProviders;

// Generics: `E` event, `B` data, `A` args, `S` status, `T` tick.
impl<E, B, A, S, T> CtxConfig<Init<E, Ctx<B, A, S, T>>> for SetProviders
where
    A: AccSet,
    B: ProviderEvent,
    T: ContextTick + EmitUnion<B::Tree>,
{
    type Out = Init<E, Ctx<B, A, S, T::Out>>;

    fn apply(self, tip: Init<E, Ctx<B, A, S, T>>) -> Self::Out {
        let tick = tip.into_context().tick;
        Init::new(Ctx::new(EmitUnion::<B::Tree>::union_emit(tick)))
    }
}

// Generics: `E` event, `C` context.
impl<E, C> Init<E, C> {
    /// Declares the event of a module that provides exactly one event.
    pub fn emit_providers(self) -> <SetProviders as CtxConfig<Self>>::Out
    where
        SetProviders: CtxConfig<Self>,
    {
        SetProviders.apply(self)
    }
}
