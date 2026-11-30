//! The descriptors of a data: [`DataInfo`] and [`EventInfo`] declare it,
//! [`Info`] carries the descriptor of its pipeline as a data, and
//! [`ProvidesDesc`] is the status of its provides.

use crate::common::tuple::each::{Shape, SlotType};
use crate::container::data::instance::owned::Keeps;
use crate::container::data::provide::{Provided, Unmarked};
use crate::container::data::state::{NoState, StateValue};
use crate::container::operators::build::built::{Setup, Tick};
use crate::container::operators::build::info::ModuleDesc;
use crate::container::operators::build::run::Update;
use crate::container::operators::filter::ast::node::On;
use crate::container::operators::filter::event::mask::EventSlot;
use crate::container::operators::resources::OpOk;
use crate::container::operators::resources::args::ClaimShape;
use core::marker::PhantomData;

/// Standard data descriptor.
///
/// Provides, injects, the combined data list, and the owned state. A data
/// without state names [`NoState`].
///
/// Meta trait — frozen without owner approval (rule 14). Use [`Query`](crate::Query)
/// to start a pipeline.
pub trait DataInfo: Sized {
    /// Data this type provides.
    type Provides;
    /// Data this type injects from its parent.
    type Injects;
    /// Provides and injects together.
    type Entries;
    /// State of this data only: [`Persist`](crate::Persist) when it is kept,
    /// [`Virtual`](crate::Virtual) when it is computed, [`NoState`] when
    /// the data owns none.
    type State: StateValue;
}

/// Extra descriptor for an event, beside [`DataInfo`].
///
/// An event may list several parents. Meta trait — frozen without owner
/// approval (rule 14).
pub trait EventInfo: DataInfo {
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

/// The descriptor of data `M` as a data.
///
/// A module provides it under [`Get`](crate::Get) or injects it from its
/// parent, and a system claims it with `Info::<M>::T`: it takes `&Info<M>`.
/// `M` may be the module itself.
///
/// It stores nothing. [`Info::DESC`] is a constant of `M`'s pipeline: the
/// pipeline is not built and no instance of `M` is read.
/// Generics: `M` the described data.
pub struct Info<M> {
    _markers: PhantomData<M>,
}

// Generics: `M` the described data.
impl<M> DataInfo for Info<M> {
    type Provides = ();
    type Injects = ();
    type Entries = ();
    type State = NoState;
}

// Generics: `M` the described data.
impl<M> Default for Info<M>
where
    M: Setup + DataInfo<Injects: ClaimShape>,
{
    fn default() -> Self {
        Self { _markers: PhantomData }
    }
}

// Generics: `M` the described data.
impl<M> Info<M>
where
    M: Setup + DataInfo<Injects: ClaimShape>,
{
    /// What the pipeline of `M` holds and declares.
    pub const DESC: ModuleDesc = desc_of(M::setup);

    /// [`Info::DESC`], read through the claimed data.
    #[must_use]
    pub const fn desc(&self) -> ModuleDesc {
        Self::DESC
    }
}

// `setup` is only named here, for the type of its tick: it is not called.
// Generics: `M` module, `T` its tick.
const fn desc_of<M, T>(_setup: fn(M) -> T) -> ModuleDesc
where
    M: DataInfo<Injects: ClaimShape>,
    T: Tick<M>,
{
    <T as Update<M>>::DESC
}

/// Facts about a module's provides, independent of slot creation and indexing.
///
/// Both statuses come from the same [`Shape`] walk. A repeated data is not
/// a claim conflict: this descriptor checks the access each entry names.
///
/// Generics: `A` requested access. [`Unmarked`] (the default) only describes
/// the list, even if its statuses are errors. [`Exclusive`](crate::container::data::Exclusive)
/// requires valid markers; [`Shared`](crate::container::data::Shared) requires
/// shared entries. These checks consume the same summary without another walk.
#[diagnostic::on_unimplemented(
    message = "pipeline not ready: Descriptor::Status = `PipelineError<5>` (module `{Self}`)",
    label = "fix Descriptor::Status",
    note = "every provide names its access: `Get<P>` or `Mut<P>`, not a bare data; PipelineError<5> — docs/errors.md"
)]
pub trait ProvidesDesc<A = Unmarked>: DataInfo {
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
    B: DataInfo<Provides: Shape<ProvideOf, Status = M, ReadStatus = R>>,
    A: Keeps,
    A::RequiredStatus<M, R>: OpOk,
{
    type Status = M;
    type ReadStatus = R;
}

/// Type map: both access checks, without constructing the provided data.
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
