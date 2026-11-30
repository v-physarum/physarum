//! The empty pipeline tip of a data: [`StartDesc`] and its config. The tip
//! is a `Context`, hence a [`Descriptor`](crate::Descriptor).

use core::marker::PhantomData;

use crate::common::config::{Config, OfConfig};
use crate::container::data::DataInfo;
use crate::container::operators::build::NeedInit;
use crate::container::operators::map::block::{Empty, Open};
use crate::container::operators::map::entries::{EmptyStages, MapList};
use crate::container::operators::pipeline::{Context, Ctx, NoSystems, Pipe};
use crate::container::operators::resources::resource::Live;

/// Empty map list.
pub struct EmptyMap;

impl Config for EmptyMap {
    type Type = MapList<OfConfig<EmptyStages>, (), Open<(), Empty>>;
}

/// Fresh context tip at [`Query`](crate::container::operators::init::Query)`::query`.
///
/// The tip is [`OfConfig`]`<`[`StartCfg`]`<Self>>`.
/// It is not spelled on `query`.
pub trait StartDesc: DataInfo + Sized {
    /// Empty [`Context`] for this data (`NeedInit`, no args, no maps).
    type Ctx: Context<Data = Self>;
    /// Builds that tip.
    fn start_ctx() -> Self::Ctx;
}

/// Config: empty args, [`NeedInit`], no init system, empty map list.
///
/// Generics: `H` data.
#[doc(hidden)]
pub struct StartCfg<H> {
    _markers: PhantomData<H>,
}

impl Config for NoSystems {
    type Type = Pipe<Self, OfConfig<EmptyMap>>;
}

// Generics: `H` data.
impl<H> Config for StartCfg<H>
where
    H: DataInfo,
{
    type Type = Ctx<H, Live<()>, NeedInit, OfConfig<NoSystems>>;
}

// Generics: `H` data.
impl<H> StartCfg<H>
where
    H: DataInfo,
{
    fn apply(self) -> OfConfig<Self> {
        let StartCfg { _markers: _ } = self;
        Ctx::new(Pipe::new(NoSystems, MapList::empty()))
    }
}

// Generics: `B` data.
impl<B> StartDesc for B
where
    B: DataInfo,
{
    type Ctx = OfConfig<StartCfg<B>>;

    fn start_ctx() -> Self::Ctx {
        StartCfg { _markers: PhantomData }.apply()
    }
}
