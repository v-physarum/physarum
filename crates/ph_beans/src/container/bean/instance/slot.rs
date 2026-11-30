//! One bean and its state, stored side by side.
//!
//! An instance keeps one [`Slot`] per provided bean, and an inject is the slot
//! of the parent. A claim picks a part of the slot: `Id::T` the bean,
//! `*Id::T` its state. The part is named by the claim ([`Part`]), not by the
//! view type, so a state of the bean's own type still has one meaning.

use crate::container::bean::{BeanInfo, Blank, StateValue, StateValueMut};

/// A bean and its state.
///
/// Generics: `P` bean ([`BeanInfo`]).
pub struct Slot<P: BeanInfo> {
    /// The bean value. Beans are zero-sized types.
    pub bean: P,
    /// The bean's [`BeanInfo::State`].
    pub state: P::State,
}

// Generics: `P` bean.
impl<P: BeanInfo> Slot<P> {
    /// Slot holding `bean` and `state`.
    pub const fn new(bean: P, state: P::State) -> Self {
        Self { bean, state }
    }
}

// Generics: `P` bean.
impl<P> Default for Slot<P>
where
    P: BeanInfo + Default,
    P::State: Blank,
{
    fn default() -> Self {
        Self { bean: P::default(), state: Blank::blank() }
    }
}

/// Which part of the [`Slot`] of bean `P` a claim reads.
///
/// Generics: `P` bean.
#[doc(hidden)]
pub trait Part<P: BeanInfo> {
    /// That part.
    type Of;
    /// Borrows that part.
    fn get(slot: &Slot<P>) -> &Self::Of;
    /// Borrows that part exclusively.
    fn get_mut(slot: &mut Slot<P>) -> &mut Self::Of;
}

/// `Id::T` / `Id::MUT`: the bean.
#[doc(hidden)]
pub struct BeanPart;

// Generics: `P` bean.
impl<P: BeanInfo> Part<P> for BeanPart {
    type Of = P;

    fn get(slot: &Slot<P>) -> &P {
        &slot.bean
    }

    fn get_mut(slot: &mut Slot<P>) -> &mut P {
        &mut slot.bean
    }
}

/// `*Id::T` / `*Id::MUT`: the value of the bean's state.
#[doc(hidden)]
pub struct StatePart;

// Only a kept state has a value to lend ([`StateValueMut`]).
// Generics: `P` bean.
impl<P: BeanInfo<State: StateValueMut>> Part<P> for StatePart {
    type Of = <P::State as StateValue>::Value;

    fn get(slot: &Slot<P>) -> &Self::Of {
        slot.state.value_ref()
    }

    fn get_mut(slot: &mut Slot<P>) -> &mut Self::Of {
        slot.state.value_mut()
    }
}
