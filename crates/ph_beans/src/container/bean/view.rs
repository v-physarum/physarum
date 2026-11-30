//! Resource markers.
//!
//! [`Get`], [`Mut`], and [`Marker`] are **frozen** (design rule 19 / Accessors):
//! do not change their shape without prior owner approval. Extra views sit
//! inside them as a leaf ([`State`], [`Dyn`]), not as a reshape of these
//! markers.
//!
//! Trait-object views through the common claim descriptor.
//!
//! A module's `Injects` declares `Get<Dyn<P, V>>` or `Mut<Dyn<P, V>>`;
//! its caller lends the trait object. The pipeline uses ordinary `P::T` /
//! `P::MUT` claims. [`Provided`](crate::container::bean::Provided) describes the
//! borrowed target and index, [`Claim`](crate::Claim) reads that descriptor,
//! and [`DynObject`] hands the borrow to the system. Sized values use the
//! same path. The view is declared by `Injects`, not by a method on
//! `Get` / `Mut` (design + rule 19).

use crate::container::bean::info::BeanInfo;
use core::marker::PhantomData;
use core::ops::Deref;

/// Shared claim on `T`.
///
/// Frozen shape — `Get<T>(PhantomData<T>)` only.
/// Generics: `T` claimed type.
pub struct Get<T>(PhantomData<T>);

// Generics: `T` claimed type.
impl<T> Get<T> {
    /// Marker for `T`.
    #[must_use]
    pub const fn new() -> Self {
        Self(PhantomData)
    }
}

// Generics: `T` claimed type.
impl<T> Default for Get<T> {
    fn default() -> Self {
        Self::new()
    }
}

/// Exclusive claim on `T`.
///
/// Frozen shape — `Mut<T>(PhantomData<T>)` only.
/// Generics: `T` claimed type.
pub struct Mut<T>(PhantomData<T>);

// Generics: `T` claimed type.
impl<T> Mut<T> {
    /// Marker for `T`.
    #[must_use]
    pub const fn new() -> Self {
        Self(PhantomData)
    }
}

// Generics: `T` claimed type.
impl<T> Default for Mut<T> {
    fn default() -> Self {
        Self::new()
    }
}

/// State of event bean `T`, claimed as [`Get`]`<State<T>>` or [`Mut`]`<State<T>>`.
///
/// Not an accessor. `*Ev::T` / `*Ev::MUT` are the existing [`Get`] / [`Mut`].
/// Generics: `T` claimed type.
pub struct State<T> {
    _markers: PhantomData<T>,
}

// `*` yields a value. Only the state parameter is [`Copy`]; [`Get`] itself is not.
// Generics: `T` claimed type.
impl<T> Copy for Get<State<T>> {}

// Generics: `T` claimed type.
impl<T> Clone for Get<State<T>> {
    fn clone(&self) -> Self {
        *self
    }
}

// Generics: `T` claimed type.
impl<T> Copy for Mut<State<T>> {}

// Generics: `T` claimed type.
impl<T> Clone for Mut<State<T>> {
    fn clone(&self) -> Self {
        *self
    }
}

// Generics: `T` event bean ([`BeanInfo`]).
impl<T: BeanInfo> Deref for Get<T> {
    type Target = Get<State<T>>;

    fn deref(&self) -> &Self::Target {
        let _ = self;
        const { &Get::<State<T>>::new() }
    }
}

// Generics: `T` event bean ([`BeanInfo`]).
impl<T: BeanInfo> Deref for Mut<T> {
    type Target = Mut<State<T>>;

    fn deref(&self) -> &Self::Target {
        let _ = self;
        const { &Mut::<State<T>>::new() }
    }
}

/// `T` and `MUT` markers used by [`.inject_resources`](crate::Init::inject_resources).
///
/// Frozen — only [`Get`] / [`Mut`] consts; no new associated items without owner OK.
pub trait Marker: Sized {
    /// Shared claim.
    const T: Get<Self>;
    /// Exclusive claim.
    const MUT: Mut<Self>;
}

// Generics: `T` claimed type.
impl<T: BeanInfo> Marker for T {
    const T: Get<Self> = Get::new();
    const MUT: Mut<Self> = Mut::new();
}

/// The entry a marker stands for in a bean list, as a type: `T` is
/// [`Get`]`<Self>`, `MUT` is [`Mut`]`<Self>`. The names are those of
/// [`Marker`], so `impl_bean!` reads `Id::T` as `<Id as Entry>::T`.
#[doc(hidden)]
pub trait Entry: Sized {
    /// The entry of a bean held for reading.
    type T;
    /// The entry of a bean held for writing.
    type MUT;
}

// Generics: `B` bean.
impl<B: BeanInfo> Entry for B {
    type T = Get<B>;
    type MUT = Mut<B>;
}

/// How a claim's borrow is handed to a system for the borrow `'a`: as it
/// is, or, for an injected trait object (`#[config(type = dynamic)]` on the
/// trait), as `dyn Trait + 'a`.
///
/// Every sized value is handed as it is (the impl below), so a claim on a
/// slot and a claim on a trait object take the same path; a `Dyn` inject is
/// the case where the value is a trait object. A system takes
/// `&mut dyn Trait`, whose object lives as long as the borrow. A generic
/// type cannot name that on stable Rust, so the trait object states it
/// once (the derive of a `dynamic` trait writes it):
///
/// ```
/// use ph_beans::DynObject;
/// trait Painter {}
/// impl<'a> DynObject<'a> for dyn Painter {
///     type Obj = dyn Painter + 'a;
///     fn shared(&'a self) -> &'a Self::Obj { self }
///     fn exclusive(&'a mut self) -> &'a mut Self::Obj { self }
/// }
/// ```
/// Generics: `'a` the borrow.
pub trait DynObject<'a>: 'static {
    /// `dyn Trait + 'a`.
    type Obj: ?Sized + 'a;
    /// The object for the borrow `'a`.
    fn shared(&'a self) -> &'a Self::Obj;
    /// The object for the exclusive borrow `'a`.
    fn exclusive(&'a mut self) -> &'a mut Self::Obj;
}

// A sized value is handed as it is: a bean, the value of a state, a slot.
// Generics: `T` the value.
impl<'a, T: 'static> DynObject<'a> for T {
    type Obj = T;

    #[inline]
    fn shared(&'a self) -> &'a T {
        self
    }

    #[inline]
    fn exclusive(&'a mut self) -> &'a mut T {
        self
    }
}

/// Bean `P` lent as the trait object `V`, held as [`Get`]`<Dyn<P, V>>` or
/// [`Mut`]`<Dyn<P, V>>`, as [`State`] is (`Injects` encoding).
///
/// Not an accessor. Users do **not** construct this at `.inject_resources`
/// — they pass `P::T` / `P::MUT`. `V` is `dyn Trait`.
/// Generics: `P` bean, `V` view.
pub struct Dyn<P, V: ?Sized> {
    // One field (rule 15). The fn pointer keeps `V` covariant.
    #[allow(clippy::type_complexity)]
    _markers: PhantomData<(P, fn() -> *const V)>,
}

// Generics: `P` bean, `V` view.
impl<P, V: ?Sized> Dyn<P, V> {
    /// Type-level marker (not an inject call-site API).
    #[must_use]
    pub const fn new() -> Self {
        Self { _markers: PhantomData }
    }
}

// Generics: `P` bean, `V` view.
impl<P, V: ?Sized> Default for Dyn<P, V> {
    fn default() -> Self {
        Self::new()
    }
}
