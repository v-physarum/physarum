//! The modules that own the resources.

use core::marker::PhantomData;

use ph_data::{
    At, DataInfo, Destroy, ErrorCode, Get, Ix, Marker, Mut, NoState, Persist, Query, Setup, Tick,
};

use crate::api::Backend;
use crate::size::{Size, Words};

/// The root module: it provides the buffer and the device it is made on.
/// Generics: `F` the platform.
pub struct Gpu<F>(PhantomData<fn() -> F>);

/// The module that owns the device. Generics: `F` the platform.
pub struct Device<F>(PhantomData<fn() -> F>);

/// The module that owns the buffer, made on the device of [`Device`].
/// Generics: `F` the platform.
pub struct Buffer<F>(PhantomData<fn() -> F>);

// `impl_data!` takes no generic data in its lists, so the three modules
// are declared by hand. Generics: `F` the platform.
impl<F: Backend> DataInfo for Gpu<F> {
    type Provides = (Mut<Buffer<F>>, Mut<Device<F>>);
    type Injects = Get<Size>;
    type Entries = (Mut<Buffer<F>>, Mut<Device<F>>, Get<Size>);
    type State = NoState;
}

// Generics: `F` the platform.
impl<F: Backend> At<Buffer<F>> for Gpu<F> {
    type Ix = Ix<0>;
}

// Generics: `F` the platform.
impl<F: Backend> At<Device<F>> for Gpu<F> {
    type Ix = Ix<1>;
}

// Generics: `F` the platform.
impl<F: Backend> At<Size> for Gpu<F> {
    type Ix = Ix<2>;
}

// Generics: `F` the platform.
impl<F: Backend> DataInfo for Device<F> {
    type Provides = ();
    type Injects = Get<Size>;
    type Entries = (Get<Size>,);
    type State = Persist<F::Device>;
}

// Generics: `F` the platform.
impl<F: Backend> At<Size> for Device<F> {
    type Ix = Ix<0>;
}

// Generics: `F` the platform.
impl<F: Backend> DataInfo for Buffer<F> {
    type Provides = ();
    type Injects = (Get<Device<F>>, Get<Size>);
    type Entries = (Get<Device<F>>, Get<Size>);
    type State = Persist<F::Buffer>;
}

// Generics: `F` the platform.
impl<F: Backend> At<Device<F>> for Buffer<F> {
    type Ix = Ix<0>;
}

// Generics: `F` the platform.
impl<F: Backend> At<Size> for Buffer<F> {
    type Ix = Ix<1>;
}

// Generics: `F` the platform.
impl<F> Default for Gpu<F> {
    fn default() -> Self {
        Self(PhantomData)
    }
}

// Generics: `F` the platform.
impl<F> Default for Device<F> {
    fn default() -> Self {
        Self(PhantomData)
    }
}

// Generics: `F` the platform.
impl<F> Default for Buffer<F> {
    fn default() -> Self {
        Self(PhantomData)
    }
}

fn make_device<F: Backend>(words: &Words) -> Result<F::Device, ErrorCode> {
    F::create_device(words)
}

fn make_buffer<F: Backend>(args: (&F::Device, &Words)) -> Result<F::Buffer, ErrorCode> {
    let (device, words) = args;
    F::create_buffer(device, words)
}

fn end_device<F: Backend>(device: &mut F::Device, _words: &Words) {
    F::destroy_device(device);
}

fn end_buffer<F: Backend>(buffer: &mut F::Buffer, args: (&F::Device, &Words)) {
    let (device, _words) = args;
    F::destroy_buffer(buffer, device);
}

// The `.forward` writes the order of init: the buffer is made on the
// device, so it is named after it. The block of `Destroy` writes the
// order of destroying: the buffer goes while its device exists.
// Generics: `F` the platform.
impl<F: Backend> Setup for Gpu<F> {
    fn setup(self) -> impl Tick<Self> {
        Self::query()
            .forward(Device::<F>::MUT & Buffer::<F>::MUT)
            .filter(Destroy::ON)
            .forward(Buffer::<F>::MUT & Device::<F>::MUT)
            .build()
    }
}

// Generics: `F` the platform.
impl<F: Backend> Setup for Device<F> {
    fn setup(self) -> impl Tick<Self> {
        Self::query()
            .inject_resources(*Size::T)
            .try_init_state(make_device::<F>)
            .release_state(end_device::<F>)
            .build()
    }
}

// Generics: `F` the platform.
impl<F: Backend> Setup for Buffer<F> {
    fn setup(self) -> impl Tick<Self> {
        Self::query()
            .inject_resources(*Device::<F>::T & *Size::T)
            .try_init_state(make_buffer::<F>)
            .release_state(end_buffer::<F>)
            .build()
    }
}
