//! `#[derive(Property)]`: the arguments of `ph_beans::impl_property!`.

use proc_macro2::TokenStream;
use quote::quote;
use syn::parse::{Parse, ParseStream};
use syn::{Data, DeriveInput, Error, Fields, Ident, LitBool, Meta, Result, Token};

/// The attribute of a property that is plain data.
const PRIMITIVE: &str = "primitive";
/// The key that says whether the writes of the property are counted.
const TRACKED: &str = "tracked";

/// What `#[primitive(…)]` says: `tracked = <bool>`.
struct Tracked(bool);

impl Parse for Tracked {
    fn parse(input: ParseStream) -> Result<Self> {
        let key: Ident = input.parse()?;
        if key != TRACKED {
            return Err(Error::new(
                key.span(),
                "expected `tracked = true` or `tracked = false`",
            ));
        }
        input.parse::<Token![=]>()?;
        let tracked: LitBool = input.parse()?;
        Ok(Self(tracked.value))
    }
}

/// The call of `impl_property!` for one newtype.
pub(crate) fn expand(input: &DeriveInput) -> Result<TokenStream> {
    let mut tracked = false;
    for attribute in &input.attrs {
        if !attribute.path().is_ident(PRIMITIVE) {
            continue;
        }
        if !matches!(attribute.meta, Meta::Path(_)) {
            let Tracked(value) = attribute.parse_args()?;
            tracked = value;
        }
    }

    let name = &input.ident;
    let Data::Struct(data) = &input.data else {
        return Err(newtype_expected(name));
    };
    let Fields::Unnamed(fields) = &data.fields else {
        return Err(newtype_expected(name));
    };
    let mut fields = fields.unnamed.iter();
    let (Some(field), None) = (fields.next(), fields.next()) else {
        return Err(newtype_expected(name));
    };
    let value = &field.ty;
    let track = if tracked {
        quote!(::ph_beans::Yes)
    } else {
        quote!(::ph_beans::No)
    };

    Ok(quote! {
        ::ph_beans::impl_property!(name = #name, value = #value, track = #track);
    })
}

/// The error of a property that is not a newtype.
fn newtype_expected(name: &Ident) -> Error {
    Error::new(
        name.span(),
        "a property is a tuple struct with one field: `struct Fuel(u32);`",
    )
}
