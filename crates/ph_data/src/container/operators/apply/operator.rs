//! An operator and its entry in the pipeline of the module that applies it.
//!
//! It is the mechanism of `.forward` without the provide slot: the same
//! walk runs both ([`Child`], `WalkStrategy::enter`, `Drive::pass`), and the
//! same check reads the use list (`Injects: Claim<B>`).

use crate::container::data::info::DataInfo;
use crate::container::data::instance::owned::Stored;
use crate::container::data::state::{Blank, NoState};
use crate::container::operators::build::built::{Setup, Tick};
use crate::container::operators::build::life::Seats;
use crate::container::operators::build::run::{Drive, Key, Update};
use crate::container::operators::filter::event::forward::Child;
use crate::container::operators::filter::event::forward::Lends;
use crate::container::operators::filter::event::walk::{Pass, WalkStrategy};
use crate::container::operators::init::step::ErrorCode;
use crate::container::operators::map::list::Hand;
use crate::container::operators::resources::args::ClaimShape;
use crate::container::operators::resources::read::Lease;
use core::marker::PhantomData;

/// An operator: a struct with a pipeline of its own, written with the base
/// steps and sealed with `.build()`.
///
/// It is a data that provides nothing and keeps no state; its injects are
/// the data of its host it uses. A data that declares it
/// ([`Applies`](crate::Applies)) applies it in `setup` with `.apply(…)`.
pub trait Operator: DataInfo + Sized
where
    Self::Injects: ClaimShape,
{
    /// The pipeline of the operator.
    fn setup(self) -> impl Tick<Self>;
}

// An operator is run as any data with a pipeline is. A data that is
// neither reports the missing `Setup`, with its code, not `Operator`.
// Generics: `O` operator.
#[diagnostic::do_not_recommend]
impl<O> Setup for O
where
    O: Operator,
    O::Injects: ClaimShape,
{
    fn setup(self) -> impl Tick<Self> {
        Operator::setup(self)
    }
}

/// One `.apply`: the pipeline of operator `O` runs for the event module `B`
/// was emitted with. The filter is the block's.
///
/// It is also the operator read as a child of `B` that has no slot.
/// Generics: `O` operator, `B` the module that applies it.
pub struct Applied<O, B> {
    _markers: PhantomData<(O, B)>,
}

// Generics: `O` operator, `B` module.
impl<O, B> Applied<O, B> {
    pub(crate) const fn new() -> Self {
        Self { _markers: PhantomData }
    }
}

// Generics: `O` operator, `B` module.
impl<O: DataInfo, B> DataInfo for Applied<O, B> {
    type Provides = ();
    type Injects = O::Injects;
    type Entries = O::Entries;
    type State = NoState;
}

// The borrows of `B` lend the whole slots the use list names. There is no
// node: an operator has no state and no provides, so it has no seat and
// nothing to make. The impl is on the entry and not on `O`: an impl for
// every operator would overlap the one for every data that has a slot
// (`ChildDesc`). An operator is never in the init part and never asked by
// a filter. In a block of `Destroy` it runs its own blocks of `Destroy`.
// Generics: `B` module, `R` its borrows, `O` operator.
impl<B, R, O> Child<B, R> for Applied<O, B>
where
    B: 'static,
    O: Operator + Default + Stored<State = NoState, States = ()> + 'static,
    O::Injects: ClaimShape + Lends<B> + 'static,
    for<'a> &'a mut R: Lease<<O::Injects as Lends<B>>::Slots, <O::Injects as ClaimShape>::Lent<'a>>,
{
    const SEAT: Seats = Seats::NONE;

    fn run<W: Pass>(res: &mut R, walk: W) {
        let injects = res.lease();
        let tick = Operator::setup(O::default());
        Update::drive(&tick, Key::KEY).pass(&mut (), injects, walk);
    }

    fn make(_res: &mut R) -> Result<(), ErrorCode> {
        Ok(())
    }

    fn end(res: &mut R) {
        let injects = res.lease();
        let tick = Operator::setup(O::default());
        Update::drive(&tick, Key::KEY).destroy(&mut NoState::blank(), &mut (), injects);
    }

    fn ask(_res: &mut R) -> &NoState {
        &NoState::NONE
    }
}

// The walk enters the entry as it enters a forwarded child.
// Generics: `R` resources, `O` operator, `B` module.
impl<R, O, B> Hand<R> for Applied<O, B>
where
    Self: Child<B, R>,
{
    fn hand<V>(&self, op: V, res: &mut R, walk: &mut V::Walk)
    where
        V: Copy + WalkStrategy,
    {
        op.enter::<Self, B, R>(res, walk);
    }
}
