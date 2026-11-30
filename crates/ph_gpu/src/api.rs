//! What a platform implements: its handles and the calls on them.

use ph_beans::{ErrorCode, No, Primitive, Property};

use crate::size::Words;

/// The platform could not make a device.
pub const DEVICE_UNAVAILABLE: ErrorCode = ErrorCode(1);
/// The platform could not make a buffer.
pub const BUFFER_CREATION_FAILED: ErrorCode = ErrorCode(2);
/// A length is zero or above the limit.
pub const INVALID_LENGTH: ErrorCode = ErrorCode(3);
/// A handle names nothing: it was never made, or was destroyed.
pub const INVALID_HANDLE: ErrorCode = ErrorCode(4);

/// A platform: the handles it declares, how it makes them and how it
/// destroys them. A handle is a property, the state of a resource bean;
/// its default names nothing.
pub trait Backend: 'static {
    /// The handle of a device.
    type Device: Property<Kind = Primitive, Track = No> + Default + 'static;
    /// The handle of a buffer, made on a device.
    type Buffer: Property<Kind = Primitive, Track = No> + Default + 'static;

    /// Makes a device whose buffers hold up to `limit`.
    ///
    /// # Errors
    /// The code of the platform, [`DEVICE_UNAVAILABLE`] when it has none.
    fn create_device(limit: &Words) -> Result<Self::Device, ErrorCode>;

    /// Makes a buffer of `words` on `device`.
    ///
    /// # Errors
    /// The code of the platform, [`BUFFER_CREATION_FAILED`] when it has
    /// none.
    fn create_buffer(device: &Self::Device, words: &Words) -> Result<Self::Buffer, ErrorCode>;

    /// Destroys `buffer` on the device it was made on, which still exists.
    fn destroy_buffer(buffer: &mut Self::Buffer, device: &Self::Device);

    /// Destroys `device`. Its buffers were destroyed before it.
    fn destroy_device(device: &mut Self::Device);
}
