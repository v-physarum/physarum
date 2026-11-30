//! The reference platform through the public API: a session over it, and
//! handles that name nothing.

#![cfg(not(target_arch = "wasm32"))]
#![forbid(unsafe_code)]
#![allow(missing_docs)]

use ph_gpu::{BUFFER_CREATION_FAILED, Backend, INVALID_HANDLE, INVALID_LENGTH, Words};
use ph_gpu_wasm::reference::{Call, Live, calls, fail_next_buffer, live, reset};
use ph_gpu_wasm::{Buffer, Device, ReferenceBackend, Session};

const LENGTH: u32 = 4;
/// The lengths of the buffers of two sessions that live together.
const SHORT: u32 = 1;
const LONG: u32 = 2;
/// How often a destroy is called on one handle.
const TWICE: u32 = 2;
const NOTHING: Live = Live { devices: 0, buffers: 0 };
const ONE_OF_EACH: Live = Live { devices: 1, buffers: 1 };
const TWO_OF_EACH: Live = Live { devices: 2, buffers: 2 };

fn words(count: u32) -> Words {
    Words::new(count).expect("a valid length")
}

#[test]
fn a_session_makes_and_destroys_the_resources_of_the_platform() {
    reset();
    let session = Session::new(words(LENGTH)).expect("init succeeds");
    assert_eq!(live(), ONE_OF_EACH);
    session.destroy();
    assert_eq!(live(), NOTHING);
    assert_eq!(
        calls(),
        [
            Call::DeviceMade,
            Call::BufferMade(words(LENGTH)),
            Call::BufferReleased,
            Call::DeviceReleased
        ]
    );
}

#[test]
fn a_buffer_that_fails_leaves_nothing_live() {
    reset();
    fail_next_buffer();
    assert_eq!(
        Session::new(words(LENGTH)).err(),
        Some(BUFFER_CREATION_FAILED)
    );
    assert_eq!(live(), NOTHING);
    assert_eq!(calls(), [Call::DeviceMade, Call::DeviceReleased]);
}

#[test]
fn two_sessions_keep_their_own_resources() {
    reset();
    let first = Session::new(words(SHORT)).expect("init succeeds");
    let second = Session::new(words(LONG)).expect("init succeeds");
    assert_eq!(live(), TWO_OF_EACH);
    first.destroy();
    assert_eq!(live(), ONE_OF_EACH);
    second.destroy();
    assert_eq!(live(), NOTHING);
}

// The handle of a bean names nothing before its init: the platform makes
// no buffer on it and destroys nothing for it.
#[test]
fn a_handle_that_names_nothing_is_refused() {
    reset();
    let mut device = Device::default();
    assert_eq!(device.limit(), None);
    let buffer = ReferenceBackend::create_buffer(&device, &words(LENGTH));
    assert_eq!(buffer.err(), Some(INVALID_HANDLE));
    let mut buffer = Buffer::default();
    assert_eq!(buffer.words(), None);
    ReferenceBackend::destroy_buffer(&mut buffer, &device);
    ReferenceBackend::destroy_device(&mut device);
    assert_eq!(calls(), []);
}

// A destroyed handle names nothing: a second call destroys nothing.
#[test]
fn a_second_destroy_does_nothing() {
    reset();
    let mut device = ReferenceBackend::create_device(&words(LENGTH)).expect("a device");
    let mut buffer = ReferenceBackend::create_buffer(&device, &words(LENGTH)).expect("a buffer");
    assert_eq!(device.limit(), Some(words(LENGTH)));
    assert_eq!(buffer.words(), Some(words(LENGTH)));
    for _ in 0..TWICE {
        ReferenceBackend::destroy_buffer(&mut buffer, &device);
    }
    for _ in 0..TWICE {
        ReferenceBackend::destroy_device(&mut device);
    }
    assert_eq!(live(), NOTHING);
    assert_eq!(
        calls(),
        [
            Call::DeviceMade,
            Call::BufferMade(words(LENGTH)),
            Call::BufferReleased,
            Call::DeviceReleased
        ]
    );
}

#[test]
fn a_buffer_longer_than_the_limit_of_its_device_is_refused() {
    reset();
    let mut device = ReferenceBackend::create_device(&words(LENGTH)).expect("a device");
    let long = ReferenceBackend::create_buffer(&device, &words(LENGTH + 1));
    assert_eq!(long.err(), Some(INVALID_LENGTH));
    ReferenceBackend::destroy_device(&mut device);
    assert_eq!(live(), NOTHING);
}
