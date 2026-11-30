//! The life of an instance outside its emits: making the children of a
//! module, destroying it, and the rollback of a failed init. Each scenario
//! is a struct, and names what its walk carries (`WalkStrategy::Walk`).
//!
//! [`Make`] walks the init part: the children in init order. [`End`] and
//! [`Undo`] walk the blocks, as an emit does, and open only the blocks of
//! [`Destroy`](crate::Destroy): a `.forward` there destroys the child it
//! names, so the pipeline writes the order. Making counts nothing, and
//! destroying carries nothing. A rollback seldom runs: it first notes
//! which children were made ([`Note`], [`Made`]).

use crate::container::operators::filter::event::forward::Child;
use crate::container::operators::filter::event::mask::When;
use crate::container::operators::filter::event::walk::WalkStrategy;
use crate::container::operators::init::step::ErrorCode;
use crate::container::operators::map::entries::Makes;
use crate::container::operators::map::info::Steps;
use crate::container::operators::map::list::Hand;

/// The child whose init failed, and its code.
#[derive(Clone, Copy)]
pub struct Failed {
    code: ErrorCode,
    seat: Seats,
}

/// `Run::init`: runs the init system of each child, up to the first that
/// fails.
#[derive(Clone, Copy)]
pub struct Make;

/// `Run::destroy`: opens the blocks of `Destroy`. A `.forward` in one
/// destroys the child it names, and a system in one runs.
#[derive(Clone, Copy)]
pub struct End;

/// A failed init, first walk: over the init part, notes the children made
/// before the one that failed.
#[derive(Clone, Copy)]
pub struct Note;

/// A failed init, second walk: like [`End`], for the children that were
/// made and for no other.
#[derive(Clone, Copy)]
pub struct Undo;

impl Make {
    /// Makes every child of `entries`, in init order. Generics: `N` the
    /// entries, `R` borrows.
    ///
    /// # Errors
    /// The code of the first child that failed. The children made before
    /// it are destroyed first, as the blocks of `Destroy` say. A pipeline
    /// with nothing under `Destroy` has no rollback in its code.
    #[inline]
    pub(crate) fn all<N, R>(entries: &N, res: &mut R) -> Result<(), ErrorCode>
    where
        N: Makes<R> + Hand<R> + Steps,
    {
        let mut made = Ok(());
        entries.each_child(Self, res, &mut made);
        match made {
            Ok(()) => Ok(()),
            Err(failed) if const { N::DESC.ends() == 0 } => Err(failed.code),
            Err(failed) => Err(Undo::after(failed, entries, res)),
        }
    }
}

impl Undo {
    /// The rollback of a failed init: destroys the children made before
    /// the one that failed, in the order the blocks of `Destroy` name
    /// them, and gives its code. An init seldom fails, so this path is
    /// kept out of the way of the one that succeeds, and it alone keeps a
    /// list. Generics: `N` the entries, `R` borrows.
    #[cold]
    fn after<N, R>(failed: Failed, entries: &N, res: &mut R) -> ErrorCode
    where
        N: Makes<R> + Hand<R>,
    {
        let Failed { code, seat } = failed;
        let mut made = Made::before(seat);
        entries.each_child(Note, res, &mut made);
        entries.hand(Self, res, &mut made);
        code
    }
}

impl End {
    /// Destroys the children the blocks of `Destroy` in `entries` name,
    /// in the order written, and runs the systems of those blocks.
    /// Generics: `N` the entries, `R` borrows.
    #[inline]
    pub(crate) fn all<N: Hand<R>, R>(entries: &N, res: &mut R) {
        entries.hand(Self, res, &mut ());
    }
}

impl WalkStrategy for Make {
    type Walk = Result<(), Failed>;
    const WHEN: When = When::Init;

    // After a failure no further child is made. A child that cannot fail
    // writes nothing here: its `Ok` is a constant.
    fn enter<P: Child<B, R>, B, R>(&self, res: &mut R, made: &mut Self::Walk) {
        if made.is_ok() {
            *made = P::make(res).map_err(Failed::at::<P, B, R>);
        }
    }
}

impl Failed {
    /// The failure of child `P` of module `B` with `code`. It is generic,
    /// so it is built where the init is and costs the path that succeeds
    /// no call. Generics: `P` the child, `B` its parent, `R` borrows.
    #[cold]
    fn at<P: Child<B, R>, B, R>(code: ErrorCode) -> Self {
        Self { code, seat: P::SEAT }
    }
}

impl WalkStrategy for End {
    type Walk = ();

    // A system under `Destroy` runs when the instance is destroyed.
    const WHEN: When = When::Destroy;

    fn enter<P: Child<B, R>, B, R>(&self, res: &mut R, (): &mut ()) {
        P::end(res);
    }
}

impl WalkStrategy for Note {
    type Walk = Made;
    const WHEN: When = When::Init;

    fn enter<P: Child<B, R>, B, R>(&self, _res: &mut R, made: &mut Made) {
        made.note(P::SEAT);
    }
}

impl WalkStrategy for Undo {
    type Walk = Made;

    // The module was made: its systems under `Destroy` run.
    const WHEN: When = When::Destroy;

    // A child that was not made has nothing to destroy.
    fn enter<P: Child<B, R>, B, R>(&self, res: &mut R, made: &mut Made) {
        if made.holds(P::SEAT) {
            P::end(res);
        }
    }
}

/// A set of children of one module: a bit for the slot of each.
#[derive(Clone, Copy)]
pub struct Seats(u32);

/// The children made before the one whose init failed. The walk over the
/// init part fills it, and the walk over the blocks of `Destroy` reads it.
pub struct Made {
    failed: Seats,
    reached: bool,
    children: Seats,
}

impl Seats {
    /// No child.
    pub(crate) const NONE: Self = Self(0);
    /// The slots a set tells apart: the bits of its word.
    const MOST: usize = u32::BITS as usize;

    /// The child in slot `place` of its module, and no other. It is read
    /// as a constant of the child, so a slot past [`Self::MOST`] fails the
    /// build.
    #[inline]
    pub(crate) const fn one(place: usize) -> Self {
        assert!(place < Self::MOST, "a set of children has a bit per slot");
        Self(1 << place)
    }

    /// The children of `self` and of `other`.
    #[inline]
    const fn with(self, other: Self) -> Self {
        Self(self.0 | other.0)
    }

    /// Whether every child of `other` is in `self`.
    #[inline]
    const fn holds(self, other: Self) -> bool {
        self.0 & other.0 == other.0
    }
}

impl Made {
    /// No child yet: the init stopped at the child in `failed`.
    #[inline]
    pub(crate) const fn before(failed: Seats) -> Self {
        Self { failed, reached: false, children: Seats::NONE }
    }

    /// Notes the child in `seat`, met in init order, unless the walk has
    /// reached the child that failed: that one and those after it were
    /// not made.
    #[inline]
    pub(crate) const fn note(&mut self, seat: Seats) {
        self.reached |= seat.holds(self.failed);
        if !self.reached {
            self.children = self.children.with(seat);
        }
    }

    /// Whether the child in `seat` was made.
    #[inline]
    pub(crate) const fn holds(&self, seat: Seats) -> bool {
        self.children.holds(seat)
    }
}
