//! `query()` — start an [`Init`] pipeline (step trait, not on [`BeanInfo`](crate::BeanInfo)).

use crate::container::operators::init::Init;
use crate::container::operators::init::info::StartDesc;

/// Starts a pipeline whose status is [`NeedInit`](crate::NeedInit).
///
/// Separate from the meta trait [`BeanInfo`](crate::BeanInfo) (rule 14).
pub trait Query: Sized {
    /// [`Init`] over the bean's [`StartDesc::Ctx`](crate::container::operators::init::StartDesc).
    type Out;
    /// Event path is `()` until `.filter` installs an `On` spine.
    fn query() -> Self::Out;
}

// Generics: `B` right / bean.
impl<B> Query for B
where
    B: StartDesc,
{
    type Out = Init<(), B::Ctx>;

    fn query() -> Self::Out {
        Init::new(B::start_ctx())
    }
}
