//! Beans and properties declared with the derives, used as a module uses
//! them: a pipeline is built, an instance is made, and what it wrote is read.

#![forbid(unsafe_code)]
#![allow(missing_docs)]

use std::sync::atomic::{AtomicU32, Ordering};

use ph_beans::{Marker, Persist, Query, Run, Setup, Slot, Tick};
use ph_derive::{Module, Property};

/// A number a system writes.
#[derive(Default, Property)]
struct Num(u32);

/// A number whose writes are counted, so a filter can scan them.
#[derive(Default, Property)]
#[primitive(tracked = true)]
struct Step(u32);

#[derive(Default, Module)]
#[config(state = Persist<Num>)]
struct First;

#[derive(Default, Module)]
#[config(state = Persist<Num>)]
struct Second;

#[derive(Default, Module)]
#[config(state = Persist<Num>)]
struct Third;

#[derive(Default, Module)]
#[config(state = Persist<Num>)]
struct Fourth;

#[derive(Default, Module)]
#[config(state = Persist<Step>)]
struct Clock;

/// The bean every module here injects: the test reads what was written.
#[derive(Default, Module)]
#[config(state = Persist<Num>)]
struct Out;

/// What `Out` holds before a module writes it.
const UNWRITTEN: u32 = 0;

/// A slot of `Out` the test owns and lends.
fn out() -> Slot<Out> {
    Slot::new(Out, Persist::new(Num(UNWRITTEN)))
}

const FIRST: u32 = 1;
const SECOND: u32 = 20;
const THIRD: u32 = 300;
const FOURTH: u32 = 4000;

/// A module at the limit: four provided beans.
#[derive(Default, Module)]
#[provide(First::MUT, Second::MUT, Third::MUT, Fourth::MUT)]
struct Four;

/// What a system of `Four` sees: its four beans, in the order it lists them.
type FourSeen<'a> = (((&'a mut Num, &'a mut Num), &'a mut Num), &'a mut Num);

fn fill(args: FourSeen<'_>) {
    let (((first, second), third), fourth) = args;
    first.0 = FIRST;
    second.0 = SECOND;
    third.0 = THIRD;
    fourth.0 = FOURTH;
}

/// How many times `read_back` ran: `Four` injects nothing, so the test has
/// no slot of its own to read.
static READ_BACK: AtomicU32 = AtomicU32::new(0);

/// Reads back what `fill` wrote: each bean kept its own value.
fn read_back(args: FourSeen<'_>) {
    let (((first, second), third), fourth) = args;
    READ_BACK.fetch_add(1, Ordering::Relaxed);
    assert_eq!(
        [first.0, second.0, third.0, fourth.0],
        [FIRST, SECOND, THIRD, FOURTH]
    );
}

impl Setup for Four {
    fn setup(self) -> impl Tick<Self> {
        Self::query()
            .inject_resources(*First::MUT & *Second::MUT & *Third::MUT & *Fourth::MUT)
            .map(fill)
            .map(read_back)
            .build()
    }
}

// Each bean has its own slot: four different writes are read back as four
// different values.
#[test]
fn a_derived_module_of_four_beans_keeps_each_bean_apart() {
    let mut instance = Four::init(()).expect("init succeeds");
    Four::emit((), &mut instance, ());
    assert_eq!(READ_BACK.load(Ordering::Relaxed), 1);
}

/// A generic module: the derive carries its parameter.
#[derive(Default, Module)]
#[provide(First::MUT)]
#[inject(Out::MUT)]
struct Kit<const K: u32>;

const KIT: u32 = 7;

fn mark(args: (&mut Num, &mut Num)) {
    let (first, out) = args;
    first.0 = KIT;
    out.0 = first.0;
}

impl Setup for Kit<KIT> {
    fn setup(self) -> impl Tick<Self> {
        Self::query()
            .inject_resources(*First::MUT & *Out::MUT)
            .map(mark)
            .build()
    }
}

#[test]
fn a_derived_generic_module_runs() {
    let mut out = out();
    let mut instance = Kit::<KIT>::init(&mut out).expect("init succeeds");
    Kit::<KIT>::emit((), &mut instance, &mut out);
    assert_eq!(out.state.0, KIT);
}

/// A module that scans the changes of a tracked property.
#[derive(Default, Module)]
#[provide(Clock::MUT)]
#[inject(Out::MUT)]
struct Watch;

fn tick(args: (&mut Step, &mut Num)) {
    let (step, _) = args;
    step.0 += 1;
}

fn seen(out: &mut Num) {
    out.0 += 1;
}

impl Setup for Watch {
    fn setup(self) -> impl Tick<Self> {
        Self::query()
            .inject_resources(*Clock::MUT & *Out::MUT)
            .map(tick)
            .filter(Clock::MUT)
            .inject_resources(*Out::MUT)
            .map(seen)
            .build()
    }
}

const EMITS: u32 = 3;

// `tracked = true` counts the writes: the filter passes once per emit that
// wrote the clock.
#[test]
fn a_filter_scans_the_writes_of_a_derived_tracked_property() {
    let mut out = out();
    let mut instance = Watch::init(&mut out).expect("init succeeds");
    for _ in 0..EMITS {
        Watch::emit((), &mut instance, &mut out);
    }
    assert_eq!(out.state.0, EMITS);
}

/// A resource: its pipeline says how its handle is destroyed.
#[derive(Default, Module)]
#[config(state = Persist<Num>)]
#[inject(Out::MUT)]
struct Device;

const OPENED: u32 = 42;

fn open(_out: &mut Num) -> Num {
    Num(OPENED)
}

// The handle `init` opened is the one `destroy` closes.
fn close(handle: &mut Num, out: &mut Num) {
    out.0 = handle.0;
}

impl Setup for Device {
    fn setup(self) -> impl Tick<Self> {
        Self::query()
            .inject_resources(*Out::MUT)
            .init_state(open)
            .release_state(close)
            .build()
    }
}

// `.release_state` stores the destroy system of a resource: it runs at
// `destroy`, over the handle `init` opened.
#[test]
fn a_derived_resource_is_freed_at_destroy() {
    let mut out = out();
    let instance = Device::init(&mut out).expect("init succeeds");
    assert_eq!(out.state.0, UNWRITTEN);
    Device::destroy(instance, &mut out);
    assert_eq!(out.state.0, OPENED);
}
