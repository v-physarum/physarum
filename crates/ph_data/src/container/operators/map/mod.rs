//! Systems of a pipeline: `.map`, the map list, the one walk over it, and
//! its descriptor.

pub(crate) mod block;
pub mod entries;
pub(crate) mod info;
pub(crate) mod list;
pub(crate) mod step;

pub use entries::{MAX_MAP_SYSTEMS, MapEntry, MapList};
pub use info::CarrierDesc;
pub use list::{End, Full, Group, Head, List};
pub use step::{MapSys, Sys};
