//! Deferred events: the buffer of a scope event, and the walk that runs one
//! of its entries.
//!
//! A deferred event waits in the state of its scope event
//! ([`EventBuf`]). The next emit of that
//! event runs the buffer in defer order, after the event's own maps. Each
//! entry runs like a direct emit of its path, inside the scope: the maps whose
//! filter that path matches, in pipeline order.
//!
//! Whether a buffer is read at all, and what can be deferred, is answered by
//! the tick's [`ModuleDesc`](crate::ModuleDesc) (PERF-1,
//! `docs/performance.md`).
//!
//! The defer buffer of an event, kept in the event's own state.

use crate::common::tuple::each::Each;
use crate::container::bean::info::BeanInfo;
use crate::container::bean::instance::lend::Borrow;
use crate::container::bean::instance::owned::{Keeps, Stored};
use crate::container::bean::property::PropertyKind;
use crate::container::bean::provide::Provided;
use crate::container::bean::state::StateValue;
use crate::container::bean::state::StateValueMut;
use crate::container::bean::view::{Mut, State};
use crate::container::operators::build::built::Valid;
use crate::container::operators::build::info::ModuleDesc;
use crate::container::operators::filter::FilterError;
use crate::container::operators::filter::ast::ask::Passes;
use crate::container::operators::filter::ast::node::On;
use crate::container::operators::filter::ast::shape::{Here, IdleEmit, NodeForm, PairBody, Skip};
use crate::container::operators::filter::event::forward::Child;
use crate::container::operators::filter::event::mask::When;
use crate::container::operators::filter::event::mask::{Collect, EmitBit, EmitIx, EmitMask};
use crate::container::operators::filter::event::walk::{Pass, ScopeHost, WalkStrategy};
use crate::container::operators::resources::info::OpOk;
use crate::container::operators::resources::read::{Claim, Holds, Sees};
use core::marker::PhantomData;

/// Runs one buffer entry: the blocks whose filter matches the deferred
/// `path`.
///
/// A block on the path of the emit `M` already ran in the direct walk; that
/// is a constant per block, kept in `maps` while its entries are walked.
/// The path test is the one run-time check. Generics: `M` emit.
pub struct Queued<M> {
    path: EmitMask,
    maps: bool,
    _markers: PhantomData<M>,
}

// Generics: `M` emit.
impl<M> Queued<M> {
    pub(crate) const fn new(path: EmitMask) -> Self {
        Self { path, maps: false, _markers: PhantomData }
    }
}

// Generics: `M` emit.
impl<M> Copy for Queued<M> {}

// Generics: `M` emit.
impl<M> Clone for Queued<M> {
    fn clone(&self) -> Self {
        *self
    }
}

// Generics: `M` emit.
impl<M: Collect + ScopeHost> WalkStrategy for Queued<M> {
    type Walk = ();
    const WHEN: When = When::Emit;

    fn maps(&self) -> bool {
        self.maps
    }

    // A block on the path is entered: its children get the event. Its
    // systems run only if the direct emit did not run them. With neither
    // to run the block is skipped unread: its scans leave the cursors
    // for a walk that runs something under them.
    fn open<F, B, R>(&self, res: &mut R, (): &mut (), inside: ModuleDesc) -> Option<Self>
    where
        F: Collect + Passes<B, R>,
    {
        let ran = const { M::MASK.contains(F::MASK) };
        if ran && inside.forwards() == 0 {
            return None;
        }
        F::passes(self.path, res).then_some(Self { maps: !ran, ..*self })
    }

    // A deferred event goes down like a direct one: each level forwards it
    // to its child with a direct call. The child tests the same path.
    fn enter<P: Child<B, R>, B, R>(&self, res: &mut R, (): &mut ()) {
        P::run(res, *self);
    }
}

// Generics: `M` emit.
impl<M: Collect + ScopeHost> Pass for Queued<M> {
    type Emit = M;
    const DRAINS: bool = false;
}

/// The buffer of a scope event, reached through the borrows `R` of module `B`.
///
/// The event is a bean of `B`, and its state holds the buffer
/// ([`DeferState`]). Generics: `B` module, `R` borrows over `B::Beans`.
#[doc(hidden)]
pub trait Scope<B, R> {
    /// Lends the buffer to `visit`.
    ///
    /// Generics: `V` visit, `O` its result.
    fn buf<V, O>(beans: &mut R, visit: V) -> O
    where
        V: Fn(&mut EventBuf) -> O;
}

// Both conditions are statuses read from descriptors (`FilterError<7>`):
// the kind of the event's state takes deferred events
// ([`PropertyKind::Defer`]), and `B` does not hold the event under `Get`
// (the access of its entry).
// Generics: `B` module, `R` borrows, `S` scope event, `I` inner path.
impl<B, R, S, I> Scope<B, R> for On<S, I>
where
    S: BeanInfo<State: StateValueMut<Value: DeferState, Kind: PropertyKind<Defer: OpOk>>> + 'static,
    B: Holds<S, Entry: Provided<Access: Keeps<RequiredStatus<Valid, FilterError<7>>: OpOk>>>,
    Mut<State<S>>: Sees<B, R> + for<'a> Claim<B, Arg<'a> = &'a mut <S::State as StateValue>::Value>,
{
    fn buf<V, O>(beans: &mut R, visit: V) -> O
    where
        V: Fn(&mut EventBuf) -> O,
    {
        <Mut<State<S>> as Sees<B, R>>::call(
            beans,
            &|state: &mut <S::State as StateValue>::Value| visit(state.deferred()),
        )
    }
}

/// An event module `B` can take with `Run::defer`: its scope event is a
/// bean `B` provides, and that event's state holds the buffer.
///
/// Generics: `B` module.
#[diagnostic::on_unimplemented(
    message = "pipeline not ready: Descriptor::Status = `FilterError<7>` (event `{Self}`)",
    label = "fix Descriptor::Status",
    note = "the module must provide the scope event under `Mut`, and that event's state must hold an `EventBuf` (`DeferState`); FilterError<7> — docs/errors.md"
)]
pub trait DeferInto<B: BeanInfo> {
    /// Appends `path` to the buffer of this event's scope event, in the
    /// states `B` owns.
    fn defer_into(states: &mut B::States, path: EmitMask)
    where
        B: Stored;
}

// Generics: `B` module, `N` deferred event.
#[diagnostic::do_not_recommend]
impl<B, N> DeferInto<B> for N
where
    B: Stored,
    for<'s> &'s mut B::States: Each<Borrow>,
    for<'s> N: Scope<B, <&'s mut B::States as Each<Borrow>>::Out>,
{
    fn defer_into(states: &mut B::States, path: EmitMask) {
        N::buf(&mut states.each(), |buf| buf.push(path));
    }
}

/// Runs the buffers of the scope events an emit tree declares.
///
/// `Self` is the tree the pipeline declared with `.emit`. An emit `M` runs
/// the buffer of its own scope event, when the tree names that event.
/// Generics: `B` module, `R` borrows of the running emit.
#[doc(hidden)]
pub trait Drain<B, R> {
    /// Runs `run` for every event deferred into the scope of `M`, oldest
    /// first, then empties that buffer.
    ///
    /// Generics: `M` emit, `F` what one entry runs.
    fn drain<M: ScopeHost, F: FnMut(&mut R, EmitMask)>(beans: &mut R, run: &mut F);
}

/// [`Drain`] of a [`NodeForm::Body`]. Generics: `B` module, `R` borrows.
#[doc(hidden)]
#[diagnostic::on_unimplemented(
    message = "pipeline not ready: Descriptor::Status = `FilterError<7>` (emit `{Self}`)",
    label = "fix Descriptor::Status",
    note = "the module must hold the scope event of a declared `.emit` under `Mut`, and that event's state must hold an `EventBuf` (`DeferState`); FilterError<7> — docs/errors.md"
)]
pub trait AsDrain<B, R> {
    /// See [`Drain::drain`].
    fn drain<M: ScopeHost, F: FnMut(&mut R, EmitMask)>(beans: &mut R, run: &mut F);
}

// Generics: `B` module, `R` borrows, `T` idle body.
impl<B, R, T: IdleEmit> AsDrain<B, R> for T {
    fn drain<M: ScopeHost, F: FnMut(&mut R, EmitMask)>(_beans: &mut R, _run: &mut F) {}
}

// Generics: `B` module, `R` borrows, `A` left tree, `C` right tree, `K` join kind.
impl<B, R, A, C, K> AsDrain<B, R> for PairBody<A, C, K>
where
    A: Drain<B, R>,
    C: Drain<B, R>,
{
    fn drain<M: ScopeHost, F: FnMut(&mut R, EmitMask)>(beans: &mut R, run: &mut F) {
        A::drain::<M, F>(beans, run);
        C::drain::<M, F>(beans, run);
    }
}

// A negated tree declares nothing. Generics: `B` module, `R` borrows, `A` child.
impl<B, R, A> AsDrain<B, R> for Skip<A> {
    fn drain<M: ScopeHost, F: FnMut(&mut R, EmitMask)>(_beans: &mut R, _run: &mut F) {}
}

// Generics: `B` module, `R` borrows, `S` scope event, `I` inner path.
impl<B, R, S, I> AsDrain<B, R> for Here<S, I>
where
    S: EmitBit,
    On<S, I>: Scope<B, R>,
{
    fn drain<M: ScopeHost, F: FnMut(&mut R, EmitMask)>(beans: &mut R, run: &mut F) {
        if const { M::SCOPE.same(EmitMask::from_bit(<S as EmitIx>::BIT)) } {
            let pending = <On<S, I>>::buf(beans, |buf| buf.len());
            for index in 0..pending {
                if let Some(path) = <On<S, I>>::buf(beans, |buf| buf.path_at(index)) {
                    run(beans, path);
                }
            }
            if pending != 0 {
                <On<S, I>>::buf(beans, EventBuf::clear);
            }
        }
    }
}

// Generics: `B` module, `R` borrows, `T` emit tree ([`NodeForm`]).
impl<B, R, T> Drain<B, R> for T
where
    T: NodeForm,
    T::Body: AsDrain<B, R>,
{
    fn drain<M: ScopeHost, F: FnMut(&mut R, EmitMask)>(beans: &mut R, run: &mut F) {
        <T::Body as AsDrain<B, R>>::drain::<M, F>(beans, run);
    }
}

/// Events deferred into one scope event, in the order they were deferred.
///
/// An event that can take deferred events keeps this in its
/// [`BeanInfo::State`](crate::BeanInfo::State): the state is `EventBuf`, or a
/// struct that holds one and implements [`DeferState`]. The emit of that
/// event runs the entries, oldest first. The storage keeps its capacity:
/// only a `defer` can allocate.
#[derive(Default)]
pub struct EventBuf {
    paths: Vec<EmitMask>,
}

impl EventBuf {
    /// An empty buffer.
    #[must_use]
    pub const fn new() -> Self {
        Self { paths: Vec::new() }
    }

    /// Events waiting now.
    #[must_use]
    #[inline]
    pub const fn len(&self) -> usize {
        self.paths.len()
    }

    /// Whether no event waits.
    #[must_use]
    #[inline]
    pub const fn is_empty(&self) -> bool {
        self.paths.is_empty()
    }

    #[inline]
    pub(crate) fn push(&mut self, path: EmitMask) {
        self.paths.push(path);
    }

    /// Path of entry `index`, oldest first.
    #[inline]
    pub(crate) fn path_at(&self, index: usize) -> Option<EmitMask> {
        self.paths.get(index).copied()
    }

    /// Drops every entry and keeps the allocation.
    #[inline]
    pub(crate) fn clear(&mut self) {
        self.paths.clear();
    }
}

/// The state of an event that can take deferred events.
///
/// The event's [`BeanInfo::State`](crate::BeanInfo::State) implements this,
/// so `Run::defer` and the emit of that event reach its buffer.
pub trait DeferState {
    /// The buffer of deferred events.
    fn deferred(&mut self) -> &mut EventBuf;
}

impl DeferState for EventBuf {
    #[inline]
    fn deferred(&mut self) -> &mut EventBuf {
        self
    }
}
