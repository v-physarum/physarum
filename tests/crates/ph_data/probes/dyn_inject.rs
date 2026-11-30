//! Probe: a module injects a data as a trait object (`Draw::MUT as Painter`).
//!
//! The caller lends a concrete `Draw`. The call into the trait has to be
//! resolved at build time: no virtual call in the release assembly.

#![allow(unused)]

use ph_data::{
    At, DataInfo, Dyn, DynObject, Ix, Marker, Mut, NoState, Owned, Query, Run, Setup, Tick,
};
use ph_derive::Module;

pub trait Painter {
    fn tint(&mut self, by: u32);
}

#[derive(Module)]
pub struct Draw(pub u32);

impl Painter for Draw {
    fn tint(&mut self, by: u32) {
        self.0 = self.0.wrapping_add(by);
    }
}

impl<'a> DynObject<'a> for dyn Painter {
    type Obj = dyn Painter + 'a;

    fn shared(&'a self) -> &'a Self::Obj {
        self
    }

    fn exclusive(&'a mut self) -> &'a mut Self::Obj {
        self
    }
}

#[derive(Default)]
pub struct Ui;

// `Ui` injects a data lent as a trait (`Dyn`). The macro does not support
// that entry, so its `DataInfo` and `At` are written by hand.
impl DataInfo for Ui {
    type Provides = ();
    type Injects = Mut<Dyn<Draw, dyn Painter>>;
    type Entries = Mut<Dyn<Draw, dyn Painter>>;
    type State = NoState;
}


impl At<Draw> for Ui {
    type Ix = Ix<0>;
}

fn tint(painter: &mut dyn Painter) {
    painter.tint(7);
}

/// The system takes `&mut dyn Painter`.
impl Setup for Ui {
    fn setup(self) -> impl Tick<Self> {
        Self::query().inject_resources(Draw::MUT).map(tint).build()
    }
}

/// The caller lends a `Draw`.
#[unsafe(no_mangle)]
pub fn emit_with_dyn_inject(instance: &mut Owned<NoState, ()>, draw: &mut Draw) {
    Ui::emit((), instance, draw);
}
