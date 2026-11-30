//! The instance of a module: what `init` makes and every `emit` takes.
//!
//! [`Nested`]: the slots a module owns for its provided beans.
//!
//! [`StateOf`] names the owned tuple of [`Slot`]s through [`Shape`]: one per
//! entry of `Provides` ([`Provided`]). Two checks stand behind [`Stored`]:
//! every provide names its access ([`ProvidesDesc`]), and every provided
//! bean can be created ([`Creates`]). The borrows of one call are in
//! `container/bean/instance/lend.rs`.

use crate::common::borrow::Shares;
use crate::common::tuple::each::{Shape, SlotType};
use crate::container::bean::info::{BeanInfo, ProvidesDesc};
use crate::container::bean::instance::lend::{Cold, Held};
use crate::container::bean::instance::slot::Slot;
use crate::container::bean::provide::{Exclusive, Provided, Shared, Unmarked};
use crate::container::bean::state::Blank;
use crate::container::operators::build::built::{PipelineError, Valid};
use crate::container::operators::filter::ast::shape::{Flag, No, Yes};

/// One instance of a module: its state and the states of its provided beans.
///
/// Deferred events wait in the state of their scope event
/// ([`EventBuf`](crate::EventBuf)), which is one of those provided states.
///
/// The pipeline holds only systems. [`Run::init`](crate::Run::init) makes
/// this value, and every [`Run::emit`](crate::Run::emit) takes it.
/// Generics: `S` module state, `P` provided states.
pub struct Owned<S, P> {
    pub(crate) state: S,
    pub(crate) provides: P,
}

// Generics: `S` module state, `P` provided states.
impl<S, P> Owned<S, P> {
    pub(crate) const fn new(state: S, provides: P) -> Self {
        Self { state, provides }
    }
}

/// What a module owns for one provided bean: the bean's slot, and what that
/// bean owns for its own provides.
///
/// The tree of a module's beans is one value: a parent holds the values of its
/// children, and each child holds its own. Generics: `P` bean ([`Stored`]).
#[doc(hidden)]
pub struct Nested<P: Stored> {
    pub(crate) slot: Slot<P>,
    pub(crate) provides: P::States,
}

// Generics: `P` bean.
impl<P> Default for Nested<P>
where
    P: Stored<State: Blank> + Default,
{
    fn default() -> Self {
        Self { slot: Slot::default(), provides: Default::default() }
    }
}

/// Type map: the [`Nested`] a module owns for one provided bean.
pub struct StateOf;

/// The descriptor of an access ([`Shared`], [`Exclusive`], [`Unmarked`]):
/// its statuses, its write effect, and how a module keeps the slot of a
/// provide with it.
#[doc(hidden)]
pub trait Keeps {
    /// Whether this access is a valid provide marker.
    type Status;
    /// Whether a child with this access can be read without writing.
    type ReadStatus;
    /// Which status this access requires from the combined descriptor:
    /// `M` for named entries, `R` for shared entries, or `Valid` to only describe.
    type RequiredStatus<M, R>;
    /// Whether a claim with this access writes: [`Yes`] or [`No`].
    type Writes: Flag;
    /// Whether an entry with this access can lend access `A`: `Valid`, or
    /// the error. An exclusive entry lends either access, a shared entry
    /// lends shared access. Generics: `A` access asked for.
    type Lends<A: Keeps>;
    /// Whether a marker of access `A` names a provide of this access, as
    /// `.forward` asks: `Valid`, or `PipelineError<8>`. An unmarked provide
    /// is reported on the module; here it reads as shared.
    /// Generics: `A` the access of the marker.
    type Names<A: Keeps>;
    /// The kept form of slot `S`.
    type Kept<S>;
    /// How one call sees slot `S`: what `.forward` takes for the child in
    /// it. Generics: `'a` the call.
    type Seen<'a, S: 'a>;
    /// The slot of a child, for the run of that child.
    fn open<'a, S: 'a>(seen: Self::Seen<'a, S>) -> &'a mut S;
    /// The borrow a claim with this access reads a slot through, given the
    /// borrow `S` of the slot: `S` itself for a claim that writes, its
    /// shared form for one that reads. A claim for reading so never goes
    /// through the write path of a tracked state. Generics: `S` the borrow.
    type Taken<S: Shares>;
    /// Takes the borrow of a slot as the claim asks.
    fn take<S: Shares>(slot: S) -> Self::Taken<S>;
}

// A shared provide is made by `init` and never changes.
impl Keeps for Shared {
    type Status = Valid;
    type ReadStatus = Valid;
    type RequiredStatus<M, R> = R;
    type Writes = No;
    type Lends<A: Keeps> = <A::Writes as Flag>::If<PipelineError<4>, Valid>;
    type Names<A: Keeps> = <A::Writes as Flag>::If<PipelineError<8>, Valid>;
    type Kept<S> = Frozen<S>;
    type Seen<'a, S: 'a> = Cold<'a, S>;

    fn open<'a, S: 'a>(seen: Self::Seen<'a, S>) -> &'a mut S {
        seen.open()
    }

    type Taken<S: Shares> = S::Shared;

    fn take<S: Shares>(slot: S) -> S::Shared {
        slot.lend()
    }
}

impl Keeps for Exclusive {
    type Status = Valid;
    type ReadStatus = PipelineError<7>;
    type RequiredStatus<M, R> = M;
    type Writes = Yes;
    type Lends<A: Keeps> = Valid;
    type Names<A: Keeps> = <A::Writes as Flag>::If<Valid, PipelineError<8>>;
    type Kept<S> = S;
    type Seen<'a, S: 'a> = &'a mut S;

    fn open<'a, S: 'a>(seen: Self::Seen<'a, S>) -> &'a mut S {
        seen
    }

    type Taken<S: Shares> = S;

    fn take<S: Shares>(slot: S) -> S {
        slot
    }
}

// Never built: [`ProvidesDesc::Status`] rejects the module.
impl Keeps for Unmarked {
    type Status = PipelineError<5>;
    type ReadStatus = PipelineError<7>;
    type RequiredStatus<M, R> = Valid;
    type Writes = No;
    type Lends<A: Keeps> = PipelineError<5>;
    type Names<A: Keeps> = <A::Writes as Flag>::If<PipelineError<8>, Valid>;
    type Kept<S> = S;
    type Seen<'a, S: 'a> = &'a mut S;

    fn open<'a, S: 'a>(seen: Self::Seen<'a, S>) -> &'a mut S {
        seen
    }

    type Taken<S: Shares> = S;

    fn take<S: Shares>(slot: S) -> S {
        slot
    }
}

// Generics: `E` entry of `Provides` ([`Provided`]).
impl<E> SlotType<E> for StateOf
where
    E: Provided<Bean: Stored<State: Blank> + Default, Access: Keeps>,
{
    type Out = <E::Access as Keeps>::Kept<Nested<E::Bean>>;
    // Creation does not check access. ProvideOf computes both checks together,
    // even when the provided slots cannot be created.
    type Status = Valid;
    type ReadStatus = Valid;
}

/// A slot provided under [`Get`](crate::Get): it is lent shared only. Generics: `S` slot.
#[derive(Default)]
pub struct Frozen<S>(S);

/// What a module owns for one provide, and the borrow one call takes of it.
///
/// Generics: `'a` the call.
#[doc(hidden)]
pub trait Owns<'a> {
    /// The borrow kept for the call.
    type Lent;
    /// Borrows for one call.
    fn lend(&'a mut self) -> Self::Lent;
}

// Generics: `P` bean.
impl<'a, P: Stored + 'a> Owns<'a> for Nested<P> {
    type Lent = Held<'a, Self>;

    fn lend(&'a mut self) -> Self::Lent {
        Held::new(self)
    }
}

// Generics: `S` slot.
impl<'a, S: 'a> Owns<'a> for Frozen<S> {
    type Lent = Cold<'a, S>;

    fn lend(&'a mut self) -> Self::Lent {
        Cold::new(&mut self.0)
    }
}

/// A module can create the slots of its provides.
#[diagnostic::on_unimplemented(
    message = "pipeline not ready: Descriptor::Status = `PipelineError<3>` (module `{Self}`)",
    label = "fix Descriptor::Status",
    note = "every provided bean and its state need Default; PipelineError<3> — docs/errors.md"
)]
pub trait Creates: BeanInfo {
    /// Tuple of the slots, in provide order.
    type Slots: Default + 'static;
}

// The compiler reports a failure here as `Creates`, with its code, and does
// not descend to the bound inside. Project the slots directly so creation
// errors keep priority over marker errors. Generics: `B` module.
#[diagnostic::do_not_recommend]
impl<B> Creates for B
where
    B: BeanInfo<Provides: Shape<StateOf>>,
    <B::Provides as Shape<StateOf>>::Out: Default + 'static,
{
    type Slots = <B::Provides as Shape<StateOf>>::Out;
}

/// The states a module owns: one per bean in [`BeanInfo::Provides`].
///
/// Two checks stand behind it, each with its own code: every provide names
/// its access ([`ProvidesDesc`], `PipelineError<5>`), and every provided bean can
/// be created ([`Creates`], `PipelineError<3>`).
pub trait Stored: BeanInfo {
    /// Tuple of those states, in provide order.
    type States: Default + 'static;
}

// Generics: `B` module.
impl<B> Stored for B
where
    B: Creates + ProvidesDesc<Exclusive>,
{
    type States = B::Slots;
}
