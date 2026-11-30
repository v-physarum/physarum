//! One device and one buffer on it.

use ph_beans::{ErrorCode, Nested, NoState, Owned, Run, Slot};

use crate::api::Backend;
use crate::modules::{Buffer, Device, Gpu};
use crate::size::{Size, Words};

/// The instance of [`Gpu`]: the nodes of its two children.
/// Generics: `F` the platform.
type Instance<F> = Owned<NoState, (Nested<Buffer<F>>, Nested<Device<F>>)>;

/// A device and a buffer of one length, made together and destroyed
/// together. Generics: `F` the platform.
pub struct Session<F: Backend> {
    size: Slot<Size>,
    instance: Instance<F>,
}

// Generics: `F` the platform.
impl<F: Backend> Session<F> {
    /// Makes the device, then the buffer of `words` on it.
    ///
    /// # Errors
    /// The code of the resource that failed. A device made before a
    /// buffer that failed is destroyed first.
    pub fn new(words: Words) -> Result<Self, ErrorCode> {
        let size = Size::slot(words);
        let instance = Gpu::<F>::init(&size)?;
        Ok(Self { size, instance })
    }

    /// The length of the buffer.
    #[must_use]
    pub fn words(&self) -> &Words {
        &self.size.state
    }

    /// Destroys the buffer, then the device. A session that is dropped
    /// without this call destroys nothing.
    pub fn destroy(self) {
        Gpu::<F>::destroy(self.instance, &self.size);
    }
}
