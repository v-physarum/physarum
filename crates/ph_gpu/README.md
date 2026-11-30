# ph_gpu

The life cycle of GPU resources over [`ph_beans`](../ph_beans/README.md): a device, then a buffer on it. The crate forbids unsafe code and depends on no platform.

TODO: the owner has not defined the purpose of this crate past the life cycle. Submitting work and reading it back wait for systems that take arguments.

## The platform

A platform crate implements `Backend`. It declares the two handles, each a property, and the calls on them. `ph_gpu` keeps a handle as the state of a resource bean and never reads it: it calls the platform.

| Item | Meaning |
| --- | --- |
| `Backend::Device`, `Backend::Buffer` | the handles of the platform |
| `create_device(limit)` | makes a device whose buffers hold up to `limit` words |
| `create_buffer(&device, words)` | makes a buffer on a device |
| `destroy_buffer(&mut buffer, &device)` | destroys a buffer on its device, which still exists |
| `destroy_device(&mut device)` | destroys a device |

The default of a handle names nothing: the slot of a bean holds it until its init runs. A handle is destroyed by `Session::destroy` only.

## The modules

`Gpu<F>` is the root. It provides `Device<F>`, then `Buffer<F>`, and injects `Size`, the bean that holds the length (`Words`, `MIN_WORDS` to `MAX_WORDS`). `Buffer<F>` injects `Device<F>`. The root forwards the device, then the buffer, and its block of `Destroy` names them the other way round: the pipeline writes the order of both.

```text
init:     device -> buffer
destroy:  buffer -> device
a buffer that fails: the device is destroyed, the code is returned
```

```rust
let session = Session::<Platform>::new(Words::new(4)?)?;
session.destroy();
```

A session that is dropped without `destroy` destroys nothing.

## Errors

A failure is an `ErrorCode`: `DEVICE_UNAVAILABLE` (1), `BUFFER_CREATION_FAILED` (2), `INVALID_LENGTH` (3), `INVALID_HANDLE` (4). A platform may return its own codes.

## License

Licensed under the [GNU GPL v3 or later](../../LICENSE) (`GPL-3.0-or-later`).
