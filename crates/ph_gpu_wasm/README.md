# ph_gpu_wasm

The WASM platform of [`ph_gpu`](../ph_gpu/README.md): the resources and the calls that make and release them.

TODO: the owner has not defined the purpose of this crate past the life cycle of a device and a buffer.

## Handles

```rust
#[derive(Default, Property)]
pub struct Device([u32; 2]);

#[derive(Default, Property)]
pub struct Buffer([u32; 2]);
```

Each is a pair of numbers: the serial the host gave, and a length (the limit of a device, the words of a buffer). No pointer is kept. The only `unsafe` blocks are the calls of the browser imports in `web.rs`, which take serials and counts, no memory.

- Serial zero names nothing: it is the default, what the slot of a bean holds before its init.
- A call on a handle that names nothing does nothing: `create_buffer` returns `INVALID_HANDLE`, `limit` and `words` give `None`, a destroy is skipped.
- A destroyed handle names nothing, so a second destroy does nothing.

## Platforms

| Target | Platform | Host |
| --- | --- | --- |
| `wasm32` | `WasmBackend` | the browser, through the imports of the module `ph_gpu`: `device_create`, `buffer_create`, `buffer_destroy` (device and buffer), `device_destroy` |
| any other | `ReferenceBackend` | a reference that makes nothing on a GPU: it counts the live resources and records the calls (`reference`), for tests |

`Session` is `ph_gpu::Session` over the platform of the target.

## Not ported yet

Uploading input, dispatching and reading back, and the browser example, wait for systems that take arguments in `ph_beans`.

## License

Licensed under the [GNU GPL v3 or later](../../LICENSE) (`GPL-3.0-or-later`).
