//! Properties the test binaries share: a count and a filter flag.

use ph_beans::Filter;
use ph_derive::Property;

/// A count kept in a state.
#[derive(Default, Property)]
pub struct Count(pub u8);

/// The property of a yes/no state; a filter bean holds it.
#[derive(Default, Property)]
pub struct Flag(pub bool);

// `Filter` has no macro: it is written by hand.
impl Filter for Flag {}
