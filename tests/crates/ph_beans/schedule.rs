//! Filters, maps, and emit selection.

#![forbid(unsafe_code)]
#![allow(missing_docs)]

use ph_beans::{
    Bit, Destroy, EventBuf, EventInfo, EventReg, Info, Marker, Mut, On, Persist, Query, Run, Setup,
    Slot, SlotOf, StateValueMut, Tick, Virtual,
};
use ph_derive::{Module, Property};

mod props;

use props::{Count, Flag};

/// Registry of the emit bits used here.
struct Events;

/// What the systems under test leave for the test to read: a count or a
/// step. The test owns its slot and lends it to `init` and `emit`.
#[derive(Default, Module)]
#[config(state = Persist<Count>)]
struct Tally;

/// Provides the event `Update`. `K` picks the pipeline: one `const` per
/// pipeline below, each with its `Setup`.
#[derive(Default, Module)]
#[provide(Update::MUT)]
#[inject(Tally::MUT)]
struct Sched<const K: u8>;

impl<const K: u8> EventReg for Sched<K> {
    type Reg = Events;
}

// An event is a bean: the derive declares it. An event has no macro of its
// own, so `EventInfo` and the owner of its bit (`SlotOf`) are written by
// hand, here and for every event below.

/// `Update` takes deferred events: its state holds the buffer.
#[derive(Default, Module)]
#[config(state = Persist<EventBuf>)]
struct Update;

impl EventInfo for Update {
    type Parents = ();
    type Reg = Events;
    type Slot = Bit<0>;
}

impl SlotOf<Events> for Bit<0> {
    type Owner = Update;
}

#[derive(Module)]
struct Graphics;

impl EventInfo for Graphics {
    type Parents = Update;
    type Reg = Events;
    type Slot = Bit<1>;
}

impl SlotOf<Events> for Bit<1> {
    type Owner = Graphics;
}

#[derive(Module)]
struct Main;

impl EventInfo for Main {
    type Parents = Update;
    type Reg = Events;
    type Slot = Bit<2>;
}

impl SlotOf<Events> for Bit<2> {
    type Owner = Main;
}

#[derive(Module)]
struct Sub;

impl EventInfo for Sub {
    type Parents = Main;
    type Reg = Events;
    type Slot = Bit<3>;
}

impl SlotOf<Events> for Bit<3> {
    type Owner = Sub;
}

/// The property of `Keys`: how often it was written. Its writes are
/// counted, so a filter can scan them with `Keys::MUT`.
#[derive(Default, Property)]
#[primitive(tracked = true)]
struct Presses(u8);

#[derive(Default, Module)]
#[config(state = Persist<Presses>)]
struct Keys;

/// What `bump_main` adds.
const RAN: u8 = 10;
/// What `bump_graphics` adds.
const GRAPHICS_RAN: u8 = 1;

fn bump_graphics(hits: &mut Count) {
    hits.0 += GRAPHICS_RAN;
}

fn bump_main(hits: &mut Count) {
    hits.0 += RAN;
}

/// A new tally: nothing ran yet.
fn tally() -> Slot<Tally> {
    Slot::new(Tally, Persist::new(Count(0)))
}

/// Gives what ran since the last call and starts again from zero.
fn ran(tally: &mut Slot<Tally>) -> u8 {
    core::mem::take(&mut tally.state.value_mut().0)
}

/// Checks that the maps before this one ran, in order, and counts this one.
fn expect_next(step: &mut Count, expect: u8) {
    assert_eq!(step.0, expect);
    step.0 = expect + 1;
}

fn map_0(step: &mut Count) {
    expect_next(step, 0);
}
fn map_1(step: &mut Count) {
    expect_next(step, 1);
}
fn map_2(step: &mut Count) {
    expect_next(step, 2);
}
fn map_3(step: &mut Count) {
    expect_next(step, 3);
}
fn map_4(step: &mut Count) {
    expect_next(step, 4);
}
fn map_5(step: &mut Count) {
    expect_next(step, 5);
}
fn map_6(step: &mut Count) {
    expect_next(step, 6);
}
fn map_7(step: &mut Count) {
    expect_next(step, 7);
}
fn map_8(step: &mut Count) {
    expect_next(step, 8);
}
fn map_9(step: &mut Count) {
    expect_next(step, 9);
}
fn map_10(step: &mut Count) {
    expect_next(step, 10);
}
fn map_11(step: &mut Count) {
    expect_next(step, 11);
}
fn map_12(step: &mut Count) {
    expect_next(step, 12);
}
fn map_13(step: &mut Count) {
    expect_next(step, 13);
}
fn map_14(step: &mut Count) {
    expect_next(step, 14);
}
fn map_15(step: &mut Count) {
    expect_next(step, 15);
}

/// The pipeline of `emitted_branch_runs_and_the_other_is_skipped` and
/// `a_deferred_event_runs_on_the_next_emit`.
const BRANCH: u8 = 1;

impl Setup for Sched<BRANCH> {
    fn setup(self) -> impl Tick<Self> {
        Self::query()
            .inject_resources(*Tally::MUT)
            .filter(Update::ON[Graphics::ON])
            .map(bump_graphics)
            .filter(Update::ON[Main::ON])
            .map(bump_main)
            .emit(Update::ON[Main::ON])
            .build()
    }
}

#[test]
fn emitted_branch_runs_and_the_other_is_skipped() {
    let mut tally = tally();
    let mut instance = Sched::<BRANCH>::init(&mut tally).expect("init succeeds");
    Sched::<BRANCH>::emit(Update::ON[Main::ON], &mut instance, &mut tally);
    assert_eq!(ran(&mut tally), RAN);
    Sched::<BRANCH>::emit(Update::ON[Graphics::ON], &mut instance, &mut tally);
    assert_eq!(ran(&mut tally), GRAPHICS_RAN);
}

/// The pipeline of `nine_maps_run_across_two_groups`.
const NINE_MAPS: u8 = 2;

impl Setup for Sched<NINE_MAPS> {
    fn setup(self) -> impl Tick<Self> {
        Self::query()
            .inject_resources(*Tally::MUT)
            .map(map_0)
            .map(map_1)
            .map(map_2)
            .map(map_3)
            .map(map_4)
            .map(map_5)
            .map(map_6)
            .map(map_7)
            .map(map_8)
            .build()
    }
}

#[test]
fn nine_maps_run_across_two_groups() {
    let mut tally = tally();
    let mut instance = Sched::<NINE_MAPS>::init(&mut tally).expect("init succeeds");
    Sched::<NINE_MAPS>::emit((), &mut instance, &mut tally);
    assert_eq!(tally.state.0, 9);
}

/// The pipeline of `sixteen_maps_fit_in_the_list`.
const SIXTEEN_MAPS: u8 = 3;

impl Setup for Sched<SIXTEEN_MAPS> {
    fn setup(self) -> impl Tick<Self> {
        Self::query()
            .inject_resources(*Tally::MUT)
            .map(map_0)
            .map(map_1)
            .map(map_2)
            .map(map_3)
            .map(map_4)
            .map(map_5)
            .map(map_6)
            .map(map_7)
            .map(map_8)
            .map(map_9)
            .map(map_10)
            .map(map_11)
            .map(map_12)
            .map(map_13)
            .map(map_14)
            .map(map_15)
            .build()
    }
}

#[test]
fn sixteen_maps_fit_in_the_list() {
    let mut tally = tally();
    let mut instance = Sched::<SIXTEEN_MAPS>::init(&mut tally).expect("init succeeds");
    Sched::<SIXTEEN_MAPS>::emit((), &mut instance, &mut tally);
    assert_eq!(
        tally.state.0,
        u8::try_from(ph_beans::MAX_MAP_SYSTEMS).expect("a small count")
    );
}

#[test]
fn a_deferred_event_runs_on_the_next_emit() {
    let mut tally = tally();
    let mut instance = Sched::<BRANCH>::init(&mut tally).expect("init succeeds");
    Sched::<BRANCH>::defer(Update::ON[Main::ON], &mut instance);
    assert_eq!(tally.state.0, 0);
    Sched::<BRANCH>::emit(Graphics::ON, &mut instance, &mut tally);
    assert_eq!(tally.state.0, 0);
    Sched::<BRANCH>::emit(Update::ON, &mut instance, &mut tally);
    assert_eq!(tally.state.0, RAN);
}

/// The pipeline of
/// `a_deferred_event_runs_after_the_direct_maps_and_each_map_runs_once`.
const AFTER_DIRECT: u8 = 4;

impl Setup for Sched<AFTER_DIRECT> {
    fn setup(self) -> impl Tick<Self> {
        Self::query()
            .inject_resources(*Tally::MUT)
            .filter(Update::ON)
            .map(bump_graphics)
            .filter(Update::ON[Main::ON])
            .map(bump_main)
            .emit(Update::ON[Main::ON])
            .build()
    }
}

#[test]
fn a_deferred_event_runs_after_the_direct_maps_and_each_map_runs_once() {
    let mut tally = tally();
    let mut instance = Sched::<AFTER_DIRECT>::init(&mut tally).expect("init succeeds");
    Sched::<AFTER_DIRECT>::defer(Update::ON[Main::ON], &mut instance);
    Sched::<AFTER_DIRECT>::emit(Update::ON, &mut instance, &mut tally);
    assert_eq!(ran(&mut tally), GRAPHICS_RAN + RAN);
    Sched::<AFTER_DIRECT>::emit(Update::ON, &mut instance, &mut tally);
    assert_eq!(ran(&mut tally), GRAPHICS_RAN);
}

/// The pipeline of `deferred_events_run_in_defer_order`.
const DEFER_ORDER: u8 = 5;

impl Setup for Sched<DEFER_ORDER> {
    fn setup(self) -> impl Tick<Self> {
        Self::query()
            .inject_resources(*Tally::MUT)
            .filter(Update::ON[Main::ON])
            .map(map_1)
            .filter(Update::ON[Graphics::ON])
            .map(map_0)
            .emit(Update::ON[Main::ON])
            .emit(Update::ON[Graphics::ON])
            .build()
    }
}

// The queue keeps the order of the `defer` calls. The pipeline lists `Main`
// first; `Graphics` was deferred first, so it runs first.
#[test]
fn deferred_events_run_in_defer_order() {
    let mut tally = tally();
    let mut instance = Sched::<DEFER_ORDER>::init(&mut tally).expect("init succeeds");
    Sched::<DEFER_ORDER>::defer(Update::ON[Graphics::ON], &mut instance);
    Sched::<DEFER_ORDER>::defer(Update::ON[Main::ON], &mut instance);
    Sched::<DEFER_ORDER>::emit(Update::ON, &mut instance, &mut tally);
    assert_eq!(tally.state.0, 2);
}

/// The pipeline of `a_deferred_path_runs_the_maps_of_its_parents`.
const PARENT_PATH: u8 = 6;

impl Setup for Sched<PARENT_PATH> {
    fn setup(self) -> impl Tick<Self> {
        Self::query()
            .inject_resources(*Tally::MUT)
            .filter(Update::ON[Main::ON])
            .map(bump_main)
            .filter(Update::ON[Main::ON[Sub::ON]])
            .map(bump_main)
            .filter(Update::ON[Graphics::ON])
            .map(bump_graphics)
            .emit(Update::ON[Main::ON[Sub::ON]])
            .build()
    }
}

// A deferred child path runs inside its parents: `Update[Main[Sub]]` runs the
// maps of `Main` and of `Sub`. `Graphics` was not deferred and is skipped.
#[test]
fn a_deferred_path_runs_the_maps_of_its_parents() {
    let mut tally = tally();
    let mut instance = Sched::<PARENT_PATH>::init(&mut tally).expect("init succeeds");
    Sched::<PARENT_PATH>::defer(Update::ON[Main::ON[Sub::ON]], &mut instance);
    Sched::<PARENT_PATH>::emit(Update::ON, &mut instance, &mut tally);
    assert_eq!(tally.state.0, 2 * RAN);
}

/// The pipeline of `a_deferred_event_waits_for_its_own_scope`.
const OWN_SCOPE: u8 = 7;

impl Setup for Sched<OWN_SCOPE> {
    fn setup(self) -> impl Tick<Self> {
        Self::query()
            .inject_resources(*Tally::MUT)
            .filter(Update::ON[Main::ON])
            .map(bump_main)
            .filter(Hi::ON)
            .map(bump_graphics)
            .emit(Update::ON[Main::ON])
            .build()
    }
}

// An event deferred into `Update` waits while another root is emitted.
#[test]
fn a_deferred_event_waits_for_its_own_scope() {
    let mut tally = tally();
    let mut instance = Sched::<OWN_SCOPE>::init(&mut tally).expect("init succeeds");
    Sched::<OWN_SCOPE>::defer(Update::ON[Main::ON], &mut instance);
    Sched::<OWN_SCOPE>::emit(Hi::ON, &mut instance, &mut tally);
    assert_eq!(tally.state.0, GRAPHICS_RAN);
    Sched::<OWN_SCOPE>::emit(Update::ON, &mut instance, &mut tally);
    assert_eq!(tally.state.0, GRAPHICS_RAN + RAN);
}

/// The pipeline of `deferring_one_event_twice_runs_it_twice` and the
/// descriptor tests: it declares `Update[Main]`.
const WITH_EMIT: u8 = 8;

impl Setup for Sched<WITH_EMIT> {
    fn setup(self) -> impl Tick<Self> {
        Self::query()
            .inject_resources(*Tally::MUT)
            .filter(Update::ON[Main::ON])
            .map(bump_main)
            .emit(Update::ON[Main::ON])
            .build()
    }
}

/// The pipeline of `a_descriptor_says_what_the_pipeline_declares` without
/// the emit.
const WITHOUT_EMIT: u8 = 9;

impl Setup for Sched<WITHOUT_EMIT> {
    fn setup(self) -> impl Tick<Self> {
        Self::query()
            .inject_resources(*Tally::MUT)
            .filter(Update::ON[Main::ON])
            .map(bump_main)
            .build()
    }
}

// The descriptor says what `.emit` declares and which emit reads a queue.
#[test]
fn a_descriptor_says_what_the_pipeline_declares() {
    let desc = Info::<Sched<WITH_EMIT>>::DESC;
    assert!(desc.declares::<On<Update, On<Main, ()>>>());
    assert!(!desc.declares::<On<Update, On<Graphics, ()>>>());
    assert!(desc.reads_queue::<On<Update, ()>>());
    // An emit of the declared path itself has nothing left to defer into it.
    assert!(!desc.reads_queue::<On<Update, On<Main, ()>>>());

    // The steps are part of the same constant.
    assert_eq!(desc.systems(), 1);
    assert!(desc.listens_to::<On<Update, On<Main, ()>>>());

    let desc = Info::<Sched<WITHOUT_EMIT>>::DESC;
    assert!(!desc.declares::<On<Update, On<Main, ()>>>());
    assert!(!desc.reads_queue::<On<Update, ()>>());
}

/// The descriptor of `Sched<WITH_EMIT>`, named as a bean.
type SchedInfo = Info<Sched<WITH_EMIT>>;
/// The descriptor of `Seer`, named as a bean.
type SeerInfo = Info<Seer>;

/// What the init system of `Seer` read from the two descriptors.
#[derive(Property)]
struct SeenBoth([bool; 2]);

/// What the init system of `Reader` read from the descriptor.
#[derive(Property)]
struct SeenOne(bool);

/// Holds the descriptor of `Sched` and its own. Its state is what its init
/// system read from them.
#[derive(Default, Module)]
#[config(state = Persist<SeenBoth>)]
#[provide(SchedInfo::T, SeerInfo::T)]
struct Seer;

/// Whether the pipeline of `Sched`, then of `Seer`, declares `Update[Main]`.
fn sees(args: (&SchedInfo, &SeerInfo)) -> SeenBoth {
    let (sched, own) = args;
    SeenBoth([
        sched.desc().declares::<On<Update, On<Main, ()>>>(),
        own.desc().declares::<On<Update, On<Main, ()>>>(),
    ])
}

impl Setup for Seer {
    fn setup(self) -> impl Tick<Self> {
        Seer::query()
            .inject_resources(SchedInfo::T & SeerInfo::T)
            .init_state(sees)
            .build()
    }
}

// The descriptor of a bean is a bean: a system claims it with `Info::<M>::T`.
// A module takes the descriptor of another module and its own.
#[test]
fn a_system_reads_the_descriptor_of_a_bean_and_its_own() {
    let mut instance = Seer::init(()).expect("init succeeds");
    assert_eq!(Seer::value(&mut instance, ()).0, [true, false]);
}

/// Injects the descriptor of `Sched`: its caller lends it. Its state is
/// what its init system read from it.
#[derive(Default, Module)]
#[config(state = Persist<SeenOne>)]
#[inject(SchedInfo::T)]
struct Reader;

/// Whether the pipeline of `Sched` declares `Update[Main]`.
fn reads(sched: &SchedInfo) -> SeenOne {
    SeenOne(sched.desc().declares::<On<Update, On<Main, ()>>>())
}

impl Setup for Reader {
    fn setup(self) -> impl Tick<Self> {
        Reader::query()
            .inject_resources(SchedInfo::T)
            .init_state(reads)
            .build()
    }
}

// A descriptor is injected like any bean: the caller lends its slot.
#[test]
fn a_descriptor_is_injected_from_the_caller() {
    let lent = Slot::<SchedInfo>::default();
    let mut instance = Reader::init(&lent).expect("init succeeds");
    assert!(Reader::value(&mut instance, &lent).0);
}

/// Provides `Leaf`, a bean with its own pipeline, and the event `Update`.
/// It lends `Leaf` the tally it injects. `K` picks the pipeline: one `const`
/// per pipeline below, each with its `Setup`.
#[derive(Default, Module)]
#[provide(Leaf::MUT, Update::MUT)]
#[inject(Tally::MUT)]
struct Host<const K: u8>;

#[derive(Default, Module)]
#[inject(Tally::MUT)]
struct Leaf;

impl<const K: u8> EventReg for Host<K> {
    type Reg = Events;
}

impl EventReg for Leaf {
    type Reg = Events;
}

impl Setup for Leaf {
    fn setup(self) -> impl Tick<Self> {
        Leaf::query()
            .inject_resources(*Tally::MUT)
            .filter(Update::ON[Main::ON])
            .map(bump_main)
            .build()
    }
}

/// The pipeline of `a_descriptor_reports_the_steps_of_the_pipeline`: two
/// `.forward` steps to one child.
const TWO_FORWARDS: u8 = 1;

impl Setup for Host<TWO_FORWARDS> {
    fn setup(self) -> impl Tick<Self> {
        Self::query()
            .filter(Update::ON)
            .forward(Leaf::MUT)
            .filter(Graphics::ON)
            .forward(Leaf::MUT)
            .build()
    }
}

// The built pipeline reports its steps: the descriptor holds what `.map`
// and `.forward` stored, and the events their filters name.
#[test]
fn a_descriptor_reports_the_steps_of_the_pipeline() {
    // The descriptor is a constant: it is asked at build time, and the bean
    // that carries it stores nothing.
    const { assert!(Info::<Sched<WITH_EMIT>>::DESC.systems() == 1) };
    const { assert!(Info::<Host<TWO_FORWARDS>>::DESC.children() == 1) };
    assert_eq!(size_of::<Info<Sched<WITH_EMIT>>>(), 0);

    let sched = Info::<Sched<WITH_EMIT>>::default().desc();
    assert_eq!(
        [sched.systems(), sched.forwards(), sched.children()],
        [1, 0, 0]
    );
    assert!(sched.listens_to::<On<Update, On<Main, ()>>>());
    assert!(!sched.listens_to::<On<Graphics, ()>>());

    // Two `.forward` steps name one child: it is made once.
    let host = Info::<Host<TWO_FORWARDS>>::default().desc();
    assert_eq!(
        [host.systems(), host.forwards(), host.children()],
        [0, 2, 1]
    );
    assert!(host.listens_to::<On<Update, ()>>());
    assert!(host.listens_to::<On<Graphics, ()>>());
    assert!(!host.listens_to::<On<Update, On<Main, ()>>>());
}

/// The pipeline of `a_forward_passes_the_emitted_event_to_the_child`.
const FORWARD: u8 = 2;

impl Setup for Host<FORWARD> {
    fn setup(self) -> impl Tick<Self> {
        Self::query().filter(Update::ON).forward(Leaf::MUT).build()
    }
}

// `Host` sends what it gets under `Update` on to `Leaf`. `Leaf` listens to
// `Update[Main]`: its own filter decides, for the same event.
#[test]
fn a_forward_passes_the_emitted_event_to_the_child() {
    let mut tally = tally();
    let mut instance = Host::<FORWARD>::init(&mut tally).expect("init succeeds");
    Host::<FORWARD>::emit(Update::ON[Main::ON], &mut instance, &mut tally);
    assert_eq!(tally.state.0, RAN);
    // The child gets the event and has no system under it.
    Host::<FORWARD>::emit(Update::ON[Graphics::ON], &mut instance, &mut tally);
    assert_eq!(tally.state.0, RAN);
    // The forward is under `Update`: another root does not reach the child.
    Host::<FORWARD>::emit(Graphics::ON, &mut instance, &mut tally);
    assert_eq!(tally.state.0, RAN);
}

/// The pipeline of `a_deferred_event_is_forwarded_to_the_child`.
const FORWARD_DEFERRED: u8 = 3;

impl Setup for Host<FORWARD_DEFERRED> {
    fn setup(self) -> impl Tick<Self> {
        Self::query()
            .filter(Update::ON)
            .forward(Leaf::MUT)
            .emit(Update::ON[Main::ON])
            .build()
    }
}

// A deferred event starts at the parent. When it runs, each level forwards
// it to its child with a direct call, and the child tests the same path.
#[test]
fn a_deferred_event_is_forwarded_to_the_child() {
    let mut tally = tally();
    let mut instance = Host::<FORWARD_DEFERRED>::init(&mut tally).expect("init succeeds");
    Host::<FORWARD_DEFERRED>::defer(Update::ON[Main::ON], &mut instance);
    assert_eq!(tally.state.0, 0);
    // The direct `Update` reaches `Leaf` and runs nothing there. The
    // deferred `Update[Main]` then goes the same way and runs `bump_main`.
    Host::<FORWARD_DEFERRED>::emit(Update::ON, &mut instance, &mut tally);
    assert_eq!(tally.state.0, RAN);
    // The buffer is empty again.
    Host::<FORWARD_DEFERRED>::emit(Update::ON, &mut instance, &mut tally);
    assert_eq!(tally.state.0, RAN);
}

/// The pipeline of `no_event_opens_a_destroy_block`.
const UNDER_DESTROY: u8 = 4;

impl Setup for Host<UNDER_DESTROY> {
    fn setup(self) -> impl Tick<Self> {
        Self::query()
            .filter(Update::ON)
            .forward(Leaf::MUT)
            .emit(Update::ON[Main::ON])
            .filter(Destroy::ON)
            .forward(Leaf::MUT)
            .build()
    }
}

// A block of `Destroy` passes for no event. `Leaf` is named twice, under
// `Update` and under `Destroy`: an emit and a deferred event reach it once
// each, through the first. `destroy` reaches it through the second, where
// it has nothing to run.
#[test]
fn no_event_opens_a_destroy_block() {
    let mut tally = tally();
    let mut instance = Host::<UNDER_DESTROY>::init(&mut tally).expect("init succeeds");
    Host::<UNDER_DESTROY>::emit(Update::ON[Main::ON], &mut instance, &mut tally);
    assert_eq!(ran(&mut tally), RAN);
    Host::<UNDER_DESTROY>::defer(Update::ON[Main::ON], &mut instance);
    Host::<UNDER_DESTROY>::emit(Update::ON, &mut instance, &mut tally);
    assert_eq!(ran(&mut tally), RAN);
    Host::<UNDER_DESTROY>::destroy(instance, &mut tally);
    assert_eq!(ran(&mut tally), 0);
}

#[test]
fn deferring_one_event_twice_runs_it_twice() {
    let mut tally = tally();
    let mut instance = Sched::<WITH_EMIT>::init(&mut tally).expect("init succeeds");
    Sched::<WITH_EMIT>::defer(Update::ON[Main::ON], &mut instance);
    Sched::<WITH_EMIT>::defer(Update::ON[Main::ON], &mut instance);
    Sched::<WITH_EMIT>::emit(Update::ON, &mut instance, &mut tally);
    assert_eq!(tally.state.0, 2 * RAN);
}

fn touch_update(args: (&mut EventBuf, &mut Count)) {
    let (state, hits) = args;
    assert!(state.is_empty());
    bump_graphics(hits);
}

/// The pipeline of `star_mut_lends_the_event_state_from_its_slot`.
const STAR_MUT: u8 = 10;

impl Setup for Sched<STAR_MUT> {
    fn setup(self) -> impl Tick<Self> {
        Self::query()
            .filter(Update::ON)
            .inject_resources(*Update::MUT & *Tally::MUT)
            .map(touch_update)
            .build()
    }
}

#[test]
fn star_mut_lends_the_event_state_from_its_slot() {
    let mut tally = tally();
    let mut instance = Sched::<STAR_MUT>::init(&mut tally).expect("init succeeds");
    Sched::<STAR_MUT>::emit(Update::ON, &mut instance, &mut tally);
    assert_eq!(tally.state.0, GRAPHICS_RAN);
}

#[derive(Module)]
struct Hi;

impl EventInfo for Hi {
    type Parents = Update;
    type Reg = Events;
    type Slot = Bit<100>;
}

impl SlotOf<Events> for Bit<100> {
    type Owner = Hi;
}

/// The pipeline of `a_high_emit_bit_still_selects_the_branch`.
const HIGH_BIT: u8 = 11;

impl Setup for Sched<HIGH_BIT> {
    fn setup(self) -> impl Tick<Self> {
        Self::query()
            .inject_resources(*Tally::MUT)
            .filter(Update::ON[Hi::ON])
            .map(bump_graphics)
            .emit(Update::ON[Hi::ON])
            .build()
    }
}

#[test]
fn a_high_emit_bit_still_selects_the_branch() {
    let mut tally = tally();
    let mut instance = Sched::<HIGH_BIT>::init(&mut tally).expect("init succeeds");
    Sched::<HIGH_BIT>::emit(Update::ON[Hi::ON], &mut instance, &mut tally);
    assert_eq!(tally.state.0, GRAPHICS_RAN);
}

/// The pipeline of `emit_providers_declares_the_event_the_module_provides`.
const PROVIDERS: u8 = 12;

impl Setup for Sched<PROVIDERS> {
    fn setup(self) -> impl Tick<Self> {
        Self::query()
            .inject_resources(*Tally::MUT)
            .filter(Update::ON)
            .map(bump_main)
            .emit_providers()
            .build()
    }
}

// `.emit_providers` declares the event the module provides, as
// `.emit(Update::ON)` would: the descriptor says so, and `defer` of that
// event builds (an event that is not declared is `FilterError<6>`). The
// deferred `Update` does not run again the block its direct emit ran.
#[test]
fn emit_providers_declares_the_event_the_module_provides() {
    assert!(Info::<Sched<PROVIDERS>>::DESC.declares::<On<Update, ()>>());
    let mut tally = tally();
    let mut instance = Sched::<PROVIDERS>::init(&mut tally).expect("init succeeds");
    Sched::<PROVIDERS>::defer(Update::ON, &mut instance);
    assert_eq!(tally.state.0, 0);
    Sched::<PROVIDERS>::emit(Update::ON, &mut instance, &mut tally);
    assert_eq!(tally.state.0, RAN);
}

/// A filter bean that is `false`.
#[derive(Default, Module)]
#[config(state = Virtual<Flag>)]
struct Miss;

/// A filter bean that is `true`.
#[derive(Default, Module)]
#[config(state = Virtual<Flag>)]
struct Hit;

/// A filter bean with a kept value: its init function says `true`.
#[derive(Default, Module)]
#[config(state = Persist<Flag>)]
struct Lit;

/// A filter bean that injects `Lit` for reading.
#[derive(Default, Module)]
#[config(state = Virtual<Flag>)]
#[inject(Lit::T)]
struct Sees;

/// Provides `Lit` and `Sees`. `K` picks the pipeline: one `const` per
/// pipeline below, each with its `Setup`.
#[derive(Default, Module)]
#[provide(Lit::MUT, Sees::MUT)]
#[inject(Tally::MUT)]
struct Bar<const K: u8>;

/// Provides `Miss` and `Hit`. `K` picks the pipeline: one `const` per
/// pipeline below, each with its `Setup`.
#[derive(Default, Module)]
#[provide(Miss::MUT, Hit::MUT)]
#[inject(Tally::MUT)]
struct Court<const K: u8>;

/// Provides `Hit` and the event `Update`.
#[derive(Default, Module)]
#[provide(Hit::MUT, Update::MUT)]
#[inject(Tally::MUT)]
struct Gate;

impl<const K: u8> EventReg for Bar<K> {
    type Reg = Events;
}

impl EventReg for Sees {
    type Reg = Events;
}

impl<const K: u8> EventReg for Court<K> {
    type Reg = Events;
}

impl EventReg for Gate {
    type Reg = Events;
}

impl EventReg for Miss {
    type Reg = Events;
}

impl EventReg for Hit {
    type Reg = Events;
}

impl EventReg for Lit {
    type Reg = Events;
}

impl Setup for Miss {
    fn setup(self) -> impl Tick<Self> {
        Miss::query().init_state(|()| Flag(false)).build()
    }
}

impl Setup for Hit {
    fn setup(self) -> impl Tick<Self> {
        Hit::query().init_state(|()| Flag(true)).build()
    }
}

impl Setup for Lit {
    fn setup(self) -> impl Tick<Self> {
        Lit::query().init_state(|()| Flag(true)).build()
    }
}

impl Setup for Sees {
    fn setup(self) -> impl Tick<Self> {
        Sees::query().init_state(|()| Flag(true)).build()
    }
}

/// Emits `()` once into a new instance of `M` and gives what ran.
/// Generics: `M` module.
fn ran_once<M: Run<Injects = Mut<Tally>>>() -> u8 {
    let mut tally = tally();
    let mut instance = M::init(&mut tally).expect("init succeeds");
    M::emit((), &mut instance, &mut tally);
    ran(&mut tally)
}

/// The pipeline of `a_filter_that_injects_for_reading_is_asked`.
const READS: u8 = 1;

impl Setup for Bar<READS> {
    fn setup(self) -> impl Tick<Self> {
        Self::query()
            .inject_resources(*Tally::MUT)
            .filter(Sees::T)
            .map(bump_main)
            .build()
    }
}

// A filter named with `T` is read-only. One that injects a bean for reading
// is: the system under it runs.
#[test]
fn a_filter_that_injects_for_reading_is_asked() {
    assert_eq!(ran_once::<Bar<READS>>(), RAN);
}

/// The pipeline of `a_kept_filter_starts_with_what_its_init_returns`.
const KEPT: u8 = 2;

impl Setup for Bar<KEPT> {
    fn setup(self) -> impl Tick<Self> {
        Self::query()
            .inject_resources(*Tally::MUT)
            .filter(Lit::T)
            .map(bump_main)
            .build()
    }
}

// A bean named in a filter is made by `init` like a forwarded child: a kept
// filter starts with what its init function returns.
#[test]
fn a_kept_filter_starts_with_what_its_init_returns() {
    assert_eq!(ran_once::<Bar<KEPT>>(), RAN);
}

/// The pipeline of `and_needs_both_filters`.
const AND: u8 = 1;

impl Setup for Court<AND> {
    fn setup(self) -> impl Tick<Self> {
        Self::query()
            .inject_resources(*Tally::MUT)
            .filter(Miss::T & Hit::T)
            .map(bump_main)
            .build()
    }
}

// `&` passes when both filters do.
#[test]
fn and_needs_both_filters() {
    assert_eq!(ran_once::<Court<AND>>(), 0);
}

/// The pipeline of `or_needs_either_filter`.
const OR: u8 = 2;

impl Setup for Court<OR> {
    fn setup(self) -> impl Tick<Self> {
        Self::query()
            .inject_resources(*Tally::MUT)
            .filter(Miss::T | Hit::T)
            .map(bump_main)
            .build()
    }
}

// `|` passes when either filter does.
#[test]
fn or_needs_either_filter() {
    assert_eq!(ran_once::<Court<OR>>(), RAN);
}

/// The pipeline of `a_deferred_event_does_not_run_a_block_of_its_parent_again`.
impl Setup for Gate {
    fn setup(self) -> impl Tick<Self> {
        Self::query()
            .inject_resources(*Tally::MUT)
            .filter(Update::ON[Hit::T])
            .map(bump_main)
            .emit(Update::ON[Main::ON])
            .build()
    }
}

// A deferred event does not run a block again that its direct emit already
// ran: the system under `Update[Hit]` runs once, for the direct `Update`,
// and not for the two deferred `Update[Main]`.
#[test]
fn a_deferred_event_does_not_run_a_block_of_its_parent_again() {
    let mut tally = tally();
    let mut instance = Gate::init(&mut tally).expect("init succeeds");
    Gate::defer(Update::ON[Main::ON], &mut instance);
    Gate::defer(Update::ON[Main::ON], &mut instance);
    Gate::emit(Update::ON, &mut instance, &mut tally);
    assert_eq!(tally.state.0, RAN);
}

/// Provides the event `Update` and the tracked bean `Keys`. `K` picks the
/// pipeline: one `const` per pipeline below, each with its `Setup`.
#[derive(Default, Module)]
#[provide(Update::MUT, Keys::MUT)]
#[inject(Tally::MUT)]
struct Desk<const K: u8>;

impl<const K: u8> EventReg for Desk<K> {
    type Reg = Events;
}

/// A system that changes `Keys`. It takes the views of
/// `*Keys::MUT & *Tally::MUT`: an exclusive claim holds until a scan, so the
/// tally is claimed with the keys.
fn write_keys(args: (&mut Presses, &mut Count)) {
    let (keys, _) = args;
    keys.0 += 1;
}

/// `bump_main` under the claim of `write_keys`.
fn bump_main_keys(args: (&mut Presses, &mut Count)) {
    let (_, hits) = args;
    bump_main(hits);
}

/// What ran over one emit of `Update::ON[Main::ON]` (the writer runs) and
/// then one of `Update::ON[Graphics::ON]` (it does not), for pipeline `K`.
/// Generics: `K` pipeline of `Desk`.
fn ran_with_and_without_a_write<const K: u8>() -> [u8; 2]
where
    Desk<K>: Run<Injects = Mut<Tally>>,
{
    let mut tally = tally();
    let mut instance = Desk::<K>::init(&mut tally).expect("init succeeds");
    Desk::<K>::emit(Update::ON[Main::ON], &mut instance, &mut tally);
    let written = ran(&mut tally);
    Desk::<K>::emit(Update::ON[Graphics::ON], &mut instance, &mut tally);
    [written, ran(&mut tally)]
}

/// The pipeline of `a_scan_passes_once_per_change`.
const SCAN_ONCE: u8 = 1;

impl Setup for Desk<SCAN_ONCE> {
    fn setup(self) -> impl Tick<Self> {
        Self::query()
            .inject_resources(*Keys::MUT & *Tally::MUT)
            .filter(Update::ON[Main::ON])
            .map(write_keys)
            .filter(Keys::MUT)
            .inject_resources(*Tally::MUT)
            .map(bump_main)
            .build()
    }
}

// `Keys::MUT` in a filter scans the changes of `Keys`: it passes after a
// write, and not again until the next one.
#[test]
fn a_scan_passes_once_per_change() {
    assert_eq!(ran_with_and_without_a_write::<SCAN_ONCE>(), [RAN, 0]);
}

/// The pipeline of `the_first_scan_takes_the_change`.
const EVERY_SCAN: u8 = 2;

impl Setup for Desk<EVERY_SCAN> {
    fn setup(self) -> impl Tick<Self> {
        Self::query()
            .inject_resources(*Keys::MUT & *Tally::MUT)
            .filter(Update::ON[Main::ON])
            .map(write_keys)
            .filter(Keys::MUT)
            .inject_resources(*Tally::MUT)
            .map(bump_main)
            .filter(Keys::MUT)
            .inject_resources(*Tally::MUT)
            .map(bump_graphics)
            .build()
    }
}

// A bean keeps one cursor: the first scan that reaches a change takes it,
// and a second scan of the same bean does not see it.
#[test]
fn the_first_scan_takes_the_change() {
    assert_eq!(ran_with_and_without_a_write::<EVERY_SCAN>(), [RAN, 0]);
}

/// The pipeline of `a_scan_before_the_write_sees_it_at_the_next_emit`.
const SCAN_BEFORE: u8 = 3;

impl Setup for Desk<SCAN_BEFORE> {
    fn setup(self) -> impl Tick<Self> {
        Self::query()
            .filter(Keys::MUT)
            .inject_resources(*Keys::MUT & *Tally::MUT)
            .map(bump_main_keys)
            .filter(Update::ON[Main::ON])
            .map(write_keys)
            .build()
    }
}

// A scan is a check at one point of the flow: a write after it is seen by
// it at the next emit. After the scan one claim serves both systems, so
// `bump_main_keys` takes the keys for writing too; that is a change the
// scan would see at a third emit.
#[test]
fn a_scan_before_the_write_sees_it_at_the_next_emit() {
    assert_eq!(ran_with_and_without_a_write::<SCAN_BEFORE>(), [0, RAN]);
}

/// The pipeline of `a_scan_under_an_event_waits_for_its_event`.
const SCAN_WAITS: u8 = 4;

impl Setup for Desk<SCAN_WAITS> {
    fn setup(self) -> impl Tick<Self> {
        Self::query()
            .inject_resources(*Keys::MUT & *Tally::MUT)
            .filter(Update::ON[Main::ON])
            .map(write_keys)
            .filter(Update::ON[Graphics::ON[Keys::MUT]])
            .inject_resources(*Tally::MUT)
            .map(bump_main)
            .build()
    }
}

// A scan under an event that is not emitted keeps its cursor: it sees the
// change when its event comes.
#[test]
fn a_scan_under_an_event_waits_for_its_event() {
    let mut tally = tally();
    let mut instance = Desk::<SCAN_WAITS>::init(&mut tally).expect("init succeeds");
    let mut hits = [0; 3];
    for (hit, graphics) in hits.iter_mut().zip([false, true, true]) {
        if graphics {
            Desk::<SCAN_WAITS>::emit(Update::ON[Graphics::ON], &mut instance, &mut tally);
        } else {
            Desk::<SCAN_WAITS>::emit(Update::ON[Main::ON], &mut instance, &mut tally);
        }
        *hit = ran(&mut tally);
    }
    assert_eq!(hits, [0, RAN, 0]);
}

/// The pipeline of `a_scan_of_the_state_is_a_scan_of_the_bean`.
const STAR_SCAN: u8 = 5;

impl Setup for Desk<STAR_SCAN> {
    fn setup(self) -> impl Tick<Self> {
        Self::query()
            .inject_resources(*Keys::MUT & *Tally::MUT)
            .filter(Update::ON[Main::ON])
            .map(write_keys)
            .filter(*Keys::MUT)
            .inject_resources(*Tally::MUT)
            .map(bump_main)
            .build()
    }
}

// `*Keys::MUT` in a filter scans `Keys` as `Keys::MUT` does.
#[test]
fn a_scan_of_the_state_is_a_scan_of_the_bean() {
    assert_eq!(ran_with_and_without_a_write::<STAR_SCAN>(), [RAN, 0]);
}

/// `bump_main` under a claim that reads the keys.
fn bump_main_reading_keys(args: (&Presses, &mut Count)) {
    let (_, hits) = args;
    bump_main(hits);
}

/// The pipeline of `a_read_under_a_scan_is_not_a_change`.
const SCAN_THEN_READ: u8 = 7;

impl Setup for Desk<SCAN_THEN_READ> {
    fn setup(self) -> impl Tick<Self> {
        Self::query()
            .inject_resources(*Keys::MUT & *Tally::MUT)
            .filter(Update::ON[Main::ON])
            .map(write_keys)
            .filter(Keys::MUT)
            .inject_resources(*Keys::T & *Tally::MUT)
            .map(bump_main_reading_keys)
            .build()
    }
}

// A system that reads the scanned bean (`*Keys::T`) does not change it: the
// scan passes after the write and not again at the next emit. The module
// provides `Keys` under `MUT`; a claim for reading still goes through the
// read path of the state, which counts no write.
#[test]
fn a_read_under_a_scan_is_not_a_change() {
    assert_eq!(ran_with_and_without_a_write::<SCAN_THEN_READ>(), [RAN, 0]);
}

/// The pipeline of `a_deferred_event_scans_the_same_cursor`: it
/// declares `Update[Main]`, so that path can be deferred.
const DEFERRED_SCAN: u8 = 6;

impl Setup for Desk<DEFERRED_SCAN> {
    fn setup(self) -> impl Tick<Self> {
        Self::query()
            .inject_resources(*Keys::MUT & *Tally::MUT)
            .filter(Update::ON[Graphics::ON])
            .map(write_keys)
            .filter(Update::ON[Main::ON[Keys::MUT]])
            .inject_resources(*Tally::MUT)
            .map(bump_main)
            .emit(Update::ON[Main::ON])
            .build()
    }
}

// A deferred event scans the cursor of the bean, as a direct one: its scan sees a
// write once, and the next deferred walk does not see it again.
#[test]
fn a_deferred_event_scans_the_same_cursor() {
    let mut tally = tally();
    let mut instance = Desk::<DEFERRED_SCAN>::init(&mut tally).expect("init succeeds");
    Desk::<DEFERRED_SCAN>::emit(Update::ON[Graphics::ON], &mut instance, &mut tally);
    let mut hits = [0; 2];
    for hit in &mut hits {
        Desk::<DEFERRED_SCAN>::defer(Update::ON[Main::ON], &mut instance);
        Desk::<DEFERRED_SCAN>::emit(Update::ON, &mut instance, &mut tally);
        *hit = ran(&mut tally);
    }
    assert_eq!(hits, [RAN, 0]);
}

/// A child that scans the `Keys` it injects. It counts into the tally its
/// parent is lent.
#[derive(Default, Module)]
#[inject(Keys::MUT, Tally::MUT)]
struct Watcher;

/// Provides the tracked `Keys` and the child `Watcher`. Its events are only
/// emitted, so it does not provide `Update`.
#[derive(Default, Module)]
#[provide(Keys::MUT, Watcher::MUT)]
#[inject(Tally::MUT)]
struct Hall;

impl EventReg for Watcher {
    type Reg = Events;
}

impl Setup for Watcher {
    fn setup(self) -> impl Tick<Self> {
        Watcher::query()
            .filter(Keys::MUT)
            .inject_resources(*Tally::MUT)
            .map(bump_main)
            .build()
    }
}

impl EventReg for Hall {
    type Reg = Events;
}

/// The pipeline of `a_child_scan_shares_the_cursor_of_the_bean`.
impl Setup for Hall {
    fn setup(self) -> impl Tick<Self> {
        Self::query()
            .forward(Watcher::MUT)
            .inject_resources(*Keys::MUT & *Tally::MUT)
            .filter(Update::ON[Main::ON])
            .map(write_keys)
            .filter(Keys::MUT)
            .inject_resources(*Tally::MUT)
            .map(bump_graphics)
            .build()
    }
}

// The cursor belongs to the bean, not to the module that scans it: the
// parent's scan after the write takes the change at once, and the child,
// run before the write, does not see it at the next emit. A child scans a
// bean it injects for writing.
#[test]
fn a_child_scan_shares_the_cursor_of_the_bean() {
    let mut tally = tally();
    let mut instance = Hall::init(&mut tally).expect("init succeeds");
    let mut hits = [0; 2];
    for (hit, main) in hits.iter_mut().zip([true, false]) {
        if main {
            Hall::emit(Update::ON[Main::ON], &mut instance, &mut tally);
        } else {
            Hall::emit(Update::ON[Graphics::ON], &mut instance, &mut tally);
        }
        *hit = ran(&mut tally);
    }
    assert_eq!(hits, [GRAPHICS_RAN, 0]);
}
