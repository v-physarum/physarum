//! One data and its state, stored side by side.
//!
//! An instance keeps one [`Slot`] per provided data, and an inject is the slot
//! of the parent. A claim picks a part of the slot: `Id::T` the data,
//! `*Id::T` its state. The part is named by the claim ([`Part`]), not by the
//! view type, so a state of the data's own type still has one meaning.

use crate::container::data::{Blank, DataInfo, StateValue, StateValueMut};

/// A data and its state.
///
/// Generics: `P` data ([`DataInfo`]).
pub struct Slot<P: DataInfo> {
    /// The data value. Data are zero-sized types.
    pub data: P,
    /// The data's [`DataInfo::State`].
    pub state: P::State,
}

// Generics: `P` data.
impl<P: DataInfo> Slot<P> {
    /// Slot holding `data` and `state`.
    pub const fn new(data: P, state: P::State) -> Self {
        Self { data, state }
    }
}

// Generics: `P` data.
impl<P> Default for Slot<P>
where
    P: DataInfo + Default,
    P::State: Blank,
{
    fn default() -> Self {
        Self { data: P::default(), state: Blank::blank() }
    }
}

/// Which part of the [`Slot`] of data `P` a claim reads.
///
/// Generics: `P` data.
#[doc(hidden)]
pub trait Part<P: DataInfo> {
    /// That part.
    type Of;
    /// Borrows that part.
    fn get(slot: &Slot<P>) -> &Self::Of;
    /// Borrows that part exclusively.
    fn get_mut(slot: &mut Slot<P>) -> &mut Self::Of;
}

/// `Id::T` / `Id::MUT`: the data.
#[doc(hidden)]
pub struct DataPart;

// Generics: `P` data.
impl<P: DataInfo> Part<P> for DataPart {
    type Of = P;

    fn get(slot: &Slot<P>) -> &P {
        &slot.data
    }

    fn get_mut(slot: &mut Slot<P>) -> &mut P {
        &mut slot.data
    }
}

/// `*Id::T` / `*Id::MUT`: the value of the data's state.
#[doc(hidden)]
pub struct StatePart;

// Only a kept state has a value to lend ([`StateValueMut`]).
// Generics: `P` data.
impl<P: DataInfo<State: StateValueMut>> Part<P> for StatePart {
    type Of = <P::State as StateValue>::Value;

    fn get(slot: &Slot<P>) -> &Self::Of {
        slot.state.value_ref()
    }

    fn get_mut(slot: &mut Slot<P>) -> &mut Self::Of {
        slot.state.value_mut()
    }
}
