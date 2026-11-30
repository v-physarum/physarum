//! The length of a buffer, in words.

use ph_beans::{ErrorCode, Persist, Slot};
use ph_derive::{Module, Property};

use crate::api::INVALID_LENGTH;

/// The fewest words a buffer holds.
pub const MIN_WORDS: u32 = 1;

/// The most words a buffer holds.
pub const MAX_WORDS: u32 = 65_536;

/// A count of `u32` words: the length of a buffer. It is lent, not copied:
/// a system takes the view of its claim.
#[derive(Clone, Debug, PartialEq, Eq, Property)]
pub struct Words(u32);

impl Words {
    /// A length a buffer can have: [`MIN_WORDS`] to [`MAX_WORDS`].
    ///
    /// # Errors
    /// [`INVALID_LENGTH`] for a count outside that range.
    pub const fn new(count: u32) -> Result<Self, ErrorCode> {
        if count >= MIN_WORDS && count <= MAX_WORDS {
            Ok(Self(count))
        } else {
            Err(INVALID_LENGTH)
        }
    }

    /// Whether a buffer of this length fits a device whose buffers hold up
    /// to `limit`.
    #[must_use]
    pub const fn fits(&self, limit: &Self) -> bool {
        self.0 <= limit.0
    }

    /// The count.
    #[must_use]
    pub const fn count(&self) -> u32 {
        self.0
    }
}

/// The bean that holds the length of the buffer. The caller owns its slot
/// and lends it to the modules.
#[derive(Default, Module)]
#[config(state = Persist<Words>)]
pub struct Size;

impl Size {
    /// The slot of a buffer of `words`.
    #[must_use]
    pub fn slot(words: Words) -> Slot<Self> {
        Slot::new(Self, Persist::new(words))
    }
}
