//! One slot-wise walk over a flat tuple, shared by every trait that fans out.
//!
//! [`Each`] is the only walk by length. A feature names a strategy `F`
//! ([`SlotFn`] per slot) and bounds [`Each`]`<F>`. It does not add its own
//! impls per tuple length (rules 8, 11–12, 23).
//!
//! Slot-wise type map over a flat tuple.
//!
//! [`Shape`] names a tuple whose every slot went through [`SlotType`]. It has
//! no values: [`Each`] is the walk that maps them. The
//! same type walk combines the slot statuses, keeping the first error.

use crate::container::operators::build::Valid;
use crate::container::operators::resources::JoinStatus;

/// What a walk does with one slot. Generics: `E` the slot it is handed.
pub trait SlotFn<E> {
    /// What the slot becomes.
    type Out;
    /// Maps one slot.
    fn slot(item: E) -> Self::Out;
}

/// Hands every slot of a borrowed tuple to strategy `F`, in order.
///
/// `Self` is `&'a mut` of the tuple, so a bound for every lifetime does not
/// ask the tuple to be `'static`. Generics: `F` strategy ([`SlotFn`]).
pub trait Each<F> {
    /// The tuple of mapped slots.
    type Out;
    /// Maps every slot.
    fn each(self) -> Self::Out;
}

// Generics: `F` strategy.
impl<F> Each<F> for &mut () {
    type Out = ();

    fn each(self) -> Self::Out {}
}

// Generics: `F` strategy, `E0` slot.
impl<'a, F, E0> Each<F> for &'a mut (E0,)
where
    F: SlotFn<&'a mut E0>,
{
    type Out = (<F as SlotFn<&'a mut E0>>::Out,);

    fn each(self) -> Self::Out {
        (<F as SlotFn<&'a mut E0>>::slot(&mut self.0),)
    }
}

// Generics: `F` strategy, `E0`…`E1` slots.
impl<'a, F, E0, E1> Each<F> for &'a mut (E0, E1)
where
    F: SlotFn<&'a mut E0> + SlotFn<&'a mut E1>,
{
    type Out = (
        <F as SlotFn<&'a mut E0>>::Out,
        <F as SlotFn<&'a mut E1>>::Out,
    );

    fn each(self) -> Self::Out {
        (
            <F as SlotFn<&'a mut E0>>::slot(&mut self.0),
            <F as SlotFn<&'a mut E1>>::slot(&mut self.1),
        )
    }
}

// Generics: `F` strategy, `E0`…`E2` slots.
impl<'a, F, E0, E1, E2> Each<F> for &'a mut (E0, E1, E2)
where
    F: SlotFn<&'a mut E0> + SlotFn<&'a mut E1> + SlotFn<&'a mut E2>,
{
    type Out = (
        <F as SlotFn<&'a mut E0>>::Out,
        <F as SlotFn<&'a mut E1>>::Out,
        <F as SlotFn<&'a mut E2>>::Out,
    );

    fn each(self) -> Self::Out {
        (
            <F as SlotFn<&'a mut E0>>::slot(&mut self.0),
            <F as SlotFn<&'a mut E1>>::slot(&mut self.1),
            <F as SlotFn<&'a mut E2>>::slot(&mut self.2),
        )
    }
}

// Generics: `F` strategy, `E0`…`E3` slots.
impl<'a, F, E0, E1, E2, E3> Each<F> for &'a mut (E0, E1, E2, E3)
where
    F: SlotFn<&'a mut E0> + SlotFn<&'a mut E1> + SlotFn<&'a mut E2> + SlotFn<&'a mut E3>,
{
    type Out = (
        <F as SlotFn<&'a mut E0>>::Out,
        <F as SlotFn<&'a mut E1>>::Out,
        <F as SlotFn<&'a mut E2>>::Out,
        <F as SlotFn<&'a mut E3>>::Out,
    );

    fn each(self) -> Self::Out {
        (
            <F as SlotFn<&'a mut E0>>::slot(&mut self.0),
            <F as SlotFn<&'a mut E1>>::slot(&mut self.1),
            <F as SlotFn<&'a mut E2>>::slot(&mut self.2),
            <F as SlotFn<&'a mut E3>>::slot(&mut self.3),
        )
    }
}

// Generics: `F` strategy, `E0`…`E4` slots.
impl<'a, F, E0, E1, E2, E3, E4> Each<F> for &'a mut (E0, E1, E2, E3, E4)
where
    F: SlotFn<&'a mut E0>,
    F: SlotFn<&'a mut E1>,
    F: SlotFn<&'a mut E2>,
    F: SlotFn<&'a mut E3>,
    F: SlotFn<&'a mut E4>,
{
    type Out = (
        <F as SlotFn<&'a mut E0>>::Out,
        <F as SlotFn<&'a mut E1>>::Out,
        <F as SlotFn<&'a mut E2>>::Out,
        <F as SlotFn<&'a mut E3>>::Out,
        <F as SlotFn<&'a mut E4>>::Out,
    );

    fn each(self) -> Self::Out {
        (
            <F as SlotFn<&'a mut E0>>::slot(&mut self.0),
            <F as SlotFn<&'a mut E1>>::slot(&mut self.1),
            <F as SlotFn<&'a mut E2>>::slot(&mut self.2),
            <F as SlotFn<&'a mut E3>>::slot(&mut self.3),
            <F as SlotFn<&'a mut E4>>::slot(&mut self.4),
        )
    }
}

// Generics: `F` strategy, `E0`…`E5` slots.
impl<'a, F, E0, E1, E2, E3, E4, E5> Each<F> for &'a mut (E0, E1, E2, E3, E4, E5)
where
    F: SlotFn<&'a mut E0>,
    F: SlotFn<&'a mut E1>,
    F: SlotFn<&'a mut E2>,
    F: SlotFn<&'a mut E3>,
    F: SlotFn<&'a mut E4>,
    F: SlotFn<&'a mut E5>,
{
    type Out = (
        <F as SlotFn<&'a mut E0>>::Out,
        <F as SlotFn<&'a mut E1>>::Out,
        <F as SlotFn<&'a mut E2>>::Out,
        <F as SlotFn<&'a mut E3>>::Out,
        <F as SlotFn<&'a mut E4>>::Out,
        <F as SlotFn<&'a mut E5>>::Out,
    );

    fn each(self) -> Self::Out {
        (
            <F as SlotFn<&'a mut E0>>::slot(&mut self.0),
            <F as SlotFn<&'a mut E1>>::slot(&mut self.1),
            <F as SlotFn<&'a mut E2>>::slot(&mut self.2),
            <F as SlotFn<&'a mut E3>>::slot(&mut self.3),
            <F as SlotFn<&'a mut E4>>::slot(&mut self.4),
            <F as SlotFn<&'a mut E5>>::slot(&mut self.5),
        )
    }
}

// Generics: `F` strategy, `E0`…`E6` slots.
impl<'a, F, E0, E1, E2, E3, E4, E5, E6> Each<F> for &'a mut (E0, E1, E2, E3, E4, E5, E6)
where
    F: SlotFn<&'a mut E0>,
    F: SlotFn<&'a mut E1>,
    F: SlotFn<&'a mut E2>,
    F: SlotFn<&'a mut E3>,
    F: SlotFn<&'a mut E4>,
    F: SlotFn<&'a mut E5>,
    F: SlotFn<&'a mut E6>,
{
    type Out = (
        <F as SlotFn<&'a mut E0>>::Out,
        <F as SlotFn<&'a mut E1>>::Out,
        <F as SlotFn<&'a mut E2>>::Out,
        <F as SlotFn<&'a mut E3>>::Out,
        <F as SlotFn<&'a mut E4>>::Out,
        <F as SlotFn<&'a mut E5>>::Out,
        <F as SlotFn<&'a mut E6>>::Out,
    );

    fn each(self) -> Self::Out {
        (
            <F as SlotFn<&'a mut E0>>::slot(&mut self.0),
            <F as SlotFn<&'a mut E1>>::slot(&mut self.1),
            <F as SlotFn<&'a mut E2>>::slot(&mut self.2),
            <F as SlotFn<&'a mut E3>>::slot(&mut self.3),
            <F as SlotFn<&'a mut E4>>::slot(&mut self.4),
            <F as SlotFn<&'a mut E5>>::slot(&mut self.5),
            <F as SlotFn<&'a mut E6>>::slot(&mut self.6),
        )
    }
}

// Generics: `F` strategy, `E0`…`E7` slots.
impl<'a, F, E0, E1, E2, E3, E4, E5, E6, E7> Each<F> for &'a mut (E0, E1, E2, E3, E4, E5, E6, E7)
where
    F: SlotFn<&'a mut E0>,
    F: SlotFn<&'a mut E1>,
    F: SlotFn<&'a mut E2>,
    F: SlotFn<&'a mut E3>,
    F: SlotFn<&'a mut E4>,
    F: SlotFn<&'a mut E5>,
    F: SlotFn<&'a mut E6>,
    F: SlotFn<&'a mut E7>,
{
    type Out = (
        <F as SlotFn<&'a mut E0>>::Out,
        <F as SlotFn<&'a mut E1>>::Out,
        <F as SlotFn<&'a mut E2>>::Out,
        <F as SlotFn<&'a mut E3>>::Out,
        <F as SlotFn<&'a mut E4>>::Out,
        <F as SlotFn<&'a mut E5>>::Out,
        <F as SlotFn<&'a mut E6>>::Out,
        <F as SlotFn<&'a mut E7>>::Out,
    );

    fn each(self) -> Self::Out {
        (
            <F as SlotFn<&'a mut E0>>::slot(&mut self.0),
            <F as SlotFn<&'a mut E1>>::slot(&mut self.1),
            <F as SlotFn<&'a mut E2>>::slot(&mut self.2),
            <F as SlotFn<&'a mut E3>>::slot(&mut self.3),
            <F as SlotFn<&'a mut E4>>::slot(&mut self.4),
            <F as SlotFn<&'a mut E5>>::slot(&mut self.5),
            <F as SlotFn<&'a mut E6>>::slot(&mut self.6),
            <F as SlotFn<&'a mut E7>>::slot(&mut self.7),
        )
    }
}

/// What one slot becomes. Generics: `E` the slot.
pub trait SlotType<E> {
    /// The mapped slot.
    type Out;
    /// Validation status supplied by the type map.
    type Status;
    /// Read-only validation status supplied by the type map.
    type ReadStatus;
}

/// A flat tuple with every slot mapped by `F`. One impl per length.
///
/// Generics: `F` type map ([`SlotType`]).
pub trait Shape<F> {
    /// The tuple of mapped slots.
    type Out;
    /// The first validation error, or [`Valid`].
    type Status;
    /// The first read-only validation error, or [`Valid`].
    type ReadStatus;
}

// Generics: `F` type map.
impl<F> Shape<F> for () {
    type Out = ();
    type Status = Valid;
    type ReadStatus = Valid;
}

// Generics: `F` type map, `E0` slot.
impl<F, E0> Shape<F> for (E0,)
where
    F: SlotType<E0>,
{
    type Out = (<F as SlotType<E0>>::Out,);
    type Status = <F as SlotType<E0>>::Status;
    type ReadStatus = <F as SlotType<E0>>::ReadStatus;
}

// Generics: `F` type map, `E0`…`E1` slots.
impl<F, E0, E1> Shape<F> for (E0, E1)
where
    F: SlotType<E0> + SlotType<E1>,
    <F as SlotType<E0>>::Status: JoinStatus<<F as SlotType<E1>>::Status>,
    <F as SlotType<E0>>::ReadStatus: JoinStatus<<F as SlotType<E1>>::ReadStatus>,
{
    type Out = (<F as SlotType<E0>>::Out, <F as SlotType<E1>>::Out);
    type Status = <<F as SlotType<E0>>::Status as JoinStatus<<F as SlotType<E1>>::Status>>::Out;
    type ReadStatus =
        <<F as SlotType<E0>>::ReadStatus as JoinStatus<<F as SlotType<E1>>::ReadStatus>>::Out;
}

// Generics: `F` type map, `E0`…`E2` slots, `S1`/`R1` statuses through slot 1.
impl<F, E0, E1, E2, S1, R1> Shape<F> for (E0, E1, E2)
where
    F: SlotType<E0> + SlotType<E1> + SlotType<E2>,
    <F as SlotType<E0>>::Status: JoinStatus<<F as SlotType<E1>>::Status, Out = S1>,
    <F as SlotType<E0>>::ReadStatus: JoinStatus<<F as SlotType<E1>>::ReadStatus, Out = R1>,
    S1: JoinStatus<<F as SlotType<E2>>::Status>,
    R1: JoinStatus<<F as SlotType<E2>>::ReadStatus>,
{
    type Out = (
        <F as SlotType<E0>>::Out,
        <F as SlotType<E1>>::Out,
        <F as SlotType<E2>>::Out,
    );
    type Status = <S1 as JoinStatus<<F as SlotType<E2>>::Status>>::Out;
    type ReadStatus = <R1 as JoinStatus<<F as SlotType<E2>>::ReadStatus>>::Out;
}

// Generics: `F` type map, `E0`…`E3` slots, `S1`…/`R1`… prefix statuses.
impl<F, E0, E1, E2, E3, S1, R1, S2, R2> Shape<F> for (E0, E1, E2, E3)
where
    F: SlotType<E0> + SlotType<E1> + SlotType<E2> + SlotType<E3>,
    <F as SlotType<E0>>::Status: JoinStatus<<F as SlotType<E1>>::Status, Out = S1>,
    <F as SlotType<E0>>::ReadStatus: JoinStatus<<F as SlotType<E1>>::ReadStatus, Out = R1>,
    S1: JoinStatus<<F as SlotType<E2>>::Status, Out = S2>,
    R1: JoinStatus<<F as SlotType<E2>>::ReadStatus, Out = R2>,
    S2: JoinStatus<<F as SlotType<E3>>::Status>,
    R2: JoinStatus<<F as SlotType<E3>>::ReadStatus>,
{
    type Out = (
        <F as SlotType<E0>>::Out,
        <F as SlotType<E1>>::Out,
        <F as SlotType<E2>>::Out,
        <F as SlotType<E3>>::Out,
    );
    type Status = <S2 as JoinStatus<<F as SlotType<E3>>::Status>>::Out;
    type ReadStatus = <R2 as JoinStatus<<F as SlotType<E3>>::ReadStatus>>::Out;
}

// Generics: `F` type map, `E0`…`E4` slots, `S1`…/`R1`… prefix statuses.
impl<F, E0, E1, E2, E3, E4, S1, R1, S2, R2, S3, R3> Shape<F> for (E0, E1, E2, E3, E4)
where
    F: SlotType<E0> + SlotType<E1> + SlotType<E2> + SlotType<E3> + SlotType<E4>,
    <F as SlotType<E0>>::Status: JoinStatus<<F as SlotType<E1>>::Status, Out = S1>,
    <F as SlotType<E0>>::ReadStatus: JoinStatus<<F as SlotType<E1>>::ReadStatus, Out = R1>,
    S1: JoinStatus<<F as SlotType<E2>>::Status, Out = S2>,
    R1: JoinStatus<<F as SlotType<E2>>::ReadStatus, Out = R2>,
    S2: JoinStatus<<F as SlotType<E3>>::Status, Out = S3>,
    R2: JoinStatus<<F as SlotType<E3>>::ReadStatus, Out = R3>,
    S3: JoinStatus<<F as SlotType<E4>>::Status>,
    R3: JoinStatus<<F as SlotType<E4>>::ReadStatus>,
{
    type Out = (
        <F as SlotType<E0>>::Out,
        <F as SlotType<E1>>::Out,
        <F as SlotType<E2>>::Out,
        <F as SlotType<E3>>::Out,
        <F as SlotType<E4>>::Out,
    );
    type Status = <S3 as JoinStatus<<F as SlotType<E4>>::Status>>::Out;
    type ReadStatus = <R3 as JoinStatus<<F as SlotType<E4>>::ReadStatus>>::Out;
}

// Generics: `F` type map, `E0`…`E5` slots, `S1`…/`R1`… prefix statuses.
impl<F, E0, E1, E2, E3, E4, E5, S1, R1, S2, R2, S3, R3, S4, R4> Shape<F>
    for (E0, E1, E2, E3, E4, E5)
where
    F: SlotType<E0> + SlotType<E1> + SlotType<E2> + SlotType<E3> + SlotType<E4> + SlotType<E5>,
    <F as SlotType<E0>>::Status: JoinStatus<<F as SlotType<E1>>::Status, Out = S1>,
    <F as SlotType<E0>>::ReadStatus: JoinStatus<<F as SlotType<E1>>::ReadStatus, Out = R1>,
    S1: JoinStatus<<F as SlotType<E2>>::Status, Out = S2>,
    R1: JoinStatus<<F as SlotType<E2>>::ReadStatus, Out = R2>,
    S2: JoinStatus<<F as SlotType<E3>>::Status, Out = S3>,
    R2: JoinStatus<<F as SlotType<E3>>::ReadStatus, Out = R3>,
    S3: JoinStatus<<F as SlotType<E4>>::Status, Out = S4>,
    R3: JoinStatus<<F as SlotType<E4>>::ReadStatus, Out = R4>,
    S4: JoinStatus<<F as SlotType<E5>>::Status>,
    R4: JoinStatus<<F as SlotType<E5>>::ReadStatus>,
{
    type Out = (
        <F as SlotType<E0>>::Out,
        <F as SlotType<E1>>::Out,
        <F as SlotType<E2>>::Out,
        <F as SlotType<E3>>::Out,
        <F as SlotType<E4>>::Out,
        <F as SlotType<E5>>::Out,
    );
    type Status = <S4 as JoinStatus<<F as SlotType<E5>>::Status>>::Out;
    type ReadStatus = <R4 as JoinStatus<<F as SlotType<E5>>::ReadStatus>>::Out;
}

// Generics: `F` type map, `E0`…`E6` slots, `S1`…/`R1`… prefix statuses.
impl<F, E0, E1, E2, E3, E4, E5, E6, S1, R1, S2, R2, S3, R3, S4, R4, S5, R5> Shape<F>
    for (E0, E1, E2, E3, E4, E5, E6)
where
    F: SlotType<E0>,
    F: SlotType<E1>,
    F: SlotType<E2>,
    F: SlotType<E3>,
    F: SlotType<E4>,
    F: SlotType<E5>,
    F: SlotType<E6>,
    <F as SlotType<E0>>::Status: JoinStatus<<F as SlotType<E1>>::Status, Out = S1>,
    <F as SlotType<E0>>::ReadStatus: JoinStatus<<F as SlotType<E1>>::ReadStatus, Out = R1>,
    S1: JoinStatus<<F as SlotType<E2>>::Status, Out = S2>,
    R1: JoinStatus<<F as SlotType<E2>>::ReadStatus, Out = R2>,
    S2: JoinStatus<<F as SlotType<E3>>::Status, Out = S3>,
    R2: JoinStatus<<F as SlotType<E3>>::ReadStatus, Out = R3>,
    S3: JoinStatus<<F as SlotType<E4>>::Status, Out = S4>,
    R3: JoinStatus<<F as SlotType<E4>>::ReadStatus, Out = R4>,
    S4: JoinStatus<<F as SlotType<E5>>::Status, Out = S5>,
    R4: JoinStatus<<F as SlotType<E5>>::ReadStatus, Out = R5>,
    S5: JoinStatus<<F as SlotType<E6>>::Status>,
    R5: JoinStatus<<F as SlotType<E6>>::ReadStatus>,
{
    type Out = (
        <F as SlotType<E0>>::Out,
        <F as SlotType<E1>>::Out,
        <F as SlotType<E2>>::Out,
        <F as SlotType<E3>>::Out,
        <F as SlotType<E4>>::Out,
        <F as SlotType<E5>>::Out,
        <F as SlotType<E6>>::Out,
    );
    type Status = <S5 as JoinStatus<<F as SlotType<E6>>::Status>>::Out;
    type ReadStatus = <R5 as JoinStatus<<F as SlotType<E6>>::ReadStatus>>::Out;
}

// Generics: `F` type map, `E0`…`E7` slots, `S1`…/`R1`… prefix statuses.
impl<F, E0, E1, E2, E3, E4, E5, E6, E7, S1, R1, S2, R2, S3, R3, S4, R4, S5, R5, S6, R6> Shape<F>
    for (E0, E1, E2, E3, E4, E5, E6, E7)
where
    F: SlotType<E0>,
    F: SlotType<E1>,
    F: SlotType<E2>,
    F: SlotType<E3>,
    F: SlotType<E4>,
    F: SlotType<E5>,
    F: SlotType<E6>,
    F: SlotType<E7>,
    <F as SlotType<E0>>::Status: JoinStatus<<F as SlotType<E1>>::Status, Out = S1>,
    <F as SlotType<E0>>::ReadStatus: JoinStatus<<F as SlotType<E1>>::ReadStatus, Out = R1>,
    S1: JoinStatus<<F as SlotType<E2>>::Status, Out = S2>,
    R1: JoinStatus<<F as SlotType<E2>>::ReadStatus, Out = R2>,
    S2: JoinStatus<<F as SlotType<E3>>::Status, Out = S3>,
    R2: JoinStatus<<F as SlotType<E3>>::ReadStatus, Out = R3>,
    S3: JoinStatus<<F as SlotType<E4>>::Status, Out = S4>,
    R3: JoinStatus<<F as SlotType<E4>>::ReadStatus, Out = R4>,
    S4: JoinStatus<<F as SlotType<E5>>::Status, Out = S5>,
    R4: JoinStatus<<F as SlotType<E5>>::ReadStatus, Out = R5>,
    S5: JoinStatus<<F as SlotType<E6>>::Status, Out = S6>,
    R5: JoinStatus<<F as SlotType<E6>>::ReadStatus, Out = R6>,
    S6: JoinStatus<<F as SlotType<E7>>::Status>,
    R6: JoinStatus<<F as SlotType<E7>>::ReadStatus>,
{
    type Out = (
        <F as SlotType<E0>>::Out,
        <F as SlotType<E1>>::Out,
        <F as SlotType<E2>>::Out,
        <F as SlotType<E3>>::Out,
        <F as SlotType<E4>>::Out,
        <F as SlotType<E5>>::Out,
        <F as SlotType<E6>>::Out,
        <F as SlotType<E7>>::Out,
    );
    type Status = <S6 as JoinStatus<<F as SlotType<E7>>::Status>>::Out;
    type ReadStatus = <R6 as JoinStatus<<F as SlotType<E7>>::ReadStatus>>::Out;
}
