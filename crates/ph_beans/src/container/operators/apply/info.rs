//! What a bean declares about its operators ([`Applies`]), read from the
//! side of the operator ([`DeclaredBy`]), and the facts of an applied
//! operator: it provides nothing ([`Unprovided`]) and counts as a forwarded
//! child ([`Steps`]).

use crate::common::tuple::each::SlotType;
use crate::container::bean::info::BeanInfo;
use crate::container::operators::apply::operator::Applied;
use crate::container::operators::build::built::{PipelineError, Valid};
use crate::container::operators::build::info::ModuleDesc;
use crate::container::operators::map::entries::Forward;
use crate::container::operators::map::info::Steps;
use crate::container::operators::resources::info::OpOk;
use crate::container::operators::resources::read::Claim;

/// Bean `Self` declares operator `O`. The impl is the declaration, and its
/// `where` clause is the fit check: `Self` holds every bean `O` uses, under
/// an access it can lend.
///
/// Generics: `O` operator.
#[diagnostic::on_unimplemented(
    message = "`{O}` is not among the operators of `{Self}`: Descriptor::Status = `PipelineError<15>`",
    label = "`{O}` is not among the operators of `{Self}`",
    note = "list it in the operators of `{Self}`; PipelineError<15> — docs/errors.md"
)]
pub trait Applies<O: BeanInfo>: BeanInfo
where
    O::Injects: Claim<Self, Reach: OpOk>,
{
}

/// Operator `Self` is declared by bean `B`: [`Applies`] read from the side
/// of the operator.
///
/// A step asks this, not `B: Applies<O>`: with the bean known and the
/// operator still to be inferred, the compiler would take the operator
/// from the one `Applies` impl the bean has, and report a wrong argument
/// in place of an operator that is not declared.
/// The compiler reports the missing `Applies` impl, with its message.
/// Generics: `B` the bean that declares the operator.
#[doc(hidden)]
pub trait DeclaredBy<B> {}

// Generics: `O` operator, `B` bean.
impl<O, B> DeclaredBy<B> for O
where
    O: BeanInfo<Injects: Claim<B, Reach: OpOk>>,
    B: Applies<O>,
{
}

/// Type map: an operator provides nothing, so every entry of its provides
/// is `PipelineError<14>`. An empty list reads `Valid`
/// ([`Shape`](crate::common::tuple::each::Shape)).
#[doc(hidden)]
pub struct Unprovided;

// Generics: `E` provided entry.
impl<E> SlotType<E> for Unprovided {
    type Out = ();
    type Status = PipelineError<14>;
    type ReadStatus = Valid;
}

// An applied operator counts as a forwarded child does.
// Generics: `O` operator, `B` module.
impl<O, B> Steps for Applied<O, B> {
    const DESC: ModuleDesc = <Forward<O, B> as Steps>::DESC;
}
