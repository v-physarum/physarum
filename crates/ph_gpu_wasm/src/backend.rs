//! The platforms: each implements `ph_gpu::Backend` over the handles.

use ph_gpu::{Backend, ErrorCode, Words};

use crate::resources::{Buffer, Device};

/// The browser platform: WebGPU behind the imports of the host.
#[cfg(target_arch = "wasm32")]
pub struct WasmBackend;

/// The reference platform: resources kept in memory, for tests. It is not
/// a native GPU.
#[cfg(not(target_arch = "wasm32"))]
pub struct ReferenceBackend;

/// The platform of this target.
#[cfg(target_arch = "wasm32")]
type Platform = WasmBackend;
#[cfg(not(target_arch = "wasm32"))]
type Platform = ReferenceBackend;

impl Backend for Platform {
    type Device = Device;
    type Buffer = Buffer;

    fn create_device(limit: &Words) -> Result<Device, ErrorCode> {
        Device::make(limit)
    }

    fn create_buffer(device: &Device, words: &Words) -> Result<Buffer, ErrorCode> {
        Buffer::make(device, words)
    }

    fn destroy_buffer(buffer: &mut Buffer, device: &Device) {
        buffer.destroy(device);
    }

    fn destroy_device(device: &mut Device) {
        device.destroy();
    }
}
