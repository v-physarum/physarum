//! PERF-1 probe: release assembly of `Run::emit` (`docs/performance.md`).
//!
//! `First` and `Second` hold the `u32` property `Word`. Each system writes
//! its own constant, so every store in the assembly names the system that
//! made it.
//!
//! The probe is compiled with `ph_beans` and `ph_derive`: beans and properties
//! are declared with the derives of `ph_derive`. An event has no macro:
//! `EventInfo`, `SlotOf` and `EventReg` are by hand.

#![allow(unused)]

use ph_beans::{
    Bit, EventBuf, EventInfo, EventReg, Filter, Info, Marker, No, NoState, Nested, Owned, Persist,
    Primitive, Query, Run, Setup, Slot, SlotOf, Tick, Virtual, Yes,
};
use ph_derive::{Module, Property};

/// The state of `First` and `Second`: a number whose writes are not
/// counted.
#[derive(Default, Property)]
pub struct Word(pub u32);

/// The state of `Counted`: a number whose writes are counted.
#[derive(Default, Property)]
#[primitive(tracked = true)]
pub struct Tally(pub u32);

/// The state of the filter bean `IsSet`.
#[derive(Property)]
pub struct Set(pub bool);

impl Filter for Set {}

#[derive(Default, Module)]
#[config(state = Persist<Word>)]
pub struct First;

#[derive(Default, Module)]
#[config(state = Persist<Word>)]
pub struct Second;

/// One shape of module with one pipeline per `K`.
#[derive(Default, Module)]
#[provide(First::MUT, Second::MUT, Update::MUT)]
pub struct App<const K: u8>;

#[derive(Default, Module)]
#[config(state = Persist<EventBuf>)]
pub struct Update;

#[derive(Module)]
pub struct Main;
pub struct Events;

// `Update` takes deferred events: its state holds the buffer.

impl EventInfo for Update {
    type Parents = ();
    type Reg = Events;
    type Slot = Bit<0>;
}

impl EventInfo for Main {
    type Parents = Update;
    type Reg = Events;
    type Slot = Bit<1>;
}

impl SlotOf<Events> for Bit<0> {
    type Owner = Update;
}

impl SlotOf<Events> for Bit<1> {
    type Owner = Main;
}

impl<const K: u8> EventReg for App<K> {
    type Reg = Events;
}

/// One instance of `App`: the same for every `K`.
pub type Instance = Owned<NoState, (Nested<First>, Nested<Second>, Nested<Update>)>;

fn write_first(states: (&mut Word, &mut Word)) {
    states.0.0 = 11;
}

fn write_second(states: (&mut Word, &mut Word)) {
    states.1.0 = 22;
}

fn write_main(states: (&mut Word, &mut Word)) {
    states.1.0 = 44;
}

/// The pipeline of `emit_direct`.
pub const DIRECT: u8 = 0;

impl Setup for App<DIRECT> {
    fn setup(self) -> impl Tick<Self> {
        Self::query()
            .inject_resources(*First::MUT & *Second::MUT)
            .filter(Update::ON)
            .map(write_first)
            .map(write_second)
            .build()
    }
}

/// Every map matches `Update`, so no map can run from its defer buffer.
#[unsafe(no_mangle)]
pub fn emit_direct(instance: &mut Instance) {
    App::<DIRECT>::emit(Update::ON, instance, ());
}

/// The pipeline of `emit_with_deferred`.
pub const DEFERRED: u8 = 1;

impl Setup for App<DEFERRED> {
    fn setup(self) -> impl Tick<Self> {
        Self::query()
            .inject_resources(*First::MUT & *Second::MUT)
            .filter(Update::ON)
            .map(write_first)
            .filter(Update::ON[Main::ON])
            .map(write_main)
            .emit(Update::ON[Main::ON])
            .build()
    }
}

/// `write_main` does not match `Update`: it runs only when `Main` was
/// deferred. `.emit` declares that `Main` can be.
#[unsafe(no_mangle)]
pub fn emit_with_deferred(instance: &mut Instance) {
    App::<DEFERRED>::emit(Update::ON, instance, ());
}

/// The pipeline of `emit_without_declared`.
pub const UNDECLARED: u8 = 2;

impl Setup for App<UNDECLARED> {
    fn setup(self) -> impl Tick<Self> {
        Self::query()
            .inject_resources(*First::MUT & *Second::MUT)
            .filter(Update::ON)
            .map(write_first)
            .filter(Update::ON[Main::ON])
            .map(write_main)
            .build()
    }
}

/// The same maps with no `.emit`: nothing can be deferred, so the queue is
/// not read.
#[unsafe(no_mangle)]
pub fn emit_without_declared(instance: &mut Instance) {
    App::<UNDECLARED>::emit(Update::ON, instance, ());
}

/// A child with its own pipeline: it writes into the `Second` it injects.
#[derive(Default, Module)]
#[inject(Second::MUT)]
pub struct Inner;

/// Provides `Inner` and the `Second` that `Inner` injects.
#[derive(Default, Module)]
#[provide(Inner::MUT, Second::MUT)]
pub struct Shell;

impl EventReg for Inner {
    type Reg = Events;
}

impl EventReg for Shell {
    type Reg = Events;
}

fn write_inner(second: &mut Word) {
    second.0 = 33;
}

impl Setup for Inner {
    fn setup(self) -> impl Tick<Self> {
        Inner::query()
            .inject_resources(*Second::MUT)
            .filter(Update::ON)
            .map(write_inner)
            .build()
    }
}

// The pipeline of `emit_into_child`.
impl Setup for Shell {
    fn setup(self) -> impl Tick<Self> {
        Shell::query()
            .filter(Update::ON)
            .forward(Inner::MUT)
            .build()
    }
}

/// `Shell` sends `Update` on to the `Inner` it provides.
#[unsafe(no_mangle)]
pub fn emit_into_child(instance: &mut Owned<NoState, (Nested<Inner>, Nested<Second>)>) {
    Shell::emit(Update::ON, instance, ());
}

/// Provides `Second` and injects the descriptor of `Inner`.
#[derive(Default, Module)]
#[provide(Second::MUT)]
#[inject(InnerInfo::T)]
pub struct Watch;

/// The descriptor of `Inner`, named as a bean.
pub type InnerInfo = Info<Inner>;

impl EventReg for Watch {
    type Reg = Events;
}

/// What `write_steps` adds to the number of systems of `Inner`.
const STEPS_BASE: u32 = 54;

fn write_steps(args: (&InnerInfo, &mut Word)) {
    let (inner, second) = args;
    second.0 = STEPS_BASE + inner.desc().systems() as u32;
}

// The pipeline of `emit_reads_info`.
impl Setup for Watch {
    fn setup(self) -> impl Tick<Self> {
        Watch::query()
            .inject_resources(InnerInfo::T & *Second::MUT)
            .filter(Update::ON)
            .map(write_steps)
            .build()
    }
}

/// The system reads the descriptor of `Inner`: one system, so it stores 55.
#[unsafe(no_mangle)]
pub fn emit_reads_info(instance: &mut Owned<NoState, (Nested<Second>,)>, info: &Slot<InnerInfo>) {
    Watch::emit(Update::ON, instance, info);
}

/// A filter bean: whether the `Second` of its parent is set. Its value is
/// computed.
#[derive(Default, Module)]
#[config(state = Virtual<Set>)]
#[inject(Second::T)]
pub struct IsSet;

/// Provides the filter bean and the `Second` it reads.
#[derive(Default, Module)]
#[provide(IsSet::MUT, Second::MUT)]
pub struct Guard;

impl EventReg for IsSet {
    type Reg = Events;
}

impl EventReg for Guard {
    type Reg = Events;
}

fn is_set(second: &Word) -> Set {
    Set(second.0 != 0)
}

impl Setup for IsSet {
    fn setup(self) -> impl Tick<Self> {
        IsSet::query()
            .inject_resources(*Second::T)
            .init_state(is_set)
            .build()
    }
}

// The pipeline of `emit_under_filter`.
impl Setup for Guard {
    fn setup(self) -> impl Tick<Self> {
        Guard::query()
            .inject_resources(*Second::MUT)
            .filter(Update::ON[IsSet::T])
            .map(write_inner)
            .build()
    }
}

/// The system runs under `Update` only while `IsSet` says so: one read of
/// `Second`, one test, the system's store.
#[unsafe(no_mangle)]
pub fn emit_under_filter(instance: &mut Owned<NoState, (Nested<IsSet>, Nested<Second>)>) {
    Guard::emit(Update::ON, instance, ());
}

/// Provides the filter bean, the `Second` it reads and a `First` it does
/// not read. One pipeline per `K`.
#[derive(Default, Module)]
#[provide(IsSet::MUT, Second::MUT, First::MUT)]
pub struct Wide<const K: u8>;

impl<const K: u8> EventReg for Wide<K> {
    type Reg = Events;
}

/// One instance of `Wide`: the same for every `K`.
pub type WideInstance = Owned<NoState, (Nested<IsSet>, Nested<Second>, Nested<First>)>;

fn add_first(first: &mut Word) {
    first.0 += 1;
}

fn mix_first(first: &mut Word) {
    first.0 ^= 7;
}

fn shift_first(first: &mut Word) {
    first.0 <<= 1;
}

/// The pipeline of `filter_block_of_three`.
pub const BLOCK_OF_THREE: u8 = 0;

impl Setup for Wide<BLOCK_OF_THREE> {
    fn setup(self) -> impl Tick<Self> {
        Self::query()
            .inject_resources(*First::MUT)
            .filter(Update::ON[IsSet::T])
            .map(add_first)
            .map(mix_first)
            .map(shift_first)
            .build()
    }
}

/// Three systems under one filter are one block: the filter is read once
/// for all three.
#[unsafe(no_mangle)]
pub fn filter_block_of_three(instance: &mut WideInstance) {
    Wide::<BLOCK_OF_THREE>::emit(Update::ON, instance, ());
}

fn add_pair(states: (&mut Word, &mut Word)) {
    states.0.0 += 1;
}

fn clear_second(states: (&mut Word, &mut Word)) {
    states.1.0 = 0;
}

fn shift_pair(states: (&mut Word, &mut Word)) {
    states.0.0 <<= 1;
}

/// The pipeline of `filter_read_again`.
pub const READ_AGAIN: u8 = 1;

impl Setup for Wide<READ_AGAIN> {
    fn setup(self) -> impl Tick<Self> {
        Self::query()
            .inject_resources(*First::MUT & *Second::MUT)
            .filter(Update::ON[IsSet::T])
            .map(add_pair)
            .map(clear_second)
            .filter(Update::ON[IsSet::T])
            .map(shift_pair)
            .build()
    }
}

/// The system before the second `.filter` clears what the filter reads.
/// The second block reads the filter again, finds it `false`, and its
/// system is not in the code.
#[unsafe(no_mangle)]
pub fn filter_read_again(instance: &mut WideInstance) {
    Wide::<READ_AGAIN>::emit(Update::ON, instance, ());
}

#[inline(never)]
fn far_first(first: &mut Word) {
    first.0 = first.0.wrapping_mul(31).rotate_left(5);
}

#[inline(never)]
fn far_second(first: &mut Word) {
    first.0 = first.0.wrapping_mul(17).rotate_left(3);
}

/// The pipeline of `filter_block_of_calls`.
pub const BLOCK_OF_CALLS: u8 = 2;

impl Setup for Wide<BLOCK_OF_CALLS> {
    fn setup(self) -> impl Tick<Self> {
        Self::query()
            .inject_resources(*First::MUT)
            .filter(Update::ON[IsSet::T])
            .map(far_first)
            .map(far_second)
            .map(far_first)
            .map(far_second)
            .build()
    }
}

/// Systems that are not inlined, as in a large pipeline: the block still
/// reads its filter once, before the first call.
#[unsafe(no_mangle)]
pub fn filter_block_of_calls(instance: &mut WideInstance) {
    Wide::<BLOCK_OF_CALLS>::emit(Update::ON, instance, ());
}

/// A bean whose writes are counted.
#[derive(Default, Module)]
#[config(state = Persist<Tally>)]
pub struct Counted;

/// Provides `Counted` and `Second`.
#[derive(Default, Module)]
#[provide(Counted::MUT, Second::MUT)]
pub struct Ledger;

impl EventReg for Ledger {
    type Reg = Events;
}

fn write_counted(state: &mut Tally) {
    state.0 = 33;
}

fn write_second_alone(state: &mut Word) {
    state.0 = 22;
}

// The pipeline of `emit_scan`.
impl Setup for Ledger {
    fn setup(self) -> impl Tick<Self> {
        Ledger::query()
            .inject_resources(*Counted::MUT)
            .filter(Update::ON)
            .map(write_counted)
            .filter(Counted::MUT)
            .inject_resources(*Second::MUT)
            .map(write_second_alone)
            .build()
    }
}

/// A write of `Counted`, then a scan of it: the write stores the value and
/// the next version; the scan compares that version with its cursor and
/// keeps it.
#[unsafe(no_mangle)]
pub fn emit_scan(instance: &mut Owned<NoState, (Nested<Counted>, Nested<Second>)>) {
    Ledger::emit(Update::ON, instance, ());
}

/// An operator: it writes `Second` of the module that applies it.
#[derive(Default)]
pub struct Stamp;

ph_beans::impl_bean!(
    name = Stamp,
    provides = (),
    injects = (Second::MUT),
    state = NoState,
);

impl EventReg for Stamp {
    type Reg = Events;
}

fn write_stamp(second: &mut Word) {
    second.0 = 55;
}

impl ph_beans::Operator for Stamp {
    fn setup(self) -> impl Tick<Self> {
        Stamp::query()
            .inject_resources(*Second::MUT)
            .filter(Update::ON)
            .map(write_stamp)
            .build()
    }
}

/// Provides `Second` and applies `Stamp`: it keeps no slot for it.
#[derive(Default)]
pub struct Desk;

ph_beans::impl_bean!(
    name = Desk,
    provides = (Second::MUT),
    injects = (),
    state = NoState,
    operators = (Stamp),
);

impl EventReg for Desk {
    type Reg = Events;
}

// The pipeline of `emit_into_operator`.
impl Setup for Desk {
    fn setup(self) -> impl Tick<Self> {
        Desk::query().filter(Update::ON).apply(Stamp).build()
    }
}

/// `Desk` runs the operator `Stamp` on `Update`.
#[unsafe(no_mangle)]
pub fn emit_into_operator(instance: &mut Owned<NoState, (Nested<Second>,)>) {
    Desk::emit(Update::ON, instance, ());
}
