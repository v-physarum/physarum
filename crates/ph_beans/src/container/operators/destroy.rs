//! Destroying an instance is an event: [`Destroy`]. Its filter,
//! `Destroy::ON`, is the filter of a block like any other: the block
//! passes when the instance is destroyed, and for no emit.
//!
//! In the block a `.forward` destroys the child it names. The pipeline
//! writes the order, and a child that no block of `Destroy` names is not
//! destroyed. A module that owns something outside the instance releases
//! it in its destroy system: `.release_state`, the pair of `.init_state`.
//! [`Run::destroy`](crate::Run::destroy) emits the event: the blocks in the
//! order written, then the destroy system, so the children are destroyed
//! while the module still exists. Which entries run is decided at build
//! time, as for every direct emit.
//!
//! The destroy system of a tick, kept beside its init slot ([`Ends`]).
//! `Run::destroy` runs it through [`Ending`], after the blocks. It is a
//! direct call: nothing is tested at run time.

use crate::container::bean::info::BeanInfo;
use crate::container::bean::state::{StateValue, StateValueMut};
use crate::container::operators::build::built::{Phase, PipelineError, Valid};
use crate::container::operators::filter::ast::ask::{Admits, Passes};
use crate::container::operators::filter::ast::step::SetFilter;
use crate::container::operators::filter::event::eval::NeverMatch;
use crate::container::operators::filter::event::mask::When;
use crate::container::operators::filter::event::mask::{Collect, EmitMask};
use crate::container::operators::init::step::Init;
use crate::container::operators::map::block::Rescope;
use crate::container::operators::map::info::SysDesc;
use crate::container::operators::map::step::Sys;
use crate::container::operators::pipeline::{ContextTick, Ctx, CtxConfig, Pipe};
use crate::container::operators::resources::info::OpOk;
use crate::container::operators::resources::read::Claim;
use crate::container::operators::resources::read::Sees;
use crate::container::operators::resources::resource::AccSet;

/// The event of destroying an instance. It belongs to the library and to no
/// registry: every module can filter on it, with or without `EventReg`.
///
/// ```ignore
/// Device::query()
///     .init_state(open)
///     .release_state(close) // fn close(handle: &mut Handle, claim: ())
///     .forward(Buffer::MUT)
///     .filter(Destroy::ON)
///     .forward(Buffer::MUT) // the buffer goes first
///     .build()
/// ```
pub struct Destroy;

/// The filter of a block of [`Destroy`]: `Destroy::ON`.
#[derive(Clone, Copy)]
pub struct OnDestroy;

impl Destroy {
    /// The event, as the filter of its block.
    pub const ON: OnDestroy = OnDestroy;
}

// The filter is not an operator of the filter tree (`NodeForm`): the
// config of `.filter` for those operators would take it too, and it has a
// config impl of its own below. So it stands alone, not under `&`, `|` or an event, and states
// itself the three facts a block asks of its filter.

// It names no event of a registry: no emit opens its block. A walk that
// destroys opens it (`When::Destroy`).
impl Collect for OnDestroy {
    const MASK: EmitMask = EmitMask::EMPTY;
    const NEED: EmitMask = EmitMask::EMPTY;
    type Against<M: Collect> = NeverMatch;
    const WHEN: When = When::Destroy;
}

// It asks no bean and passes for no emitted event.
// Generics: `B` module, `R` its borrows.
impl<B, R> Passes<B, R> for OnDestroy {
    const ASKS: bool = false;

    fn passes(_mask: EmitMask, _res: &mut R) -> bool {
        false
    }
}

// It names no bean: nothing joins the init part.
// Generics: `N` entries, `B` module.
impl<N, B> Admits<N, B> for OnDestroy {
    type Entries = N;

    fn admit(entries: N) -> N {
        entries
    }
}

// `.filter(Destroy::ON)` opens the block of `Destroy`: the same config as
// any `.filter`, implemented for the one filter that is not an operator of
// the filter tree.
// Generics: `E` event, `B` module, `A` args, `S` status, `T` tick.
impl<E, B, A, S, T> CtxConfig<Init<E, Ctx<B, A, S, T>>> for SetFilter<OnDestroy>
where
    A: AccSet,
    T: ContextTick + Rescope<OnDestroy, B>,
{
    type Out = Init<E, Ctx<B, A, S, T::Out>>;

    fn apply(self, tip: Init<E, Ctx<B, A, S, T>>) -> Self::Out {
        let tick = tip.into_context().tick;
        Init::new(Ctx::new(Rescope::<OnDestroy, B>::rescope(tick)))
    }
}

/// Config of `.release_state`: stores the destroy system `H`.
#[doc(hidden)]
pub struct SetRelease<H>(pub(crate) H);

// The destroy system is a pure function (rule 18) over `&mut` the value of
// the module state, the one `.init_state` made, and the view of the claim
// live here. The phase allows it once an init is stored ([`Phase::Release`]),
// and the tick takes one ([`TakesEnd::Status`]).
// Generics: `E` event, `B` module, `A` args, `S` status, `T` tick, `H`
// destroy handler.
impl<E, B, A, S, T, H> CtxConfig<Init<E, Ctx<B, A, S, T>>> for SetRelease<H>
where
    S: Phase<Release: OpOk>,
    A: AccSet<Set: Claim<B>>,
    B: BeanInfo<State: StateValueMut>,
    T: TakesEnd<Status: OpOk>,
    H: for<'a> Fn(&mut <B::State as StateValue>::Value, <A::Set as Claim<B>>::Arg<'a>),
{
    type Out = Init<E, Ctx<B, A, S, T::With<Sys<B, A::Set, H>>>>;

    fn apply(self, tip: Init<E, Ctx<B, A, S, T>>) -> Self::Out {
        Init::new(Ctx::new(tip.into_context().tick.take_end(Sys::new(self.0))))
    }
}

// Generics: `E` event, `C` context.
impl<E, C> Init<E, C> {
    /// Stores the destroy system: a pure function (rule 18) over `&mut` the
    /// value of the module state and the live claim. It runs once per
    /// instance, in [`Run::destroy`](crate::Run::destroy), after the blocks
    /// of [`Destroy`]. It comes after `.init_state`, once
    /// ([`PipelineError`](crate::PipelineError)`<16>`, see `docs/errors.md`).
    pub fn release_state<H>(self, handler: H) -> <SetRelease<H> as CtxConfig<Self>>::Out
    where
        SetRelease<H>: CtxConfig<Self>,
    {
        SetRelease(handler).apply(self)
    }
}

/// The init slot of a tick with the destroy system beside it.
///
/// Generics: `I` init slot, `D` destroy system.
pub struct Ends<I, D> {
    init: I,
    end: D,
}

// Generics: `I` init slot, `D` destroy system.
impl<I: ContextTick, D> ContextTick for Ends<I, D> {}

// The init system is the one of the slot it wraps.
// Generics: `I` init slot, `D` destroy system.
impl<I: SysDesc, D> SysDesc for Ends<I, D> {
    type Bean = I::Bean;
    type Claim = I::Claim;
    type Handler = I::Handler;

    fn sys_handler(&self) -> &I::Handler {
        self.init.sys_handler()
    }
}

/// The destroy system an init slot holds, run over the module state `S`
/// and the borrows `R`.
///
/// Generics: `R` borrows, `S` module state.
#[doc(hidden)]
pub trait Ending<R, S> {
    /// Runs the destroy system, if there is one.
    fn end(&self, state: &mut S, res: &mut R);
}

// An init slot without a destroy system (no `.release_state`) has nothing
// to run.
// Generics: `R` borrows, `S` module state, `B` module, `A` claim, `H` init
// handler.
impl<R, S, B, A, H> Ending<R, S> for Sys<B, A, H> {
    #[inline]
    fn end(&self, _state: &mut S, _res: &mut R) {}
}

// The destroy system takes the value of the module state and the view of
// its claim, lent as any system's claim is ([`Sees`]).
// Generics: `R` borrows, `S` module state, `I` init slot, `D` destroy
// system.
impl<R, S, I, D> Ending<R, S> for Ends<I, D>
where
    S: StateValueMut,
    D: SysDesc<Claim: Sees<D::Bean, R>>,
    D::Handler: for<'a> Fn(&mut S::Value, <D::Claim as Claim<D::Bean>>::Arg<'a>),
{
    #[inline]
    fn end(&self, state: &mut S, res: &mut R) {
        <D::Claim as Sees<D::Bean, R>>::call_with(res, state.value_mut(), self.end.sys_handler());
    }
}

/// A tick that takes a destroy system beside its init slot.
#[doc(hidden)]
pub trait TakesEnd: ContextTick {
    /// Whether the tick takes one: `Valid`, or `PipelineError<16>` when it
    /// holds one already.
    type Status;
    /// The tick with destroy system `D`.
    type With<D>: ContextTick;
    /// Stores `end`.
    fn take_end<D>(self, end: D) -> Self::With<D>;
}

// Generics: `B` module, `A` claim, `H` init handler, `L` map list.
impl<B, A, H, L: ContextTick> TakesEnd for Pipe<Sys<B, A, H>, L> {
    type Status = Valid;
    type With<D> = Pipe<Ends<Sys<B, A, H>, D>, L>;

    fn take_end<D>(self, end: D) -> Self::With<D> {
        Pipe::new(Ends { init: self.init, end }, self.list)
    }
}

// A second destroy system is refused by its status; the tick stays.
// Generics: `I` init slot, `E` destroy system, `L` map list.
impl<I: ContextTick, E, L: ContextTick> TakesEnd for Pipe<Ends<I, E>, L> {
    type Status = PipelineError<16>;
    type With<D> = Self;

    fn take_end<D>(self, _end: D) -> Self {
        self
    }
}
