//! What the derives refuse, and what a derived declaration makes the
//! pipeline refuse. Each probe is the mistake a user would write.

#![forbid(unsafe_code)]
#![allow(missing_docs)]

use ph_proc_macro_dylib::proc_macro_library;
use ph_test_errors::ErrorTester;

#[path = "../ph_beans/library.rs"]
mod library;

use library::{CRATE, library};

/// The crate of the derives.
const DERIVE: &str = "ph_derive";

/// The imports and the beans the probes share: a number, and five beans
/// that keep one.
const PRELUDE: &str = "
#![allow(unused)]
use ph_beans::{Marker, Persist, Query, Setup, Tick};
use ph_derive::{Module, Property};
#[derive(Default, Property)] struct Num(u32);
#[derive(Default, Module)] #[config(state = Persist<Num>)] struct First;
#[derive(Default, Module)] #[config(state = Persist<Num>)] struct Second;
#[derive(Default, Module)] #[config(state = Persist<Num>)] struct Third;
#[derive(Default, Module)] #[config(state = Persist<Num>)] struct Fourth;
#[derive(Default, Module)] #[config(state = Persist<Num>)] struct Fifth;
";

/// Compiles `body` after the prelude and expects an error that says
/// `description`.
fn fail(body: &str, description: &str) {
    ErrorTester::source(format!("{PRELUDE}\n{body}\nfn main() {{}}\n"))
        .extern_crate(CRATE, library())
        .extern_crate(DERIVE, proc_macro_library(DERIVE))
        .assert_description(description);
}

#[test]
fn a_property_with_named_fields_is_refused() {
    fail(
        "#[derive(Property)] struct Wide { low: u8, high: u8 }",
        "a property is a tuple struct with one field",
    );
}

#[test]
fn a_property_attribute_names_tracked() {
    fail(
        "#[derive(Property)] #[primitive(counted = true)] struct Fuel(u32);",
        "expected `tracked = true` or `tracked = false`",
    );
}

#[test]
fn a_config_type_that_is_not_a_kind_of_bean_is_refused() {
    fail(
        "#[derive(Module)] #[config(type = service)] struct App;",
        "expected `type = operator`",
    );
}

#[test]
fn a_config_key_other_than_type_or_state_is_refused() {
    fail(
        "#[derive(Module)] #[config(kind = module)] struct App;",
        "expected `type` or `state`",
    );
}

// An operator has no slot in the bean that applies it.
#[test]
fn a_derived_operator_with_a_state_is_refused() {
    fail(
        "#[derive(Default, Module)] #[config(type = operator, state = Persist<Num>)] struct Fade;",
        "an operator keeps no state",
    );
}

#[test]
fn a_derived_operator_with_a_provide_is_refused() {
    fail(
        "#[derive(Default, Module)] #[config(type = operator)] #[provide(First::MUT)] struct Fade;",
        "an operator provides no bean",
    );
}

// The bean that applies an operator lists it: without the list the call is
// refused, by its name as by the step.
#[test]
fn a_derived_bean_that_does_not_list_an_operator_is_pipeline_error_15() {
    fail(
        "use ph_beans::Operator;
         #[derive(Default, Module)] #[config(type = operator)] #[inject(First::MUT)] struct Fade;
         impl Operator for Fade { fn setup(self) -> impl Tick<Self> { Self::query().build() } }
         #[ph_derive::alias] trait DoFade { fn fade(self) -> Fade { Fade } }
         #[derive(Default, Module)] #[provide(First::MUT)] struct App;
         impl Setup for App { fn setup(self) -> impl Tick<Self> { Self::query().fade().build() } }",
        "`Fade` is not among the operators of `App`",
    );
}

// A trait under `#[alias]` holds methods that make their operator.
#[test]
fn an_alias_method_without_a_body_is_refused() {
    fail(
        "struct Fade; #[ph_derive::alias] trait DoFade { fn fade(self) -> Fade; }",
        "the method makes its operator",
    );
}

#[test]
fn an_alias_method_that_returns_nothing_is_refused() {
    fail(
        "#[ph_derive::alias] trait DoFade { fn fade(self) {} }",
        "the method returns its operator",
    );
}

// The method consumes the pipeline, as a step does.
#[test]
fn an_alias_method_that_borrows_the_pipeline_is_refused() {
    fail(
        "struct Fade; #[ph_derive::alias] trait DoFade { fn fade(&self) -> Fade { Fade } }",
        "the method takes `self`",
    );
}

#[test]
fn an_alias_trait_with_generic_parameters_is_refused() {
    fail(
        "struct Fade; #[ph_derive::alias] trait DoFade<T> { fn fade(self) -> Fade { Fade } }",
        "an alias trait takes no generic parameters",
    );
}

#[test]
fn an_alias_with_arguments_is_refused() {
    fail(
        "struct Fade; #[ph_derive::alias(fade)] trait DoFade { fn fade(self) -> Fade { Fade } }",
        "`#[alias]` takes no arguments",
    );
}

#[test]
fn an_alias_trait_with_an_item_that_is_not_a_method_is_refused() {
    fail(
        "#[ph_derive::alias] trait DoFade { type Out; }",
        "an alias trait holds only methods",
    );
}

// Four beans is the limit; `cases.rs` runs a module of four.
#[test]
fn a_derived_module_of_five_beans_is_refused() {
    fail(
        "#[derive(Module)] #[provide(First::T, Second::T, Third::T, Fourth::T, Fifth::T)] struct App;",
        "a module holds at most four beans",
    );
}

// A property is not tracked unless it says so: a filter cannot scan it.
#[test]
fn a_scan_of_a_derived_property_that_is_not_tracked_is_pipeline_error_10() {
    fail(
        "#[derive(Default, Module)] #[provide(First::MUT)] struct App;
         fn run() { let _ = App::query().filter(First::MUT); }",
        "PipelineError<10>",
    );
}
