//! `impl_data!`: a data declared from its lists.

/// Declares a data: its [`DataInfo`](crate::DataInfo) and one [`At`](crate::At) per data it
/// holds, numbered in the order they are written.
///
/// Arguments are passed by name. `provides` and `injects` list data by
/// their markers: `Id::T` is held under [`Get`](crate::Get), `Keys::MUT`
/// under [`Mut`](crate::Mut) ([`Entry`](crate::Entry) names both). The data
/// list is the provides, then the injects, so no index is written by hand
/// and none can name the entry of another data. Today a module holds at most four
/// data; it takes none, one or two injects. An inject lent as a trait
/// (`Dyn`) is declared by hand.
///
/// A generic data names its parameters after its name:
/// `name = App<K>, generics = [const K: u8]`.
///
/// A data lists the operators it applies last, `operators = (Fade, Paint)`:
/// one [`Applies`](crate::Applies) each. A data that cannot lend an operator
/// the data it uses is refused here.
///
/// ```
/// use ph_data::{Marker, No, NoState, Persist, Query, Run, Setup, Tick, Yes};
/// use ph_data::{impl_data, impl_property};
///
/// #[derive(Default)]
/// struct Count(u8);
/// impl_property!(name = Count, value = u8, track = No);
///
/// #[derive(Default)]
/// struct Id;
/// #[derive(Default)]
/// struct Keys;
/// #[derive(Default)]
/// struct App;
///
/// impl_data!(name = Id, provides = (), injects = (), state = Persist<Count>);
/// impl_data!(name = Keys, provides = (), injects = (), state = Persist<Count>);
/// impl_data!(
///     name = App,
///     provides = (Id::T, Keys::MUT),
///     injects = (),
///     state = NoState,
/// );
///
/// fn bump(args: (&Count, &mut Count)) {
///     let (id, keys) = args;
///     keys.0 = id.0 + 1;
/// }
///
/// impl Setup for App {
///     fn setup(self) -> impl Tick<Self> {
///         App::query().inject_resources(*Id::T & *Keys::MUT).map(bump).build()
///     }
/// }
///
/// let mut instance = App::init(()).expect("init succeeds");
/// App::emit((), &mut instance, ());
/// ```
#[macro_export]
macro_rules! impl_data {
    // `$p::$pm` is one provide and its marker, `$i::$im` one inject and its
    // marker: `Id::T`, `Keys::MUT`.
    (
        name = $name:ty,
        generics = [$($generics:tt)*],
        provides = ($($p:ident :: $pm:ident),*),
        injects = ($($i:ident :: $im:ident),*),
        state = $state:ty
        $(, operators = ($($operator:ty),* $(,)?))?
        $(,)?
    ) => {
        impl<$($generics)*> $crate::DataInfo for $name {
            type Provides = ($(<$p as $crate::Entry>::$pm,)*);
            type Injects = $crate::impl_data!(@list ($(<$i as $crate::Entry>::$im),*));
            type Entries = ($(<$p as $crate::Entry>::$pm,)* $(<$i as $crate::Entry>::$im,)*);
            type State = $state;
        }

        // The slots `Take` has today: four. The list grows with `Take`.
        $crate::impl_data!(
            @at name = $name, generics = [$($generics)*], data = [$($p)* $($i)*], slots = [0 1 2 3]
        );

        $crate::impl_data!(
            @operators name = $name, generics = [$($generics)*], operators = [$($($operator,)*)?]
        );
    };

    // A data with no generic parameter.
    (name = $name:ty, provides = $($rest:tt)*) => {
        $crate::impl_data!(name = $name, generics = [], provides = $($rest)*);
    };

    // The inject list: nothing, one bare entry, or a pair.
    (@list ()) => { () };
    (@list ($only:ty)) => { $only };
    (@list ($left:ty, $right:ty)) => { ($left, $right) };

    // One `Applies` per operator the data declares.
    (@operators name = $name:ty, generics = $generics:tt, operators = []) => {};
    (
        @operators name = $name:ty,
        generics = [$($generics:tt)*],
        operators = [$operator:ty, $($operators:ty,)*]
    ) => {
        impl<$($generics)*> $crate::Applies<$operator> for $name {}

        $crate::impl_data!(
            @operators name = $name, generics = [$($generics)*], operators = [$($operators,)*]
        );
    };

    // One `At` per data, with the next slot index.
    (@at name = $name:ty, generics = $generics:tt, data = [], slots = $slots:tt) => {};
    (@at name = $name:ty, generics = $generics:tt, data = [$($data:ident)+], slots = []) => {
        compile_error!("impl_data!: a module holds at most four data");
    };
    (
        @at name = $name:ty,
        generics = [$($generics:tt)*],
        data = [$data:ident $($rest:ident)*],
        slots = [$slot:tt $($slots:tt)*]
    ) => {
        impl<$($generics)*> $crate::At<$data> for $name {
            type Ix = $crate::Ix<$slot>;
        }

        $crate::impl_data!(
            @at name = $name, generics = [$($generics)*], data = [$($rest)*], slots = [$($slots)*]
        );
    };
}
