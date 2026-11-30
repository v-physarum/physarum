//! Predicate and event nodes. `&`, `|`, and `!` build them.
//!
//! RHS is always [`FilterOperand`] (one bound — not a RHS matrix). Each local
//! AST node needs its own `BitAnd` / `BitOr` / `Not`: a blanket
//! `impl<L: FilterOperand> BitAnd<R> for L` hits the orphan rule (E0210).
//! Prefer that residual over any Get×Mut×node product table. Rule 6: no
//! `macro_rules!` here to “save” the arms.

use core::marker::PhantomData;
use core::ops::{BitAnd, BitOr, Index, Not as OpsNot};

use crate::container::data::{Get, Mut};
use crate::container::operators::filter::ast::shape::{
    Asks, Here, NodeForm, PairBody, Read, Scans, Skip,
};

/// `A & B`.
/// Generics: `A` left child, `B` right child.
pub struct And<A, B> {
    _markers: PhantomData<(A, B)>,
}

// Generics: `A` left / child, `B` right child.
impl<A, B> Copy for And<A, B> {}

// Generics: `A` left / child, `B` right child.
impl<A, B> Clone for And<A, B> {
    fn clone(&self) -> Self {
        *self
    }
}

// Generics: `A` left / child, `B` right child.
impl<A, B> Default for And<A, B> {
    fn default() -> Self {
        Self::new()
    }
}

// Generics: `A` left / child, `B` right.
impl<A, B> And<A, B> {
    /// Builds `A & B`.
    #[must_use]
    pub const fn new() -> Self {
        Self { _markers: PhantomData }
    }
}

/// `A | B`.
/// Generics: `A` left child, `B` right child.
pub struct Or<A, B> {
    _markers: PhantomData<(A, B)>,
}

// Generics: `A` left / child, `B` right child.
impl<A, B> Copy for Or<A, B> {}

// Generics: `A` left / child, `B` right child.
impl<A, B> Clone for Or<A, B> {
    fn clone(&self) -> Self {
        *self
    }
}

// Generics: `A` left / child, `B` right child.
impl<A, B> Default for Or<A, B> {
    fn default() -> Self {
        Self::new()
    }
}

// Generics: `A` left / child, `B` right.
impl<A, B> Or<A, B> {
    /// Builds `A | B`.
    #[must_use]
    pub const fn new() -> Self {
        Self { _markers: PhantomData }
    }
}

/// `!A`.
/// Generics: `A` child.
pub struct Not<A> {
    _markers: PhantomData<A>,
}

// Generics: `A` left / child.
impl<A> Copy for Not<A> {}

// Generics: `A` left / child.
impl<A> Clone for Not<A> {
    fn clone(&self) -> Self {
        *self
    }
}

// Generics: `A` left / child.
impl<A> Default for Not<A> {
    fn default() -> Self {
        Self::new()
    }
}

// Generics: `A` left / child.
impl<A> Not<A> {
    /// Builds `!A`.
    #[must_use]
    pub const fn new() -> Self {
        Self { _markers: PhantomData }
    }
}

/// `E::ON[I]`.
/// Generics: `E` event, `I` inner path.
pub struct On<E, I> {
    _markers: PhantomData<(E, I)>,
}

// Generics: `E` event, `I` inner path.
impl<E, I> Copy for On<E, I> {}

// Generics: `E` event, `I` inner path.
impl<E, I> Clone for On<E, I> {
    fn clone(&self) -> Self {
        *self
    }
}

// Generics: `E` event, `I` inner path.
impl<E, I> Default for On<E, I> {
    fn default() -> Self {
        Self::new()
    }
}

// Generics: `E` event, `I` inner.
impl<E, I> On<E, I> {
    /// Builds one event node.
    #[must_use]
    pub const fn new() -> Self {
        Self { _markers: PhantomData }
    }
}

// Generics: `E` event, `I` inner path.
impl<E, I> Index<I> for On<E, ()> {
    type Output = On<E, I>;

    fn index(&self, index: I) -> &Self::Output {
        let _ = (self, index);
        const { &On::new() }
    }
}

/// A node that can sit on the right of `&` or `|`, or under `!`.
pub trait FilterOperand: Sized {}

/// [`NodeForm::Body`](crate::container::operators::filter::ast::shape::NodeForm::Body) that may sit
/// on the right of `&` / `|`.
trait AsOperand {}

impl AsOperand for Read {}

// Generics: `P` the data asked.
impl<P> AsOperand for Asks<P> {}

// Generics: `P` the data scanned.
impl<P> AsOperand for Scans<P> {}

// Generics: `A` left child, `B` right child, `K` join kind.
impl<A, B, K> AsOperand for PairBody<A, B, K> {}

// Generics: `A` child.
impl<A> AsOperand for Skip<A> {}

// Generics: `E` event, `I` inner path.
impl<E, I> AsOperand for Here<E, I> {}

// Generics: `T` operator ([`NodeForm`](crate::container::operators::filter::ast::shape::NodeForm)).
impl<T> FilterOperand for T
where
    T: NodeForm,
    T::Body: AsOperand,
{
}

// Generics: `T` claimed type, `R` RHS operand.
impl<T, R> BitAnd<R> for Get<T>
where
    R: FilterOperand,
{
    type Output = And<Self, R>;

    fn bitand(self, _rhs: R) -> Self::Output {
        And::new()
    }
}

// Generics: `T` claimed type, `R` RHS operand.
impl<T, R> BitOr<R> for Get<T>
where
    R: FilterOperand,
{
    type Output = Or<Self, R>;

    fn bitor(self, _rhs: R) -> Self::Output {
        Or::new()
    }
}

// Generics: `T` claimed type.
impl<T> OpsNot for Get<T> {
    type Output = Not<Self>;

    fn not(self) -> Self::Output {
        Not::new()
    }
}

// Generics: `T` claimed type, `R` RHS operand.
impl<T, R> BitAnd<R> for Mut<T>
where
    R: FilterOperand,
{
    type Output = And<Self, R>;

    fn bitand(self, _rhs: R) -> Self::Output {
        And::new()
    }
}

// Generics: `T` claimed type, `R` RHS operand.
impl<T, R> BitOr<R> for Mut<T>
where
    R: FilterOperand,
{
    type Output = Or<Self, R>;

    fn bitor(self, _rhs: R) -> Self::Output {
        Or::new()
    }
}

// Generics: `T` claimed type.
impl<T> OpsNot for Mut<T> {
    type Output = Not<Self>;

    fn not(self) -> Self::Output {
        Not::new()
    }
}

// Generics: `A` left child, `B` right child, `R` RHS operand.
impl<A, B, R> BitAnd<R> for And<A, B>
where
    R: FilterOperand,
{
    type Output = And<Self, R>;

    fn bitand(self, _rhs: R) -> Self::Output {
        And::new()
    }
}

// Generics: `A` left child, `B` right child, `R` RHS operand.
impl<A, B, R> BitOr<R> for And<A, B>
where
    R: FilterOperand,
{
    type Output = Or<Self, R>;

    fn bitor(self, _rhs: R) -> Self::Output {
        Or::new()
    }
}

// Generics: `A` left child, `B` right child.
impl<A, B> OpsNot for And<A, B> {
    type Output = Not<Self>;

    fn not(self) -> Self::Output {
        Not::new()
    }
}

// Generics: `A` left child, `B` right child, `R` RHS operand.
impl<A, B, R> BitAnd<R> for Or<A, B>
where
    R: FilterOperand,
{
    type Output = And<Self, R>;

    fn bitand(self, _rhs: R) -> Self::Output {
        And::new()
    }
}

// Generics: `A` left child, `B` right child, `R` RHS operand.
impl<A, B, R> BitOr<R> for Or<A, B>
where
    R: FilterOperand,
{
    type Output = Or<Self, R>;

    fn bitor(self, _rhs: R) -> Self::Output {
        Or::new()
    }
}

// Generics: `A` left child, `B` right child.
impl<A, B> OpsNot for Or<A, B> {
    type Output = Not<Self>;

    fn not(self) -> Self::Output {
        Not::new()
    }
}

// Generics: `A` left child, `R` RHS operand.
impl<A, R> BitAnd<R> for Not<A>
where
    R: FilterOperand,
{
    type Output = And<Self, R>;

    fn bitand(self, _rhs: R) -> Self::Output {
        And::new()
    }
}

// Generics: `A` left child, `R` RHS operand.
impl<A, R> BitOr<R> for Not<A>
where
    R: FilterOperand,
{
    type Output = Or<Self, R>;

    fn bitor(self, _rhs: R) -> Self::Output {
        Or::new()
    }
}

// Generics: `A` left child.
impl<A> OpsNot for Not<A> {
    type Output = Not<Self>;

    fn not(self) -> Self::Output {
        Not::new()
    }
}

// Generics: `E` event, `I` inner, `R` RHS operand.
impl<E, I, R> BitAnd<R> for On<E, I>
where
    R: FilterOperand,
{
    type Output = And<Self, R>;

    fn bitand(self, _rhs: R) -> Self::Output {
        And::new()
    }
}

// Generics: `E` event, `I` inner, `R` RHS operand.
impl<E, I, R> BitOr<R> for On<E, I>
where
    R: FilterOperand,
{
    type Output = Or<Self, R>;

    fn bitor(self, _rhs: R) -> Self::Output {
        Or::new()
    }
}

// Generics: `E` event, `I` inner.
impl<E, I> OpsNot for On<E, I> {
    type Output = Not<Self>;

    fn not(self) -> Self::Output {
        Not::new()
    }
}
