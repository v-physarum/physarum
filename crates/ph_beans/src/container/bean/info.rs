//! The descriptors of a bean: [`BeanInfo`] and [`EventInfo`] declare it,
//! [`Info`] carries the descriptor of its pipeline as a bean, and
//! [`ProvidesDesc`] is the status of its provides.

use crate::common::tuple::each::{Shape, SlotType};
use crate::container::bean::instance::owned::Keeps;
use crate::container::bean::provide::{Provided, Unmarked};
use crate::container::bean::state::{NoState, StateValue};
use crate::container::operators::build::built::{Setup, Tick};
use crate::container::operators::build::info::ModuleDesc;
use crate::container::operators::build::run::Update;
use crate::container::operators::filter::ast::node::On;
use crate::container::operators::filter::event::mask::EventSlot;
use crate::container::operators::resources::OpOk;
use crate::container::operators::resources::args::ClaimShape;
use core::marker::PhantomData;

/// Standard bean descriptor.
///
/// Provides, injects, the combined bean list, and the owned state. A bean
/// without state names [`NoState`].
///
/// Meta trait — frozen without owner approval (rule 14). Use [`Query`](crate::Query)
/// to start a pipeline.
pub trait BeanInfo: Sized {
    /// Beans this type provides.
    type Provides;
    /// Beans this type injects from its parent.
    type Injects;
    /// Provides and injects together.
    type Beans;
    /// State of this bean only: [`Persist`](crate::Persist) when it is kept,
    /// [`Virtual`](crate::Virtual) when it is computed, [`NoState`] when
    /// the bean owns none.
    type State: StateValue;
}

/// Extra descriptor for an event, beside [`BeanInfo`].
///
/// An event may list several parents. Meta trait — frozen without owner
/// approval (rule 14).
pub trait EventInfo: BeanInfo {
    /// Parent events of this event.
    type Parents;
    /// The registry that hands out this event's emit bit. An event with no
    /// bit names `()`.
    type Reg;
    /// This event's slot in that registry: a [`Bit`](crate::Bit) the
    /// registry names this event the owner of, or [`NoBit`](crate::NoBit).
    type Slot: EventSlot<Self::Reg, Self>;

    /// `Ev::ON[inner]` starts an event node.
    const ON: On<Self, ()> = On::new();
}

/// The descriptor of bean `M` as a bean.
///
/// A module provides it under [`Get`](crate::Get) or injects it from its
/// parent, and a system claims it with `Info::<M>::T`: it takes `&Info<M>`.
/// `M` may be the module itself.
///
/// It stores nothing. [`Info::DESC`] is a constant of `M`'s pipeline: the
/// pipeline is not built and no instance of `M` is read.
/// Generics: `M` the described bean.
pub struct Info<M> {
    _markers: PhantomData<M>,
}

// Generics: `M` the described bean.
impl<M> BeanInfo for Info<M> {
    type Provides = ();
    type Injects = ();
    type Beans = ();
    type State = NoState;
}

// Generics: `M` the described bean.
impl<M> Default for Info<M>
where
    M: Setup + BeanInfo<Injects: ClaimShape>,
{
    fn default() -> Self {
        Self { _markers: PhantomData }
    }
}

// Generics: `M` the described bean.
impl<M> Info<M>
where
    M: Setup + BeanInfo<Injects: ClaimShape>,
{
    /// What the pipeline of `M` holds and declares.
    pub const DESC: ModuleDesc = desc_of(M::setup);

    /// [`Info::DESC`], read through the claimed bean.
    #[must_use]
    pub const fn desc(&self) -> ModuleDesc {
        Self::DESC
    }
}

// `setup` is only named here, for the type of its tick: it is not called.
// Generics: `M` module, `T` its tick.
const fn desc_of<M, T>(_setup: fn(M) -> T) -> ModuleDesc
where
    M: BeanInfo<Injects: ClaimShape>,
    T: Tick<M>,
{
    <T as Update<M>>::DESC
}

/// Facts about a module's provides, independent of slot creation and indexing.
///
/// Both statuses come from the same [`Shape`] walk. A repeated bean is not
/// a claim conflict: this descriptor checks the access each entry names.
///
/// Generics: `A` requested access. [`Unmarked`] (the default) only describes
/// the list, even if its statuses are errors. [`Exclusive`](crate::container::bean::Exclusive)
/// requires valid markers; [`Shared`](crate::container::bean::Shared) requires
/// shared entries. These checks consume the same summary without another walk.
#[diagnostic::on_unimplemented(
    message = "pipeline not ready: Descriptor::Status = `PipelineError<5>` (module `{Self}`)",
    label = "fix Descriptor::Status",
    note = "every provide names its access: `Get<P>` or `Mut<P>`, not a bare bean; PipelineError<5> — docs/errors.md"
)]
pub trait ProvidesDesc<A = Unmarked>: BeanInfo {
    /// `Valid` when every entry names an access, otherwise `PipelineError<5>`.
    type Status;
    /// `Valid` when every entry is shared, otherwise `PipelineError<7>`.
    /// Unmarked entries fail this check even when they request no write.
    type ReadStatus;
}

// Keep a malformed list on the provide diagnostic, rather than exposing
// the type map's implementation details. Bind the statuses as inputs so the
// check does not report a projection failure ahead of slot-creation diagnostics.
// Generics: `B` module, `A` required
// access, `M` marker status, `R` read-only status.
#[diagnostic::do_not_recommend]
impl<B, A, M, R> ProvidesDesc<A> for B
where
    B: BeanInfo<Provides: Shape<ProvideOf, Status = M, ReadStatus = R>>,
    A: Keeps,
    A::RequiredStatus<M, R>: OpOk,
{
    type Status = M;
    type ReadStatus = R;
}

/// Type map: both access checks, without constructing the provided bean.
#[doc(hidden)]
pub struct ProvideOf;

// Ordinary and dynamic entries use the same access descriptor.
// Generics: `E` provided entry.
impl<E> SlotType<E> for ProvideOf
where
    E: Provided<Access: Keeps>,
{
    type Out = ();
    type Status = <E::Access as Keeps>::Status;
    type ReadStatus = <E::Access as Keeps>::ReadStatus;
}
