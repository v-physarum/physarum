//! The handles: a device and a buffer, each the serial the host gave and a
//! length.
//!
//! A handle is a property, the state of a resource bean of `ph_gpu`. A
//! serial of zero names nothing, as the slot of a bean does before its
//! init. The length is the limit of a device, the words of a buffer.

use ph_derive::Property;
use ph_gpu::{ErrorCode, INVALID_HANDLE, INVALID_LENGTH, Words};

use crate::host::{self, Serial};

/// What a handle keeps: a serial and a length.
type Parts = [u32; PARTS];
/// The numbers of a handle.
const PARTS: usize = 2;

/// The handle of a device: its serial and the most words a buffer on it
/// holds.
#[derive(Default, Property)]
pub struct Device(Parts);

/// The handle of a buffer: its serial and its length in words.
#[derive(Default, Property)]
pub struct Buffer(Parts);

/// The handle of what the host named `serial`, with `length`.
fn pack(serial: Serial, length: &Words) -> Parts {
    [serial.number(), length.count()]
}

/// The serial and the length a handle keeps, when it names something.
fn unpack(handle: Parts) -> Option<(Serial, Words)> {
    let [serial, length] = handle;
    Some((Serial::named(serial)?, Words::new(length).ok()?))
}

impl Device {
    pub(crate) fn make(limit: &Words) -> Result<Self, ErrorCode> {
        Ok(Self(pack(host::create_device()?, limit)))
    }

    pub(crate) fn destroy(&mut self) {
        if let Some((serial, _limit)) = unpack(core::mem::take(&mut self.0)) {
            host::destroy_device(serial);
        }
    }

    /// The most words a buffer on this device holds. `None` while the
    /// handle names nothing.
    #[must_use]
    pub fn limit(&self) -> Option<Words> {
        unpack(self.0).map(|(_serial, limit)| limit)
    }
}

impl Buffer {
    pub(crate) fn make(device: &Device, words: &Words) -> Result<Self, ErrorCode> {
        let (on, limit) = unpack(device.0).ok_or(INVALID_HANDLE)?;
        if !words.fits(&limit) {
            return Err(INVALID_LENGTH);
        }
        Ok(Self(pack(host::create_buffer(on, words)?, words)))
    }

    pub(crate) fn destroy(&mut self, device: &Device) {
        let buffer = unpack(core::mem::take(&mut self.0));
        if let (Some((serial, _words)), Some((on, _limit))) = (buffer, unpack(device.0)) {
            host::destroy_buffer(on, serial);
        }
    }

    /// The length of the buffer. `None` while the handle names nothing.
    #[must_use]
    pub fn words(&self) -> Option<Words> {
        unpack(self.0).map(|(_serial, words)| words)
    }
}
