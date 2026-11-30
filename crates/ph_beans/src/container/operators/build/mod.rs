//! Sealing and running a pipeline: `.build()`, `setup`, and the runtime
//! calls of [`Tick`].

pub(crate) mod built;
pub(crate) mod info;
pub(crate) mod life;
pub(crate) mod run;

pub use built::{
    Built, NeedBuild, NeedInit, PipelineError, PipelineOk, Setup, Tick, Valid, WarnUnusedArgs,
};
pub use info::ModuleDesc;
pub use run::{Key, Run, Update};
