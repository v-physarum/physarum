//! `#[derive(Module)]`: the arguments of `ph_data::impl_data!`.

use proc_macro2::{Span, TokenStream};
use quote::quote;
use syn::parse::{Parse, ParseStream};
use syn::{DeriveInput, Error, Ident, Result, Token, Type};

/// The attribute that names the kind and the state of the data.
const CONFIG: &str = "config";
/// The attribute that lists the data the data provides.
const PROVIDE: &str = "provide";
/// The attribute that lists the data the data injects.
const INJECT: &str = "inject";
/// The attribute that lists the operators the data applies.
const OPERATORS: &str = "operators";
/// The `type` of a data that is applied by other data.
const OPERATOR: &str = "operator";
/// The key of the state in `config`.
const STATE: &str = "state";

/// What `type` says of a data.
#[derive(Default)]
enum Kind {
    /// No `type`: a data, with a pipeline (`Setup`) or none.
    #[default]
    Plain,
    /// `type = operator`: it has a pipeline (`Operator`), provides nothing
    /// and keeps no state.
    Operator,
}

/// What `#[config(…)]` says.
#[derive(Default)]
struct Config {
    /// The kind of the data.
    kind: Kind,
    /// The state the data owns, when it names one.
    state: Option<Type>,
}

impl Parse for Config {
    fn parse(input: ParseStream) -> Result<Self> {
        let mut config = Self::default();
        while !input.is_empty() {
            if input.peek(Token![type]) {
                input.parse::<Token![type]>()?;
                input.parse::<Token![=]>()?;
                let kind: Ident = input.parse()?;
                if kind != OPERATOR {
                    return Err(Error::new(kind.span(), "expected `type = operator`"));
                }
                config.kind = Kind::Operator;
            } else {
                let key: Ident = input.parse()?;
                if key != STATE {
                    return Err(Error::new(key.span(), "expected `type` or `state`"));
                }
                input.parse::<Token![=]>()?;
                config.state = Some(input.parse()?);
            }
            if !input.is_empty() {
                input.parse::<Token![,]>()?;
            }
        }
        Ok(config)
    }
}

/// The lists a data declares.
#[derive(Default)]
struct Lists {
    /// `#[provide(…)]`, with the place it was written at.
    provides: Option<(Span, TokenStream)>,
    /// `#[inject(…)]`.
    injects: TokenStream,
    /// `#[operators(…)]`.
    operators: Option<TokenStream>,
}

/// An operator has no slot in the data that applies it: it provides nothing
/// and keeps no state.
fn check_operator(config: &Config, lists: &Lists) -> Result<()> {
    if let Some(state) = &config.state {
        let message = "an operator keeps no state: remove `state` beside `type = operator`";
        return Err(Error::new_spanned(state, message));
    }
    if let Some((span, _)) = &lists.provides {
        let message =
            "an operator provides no data: remove `#[provide(…)]` beside `type = operator`";
        return Err(Error::new(*span, message));
    }
    Ok(())
}

/// The call of `impl_data!` for one struct.
pub(crate) fn expand(input: &DeriveInput) -> Result<TokenStream> {
    let mut config = Config::default();
    let mut lists = Lists::default();
    for attribute in &input.attrs {
        let path = attribute.path();
        if path.is_ident(CONFIG) {
            config = attribute.parse_args()?;
        } else if path.is_ident(PROVIDE) {
            lists.provides = Some((
                path.get_ident().map_or_else(Span::call_site, Ident::span),
                attribute.parse_args()?,
            ));
        } else if path.is_ident(INJECT) {
            lists.injects = attribute.parse_args()?;
        } else if path.is_ident(OPERATORS) {
            lists.operators = Some(attribute.parse_args()?);
        }
    }
    if matches!(config.kind, Kind::Operator) {
        check_operator(&config, &lists)?;
    }

    let name = &input.ident;
    let (_, arguments, _) = input.generics.split_for_impl();
    let parameters = &input.generics.params;
    let state = config
        .state
        .map_or_else(|| quote!(::ph_data::NoState), |state| quote!(#state));
    let provides = lists.provides.map(|(_, provides)| provides);
    let injects = lists.injects;
    let operators = lists
        .operators
        .map(|operators| quote!(operators = (#operators),));

    Ok(quote! {
        ::ph_data::impl_data!(
            name = #name #arguments,
            generics = [#parameters],
            provides = (#provides),
            injects = (#injects),
            state = #state,
            #operators
        );
    })
}
