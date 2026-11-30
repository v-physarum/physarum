//! Derives for `ph_beans`.
//!
//! Each derive reads the attributes of a struct and expands to one macro of
//! `ph_beans`: [`Module`] to `impl_bean!`, [`Property`] to `impl_property!`.
//! The macros hold the rules; a derive only passes its arguments by name.
//! The attribute [`macro@alias`] gives an operator its name in a pipeline.

#![forbid(unsafe_code)]

mod alias;
mod module;
mod property;

use proc_macro::TokenStream;
use syn::{DeriveInput, ItemTrait, parse_macro_input};

/// Declares a bean: `BeanInfo`, and one `At` per bean it holds.
///
/// - `#[provide(Id::T, Keys::MUT)]` lists the beans it provides, by their
///   markers.
/// - `#[inject(Tally::MUT)]` lists the beans it takes from its parent.
/// - `#[config(state = Persist<Count>)]` names its state. Without `state`
///   the bean owns none. Whether it has a pipeline is its `Setup` impl,
///   not the derive.
/// - `#[config(type = operator)]` says the bean is an operator: it has a
///   pipeline (it implements `Operator`), and other beans apply it. Its
///   `#[inject(…)]` is its use list. It takes no `state` and no
///   `#[provide(…)]`.
/// - `#[operators(Fade, Paint)]` lists the operators the bean applies.
///
/// ```ignore
/// #[derive(Default, Module)]
/// #[config(state = Persist<Count>)]
/// #[provide(Id::T, Keys::MUT)]
/// #[operators(Fade)]
/// struct App;
/// ```
#[proc_macro_derive(Module, attributes(config, provide, inject, operators))]
pub fn derive_module(input: TokenStream) -> TokenStream {
    let input = parse_macro_input!(input as DeriveInput);
    module::expand(&input)
        .unwrap_or_else(|error| error.to_compile_error())
        .into()
}

/// Declares a property: a newtype whose one field is the value.
///
/// `#[primitive(tracked = true)]` counts its writes, so a filter can scan
/// them. Without an attribute the property is not tracked. A value that
/// owns something outside itself is the handle of a resource bean: its
/// pipeline releases it (`.release_state`).
///
/// ```ignore
/// #[derive(Default, Property)]
/// #[primitive(tracked = true)]
/// struct Fuel(u32);
/// ```
#[proc_macro_derive(Property, attributes(primitive))]
pub fn derive_property(input: TokenStream) -> TokenStream {
    let input = parse_macro_input!(input as DeriveInput);
    property::expand(&input)
        .unwrap_or_else(|error| error.to_compile_error())
        .into()
}

/// Gives operators their names in a pipeline.
///
/// The trait is written in the simplest form: each method takes `self` and
/// its arguments, and returns the operator it stands for. The attribute
/// turns it into the trait a pipeline calls: `Self::query().fade()` applies
/// `Fade`, with the errors of `.apply(Fade)` on the call.
///
/// ```ignore
/// #[alias]
/// pub trait DoFade {
///     fn fade(self) -> Fade {
///         Fade
///     }
/// }
/// ```
///
/// An argument reaches the operator through its type: the operator is run
/// from its type alone, so a value an argument carries is not kept.
#[proc_macro_attribute]
pub fn alias(arguments: TokenStream, item: TokenStream) -> TokenStream {
    if !arguments.is_empty() {
        let message = "`#[alias]` takes no arguments";
        return syn::Error::new(proc_macro2::Span::call_site(), message)
            .to_compile_error()
            .into();
    }
    let item = parse_macro_input!(item as ItemTrait);
    alias::expand(item)
        .unwrap_or_else(|error| error.to_compile_error())
        .into()
}
