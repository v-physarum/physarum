//! Slot indexes and the pull of slots out of a tuple.
//!
//! [`Off`] and [`Ix`]`<N>` are zero-sized.
//!
//! Pull slots out of a fixed-width tuple.
//!
//! [`Take`] leaves [`Off`] in the hole and keeps the width, so later indexes
//! still name the same positions.
//!
//! Views a claim takes out of a tuple of borrows.
//!
//! An index tree is `()`, one [`Ix`], or a pair of trees. It is
//! [`Claim::Indexes`](crate::Claim). [`TakeView`] walks that tree with
//! [`Take`], so every borrow leaves the tuple at most once.

/// Hole left in a tuple after a slot is taken.
#[doc(hidden)]
pub struct Off;

/// Index of one provided bean. `V` is the slot (0-based).
/// Generics: `V` slot index.
#[doc(hidden)]
pub struct Ix<const V: usize>;

/// The place of a slot index in the bean list: `Ix<N>` is place `N`.
#[doc(hidden)]
pub trait Placed {
    /// The place, counted from zero.
    const PLACE: usize;
}

// Generics: `V` slot index.
impl<const V: usize> Placed for Ix<V> {
    const PLACE: usize = V;
}

/// Pulls slot `I` out of a fixed-width tuple.
/// Generics: `I` index.
#[doc(hidden)]
#[diagnostic::on_unimplemented(
    message = "pipeline not ready: Descriptor::Status = `PipelineError<4>` (slot `{I}`)",
    label = "fix Descriptor::Status",
    note = "a system claims a bean that `{Self}` does not hold; PipelineError<4> — docs/errors.md"
)]
pub trait Take<I> {
    /// The value that occupied slot `I`.
    type Out;
    /// `Self` with [`Off`] in slot `I`.
    type Rest;
    /// `Self` with `X` in slot `I`. Generics: `X` the new slot.
    type With<X>;

    /// Splits `self` into the slot and the tuple with that hole.
    #[must_use]
    fn take(self) -> (Self::Out, Self::Rest);
}

// Generics: `T0` slot 0.
impl<T0> Take<Ix<0>> for (T0,) {
    type Out = T0;
    type Rest = (Off,);
    type With<X> = (X,);

    fn take(self) -> (Self::Out, Self::Rest) {
        let (t0,) = self;
        (t0, (Off,))
    }
}

// Generics: `T0` slot 0, `T1` slot 1.
impl<T0, T1> Take<Ix<0>> for (T0, T1) {
    type Out = T0;
    type Rest = (Off, T1);
    type With<X> = (X, T1);

    fn take(self) -> (Self::Out, Self::Rest) {
        let (t0, t1) = self;
        (t0, (Off, t1))
    }
}

// Generics: `T0` slot 0, `T1` slot 1.
impl<T0, T1> Take<Ix<1>> for (T0, T1) {
    type Out = T1;
    type Rest = (T0, Off);
    type With<X> = (T0, X);

    fn take(self) -> (Self::Out, Self::Rest) {
        let (t1, t0) = (self.1, self.0);
        (t1, (t0, Off))
    }
}

// Generics: `T0` slot 0, `T1` slot 1, `T2` slot 2.
impl<T0, T1, T2> Take<Ix<0>> for (T0, T1, T2) {
    type Out = T0;
    type Rest = (Off, T1, T2);
    type With<X> = (X, T1, T2);

    fn take(self) -> (Self::Out, Self::Rest) {
        let (t0, t1, t2) = self;
        (t0, (Off, t1, t2))
    }
}

// Generics: `T0` slot 0, `T1` slot 1, `T2` slot 2.
impl<T0, T1, T2> Take<Ix<1>> for (T0, T1, T2) {
    type Out = T1;
    type Rest = (T0, Off, T2);
    type With<X> = (T0, X, T2);

    fn take(self) -> (Self::Out, Self::Rest) {
        let (t0, t1, t2) = self;
        (t1, (t0, Off, t2))
    }
}

// Generics: `T0` slot 0, `T1` slot 1, `T2` slot 2.
impl<T0, T1, T2> Take<Ix<2>> for (T0, T1, T2) {
    type Out = T2;
    type Rest = (T0, T1, Off);
    type With<X> = (T0, T1, X);

    fn take(self) -> (Self::Out, Self::Rest) {
        let (t0, t1, t2) = self;
        (t2, (t0, t1, Off))
    }
}

// Generics: `T0` slot 0, `T1` slot 1, `T2` slot 2, `T3` slot 3.
impl<T0, T1, T2, T3> Take<Ix<0>> for (T0, T1, T2, T3) {
    type Out = T0;
    type Rest = (Off, T1, T2, T3);
    type With<X> = (X, T1, T2, T3);

    fn take(self) -> (Self::Out, Self::Rest) {
        let (t0, t1, t2, t3) = self;
        (t0, (Off, t1, t2, t3))
    }
}

// Generics: `T0` slot 0, `T1` slot 1, `T2` slot 2, `T3` slot 3.
impl<T0, T1, T2, T3> Take<Ix<1>> for (T0, T1, T2, T3) {
    type Out = T1;
    type Rest = (T0, Off, T2, T3);
    type With<X> = (T0, X, T2, T3);

    fn take(self) -> (Self::Out, Self::Rest) {
        let (t0, t1, t2, t3) = self;
        (t1, (t0, Off, t2, t3))
    }
}

// Generics: `T0` slot 0, `T1` slot 1, `T2` slot 2, `T3` slot 3.
impl<T0, T1, T2, T3> Take<Ix<2>> for (T0, T1, T2, T3) {
    type Out = T2;
    type Rest = (T0, T1, Off, T3);
    type With<X> = (T0, T1, X, T3);

    fn take(self) -> (Self::Out, Self::Rest) {
        let (t0, t1, t2, t3) = self;
        (t2, (t0, t1, Off, t3))
    }
}

// Generics: `T0` slot 0, `T1` slot 1, `T2` slot 2, `T3` slot 3.
impl<T0, T1, T2, T3> Take<Ix<3>> for (T0, T1, T2, T3) {
    type Out = T3;
    type Rest = (T0, T1, T2, Off);
    type With<X> = (T0, T1, T2, X);

    fn take(self) -> (Self::Out, Self::Rest) {
        let (t0, t1, t2, t3) = self;
        (t3, (t0, t1, t2, Off))
    }
}

/// A borrow that can be handed out as `V`: itself, or `&mut` read as `&`.
///
/// Generics: `V` the view asked for.
#[diagnostic::on_unimplemented(
    message = "pipeline not ready: Descriptor::Status = `PipelineError<4>` (borrow `{Self}`)",
    label = "fix Descriptor::Status",
    note = "this bean cannot be borrowed as `{V}`; PipelineError<4> — docs/errors.md"
)]
pub trait Lend<V> {
    /// Hands the borrow out.
    fn lend(self) -> V;
}

// Generics: `V` the borrow as it is.
impl<V> Lend<V> for V {
    fn lend(self) -> V {
        self
    }
}

// Generics: `S` borrowed state.
impl<'a, S: ?Sized> Lend<&'a S> for &'a mut S {
    fn lend(self) -> &'a S {
        self
    }
}

/// The shared form of a borrow: what a reader takes it as. A shared borrow
/// is its own; an exclusive one is read as shared ([`Lend`]).
#[doc(hidden)]
pub trait Shares: Sized + Lend<Self::Shared> {
    /// The borrow, read shared.
    type Shared;
}

// Generics: `S` borrowed state.
impl<'a, S: ?Sized> Shares for &'a S {
    type Shared = &'a S;
}

// Generics: `S` borrowed state.
impl<'a, S: ?Sized> Shares for &'a mut S {
    type Shared = &'a S;
}

/// Takes the borrows an index tree names out of `R`, shaped as view `V`.
///
/// Generics: `R` tuple of borrows, `V` view.
#[diagnostic::on_unimplemented(
    message = "pipeline not ready: Descriptor::Status = `PipelineError<4>` (indexes `{Self}`)",
    label = "fix Descriptor::Status",
    note = "a system claims a bean that `{R}` cannot lend as `{V}`; PipelineError<4> — docs/errors.md"
)]
pub trait TakeView<R, V> {
    /// `R` with a hole in every taken slot.
    type Rest;
    /// Splits `refs` into the view and the rest.
    fn take_view(refs: R) -> (V, Self::Rest);
}

// Generics: `R` tuple of borrows.
impl<R> TakeView<R, ()> for () {
    type Rest = R;

    fn take_view(refs: R) -> ((), Self::Rest) {
        ((), refs)
    }
}

// Generics: `R` tuple of borrows, `V` view, `N` slot index.
impl<R, V, const N: usize> TakeView<R, V> for Ix<N>
where
    R: Take<Ix<N>, Out: Lend<V>>,
{
    type Rest = R::Rest;

    fn take_view(refs: R) -> (V, Self::Rest) {
        let (slot, rest) = refs.take();
        (slot.lend(), rest)
    }
}

// Generics: `R` tuple of borrows, `I0`…`I1` index trees, `V0`…`V1` their views.
impl<R, I0, I1, V0, V1> TakeView<R, (V0, V1)> for (I0, I1)
where
    I0: TakeView<R, V0>,
    I1: TakeView<I0::Rest, V1>,
{
    type Rest = I1::Rest;

    fn take_view(refs: R) -> ((V0, V1), Self::Rest) {
        let (left, rest) = I0::take_view(refs);
        let (right, rest) = I1::take_view(rest);
        ((left, right), rest)
    }
}
