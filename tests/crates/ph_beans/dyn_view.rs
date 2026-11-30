//! Dyn inject: the module's `Injects` names the trait (`Draw::T as Painter`),
//! the operator takes the ordinary claim, and the system takes `&dyn Painter`.
//! The caller lends a concrete value; the call coerces it.

#![forbid(unsafe_code)]
#![allow(missing_docs)]

use std::path::PathBuf;

use ph_beans::{
    At, BeanInfo, Dyn, DynObject, Get, Ix, Marker, Mut, Persist, Query, Run, Setup, Tick,
};
use ph_derive::{Module, Property};
use ph_proc_macro_dylib::proc_macro_library;
use ph_test_asm::AsmTester;

mod library;

use library::{CRATE, library};

/// The crate of the derives the probe declares its beans with.
const DERIVE: &str = "ph_derive";

/// A bean that is its own state.
#[derive(Default, Module, Property)]
#[config(state = Persist<Draw>)]
struct Draw(u8);

/// The state of the modules below: what they read of `Draw`.
#[derive(Property)]
struct Shade(u8);

/// Provides `Draw` under `Mut`. `K` picks the pipeline: [`SHARED`] or
/// [`EXCLUSIVE`].
#[derive(Default, Module)]
#[config(state = Persist<Shade>)]
#[provide(Draw::MUT)]
struct App<const K: u8>;

/// The pipeline of `App` claims `Draw::T`.
const SHARED: u8 = 0;
/// The pipeline of `App` claims `Draw::MUT`.
const EXCLUSIVE: u8 = 1;

trait Painter {
    fn paint(&self) -> u8;
    fn tint(&mut self, by: u8);
}

impl Painter for Draw {
    fn paint(&self) -> u8 {
        self.0
    }

    fn tint(&mut self, by: u8) {
        self.0 += by;
    }
}

/// Another implementation of the same trait.
struct Sketch(u8);

impl Painter for Sketch {
    fn paint(&self) -> u8 {
        self.0 * 2
    }

    fn tint(&mut self, by: u8) {
        self.0 += 2 * by;
    }
}

/// Injects `Draw::MUT as Painter`.
#[derive(Default)]
struct Ui;
/// Injects `Draw::T as Painter`. `K` picks the pipeline: [`BY_BEAN`] or
/// [`BY_STATE`].
#[derive(Default)]
struct Viewer<const K: u8>;

/// The pipeline of `Viewer` claims the bean: `Draw::T`.
const BY_BEAN: u8 = 0;
/// The pipeline of `Viewer` claims the state of the bean: `*Draw::T`.
const BY_STATE: u8 = 1;

// `Ui` and `Viewer` inject a bean lent as a trait (`Dyn`). The macro does
// not support that entry, so their `BeanInfo` and `At` are written by hand.
impl BeanInfo for Ui {
    type Provides = ();
    type Injects = Mut<Dyn<Draw, dyn Painter>>;
    type Beans = Mut<Dyn<Draw, dyn Painter>>;
    type State = Persist<Shade>;
}

impl<const K: u8> BeanInfo for Viewer<K> {
    type Provides = ();
    type Injects = Get<Dyn<Draw, dyn Painter>>;
    type Beans = Get<Dyn<Draw, dyn Painter>>;
    type State = Persist<Shade>;
}

impl At<Draw> for Ui {
    type Ix = Ix<0>;
}

impl<const K: u8> At<Draw> for Viewer<K> {
    type Ix = Ix<0>;
}

const TINT: u8 = 5;

fn tint(painter: &mut dyn Painter) {
    painter.tint(TINT);
}

fn start(_: &mut dyn Painter) -> Shade {
    Shade(0)
}

fn read(painter: &dyn Painter) -> Shade {
    Shade(painter.paint())
}

// The operator takes the ordinary claim `Draw::MUT`. The system takes
// `&mut dyn Painter`.
impl Setup for Ui {
    fn setup(self) -> impl Tick<Self> {
        Self::query()
            .inject_resources(Draw::MUT)
            .init_state(start)
            .map(tint)
            .build()
    }
}

impl Setup for Viewer<BY_BEAN> {
    fn setup(self) -> impl Tick<Self> {
        Self::query()
            .inject_resources(Draw::T)
            .init_state(read)
            .build()
    }
}

impl Setup for Viewer<BY_STATE> {
    fn setup(self) -> impl Tick<Self> {
        Self::query()
            .inject_resources(*Draw::T)
            .init_state(read)
            .build()
    }
}

// The caller lends a concrete `Draw` for the trait object.
#[test]
fn a_dyn_inject_lends_the_trait_object_for_the_ordinary_claim() {
    let mut draw = Draw(1);
    let mut ui = Ui::init(&mut draw).expect("init succeeds");
    Ui::emit((), &mut ui, &mut draw);
    assert_eq!(draw.0, 1 + TINT);
}

// The module names the trait, not the type: any implementation can be lent.
#[test]
fn a_dyn_inject_takes_any_implementation_of_the_trait() {
    let mut sketch = Sketch(1);
    let mut ui = Ui::init(&mut sketch).expect("init succeeds");
    Ui::emit((), &mut ui, &mut sketch);
    assert_eq!(sketch.0, 1 + 2 * TINT);
}

// `Draw::T` and `*Draw::T` both read the lent trait object.
#[test]
fn a_shared_dyn_inject_is_read_by_the_bean_and_the_state_claim() {
    let draw = Draw(9);
    let mut by_bean = Viewer::<BY_BEAN>::init(&draw).expect("init succeeds");
    let mut by_state = Viewer::<BY_STATE>::init(&draw).expect("init succeeds");
    assert_eq!(Viewer::<BY_BEAN>::value(&mut by_bean, &draw).0, 9);
    assert_eq!(Viewer::<BY_STATE>::value(&mut by_state, &draw).0, 9);
}

// The concrete type is known where the caller lends it, so the call into
// the trait is resolved at build time.
#[test]
fn a_dyn_inject_has_no_virtual_call() {
    let probe = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests/crates/ph_beans/probes/dyn_inject.rs");
    AsmTester::new(probe)
        .extern_crate(CRATE, library())
        .extern_crate(DERIVE, proc_macro_library(DERIVE))
        .function("emit_with_dyn_inject")
        .on_function(|body| {
            body.assert_no_virtual_calls();
            body.assert_no_alloc();
        });
}

// `DynObject` has no macro: the trait object for a borrow is written by hand.
impl<'a> DynObject<'a> for dyn Painter {
    type Obj = dyn Painter + 'a;

    fn shared(&'a self) -> &'a Self::Obj {
        self
    }

    fn exclusive(&'a mut self) -> &'a mut Self::Obj {
        self
    }
}

// A plain entry (`App` provides `Draw::MUT`) lends the bean itself: the claim
// `Draw::T` is `&Draw`, and the system may view it as a trait on its own.
fn boot(draw: &Draw) -> Shade {
    let view: &dyn Painter = draw;
    Shade(view.paint() + SEEN)
}

fn boot_mut(draw: &mut Draw) -> Shade {
    let view: &mut dyn Painter = draw;
    view.tint(TINT);
    Shade(view.paint())
}

/// What `boot` adds to the paint it reads, so the test sees that it ran.
const SEEN: u8 = 1;

impl Setup for App<SHARED> {
    fn setup(self) -> impl Tick<Self> {
        Self::query()
            .inject_resources(Draw::T)
            .init_state(boot)
            .build()
    }
}

impl Setup for App<EXCLUSIVE> {
    fn setup(self) -> impl Tick<Self> {
        Self::query()
            .inject_resources(Draw::MUT)
            .init_state(boot_mut)
            .build()
    }
}

// The provided `Draw` starts from its default, and `boot` reads it.
#[test]
fn a_shared_claim_on_a_plain_provide_lends_the_bean() {
    let mut instance = App::<SHARED>::init(()).expect("init succeeds");
    assert_eq!(
        App::<SHARED>::value(&mut instance, ()).0,
        Draw::default().paint() + SEEN
    );
}

// `boot_mut` tints the provided `Draw` and reads it back.
#[test]
fn an_exclusive_claim_on_a_plain_provide_lends_the_bean() {
    let mut instance = App::<EXCLUSIVE>::init(()).expect("init succeeds");
    assert_eq!(
        App::<EXCLUSIVE>::value(&mut instance, ()).0,
        Draw::default().paint() + TINT
    );
}
