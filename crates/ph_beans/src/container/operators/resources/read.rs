//! A claim read under a module: what a system takes for it, and where the
//! claimed beans sit in the module ([`Claim`]).
//!
//! A claim viewed from the borrows of one call.

use crate::common::borrow::{Ix, Off, Take, TakeView};
use crate::common::tuple::each::Each;
use crate::container::bean::info::BeanInfo;
use crate::container::bean::instance::lend::Reborrow;
use crate::container::bean::instance::owned::Keeps;
use crate::container::bean::provide::{At, Exclusive, Provided, Shared};
use crate::container::bean::view::{DynObject, Get, Mut};
use crate::container::operators::build::built::{PipelineError, Valid};
use crate::container::operators::resources::args::{ClaimLeaf, ClaimShape};
use crate::container::operators::resources::info::{ClaimDesc, JoinStatus};

/// Resource claim `B` can project.
///
/// Leaves carry `B: At<P>`. Lists only require each part to be a [`Claim`].
/// Generics: `B` bean surface.
#[diagnostic::on_unimplemented(
    message = "pipeline not ready: Descriptor::Status = `PipelineError<4>` (claim `{Self}`)",
    label = "fix Descriptor::Status",
    note = "`{B}` cannot lend this claim: it has no `At` for the bean, its `At` index names the entry of another bean, or the claim names the value of a computed state; PipelineError<4> — docs/errors.md"
)]
pub trait Claim<B>: ClaimShape {
    /// What this claim borrows from one call of module `B`. A plain bean
    /// lends a part of its slot. A bean `B` injects as `P::T as Trait` lends
    /// the trait object the caller passed.
    type Seen<'a>
    where
        Self: 'a;
    /// What a system takes: [`Seen`](Self::Seen), with a trait object named
    /// for that borrow (`&'a mut (dyn Trait + 'a)`).
    type Arg<'a>
    where
        Self: 'a;
    /// Hands the borrows to a system.
    fn arg<'a>(seen: Self::Seen<'a>) -> Self::Arg<'a>
    where
        Self: 'a;
    /// Absolute indexes of the claimed beans.
    type Indexes;
    /// Whether `B` can lend what the claim asks: `Valid`, or
    /// `PipelineError<4>` for an exclusive claim on a bean `B` provides
    /// under `Get`. The access of `B`'s entry says so ([`Keeps`]).
    type Reach;
}

// Generics: `B` bean surface.
impl<B> Claim<B> for () {
    type Seen<'a>
        = ()
    where
        Self: 'a;
    type Arg<'a>
        = ()
    where
        Self: 'a;

    fn arg<'a>((): ())
    where
        Self: 'a,
    {
    }

    type Indexes = ();
    type Reach = Valid;
}

// The module's entry for the bean says what the claim borrows and how it is
// read ([`Provided`]); [`DynObject`] hands it to the system: as it is, or
// as a trait object.
// The entry is reached as `B::Entry`, not as a parameter `E`: with a
// parameter the compiler cannot prove the trait object's hand-over for
// every borrow (`DynObject` "not general enough").
// Generics: `B` bean surface, `P` claim leaf.
impl<B, P> Claim<B> for Get<P>
where
    P: ClaimLeaf,
    B: Holds<P::Bean, Entry: Provided>,
    <B::Entry as Provided>::Target<P::Part, P::Bean>: for<'a> DynObject<'a>,
{
    type Seen<'a>
        = &'a <B::Entry as Provided>::Target<P::Part, P::Bean>
    where
        Self: 'a;
    type Arg<'a>
        = &'a <<B::Entry as Provided>::Target<P::Part, P::Bean> as DynObject<'a>>::Obj
    where
        Self: 'a;

    fn arg<'a>(seen: Self::Seen<'a>) -> Self::Arg<'a>
    where
        Self: 'a,
    {
        <<B::Entry as Provided>::Target<P::Part, P::Bean> as DynObject<'a>>::shared(seen)
    }

    type Indexes = <B::Entry as Provided>::Index<P::Part, B::Slot, Shared, P::Bean>;
    type Reach = Valid;
}

// The entry is reached as `B::Entry`, not as a parameter `E`: with a
// parameter the compiler cannot prove the trait object's hand-over for
// every borrow (`DynObject` "not general enough").
// Generics: `B` bean surface, `P` claim leaf.
impl<B, P> Claim<B> for Mut<P>
where
    P: ClaimLeaf,
    B: Holds<P::Bean, Entry: Provided<Access: Keeps>>,
    <B::Entry as Provided>::Target<P::Part, P::Bean>: for<'a> DynObject<'a>,
{
    type Seen<'a>
        = &'a mut <B::Entry as Provided>::Target<P::Part, P::Bean>
    where
        Self: 'a;
    type Arg<'a>
        = &'a mut <<B::Entry as Provided>::Target<P::Part, P::Bean> as DynObject<'a>>::Obj
    where
        Self: 'a;

    fn arg<'a>(seen: Self::Seen<'a>) -> Self::Arg<'a>
    where
        Self: 'a,
    {
        <<B::Entry as Provided>::Target<P::Part, P::Bean> as DynObject<'a>>::exclusive(seen)
    }

    type Indexes = <B::Entry as Provided>::Index<P::Part, B::Slot, Exclusive, P::Bean>;
    type Reach = <<B::Entry as Provided>::Access as Keeps>::RequiredStatus<Valid, PipelineError<4>>;
}

// Generics: `B` bean surface, `A` left child, `C` context.
impl<B, A, C> Claim<B> for (A, C)
where
    A: Claim<B>,
    C: Claim<B>,
    A::Reach: JoinStatus<C::Reach>,
{
    type Seen<'a>
        = (A::Seen<'a>, C::Seen<'a>)
    where
        Self: 'a;
    type Arg<'a>
        = (A::Arg<'a>, C::Arg<'a>)
    where
        Self: 'a;

    fn arg<'a>(seen: Self::Seen<'a>) -> Self::Arg<'a>
    where
        Self: 'a,
    {
        (A::arg(seen.0), C::arg(seen.1))
    }

    type Indexes = (A::Indexes, C::Indexes);
    type Reach = <A::Reach as JoinStatus<C::Reach>>::Out;
}

// Generics: `B` bean surface, `T` operator.
impl<B, T> Claim<B> for T
where
    T: ClaimDesc,
    T::Inner: Claim<B>,
{
    type Seen<'a>
        = <T::Inner as Claim<B>>::Seen<'a>
    where
        Self: 'a;
    type Arg<'a>
        = <T::Inner as Claim<B>>::Arg<'a>
    where
        Self: 'a;

    fn arg<'a>(seen: Self::Seen<'a>) -> Self::Arg<'a>
    where
        Self: 'a,
    {
        <T::Inner as Claim<B>>::arg(seen)
    }

    type Indexes = <T::Inner as Claim<B>>::Indexes;
    type Reach = <T::Inner as Claim<B>>::Reach;
}

/// Module `Self` holds bean `P`: the entry of its bean list at `P`'s index.
///
/// Generics: `P` bean.
#[doc(hidden)]
pub trait Holds<P> {
    /// The entry of [`BeanInfo::Beans`] for `P`.
    type Entry;
    /// The slot of that entry.
    type Slot;
}

// The entry at the index `At` names is an entry of `P`: an index that
// points at another bean's slot is rejected here, not read as that bean.
// The entry stays a projection, not a parameter: with a parameter the
// compiler cannot prove a trait object's hand-over for every borrow.
// Generics: `B` module, `P` bean.
impl<B, P> Holds<P> for B
where
    B: BeanInfo + At<P>,
    B::Beans: Take<B::Ix, Out: Provided<Bean = P>>,
{
    type Entry = <B::Beans as Take<B::Ix>>::Out;
    type Slot = B::Ix;
}

// A bean list of one entry may be written bare. It is slot 0.
// Generics: `E` entry ([`Provided`]).
impl<E: Provided> Take<Ix<0>> for E {
    type Out = Self;
    type Rest = Off;
    type With<X> = X;

    fn take(self) -> (Self::Out, Self::Rest) {
        (self, Off)
    }
}

/// The borrows `&mut R` of one call lend the slots at indexes `I` as `O`.
///
/// The one way a view is taken out of the borrows: a system takes its
/// claim through it ([`Sees`]), a child its node and injects.
///
/// Generics: `I` index tree, `O` what is lent.
#[doc(hidden)]
pub trait Lease<I, O> {
    /// Takes `O` out of the borrows.
    fn lease(self) -> O;
}

// Generics: `R` borrows, `I` index tree, `O` what is lent, `V` the
// reborrowed slots of `R`.
impl<'a, R, I, O, V> Lease<I, O> for &'a mut R
where
    &'a mut R: Each<Reborrow, Out = V>,
    I: TakeView<V, O>,
{
    fn lease(self) -> O {
        let (lent, _rest) = I::take_view(self.each());
        lent
    }
}

/// Claim `Self` of module `B` can be viewed from the borrows `R`.
///
/// Generics: `B` module, `R` tuple of borrows over `B::Beans`.
pub trait Sees<B, R>: Claim<B> {
    /// Lends `beans` to `system` for one call.
    ///
    /// Generics: `H` system, `O` its result.
    fn call<H, O>(beans: &mut R, system: &H) -> O
    where
        H: for<'a> Fn(Self::Arg<'a>) -> O;

    /// Lends `beans` to `system` for one call, after `value`: a destroy
    /// system takes the state of its module first. It is not [`call`](Self::call)
    /// with a closure: an `Fn` cannot lend on a `&mut` it captured.
    ///
    /// Generics: `V` the value, `H` system, `O` its result.
    fn call_with<V, H, O>(beans: &mut R, value: &mut V, system: &H) -> O
    where
        H: for<'a> Fn(&mut V, Self::Arg<'a>) -> O;
}

// Generics: `B` module, `R` borrows, `A` claim, `I` its index tree.
impl<B, R, A, I> Sees<B, R> for A
where
    A: Claim<B, Indexes = I>,
    for<'a> &'a mut R: Lease<I, A::Seen<'a>>,
{
    fn call<H, O>(beans: &mut R, system: &H) -> O
    where
        H: for<'a> Fn(Self::Arg<'a>) -> O,
    {
        system(A::arg(beans.lease()))
    }

    fn call_with<V, H, O>(beans: &mut R, value: &mut V, system: &H) -> O
    where
        H: for<'a> Fn(&mut V, Self::Arg<'a>) -> O,
    {
        system(value, A::arg(beans.lease()))
    }
}
