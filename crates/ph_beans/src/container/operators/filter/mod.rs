//! Filters and events: the predicate AST in [`ast`], and the events a
//! filter listens to in [`event`] — emit, defer and forward to a child.

pub mod ast;
pub mod event;

/// Filter / emit / wait path failure.
///
/// Generics: `V` code — see [`docs/errors.md`](../../../../docs/errors.md).
pub struct FilterError<const V: usize>;
