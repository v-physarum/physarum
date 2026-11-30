//! `#[alias]`: a trait whose methods name operators becomes the trait a bean
//! calls in its `setup`.

use proc_macro2::TokenStream;
use quote::quote;
use syn::{Error, FnArg, ItemTrait, ReceiverKind, Result, ReturnType, TraitItem, parse_quote};

/// Rewrites each method `fn name(self, args…) -> Operator { body }` into a
/// step of the pipeline: it applies the operator the body makes.
pub(crate) fn expand(mut item: ItemTrait) -> Result<TokenStream> {
    // The trait is implemented for every pipeline: it has no parameters of
    // its own to name there.
    if !item.generics.params.is_empty() {
        let message = "an alias trait takes no generic parameters: put them on its methods";
        return Err(Error::new_spanned(&item.generics, message));
    }
    for entry in &mut item.items {
        let TraitItem::Fn(method) = entry else {
            return Err(Error::new_spanned(
                entry,
                "an alias trait holds only methods",
            ));
        };
        let ReturnType::Type(_, operator) = method.sig.output.clone() else {
            return Err(Error::new_spanned(
                &method.sig,
                "the method returns its operator",
            ));
        };
        let Some(body) = method.default.take() else {
            return Err(Error::new_spanned(
                &method.sig,
                "the method makes its operator",
            ));
        };
        let by_value = match method.sig.inputs.first() {
            Some(FnArg::Receiver(receiver)) => matches!(receiver.kind, ReceiverKind::Value),
            _ => false,
        };
        if !by_value {
            return Err(Error::new_spanned(&method.sig, "the method takes `self`"));
        }
        method.sig.output = parse_quote!(-> <Self as ::ph_beans::ApplyStep<#operator>>::Out);
        method
            .sig
            .generics
            .make_where_clause()
            .predicates
            .push(parse_quote!(Self: ::ph_beans::ApplyStep<#operator>));
        method.default = Some(parse_quote!({
            let operator: #operator = #body;
            ::ph_beans::ApplyStep::apply(self, operator)
        }));
    }
    item.supertraits.push(parse_quote!(Sized));
    let name = &item.ident;
    Ok(quote! {
        #item

        // Generics: `E` event, `C` context.
        impl<E, C> #name for ::ph_beans::Init<E, C> {}
    })
}
