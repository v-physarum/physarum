//! The name the host gives to what it made.

use core::num::NonZeroU32;

/// The serial of a device or a buffer of the host. It is not an address,
/// the host never repeats one, and none is zero.
#[derive(Clone, Copy)]
pub(crate) struct Serial(NonZeroU32);

impl Serial {
    /// The serial `number` is, unless it is zero: zero names nothing.
    pub(crate) fn named(number: u32) -> Option<Self> {
        NonZeroU32::new(number).map(Self)
    }

    /// The number, as a handle keeps it and as the host takes it.
    pub(crate) fn number(self) -> u32 {
        self.0.get()
    }
}
