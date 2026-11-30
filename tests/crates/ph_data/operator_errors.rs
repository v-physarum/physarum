//! Operator failures by error code.
//!
//! Each probe is compiled against the built `ph_data` library. The code
//! table is `crates/ph_data/docs/errors.md`.

#![forbid(unsafe_code)]
#![allow(missing_docs)]

use ph_test_errors::ErrorTester;

mod library;

use library::{CRATE, library};

/// The data every probe starts from. `Visual` counts its writes; `Fade`
/// writes it and `Out`, `Show` reads it and writes `Out`.
const PRELUDE: &str = "
#![allow(unused)]
use ph_data::{Marker, NoState, Operator, Persist, Query, Setup, Tick, Yes, No};
use ph_data::{impl_data, impl_property};
#[derive(Default)] struct Alpha(u32);
impl_property!(name = Alpha, value = u32, track = Yes);
#[derive(Default)] struct Num(u32);
impl_property!(name = Num, value = u32, track = No);
#[derive(Default)] struct Visual;
impl_data!(name = Visual, provides = (), injects = (), state = Persist<Alpha>);
#[derive(Default)] struct Out;
impl_data!(name = Out, provides = (), injects = (), state = Persist<Num>);
#[derive(Default)] struct Fade;
impl_data!(name = Fade, provides = (), injects = (Visual::MUT, Out::MUT), state = NoState);
fn fade(args: (&mut Alpha, &mut Num)) {}
impl Operator for Fade {
    fn setup(self) -> impl Tick<Self> {
        Self::query().inject_resources(*Visual::MUT & *Out::MUT).map(fade).build()
    }
}
#[derive(Default)] struct Show;
impl_data!(name = Show, provides = (), injects = (Visual::T, Out::MUT), state = NoState);
fn show(args: (&Alpha, &mut Num)) {}
impl Operator for Show {
    fn setup(self) -> impl Tick<Self> {
        Self::query().inject_resources(*Visual::T & *Out::MUT).map(show).build()
    }
}
#[derive(Default)] struct Host;
";

fn fail(body: &str, description: &str) {
    ErrorTester::source(format!("{PRELUDE}\n{body}\n"))
        .extern_crate(CRATE, library())
        .assert_description(description);
}

/// `Host` with the provides and the operators a probe names.
fn host(provides: &str, operators: &str) -> String {
    format!(
        "impl_data!(name = Host, provides = ({provides}), injects = (), state = NoState, \
         operators = ({operators}));"
    )
}

/// `Host` runs `steps` on its query.
fn setup(steps: &str) -> String {
    format!(
        "impl Setup for Host {{ fn setup(self) -> impl Tick<Self> {{ Self::query(){steps}.build() }} }}
         fn main() {{}}"
    )
}

// A data applies only the operators it declares, and the error names the
// operator and the data.
#[test]
fn an_operator_the_data_does_not_declare_is_pipeline_error_15() {
    let body = format!(
        "{}\n{}",
        host("Visual::MUT, Out::MUT", ""),
        setup(".apply(Fade)")
    );
    fail(&body, "PipelineError<15>");
    fail(&body, "`Fade` is not among the operators of `Host`");
}

// A data that declares one operator and applies another gets the same
// error: the operator is not taken from the one it declares.
#[test]
fn an_operator_other_than_the_declared_one_is_pipeline_error_15() {
    let body = format!(
        "{}\n{}",
        host("Visual::MUT, Out::MUT", "Show"),
        setup(".apply(Fade)")
    );
    fail(&body, "`Fade` is not among the operators of `Host`");
}

// An operator has no slot in its host, so it keeps no state.
#[test]
fn an_applied_data_with_a_state_is_pipeline_error_14() {
    let body = format!(
        "#[derive(Default)] struct Kept;
         impl_data!(name = Kept, provides = (), injects = (Visual::T), state = Persist<Num>);
         fn boot(_: &Alpha) -> Num {{ Num(0) }}
         impl Operator for Kept {{
             fn setup(self) -> impl Tick<Self> {{
                 Self::query().inject_resources(*Visual::T).init_state(boot).build()
             }}
         }}
         {}\n{}",
        host("Visual::MUT", "Kept"),
        setup(".apply(Kept)")
    );
    fail(&body, "PipelineError<14>");
}

// An operator has no slot in its host, so it provides no data.
#[test]
fn an_applied_data_with_a_provide_is_pipeline_error_14() {
    let body = format!(
        "#[derive(Default)] struct Owner;
         impl_data!(name = Owner, provides = (Out::MUT), injects = (Visual::T), state = NoState);
         impl Operator for Owner {{
             fn setup(self) -> impl Tick<Self> {{ Self::query().build() }}
         }}
         {}\n{}",
        host("Visual::MUT", "Owner"),
        setup(".apply(Owner)")
    );
    fail(&body, "PipelineError<14>");
}

// The declaration is the fit check: a data that does not hold what the
// operator uses is refused where it lists the operator, with no pipeline.
#[test]
fn a_declared_operator_whose_data_is_not_held_is_pipeline_error_4() {
    let body = format!("{}\nfn main() {{}}", host("Visual::MUT", "Fade"));
    fail(&body, "PipelineError<4>");
}

// A data held under `T` is not lent to an operator that writes it.
#[test]
fn a_declared_operator_that_writes_a_data_under_t_is_pipeline_error_4() {
    let body = format!("{}\nfn main() {{}}", host("Visual::T, Out::MUT", "Fade"));
    fail(&body, "PipelineError<4>");
}

// An operator's use list replaces the live claim: after one that writes,
// the next waits on the write.
#[test]
fn an_operator_after_a_writer_without_a_wait_is_filter_error_2() {
    let body = format!(
        "{}\n{}",
        host("Visual::MUT, Out::MUT", "Fade, Show"),
        setup(".apply(Fade).apply(Show)")
    );
    fail(&body, "FilterError<2>");
}
