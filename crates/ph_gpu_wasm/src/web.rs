//! The browser host: the device and the buffers live in JavaScript, and a
//! serial names each. The host answers zero for a failure.

use ph_gpu::{BUFFER_CREATION_FAILED, DEVICE_UNAVAILABLE, ErrorCode, Words};

pub(crate) use crate::serial::Serial;

#[link(wasm_import_module = "ph_gpu")]
unsafe extern "C" {
    fn device_create() -> u32;
    fn buffer_create(device: u32, words: u32) -> u32;
    fn buffer_destroy(device: u32, buffer: u32);
    fn device_destroy(device: u32);
}

/// The serial the host answered with, or `code`: its zero is a failure.
fn made(answer: u32, code: ErrorCode) -> Result<Serial, ErrorCode> {
    Serial::named(answer).ok_or(code)
}

pub(crate) fn create_device() -> Result<Serial, ErrorCode> {
    // SAFETY: the import takes no memory argument.
    made(unsafe { device_create() }, DEVICE_UNAVAILABLE)
}

pub(crate) fn create_buffer(device: Serial, words: &Words) -> Result<Serial, ErrorCode> {
    // SAFETY: the import takes a serial and a count, not memory.
    let answer = unsafe { buffer_create(device.number(), words.count()) };
    made(answer, BUFFER_CREATION_FAILED)
}

pub(crate) fn destroy_buffer(device: Serial, buffer: Serial) {
    // SAFETY: the import takes serials, not memory.
    unsafe { buffer_destroy(device.number(), buffer.number()) };
}

pub(crate) fn destroy_device(device: Serial) {
    // SAFETY: the import takes a serial, not memory.
    unsafe { device_destroy(device.number()) };
}
