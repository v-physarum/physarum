//! The frame of a pipeline: [`Descriptor`], the linear [`Ctx`], and its configs.
//!
//! One status channel for the whole pipeline.
//!
//! Linear context: bean, args, status, and systems.
//!
//! A [`CtxConfig`] is the descriptor of one builder step: its
//! [`CtxConfig::Out`] is the tip after the step.
//!
//! Systems stored on [`Ctx`].

use crate::container::operators::resources::resource::AccSet;
use core::marker::PhantomData;

/// Pipeline health and the live accessor set.
///
/// `Accessors` is a stub in this slice. Filter rules fill it later.
pub trait Descriptor {
    /// `Valid`, a warning, or a blocking status for the whole chain.
    type Status;
    /// Live resource accessors claimed along the chain.
    type Accessors;
}

/// Bean, resource args, pipeline status, and the systems.
///
/// Operators stay flat. A step replaces fields through its config
/// ([`CtxConfig`]) instead of nesting another operator inside the context.
/// Generics: `B` bean, `A` args, `S` status, `T` tick.
pub struct Ctx<B, A, S, T> {
    pub(crate) tick: T,
    _markers: PhantomData<(B, S, A)>,
}

// Generics: `B` bean, `A` args, `S` status, `T` tick.
impl<B, A, S, T> Ctx<B, A, S, T> {
    pub(crate) fn new(tick: T) -> Self {
        Self { tick, _markers: PhantomData }
    }
}

// Generics: `B` bean, `A` args, `S` status, `T` tick.
impl<B, A, S, T> Descriptor for Ctx<B, A, S, T>
where
    A: AccSet,
{
    type Status = S;
    type Accessors = A::Set;
}

/// The context half of a descriptor: which bean, which args, which systems.
///
/// The next tip is the [`Out`](CtxConfig::Out) of the step's config.
/// There is no separate `WithArgs` / `WithStatus` / `WithTick` GAT.
pub trait Context: Descriptor + Sized {
    /// Bean the pipeline builds.
    type Bean;
    /// Resource claims recorded by `.inject_resources`.
    type Args;
    /// Systems stored for this pipeline.
    type Tick: ContextTick;

    /// Borrows the systems.
    fn tick(&self) -> &Self::Tick;
}

// Generics: `B` right / bean, `A` left / args, `S` status / state / strategy, `T` tick / type / tip.
impl<B, A, S, T> Context for Ctx<B, A, S, T>
where
    A: AccSet,
    T: ContextTick,
{
    type Bean = B;
    type Args = A;
    type Tick = T;

    fn tick(&self) -> &Self::Tick {
        &self.tick
    }
}

/// The config of a builder step: what the step does to the tip `I` of a
/// pipeline.
///
/// Every step is one config (`SetMap`, `SetFilter`, …). Its impl for a tip
/// states every check of the step in its `where` clause, and its
/// [`Out`](Self::Out) is the next tip. A builder method asks nothing else:
/// `SetMap<H>: CtxConfig<Self>`. The bound's own type holds the argument of
/// the step, so the compiler puts it aside until it has read the argument.
/// Generics: `I` init tip (an [`Init`](crate::Init)).
pub trait CtxConfig<I> {
    /// The tip after the step.
    type Out;
    /// Applies the step to `tip`.
    fn apply(self, tip: I) -> Self::Out;
}

/// No init system has been stored.
pub struct NoSystems;

/// Systems live on the context, not on the operators.
pub trait ContextTick {}

/// The init slot is still [`NoSystems`].
///
/// It only stores the system. Whether `.init_state` may run is asked of the
/// phase ([`Phase::Init`](crate::container::operators::build::built::Phase::Init)): a second call
/// reads `PipelineError<1>` there.
#[doc(hidden)]
pub trait FreshInit: ContextTick {
    /// Tick after the init step. Generics: `I` init system.
    type Ready<I: ContextTick>: ContextTick;

    /// Stores the init system.
    fn install<I: ContextTick>(self, init: I) -> Self::Ready<I>;
}

// Generics: `L` list.
impl<L> FreshInit for Pipe<NoSystems, L>
where
    L: ContextTick,
{
    type Ready<I: ContextTick> = Pipe<I, L>;

    fn install<I: ContextTick>(self, init: I) -> Self::Ready<I> {
        Pipe::new(init, self.list)
    }
}

impl ContextTick for NoSystems {}

/// Init slot plus the map list.
/// Generics: `I` init, `L` map list.
pub struct Pipe<I, L> {
    pub(crate) init: I,
    pub(crate) list: L,
}

// Generics: `I` init system, `L` list.
impl<I, L> Pipe<I, L> {
    pub(crate) fn new(init: I, list: L) -> Self {
        Self { init, list }
    }
}

// Generics: `I` init system, `L` list.
impl<I, L> ContextTick for Pipe<I, L>
where
    I: ContextTick,
    L: ContextTick,
{
}
