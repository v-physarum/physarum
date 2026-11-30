//! Query slice plus module injects, `Run::init` instances, and `Run::emit`.
//!
//! Every pipeline lives in the `Setup::setup` of its module. A fixture with
//! several pipelines is generic over `const K: u8`: each `K` is one pipeline.
//!
//! A second `init_state`, a missing `.build()`, a clash in a claim list and
//! `MUT` against an immutable provide are compile-time errors: `errors.rs`
//! tests them.

#![forbid(unsafe_code)]
#![allow(missing_docs)]
// A test keeps what it observes in a `Cell` of its thread.
#![allow(clippy::disallowed_types)]

use std::cell::Cell;
use std::sync::atomic::{AtomicU8, Ordering};

use ph_beans::{
    Destroy, ErrorCode, Marker, Mut, Persist, Property, Query, Run, Setup, Slot, StateValue,
    StateValueMut, Tick, Virtual,
};
use ph_derive::{Module, Property};

mod props;

use props::{Count, Flag};

/// The property of the tally: a count or a trace of digits.
#[derive(Default, Property)]
struct Total(u32);

/// What a resource bean keeps: the digit of the device it opened.
#[derive(Default, Property)]
struct Gpu(u8);

/// The handle of device `digit`.
fn gpu(digit: u8) -> Gpu {
    Gpu(digit)
}

/// The device `gpu` names: its trace digit.
fn device(gpu: &Gpu) -> u32 {
    u32::from(gpu.0)
}

/// Beans are zero-sized. `Id::T` lends the bean, `*Id::T` its `Count` state.
#[derive(Default, Module)]
#[config(state = Persist<Count>)]
struct Id;

#[derive(Default, Module)]
#[config(state = Persist<Count>)]
struct Keys;

/// What the systems under test leave for the test to read: a count or a
/// trace. The test owns its slot and lends it to `init`, `emit` and `value`.
#[derive(Default, Module)]
#[config(state = Persist<Total>)]
struct Tally;

/// The module most tests run. `K` picks the pipeline: one `const` per
/// pipeline, each with its `Setup`.
#[derive(Default, Module)]
#[config(state = Persist<Count>)]
#[provide(Id::T, Keys::MUT)]
#[inject(Tally::MUT)]
struct App<const K: u8>;

/// A new tally: nothing ran yet.
fn tally() -> Slot<Tally> {
    Slot::new(Tally, Persist::new(Total(0)))
}

const BOOT_KEYS: u8 = 3;
const BOOT_STATE: u8 = 7;

fn boot(args: (&Count, &mut Count)) -> Count {
    let (id, keys) = args;
    keys.0 = BOOT_KEYS;
    Count(id.0 + keys.0 + BOOT_STATE - BOOT_KEYS)
}

/// The pipeline of `App` that boots its state; most tests of `App` use it.
const APP_BOOT: u8 = 0;
/// The pipeline of `maps_borrow_the_provided_states_and_keep_their_changes`
/// and `one_pipeline_runs_separate_instances`.
const PRESS_REPORT: u8 = 1;
/// The pipeline of `a_bare_marker_lends_the_bean_and_a_star_lends_its_state`.
const SEES_BEAN: u8 = 2;
/// The pipeline of `a_shared_claim_is_replaced_before_and_after_init`.
const REPLACED: u8 = 3;

/// A property declared with the derive: a level a module can write.
#[derive(Default, Property)]
struct Level(u8);

/// A bean declared with the derive: it keeps a `Level` and has no pipeline.
#[derive(Default, Module)]
#[config(state = Persist<Level>)]
struct Dial;

/// A module declared with the derive: it provides `Id` and `Dial`, in that
/// order, and injects `Tally`.
#[derive(Default, Module)]
#[provide(Id::T, Dial::MUT)]
#[inject(Tally::MUT)]
struct Declared;

/// Sets the dial one above `Id` and reports it to the tally.
fn raise(args: ((&Count, &mut Level), &mut Total)) {
    let ((id, level), seen) = args;
    level.0 = id.0 + 1;
    seen.0 = u32::from(level.0);
}

impl Setup for Declared {
    fn setup(self) -> impl Tick<Self> {
        Self::query()
            .inject_resources(*Id::T & *Dial::MUT & *Tally::MUT)
            .map(raise)
            .build()
    }
}

// The derives write the bean lists and the slot of each bean: the system
// reaches the two provides and the inject it names.
#[test]
fn a_derived_module_lends_each_bean_it_lists() {
    let mut tally = tally();
    let mut instance = Declared::init(&mut tally).expect("init succeeds");
    Declared::emit((), &mut instance, &mut tally);
    assert_eq!(tally.state.0, 1);
}

impl Setup for App<APP_BOOT> {
    fn setup(self) -> impl Tick<Self> {
        Self::query()
            .inject_resources(*Id::T & *Keys::MUT)
            .init_state(boot)
            .build()
    }
}

// The views of `*Id::T & *Keys::MUT & *Tally::MUT`: an exclusive claim
// holds to the end of the pipeline, so the tally is claimed with the keys.
type Seen<'a> = ((&'a Count, &'a mut Count), &'a mut Total);

fn boot_seen(args: Seen<'_>) -> Count {
    let (pair, _) = args;
    boot(pair)
}

fn press(args: Seen<'_>) {
    let ((id, keys), _) = args;
    keys.0 += id.0 + 1;
}

fn report(args: Seen<'_>) {
    let ((_, keys), seen) = args;
    seen.0 = u32::from(keys.0);
}

impl Setup for App<PRESS_REPORT> {
    fn setup(self) -> impl Tick<Self> {
        Self::query()
            .inject_resources(*Id::T & *Keys::MUT & *Tally::MUT)
            .init_state(boot_seen)
            .map(press)
            .map(report)
            .build()
    }
}

#[test]
fn maps_borrow_the_provided_states_and_keep_their_changes() {
    let mut tally = tally();
    let mut instance = App::<PRESS_REPORT>::init(&mut tally).expect("init succeeds");
    App::<PRESS_REPORT>::emit((), &mut instance, &mut tally);
    assert_eq!(tally.state.0, u32::from(BOOT_KEYS + 1));
    App::<PRESS_REPORT>::emit((), &mut instance, &mut tally);
    assert_eq!(tally.state.0, u32::from(BOOT_KEYS + 2));
}

fn boot_from_id(id: &Count) -> Count {
    Count(id.0 + BOOT_STATE)
}

fn report_state(seen: &mut Total) {
    seen.0 += 1;
}

impl Setup for App<REPLACED> {
    fn setup(self) -> impl Tick<Self> {
        Self::query()
            .inject_resources(Id::T)
            .inject_resources(*Id::T)
            .init_state(boot_from_id)
            .inject_resources(*Tally::MUT)
            .map(report_state)
            .build()
    }
}

// A shared claim holds nothing: the next `.inject_resources` replaces it.
// The pipeline still asks for its init function after the first
// replacement, and is built after the second.
#[test]
fn a_shared_claim_is_replaced_before_and_after_init() {
    let mut tally = tally();
    let mut instance = App::<REPLACED>::init(&mut tally).expect("init succeeds");
    assert_eq!(
        App::<REPLACED>::value(&mut instance, &mut tally).0,
        BOOT_STATE
    );
    App::<REPLACED>::emit((), &mut instance, &mut tally);
    assert_eq!(tally.state.0, 1);
}

#[test]
fn init_makes_the_instance_and_keeps_its_state() {
    let mut tally = tally();
    let mut instance = App::<APP_BOOT>::init(&mut tally).expect("init succeeds");
    assert_eq!(
        App::<APP_BOOT>::value(&mut instance, &mut tally).0,
        BOOT_STATE
    );
}

#[test]
fn one_pipeline_runs_separate_instances() {
    let mut tally = tally();
    let mut first = App::<PRESS_REPORT>::init(&mut tally).expect("init succeeds");
    let mut second = App::<PRESS_REPORT>::init(&mut tally).expect("init succeeds");
    App::<PRESS_REPORT>::emit((), &mut first, &mut tally);
    App::<PRESS_REPORT>::emit((), &mut first, &mut tally);
    App::<PRESS_REPORT>::emit((), &mut second, &mut tally);
    assert_eq!(tally.state.0, u32::from(BOOT_KEYS + 1));
}

/// The bean `Render` injects: the test owns its slot and lends it.
#[derive(Default, Module)]
#[config(state = Persist<Count>)]
struct Logic;

/// A module that injects `Logic`. `K` picks the pipeline.
#[derive(Default, Module)]
#[config(state = Persist<Count>)]
#[inject(Logic::MUT)]
struct Render<const K: u8>;

/// Provides `Id` and `Keys` under markers and owns no state.
#[derive(Default, Module)]
#[provide(Id::T, Keys::MUT)]
#[inject(Tally::MUT)]
struct PairHost;

/// The pipeline of `Render` with a default state.
const RENDER_DEFAULT: u8 = 0;
/// The pipeline of `a_map_borrows_the_inject_of_that_emit`.
const RENDER_GROW: u8 = 1;
/// The pipeline of `init_reads_the_injects_passed_to_it`.
const RENDER_SEED: u8 = 2;

impl Setup for Render<RENDER_DEFAULT> {
    fn setup(self) -> impl Tick<Self> {
        Self::query().init_state(|()| Count::default()).build()
    }
}

#[test]
fn default_state_is_ready_after_init() {
    let mut logic = Slot::new(Logic, Persist::new(Count(4)));
    let mut instance = Render::<RENDER_DEFAULT>::init(&mut logic).expect("init succeeds");
    assert_eq!(
        Render::<RENDER_DEFAULT>::value(&mut instance, &mut logic).0,
        0
    );
}

#[test]
fn a_module_updates_with_only_its_inject() {
    let mut logic = Slot::new(Logic, Persist::new(Count(4)));
    let mut instance = Render::<RENDER_DEFAULT>::init(&mut logic).expect("init succeeds");
    Render::<RENDER_DEFAULT>::emit((), &mut instance, &mut logic);
    assert_eq!(logic.state.0, 4);
}

fn grow(logic: &mut Count) {
    logic.0 += 1;
}

impl Setup for Render<RENDER_GROW> {
    fn setup(self) -> impl Tick<Self> {
        Self::query()
            .inject_resources(*Logic::MUT)
            .init_state(|_| Count::default())
            .map(grow)
            .build()
    }
}

#[test]
fn a_map_borrows_the_inject_of_that_emit() {
    let mut logic = Slot::new(Logic, Persist::new(Count(4)));
    let mut instance = Render::<RENDER_GROW>::init(&mut logic).expect("init succeeds");
    Render::<RENDER_GROW>::emit((), &mut instance, &mut logic);
    Render::<RENDER_GROW>::emit((), &mut instance, &mut logic);
    assert_eq!(logic.state.0, 6);
}

fn seed(logic: &mut Count) -> Count {
    logic.0 += 1;
    Count(logic.0 * 2)
}

impl Setup for Render<RENDER_SEED> {
    fn setup(self) -> impl Tick<Self> {
        Self::query()
            .inject_resources(*Logic::MUT)
            .init_state(seed)
            .build()
    }
}

#[test]
fn init_reads_the_injects_passed_to_it() {
    let mut logic = Slot::new(Logic, Persist::new(Count(4)));
    let mut instance = Render::<RENDER_SEED>::init(&mut logic).expect("init succeeds");
    assert_eq!(logic.state.0, 5);
    // A read of a kept state gives what the instance keeps: init is not run again.
    assert_eq!(
        Render::<RENDER_SEED>::value(&mut instance, &mut logic).0,
        10
    );
    assert_eq!(logic.state.0, 5);
}

// A kept state is read in place and written; the wrapper lends its
// property, and the property its value.
#[test]
fn a_kept_state_is_read_and_written_through_its_trait() {
    let mut keys = Persist::new(Count(BOOT_KEYS));
    assert_eq!(keys.value_ref().0, BOOT_KEYS);
    *keys.value_mut() = Count(BOOT_STATE);
    keys.value_mut().0 += 1;
    assert_eq!(*Property::get_value(&*keys), BOOT_STATE + 1);
    assert_eq!(keys.get_value(Count::default).0, BOOT_STATE + 1);
}

/// A module whose state is computed: whether `Logic` reached `READY_AT`.
/// It counts the reads of its state in the tally.
#[derive(Default, Module)]
#[config(state = Virtual<Flag>)]
#[inject(Logic::MUT, Tally::MUT)]
struct Gauge;

const READY_AT: u8 = 5;

// A system takes the view of its claim: `*Keys::T` is `&Count`.
fn ready(logic: &Count) -> Flag {
    Flag(logic.0 >= READY_AT)
}

/// `ready`, counting the read in the tally.
fn ready_counted(args: (&mut Count, &mut Total)) -> Flag {
    let (logic, reads) = args;
    reads.0 += 1;
    ready(logic)
}

fn grow_counted(args: (&mut Count, &mut Total)) {
    let (logic, _) = args;
    grow(logic);
}

impl Setup for Gauge {
    fn setup(self) -> impl Tick<Self> {
        Self::query()
            .inject_resources(*Logic::MUT & *Tally::MUT)
            .init_state(ready_counted)
            .map(grow_counted)
            .build()
    }
}

// A `Virtual` state is not kept. Its init function does not run when the
// instance is made: it runs on every read and sees what the systems changed.
#[test]
fn a_virtual_state_is_computed_on_every_read() {
    assert_eq!(size_of::<Virtual<Flag>>(), 0);
    let mut logic = Slot::new(Logic, Persist::new(Count(READY_AT - 1)));
    let mut reads = tally();
    let mut instance = Gauge::init((&mut logic, &mut reads)).expect("init succeeds");
    assert_eq!(reads.state.0, 0);

    assert!(!Gauge::value(&mut instance, (&mut logic, &mut reads)).0);
    Gauge::emit((), &mut instance, (&mut logic, &mut reads));
    assert!(Gauge::value(&mut instance, (&mut logic, &mut reads)).0);
    assert_eq!(reads.state.0, 2);
}

fn sees_bean(args: ((&Id, &Count), &mut Total)) {
    let ((_bean, _state), runs) = args;
    runs.0 += 1;
}

impl Setup for App<SEES_BEAN> {
    fn setup(self) -> impl Tick<Self> {
        Self::query()
            .inject_resources(Id::T & *Keys::T & *Tally::MUT)
            .init_state(|_| Count::default())
            .map(sees_bean)
            .build()
    }
}

#[test]
fn a_bare_marker_lends_the_bean_and_a_star_lends_its_state() {
    let mut tally = tally();
    let mut instance = App::<SEES_BEAN>::init(&mut tally).expect("init succeeds");
    App::<SEES_BEAN>::emit((), &mut instance, &mut tally);
    assert_eq!(tally.state.0, 1);
}

fn sum_into_keys(args: Seen<'_>) {
    let ((id, keys), seen) = args;
    keys.0 += id.0 + 1;
    seen.0 = u32::from(keys.0);
}

impl Setup for PairHost {
    fn setup(self) -> impl Tick<Self> {
        Self::query()
            .inject_resources(*Id::T & *Keys::MUT & *Tally::MUT)
            .map(sum_into_keys)
            .build()
    }
}

// `PairHost` lists its provides under markers: `(Id::T, Keys::MUT)`.
#[test]
fn a_module_owns_the_beans_it_provides_under_markers() {
    let mut tally = tally();
    let mut instance = PairHost::init(&mut tally).expect("init succeeds");
    PairHost::emit((), &mut instance, &mut tally);
    PairHost::emit((), &mut instance, &mut tally);
    assert_eq!(tally.state.0, 2);
}

/// Provides one bean, as a list of one.
#[derive(Default, Module)]
#[config(state = Persist<Count>)]
#[provide(Id::T)]
struct Solo;

impl Setup for Solo {
    fn setup(self) -> impl Tick<Self> {
        Self::query()
            .inject_resources(*Id::T)
            .init_state(|id: &Count| Count(id.0 + BOOT_STATE))
            .build()
    }
}

// A module that provides one bean keeps it and lends it to its init system.
#[test]
fn a_list_of_one_provide_is_stored_and_lent() {
    let mut instance = Solo::init(()).expect("init succeeds");
    assert_eq!(Solo::value(&mut instance, ()).0, BOOT_STATE);
}

/// A child with its own pipeline. It injects the tally its parent is lent.
#[derive(Default, Module)]
#[config(state = Persist<Count>)]
#[inject(Tally::MUT)]
struct Panel;

/// A second child. It traces into the same tally, so it is provided under
/// `Mut`: a child under `Get` writes nothing.
#[derive(Default, Module)]
#[config(state = Persist<Count>)]
#[inject(Tally::MUT)]
struct Lamp;

/// Provides both children and lends them the tally it injects. `K` picks
/// the pipeline.
#[derive(Default, Module)]
#[config(state = Persist<Count>)]
#[provide(Panel::MUT, Lamp::MUT)]
#[inject(Tally::MUT)]
struct Desk<const K: u8>;

/// The state `Panel` makes.
const PANEL_MADE: u8 = 41;
/// The state `Desk` makes.
const DESK_MADE: u8 = 17;
const PANEL_MARK: u32 = 1;
const LAMP_MARK: u32 = 2;
const DESK_MARK: u32 = 3;
const TRACE_BASE: u32 = 10;

/// Appends `mark` to `trace`: the marks of the systems that ran, oldest
/// first, as decimal digits.
fn trace(trace: &mut Total, mark: u32) {
    trace.0 = trace.0 * TRACE_BASE + mark;
}

/// Gives the trace and starts a new one.
fn take_trace(tally: &mut Slot<Tally>) -> u32 {
    core::mem::take(&mut tally.state.value_mut().0)
}

// The child's init takes its inject: the tally its parent is lent.
fn panel_boot(seen: &mut Total) -> Count {
    trace(seen, PANEL_MARK);
    Count(PANEL_MADE)
}

fn panel_runs(seen: &mut Total) {
    trace(seen, PANEL_MARK);
}

fn lamp_boot(seen: &mut Total) -> Count {
    trace(seen, LAMP_MARK);
    Count::default()
}

fn lamp_runs(seen: &mut Total) {
    trace(seen, LAMP_MARK);
}

impl Setup for Panel {
    fn setup(self) -> impl Tick<Self> {
        Panel::query()
            .inject_resources(*Tally::MUT)
            .init_state(panel_boot)
            .map(panel_runs)
            .build()
    }
}

impl Setup for Lamp {
    fn setup(self) -> impl Tick<Self> {
        Lamp::query()
            .inject_resources(*Tally::MUT)
            .init_state(lamp_boot)
            .map(lamp_runs)
            .build()
    }
}

// The parent's init runs before those of its children.
fn desk_boot(seen: &mut Total) -> Count {
    trace(seen, DESK_MARK);
    Count(DESK_MADE)
}

fn desk_runs(seen: &mut Total) {
    trace(seen, DESK_MARK);
}

/// The pipeline of `a_child_that_is_not_forwarded_does_not_run`.
const DESK_UNFORWARDED: u8 = 0;
/// The pipeline of `a_forward_makes_and_runs_the_child` and
/// `a_forwarded_child_runs_again_at_the_next_emit`.
const DESK_PANEL: u8 = 1;
/// The pipeline of `a_child_forwarded_twice_is_initialised_once`.
const DESK_PANEL_TWICE: u8 = 2;
/// The pipeline of `a_forward_list_sets_the_order_of_the_children`.
const DESK_LAMP_PANEL: u8 = 3;
/// The pipeline of `a_later_forward_does_not_move_the_init_of_a_child`.
const DESK_LAMP_LATER: u8 = 4;

impl Setup for Desk<DESK_UNFORWARDED> {
    fn setup(self) -> impl Tick<Self> {
        Self::query()
            .inject_resources(*Tally::MUT)
            .init_state(desk_boot)
            .map(desk_runs)
            .build()
    }
}

impl Setup for Desk<DESK_PANEL> {
    fn setup(self) -> impl Tick<Self> {
        Self::query()
            .inject_resources(*Tally::MUT)
            .init_state(desk_boot)
            .forward(Panel::MUT)
            .map(desk_runs)
            .build()
    }
}

impl Setup for Desk<DESK_PANEL_TWICE> {
    fn setup(self) -> impl Tick<Self> {
        Self::query()
            .inject_resources(*Tally::MUT)
            .init_state(desk_boot)
            .forward(Panel::MUT)
            .forward(Panel::MUT)
            .map(desk_runs)
            .build()
    }
}

impl Setup for Desk<DESK_LAMP_PANEL> {
    fn setup(self) -> impl Tick<Self> {
        Self::query()
            .inject_resources(*Tally::MUT)
            .init_state(desk_boot)
            .forward(Lamp::MUT & Panel::MUT)
            .map(desk_runs)
            .build()
    }
}

impl Setup for Desk<DESK_LAMP_LATER> {
    fn setup(self) -> impl Tick<Self> {
        Self::query()
            .inject_resources(*Tally::MUT)
            .init_state(desk_boot)
            .forward(Lamp::MUT)
            .forward(Panel::MUT & Lamp::MUT)
            .map(desk_runs)
            .build()
    }
}

/// What `init` and one `emit` of a `Desk` pipeline leave: the init systems
/// that ran, `Desk` first, then the systems that ran.
/// Generics: `M` a `Desk` pipeline.
fn check_desk<M: Run<Injects = Mut<Tally>, State = Persist<Count>>>(made: u32, ran: u32) {
    let mut tally = tally();
    let mut instance = M::init(&mut tally).expect("init succeeds");
    assert_eq!(M::value(&mut instance, &mut tally).0, DESK_MADE);
    assert_eq!(take_trace(&mut tally), made);
    M::emit((), &mut instance, &mut tally);
    assert_eq!(take_trace(&mut tally), ran);
}

// Without `.forward` the child is not reached: its init and systems do not run.
#[test]
fn a_child_that_is_not_forwarded_does_not_run() {
    check_desk::<Desk<DESK_UNFORWARDED>>(DESK_MARK, DESK_MARK);
}

const PANEL_THEN_DESK: u32 = PANEL_MARK * TRACE_BASE + DESK_MARK;
const LAMP_THEN_PANEL: u32 = LAMP_MARK * TRACE_BASE + PANEL_MARK;
const DESK_THEN_PANEL: u32 = DESK_MARK * TRACE_BASE + PANEL_MARK;
const DESK_THEN_LAMP_THEN_PANEL: u32 = DESK_MARK * TRACE_BASE.pow(2) + LAMP_THEN_PANEL;

// The child's init runs after the parent's, its pipeline before the
// systems placed after the step.
#[test]
fn a_forward_makes_and_runs_the_child() {
    check_desk::<Desk<DESK_PANEL>>(DESK_THEN_PANEL, PANEL_THEN_DESK);
}

// Two `.forward` steps name one child. Its pipeline runs at each of them,
// its init system runs once.
#[test]
fn a_child_forwarded_twice_is_initialised_once() {
    let ran = PANEL_MARK * TRACE_BASE.pow(2) + PANEL_THEN_DESK;
    check_desk::<Desk<DESK_PANEL_TWICE>>(DESK_THEN_PANEL, ran);
}

// A list sets the order of init and of the pipelines: not the order of
// `Provides`.
#[test]
fn a_forward_list_sets_the_order_of_the_children() {
    let ran = LAMP_THEN_PANEL * TRACE_BASE + DESK_MARK;
    check_desk::<Desk<DESK_LAMP_PANEL>>(DESK_THEN_LAMP_THEN_PANEL, ran);
}

// A child keeps the init place of the first `.forward` that names it.
#[test]
fn a_later_forward_does_not_move_the_init_of_a_child() {
    let ran = (LAMP_THEN_PANEL * TRACE_BASE + LAMP_MARK) * TRACE_BASE + DESK_MARK;
    check_desk::<Desk<DESK_LAMP_LATER>>(DESK_THEN_LAMP_THEN_PANEL, ran);
}

/// A child that keeps a count in the `Keys` it provides and reports it in
/// the tally its parent lends it.
#[derive(Default, Module)]
#[provide(Keys::MUT)]
#[inject(Tally::MUT)]
struct Meter;

/// Provides `Meter` and lends it the tally.
#[derive(Default, Module)]
#[provide(Meter::MUT)]
#[inject(Tally::MUT)]
struct Shelf;

// Counts one run in the child's own `Keys` and reports the count.
fn meter_runs(args: (&mut Count, &mut Total)) {
    let (keys, seen) = args;
    keys.0 += 1;
    seen.0 = u32::from(keys.0);
}

impl Setup for Meter {
    fn setup(self) -> impl Tick<Self> {
        Meter::query()
            .inject_resources(*Keys::MUT & *Tally::MUT)
            .map(meter_runs)
            .build()
    }
}

impl Setup for Shelf {
    fn setup(self) -> impl Tick<Self> {
        Self::query().forward(Meter::MUT).build()
    }
}

/// Emits into one `Shelf` this many times.
const SHELF_EMITS: u8 = 2;

// The parent keeps the child's provides: a second emit runs the child over
// the count the first one left.
#[test]
fn a_forwarded_child_keeps_its_state_between_emits() {
    let mut tally = tally();
    let mut instance = Shelf::init(&mut tally).expect("init succeeds");
    for _ in 0..SHELF_EMITS {
        Shelf::emit((), &mut instance, &mut tally);
    }
    assert_eq!(tally.state.0, u32::from(SHELF_EMITS));
}

/// A child that keeps a count in the `Keys` its parent provides.
#[derive(Default, Module)]
#[inject(Keys::MUT)]
struct Counter;

/// Provides three beans; the child injects the third. It injects nothing,
/// so the test has no slot of its own to read.
#[derive(Default, Module)]
#[provide(Counter::MUT, Id::T, Keys::MUT)]
struct Stack;

/// The count `Counter` left in the `Keys` of `Stack`.
static STACK_COUNT: AtomicU8 = AtomicU8::new(0);

fn count_keys(keys: &mut Count) {
    keys.0 += 1;
    STACK_COUNT.store(keys.0, Ordering::Relaxed);
}

impl Setup for Counter {
    fn setup(self) -> impl Tick<Self> {
        Counter::query()
            .inject_resources(*Keys::MUT)
            .map(count_keys)
            .build()
    }
}

impl Setup for Stack {
    fn setup(self) -> impl Tick<Self> {
        Self::query().forward(Counter::MUT).build()
    }
}

/// Emits into one `Stack` this many times.
const STACK_EMITS: u8 = 3;

// A child injects a bean its parent provides, from any place of the list:
// the count is kept in the third provide of `Stack`.
#[test]
fn a_child_injects_the_third_provide_of_three() {
    let mut instance = Stack::init(()).expect("init succeeds");
    for _ in 0..STACK_EMITS {
        Stack::emit((), &mut instance, ());
    }
    assert_eq!(STACK_COUNT.load(Ordering::Relaxed), STACK_EMITS);
}

// A second emit runs the child again; its init does not run again.
#[test]
fn a_forwarded_child_runs_again_at_the_next_emit() {
    let mut tally = tally();
    let mut instance = Desk::<DESK_PANEL>::init(&mut tally).expect("init succeeds");
    take_trace(&mut tally);
    Desk::<DESK_PANEL>::emit((), &mut instance, &mut tally);
    Desk::<DESK_PANEL>::emit((), &mut instance, &mut tally);
    let ran = PANEL_THEN_DESK * TRACE_BASE.pow(2) + PANEL_THEN_DESK;
    assert_eq!(take_trace(&mut tally), ran);
}

/// A filter bean: whether the `Keys` of its parent reached `READY_AT`. Its
/// value is computed.
#[derive(Default, Module)]
#[config(state = Virtual<Flag>)]
#[inject(Keys::T)]
struct Ripe;

/// A filter bean with a kept value: a system of its parent sets it.
#[derive(Default, Module)]
#[config(state = Persist<Flag>)]
struct Armed;

/// Provides `Ripe` and the `Keys` it reads. `K` picks the pipeline.
#[derive(Default, Module)]
#[provide(Ripe::T, Keys::MUT)]
#[inject(Tally::MUT)]
struct Arena<const K: u8>;

/// Provides `Armed`. `K` picks the pipeline.
#[derive(Default, Module)]
#[provide(Armed::MUT)]
#[inject(Tally::MUT)]
struct Armory<const K: u8>;

impl Setup for Ripe {
    fn setup(self) -> impl Tick<Self> {
        Ripe::query()
            .inject_resources(*Keys::T)
            .init_state(ready)
            .build()
    }
}

impl Setup for Armed {
    fn setup(self) -> impl Tick<Self> {
        Armed::query().init_state(|()| Flag(false)).build()
    }
}

/// Emits `times` into a new instance of `M` and gives the systems that ran
/// under the filter, as trace marks. Generics: `M` module.
fn trace_of<M: Run<Injects = Mut<Tally>>>(times: u8) -> u32 {
    let mut tally = tally();
    let mut instance = M::init(&mut tally).expect("init succeeds");
    for _ in 0..times {
        M::emit((), &mut instance, &mut tally);
    }
    take_trace(&mut tally)
}

// The views of `*Keys::MUT & *Tally::MUT`.
fn grow_keys(args: (&mut Count, &mut Total)) {
    let (keys, _) = args;
    grow(keys);
}

fn panel_keys(args: (&mut Count, &mut Total)) {
    let (_, seen) = args;
    trace(seen, PANEL_MARK);
}

fn lamp_keys(args: (&mut Count, &mut Total)) {
    let (_, seen) = args;
    trace(seen, LAMP_MARK);
}

/// The pipeline of `a_system_under_a_filter_bean_runs_while_its_value_is_true`.
const ARENA_RIPE: u8 = 0;
/// The pipeline of `a_negated_filter_bean_runs_the_system_while_its_value_is_false`.
const ARENA_UNRIPE: u8 = 1;
/// The pipeline of `a_filter_is_a_check_at_one_point_of_the_flow`.
const ARENA_RIPEN: u8 = 2;
/// The pipeline of `a_second_filter_reads_again`.
const ARENA_TWO_FILTERS: u8 = 3;

impl Setup for Arena<ARENA_RIPE> {
    fn setup(self) -> impl Tick<Self> {
        Self::query()
            .inject_resources(*Keys::MUT & *Tally::MUT)
            .map(grow_keys)
            .filter(Ripe::T)
            .map(panel_keys)
            .build()
    }
}

impl Setup for Arena<ARENA_UNRIPE> {
    fn setup(self) -> impl Tick<Self> {
        Self::query()
            .inject_resources(*Keys::MUT & *Tally::MUT)
            .map(grow_keys)
            .filter(!Ripe::T)
            .map(lamp_keys)
            .build()
    }
}

// A bean named in a filter is asked when the walk reaches the system: the
// system runs only while the value is `true`. `Ripe` is computed from the
// keys, so it follows the system placed before the filter.
#[test]
fn a_system_under_a_filter_bean_runs_while_its_value_is_true() {
    // `grow` makes the keys 1, 2, 3, 4: not ripe yet.
    assert_eq!(trace_of::<Arena<ARENA_RIPE>>(READY_AT - 1), 0);
    // The fifth `grow` reaches `READY_AT`: the filtered system runs once.
    assert_eq!(trace_of::<Arena<ARENA_RIPE>>(READY_AT), PANEL_MARK);
}

// `!` negates the bean: the system runs while the value is `false`.
#[test]
fn a_negated_filter_bean_runs_the_system_while_its_value_is_false() {
    // Four emits are not ripe; the fifth is.
    let four = LAMP_MARK * (TRACE_BASE.pow(3) + TRACE_BASE.pow(2) + TRACE_BASE + 1);
    assert_eq!(trace_of::<Arena<ARENA_UNRIPE>>(READY_AT), four);
}

// The views of `*Armed::MUT & *Tally::MUT`.
fn arm(args: (&mut Flag, &mut Total)) {
    let (armed, _) = args;
    armed.0 = true;
}

fn press_armed(args: (&mut Flag, &mut Total)) {
    let (_, seen) = args;
    panel_runs(seen);
}

/// The pipeline of `a_kept_filter_bean_is_set_by_a_system` that never arms.
const ARMORY_IDLE: u8 = 0;
/// The pipeline of `a_kept_filter_bean_is_set_by_a_system` that arms first.
const ARMORY_ARMED: u8 = 1;
/// The pipeline of `systems_under_one_filter_are_one_block`.
const ARMORY_BLOCK: u8 = 2;

impl Setup for Armory<ARMORY_IDLE> {
    fn setup(self) -> impl Tick<Self> {
        Self::query()
            .inject_resources(*Tally::MUT)
            .filter(Armed::T)
            .map(panel_runs)
            .build()
    }
}

impl Setup for Armory<ARMORY_ARMED> {
    fn setup(self) -> impl Tick<Self> {
        Self::query()
            .inject_resources(*Armed::MUT & *Tally::MUT)
            .map(arm)
            .filter(Armed::T)
            .map(press_armed)
            .build()
    }
}

// A filter bean may keep its value: a system sets it, and the filter reads
// what the slot holds.
#[test]
fn a_kept_filter_bean_is_set_by_a_system() {
    // Nothing arms it: the value stays `false`.
    assert_eq!(trace_of::<Armory<ARMORY_IDLE>>(2), 0);

    // `arm` runs first, so the filtered system finds it `true`.
    assert_eq!(trace_of::<Armory<ARMORY_ARMED>>(1), PANEL_MARK);
}

fn ripen(args: (&mut Count, &mut Total)) {
    let (keys, _) = args;
    keys.0 = READY_AT;
}

impl Setup for Arena<ARENA_RIPEN> {
    fn setup(self) -> impl Tick<Self> {
        Self::query()
            .inject_resources(*Keys::MUT & *Tally::MUT)
            .filter(!Ripe::T)
            .map(ripen)
            .map(lamp_keys)
            .build()
    }
}

impl Setup for Arena<ARENA_TWO_FILTERS> {
    fn setup(self) -> impl Tick<Self> {
        Self::query()
            .inject_resources(*Keys::MUT & *Tally::MUT)
            .filter(!Ripe::T)
            .map(ripen)
            .filter(!Ripe::T)
            .map(lamp_keys)
            .build()
    }
}

// A filter is a check at one point of the flow: the systems under it run
// when it passed there. `ripen` makes `Ripe` true, and `lamp_keys` still
// runs: the filter passed before `ripen` changed its value.
#[test]
fn a_filter_is_a_check_at_one_point_of_the_flow() {
    assert_eq!(trace_of::<Arena<ARENA_RIPEN>>(1), LAMP_MARK);
}

// A system takes the view of its claim: `*Armed::T` is `&Flag`.
fn reads_armed(args: (&Flag, &mut Total)) {
    let (_, seen) = args;
    trace(seen, LAMP_MARK);
}

impl Setup for Armory<ARMORY_BLOCK> {
    fn setup(self) -> impl Tick<Self> {
        Self::query()
            .inject_resources(*Armed::T & *Tally::MUT)
            .filter(!Armed::T)
            .map(reads_armed)
            .map(reads_armed)
            .build()
    }
}

// The systems under one `.filter` are one block: the filter is read once
// and both run.
#[test]
fn systems_under_one_filter_are_one_block() {
    assert_eq!(
        trace_of::<Armory<ARMORY_BLOCK>>(1),
        LAMP_MARK * TRACE_BASE + LAMP_MARK
    );
}

// A second `.filter` is a second block: it reads the filter again.
#[test]
fn a_second_filter_reads_again() {
    assert_eq!(trace_of::<Arena<ARENA_TWO_FILTERS>>(1), 0);
}

// An empty block is discarded before its predicate needs a read-only view:
// the module builds and runs. The same filter with a system under it is
// `PipelineError<10>` (`errors.rs`).
#[test]
fn an_empty_filter_does_not_require_read_only_provides() {
    #[derive(Default, Module)]
    #[config(state = Virtual<Flag>)]
    #[provide(Keys::MUT)]
    struct Writes;
    impl Setup for Writes {
        fn setup(self) -> impl Tick<Self> {
            Self::query().init_state(|()| Flag(true)).build()
        }
    }

    #[derive(Default, Module)]
    #[provide(Writes::MUT)]
    struct Host;
    impl Setup for Host {
        fn setup(self) -> impl Tick<Self> {
            Self::query().filter(Writes::T).build()
        }
    }

    let mut instance = Host::init(()).expect("init succeeds");
    Host::emit((), &mut instance, ());
}

/// A module whose state holds a resource. It injects the tally, and its
/// destroy system traces there what it frees.
#[derive(Default, Module)]
#[config(state = Persist<Gpu>)]
#[inject(Tally::MUT)]
struct Lens;

/// A module whose state holds a resource and provides `Lens`, a child
/// that holds one too. `K` picks the pipeline.
#[derive(Default, Module)]
#[config(state = Persist<Gpu>)]
#[provide(Lens::MUT)]
#[inject(Tally::MUT)]
struct Rack<const K: u8>;

/// The resource `Lens` makes: one trace digit.
const LENS_MADE: u8 = 4;
/// The resource `Rack` makes: one trace digit.
const RACK_MADE: u8 = 5;

fn lens_boot(_: ()) -> Gpu {
    gpu(LENS_MADE)
}

fn rack_boot(_seen: &mut Total) -> Gpu {
    gpu(RACK_MADE)
}

/// Frees `gpu`: traces the device it names into the claimed tally.
fn free(gpu: &mut Gpu, seen: &mut Total) {
    trace(seen, device(gpu));
}

/// The trace of the devices `marks`, freed in that order.
fn freed(marks: &[u8]) -> u32 {
    marks
        .iter()
        .fold(0, |trace, mark| trace * TRACE_BASE + u32::from(*mark))
}

impl Setup for Lens {
    fn setup(self) -> impl Tick<Self> {
        Lens::query()
            .init_state(lens_boot)
            .inject_resources(*Tally::MUT)
            .release_state(free)
            .build()
    }
}

/// The pipeline of `destroy_runs_the_child_its_block_forwards`.
const RACK_FORWARDS: u8 = 0;
/// The pipeline of `a_child_no_destroy_block_forwards_is_not_destroyed`.
const RACK_SILENT: u8 = 1;

impl Setup for Rack<RACK_FORWARDS> {
    fn setup(self) -> impl Tick<Self> {
        Self::query()
            .inject_resources(*Tally::MUT)
            .init_state(rack_boot)
            .forward(Lens::MUT)
            .release_state(free)
            .filter(Destroy::ON)
            .forward(Lens::MUT)
            .build()
    }
}

impl Setup for Rack<RACK_SILENT> {
    fn setup(self) -> impl Tick<Self> {
        Self::query()
            .inject_resources(*Tally::MUT)
            .init_state(rack_boot)
            .forward(Lens::MUT)
            .release_state(free)
            .build()
    }
}

// The destroy system takes the value `init_state` made and the claim live
// at `.release_state`; it runs once, at `destroy`, not at `init` or
// `emit`. `Lens` replaces its claim between `.init_state` and
// `.release_state`.
#[test]
fn destroy_runs_the_destroy_system_over_the_state() {
    let mut tally = tally();
    let mut instance = Lens::init(&mut tally).expect("init succeeds");
    Lens::emit((), &mut instance, &mut tally);
    assert_eq!(take_trace(&mut tally), 0);
    Lens::destroy(instance, &mut tally);
    assert_eq!(take_trace(&mut tally), u32::from(LENS_MADE));
}

// `Destroy` is a filter: a `.forward` in its block destroys the child.
// The destroy system of the module runs after the block, so the child is
// destroyed while its parent still exists.
#[test]
fn destroy_runs_the_child_its_block_forwards() {
    let mut tally = tally();
    let instance = Rack::<RACK_FORWARDS>::init(&mut tally).expect("init succeeds");
    assert_eq!(take_trace(&mut tally), 0);
    Rack::<RACK_FORWARDS>::destroy(instance, &mut tally);
    assert_eq!(take_trace(&mut tally), freed(&[LENS_MADE, RACK_MADE]));
}

// Nothing is destroyed on its own: the pipeline names what is.
#[test]
fn a_child_no_destroy_block_forwards_is_not_destroyed() {
    let mut tally = tally();
    let instance = Rack::<RACK_SILENT>::init(&mut tally).expect("init succeeds");
    Rack::<RACK_SILENT>::destroy(instance, &mut tally);
    assert_eq!(take_trace(&mut tally), u32::from(RACK_MADE));
}

/// A child whose init fails: it holds a resource it never makes.
#[derive(Default, Module)]
#[config(state = Persist<Gpu>)]
#[inject(Tally::MUT)]
struct Fuse;

/// Provides `Lens`, which is made, then `Fuse`, which fails.
#[derive(Default, Module)]
#[config(state = Persist<Gpu>)]
#[provide(Lens::MUT, Fuse::MUT)]
#[inject(Tally::MUT)]
struct Bay;

/// The code `Fuse` fails with.
const FUSE_BLOWN: ErrorCode = ErrorCode(7);

fn fuse_boot(_: ()) -> Result<Gpu, ErrorCode> {
    Err(FUSE_BLOWN)
}

impl Setup for Fuse {
    fn setup(self) -> impl Tick<Self> {
        Fuse::query()
            .try_init_state(fuse_boot)
            .inject_resources(*Tally::MUT)
            .release_state(free)
            .build()
    }
}

impl Setup for Bay {
    fn setup(self) -> impl Tick<Self> {
        Bay::query()
            .inject_resources(*Tally::MUT)
            .init_state(rack_boot)
            .forward(Lens::MUT & Fuse::MUT)
            .release_state(free)
            .filter(Destroy::ON)
            .forward(Fuse::MUT & Lens::MUT)
            .build()
    }
}

// A module whose own init fails makes nothing: no destroy system runs.
#[test]
fn a_failed_init_returns_its_code() {
    let mut tally = tally();
    assert_eq!(Fuse::init(&mut tally).err(), Some(FUSE_BLOWN));
    assert_eq!(take_trace(&mut tally), 0);
}

// The code of a child comes out of the parent's `init`. The block of
// `Destroy` runs over what was made: the child that failed made nothing
// and is passed by, and the module follows its children.
#[test]
fn a_failed_child_destroys_what_was_made_before_it() {
    let mut tally = tally();
    assert_eq!(Bay::init(&mut tally).err(), Some(FUSE_BLOWN));
    assert_eq!(take_trace(&mut tally), freed(&[LENS_MADE, RACK_MADE]));
}

/// A second child that holds a resource, made after `Lens`.
#[derive(Default, Module)]
#[config(state = Persist<Gpu>)]
#[inject(Tally::MUT)]
struct Prism;

/// Provides `Lens`, then `Prism`: two children made in that order. `K`
/// picks the order its block of `Destroy` names them in.
#[derive(Default, Module)]
#[config(state = Persist<Gpu>)]
#[provide(Lens::MUT, Prism::MUT)]
#[inject(Tally::MUT)]
struct Bench<const K: u8>;

/// The resource `Prism` makes: one trace digit.
const PRISM_MADE: u8 = 6;

fn prism_boot(_: ()) -> Gpu {
    gpu(PRISM_MADE)
}

impl Setup for Prism {
    fn setup(self) -> impl Tick<Self> {
        Prism::query()
            .init_state(prism_boot)
            .inject_resources(*Tally::MUT)
            .release_state(free)
            .build()
    }
}

/// The pipeline of `destroy_follows_the_order_of_its_block`.
const BENCH_PRISM_FIRST: u8 = 0;
/// The pipeline of `the_pipeline_decides_which_child_is_destroyed_first`.
const BENCH_LENS_FIRST: u8 = 1;

impl Setup for Bench<BENCH_PRISM_FIRST> {
    fn setup(self) -> impl Tick<Self> {
        Self::query()
            .inject_resources(*Tally::MUT)
            .init_state(rack_boot)
            .forward(Lens::MUT & Prism::MUT)
            .release_state(free)
            .filter(Destroy::ON)
            .forward(Prism::MUT & Lens::MUT)
            .build()
    }
}

impl Setup for Bench<BENCH_LENS_FIRST> {
    fn setup(self) -> impl Tick<Self> {
        Self::query()
            .inject_resources(*Tally::MUT)
            .init_state(rack_boot)
            .forward(Lens::MUT & Prism::MUT)
            .release_state(free)
            .filter(Destroy::ON)
            .forward(Lens::MUT & Prism::MUT)
            .build()
    }
}

/// What `destroy` of a `Bench` pipeline frees, in order.
/// Generics: `M` a `Bench` pipeline.
fn bench_frees<M: Run<Injects = Mut<Tally>, State = Persist<Gpu>>>() -> u32 {
    let mut tally = tally();
    let instance = M::init(&mut tally).expect("init succeeds");
    M::destroy(instance, &mut tally);
    take_trace(&mut tally)
}

// The block of `Destroy` writes the order. Here the child made last goes
// first: one that injects the other still finds it.
#[test]
fn destroy_follows_the_order_of_its_block() {
    let order = freed(&[PRISM_MADE, LENS_MADE, RACK_MADE]);
    assert_eq!(bench_frees::<Bench<BENCH_PRISM_FIRST>>(), order);
}

// The same children, made in the same order, destroyed in the other one:
// the pipeline decides, not the order of init.
#[test]
fn the_pipeline_decides_which_child_is_destroyed_first() {
    let order = freed(&[LENS_MADE, PRISM_MADE, RACK_MADE]);
    assert_eq!(bench_frees::<Bench<BENCH_LENS_FIRST>>(), order);
}

/// Provides `Fuse`, which fails, then `Lens`, which is then not made.
#[derive(Default, Module)]
#[config(state = Persist<Gpu>)]
#[provide(Fuse::MUT, Lens::MUT)]
#[inject(Tally::MUT)]
struct Dock;

impl Setup for Dock {
    fn setup(self) -> impl Tick<Self> {
        Dock::query()
            .inject_resources(*Tally::MUT)
            .init_state(rack_boot)
            .forward(Fuse::MUT & Lens::MUT)
            .release_state(free)
            .filter(Destroy::ON)
            .forward(Lens::MUT & Fuse::MUT)
            .build()
    }
}

// A child that stands after the one that failed was not made: the block
// of `Destroy` names it, and it is passed by. The module, made first, is
// destroyed.
#[test]
fn a_failed_child_leaves_the_children_after_it_alone() {
    let mut tally = tally();
    assert_eq!(Dock::init(&mut tally).err(), Some(FUSE_BLOWN));
    assert_eq!(take_trace(&mut tally), u32::from(RACK_MADE));
}

thread_local! {
    /// What was destroyed on the thread of a test, oldest first, as
    /// decimal digits.
    static PORTS_FREED: Cell<u32> = const { Cell::new(0) };
}

/// A child that holds a resource and injects nothing. `D` is the device it
/// makes; its destroy system traces that digit.
#[derive(Default, Module)]
#[config(state = Persist<Gpu>)]
struct Port<const D: u8>;

const PORT_A: u8 = 1;
const PORT_B: u8 = 2;
const PORT_C: u8 = 3;
const PORT_D: u8 = 7;
/// The port whose init fails.
const PORT_BROKEN: u8 = 9;
/// The digit the system under `Destroy` of `Quad` and of `Jam` traces.
const PORTS_CLOSED: u8 = 8;

type PortA = Port<PORT_A>;
type PortB = Port<PORT_B>;
type PortC = Port<PORT_C>;
type PortD = Port<PORT_D>;
type PortBroken = Port<PORT_BROKEN>;

fn port_boot<const D: u8>((): ()) -> Result<Gpu, ErrorCode> {
    if D == PORT_BROKEN {
        Err(FUSE_BLOWN)
    } else {
        Ok(gpu(D))
    }
}

fn port_free(gpu: &mut Gpu, (): ()) {
    PORTS_FREED.set(PORTS_FREED.get() * TRACE_BASE + device(gpu));
}

fn ports_closed((): ()) {
    PORTS_FREED.set(PORTS_FREED.get() * TRACE_BASE + u32::from(PORTS_CLOSED));
}

impl<const D: u8> Setup for Port<D> {
    fn setup(self) -> impl Tick<Self> {
        Self::query()
            .try_init_state(port_boot::<D>)
            .release_state(port_free)
            .build()
    }
}

/// Provides four ports and keeps no state: its block of `Destroy` holds
/// the ports in an order of its own, and a system.
#[derive(Default, Module)]
#[provide(PortA::MUT, PortB::MUT, PortC::MUT, PortD::MUT)]
struct Quad;

/// Provides three ports and a fourth whose init fails. Its block of
/// `Destroy` holds a system too.
#[derive(Default, Module)]
#[provide(PortA::MUT, PortB::MUT, PortC::MUT, PortBroken::MUT)]
struct Jam;

impl Setup for Quad {
    fn setup(self) -> impl Tick<Self> {
        Self::query()
            .forward(PortA::MUT & PortB::MUT & PortC::MUT & PortD::MUT)
            .filter(Destroy::ON)
            .forward(PortB::MUT & PortD::MUT & PortA::MUT & PortC::MUT)
            .map(ports_closed)
            .build()
    }
}

impl Setup for Jam {
    fn setup(self) -> impl Tick<Self> {
        Self::query()
            .forward(PortA::MUT & PortB::MUT & PortC::MUT & PortBroken::MUT)
            .filter(Destroy::ON)
            .forward(PortB::MUT & PortBroken::MUT & PortC::MUT & PortA::MUT)
            .map(ports_closed)
            .build()
    }
}

// A module with no resource: its block of `Destroy` is a block like any
// other. The children go in the order written, which is neither the order
// of init nor its reverse, and the system under the filter runs at its
// place: when the instance is destroyed, and at no emit.
#[test]
fn a_destroy_block_runs_its_entries_in_the_order_written() {
    PORTS_FREED.set(0);
    let mut instance = Quad::init(()).expect("init succeeds");
    Quad::emit((), &mut instance, ());
    assert_eq!(PORTS_FREED.get(), 0);
    Quad::destroy(instance, ());
    let order = freed(&[PORT_B, PORT_D, PORT_A, PORT_C, PORTS_CLOSED]);
    assert_eq!(PORTS_FREED.get(), order);
}

// The fourth child fails. The rollback follows the block of `Destroy`
// over the three that were made, in the order the block names them, and
// passes by the one that failed. The module itself was made, so the system
// of its block runs too.
#[test]
fn a_rollback_follows_the_destroy_block_over_the_children_made() {
    PORTS_FREED.set(0);
    assert_eq!(Jam::init(()).err(), Some(FUSE_BLOWN));
    let order = freed(&[PORT_B, PORT_C, PORT_A, PORTS_CLOSED]);
    assert_eq!(PORTS_FREED.get(), order);
}
