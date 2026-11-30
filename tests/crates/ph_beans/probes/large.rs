//! Probe of a large tree: release assembly of `Run::init`, `Run::emit` and
//! `Run::destroy` over many beans (`docs/performance.md`, PERF-4).
//!
//! `Wide` is a root with four branches of four leaves: twenty-one beans,
//! none of whose init can fail. `Deep` is a root with two branches of two
//! ports: every bean owns a resource, every init can fail, and each
//! destroy system writes its own word of the log it is lent.

#![allow(unused)]

use ph_beans::{
    Destroy, ErrorCode, Marker, Nested, Owned, Persist, Query, Run, Setup, Slot, Tick,
};
use ph_derive::{Module, Property};

/// The state of every bean of `Wide`.
#[derive(Default, Property)]
pub struct Word(pub u32);

/// A leaf of `Wide`: `$made` is what its init gives.
macro_rules! leaf {
    (name = $name:ident, made = $made:expr) => {
        #[derive(Default, Module)]
        #[config(state = Persist<Word>)]
        pub struct $name;

        impl Setup for $name {
            fn setup(self) -> impl Tick<Self> {
                Self::query().init_state(|()| Word($made)).build()
            }
        }
    };
}

/// A branch of `Wide`: it provides four leaves and, at an emit, writes
/// `$wrote` into the first two.
macro_rules! branch {
    (name = $name:ident, made = $made:expr, wrote = $wrote:expr, leaves = ($a:ident, $b:ident, $c:ident, $d:ident)) => {
        #[derive(Default, Module)]
        #[config(state = Persist<Word>)]
        #[provide($a::MUT, $b::MUT, $c::MUT, $d::MUT)]
        pub struct $name;

        impl Setup for $name {
            fn setup(self) -> impl Tick<Self> {
                Self::query()
                    .init_state(|()| Word($made))
                    .forward($a::MUT & $b::MUT & $c::MUT & $d::MUT)
                    .inject_resources(*$a::MUT & *$b::MUT)
                    .map(|(first, second): (&mut Word, &mut Word)| {
                        first.0 = $wrote;
                        second.0 = $wrote + 1;
                    })
                    .build()
            }
        }
    };
}

leaf!(name = A0, made = 0x100);
leaf!(name = A1, made = 0x101);
leaf!(name = A2, made = 0x102);
leaf!(name = A3, made = 0x103);
leaf!(name = B0, made = 0x110);
leaf!(name = B1, made = 0x111);
leaf!(name = B2, made = 0x112);
leaf!(name = B3, made = 0x113);
leaf!(name = C0, made = 0x120);
leaf!(name = C1, made = 0x121);
leaf!(name = C2, made = 0x122);
leaf!(name = C3, made = 0x123);
leaf!(name = D0, made = 0x130);
leaf!(name = D1, made = 0x131);
leaf!(name = D2, made = 0x132);
leaf!(name = D3, made = 0x133);

branch!(name = A, made = 0x10, wrote = 0xA00, leaves = (A0, A1, A2, A3));
branch!(name = B, made = 0x11, wrote = 0xB00, leaves = (B0, B1, B2, B3));
branch!(name = C, made = 0x12, wrote = 0xC00, leaves = (C0, C1, C2, C3));
branch!(name = D, made = 0x13, wrote = 0xD00, leaves = (D0, D1, D2, D3));

#[derive(Default, Module)]
#[config(state = Persist<Word>)]
#[provide(A::MUT, B::MUT, C::MUT, D::MUT)]
pub struct Wide;

impl Setup for Wide {
    fn setup(self) -> impl Tick<Self> {
        Self::query()
            .init_state(|()| Word(WIDE_MADE))
            .forward(A::MUT & B::MUT & C::MUT & D::MUT)
            .build()
    }
}

pub type WideInstance = Owned<Persist<Word>, (Nested<A>, Nested<B>, Nested<C>, Nested<D>)>;

/// Twenty-one init functions, none of which can fail.
#[unsafe(no_mangle)]
pub fn wide_init() -> Result<WideInstance, ErrorCode> {
    Wide::init(())
}

/// The systems of the four branches, through two levels of `.forward`.
#[unsafe(no_mangle)]
pub fn wide_emit(instance: &mut WideInstance) {
    Wide::emit((), instance, ());
}

/// What every resource of `Deep` keeps: the number of its handle.
#[derive(Default, Property)]
pub struct Handle(pub u32);

/// The number of the handle every init here opens.
pub const OPENED: u32 = 0xA00;

/// The words of one row of the log.
pub const ROW: usize = 4;
/// The rows of the log: a word per bean of `Deep`, and one to spare.
pub const ROWS: usize = 2;

/// What `Deep` is lent: each init reads the word of its bean, and each
/// destroy system writes it.
#[derive(Default, Property)]
pub struct Words(pub [[u32; ROW]; ROWS]);

#[derive(Default, Module)]
#[config(state = Persist<Words>)]
pub struct Log;

/// What a destroy system adds to the number of its word.
pub const FREED: u32 = 0xF00;
/// What the init of `Wide` gives.
pub const WIDE_MADE: u32 = 1;

/// Word `at` of the log: the rows are read as one run of words.
fn word(log: &mut Words, at: usize) -> &mut u32 {
    &mut log.0[at / ROW][at % ROW]
}

/// The code of an init that read a zero.
pub const NO_SEED: ErrorCode = ErrorCode(5);

/// The init of the bean that owns word `WORD`: it fails when the caller
/// left that word zero. Generics: `WORD` the word of the bean.
fn open<const WORD: usize>(log: &mut Words) -> Result<Handle, ErrorCode> {
    if *word(log, WORD) == 0 {
        Err(NO_SEED)
    } else {
        Ok(Handle(OPENED))
    }
}

/// A port of `Deep`: its destroy system writes `$word` of the log.
macro_rules! port {
    (name = $name:ident, word = $word:expr) => {
        #[derive(Default, Module)]
        #[config(state = Persist<Handle>)]
        #[inject(Log::MUT)]
        pub struct $name;

        impl Setup for $name {
            fn setup(self) -> impl Tick<Self> {
                Self::query()
                    .inject_resources(*Log::MUT)
                    .try_init_state(open::<$word>)
                    .release_state(|_: &mut Handle, log: &mut Words| *word(log, $word) = FREED + $word)
                    .build()
            }
        }
    };
}

/// A bean of `Deep` that provides two more and owns a resource itself.
macro_rules! hub {
    (name = $name:ident, word = $word:expr, provides = ($a:ident, $b:ident)) => {
        #[derive(Default, Module)]
        #[config(state = Persist<Handle>)]
        #[provide($a::MUT, $b::MUT)]
        #[inject(Log::MUT)]
        pub struct $name;

        impl Setup for $name {
            fn setup(self) -> impl Tick<Self> {
                Self::query()
                    .inject_resources(*Log::MUT)
                    .try_init_state(open::<$word>)
                    .forward($a::MUT & $b::MUT)
                    .release_state(|_: &mut Handle, log: &mut Words| *word(log, $word) = FREED + $word)
                    .filter(Destroy::ON)
                    .forward($a::MUT & $b::MUT)
                    .build()
            }
        }
    };
}

port!(name = P0, word = 1);
port!(name = P1, word = 2);
port!(name = Q0, word = 3);
port!(name = Q1, word = 4);
hub!(name = P, word = 5, provides = (P0, P1));
hub!(name = Q, word = 6, provides = (Q0, Q1));
hub!(name = Deep, word = 0, provides = (P, Q));

pub type DeepInstance = Owned<Persist<Handle>, (Nested<P>, Nested<Q>)>;

/// Seven init functions that can each fail, with the rollback of what was
/// made before the failure.
#[unsafe(no_mangle)]
pub fn deep_init(log: &mut Slot<Log>) -> Result<DeepInstance, ErrorCode> {
    Deep::init(log)
}

/// Seven destroy systems: each block of `Destroy` forwards its two
/// children, so they go before their parent.
#[unsafe(no_mangle)]
pub fn deep_destroy(instance: DeepInstance, log: &mut Slot<Log>) {
    Deep::destroy(instance, log);
}
