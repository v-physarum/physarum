//! `Init`: record resource claims and one init system.
//!
//! The configs of `.init_state` and `.try_init_state` ([`CtxConfig`]) live
//! here, each with every check of its step.
//!
//! [`InitSys`] is the init system of a module: run once over the borrows of
//! a new instance.
//!
//! `.try_init_state` stores an init function that can fail; its
//! [`ErrorCode`] comes out of [`Run::init`](crate::Run::init).

use crate::container::data::info::DataInfo;
use crate::container::data::instance::lend::Borrows;
use crate::container::data::instance::owned::Stored;
use crate::container::data::state::{Blank, NoState, StateValue};
use crate::container::operators::build::built::{NeedBuild, Phase};
use crate::container::operators::map::step::Sys;
use crate::container::operators::pipeline::{Ctx, CtxConfig, Descriptor, FreshInit};
use crate::container::operators::resources::args::ClaimShape;
use crate::container::operators::resources::info::OpOk;
use crate::container::operators::resources::read::{Claim, Sees};
use crate::container::operators::resources::resource::AccSet;
use core::marker::PhantomData;

/// Pipeline before `.build()`.
///
/// `E` is the event path. `()` means no event scope yet.
/// Generics: `E` event, `C` context.
#[must_use = "call inject_resources, init_state, and build"]
pub struct Init<E, C> {
    context: C,
    _markers: PhantomData<E>,
}

// Generics: `E` event, `C` context.
impl<E, C> Init<E, C> {
    pub(crate) fn new(context: C) -> Self {
        Self { context, _markers: PhantomData }
    }

    pub(crate) fn into_context(self) -> C {
        self.context
    }
}

// Generics: `E` event, `C` context.
impl<E, C> Descriptor for Init<E, C>
where
    C: Descriptor,
{
    type Status = C::Status;
    type Accessors = C::Accessors;
}

/// What an init function returns, `Self`, is the value of the state `S` of
/// its module ([`StateValue::Value`]).
///
/// A module whose state is [`NoState`](crate::NoState) has no such
/// function: nothing outside the library makes that value.
/// Generics: `S` state of the module.
#[doc(hidden)]
#[diagnostic::on_unimplemented(
    message = "pipeline not ready: Descriptor::Status = `PipelineError<9>` (init returns `{Self}`)",
    label = "fix Descriptor::Status",
    note = "the init function does not return the value of the module state `{S}`; PipelineError<9> — docs/errors.md"
)]
pub trait InitOf<S> {}

// The compiler reports a failure here as `InitOf`, with its code, and does
// not descend to the bound inside. Generics: `S` state, `R` its value.
#[diagnostic::do_not_recommend]
impl<S: StateValue<Value = R>, R> InitOf<S> for R {}

/// Config of `.init_state`: stores the init function `H`.
#[doc(hidden)]
pub struct SetInit<H>(pub(crate) H);

// The phase allows one init ([`Phase::Init`]). The function is read over
// the claim that is live here and gives the value of the state
// ([`InitOf`]). The status after it is [`NeedBuild`].
// Generics: `E` event, `B` data, `A` args, `S` status, `T` tick, `H` init
// handler, `R` what the function returns.
impl<E, B, A, S, T, H, R> CtxConfig<Init<E, Ctx<B, A, S, T>>> for SetInit<H>
where
    S: Phase<Init: OpOk>,
    A: AccSet + Claim<B>,
    T: FreshInit,
    B: DataInfo,
    H: InitSys<B, A> + for<'a> Fn(A::Arg<'a>) -> R,
    R: InitOf<B::State>,
{
    type Out = Init<E, Ctx<B, A, NeedBuild, T::Ready<Sys<B, A, H>>>>;

    fn apply(self, tip: Init<E, Ctx<B, A, S, T>>) -> Self::Out {
        Init::new(Ctx::new(tip.into_context().tick.install(Sys::new(self.0))))
    }
}

// Generics: `E` event, `C` context.
impl<E, C> Init<E, C> {
    /// Stores a pure init function (rule 18) with the live claim. The
    /// function runs once per instance, in [`Run::init`](crate::Run::init):
    /// it sees the provided states and the injects passed there.
    /// A default state is `.init_state(|_| Default::default())`.
    /// A module with `State = NoState` takes no init function
    /// ([`PipelineError`](crate::PipelineError)`<9>`) and is built without one.
    /// A second call is [`PipelineError`](crate::PipelineError)`<1>` (see `docs/errors.md`).
    pub fn init_state<H>(self, handler: H) -> <SetInit<H> as CtxConfig<Self>>::Out
    where
        SetInit<H>: CtxConfig<Self>,
    {
        SetInit(handler).apply(self)
    }
}

/// An init function for module `B` under claim `A`.
///
/// The checks sit on the handler type. While the handler is still being
/// inferred the compiler cannot reject `.init_state` early (`E0599`), so a
/// failure prints its coded message. Generics: `B` module, `A` claim.
#[doc(hidden)]
pub trait InitSys<B: DataInfo, A> {
    /// Runs the function over its claim and gives the value of the state.
    /// The claim is taken from the borrows of one call: the provided
    /// states and the injects.
    ///
    /// A kept state takes the value once, when the instance is made. A
    /// computed one takes it on every read. Generics: `R` those borrows.
    ///
    /// # Errors
    /// The code of the init function, when it fails.
    fn make<R>(&self, full: &mut R) -> Result<<B::State as StateValue>::Value, ErrorCode>
    where
        A: Sees<B, R>;
}

/// The init system of a module whose state is [`NoState`]: it makes
/// [`NoState`]. `.build()` stores it when no `.init_state` ran.
pub struct NoInit;

// Generics: `B` module without state, `A` claim.
impl<B: DataInfo<State = NoState>, A> InitSys<B, A> for NoInit {
    fn make<R>(&self, _full: &mut R) -> Result<NoState, ErrorCode>
    where
        A: Sees<B, R>,
    {
        Ok(NoState::blank())
    }
}

/// An init function that can fail: `.try_init_state` stores it so.
/// Generics: `H` init handler.
pub struct Try<H>(pub(crate) H);

// An init function that cannot fail gives `Ok` with no test: it pays
// nothing for the ones that can. Generics: `B` module, `A` claim, `H` init
// handler.
impl<B, A, H> InitSys<B, A> for H
where
    B: Stored<Injects: ClaimShape> + for<'s, 'x> Borrows<'s, 'x>,
    for<'s, 'x> A: Sees<B, <B as Borrows<'s, 'x>>::Full>,
    H: for<'a> Fn(<A as Claim<B>>::Arg<'a>) -> <B::State as StateValue>::Value,
{
    #[inline]
    fn make<R>(&self, full: &mut R) -> Result<<B::State as StateValue>::Value, ErrorCode>
    where
        A: Sees<B, R>,
    {
        Ok(A::call(full, self))
    }
}

// Generics: `B` module, `A` claim, `H` init handler.
impl<B, A, H> InitSys<B, A> for Try<H>
where
    B: Stored<Injects: ClaimShape> + for<'s, 'x> Borrows<'s, 'x>,
    for<'s, 'x> A: Sees<B, <B as Borrows<'s, 'x>>::Full>,
    H: for<'a> Fn(<A as Claim<B>>::Arg<'a>) -> Result<<B::State as StateValue>::Value, ErrorCode>,
{
    #[inline]
    fn make<R>(&self, full: &mut R) -> Result<<B::State as StateValue>::Value, ErrorCode>
    where
        A: Sees<B, R>,
    {
        A::call(full, &self.0)
    }
}

/// The code of an init that failed. The application gives it its meaning;
/// the library passes it through unchanged.
///
/// [`Run::init`](crate::Run::init) returns it when an init function of the
/// module or of one of its children fails. What was made before it is
/// destroyed first.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ErrorCode(pub u32);

/// What an init function that can fail returns, `Self`, is
/// `Result<V, ErrorCode>` with `V` the value of the state `S` of its module,
/// and `S` is kept in the instance ([`StateValue::TryInit`]).
/// Generics: `S` state of the module.
#[doc(hidden)]
#[diagnostic::on_unimplemented(
    message = "pipeline not ready: Descriptor::Status = `PipelineError<9>` (init returns `{Self}`)",
    label = "fix Descriptor::Status",
    note = "the init function does not return `Result<_, ErrorCode>` over the value of the module state `{S}`, or that state is computed on every read; PipelineError<9> — docs/errors.md"
)]
pub trait TryInitOf<S> {}

// Generics: `S` state, `V` its value.
#[diagnostic::do_not_recommend]
impl<S: StateValue<Value = V, TryInit: OpOk>, V> TryInitOf<S> for Result<V, ErrorCode> {}

/// Config of `.try_init_state`: stores an init function `H` that can fail.
#[doc(hidden)]
pub struct SetTryInit<H>(pub(crate) H);

// As [`SetInit`], for a function that gives `Result<_, ErrorCode>`
// ([`TryInitOf`]): it is stored as [`Try`].
// Generics: `E` event, `B` data, `A` args, `S` status, `T` tick, `H` init
// handler, `R` what the function returns.
impl<E, B, A, S, T, H, R> CtxConfig<Init<E, Ctx<B, A, S, T>>> for SetTryInit<H>
where
    S: Phase<Init: OpOk>,
    A: AccSet + Claim<B>,
    T: FreshInit,
    B: DataInfo,
    Try<H>: InitSys<B, A>,
    H: for<'a> Fn(A::Arg<'a>) -> R,
    R: TryInitOf<B::State>,
{
    type Out = Init<E, Ctx<B, A, NeedBuild, T::Ready<Sys<B, A, Try<H>>>>>;

    fn apply(self, tip: Init<E, Ctx<B, A, S, T>>) -> Self::Out {
        let tick = tip.into_context().tick;
        Init::new(Ctx::new(tick.install(Sys::new(Try(self.0)))))
    }
}

// Generics: `E` event, `C` context.
impl<E, C> Init<E, C> {
    /// Stores an init function that can fail: it gives
    /// `Result<_, `[`ErrorCode`]`>`, and the code comes out of
    /// [`Run::init`](crate::Run::init).
    pub fn try_init_state<H>(self, handler: H) -> <SetTryInit<H> as CtxConfig<Self>>::Out
    where
        SetTryInit<H>: CtxConfig<Self>,
    {
        SetTryInit(handler).apply(self)
    }
}
