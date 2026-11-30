//! Operators: a bean with a pipeline of its own, applied by a module that
//! holds the beans it uses and keeps no slot for it.

#![forbid(unsafe_code)]
#![allow(missing_docs)]

use std::sync::atomic::{AtomicU32, Ordering};

use ph_beans::{
    Applied, ApplyStep, Bit, Destroy, EventBuf, EventInfo, EventReg, Init, Marker, NoState,
    Operator, Persist, Query, Run, Setup, Slot, SlotOf, Tick, impl_bean,
};
use ph_derive::{Module, Property};

/// What `Visual` keeps. Its writes are counted, so a filter can wait on
/// them with `Visual::MUT`.
#[derive(Default, Property)]
#[primitive(tracked = true)]
struct Alpha(u32);

/// A number the test reads back.
#[derive(Default, Property)]
struct Num(u32);

#[derive(Default, Module)]
#[config(state = Persist<Alpha>)]
struct Visual;

#[derive(Default, Module)]
#[config(state = Persist<Num>)]
struct Out;

/// Registry of the two events used here.
struct Events;

#[derive(Default, Module)]
#[config(state = NoState)]
struct Frame;

#[derive(Default, Module)]
#[config(state = NoState)]
struct Resize;

impl EventInfo for Frame {
    type Parents = ();
    type Reg = Events;
    type Slot = Bit<0>;
}

impl SlotOf<Events> for Bit<0> {
    type Owner = Frame;
}

impl EventInfo for Resize {
    type Parents = ();
    type Reg = Events;
    type Slot = Bit<1>;
}

impl SlotOf<Events> for Bit<1> {
    type Owner = Resize;
}

/// A slot of `Out` the test owns and lends.
fn out() -> Slot<Out> {
    Slot::new(Out, Persist::new(Num(0)))
}

/// Writes `Visual` and adds what it wrote to `Out`.
#[derive(Default)]
struct Fade;

impl_bean!(
    name = Fade,
    provides = (),
    injects = (Visual::MUT, Out::MUT),
    state = NoState,
);

fn fade(args: (&mut Alpha, &mut Num)) {
    let (alpha, out) = args;
    alpha.0 += 1;
    out.0 += alpha.0;
}

impl Operator for Fade {
    fn setup(self) -> impl Tick<Self> {
        Self::query()
            .inject_resources(*Visual::MUT & *Out::MUT)
            .map(fade)
            .build()
    }
}

/// The name of `Fade` in a pipeline.
trait DoFade: Sized {
    fn fade(self) -> <Self as ApplyStep<Fade>>::Out
    where
        Self: ApplyStep<Fade>,
    {
        ApplyStep::apply(self, Fade)
    }
}

// Generics: `E` event, `C` context.
impl<E, C> DoFade for Init<E, C> {}

/// Provides `Visual`, injects `Out`. It has no slot for `Fade`.
#[derive(Default)]
struct App;

impl_bean!(
    name = App,
    provides = (Visual::MUT),
    injects = (Out::MUT),
    state = NoState,
    operators = (Fade),
);

impl Setup for App {
    fn setup(self) -> impl Tick<Self> {
        // `Fade` writes: the second one waits on what the first wrote.
        Self::query().fade().filter(Visual::MUT).fade().build()
    }
}

/// What `fade` leaves in `Out` when applied once: alpha is 1.
const FADED_ONCE: u32 = 1;
/// What `fade` leaves in `Out` when applied twice: alpha is 1, then 2.
const FADED_TWICE: u32 = 3;

/// Holds the same two beans in another order, both as provides.
#[derive(Default)]
struct Other;

impl_bean!(
    name = Other,
    provides = (Out::MUT, Visual::MUT),
    injects = (),
    state = NoState,
    operators = (Fade),
);

/// How often `check` ran: `Other` injects nothing, so the test has no slot
/// of its own to read.
static CHECKED: AtomicU32 = AtomicU32::new(0);

fn check(out: &mut Num) {
    CHECKED.fetch_add(1, Ordering::Relaxed);
    assert_eq!(out.0, FADED_ONCE);
}

impl Setup for Other {
    fn setup(self) -> impl Tick<Self> {
        Self::query()
            .apply(Fade)
            .filter(Visual::MUT)
            .inject_resources(*Out::MUT)
            .map(check)
            .build()
    }
}

/// How often `check` runs in one emit of `Other`.
const CHECKED_ONCE: u32 = 1;

// One operator runs in two modules that hold its beans in different places:
// a provide and an inject in one, two provides in another order in the
// other. One applies it by its name, the other with the step.
#[test]
fn an_operator_runs_in_every_module_that_holds_what_it_uses() {
    let mut out = out();
    let mut instance = App::init(&mut out).expect("init succeeds");
    App::emit((), &mut instance, &mut out);
    assert_eq!(out.state.0, FADED_TWICE);

    let mut other = Other::init(()).expect("init succeeds");
    Other::emit((), &mut other, ());
    assert_eq!(CHECKED.load(Ordering::Relaxed), CHECKED_ONCE);
}

// An operator is a bean with a pipeline: it is run alone as a module is.
#[test]
fn an_operator_is_tested_without_a_host() {
    let mut visual = Slot::new(Visual, Persist::new(Alpha(0)));
    let mut out = out();
    let mut instance = Fade::init((&mut visual, &mut out)).expect("init succeeds");
    Fade::emit((), &mut instance, (&mut visual, &mut out));
    Fade::emit((), &mut instance, (&mut visual, &mut out));
    assert_eq!(out.state.0, FADED_TWICE);
}

// The entry of an operator stores nothing: the pipeline of its host is
// zero-sized, as with systems alone.
#[test]
fn an_applied_operator_stores_nothing() {
    assert_eq!(size_of::<Applied<Fade, App>>(), 0);
    assert_eq!(size_of_val(&App.setup()), 0);
}

/// Writes `Visual` on `Frame`.
#[derive(Default)]
struct Blink;

impl_bean!(
    name = Blink,
    provides = (),
    injects = (Visual::MUT, Out::MUT),
    state = NoState,
);

impl EventReg for Blink {
    type Reg = Events;
}

fn blink(args: (&mut Alpha, &mut Num)) {
    let (alpha, _out) = args;
    alpha.0 += 1;
}

impl Operator for Blink {
    fn setup(self) -> impl Tick<Self> {
        Self::query()
            .filter(Frame::ON)
            .inject_resources(*Visual::MUT & *Out::MUT)
            .map(blink)
            .build()
    }
}

/// Applies `Blink`, then waits on what it wrote.
#[derive(Default)]
struct Stage;

impl_bean!(
    name = Stage,
    provides = (Visual::MUT),
    injects = (Out::MUT),
    state = NoState,
    operators = (Blink),
);

impl EventReg for Stage {
    type Reg = Events;
}

/// What `after` adds to `Out`.
const AFTER: u32 = 100;
/// What one `Frame` adds to `Out` under `Stage`: `after`, once.
const PER_FRAME: u32 = AFTER;

fn after(out: &mut Num) {
    out.0 += AFTER;
}

impl Setup for Stage {
    fn setup(self) -> impl Tick<Self> {
        // The wait is a scan of `Visual`: `after` runs when the operator wrote it.
        Self::query()
            .apply(Blink)
            .filter(Visual::MUT)
            .inject_resources(*Out::MUT)
            .map(after)
            .build()
    }
}

// The filters of an operator are blocks of its own pipeline: the host names
// no event and still runs on `Frame`. What the operator wrote is seen after
// it: the host's scan passes when the operator ran and not otherwise.
#[test]
fn a_host_waits_on_what_an_operator_wrote() {
    let mut out = out();
    let mut instance = Stage::init(&mut out).expect("init succeeds");

    Stage::emit(Frame::ON, &mut instance, &mut out);
    assert_eq!(out.state.0, PER_FRAME);

    Stage::emit(Resize::ON, &mut instance, &mut out);
    assert_eq!(out.state.0, PER_FRAME);

    Stage::emit(Frame::ON, &mut instance, &mut out);
    assert_eq!(out.state.0, 2 * PER_FRAME);
}

/// Reads `Visual`. It writes nothing.
#[derive(Default)]
struct Peek;

impl_bean!(
    name = Peek,
    provides = (),
    injects = (Visual::T),
    state = NoState,
);

/// How often `peek` ran.
static PEEKS: AtomicU32 = AtomicU32::new(0);

fn peek(_alpha: &Alpha) {
    PEEKS.fetch_add(1, Ordering::Relaxed);
}

impl Operator for Peek {
    fn setup(self) -> impl Tick<Self> {
        Self::query().inject_resources(*Visual::T).map(peek).build()
    }
}

/// Writes `Visual`.
#[derive(Default)]
struct Paint;

impl_bean!(
    name = Paint,
    provides = (),
    injects = (Visual::MUT),
    state = NoState,
);

fn paint(alpha: &mut Alpha) {
    alpha.0 += 1;
}

impl Operator for Paint {
    fn setup(self) -> impl Tick<Self> {
        Self::query()
            .inject_resources(*Visual::MUT)
            .map(paint)
            .build()
    }
}

/// Reads `Visual`, writes `Out`.
#[derive(Default)]
struct Show;

impl_bean!(
    name = Show,
    provides = (),
    injects = (Visual::T, Out::MUT),
    state = NoState,
);

fn show(args: (&Alpha, &mut Num)) {
    let (alpha, out) = args;
    out.0 += alpha.0 + 1;
}

impl Operator for Show {
    fn setup(self) -> impl Tick<Self> {
        Self::query()
            .inject_resources(*Visual::T & *Out::MUT)
            .map(show)
            .build()
    }
}

/// One trait names several operators.
trait Draw: Sized {
    fn peek(self) -> <Self as ApplyStep<Peek>>::Out
    where
        Self: ApplyStep<Peek>,
    {
        ApplyStep::apply(self, Peek)
    }

    fn paint(self) -> <Self as ApplyStep<Paint>>::Out
    where
        Self: ApplyStep<Paint>,
    {
        ApplyStep::apply(self, Paint)
    }

    fn show(self) -> <Self as ApplyStep<Show>>::Out
    where
        Self: ApplyStep<Show>,
    {
        ApplyStep::apply(self, Show)
    }
}

// Generics: `E` event, `C` context.
impl<E, C> Draw for Init<E, C> {}

/// Holds `Visual` under `MUT`: the writer fits, and so do the readers.
#[derive(Default)]
struct Wide;

impl_bean!(
    name = Wide,
    provides = (Visual::MUT),
    injects = (Out::MUT),
    state = NoState,
    operators = (Peek, Paint, Show),
);

impl Setup for Wide {
    fn setup(self) -> impl Tick<Self> {
        // Two readers in a row, the writer, a wait on what it wrote, a reader.
        Self::query()
            .peek()
            .peek()
            .paint()
            .filter(Visual::MUT)
            .show()
            .build()
    }
}

/// What `show` adds to `Out` after one `paint`.
const SHOWN_PAINTED: u32 = 2;
/// What `show` adds to `Out` when nothing was painted.
const SHOWN_BLANK: u32 = 1;

/// How often `peek` runs in one emit of `Wide`: it applies `Peek` twice.
const PEEKED_TWICE: u32 = 2;

// A bean that holds `Visual` under `MUT` lends it to an operator that reads
// it and to one that writes it. Readers follow each other at once; after
// the writer the next operator waits.
#[test]
fn a_bean_under_mut_lends_to_a_reader_and_to_a_writer() {
    let mut out = out();
    let mut instance = Wide::init(&mut out).expect("init succeeds");
    Wide::emit((), &mut instance, &mut out);
    assert_eq!(PEEKS.load(Ordering::Relaxed), PEEKED_TWICE);
    assert_eq!(out.state.0, SHOWN_PAINTED);
}

/// Holds `Visual` under `T`: only a reader fits.
#[derive(Default)]
struct Narrow;

impl_bean!(
    name = Narrow,
    provides = (Visual::T),
    injects = (Out::MUT),
    state = NoState,
    operators = (Show),
);

impl Setup for Narrow {
    fn setup(self) -> impl Tick<Self> {
        Self::query().show().build()
    }
}

// A bean that holds `Visual` under `T` lends it to an operator that reads it.
#[test]
fn a_bean_under_t_lends_to_a_reader() {
    let mut out = out();
    let mut instance = Narrow::init(&mut out).expect("init succeeds");
    Narrow::emit((), &mut instance, &mut out);
    assert_eq!(out.state.0, SHOWN_BLANK);
}

/// Reads `Visual` under a filter of its own, on `Resize`.
#[derive(Default)]
struct Probe;

impl_bean!(
    name = Probe,
    provides = (),
    injects = (Visual::T),
    state = NoState,
);

impl EventReg for Probe {
    type Reg = Events;
}

/// How often `probe` ran.
static PROBES: AtomicU32 = AtomicU32::new(0);

fn probe(_alpha: &Alpha) {
    PROBES.fetch_add(1, Ordering::Relaxed);
}

impl Operator for Probe {
    fn setup(self) -> impl Tick<Self> {
        Self::query()
            .filter(Resize::ON)
            .inject_resources(*Visual::T)
            .map(probe)
            .build()
    }
}

/// Applies `Probe` under `Frame`, then runs a system of its own.
#[derive(Default)]
struct Screen;

impl_bean!(
    name = Screen,
    provides = (Visual::MUT),
    injects = (Out::MUT),
    state = NoState,
    operators = (Probe),
);

impl EventReg for Screen {
    type Reg = Events;
}

impl Setup for Screen {
    fn setup(self) -> impl Tick<Self> {
        Self::query()
            .filter(Frame::ON)
            .apply(Probe)
            .inject_resources(*Out::MUT)
            .map(after)
            .build()
    }
}

/// `probe` did not run.
const NEVER_PROBED: u32 = 0;

// After an operator the host is under the filter it had before it: `after`
// runs on `Frame`, not on the `Resize` the operator filters on. The
// operator stands in the host's block, so `Resize` does not reach it.
#[test]
fn after_an_operator_the_host_is_under_the_filter_it_had() {
    let mut out = out();
    let mut instance = Screen::init(&mut out).expect("init succeeds");

    Screen::emit(Frame::ON, &mut instance, &mut out);
    assert_eq!(out.state.0, AFTER);

    Screen::emit(Resize::ON, &mut instance, &mut out);
    assert_eq!(out.state.0, AFTER);

    Screen::emit(Frame::ON, &mut instance, &mut out);
    assert_eq!(out.state.0, 2 * AFTER);
    assert_eq!(PROBES.load(Ordering::Relaxed), NEVER_PROBED);
}

/// An event that takes deferred events: its state holds the buffer.
#[derive(Default, Module)]
#[config(state = Persist<EventBuf>)]
struct Pulse;

/// An event under `Pulse`.
#[derive(Default, Module)]
#[config(state = NoState)]
struct Beat;

impl EventInfo for Pulse {
    type Parents = ();
    type Reg = Events;
    type Slot = Bit<2>;
}

impl SlotOf<Events> for Bit<2> {
    type Owner = Pulse;
}

impl EventInfo for Beat {
    type Parents = Pulse;
    type Reg = Events;
    type Slot = Bit<3>;
}

impl SlotOf<Events> for Bit<3> {
    type Owner = Beat;
}

/// Counts in `Out` on `Beat` under `Pulse`.
#[derive(Default)]
struct Late;

impl_bean!(
    name = Late,
    provides = (),
    injects = (Out::MUT),
    state = NoState,
);

impl EventReg for Late {
    type Reg = Events;
}

fn count(out: &mut Num) {
    out.0 += 1;
}

impl Operator for Late {
    fn setup(self) -> impl Tick<Self> {
        Self::query()
            .filter(Pulse::ON[Beat::ON])
            .inject_resources(*Out::MUT)
            .map(count)
            .build()
    }
}

/// Provides the scope event `Pulse`, applies `Late` under it, and declares
/// the deferred path the operator filters on.
#[derive(Default)]
struct Clock;

impl_bean!(
    name = Clock,
    provides = (Pulse::MUT),
    injects = (Out::MUT),
    state = NoState,
    operators = (Late),
);

impl EventReg for Clock {
    type Reg = Events;
}

impl Setup for Clock {
    fn setup(self) -> impl Tick<Self> {
        Self::query()
            .filter(Pulse::ON)
            .apply(Late)
            .emit(Pulse::ON[Beat::ON])
            .build()
    }
}

/// What `count` leaves in `Out` after it ran once.
const COUNTED_ONCE: u32 = 1;
/// What `Out` holds before a system writes it.
const UNWRITTEN: u32 = 0;

// A deferred event goes down to an operator as it does to a child: the
// module's block is on its path, so the operator is entered and tests the
// same path against its own filter. The direct `Pulse` does not match that
// filter, so only the deferred `Pulse[Beat]` runs the system, once.
#[test]
fn a_deferred_event_reaches_an_operator() {
    let mut out = out();
    let mut instance = Clock::init(&mut out).expect("init succeeds");

    Clock::defer(Pulse::ON[Beat::ON], &mut instance);
    assert_eq!(out.state.0, UNWRITTEN);

    Clock::emit(Pulse::ON, &mut instance, &mut out);
    assert_eq!(out.state.0, COUNTED_ONCE);

    Clock::emit(Pulse::ON, &mut instance, &mut out);
    assert_eq!(out.state.0, COUNTED_ONCE);
}

/// Adds [`SWEPT`] to `Out` when its host is destroyed.
#[derive(Default)]
struct Sweep;

impl_bean!(
    name = Sweep,
    provides = (),
    injects = (Out::MUT),
    state = NoState,
);

/// What `sweep` adds to `Out`.
const SWEPT: u32 = 7;

fn sweep(out: &mut Num) {
    out.0 += SWEPT;
}

impl Operator for Sweep {
    fn setup(self) -> impl Tick<Self> {
        Self::query()
            .filter(Destroy::ON)
            .inject_resources(*Out::MUT)
            .map(sweep)
            .build()
    }
}

/// Applies `Sweep` in its block of `Destroy`.
#[derive(Default)]
struct Room;

impl_bean!(
    name = Room,
    provides = (),
    injects = (Out::MUT),
    state = NoState,
    operators = (Sweep),
);

impl Setup for Room {
    fn setup(self) -> impl Tick<Self> {
        Self::query().filter(Destroy::ON).apply(Sweep).build()
    }
}

// `Destroy` reaches an operator as it reaches a forwarded child: applied in
// a block of `Destroy`, the operator runs its own blocks of `Destroy`, and
// no emit runs them.
#[test]
fn an_operator_in_a_block_of_destroy_runs_its_blocks_of_destroy() {
    let mut out = out();
    let mut instance = Room::init(&mut out).expect("init succeeds");

    Room::emit((), &mut instance, &mut out);
    assert_eq!(out.state.0, UNWRITTEN);

    Room::destroy(instance, &mut out);
    assert_eq!(out.state.0, SWEPT);
}
