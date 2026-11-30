//! The life cycle of a session over a platform made for the test: a device,
//! then a buffer on it, destroyed in the opposite order.

#![forbid(unsafe_code)]
#![allow(missing_docs)]

use std::cell::RefCell;

use ph_derive::Property;
use ph_gpu::{
    BUFFER_CREATION_FAILED, Backend, DEVICE_UNAVAILABLE, ErrorCode, INVALID_LENGTH, MAX_WORDS,
    MIN_WORDS, Session, Words,
};

/// The handles of the test platform: one number each. Zero names nothing.
const DEVICE: u32 = 7;
const BUFFER: u32 = 9;

#[derive(Default, Property)]
struct Device(u32);

#[derive(Default, Property)]
struct Buffer(u32);

/// One call the platform received.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Call {
    DeviceMade(u32),
    /// The length of the buffer, and whether it was given the device made.
    BufferMade(u32, OnDevice),
    BufferReleased,
    DeviceReleased,
}

/// Whether a buffer was made on the device the platform made.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum OnDevice {
    Yes,
    No,
}

thread_local! {
    /// The calls of the test on this thread, in order.
    static CALLS: RefCell<Vec<Call>> = const { RefCell::new(Vec::new()) };
}

fn record(call: Call) {
    CALLS.with_borrow_mut(|calls| calls.push(call));
}

fn calls() -> Vec<Call> {
    CALLS.with_borrow(Clone::clone)
}

/// What the test platform fails at.
const WORKS: u8 = 0;
const NO_DEVICE: u8 = 1;
const NO_BUFFER: u8 = 2;

/// The test platform. `FAIL` picks the call that fails.
struct Fake<const FAIL: u8>;

impl<const FAIL: u8> Backend for Fake<FAIL> {
    type Device = Device;
    type Buffer = Buffer;

    fn create_device(limit: &Words) -> Result<Device, ErrorCode> {
        if FAIL == NO_DEVICE {
            return Err(DEVICE_UNAVAILABLE);
        }
        record(Call::DeviceMade(limit.count()));
        Ok(Device(DEVICE))
    }

    fn create_buffer(device: &Device, words: &Words) -> Result<Buffer, ErrorCode> {
        if FAIL == NO_BUFFER {
            return Err(BUFFER_CREATION_FAILED);
        }
        let on = if device.0 == DEVICE {
            OnDevice::Yes
        } else {
            OnDevice::No
        };
        record(Call::BufferMade(words.count(), on));
        Ok(Buffer(BUFFER))
    }

    // A buffer is destroyed on its device, which still exists.
    fn destroy_buffer(buffer: &mut Buffer, device: &Device) {
        assert_eq!(buffer.0, BUFFER);
        assert_eq!(device.0, DEVICE);
        record(Call::BufferReleased);
    }

    fn destroy_device(device: &mut Device) {
        assert_eq!(device.0, DEVICE);
        record(Call::DeviceReleased);
    }
}

const LENGTH: u32 = 4;

fn length() -> Words {
    Words::new(LENGTH).expect("a valid length")
}

// The buffer is made on the device that was made, and released before it.
#[test]
fn a_session_makes_the_device_then_the_buffer_and_releases_them_backwards() {
    let session = Session::<Fake<WORKS>>::new(length()).expect("init succeeds");
    assert_eq!(session.words(), &length());
    assert_eq!(
        calls(),
        [
            Call::DeviceMade(LENGTH),
            Call::BufferMade(LENGTH, OnDevice::Yes)
        ]
    );
    session.destroy();
    assert_eq!(
        calls(),
        [
            Call::DeviceMade(LENGTH),
            Call::BufferMade(LENGTH, OnDevice::Yes),
            Call::BufferReleased,
            Call::DeviceReleased,
        ]
    );
}

// The buffer made nothing, so only the device is released.
#[test]
fn a_buffer_that_fails_releases_the_device() {
    let failed = Session::<Fake<NO_BUFFER>>::new(length()).err();
    assert_eq!(failed, Some(BUFFER_CREATION_FAILED));
    assert_eq!(calls(), [Call::DeviceMade(LENGTH), Call::DeviceReleased]);
}

// Nothing was made: nothing is released, and the buffer is not asked for.
#[test]
fn a_device_that_fails_releases_nothing() {
    let failed = Session::<Fake<NO_DEVICE>>::new(length()).err();
    assert_eq!(failed, Some(DEVICE_UNAVAILABLE));
    assert_eq!(calls(), []);
}

// The bounds are the constants the crate names: a length outside them is
// refused, and each bound itself is a length.
#[test]
fn a_length_is_between_the_bounds_of_a_buffer() {
    assert_eq!(Words::new(MIN_WORDS - 1), Err(INVALID_LENGTH));
    assert_eq!(Words::new(MAX_WORDS + 1), Err(INVALID_LENGTH));
    assert_eq!(
        Words::new(MIN_WORDS).as_ref().map(Words::count),
        Ok(MIN_WORDS)
    );
    assert_eq!(
        Words::new(MAX_WORDS).as_ref().map(Words::count),
        Ok(MAX_WORDS)
    );
}
