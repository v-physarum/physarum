//! The reference host: it makes nothing on a GPU. It counts the resources
//! that are live and records the calls, on the thread of the test.

use std::cell::RefCell;

use ph_gpu::{BUFFER_CREATION_FAILED, DEVICE_UNAVAILABLE, ErrorCode, Words};

pub(crate) use crate::serial::Serial;

/// One call the reference host received.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Call {
    /// A device was made.
    DeviceMade,
    /// A buffer of this length was made.
    BufferMade(Words),
    /// A buffer was released.
    BufferReleased,
    /// A device was released.
    DeviceReleased,
}

/// The resources that are live.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Live {
    /// Devices made and not released.
    pub devices: u32,
    /// Buffers made and not released.
    pub buffers: u32,
}

struct Record {
    live: Live,
    calls: Vec<Call>,
    fail_buffer: bool,
    /// The serial of the handle made last.
    made: u32,
}

thread_local! {
    static RECORD: RefCell<Record> = const {
        RefCell::new(Record {
            live: Live { devices: 0, buffers: 0 },
            calls: Vec::new(),
            fail_buffer: false,
            made: 0,
        })
    };
}

/// Runs `change` over the record of this thread.
/// Generics: `T` what `change` gives.
fn record<T>(change: impl FnOnce(&mut Record) -> T) -> T {
    RECORD.with_borrow_mut(change)
}

/// Forgets the calls and the failure asked for. The live counts stay.
pub fn reset() {
    record(|record| {
        record.calls.clear();
        record.fail_buffer = false;
    });
}

/// Makes the next buffer fail, once.
pub fn fail_next_buffer() {
    record(|record| record.fail_buffer = true);
}

/// The calls since the last [`reset`], in order.
#[must_use]
pub fn calls() -> Vec<Call> {
    record(|record| record.calls.clone())
}

/// The resources that are live on this thread.
#[must_use]
pub fn live() -> Live {
    record(|record| record.live)
}

/// A new serial: the host never repeats one, and none is zero.
fn serial(record: &mut Record) -> Option<Serial> {
    record.made += 1;
    Serial::named(record.made)
}

pub(crate) fn create_device() -> Result<Serial, ErrorCode> {
    record(|record| {
        record.live.devices += 1;
        record.calls.push(Call::DeviceMade);
        serial(record)
    })
    .ok_or(DEVICE_UNAVAILABLE)
}

pub(crate) fn create_buffer(_device: Serial, words: &Words) -> Result<Serial, ErrorCode> {
    if record(|record| core::mem::take(&mut record.fail_buffer)) {
        return Err(BUFFER_CREATION_FAILED);
    }
    record(|record| {
        record.live.buffers += 1;
        record.calls.push(Call::BufferMade(words.clone()));
        serial(record)
    })
    .ok_or(BUFFER_CREATION_FAILED)
}

pub(crate) fn destroy_buffer(_device: Serial, _buffer: Serial) {
    record(|record| {
        record.live.buffers -= 1;
        record.calls.push(Call::BufferReleased);
    });
}

pub(crate) fn destroy_device(_device: Serial) {
    record(|record| {
        record.live.devices -= 1;
        record.calls.push(Call::DeviceReleased);
    });
}
