//! Emit-bit failures by error code.
//!
//! Each probe is compiled against the built `ph_beans` library. The code table
//! is `crates/ph_beans/docs/errors.md`.

#![forbid(unsafe_code)]
#![allow(missing_docs)]

use ph_proc_macro_dylib::proc_macro_library;
use ph_test_errors::ErrorTester;

mod library;

use library::{CRATE, library};

/// The crate of the derives the probes declare their beans with.
const DERIVE: &str = "ph_derive";

/// Beans, events and properties every probe starts from. `Up` holds slot 0
/// of `Events`. `Count` is a plain number, `Ticks` a number whose writes are
/// counted, `Flag` the property of a filter bean.
///
/// Beans and properties are declared with the derives. An event and a
/// `Filter` have no macro: `EventInfo`, `SlotOf` and `Filter` are by hand. A
/// probe writes `BeanInfo` or `At` by hand only for a mistake the macro
/// makes impossible, or for an inject lent as a trait; it says so.
const PRELUDE: &str = "
#![allow(unused)]
use ph_beans::{At, BeanInfo, Bit, EmitBit, EventInfo, EventReg, Ix, Marker, Query, SlotOf, Persist};
use ph_beans::Filter;
#[derive(Default, ph_derive::Property)] struct Count(u8);
#[derive(Default, ph_derive::Property)] #[primitive(tracked = true)] struct Ticks(u8);
#[derive(Default, ph_derive::Property)] struct Flag(bool);
impl Filter for Flag {}
#[derive(ph_derive::Module)] struct App;
#[derive(ph_derive::Module)] struct Up;
#[derive(ph_derive::Module)] struct Low;
impl EventInfo for Up { type Parents=(); type Reg = Events; type Slot = Bit<0>; }
struct Events;
struct Elsewhere;
impl SlotOf<Events> for Bit<0> { type Owner = Up; }
";

/// `Low` declared with no emit bit, for a source that does not declare it.
const LOW_PLAIN: &str =
    "impl EventInfo for Low { type Parents=Up; type Reg=(); type Slot=ph_beans::NoBit; }";

/// The declaration of `Low` a source needs: none when it has its own.
fn low_of(body: &str) -> &'static str {
    if body.contains("impl EventInfo for Low") {
        ""
    } else {
        LOW_PLAIN
    }
}

/// `App` takes its events from `Events`.
const APP_REG: &str = "impl EventReg for App { type Reg = Events; }";

const FILTER_PATH: &str = "fn main() { let _ = App::query().filter(Up::ON[Low::ON]); }";

#[test]
fn an_event_without_a_bit_is_filter_error_4() {
    fail(&format!("{APP_REG}\n{FILTER_PATH}"), "FilterError<4>");
}

#[test]
fn a_module_without_a_registry_is_filter_error_4() {
    fail(
        "fn main() { let _ = App::query().filter(Up::ON); }",
        "FilterError<4>",
    );
}

#[test]
fn an_event_of_another_registry_is_filter_error_4() {
    fail(
        "impl EventReg for App { type Reg = Elsewhere; }
         fn main() { let _ = App::query().filter(Up::ON); }",
        "FilterError<4>",
    );
}

#[test]
fn a_path_over_two_registries_is_filter_error_4() {
    let body = format!(
        "{APP_REG}
         impl SlotOf<Elsewhere> for Bit<0> {{ type Owner = Low; }}
         impl EventInfo for Low {{ type Parents=Up; type Reg = Elsewhere; type Slot = Bit<0>; }}
         {FILTER_PATH}"
    );
    fail(&body, "FilterError<4>");
}

#[test]
fn a_slot_with_no_owner_is_filter_error_5() {
    fail(
        "impl EventInfo for Low { type Parents=Up; type Reg = Events; type Slot = Bit<1>; }
         fn main() {}",
        "FilterError<5>",
    );
}

// The compiler reports a taken slot as a type mismatch on `SlotOf::Owner`.
#[test]
fn a_slot_of_another_event_is_a_type_mismatch() {
    let source = format!(
        "{PRELUDE}
         impl EventInfo for Low {{ type Parents=Up; type Reg = Events; type Slot = Bit<0>; }}
         fn main() {{}}"
    );
    probe(source).assert_code("E0271");
}

// A provide names its access: `Get<Dep>` or `Mut<Dep>`, never a bare bean.
// The macro always writes the access, so `Host` is declared by hand.
#[test]
fn a_provide_without_a_marker_is_pipeline_error_5() {
    fail(
        "#[derive(Default, ph_derive::Module)] #[config(state = Persist<Count>)] struct Dep;
         struct Host; impl BeanInfo for Host { type Provides=(Dep,); type Injects=(); type Beans=(Dep,); type State=Persist<Count>; }
         fn boot(_: ()) -> Count { Count(0) }
         fn main() { let _ = Host::query().init_state(boot); }",
        "PipelineError<5>",
    );
}

// Metadata is available even when the same provided bean cannot be created.
// The bare provide is written by hand: the macro cannot write one.
#[test]
fn a_bare_provide_without_default_keeps_both_diagnostics() {
    let source = format!(
        "{PRELUDE}\n{LOW_PLAIN}
         #[derive(ph_derive::Module)] #[config(state = Persist<Count>)] struct Dep;
         struct Host; impl BeanInfo for Host {{ type Provides=(Dep,); type Injects=(); type Beans=(Dep,); type State=Persist<Count>; }}
         fn boot(_: ()) -> Count {{ Count(0) }}
         fn main() {{ let _ = Host::query().init_state(boot); }}"
    );
    probe(source)
        .assert_description("pipeline not ready: Descriptor::Status = `PipelineError<3>`")
        .assert_description("pipeline not ready: Descriptor::Status = `PipelineError<5>`");
}

// A list the macro cannot write: `Host` is declared by hand.
#[test]
fn a_malformed_provides_list_keeps_creation_and_marker_diagnostics() {
    for provides in ["(u8,)", "ph_beans::Get<Dep>"] {
        let source = format!(
            "{PRELUDE}\n{LOW_PLAIN}
             #[derive(Default, ph_derive::Module)] #[config(state = Persist<Count>)] struct Dep;
             struct Host; impl BeanInfo for Host {{ type Provides={provides}; type Injects=(); type Beans=(); type State=Persist<Count>; }}
             fn main() {{ let _ = Host::query().init_state(|()| Count(0)); }}"
        );
        probe(source)
            .assert_description("pipeline not ready: Descriptor::Status = `PipelineError<3>`")
            .assert_description("pipeline not ready: Descriptor::Status = `PipelineError<5>`");
    }
}

#[test]
fn a_provided_state_without_default_is_pipeline_error_3() {
    fail(
        "#[derive(ph_derive::Property)] struct Raw(u8);
         #[derive(ph_derive::Module)] #[config(state = Persist<Raw>)] struct Dep;
         #[derive(ph_derive::Module)] #[config(state = Persist<Count>)] #[provide(Dep::MUT)] struct Host;
         fn boot(_: ()) -> Count { Count(0) }
         fn main() { let _ = Host::query().init_state(boot); }",
        "PipelineError<3>",
    );
}

#[test]
fn mut_of_a_shared_inject_is_pipeline_error_4() {
    fail(
        "#[derive(ph_derive::Module)] #[config(state = Persist<Count>)] struct Dep;
         #[derive(ph_derive::Module)] #[config(state = Persist<Count>)] #[inject(Dep::T)] struct Host;
         fn boot(dep: &mut Dep) -> Count { Count(0) }
         fn main() { let _ = Host::query().inject_resources(Dep::MUT).init_state(boot); }",
        "PipelineError<4>",
    );
}

// `App` does not provide `Up`, and the state of `Up` holds no buffer.
#[test]
fn a_declared_emit_without_an_event_buffer_is_filter_error_7() {
    let body = format!(
        "{APP_REG}
         use ph_beans::{{Run, Setup, Tick}};
         impl Default for App {{ fn default() -> Self {{ App }} }}
         impl SlotOf<Events> for Bit<1> {{ type Owner = Low; }}
         impl EventInfo for Low {{ type Parents=Up; type Reg = Events; type Slot = Bit<1>; }}
         impl Setup for App {{ fn setup(self) -> impl Tick<Self> {{ App::query().emit(Up::ON[Low::ON]).build() }} }}
         fn main() {{ let _ = App::init(()); }}"
    );
    fail(&body, "FilterError<7>");
}

// A bean provided under `Get` is made by `init` and never changes.
// Two beans with the same state: without the check the claim on `Second`
// would read the slot of `First`. The macro numbers the slots itself, so
// `Host` is declared by hand.
#[test]
fn an_at_index_of_another_bean_is_pipeline_error_4() {
    fail(
        "#[derive(Default, ph_derive::Module)] #[config(state = Persist<Count>)] struct First;
         #[derive(Default, ph_derive::Module)] #[config(state = Persist<Count>)] struct Second;
         struct Host; impl BeanInfo for Host { type Provides=(ph_beans::Get<First>, ph_beans::Get<Second>); type Injects=(); type Beans=(ph_beans::Get<First>, ph_beans::Get<Second>); type State=Persist<Count>; }
         impl At<First> for Host { type Ix = Ix<0>; }
         impl At<Second> for Host { type Ix = Ix<0>; }
         fn boot(second: &Count) -> Count { Count(second.0) }
         fn main() { let _ = Host::query().inject_resources(*Second::T).init_state(boot); }",
        "PipelineError<4>",
    );
}

#[test]
fn mut_of_a_shared_provide_is_pipeline_error_4() {
    fail(
        "#[derive(Default, ph_derive::Module)] #[config(state = Persist<Count>)] struct Dep;
         #[derive(ph_derive::Module)] #[config(state = Persist<Count>)] #[provide(Dep::T)] struct Host;
         fn boot(dep: &mut Count) -> Count { Count(dep.0) }
         fn main() { let _ = Host::query().inject_resources(*Dep::MUT).init_state(boot); }",
        "PipelineError<4>",
    );
}

// The status of a claim list names the bean and the code.
#[test]
fn a_bean_claimed_twice_is_claim_error_1() {
    fail(
        "#[derive(Default, ph_derive::Module)] #[config(state = Persist<Count>)] struct Dep;
         #[derive(ph_derive::Module)] #[config(state = Persist<Count>)] #[provide(Dep::MUT)] struct Host;
         fn main() { let _ = Host::query().inject_resources(*Dep::T & *Dep::T); }",
        "ClaimError<Dep, 1>",
    );
}

#[test]
fn a_bean_claimed_exclusive_twice_is_claim_error_1() {
    fail(
        "#[derive(Default, ph_derive::Module)] #[config(state = Persist<Count>)] struct Dep;
         #[derive(ph_derive::Module)] #[config(state = Persist<Count>)] #[provide(Dep::MUT)] struct Host;
         fn main() { let _ = Host::query().inject_resources(*Dep::MUT & Dep::MUT); }",
        "ClaimError<Dep, 1>",
    );
}

#[test]
fn a_bean_claimed_shared_and_exclusive_is_claim_error_2() {
    fail(
        "#[derive(Default, ph_derive::Module)] #[config(state = Persist<Count>)] struct Dep;
         #[derive(ph_derive::Module)] #[config(state = Persist<Count>)] #[provide(Dep::MUT)] struct Host;
         fn main() { let _ = Host::query().inject_resources(*Dep::T & *Dep::MUT); }",
        "ClaimError<Dep, 2>",
    );
}

/// A mutable claim is still live when the next claim is checked.
fn replacement_fails(next: &str, status: &str) {
    fail(
        &format!(
            "#[derive(Default, ph_derive::Module)] #[config(state = Persist<Count>)] struct Dep;
             #[derive(ph_derive::Module)] #[config(state = Persist<Count>)] #[provide(Dep::MUT)] struct Host;
             fn main() {{ let _ = Host::query().inject_resources(*Dep::MUT).inject_resources({next}); }}"
        ),
        &format!("pipeline not ready: Descriptor::Status = `{status}`"),
    );
}

#[test]
fn replacing_a_live_mut_is_filter_error_2() {
    replacement_fails("*Dep::T", "FilterError<2>");
    replacement_fails("()", "FilterError<2>");
}

// One exclusive claim anywhere in a list keeps the whole list live.
#[test]
fn replacing_a_list_with_one_live_mut_is_filter_error_2() {
    fail(
        "#[derive(Default, ph_derive::Module)] #[config(state = Persist<Count>)] struct Dep;
         #[derive(Default, ph_derive::Module)] #[config(state = Persist<Count>)] struct Other;
         #[derive(ph_derive::Module)] #[config(state = Persist<Count>)] #[provide(Dep::MUT, Other::MUT)] struct Host;
         fn main() { let _ = Host::query().inject_resources(*Other::T & *Dep::MUT).inject_resources(*Other::T); }",
        "FilterError<2>",
    );
}

#[test]
fn a_duplicate_claim_takes_priority_over_a_live_mut() {
    replacement_fails("*Dep::T & *Dep::T", "ClaimError<Dep, 1>");
}

#[test]
fn a_conflicting_claim_takes_priority_over_a_live_mut() {
    replacement_fails("*Dep::T & *Dep::MUT", "ClaimError<Dep, 2>");
}

#[test]
fn a_claim_on_a_bean_the_module_does_not_hold_is_pipeline_error_4() {
    fail(
        "fn main() { let _ = App::query().inject_resources(Up::T); }",
        "PipelineError<4>",
    );
}

/// `Host` injects `Dep` as the trait `View`, under the marker `entry`, and
/// runs `steps` on its query. The macro does not support an inject lent as
/// a trait, so `Host` is declared by hand.
fn dyn_fails(entry: &str, steps: &str, code: &str) {
    fail(
        &format!(
            "use ph_beans::{{Dyn, DynObject, Get, Mut}};
         trait View {{}}
         #[derive(ph_derive::Module)] #[config(state = Persist<Count>)] struct Dep;
         impl View for Dep {{}}
         impl<'a> DynObject<'a> for dyn View {{ type Obj = dyn View + 'a; fn shared(&'a self) -> &'a Self::Obj {{ self }} fn exclusive(&'a mut self) -> &'a mut Self::Obj {{ self }} }}
         struct Host; impl BeanInfo for Host {{ type Provides=(); type Injects={entry}<Dyn<Dep, dyn View>>; type Beans={entry}<Dyn<Dep, dyn View>>; type State=Persist<Count>; }}
         impl At<Dep> for Host {{ type Ix = Ix<0>; }}
         fn boot(_: &mut dyn View) -> Count {{ Count(0) }}
         fn main() {{ let _ = Host::query(){steps}; }}"
        ),
        code,
    );
}

// A bean injected as `Dep::T as View` is lent shared: it cannot be changed.
#[test]
fn mut_of_a_shared_dyn_inject_is_pipeline_error_4() {
    dyn_fails(
        "Get",
        ".inject_resources(Dep::MUT).init_state(boot)",
        "PipelineError<4>",
    );
}

// A claim on a bean injected as a trait is checked like any claim.
#[test]
fn a_dyn_inject_claimed_twice_is_claim_error_1() {
    dyn_fails(
        "Mut",
        ".inject_resources(Dep::T & Dep::T)",
        "ClaimError<Dep, 1>",
    );
}

#[test]
fn a_dyn_inject_claimed_shared_and_exclusive_is_claim_error_2() {
    dyn_fails(
        "Mut",
        ".inject_resources(Dep::T & Dep::MUT)",
        "ClaimError<Dep, 2>",
    );
}

/// Children for the `.forward` and `.init_state` probes. `Leaf` has no
/// pipeline. `Kid` has one and changes nothing of its own. `Grip` has one
/// and provides a bean under `Mut`.
const CHILDREN: &str = "
use ph_beans::{Get, Mut, Run, Setup, Tick};
fn boot(_: ()) -> Count { Count(0) }
#[derive(Default, ph_derive::Module)] #[config(state = Persist<Count>)] struct Leaf;
#[derive(Default, ph_derive::Module)] #[config(state = Persist<Count>)] struct Kid;
#[derive(Default, ph_derive::Module)] #[config(state = Persist<Count>)] #[provide(Leaf::MUT)] struct Grip;
#[derive(ph_derive::Module)] #[config(state = ph_beans::Virtual<Flag>)] struct Calc;
impl Setup for Kid { fn setup(self) -> impl Tick<Self> { Kid::query().init_state(boot).build() } }
impl Setup for Grip { fn setup(self) -> impl Tick<Self> { Grip::query().init_state(boot).build() } }
";

/// A `.forward` that does not compile: `Host` provides `child` under the
/// marker `provided` and names it with the marker `forward`.
fn forward_fails(child: &str, provided: &str, forward: &str, code: &str) {
    let body = format!(
        "{CHILDREN}
         #[derive(Default, ph_derive::Module)] #[config(state = Persist<Count>)] #[provide({child}::{provided})] struct Host;
         impl Setup for Host {{ fn setup(self) -> impl Tick<Self> {{ Host::query().init_state(boot).forward({child}::{forward}).build() }} }}
         fn main() {{ let _ = Host::init(()); }}"
    );
    fail(&body, code);
}

// A forwarded bean runs its own pipeline: it needs `Setup`.
#[test]
fn a_forwarded_bean_without_a_pipeline_is_pipeline_error_6() {
    forward_fails("Leaf", "MUT", "MUT", "PipelineError<6>");
}

// The marker of a `.forward` is the marker of the provide.
#[test]
fn a_forward_under_t_of_a_mut_provide_is_pipeline_error_8() {
    forward_fails("Kid", "MUT", "T", "PipelineError<8>");
}

#[test]
fn a_forward_under_mut_of_a_get_provide_is_pipeline_error_8() {
    forward_fails("Kid", "T", "MUT", "PipelineError<8>");
}

// A child under `Get` changes nothing of its own. A provide under `Mut` is
// something it can change.
#[test]
fn a_child_with_a_mut_provide_forwarded_under_t_is_pipeline_error_7() {
    forward_fails("Grip", "T", "T", "PipelineError<7>");
}

#[test]
fn a_wrong_forward_marker_and_mutable_child_keep_both_diagnostics() {
    for code in [
        "pipeline not ready: Descriptor::Status = `PipelineError<8>`",
        "pipeline not ready: Descriptor::Status = `PipelineError<7>`",
    ] {
        forward_fails("Grip", "MUT", "T", code);
    }
}

/// A pipeline of `module` that does not compile because of its init step:
/// `steps` is the chain after `query()`. `App` has no state, `Kid` a
/// `Count`, `Calc` a computed `Flag`.
fn init_fails(module: &str, steps: &str, code: &str) {
    fail(
        &format!("{CHILDREN}\nfn main() {{ let _ = {module}::query(){steps}; }}"),
        code,
    );
}

// A module without state names `NoState`. Nothing outside the library makes
// that value, so it takes no init function.
#[test]
fn init_state_of_a_module_without_state_is_pipeline_error_9() {
    init_fails("App", ".init_state(|_| ())", "PipelineError<9>");
}

#[test]
fn a_default_init_of_a_module_without_state_is_rejected() {
    init_fails(
        "App",
        ".init_state(|_| Default::default())",
        "NoState: Default",
    );
}

// An init function returns the property of its module state, nothing else.
#[test]
fn an_init_that_returns_another_type_is_pipeline_error_9() {
    init_fails("Kid", ".init_state(|_| 0u16)", "PipelineError<9>");
}

// The init function of a `Virtual<Flag>` state returns `Flag`.
#[test]
fn an_init_of_a_virtual_state_that_returns_another_type_is_pipeline_error_9() {
    init_fails("Calc", ".init_state(|_| 0u16)", "PipelineError<9>");
}

// A computed state is made on every read: its function cannot fail.
#[test]
fn a_try_init_of_a_virtual_state_is_pipeline_error_9() {
    init_fails(
        "Calc",
        ".try_init_state(|_| Ok::<Flag, ph_beans::ErrorCode>(Flag(true)))",
        "PipelineError<9>",
    );
}

// An init that can fail returns `Result` over the state of its module.
#[test]
fn a_try_init_that_returns_no_result_is_pipeline_error_9() {
    init_fails("Kid", ".try_init_state(|_| Count(0))", "PipelineError<9>");
}

// A computed state has no value without the function that computes it.
#[test]
fn a_module_with_a_virtual_state_built_without_init_is_need_init() {
    init_fails("Calc", ".build()", "NeedInit");
}

// A bean named in a filter is a filter bean: its state holds a `Filter`
// property. `Kid` keeps a `Count`.
#[test]
fn a_filter_bean_whose_property_is_not_a_filter_is_pipeline_error_10() {
    fail(
        &format!(
            "{CHILDREN}
         fn runs(_: ()) {{}}
         #[derive(Default, ph_derive::Module)] #[provide(Kid::MUT)] struct Host;
         impl Setup for Host {{ fn setup(self) -> impl Tick<Self> {{ Host::query().filter(Kid::T).map(runs).build() }} }}
         fn main() {{ let _ = Host::init(()); }}"
        ),
        "PipelineError<10>",
    );
}

// A filter names beans of its module.
#[test]
fn a_bean_in_a_filter_that_the_module_does_not_provide_is_pipeline_error_10() {
    init_fails("App", ".filter(Kid::T)", "PipelineError<10>");
}

/// A filter that does not compile: `Host` provides `Kid` and the filter
/// bean `Flt` and names it with `Flt::T`. `Flt` is declared with the
/// given `#[provide]` and `#[inject]` attributes.
fn writing_filter_fails(lists: &str) {
    fail(
        &format!(
            "{CHILDREN}
         fn runs(_: ()) {{}}
         #[derive(Default, ph_derive::Module)] #[config(state = ph_beans::Virtual<Flag>)] {lists} struct Flt;
         impl Setup for Flt {{ fn setup(self) -> impl Tick<Self> {{ Flt::query().init_state(|_| Flag(true)).build() }} }}
         #[derive(Default, ph_derive::Module)] #[provide(Kid::MUT, Flt::MUT)] struct Host;
         impl Setup for Host {{ fn setup(self) -> impl Tick<Self> {{ Host::query().filter(Flt::T).map(runs).build() }} }}
         fn main() {{ let _ = Host::init(()); }}"
        ),
        "PipelineError<10>",
    );
}

// A filter named with `T` is read-only: it provides nothing under `Mut`.
#[test]
fn a_filter_under_t_that_provides_a_mut_bean_is_pipeline_error_10() {
    writing_filter_fails("#[provide(Leaf::MUT)]");
}

// A filter named with `T` is read-only: it injects nothing for writing.
#[test]
fn a_filter_under_t_that_injects_for_writing_is_pipeline_error_10() {
    writing_filter_fails("#[inject(Kid::MUT)]");
}

// Both restrictions belong to the filter diagnostic, not the forward gate.
#[test]
fn a_filter_with_writes_in_provides_and_injects_is_pipeline_error_10() {
    writing_filter_fails("#[provide(Leaf::MUT)] #[inject(Kid::MUT)]");
}

// Both sides of the inject tuple contribute to its write descriptor.
#[test]
fn a_filter_with_a_write_on_either_side_of_its_injects_is_pipeline_error_10() {
    for injects in ["Kid::MUT, Leaf::T", "Kid::T, Leaf::MUT"] {
        fail(
            &format!(
                "{CHILDREN}
             fn runs(_: ()) {{}}
             fn filter_value(_: ()) -> Flag {{ Flag(true) }}
             #[derive(Default, ph_derive::Module)] #[config(state = ph_beans::Virtual<Flag>)] #[inject({injects})] struct Flt;
             impl Setup for Flt {{ fn setup(self) -> impl Tick<Self> {{ Flt::query().init_state(filter_value).build() }} }}
             #[derive(Default, ph_derive::Module)] #[provide(Kid::MUT, Leaf::MUT, Flt::MUT)] struct Host;
             impl Setup for Host {{ fn setup(self) -> impl Tick<Self> {{ Host::query().filter(Flt::T).map(runs).build() }} }}
             fn main() {{ let _ = Host::init(()); }}"
            ),
            "PipelineError<10>",
        );
    }
}

// `X::MUT` in a filter scans the changes of `X`: its state counts its
// writes: its property is tracked. `Kid` keeps a `Count`, which is not.
#[test]
fn a_scan_of_a_bean_that_is_not_tracked_is_pipeline_error_10() {
    fail(
        &format!(
            "{CHILDREN}
         #[derive(ph_derive::Module)] #[provide(Kid::MUT)] struct Host;
         fn main() {{ let _ = Host::query().filter(Kid::MUT); }}"
        ),
        "PipelineError<10>",
    );
}

// A computed state is never written, so it has no changes to scan, even
// when its property is tracked.
#[test]
fn a_scan_of_a_virtual_state_of_a_tracked_property_is_pipeline_error_10() {
    fail(
        &format!(
            "{CHILDREN}
         #[derive(Default, ph_derive::Module)] #[config(state = ph_beans::Virtual<Ticks>)] struct Calc2;
         #[derive(ph_derive::Module)] #[provide(Calc2::MUT)] struct Host;
         fn main() {{ let _ = Host::query().filter(Calc2::MUT); }}"
        ),
        "PipelineError<10>",
    );
}

// A scan moves the cursor of the bean, so the module holds it under `Mut`.
// The pipeline reports it where it is built: at the `impl Tick<Self>`.
#[test]
fn a_scan_of_a_bean_held_for_reading_is_pipeline_error_10() {
    fail(
        &format!(
            "{CHILDREN}
         #[derive(Default, ph_derive::Property)] #[primitive(tracked = true)] struct Steps(u8);
         #[derive(Default, ph_derive::Module)] #[config(state = Persist<Steps>)] struct Walk;
         #[derive(Default, ph_derive::Module)] #[provide(Walk::T)] struct Host;
         impl Setup for Host {{ fn setup(self) -> impl Tick<Self> {{
             Host::query().filter(Walk::MUT).map(|()| {{}}).build() }} }}
         fn main() {{}}"
        ),
        "PipelineError<10>",
    );
}

// A scan reads a bean of its module.
#[test]
fn a_scan_of_a_bean_the_module_does_not_hold_is_pipeline_error_10() {
    init_fails("App", ".filter(Kid::MUT)", "PipelineError<10>");
}

// A computed state is read-only: a system cannot claim it. The module
// cannot lend the claim: `PipelineError<4>`.
#[test]
fn a_claim_on_a_virtual_state_is_pipeline_error_4() {
    fail(
        &format!(
            "{CHILDREN}
         #[derive(Default, ph_derive::Module)] #[config(state = ph_beans::Virtual<Flag>)] struct Calc2;
         #[derive(ph_derive::Module)] #[provide(Calc2::MUT)] struct Host;
         fn main() {{ let _ = Host::query().inject_resources(*Calc2::T); }}"
        ),
        "PipelineError<4>",
    );
}

// A module with a state is not built without its init function.
#[test]
fn a_module_with_state_built_without_init_is_need_init() {
    init_fails("Kid", ".build()", "NeedInit");
}

/// A module that provides the descriptor of `described` and claims it
/// with the marker `claim`.
fn info_fails(described: &str, claim: &str, code: &str) {
    let body = format!(
        "{CHILDREN}
         use ph_beans::Info;
         fn reads(_: &Info<{described}>) {{}}
         type Described = Info<{described}>;
         #[derive(Default, ph_derive::Module)] #[provide(Described::T)] struct Host;
         impl Setup for Host {{ fn setup(self) -> impl Tick<Self> {{ Host::query().inject_resources(Described::{claim}).map(reads).build() }} }}
         fn main() {{ let _ = Host::init(()); }}"
    );
    fail(&body, code);
}

// A descriptor is held under `Get`: it is made by `init` and never changes.
#[test]
fn mut_of_a_descriptor_is_pipeline_error_4() {
    info_fails("Kid", "MUT", "PipelineError<4>");
}

// The descriptor is built from the pipeline of the bean. `Leaf` has none.
#[test]
fn a_descriptor_of_a_bean_without_a_pipeline_is_pipeline_error_3() {
    info_fails("Leaf", "T", "PipelineError<3>");
}

// A state holds a property, not a raw value.
#[test]
fn a_raw_value_in_a_state_is_pipeline_error_11() {
    for state in ["Persist", "ph_beans::Virtual"] {
        fail(
            &format!(
                "#[derive(ph_derive::Module)] #[config(state = {state}<u8>)] struct Bare;
                 fn main() {{}}"
            ),
            "pipeline not ready: Descriptor::Status = `PipelineError<11>`",
        );
    }
}

/// A bean `Dev` that keeps a `Count`, and `main` that runs `steps` on its
/// query.
fn release_fails(steps: &str, code: &str) {
    fail(
        &format!(
            "{CHILDREN}
         #[derive(Default, ph_derive::Module)] #[config(state = Persist<Count>)] struct Dev;
         fn close(_: &mut Count, _: ()) {{}}
         fn main() {{ let _ = Dev::query(){steps}; }}"
        ),
        code,
    );
}

// The destroy system takes the value `.init_state` made: it comes after
// it. The compiler reports the method call (`E0599`); the status
// `PipelineError<16>` is in its note, which `ErrorTester` does not read.
#[test]
fn a_destroy_system_before_init_is_refused() {
    release_fails(
        ".release_state(close)",
        "the method `release_state` exists for struct `Init<(), Ctx<Dev, Live<()>, NeedInit",
    );
}

// A pipeline stores one destroy system: the tick that holds one refuses a
// second (`PipelineError<16>`, in the note as above).
#[test]
fn a_second_destroy_system_is_refused() {
    release_fails(
        ".init_state(boot).release_state(close).release_state(close)",
        "the method `release_state` exists for struct `Init<(), Ctx<Dev, Live<()>, NeedBuild, Pipe<Ends",
    );
}

// In a block of `Destroy` a `.map` is a system like any other and takes
// the view of its claim alone. A function over `&mut` the state is not one:
// the destroy system is stored by `.release_state`.
#[test]
fn a_map_over_the_state_in_a_destroy_block_is_not_a_system() {
    init_fails(
        "Kid",
        ".init_state(boot).filter(ph_beans::Destroy::ON).map(|_: &mut Count, _: ()| {})",
        "closure is expected to take a single 0-tuple as argument",
    );
}

#[test]
fn two_owners_of_one_slot_conflict() {
    let source = format!(
        "{PRELUDE}\n{LOW_PLAIN}
         impl SlotOf<Events> for Bit<0> {{ type Owner = Low; }}
         fn main() {{}}"
    );
    probe(source).assert_code("E0119");
}

/// A bean with a kept count and no beans of its own, named `Dep`.
const DEP: &str =
    "#[derive(Default, ph_derive::Module)] #[config(state = Persist<Count>)] struct Dep;";

/// A module `Host` with a kept count and its init function `boot`.
const HOST: &str = "#[derive(ph_derive::Module)] #[config(state = Persist<Count>)] struct Host;
fn boot(_: ()) -> Count { Count(1) }";

// Sixteen systems fit under one filter (`schedule.rs` runs sixteen); the
// seventeenth is refused. The compiler reports the method call (`E0599`);
// the status `PipelineError<2>` is in its note, which `ErrorTester` does not
// read.
#[test]
fn a_seventeenth_map_is_refused() {
    let maps = ".map(run)".repeat(MAPS_OVER_THE_LIMIT);
    fail(
        &format!("fn run(_: ()) {{}}\nfn main() {{ let _ = App::query(){maps}; }}"),
        "the method `map` exists for struct `Init<(), Ctx<App",
    );
}

/// One more `.map` than a filter holds.
const MAPS_OVER_THE_LIMIT: usize = ph_beans::MAX_MAP_SYSTEMS + 1;

// Four beans is the limit of a module: `impl_bean!` says so for the fifth.
#[test]
fn a_module_of_five_beans_is_refused() {
    fail(
        "#[derive(Default, ph_derive::Module)] #[config(state = Persist<Count>)] struct One;
         #[derive(Default, ph_derive::Module)] #[config(state = Persist<Count>)] struct Two;
         #[derive(Default, ph_derive::Module)] #[config(state = Persist<Count>)] struct Three;
         #[derive(Default, ph_derive::Module)] #[config(state = Persist<Count>)] struct Four;
         #[derive(Default, ph_derive::Module)] #[config(state = Persist<Count>)] struct Five;
         #[derive(ph_derive::Module)] #[provide(One::T, Two::T, Three::T, Four::T, Five::T)] struct Host;
         fn main() {}",
        "a module holds at most four beans",
    );
}

// The module lists the bean and names no slot for it. The macro writes the
// slot of every bean, so `Host` is declared by hand.
#[test]
fn a_provided_bean_without_an_at_is_pipeline_error_4() {
    fail(
        &format!(
            "{DEP}
         struct Host; impl BeanInfo for Host {{ type Provides=(ph_beans::Get<Dep>,); type Injects=(); type Beans=(ph_beans::Get<Dep>,); type State=ph_beans::NoState; }}
         fn main() {{ let _ = Host::query().inject_resources(Dep::T); }}"
        ),
        "PipelineError<4>",
    );
}

// `App` does not hold the event `Up`, so it cannot lend its state.
#[test]
fn a_claim_on_the_state_of_an_event_the_module_does_not_hold_is_pipeline_error_4() {
    fail(
        "fn main() { let _ = App::query().inject_resources(*Up::MUT); }",
        "PipelineError<4>",
    );
}

// The phase after the first init refuses the step. The compiler reports the
// method call (`E0599`); the status `PipelineError<1>` is in its note, which
// `ErrorTester` does not read.
#[test]
fn a_second_init_state_is_refused_after_the_first() {
    fail(
        &format!(
            "{HOST}\nfn main() {{ let _ = Host::query().init_state(boot).init_state(boot); }}"
        ),
        "the method `init_state` exists for struct `Init<(), Ctx<Host, Live<()>, NeedBuild",
    );
}

// `setup` returns the tick only when the pipeline is built.
#[test]
fn a_pipeline_that_is_not_built_is_need_build() {
    fail(
        &format!(
            "{HOST}
         impl ph_beans::Setup for Host {{ fn setup(self) -> impl ph_beans::Tick<Self> {{ Host::query().init_state(boot) }} }}
         fn main() {{}}"
        ),
        "NeedBuild",
    );
}

// A pipeline built for one bean is not the tick of another.
#[test]
fn a_pipeline_of_another_bean_is_not_a_tick() {
    fail(
        &format!(
            "{HOST}
         #[derive(ph_derive::Module)] #[config(state = Persist<Count>)] struct Other;
         impl ph_beans::Setup for Other {{ fn setup(self) -> impl ph_beans::Tick<Self> {{ Host::query().init_state(boot).build() }} }}
         fn main() {{}}"
        ),
        "as Context>::Bean == Other",
    );
}

// A child injects `Mut` of a bean its parent provides under `Get`: the
// parent cannot run it.
#[test]
fn a_mut_inject_from_a_shared_provide_is_pipeline_error_4() {
    fail(
        &format!(
            "{DEP}
         use ph_beans::{{Run, Setup, Tick}};
         #[derive(Default, ph_derive::Module)] #[inject(Dep::MUT)] struct Child;
         fn touch(_: &mut Count) {{}}
         impl Setup for Child {{ fn setup(self) -> impl Tick<Self> {{ Child::query().inject_resources(*Dep::MUT).map(touch).build() }} }}
         #[derive(Default, ph_derive::Module)] #[provide(Dep::T, Child::MUT)] struct Par;
         impl Setup for Par {{ fn setup(self) -> impl Tick<Self> {{ Par::query().forward(Child::MUT).build() }} }}
         fn main() {{ let _ = Par::init(()); }}"
        ),
        "PipelineError<4>",
    );
}

// A provide lent as a trait names no access of its own: it is refused like
// a bare bean. The macro cannot write that entry, so `Host` is declared by
// hand.
#[test]
fn a_dyn_provide_is_pipeline_error_5() {
    fail(
        &format!(
            "{DEP}
         use ph_beans::{{Dyn, Get}};
         trait View {{}}
         struct Host; impl BeanInfo for Host {{ type Provides=(Get<Dyn<Dep, dyn View>>,); type Injects=(); type Beans=(Get<Dyn<Dep, dyn View>>,); type State=Persist<Count>; }}
         fn boot(_: ()) -> Count {{ Count(0) }}
         fn main() {{ let _ = Host::query().init_state(boot); }}"
        ),
        "PipelineError<5>",
    );
}

// A pipeline that runs lives in `Setup::setup` of its module; the probe
// calls `M::init(..)` through `Run` to check its bounds.
fn fail(body: &str, description: &str) {
    let source = format!("{PRELUDE}\n{}\n{body}\n", low_of(body));
    probe(source).assert_description(description);
}

/// A probe of `source`, linked with `ph_beans` and the derives.
fn probe(source: String) -> ErrorTester {
    ErrorTester::source(source)
        .extern_crate(CRATE, library())
        .extern_crate(DERIVE, proc_macro_library(DERIVE))
}
