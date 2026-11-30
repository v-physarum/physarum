//! Probe of `Run::init`: release assembly of making a tree of beans
//! and of `Run::destroy` (`docs/performance.md`, PERF-2 and PERF-3).
//!
//! `Plain` provides `First` and `Second`. Each init function gives its own
//! constant, so every store in the assembly names the init that made it.
//! `Plain` is a tree where no init can fail, `Guarded` one where the init
//! of a child can.

#![allow(unused)]

use ph_beans::{
    Destroy, ErrorCode, Marker, Nested, Owned, Persist, Query, Run, Setup, Slot, Tick,
};
use ph_derive::{Module, Property};

/// The state of every bean here.
#[derive(Default, Property)]
pub struct Word(pub u32);

#[derive(Default, Module)]
#[config(state = Persist<Word>)]
pub struct First;

/// Its init cannot fail.
#[derive(Default, Module)]
#[config(state = Persist<Word>)]
pub struct Second;

/// Its init can fail: it tests the seed it is lent.
#[derive(Default, Module)]
#[config(state = Persist<Word>)]
#[inject(Seed::T)]
pub struct Checked;

/// What the caller lends: the number the checked init tests.
#[derive(Default, Module)]
#[config(state = Persist<Word>)]
pub struct Seed;

/// A tree where no init can fail.
#[derive(Default, Module)]
#[config(state = Persist<Word>)]
#[provide(First::MUT, Second::MUT)]
pub struct Plain;

/// A tree where the init of one child can fail.
#[derive(Default, Module)]
#[config(state = Persist<Word>)]
#[provide(First::MUT, Checked::MUT)]
#[inject(Seed::T)]
pub struct Guarded;

pub const APP_MADE: u32 = 0x1111;
pub const FIRST_MADE: u32 = 0x2222;
pub const SECOND_MADE: u32 = 0x3333;
/// The code of a `Checked` that was lent a zero seed.
pub const NO_SEED: ErrorCode = ErrorCode(5);

impl Setup for First {
    fn setup(self) -> impl Tick<Self> {
        Self::query().init_state(|()| Word(FIRST_MADE)).build()
    }
}

impl Setup for Second {
    fn setup(self) -> impl Tick<Self> {
        Self::query().init_state(|()| Word(SECOND_MADE)).build()
    }
}

fn checked(seed: &Word) -> Result<Word, ErrorCode> {
    if seed.0 == 0 { Err(NO_SEED) } else { Ok(Word(SECOND_MADE)) }
}

impl Setup for Checked {
    fn setup(self) -> impl Tick<Self> {
        Self::query()
            .inject_resources(*Seed::T)
            .try_init_state(checked)
            .build()
    }
}

impl Setup for Plain {
    fn setup(self) -> impl Tick<Self> {
        Self::query()
            .init_state(|()| Word(APP_MADE))
            .forward(First::MUT & Second::MUT)
            .build()
    }
}

impl Setup for Guarded {
    fn setup(self) -> impl Tick<Self> {
        Self::query()
            .init_state(|()| Word(APP_MADE))
            .forward(First::MUT & Checked::MUT)
            .build()
    }
}

/// No init function can fail: the result is `Ok` with no test.
#[unsafe(no_mangle)]
pub fn init_plain() -> Result<Owned<Persist<Word>, (Nested<First>, Nested<Second>)>, ErrorCode> {
    Plain::init(())
}

/// The init of `Checked` tests the seed: the one branch of this function.
#[unsafe(no_mangle)]
pub fn init_checked(
    seed: &Slot<Seed>,
) -> Result<Owned<Persist<Word>, (Nested<First>, Nested<Checked>)>, ErrorCode> {
    Guarded::init(seed)
}

/// What a resource of `Hub` keeps: the number of its handle.
#[derive(Default, Property)]
pub struct Handle(pub u32);

/// The number of the handle every init here opens.
pub const OPENED: u32 = 0xA00;

/// What `destroy_tree` is lent: each destroy system writes its own word.
#[derive(Default, Property)]
pub struct Freed(pub [u32; FREED_WORDS]);

/// One word per destroy system of the tree.
pub const FREED_WORDS: usize = 2;
/// The word the destroy system of `Port` writes.
pub const PORT_WORD: usize = 0;
/// The word the destroy system of `Hub` writes.
pub const HUB_WORD: usize = 1;

#[derive(Default, Module)]
#[config(state = Persist<Freed>)]
pub struct Log;

/// A child that owns a resource.
#[derive(Default, Module)]
#[config(state = Persist<Handle>)]
#[inject(Log::MUT)]
pub struct Port;

/// A module that owns a resource and provides a child that owns one.
#[derive(Default, Module)]
#[config(state = Persist<Handle>)]
#[provide(Port::MUT)]
#[inject(Log::MUT)]
pub struct Hub;

pub const PORT_FREED: u32 = 0x4444;
pub const HUB_FREED: u32 = 0x5555;

fn open(_: ()) -> Handle {
    Handle(OPENED)
}

fn close_port(_handle: &mut Handle, log: &mut Freed) {
    log.0[PORT_WORD] = PORT_FREED;
}

fn close_hub(_handle: &mut Handle, log: &mut Freed) {
    log.0[HUB_WORD] = HUB_FREED;
}

impl Setup for Port {
    fn setup(self) -> impl Tick<Self> {
        Self::query()
            .init_state(open)
            .inject_resources(*Log::MUT)
            .release_state(close_port)
            .build()
    }
}

impl Setup for Hub {
    fn setup(self) -> impl Tick<Self> {
        Self::query()
            .init_state(open)
            .forward(Port::MUT)
            .inject_resources(*Log::MUT)
            .release_state(close_hub)
            .filter(Destroy::ON)
            .forward(Port::MUT)
            .build()
    }
}

/// `Destroy` is decided at build time: the child the block of `Destroy`
/// forwards, then the destroy system of the module, as direct stores.
#[unsafe(no_mangle)]
pub fn destroy_tree(instance: Owned<Persist<Handle>, (Nested<Port>,)>, log: &mut Slot<Log>) {
    Hub::destroy(instance, log);
}
