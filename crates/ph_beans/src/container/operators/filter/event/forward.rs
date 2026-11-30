//! `.forward` runs the pipeline of a provided bean under the current filter.
//!
//! What `.forward` takes: one child marker, or several joined with `&`.
//!
//! The marker names the access the module provides the child under:
//! `P::T` a child under `Get`, `P::MUT` a child under `Mut`.
//! The marker is read through [`Provided`], the descriptor every provide
//! already has; the access decides what the child must be (`Keeps::RequiredStatus`).
//!
//! A provided bean with its own pipeline, run by its parent.
//!
//! A parent names the child with `.forward(P::MUT)`. The walk then runs the
//! child's pipeline for the event the parent was emitted with, over the
//! [`Nested`] the parent keeps for it. The child's injects are slots of the
//! parent: its provides or its own injects. `Run::init` of the parent runs the child's
//! init system the same way, after the parent's own.

use crate::common::borrow::Placed;
use crate::common::tuple::list::{PushEntry, Room};
use crate::container::bean::info::{BeanInfo, ProvidesDesc};
use crate::container::bean::instance::owned::{Keeps, Nested, Stored};
use crate::container::bean::instance::slot::{Part, Slot};
use crate::container::bean::provide::Provided;
use crate::container::bean::state::StateValue;
use crate::container::operators::build::built::Setup;
use crate::container::operators::build::life::Seats;
use crate::container::operators::build::run::{Drive, Key, Update};
use crate::container::operators::filter::ast::node::And;
use crate::container::operators::filter::event::walk::Pass;
use crate::container::operators::init::step::{ErrorCode, Init};
use crate::container::operators::map::entries::{Enlist, Forward, MapList};
use crate::container::operators::pipeline::{Context, ContextTick, Ctx, CtxConfig, Pipe};
use crate::container::operators::resources::args::ClaimShape;
use crate::container::operators::resources::index::Pick;
use crate::container::operators::resources::info::OpOk;
use crate::container::operators::resources::read::{Claim, Holds, Lease};
use crate::container::operators::resources::resource::AccSet;
use core::marker::PhantomData;

/// Appends one forwarded child under the list's current filter.
/// Generics: `P` child bean, `B` its parent module.
#[doc(hidden)]
pub trait PushForward<P, B> {
    /// Tick after the push.
    type Out: ContextTick;
    /// Stores the entry on the map list.
    fn push_forward(self) -> Self::Out;
}

// Generics: `P` child, `B` parent, `I` init slot, `N` entries, `E` emit tree,
// `S` open block.
impl<P, B, I, N, E, S> PushForward<P, B> for Pipe<I, MapList<N, E, S>>
where
    I: ContextTick,
    S: Room<Status: OpOk>,
    N: Enlist<P, B>,
    S: PushEntry<Forward<P, B>>,
{
    type Out = Pipe<I, MapList<N::Out, E, S::Out>>;

    fn push_forward(self) -> Self::Out {
        Pipe::new(self.init, self.list.push_forward())
    }
}

/// Pushes one forwarded child on a concrete [`Ctx`]. It stays beside the
/// config ([`CtxConfig`]) because a list of children pushes each of them
/// through it. Generics: `P` child bean.
#[doc(hidden)]
pub trait SealForward<P>: Sized {
    /// Context after the seal.
    type Out: Context;
    /// Stores the entry.
    fn seal_forward(self) -> Self::Out;
}

// Generics: `B` bean, `A` args, `S` status, `T` tick, `P` child bean.
impl<B, A, S, T, P> SealForward<P> for Ctx<B, A, S, T>
where
    A: AccSet,
    T: ContextTick + PushForward<P, B>,
{
    type Out = Ctx<B, A, S, T::Out>;

    fn seal_forward(self) -> Self::Out {
        Ctx::new(PushForward::push_forward(self.tick))
    }
}

/// Config of `.forward`: runs the children `R` under the current filter.
#[doc(hidden)]
pub struct SetForward<R> {
    _markers: PhantomData<R>,
}

// The list of children pushes each of them through its seal ([`Forwards`]).
// Generics: `E` event, `C` context, `R` children.
impl<E, C, R> CtxConfig<Init<E, C>> for SetForward<R>
where
    C: Context,
    R: Forwards<C>,
{
    type Out = Init<E, R::Out>;

    fn apply(self, tip: Init<E, C>) -> Self::Out {
        Init::new(R::push_all(tip.into_context()))
    }
}

// Generics: `E` event, `C` context.
impl<E, C> Init<E, C> {
    /// Runs the pipelines of provided beans under the current filter.
    #[allow(clippy::needless_pass_by_value)]
    pub fn forward<R>(self, children: R) -> <SetForward<R> as CtxConfig<Self>>::Out
    where
        SetForward<R>: CtxConfig<Self>,
    {
        let _ = children;
        SetForward { _markers: PhantomData }.apply(self)
    }
}

/// Children markers `Self` pushed onto context `C`.
///
/// Generics: `C` context.
#[doc(hidden)]
pub trait Forwards<C> {
    /// Context after the children.
    type Out: Context;
    /// Stores the children, left to right.
    fn push_all(ctx: C) -> Self::Out;
}

/// The two statuses of forwarding child `P`, named with a marker of access
/// `A`, out of a slot its parent provides under `Self`. They are two, so a
/// wrong marker on a child that also writes reports both codes.
/// Generics: `A` the access of the marker, `P` the child.
#[doc(hidden)]
pub trait Forwarded<A, P> {
    /// The marker names the provide ([`Keeps::Names`]).
    type Marker;
    /// What the marker requires of the child's provides
    /// ([`Keeps::RequiredStatus`]): a child named with `T` changes nothing
    /// of its own (`PipelineError<7>`).
    type Read;
}

// Generics: `G` the access of the provide, `A` the access of the marker,
// `P` the child.
impl<G: Keeps, A: Keeps, P: ProvidesDesc> Forwarded<A, P> for G {
    type Marker = G::Names<A>;
    type Read = A::RequiredStatus<P::Status, P::ReadStatus>;
}

// One child: `P::T` or `P::MUT`, read as the provide it names. Every check
// is a status read from a descriptor: of the access its parent provides it
// under ([`Forwarded`]). A child has a pipeline ([`Setup`], whose note
// carries `PipelineError<6>`).
// Generics: `C` context, `R` marker.
impl<C, R> Forwards<C> for R
where
    C: Context + SealForward<R::Bean>,
    R: Provided<Bean: Setup<Injects: ClaimShape>>,
    R::Bean: ChildDesc<C::Bean, Access: Forwarded<R::Access, R::Bean, Marker: OpOk, Read: OpOk>>,
{
    type Out = C::Out;

    fn push_all(ctx: C) -> Self::Out {
        ctx.seal_forward()
    }
}

// `X & Y`: the children of `X`, then the children of `Y`.
// Generics: `C` context, `X` left children, `Y` right children, `M` the
// context after `X`.
impl<C, X, Y, M> Forwards<C> for And<X, Y>
where
    X: Forwards<C, Out = M>,
    Y: Forwards<M>,
{
    type Out = Y::Out;

    fn push_all(ctx: C) -> Self::Out {
        Y::push_all(X::push_all(ctx))
    }
}

/// `Id::MUT` as a child's inject: the whole slot of the bean.
#[doc(hidden)]
pub struct SlotPart;

// Generics: `P` bean.
impl<P: BeanInfo> Part<P> for SlotPart {
    type Of = Slot<P>;

    fn get(slot: &Slot<P>) -> &Slot<P> {
        slot
    }

    fn get_mut(slot: &mut Slot<P>) -> &mut Slot<P> {
        slot
    }
}

/// An index tree read as whole slots: what a parent lends a child.
///
/// A claim indexes the part of a slot a system sees (the bean or its
/// state). A child is lent the slot itself, so the same tree is asked with
/// [`SlotPart`]. It maps the tree; [`Marks`](crate::container::operators::resources::info::Marks)
/// and [`TakeView`](crate::common::borrow::TakeView) read it. The leaf of a
/// trait object (a `Dyn` inject) has no impl: a child does not inject a
/// bean as a trait.
#[doc(hidden)]
pub trait Whole {
    /// The same tree with every node on [`SlotPart`].
    type Slots;
}

impl Whole for () {
    type Slots = ();
}

// Generics: `K` part, `I` slot index, `A` access, `P` bean.
impl<K, I, A, P> Whole for Pick<K, I, A, P> {
    type Slots = Pick<SlotPart, I, A, P>;
}

// Generics: `X` left tree, `Y` right tree.
impl<X: Whole, Y: Whole> Whole for (X, Y) {
    type Slots = (X::Slots, Y::Slots);
}

/// What module `B` lends for claim `Self` when it lends whole slots: to a
/// child, an operator or a scan ([`Whole`]).
/// Generics: `B` module.
#[doc(hidden)]
pub trait Lends<B> {
    /// The index tree of the claim, on [`SlotPart`].
    type Slots;
}

// Generics: `Q` claim, `B` module.
impl<Q: Claim<B, Indexes: Whole>, B> Lends<B> for Q {
    type Slots = <Q::Indexes as Whole>::Slots;
}

/// The descriptor of bean `Self` as a child of module `B`: where `B` keeps
/// it, with which access, and which slots of `B` its injects name.
///
/// A step that names a child (`.forward`, a filter bean) checks it, so the
/// error is reported at that step and the walk carries no code of its own.
/// Generics: `B` parent module.
#[doc(hidden)]
#[diagnostic::on_unimplemented(
    message = "`{B}` cannot run `{Self}` as a child",
    note = "the child needs `Setup` and `Default`, and `{B}` holds the beans it injects"
)]
pub trait ChildDesc<B>: BeanInfo + 'static {
    /// The slot of the bean in `B`.
    type Slot;
    /// The access of `B`'s entry for the bean: `&mut` under `Mut`, `Cold`
    /// under `Get`.
    type Access: Keeps;
    /// The slots of `B` its injects name, each read whole ([`Lends`]).
    type Slots;
}

// Generics: `B` parent module, `P` child bean.
#[diagnostic::do_not_recommend]
impl<B, P> ChildDesc<B> for P
where
    P: Setup + Default + Stored<Injects: ClaimShape + Lends<B> + 'static> + 'static,
    B: Holds<P, Entry: Provided<Access: Keeps>>,
{
    type Slot = B::Slot;
    type Access = <B::Entry as Provided>::Access;
    type Slots = <P::Injects as Lends<B>>::Slots;
}

/// Bean `Self` of module `B` can be run from the borrows `R` of `B`.
///
/// Generics: `B` parent module, `R` its borrows.
#[doc(hidden)]
pub trait Child<B, R>: BeanInfo + 'static {
    /// The slot of the child in `B`, as a set of one: a rollback keeps the
    /// children that were made in such a set.
    const SEAT: Seats;
    /// Runs the child's pipeline for the walk its parent is in.
    ///
    /// Generics: `W` walk ([`Pass`]).
    fn run<W: Pass>(res: &mut R, walk: W);
    /// Runs the child's init system and keeps what it made.
    ///
    /// # Errors
    /// The code of an init function of the child's tree that failed. The
    /// child has destroyed what it had made.
    fn make(res: &mut R) -> Result<(), ErrorCode>;
    /// Destroys the child: the blocks of `Destroy` of its pipeline, then
    /// its destroy system.
    fn end(res: &mut R);
    /// Reads the value of the child's state ([`StateValue::get_value`]).
    fn ask(res: &mut R) -> <Self::State as StateValue>::Read<'_>;
}

// The borrows of `B` lend what the descriptor names. The access and the
// injects are parameters so that the lease stays one predicate (rule 26).
// Generics: `B` parent module, `R` its borrows, `P` child bean, `A` its
// access, `Q` its injects.
impl<B, R, P, A, Q> Child<B, R> for P
where
    P: ChildDesc<B, Slot: Placed, Access = A> + Setup + Default + Stored<Injects = Q>,
    A: Keeps,
    Q: ClaimShape + 'static,
    for<'a> &'a mut R: Lease<(P::Slot, P::Slots), (A::Seen<'a, Nested<P>>, Q::Lent<'a>)>,
{
    const SEAT: Seats = Seats::one(<P::Slot as Placed>::PLACE);

    fn run<W: Pass>(res: &mut R, walk: W) {
        let (seen, injects) = res.lease();
        let tick = P::default().setup();
        let node = A::open(seen);
        Update::drive(&tick, Key::KEY).pass(&mut node.provides, injects, walk);
    }

    fn make(res: &mut R) -> Result<(), ErrorCode> {
        let (seen, injects) = res.lease();
        let node = A::open(seen);
        let tick = P::default().setup();
        (node.slot.state, node.provides) = Update::drive(&tick, Key::KEY).boot(injects)?;
        Ok(())
    }

    fn end(res: &mut R) {
        let (seen, injects) = res.lease();
        let node = A::open(seen);
        let tick = P::default().setup();
        let drive = Update::drive(&tick, Key::KEY);
        drive.destroy(&mut node.slot.state, &mut node.provides, injects);
    }

    fn ask(res: &mut R) -> <P::State as StateValue>::Read<'_> {
        let (seen, injects) = res.lease();
        let node = A::open(seen);
        let tick = P::default().setup();
        Update::drive(&tick, Key::KEY).value(&node.slot.state, &mut node.provides, injects)
    }
}

/// The mark of a provide slot whose bean a `.forward` names.
/// Generics: `P` child bean.
pub struct Made<P> {
    _markers: core::marker::PhantomData<P>,
}
