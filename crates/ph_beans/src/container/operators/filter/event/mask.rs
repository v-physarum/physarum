//! [`EmitMask`]: one bit per event, and the fold of an emit tree to a mask
//! ([`Collect`]).
//!
//! Emit bits as slots of a registry.
//!
//! An event names one [`Bit`] of one registry type. The app states the owner
//! of that slot once with [`SlotOf`]. A second owner of the same slot is two
//! impls of one trait for one type, which the compiler rejects (`E0119`).
//! Nothing here exists at run time.
//!
//! **Bit registry:** each event implements [`EmitBit`] with one
//! [`Bit`] slot of a registry. The compiler rejects a slot with
//! two owners. Not on [`EventInfo`](crate::EventInfo) — rule 14.

use crate::container::bean::info::EventInfo;
use crate::container::operators::build::built::Valid;
use crate::container::operators::filter::FilterError;
use crate::container::operators::filter::ast::node::{And, FilterOperand};
use crate::container::operators::filter::ast::shape::{
    Asks, Here, IdleEmit, JoinBoth, JoinEither, NodeForm, PairBody, Pass, Read, Scans, Skip,
};
use crate::container::operators::filter::event::eval::{
    AlwaysMatch, AndMatch, ConstMatch, NotMatch, OnMatch, OrMatch,
};

/// Tick emit set: one bit per [`EmitBit`] event.
///
/// Not a raw `u128` and not a type alias (rules 21–22). Bits stay inside the
/// newtype; callers use [`Self::from_bit`], [`Self::or`], [`Self::contains`].
#[must_use]
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct EmitMask(u128);

impl EmitMask {
    /// Bits available in this mask.
    pub const BITS: u32 = 128;

    /// No events set.
    pub const EMPTY: Self = Self(0);

    /// Single-bit mask for `bit` (`0..BITS`).
    ///
    /// # Panics
    ///
    /// Const-eval panics when `bit >= BITS`.
    #[inline]
    pub const fn from_bit(bit: u32) -> Self {
        assert!(bit < Self::BITS, "Bit<N> must have N < EmitMask::BITS");
        Self(1u128 << bit)
    }

    /// Bits set in `self` or `other`.
    #[inline]
    pub const fn or(self, other: Self) -> Self {
        Self(self.0 | other.0)
    }

    /// Whether `self` and `other` are the same bit set.
    #[must_use]
    #[inline]
    pub const fn same(self, other: Self) -> bool {
        self.0 == other.0
    }

    /// Whether every bit of `need` is set in `self`.
    #[must_use]
    #[inline]
    pub const fn contains(self, need: Self) -> bool {
        self.0 & need.0 == need.0
    }

    /// `self` plus the bit of an outer event on the same path.
    ///
    /// # Panics
    ///
    /// Const-eval panics when the inner path already holds `bit`.
    #[inline]
    pub const fn under(self, bit: u32) -> Self {
        let outer = Self::from_bit(bit);
        assert!(self.0 & outer.0 == 0, "two events on one path share a bit");
        self.or(outer)
    }
}

/// The descriptor of a filter or emit tree against the emitted events: every
/// item is a build-time constant.
///
/// A body of [`NodeForm`] states the facts once; an operator reads them
/// through its body (the blanket below).
#[doc(hidden)]
pub trait Collect {
    /// Bits set by this emit tree.
    const MASK: EmitMask;
    /// Bits that must all be set for a pure And-of-`On` path
    /// ([`EmitMask::EMPTY`] if unused).
    const NEED: EmitMask;
    /// Const match result against emit tree `M`: the GAT carries a const
    /// [`MATCHES`](ConstMatch::MATCHES) (stable: no `const` trait methods).
    /// Generics: `M` emit tree.
    type Against<M: Collect>: ConstMatch;
    /// When the block of this filter runs: at an emit, or when the
    /// instance is destroyed ([`Destroy`](crate::Destroy)).
    const WHEN: When = When::Emit;
}

/// When a walk runs, and when the entries of a block run: a value known at
/// build time.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum When {
    /// At an emit: the filter of the block decides.
    Emit,
    /// When the instance is destroyed.
    Destroy,
    /// Never: a walk over the init part reaches no block.
    Init,
}

impl When {
    /// Whether a walk of this kind opens, on its own, a block that runs at
    /// `block`. An emit decides by its events instead ([`Collect::Against`]),
    /// so it opens none here.
    #[must_use]
    pub const fn opens(self, block: Self) -> bool {
        matches!((self, block), (Self::Destroy, Self::Destroy))
    }

    /// Whether a walk of this kind runs the systems it reaches outside a
    /// block: an emit and a destroy do, a walk over the init part runs none.
    #[must_use]
    pub const fn maps(self) -> bool {
        matches!(self, Self::Emit | Self::Destroy)
    }
}

impl Collect for Pass {
    const MASK: EmitMask = EmitMask::EMPTY;
    const NEED: EmitMask = EmitMask::EMPTY;
    type Against<M: Collect> = AlwaysMatch;
}

impl Collect for Read {
    const MASK: EmitMask = EmitMask::EMPTY;
    const NEED: EmitMask = EmitMask::EMPTY;
    type Against<M: Collect> = AlwaysMatch;
}

// Generics: `P` the bean asked.
impl<P> Collect for Asks<P> {
    const MASK: EmitMask = EmitMask::EMPTY;
    const NEED: EmitMask = EmitMask::EMPTY;
    type Against<M: Collect> = AlwaysMatch;
}

// Generics: `P` the bean scanned.
impl<P> Collect for Scans<P> {
    const MASK: EmitMask = EmitMask::EMPTY;
    const NEED: EmitMask = EmitMask::EMPTY;
    type Against<M: Collect> = AlwaysMatch;
}

// Generics: `A` left child, `B` right child — And body (`JoinBoth`).
impl<A: Collect, B: Collect> Collect for PairBody<A, B, JoinBoth> {
    const MASK: EmitMask = A::MASK.or(B::MASK);
    const NEED: EmitMask = A::NEED.or(B::NEED);
    type Against<M: Collect> = AndMatch<A, B, M>;
}

// Generics: `A` left child, `B` right child — Or body (`JoinEither`).
impl<A: Collect, B: Collect> Collect for PairBody<A, B, JoinEither> {
    const MASK: EmitMask = A::MASK.or(B::MASK);
    const NEED: EmitMask = EmitMask::EMPTY;
    type Against<M: Collect> = OrMatch<A, B, M>;
}

// Generics: `A` child.
impl<A: Collect> Collect for Skip<A> {
    const MASK: EmitMask = EmitMask::EMPTY;
    const NEED: EmitMask = EmitMask::EMPTY;
    type Against<M: Collect> = NotMatch<A, M>;
}

// Generics: `E` event, `I` inner path.
impl<E, I> Collect for Here<E, I>
where
    E: EmitBit,
    I: Collect + InReg<E::Reg>,
{
    const MASK: EmitMask = I::MASK.under(<E as EmitIx>::BIT);
    const NEED: EmitMask = EmitMask::from_bit(<E as EmitIx>::BIT).or(I::NEED);
    type Against<M: Collect> = OnMatch<E, I, M>;
}

// Generics: `T` operator ([`NodeForm`]).
impl<T> Collect for T
where
    T: NodeForm,
    T::Body: Collect,
{
    const MASK: EmitMask = <T::Body as Collect>::MASK;
    const NEED: EmitMask = <T::Body as Collect>::NEED;
    type Against<M: Collect> = <T::Body as Collect>::Against<M>;
}

/// Joins a second `.emit` onto the set already stored.
///
/// Empty `()` becomes `N`. An existing [`FilterOperand`] tree becomes `And<Self, N>`.
/// Generics: `N` next emit.
#[doc(hidden)]
pub trait UnionEmit<N> {
    /// Combined emit tree.
    type Out;
}

// Generics: `N` new emit tree. Empty slot is replaced, not wrapped.
impl<N> UnionEmit<N> for () {
    type Out = N;
}

// Generics: `T` stored tree ([`FilterOperand`]), `N` new emit tree.
impl<T, N> UnionEmit<N> for T
where
    T: FilterOperand,
{
    type Out = And<Self, N>;
}

/// One emit bit as a type. Generics: `N` bit index (`0..EmitMask::BITS`).
pub struct Bit<const N: u32>;

mod seal {
    pub trait Slot {}

    // Generics: `N` bit index.
    impl<const N: u32> Slot for super::Bit<N> {}
}

/// Index of a slot. Only [`Bit`] implements this.
pub trait BitIx: seal::Slot {
    /// Bit index of this slot.
    const IX: u32;
}

// Generics: `N` bit index.
impl<const N: u32> BitIx for Bit<N> {
    const IX: u32 = N;
}

/// Slot `Self` of registry `R` belongs to [`Owner`](Self::Owner).
///
/// Generics: `R` registry, a type local to the app.
#[diagnostic::on_unimplemented(
    message = "pipeline not ready: Descriptor::Status = `FilterError<5>` (slot `{Self}`)",
    label = "fix Descriptor::Status",
    note = "registry `{R}` names no owner for this slot; FilterError<5> — docs/errors.md"
)]
pub trait SlotOf<R> {
    /// The one event that holds this slot.
    type Owner;
}

/// The slot of an event that has no emit bit: it is declared, but no
/// filter, emit or defer can name it (`FilterError<4>`).
pub struct NoBit;

/// The descriptor of an event's slot in registry `R`, for event `E`.
///
/// A [`Bit`] the registry names `E` the owner of is [`Valid`]; [`NoBit`]
/// reads `FilterError<4>`. Generics: `R` registry, `E` event.
#[diagnostic::on_unimplemented(
    message = "pipeline not ready: Descriptor::Status = `FilterError<5>` (slot `{Self}`)",
    label = "fix Descriptor::Status",
    note = "registry `{R}` does not name `{E}` the owner of this slot (`SlotOf`); FilterError<5> — docs/errors.md"
)]
pub trait EventSlot<R, E> {
    /// [`Valid`] for a bit, `FilterError<4>` for [`NoBit`].
    type Status;
}

// Generics: `R` registry, `E` event, `N` bit index.
impl<R, E, const N: u32> EventSlot<R, E> for Bit<N>
where
    Bit<N>: SlotOf<R, Owner = E>,
{
    type Status = Valid;
}

// Generics: `R` registry, `E` event.
impl<R, E> EventSlot<R, E> for NoBit {
    type Status = FilterError<4>;
}

/// Event bit for the emit mask: the read side of
/// [`EventInfo::Reg`] and [`EventInfo::Slot`]. An event with a bit has it;
/// it is not implemented by hand.
pub trait EmitBit: Sized {
    /// Registry that hands out the bits.
    type Reg;
    /// This event's slot in that registry. The registry names the event
    /// its owner: [`EventInfo::Slot`] has checked it once ([`EventSlot`]).
    type Slot: BitIx;
}

// Generics: `E` event, `R` its registry, `S` its slot.
impl<E, R, S> EmitBit for E
where
    E: EventInfo<Reg = R, Slot = S>,
    S: BitIx,
{
    type Reg = R;
    type Slot = S;
}

/// Bit index of an event. Comes from [`EmitBit::Slot`] and cannot be set by hand.
pub trait EmitIx {
    /// Bit index in [`EmitMask`](crate::EmitMask).
    const BIT: u32;
}

// Generics: `E` event.
impl<E: EmitBit> EmitIx for E {
    const BIT: u32 = <E::Slot as BitIx>::IX;
}

/// Every event of this filter or emit tree is in registry `R`.
///
/// Generics: `R` registry.
pub trait InReg<R> {}

/// [`InReg`] of a [`NodeForm::Body`]. Generics: `R` registry.
#[doc(hidden)]
#[diagnostic::on_unimplemented(
    message = "pipeline not ready: Descriptor::Status = `FilterError<4>` (tip `{Self}`)",
    label = "fix Descriptor::Status",
    note = "every event on this path needs EmitBit in registry `{R}`; FilterError<4> — docs/errors.md"
)]
pub trait AsReg<R> {}

// Generics: `R` registry, `T` idle body.
impl<R, T: IdleEmit> AsReg<R> for T {}

// Generics: `R` registry, `A` left child, `B` right child, `K` join kind.
impl<R, A: InReg<R>, B: InReg<R>, K> AsReg<R> for PairBody<A, B, K> {}

// Generics: `R` registry, `A` child.
impl<R, A: InReg<R>> AsReg<R> for Skip<A> {}

// Generics: `R` registry, `E` event, `I` inner path.
impl<R, E: EmitBit<Reg = R>, I: InReg<R>> AsReg<R> for Here<E, I> {}

// Generics: `R` registry, `T` operator ([`NodeForm`]).
impl<R, T> InReg<R> for T
where
    T: NodeForm,
    T::Body: AsReg<R>,
{
}

/// The registry a module's pipeline takes its event bits from.
///
/// A module that filters on events or emits them names one registry here.
/// A module with no events needs no impl.
pub trait EventReg {
    /// Registry of every event this module's pipeline uses.
    type Reg;
}

/// Every event of this tree has a bit in the registry of module `M`.
///
/// `.filter`, `.emit`, and `Run::emit` ask for this, so the error is on
/// that call. Generics: `M` module ([`EventReg`]).
pub trait HostedBy<M> {}

/// [`HostedBy`] of a [`NodeForm::Body`]. Generics: `M` module.
#[doc(hidden)]
#[diagnostic::on_unimplemented(
    message = "pipeline not ready: Descriptor::Status = `FilterError<4>` (tip `{Self}`)",
    label = "fix Descriptor::Status",
    note = "an event here needs EmitBit in the EventReg registry of `{M}`; FilterError<4> — docs/errors.md"
)]
pub trait AsHosted<M> {}

// Generics: `M` module, `T` idle body.
impl<M, T: IdleEmit> AsHosted<M> for T {}

// Generics: `M` module, `A` left child, `B` right child, `K` join kind.
impl<M, A: HostedBy<M>, B: HostedBy<M>, K> AsHosted<M> for PairBody<A, B, K> {}

// Generics: `M` module, `A` child.
impl<M, A: HostedBy<M>> AsHosted<M> for Skip<A> {}

// Generics: `M` module, `E` event, `I` inner path.
impl<M, E, I> AsHosted<M> for Here<E, I>
where
    E: EmitBit,
    M: EventReg<Reg = E::Reg>,
    I: InReg<E::Reg>,
{
}

// Generics: `M` module, `T` operator ([`NodeForm`]).
impl<M, T> HostedBy<M> for T
where
    T: NodeForm,
    T::Body: AsHosted<M>,
{
}
