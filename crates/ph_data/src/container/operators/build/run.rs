//! A module runs the pipeline its `setup` builds: [`Run`].
//!
//! A module has one pipeline, so its instance has one layout.
//!
//! What a pipeline gives the library: its descriptor, and its systems
//! under a key.
//!
//! A pipeline runs only through its module ([`Run`](crate::Run)): the one
//! that `Setup::setup` builds. The calls take a [`Key`] that only the
//! library makes, so a pipeline built outside `setup` cannot be run.
//!
//! Runs the map handlers kept by the emit const, then the deferred events.
//!
//! [`Drive`] asks each map `F::Against::<M>::MATCHES` for the event passed to
//! [`Run::emit`](crate::Run::emit). A miss is deleted, a hit is a direct call
//! (PERF-1, `docs/performance.md`). Then the buffer of the event runs, in
//! defer order: each entry is one walk ([`Queued`]) whose only run-time check
//! is the entry's path against the map's filter.

use crate::container::data::info::DataInfo;
use crate::container::data::instance::lend::Borrows;
use crate::container::data::instance::owned::{Owned, Stored};
use crate::container::data::state::StateValue;
use crate::container::operators::build::built::{Built, Setup};
use crate::container::operators::build::info::ModuleDesc;
use crate::container::operators::build::life::{End, Make};
use crate::container::operators::destroy::Ending;
use crate::container::operators::filter::ast::shape::NestOk;
use crate::container::operators::filter::event::deferred::{DeferInto, Drain, Queued};
use crate::container::operators::filter::event::mask::{Collect, HostedBy};
use crate::container::operators::filter::event::walk::{ConstEmit, Pass, ScopeHost};
use crate::container::operators::init::step::{ErrorCode, InitSys};
use crate::container::operators::map::entries::Makes;
use crate::container::operators::map::info::{MapsDesc, Steps, SysDesc};
use crate::container::operators::map::list::Hand;
use crate::container::operators::pipeline::{Context, Pipe};
use crate::container::operators::resources::args::ClaimShape;
use crate::container::operators::resources::read::Sees;

/// Runs module `Self`: makes an instance, emits into it, reads its state.
///
/// Each call runs the pipeline of `Self::setup`; it is the only pipeline
/// of the module. The caller lends the injects to every call.
pub trait Run: Setup + Default + Stored
where
    Self::Injects: ClaimShape,
{
    /// Makes an instance: the provided states, the module's init system
    /// once, then the init systems of the children.
    ///
    /// # Errors
    /// The code of the init function that failed, of the module or of one
    /// of its children. What was made before it is destroyed first, as the
    /// blocks of `Destroy` say.
    fn init(
        injects: <Self::Injects as ClaimShape>::Lent<'_>,
    ) -> Result<Owned<Self::State, Self::States>, ErrorCode>;
    /// Runs the systems whose filters match `N` over `instance`.
    /// Generics: `N` emit tree ([`Collect`]).
    fn emit<N: Collect + ScopeHost + HostedBy<Self>>(
        event: N,
        instance: &mut Owned<Self::State, Self::States>,
        injects: <Self::Injects as ClaimShape>::Lent<'_>,
    );
    /// Stores `N` on its scope in `instance`; the next emit of that scope
    /// runs it. Generics: `N` deferred event.
    fn defer<N: Collect + NestOk + HostedBy<Self> + DeferInto<Self>>(
        event: N,
        instance: &mut Owned<Self::State, Self::States>,
    );
    /// Destroys `instance`: runs the blocks of `Destroy` of the pipeline
    /// in the order written, where a `.forward` destroys the child it
    /// names, then the destroy system of the module over its state, when
    /// `.release_state` stored one. A child that no block names is not
    /// destroyed. The compiler does not see a dropped
    /// instance that was not destroyed.
    fn destroy(
        instance: Owned<Self::State, Self::States>,
        injects: <Self::Injects as ClaimShape>::Lent<'_>,
    );
    /// The value of the module state, read the way the state says
    /// ([`StateValue`]): `Persist<T>` gives `&T`, `Virtual<T>` gives `T`,
    /// computed by the init function over its claim.
    fn value<'i>(
        instance: &'i mut Owned<Self::State, Self::States>,
        injects: <Self::Injects as ClaimShape>::Lent<'_>,
    ) -> <Self::State as StateValue>::Read<'i>;
}

// Generics: `M` module.
impl<M> Run for M
where
    M: Setup + Default + Stored,
    M::Injects: ClaimShape,
{
    fn init(
        injects: <M::Injects as ClaimShape>::Lent<'_>,
    ) -> Result<Owned<M::State, M::States>, ErrorCode> {
        let tick = M::default().setup();
        let (state, provides) = Update::drive(&tick, Key::KEY).boot(injects)?;
        Ok(Owned::new(state, provides))
    }

    fn emit<N: Collect + ScopeHost + HostedBy<M>>(
        event: N,
        instance: &mut Owned<M::State, M::States>,
        injects: <M::Injects as ClaimShape>::Lent<'_>,
    ) {
        let _ = event;
        let tick = M::default().setup();
        let walk = ConstEmit::<N>::new();
        Update::drive(&tick, Key::KEY).pass(&mut instance.provides, injects, walk);
    }

    fn defer<N: Collect + NestOk + HostedBy<M> + DeferInto<M>>(
        event: N,
        instance: &mut Owned<M::State, M::States>,
    ) {
        let _ = event;
        let tick = M::default().setup();
        Update::drive(&tick, Key::KEY).defer::<N>(&mut instance.provides);
    }

    fn destroy(
        mut instance: Owned<M::State, M::States>,
        injects: <M::Injects as ClaimShape>::Lent<'_>,
    ) {
        let tick = M::default().setup();
        let Owned { state, provides } = &mut instance;
        Update::drive(&tick, Key::KEY).destroy(state, provides, injects);
    }

    fn value<'i>(
        instance: &'i mut Owned<M::State, M::States>,
        injects: <M::Injects as ClaimShape>::Lent<'_>,
    ) -> <M::State as StateValue>::Read<'i> {
        let tick = M::default().setup();
        Update::drive(&tick, Key::KEY).value(&instance.state, &mut instance.provides, injects)
    }
}

/// The right to run a pipeline. Only the library makes one, so only the
/// library runs a pipeline: through the module whose `setup` built it.
#[doc(hidden)]
#[derive(Clone, Copy)]
pub struct Key {
    _sealed: (),
}

impl Key {
    /// The key the library runs pipelines with.
    pub(crate) const KEY: Self = Self { _sealed: () };
}

/// A pipeline of module `M`: the descriptor of what it does, and, under
/// the library's [`Key`], the systems it runs (`Drive`).
///
/// The pipeline holds only systems. The instance holds the state and the
/// provided states. Injects are not owned by
/// the module: the caller passes them to every call.
/// Generics: `M` module ([`DataInfo`]).
pub trait Update<M: DataInfo>: Sized
where
    M::Injects: ClaimShape,
{
    /// What the pipeline does. See [`Update::DESC`](crate::Update::DESC).
    const DESC: ModuleDesc;
    /// The systems of the pipeline.
    #[doc(hidden)]
    type Drive: Drive<M>
    where
        M: Stored;
    /// Lends the systems to the library, which alone holds a [`Key`].
    #[doc(hidden)]
    fn drive(&self, key: Key) -> &Self::Drive
    where
        M: Stored;
}

// Generics: `C` context, `M` module.
// `C::Data = M`: a pipeline built for one data is not a tick of another.
impl<C, M> Update<M> for Built<C>
where
    C: Context<Data = M>,
    C::Tick: Drive<M>,
    M: Stored,
    M::Injects: ClaimShape,
{
    const DESC: ModuleDesc = <C::Tick as Drive<M>>::DESC;
    type Drive = C::Tick;

    fn drive(&self, _key: Key) -> &C::Tick {
        self.tick()
    }
}

/// The systems of module `B`, run over the parts of one instance at a time.
///
/// The library reaches it only through [`Update`](crate::Update) with its
/// key: a module runs the pipeline its `setup` built. Generics: `B` module.
#[doc(hidden)]
pub trait Drive<B>
where
    B: Stored<Injects: ClaimShape>,
{
    /// What this pipeline does, for [`Update::DESC`](crate::Update::DESC).
    const DESC: ModuleDesc;

    /// Makes the parts of one instance: the provided states, the module
    /// state from the init system once, then the children.
    ///
    /// # Errors
    /// The code of the init function that failed, of the module or of a
    /// child. What was made before it is destroyed: the children the
    /// blocks of `Destroy` name, then the state of the module.
    fn boot(
        &self,
        injects: <B::Injects as ClaimShape>::Lent<'_>,
    ) -> Result<(B::State, B::States), ErrorCode>;

    /// Runs walk `W` over the provided `states` of one instance: the maps
    /// the walk keeps, then, after a direct emit, the maps of the events
    /// deferred into its scope (run-time bits). Each map borrows from
    /// `states` and `injects`.
    ///
    /// Generics: `W` walk ([`Pass`]).
    fn pass<W: Pass>(
        &self,
        states: &mut B::States,
        injects: <B::Injects as ClaimShape>::Lent<'_>,
        walk: W,
    );

    /// Runs the blocks of `Destroy` in the order written: a `.forward`
    /// there destroys its child. Then runs the destroy system over the
    /// module state and `states`.
    fn destroy(
        &self,
        state: &mut B::State,
        states: &mut B::States,
        injects: <B::Injects as ClaimShape>::Lent<'_>,
    );

    /// Reads the module state the way it says ([`StateValue`]): a kept one
    /// is lent, a computed one runs the init system over `states`.
    fn value<'i>(
        &self,
        state: &'i B::State,
        states: &mut B::States,
        injects: <B::Injects as ClaimShape>::Lent<'_>,
    ) -> <B::State as StateValue>::Read<'i>;

    /// Queues `M` in the provided `states`. The pipeline's `.emit` must
    /// declare it (`FilterError<6>`).
    fn defer<M>(&self, states: &mut B::States)
    where
        M: Collect + NestOk + DeferInto<B>;
}

// The init slot and the map list are read through their descriptors.
// Generics: `B` module, `I` init slot, `L` map list.
impl<B, I, L> Drive<B> for Pipe<I, L>
where
    B: Stored<Injects: ClaimShape> + for<'s, 'x> Borrows<'s, 'x>,
    I: SysDesc<Data = B> + for<'s, 'x> Ending<<B as Borrows<'s, 'x>>::Full, B::State>,
    I::Handler: InitSys<B, I::Claim>,
    I::Claim: for<'s, 'x> Sees<B, <B as Borrows<'s, 'x>>::Full>,
    L: MapsDesc<Entries: Steps>,
    L::Emit: Collect + for<'s, 'x> Drain<B, <B as Borrows<'s, 'x>>::Full>,
    L::Entries: for<'s, 'x> Hand<<B as Borrows<'s, 'x>>::Full>,
    L::Entries: for<'s, 'x> Makes<<B as Borrows<'s, 'x>>::Full>,
{
    const DESC: ModuleDesc = <L::Entries>::DESC.declaring(<L::Emit>::MASK);

    // The provided states start at their defaults. The module's init
    // function runs first: a child is made over a parent that exists. Each
    // forwarded child then runs its own init system once, in the order the
    // `.forward` steps first name them. A failure destroys the children
    // made so far, as the blocks of `Destroy` say, then the state of the
    // module, and returns the code.
    fn boot(
        &self,
        injects: <B::Injects as ClaimShape>::Lent<'_>,
    ) -> Result<(B::State, B::States), ErrorCode> {
        let mut states: B::States = Default::default();
        let state = {
            let mut full = B::full(&mut states, injects);
            let mut state = B::State::new_value(|| self.init.sys_handler().make(&mut full))?;
            if let Err(code) = Make::all(self.list.maps_entries(), &mut full) {
                // The children are rolled back (`Undo`, a cold path); the
                // module follows them.
                self.init.end(&mut state, &mut full);
                return Err(code);
            }
            state
        };
        Ok((state, states))
    }

    fn pass<W: Pass>(
        &self,
        states: &mut B::States,
        injects: <B::Injects as ClaimShape>::Lent<'_>,
        walk: W,
    ) {
        let mut full = B::full(states, injects);
        self.list.maps_entries().hand(walk, &mut full, &mut ());
        // The descriptor answers at build time: with no declared event to
        // defer into the emit, no buffer is read.
        if const { W::DRAINS && Self::DESC.reads_queue::<W::Emit>() } {
            <L::Emit>::drain::<W::Emit, _>(&mut full, &mut |full, path| {
                self.list
                    .maps_entries()
                    .hand(Queued::<W::Emit>::new(path), full, &mut ());
            });
        }
    }

    fn destroy(
        &self,
        state: &mut B::State,
        states: &mut B::States,
        injects: <B::Injects as ClaimShape>::Lent<'_>,
    ) {
        // The blocks of `Destroy` first, then the module: a child is
        // destroyed over a parent that still exists.
        let mut full = B::full(states, injects);
        End::all(self.list.maps_entries(), &mut full);
        self.init.end(state, &mut full);
    }

    fn value<'i>(
        &self,
        state: &'i B::State,
        states: &mut B::States,
        injects: <B::Injects as ClaimShape>::Lent<'_>,
    ) -> <B::State as StateValue>::Read<'i> {
        // Only a computed state calls this, and it takes no init function
        // that can fail (`StateValue::TryInit`): the code never arrives.
        state.get_value(
            || match self.init.sys_handler().make(&mut B::full(states, injects)) {
                Ok(value) => value,
                Err(ErrorCode(code)) => unreachable!("a computed state failed with code {code}"),
            },
        )
    }

    fn defer<M>(&self, states: &mut B::States)
    where
        M: Collect + NestOk + DeferInto<B>,
    {
        let _ = self;
        const {
            assert!(
                Self::DESC.declares::<M>(),
                "pipeline not ready: Descriptor::Status = `FilterError<6>`: a deferred event \
                 must be declared by `.emit` of this pipeline; FilterError<6> — docs/errors.md"
            );
        }
        M::defer_into(states, M::MASK);
    }
}
