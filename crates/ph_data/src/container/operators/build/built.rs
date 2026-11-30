//! `.build()` seals the pipeline with [`Valid`](crate::Valid).
//!
//! `setup` returns a pipeline whose status is ready. The status markers, the
//! ready-check and [`PipelineError`] (a named ZST with a numeric code; code
//! table: `docs/errors.md`) are here too.

use crate::container::data::info::DataInfo;
use crate::container::data::state::NoState;
use crate::container::operators::build::run::Update;
use crate::container::operators::init::step::{Init, NoInit};
use crate::container::operators::map::block::Rescope;
use crate::container::operators::map::step::Sys;
use crate::container::operators::pipeline::{
    Context, ContextTick, Ctx, CtxConfig, Descriptor, FreshInit,
};
use crate::container::operators::resources::args::ClaimShape;
use crate::container::operators::resources::resource::AccSet;

/// Seals a concrete [`Ctx`] for `.build()`. It stays beside the config
/// ([`CtxConfig`]) because it carries the check by status and its message.
#[doc(hidden)]
#[diagnostic::on_unimplemented(
    message = "pipeline not ready: `.build()` needs a whole pipeline (tip `{Self}`)",
    label = "fix Descriptor::Status",
    note = "the tip names the status: `NeedInit` — a module with a state has no init function"
)]
pub trait SealBuilt: Sized {
    /// Context after the seal: status [`Valid`].
    type Out: Context;
    /// Installs [`Valid`].
    fn seal_built(self) -> Self::Out;
}

// `init_state` has run.
// Generics: `B` module, `A` args, `T` tick.
impl<B, A, T> SealBuilt for Ctx<B, A, NeedBuild, T>
where
    A: AccSet,
    T: ContextTick + Rescope<(), B>,
{
    type Out = Ctx<B, A, Valid, T::Out>;

    fn seal_built(self) -> Self::Out {
        Ctx::new(Rescope::<(), B>::rescope(self.tick))
    }
}

// A module without state has no init function: the library makes its
// `NoState`. Generics: `B` module, `A` args, `T` tick, `W` the tick with
// the init slot.
impl<B, A, T, W> SealBuilt for Ctx<B, A, NeedInit, T>
where
    A: AccSet,
    T: FreshInit<Ready<Sys<B, A, NoInit>> = W>,
    W: Rescope<(), B>,
    B: DataInfo<State = NoState>,
{
    type Out = Ctx<B, A, Valid, W::Out>;

    fn seal_built(self) -> Self::Out {
        Ctx::new(Rescope::<(), B>::rescope(
            self.tick.install(Sys::new(NoInit)),
        ))
    }
}

/// Config of `.build()`: seals the pipeline.
#[doc(hidden)]
pub struct SetBuilt;

// The seal carries the check by status and its message ([`SealBuilt`]).
// Generics: `E` event, `C` context.
impl<E, C> CtxConfig<Init<E, C>> for SetBuilt
where
    C: SealBuilt,
{
    type Out = Built<C::Out>;

    fn apply(self, tip: Init<E, C>) -> Self::Out {
        Built::new(tip.into_context().seal_built())
    }
}

/// Pipeline after `.build()`. Status is [`Valid`](crate::Valid).
///
/// It holds only systems. [`Run::init`](crate::Run::init) makes an instance
/// with the state; one pipeline can run several instances.
/// Generics: `C` context.
#[must_use = "call init, then emit into the instance"]
pub struct Built<C> {
    context: C,
}

// Generics: `C` context.
impl<C> Built<C> {
    fn new(context: C) -> Self {
        Self { context }
    }
}

// Generics: `C` context.
impl<C> Descriptor for Built<C>
where
    C: Descriptor,
{
    type Status = C::Status;
    type Accessors = C::Accessors;
}

// Generics: `E` event, `C` context.
impl<E, C> Init<E, C> {
    /// Closes the pipeline. A module with a state needs `.init_state` first.
    pub fn build(self) -> <SetBuilt as CtxConfig<Self>>::Out
    where
        SetBuilt: CtxConfig<Self>,
    {
        SetBuilt.apply(self)
    }
}

// Generics: `C` context.
impl<C> Built<C>
where
    C: Context,
{
    pub(crate) fn tick(&self) -> &C::Tick {
        self.context.tick()
    }
}

/// Finished pipeline for module `M`: an [`Update`] whose status is
/// [`PipelineOk`].
///
/// It adds no method. A pipeline is run only through its module
/// ([`Run`](crate::Run): `init`, `emit`, `defer`, `value`), and a module has
/// one pipeline, the one `Setup::setup` returns as `impl Tick<Self>`. A
/// pipeline that is not sealed is not returned. [`Update::DESC`] describes
/// it.
/// Generics: `M` module ([`DataInfo`]).
pub trait Tick<M: DataInfo>: Descriptor + Update<M>
where
    M::Injects: ClaimShape,
{
}

// Generics: `M` mask / match, `T` tick / type / tip.
impl<M, T> Tick<M> for T
where
    M: DataInfo,
    M::Injects: ClaimShape,
    T: Descriptor + Update<M> + Sized,
    T::Status: PipelineOk<T>,
{
}

/// Builds the pipeline for a data.
#[diagnostic::on_unimplemented(
    message = "pipeline not ready: Descriptor::Status = `PipelineError<6>` (`{Self}` has no pipeline)",
    label = "fix Descriptor::Status",
    note = "a data run with a pipeline (`Run`, `.forward`) implements `Setup`; PipelineError<6> — docs/errors.md"
)]
pub trait Setup: DataInfo + Sized
where
    Self::Injects: ClaimShape,
{
    /// Resources, init, then `.build()`. Needs [`PipelineOk`] for [`Tick`].
    /// A pipeline built for another data is rejected.
    fn setup(self) -> impl Tick<Self>;
}

/// The pipeline has been built.
pub struct Valid;

/// `init_state` has run and `.build()` has not.
pub struct NeedBuild;

/// The pipeline has not stored an init system.
pub struct NeedInit;

/// A warning status. The deprecated `.build()` path is a later slice.
pub struct WarnUnusedArgs;

/// The phase of a pipeline, described by its status: what each ordered
/// step answers when it is called in this phase.
///
/// A step that has its place in the order asks the status and requires the
/// answer to be [`Valid`]; a misplaced step reads its error code here.
#[doc(hidden)]
pub trait Phase {
    /// `.init_state` in this phase: [`Valid`] while no init is stored,
    /// `PipelineError<1>` after.
    type Init;
    /// `.release_state` in this phase: [`Valid`] once an init is stored,
    /// `PipelineError<16>` before.
    type Release;
}

impl Phase for NeedInit {
    type Init = Valid;
    type Release = PipelineError<16>;
}

impl Phase for NeedBuild {
    type Init = PipelineError<1>;
    type Release = Valid;
}

/// `Status` may leave `setup`.
///
/// Blocking statuses do not implement this. The message names the status
/// and the pipeline tip.
#[diagnostic::on_unimplemented(
    message = "pipeline not ready: Descriptor::Status = `{Self}` (tip `{T}`)",
    label = "fix Descriptor::Status",
    note = "one Status for the whole chain (build, events, accessors, DI); \
            error codes: docs/errors.md"
)]
// Generics: `T` tip.
pub trait PipelineOk<T> {}

// Generics: `T` tip.
impl<T> PipelineOk<T> for Valid {}

// Generics: `T` tip.
impl<T> PipelineOk<T> for WarnUnusedArgs {}

/// Pipeline step failure (init / map cap).
///
/// Generics: `V` code — see [`docs/errors.md`](../../../../docs/errors.md).
pub struct PipelineError<const V: usize>;
