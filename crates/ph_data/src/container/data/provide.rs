//! What an entry of `Provides` or `Injects` names: a data and an access.
//!
//! Manual provide / inject against a parent surface.
//!
//! Membership is [`Provided`] (data and access of an entry) + list match. [`OfProvide`]`<N>` / [`OfInject`]`<N>`
//! are Via slots (E0119 residual for head vs tail) — not a Get×Mut matrix.
//! Prefer collapsing further if a non-overlapping membership encoding appears.
//!
//! `OfProvide<N>` is slot `N` of the provide list, for a list of any length;
//! the default is slot 0. `Provides` is always a list, so one provide is
//! `(C,)`. One inject is the bare claim `C` (`OfInject`); a pair of injects
//! uses `OfInject<0>` / `OfInject<1>`.
//!
//! The provide check: [`At`] names which slot a data provides.

use crate::common::borrow::{Ix, Take};
use crate::container::data::info::DataInfo;
use crate::container::data::instance::owned::Keeps;
use crate::container::data::instance::slot::Part;
use crate::container::data::view::{Dyn, Get, Mut};
use crate::container::operators::build::built::Valid;
use crate::container::operators::resources::index::{Lent, Pick};
use crate::container::operators::resources::info::OpOk;

/// The data may only be read.
pub struct Shared;

/// The data may be read or changed.
pub struct Exclusive;

/// The entry names no access. A provide must name one (`PipelineError<5>`).
pub struct Unmarked;

/// One entry of [`DataInfo::Provides`], [`DataInfo::Injects`] or
/// [`DataInfo::Entries`]: a data, the access its marker names, and what a
/// claim on the data borrows.
///
/// `Id::T` ([`Get`]) and `Id::MUT` ([`Mut`]) both name `Id`. Under [`Get`]
/// the data is made by `init` and never changes, under [`Mut`] it can be
/// taken either way. A data with no marker is [`Unmarked`]: it is described
/// here so the failure can name its own code, and no list accepts it.
#[doc(hidden)]
pub trait Provided {
    /// The data.
    type Data: DataInfo;
    /// [`Shared`], [`Exclusive`], or [`Unmarked`].
    type Access;
    /// What a claim of part `K` on data `P` borrows: that part of the
    /// data's slot, or, for a [`Dyn`] entry, the view the caller lends. A
    /// system takes it through [`DynObject`](crate::DynObject).
    /// Generics: `K` part ([`Part`]), `P` data.
    type Target<K: Part<P>, P: DataInfo>: ?Sized;
    /// The index node of that claim at slot `I` with access `A`: part `K`
    /// of the slot ([`Pick`]), or the view read whole ([`Lent`]).
    /// Generics: `K` part, `I` slot index, `A` access, `P` data.
    type Index<K, I, A, P>;
}

// Generics: `P` data with no marker.
impl<P: DataInfo> Provided for P {
    type Data = P;
    type Access = Unmarked;
    type Target<K: Part<Q>, Q: DataInfo> = K::Of;
    type Index<K, I, A, Q> = Pick<K, I, A, Q>;
}

// Generics: `P` data, shared.
impl<P: DataInfo> Provided for Get<P> {
    type Data = P;
    type Access = Shared;
    type Target<K: Part<Q>, Q: DataInfo> = K::Of;
    type Index<K, I, A, Q> = Pick<K, I, A, Q>;
}

// Generics: `P` data, exclusive.
impl<P: DataInfo> Provided for Mut<P> {
    type Data = P;
    type Access = Exclusive;
    type Target<K: Part<Q>, Q: DataInfo> = K::Of;
    type Index<K, I, A, Q> = Pick<K, I, A, Q>;
}

// An inject `P::T as Trait`: an entry like `Get<P>` / `Mut<P>` whose claim
// borrows the view the caller lends, whole, whatever part it names; the
// system takes its trait object ([`DynObject`](crate::DynObject)). It names no access of its
// own, so no `Provides` list takes it (`PipelineError<5>`). The accessor
// decides only how the caller lends it ([`ClaimShape`](crate::ClaimShape)).
// Generics: `P` data, `V` view.
impl<P: DataInfo, V: ?Sized> Provided for Get<Dyn<P, V>> {
    type Data = P;
    type Access = Unmarked;
    type Target<K: Part<Q>, Q: DataInfo> = V;
    type Index<K, I, A, Q> = Lent<I, A, Q>;
}

// The same body as the `Get` impl above. One impl over any accessor of a
// `Dyn` would overlap `impl<P: DataInfo> Provided for P` (E0119), so the
// two stay apart (owner-approved).
// Generics: `P` data, `V` view.
impl<P: DataInfo, V: ?Sized> Provided for Mut<Dyn<P, V>> {
    type Data = P;
    type Access = Unmarked;
    type Target<K: Part<Q>, Q: DataInfo> = V;
    type Index<K, I, A, Q> = Lent<I, A, Q>;
}

/// The child is injecting the parent data itself.
pub struct OfParent;

/// Via into the parent's provide list.
///
/// `V` is the 0-based slot in the list. The default is slot 0: the one item
/// of a length-1 list `(C,)`. Generics: `V` slot.
pub struct OfProvide<const V: usize = 0>;

/// Via into the parent's inject list.
///
/// Default = the bare claim of a length-1 list ([`BARE`](OfInject::BARE)).
/// `V` = 0-based slot of a pair. Generics: `V` slot.
pub struct OfInject<const V: usize = { OfInject::<0>::BARE }>;

impl OfInject<0> {
    /// Via code of a length-1 inject list: no slot of a pair has it.
    pub const BARE: usize = usize::MAX;
}

/// `Self` may be injected from `P` via `V`. Generics: `P` parent, `V` via.
#[diagnostic::on_unimplemented(
    message = "`{Self}` is not on `{P}` via `{V}`",
    label = "fix Descriptor::Status",
    note = "a child may inject the parent, or the parent's injects or provides; MUT against an immutable provide is rejected"
)]
// Generics: `P` parent, `V` via.
pub trait FromParent<P, V> {}

// The claim is the parent data itself, under a marker.
// Generics: `P` parent, `C` claim ([`Provided`]).
impl<P, C> FromParent<P, OfParent> for C where C: Provided<Data = P, Access: Keeps<Status = Valid>> {}

// Generics: `P` parent.
impl<P> FromParent<P, ()> for () {}

/// Claim `Self` can be taken from entry `E` of a parent list: the same data,
/// and the entry's access is enough ([`Keeps::Lends`]).
///
/// A shared claim is taken from any entry of that data. An exclusive claim
/// needs an exclusive entry. Generics: `E` entry ([`Provided`]).
trait TakenFrom<E> {}

// Generics: `C` child claim, `E` parent entry.
impl<C, E> TakenFrom<E> for C
where
    C: Provided<Access: Keeps<Status = Valid>>,
    E: Provided<Data = C::Data, Access: Keeps<Lends<C::Access>: OpOk>>,
{
}

// Any slot of the provide list. `Provides` is always a list, so one provide
// is slot 0 of `(E,)`. Generics: `P` parent, `C` claim, `E` entry, `N` slot.
impl<P, C, E, const N: usize> FromParent<P, OfProvide<N>> for C
where
    P: DataInfo<Provides: Take<Ix<N>, Out = E>>,
    C: TakenFrom<E>,
{
}

// Length-1 inject: the bare entry. Generics: `P` parent, `C` claim, `E` entry.
impl<P, C, E> FromParent<P, OfInject> for C
where
    P: DataInfo<Injects = E>,
    C: TakenFrom<E>,
{
}

// Two-item inject lists: slot Via (E0119 if head/tail shared one Via).
// Generics: `P` parent, `C` claim, `E` entry, `R` rest.
impl<P, C, E, R> FromParent<P, OfInject<0>> for C
where
    P: DataInfo<Injects = (E, R)>,
    C: TakenFrom<E>,
{
}

// Generics: `P` parent, `C` claim, `E` entry, `L` left.
impl<P, C, E, L> FromParent<P, OfInject<1>> for C
where
    P: DataInfo<Injects = (L, E)>,
    C: TakenFrom<E>,
{
}

// Generics: `P` parent, `V0`/`V1` via, `A`/`B` claims.
impl<P, V0, V1, A, B> FromParent<P, (V0, V1)> for (A, B)
where
    A: FromParent<P, V0>,
    B: FromParent<P, V1>,
{
}

/// Child whose inject list is on `P`'s surface through `V`.
/// Generics: `P` parent, `V` via.
pub trait Module<P, V>: DataInfo {}

// Generics: `C` child, `P` parent, `V` via.
impl<C, P, V> Module<P, V> for C
where
    C: DataInfo,
    C::Injects: FromParent<P, V>,
{
}

/// `Self` provides `P` at [`At::Ix`] ([`Ix`]`<N>`, not a raw number).
/// Generics: `P` provided data.
#[diagnostic::on_unimplemented(message = "`{Self}` does not provide `{P}`")]
pub trait At<P> {
    /// Slot of `P` in `Self`'s provide list.
    type Ix;
}
