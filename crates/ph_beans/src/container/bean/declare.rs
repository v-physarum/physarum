//! `impl_bean!`: a bean declared from its lists.

/// Declares a bean: its [`BeanInfo`](crate::BeanInfo) and one [`At`](crate::At) per bean it
/// holds, numbered in the order they are written.
///
/// Arguments are passed by name. `provides` and `injects` list beans by
/// their markers: `Id::T` is held under [`Get`](crate::Get), `Keys::MUT`
/// under [`Mut`](crate::Mut) ([`Entry`](crate::Entry) names both). The bean
/// list is the provides, then the injects, so no index is written by hand
/// and none can name the entry of another bean. Today a module holds at most four
/// beans; it takes none, one or two injects. An inject lent as a trait
/// (`Dyn`) is declared by hand.
///
/// A generic bean names its parameters after its name:
/// `name = App<K>, generics = [const K: u8]`.
///
/// A bean lists the operators it applies last, `operators = (Fade, Paint)`:
/// one [`Applies`](crate::Applies) each. A bean that cannot lend an operator
/// the beans it uses is refused here.
///
/// ```
/// use ph_beans::{Marker, No, NoState, Persist, Query, Run, Setup, Tick, Yes};
/// use ph_beans::{impl_bean, impl_property};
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
/// impl_bean!(name = Id, provides = (), injects = (), state = Persist<Count>);
/// impl_bean!(name = Keys, provides = (), injects = (), state = Persist<Count>);
/// impl_bean!(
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
macro_rules! impl_bean {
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
        impl<$($generics)*> $crate::BeanInfo for $name {
            type Provides = ($(<$p as $crate::Entry>::$pm,)*);
            type Injects = $crate::impl_bean!(@list ($(<$i as $crate::Entry>::$im),*));
            type Beans = ($(<$p as $crate::Entry>::$pm,)* $(<$i as $crate::Entry>::$im,)*);
            type State = $state;
        }

        // The slots `Take` has today: four. The list grows with `Take`.
        $crate::impl_bean!(
            @at name = $name, generics = [$($generics)*], beans = [$($p)* $($i)*], slots = [0 1 2 3]
        );

        $crate::impl_bean!(
            @operators name = $name, generics = [$($generics)*], operators = [$($($operator,)*)?]
        );
    };

    // A bean with no generic parameter.
    (name = $name:ty, provides = $($rest:tt)*) => {
        $crate::impl_bean!(name = $name, generics = [], provides = $($rest)*);
    };

    // The inject list: nothing, one bare entry, or a pair.
    (@list ()) => { () };
    (@list ($only:ty)) => { $only };
    (@list ($left:ty, $right:ty)) => { ($left, $right) };

    // One `Applies` per operator the bean declares.
    (@operators name = $name:ty, generics = $generics:tt, operators = []) => {};
    (
        @operators name = $name:ty,
        generics = [$($generics:tt)*],
        operators = [$operator:ty, $($operators:ty,)*]
    ) => {
        impl<$($generics)*> $crate::Applies<$operator> for $name {}

        $crate::impl_bean!(
            @operators name = $name, generics = [$($generics)*], operators = [$($operators,)*]
        );
    };

    // One `At` per bean, with the next slot index.
    (@at name = $name:ty, generics = $generics:tt, beans = [], slots = $slots:tt) => {};
    (@at name = $name:ty, generics = $generics:tt, beans = [$($beans:ident)+], slots = []) => {
        compile_error!("impl_bean!: a module holds at most four beans");
    };
    (
        @at name = $name:ty,
        generics = [$($generics:tt)*],
        beans = [$bean:ident $($beans:ident)*],
        slots = [$slot:tt $($slots:tt)*]
    ) => {
        impl<$($generics)*> $crate::At<$bean> for $name {
            type Ix = $crate::Ix<$slot>;
        }

        $crate::impl_bean!(
            @at name = $name, generics = [$($generics)*], beans = [$($beans)*], slots = [$($slots)*]
        );
    };
}
