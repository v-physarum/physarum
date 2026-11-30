//! `.apply` runs the pipeline of an operator under the current filter.

use crate::common::tuple::each::Shape;
use crate::container::bean::info::BeanInfo;
use crate::container::bean::state::StateValue;
use crate::container::operators::apply::info::{DeclaredBy, Unprovided};
use crate::container::operators::apply::operator::{Applied, Operator};
use crate::container::operators::init::step::Init;
use crate::container::operators::map::entries::PushLeaf;
use crate::container::operators::pipeline::{ContextTick, Ctx, CtxConfig};
use crate::container::operators::resources::info::{InjectDesc, OpDesc, OpOk};
use crate::container::operators::resources::read::Claim;
use crate::container::operators::resources::resource::{AccSet, Live};
use core::marker::PhantomData;

/// Config of `.apply`: runs the pipeline of the operator `O`.
#[doc(hidden)]
pub struct SetApply<O> {
    _markers: PhantomData<O>,
}

// The bean declares the operator ([`DeclaredBy`]). The use list of the
// operator becomes the live claim, checked as `.inject_resources` checks a
// claim ([`InjectDesc`]): after a live `Mut` it needs a wait. The block and
// the event scope stay. An operator has no slot: a bean with a state or a
// provide is `PipelineError<14>` ([`StateValue::Slotless`], [`Unprovided`]).
// Generics: `E` event, `B` bean, `A` args, `S` status, `T` tick, `O`
// operator, `Q` its use list.
impl<E, B, A, S, T, O, Q> CtxConfig<Init<E, Ctx<B, A, S, T>>> for SetApply<O>
where
    A: AccSet,
    T: ContextTick + PushLeaf<Applied<O, B>>,
    O: Operator + Default + BeanInfo<Injects = Q>,
    O::State: StateValue<Slotless: OpOk>,
    O::Provides: Shape<Unprovided, Status: OpOk>,
    Q: Claim<B, Reach: OpOk>,
    O: DeclaredBy<B>,
    InjectDesc<A, Q>: OpDesc<B, Status: OpOk>,
    Live<Q>: AccSet,
{
    type Out = Init<E, Ctx<B, Live<Q>, S, T::Out>>;

    fn apply(self, tip: Init<E, Ctx<B, A, S, T>>) -> Self::Out {
        Init::new(Ctx::new(tip.into_context().tick.push_leaf(Applied::new())))
    }
}

/// Next pipeline after `.apply`: the form a trait of named operators is
/// written with (`fn fade(self) -> <Self as ApplyStep<Fade>>::Out`).
/// Generics: `O` operator.
pub trait ApplyStep<O>: Sized {
    /// Pipeline with the operator stored under the current filter.
    type Out;
    /// Stores the operator.
    fn apply(self, operator: O) -> Self::Out;
}

// It names the config of the step and nothing else.
// Generics: `E` event, `C` context, `O` operator.
impl<E, C, O> ApplyStep<O> for Init<E, C>
where
    SetApply<O>: CtxConfig<Self>,
{
    type Out = <SetApply<O> as CtxConfig<Self>>::Out;

    fn apply(self, operator: O) -> Self::Out {
        Init::apply(self, operator)
    }
}

// Generics: `E` event, `C` context.
impl<E, C> Init<E, C> {
    /// Runs the pipeline of operator `O` under the current filter, over the
    /// beans of this module the operator uses. The module declares the
    /// operator first ([`Applies`](crate::Applies)).
    #[allow(clippy::needless_pass_by_value)]
    pub fn apply<O>(self, operator: O) -> <SetApply<O> as CtxConfig<Self>>::Out
    where
        SetApply<O>: CtxConfig<Self>,
    {
        let _ = operator;
        SetApply { _markers: PhantomData }.apply(self)
    }
}
