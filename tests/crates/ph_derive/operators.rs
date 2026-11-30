//! Operators declared with the derives: `type = operator`, `#[operators(…)]`
//! on the bean that applies them, and a name from `#[alias]`.

#![forbid(unsafe_code)]
#![allow(missing_docs)]

use std::marker::PhantomData;
use std::sync::atomic::{AtomicU32, Ordering};

use ph_beans::{
    Bit, EventInfo, EventReg, Marker, On, Operator, Persist, Query, Run, Setup, Slot, SlotOf, Tick,
};
use ph_derive::{Module, Property, alias};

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
struct Frame;

#[derive(Default, Module)]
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

/// What a bean holds before a system writes it.
const UNWRITTEN: u32 = 0;

/// A slot of `Out` the test owns and lends.
fn out() -> Slot<Out> {
    Slot::new(Out, Persist::new(Num(UNWRITTEN)))
}

/// Writes `Visual` and adds what it wrote to `Out`.
#[derive(Default, Module)]
#[config(type = operator)]
#[inject(Visual::MUT, Out::MUT)]
struct Fade;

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
#[alias]
trait DoFade {
    fn fade(self) -> Fade {
        Fade
    }
}

/// Provides `Visual`, injects `Out`. It has no slot for `Fade`.
#[derive(Default, Module)]
#[provide(Visual::MUT)]
#[inject(Out::MUT)]
#[operators(Fade)]
struct App;

impl Setup for App {
    fn setup(self) -> impl Tick<Self> {
        // `Fade` writes: the second one waits on what the first wrote.
        Self::query().fade().filter(Visual::MUT).fade().build()
    }
}

/// What `fade` leaves in `Out` when applied twice: alpha is 1, then 2.
const FADED_TWICE: u32 = 3;

// A derived operator is applied by its name in a derived module that
// declares it.
#[test]
fn a_derived_operator_is_applied_by_its_name() {
    let mut out = out();
    let mut instance = App::init(&mut out).expect("init succeeds");
    App::emit((), &mut instance, &mut out);
    assert_eq!(out.state.0, FADED_TWICE);
}

/// Writes `Visual`.
#[derive(Default, Module)]
#[config(type = operator)]
#[inject(Visual::MUT)]
struct Paint;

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
#[derive(Default, Module)]
#[config(type = operator)]
#[inject(Visual::T, Out::MUT)]
struct Show;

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
#[alias]
trait Draw {
    fn paint(self) -> Paint {
        Paint
    }

    fn show(self) -> Show {
        Show
    }
}

/// Declares two operators and applies both.
#[derive(Default, Module)]
#[provide(Visual::MUT)]
#[inject(Out::MUT)]
#[operators(Paint, Show)]
struct Wide;

impl Setup for Wide {
    fn setup(self) -> impl Tick<Self> {
        Self::query().paint().filter(Visual::MUT).show().build()
    }
}

/// What `show` adds to `Out` after one `paint`.
const SHOWN_PAINTED: u32 = 2;

// A bean lists several operators, and one trait gives them their names.
#[test]
fn a_bean_declares_several_operators() {
    let mut out = out();
    let mut instance = Wide::init(&mut out).expect("init succeeds");
    Wide::emit((), &mut instance, &mut out);
    assert_eq!(out.state.0, SHOWN_PAINTED);
}

/// Counts in `Out` under the filter its host names.
/// Generics: `F` the filter.
#[derive(Module)]
#[config(type = operator)]
#[inject(Out::MUT)]
struct CountOn<F: 'static> {
    _markers: PhantomData<F>,
}

// Generics: `F` the filter.
impl<F: 'static> Default for CountOn<F> {
    fn default() -> Self {
        Self { _markers: PhantomData }
    }
}

impl EventReg for CountOn<On<Frame, ()>> {
    type Reg = Events;
}

fn count(out: &mut Num) {
    out.0 += 1;
}

impl Operator for CountOn<On<Frame, ()>> {
    fn setup(self) -> impl Tick<Self> {
        Self::query()
            .filter(Frame::ON)
            .inject_resources(*Out::MUT)
            .map(count)
            .build()
    }
}

/// The name of `CountOn`: its argument reaches the operator as a type.
#[alias]
trait DoCountOn {
    fn count_on<F: 'static>(self, _filter: F) -> CountOn<F> {
        CountOn::default()
    }
}

/// Applies the operator with the filter `Frame::ON`.
#[derive(Default, Module)]
#[inject(Out::MUT)]
#[operators(CountOn<On<Frame, ()>>)]
struct Meter;

impl EventReg for Meter {
    type Reg = Events;
}

impl Setup for Meter {
    fn setup(self) -> impl Tick<Self> {
        Self::query().count_on(Frame::ON).build()
    }
}

/// What `count` leaves in `Out` after one emit of `Frame`.
const COUNTED_ONCE: u32 = 1;

// An argument of a named step picks the operator: the bean declares the
// operator with that argument, and it runs under the filter it names.
#[test]
fn an_argument_of_a_named_step_picks_the_operator() {
    let mut out = out();
    let mut instance = Meter::init(&mut out).expect("init succeeds");

    Meter::emit(Frame::ON, &mut instance, &mut out);
    assert_eq!(out.state.0, COUNTED_ONCE);

    Meter::emit(Resize::ON, &mut instance, &mut out);
    assert_eq!(out.state.0, COUNTED_ONCE);
}

/// How often `seen` ran.
static SEEN: AtomicU32 = AtomicU32::new(0);

/// Reads `Visual`. It writes nothing.
#[derive(Default, Module)]
#[config(type = operator)]
#[inject(Visual::T)]
struct Peek;

fn seen(_alpha: &Alpha) {
    SEEN.fetch_add(1, Ordering::Relaxed);
}

impl Operator for Peek {
    fn setup(self) -> impl Tick<Self> {
        Self::query().inject_resources(*Visual::T).map(seen).build()
    }
}

/// How often `seen` ran after one emit.
const SEEN_ONCE: u32 = 1;

// A derived operator is a bean with a pipeline: it runs alone.
#[test]
fn a_derived_operator_runs_without_a_host() {
    let visual = Slot::new(Visual, Persist::new(Alpha(UNWRITTEN)));
    let mut instance = Peek::init(&visual).expect("init succeeds");
    Peek::emit((), &mut instance, &visual);
    assert_eq!(SEEN.load(Ordering::Relaxed), SEEN_ONCE);
}
