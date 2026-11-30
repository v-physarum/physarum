//! Performance requirements on release assembly (`crates/ph_beans/docs/performance.md`).
//!
//! The probes `probes/emit.rs`, `probes/init.rs` and `probes/large.rs` are
//! compiled in release against the built `ph_beans` library. Each system writes its own constant, so the store
//! count shows which systems run.

#![forbid(unsafe_code)]
#![allow(missing_docs)]

mod library;

use std::path::PathBuf;

use library::{CRATE, library};
use ph_proc_macro_dylib::proc_macro_library;
use ph_test_asm::{AsmTester, Asserts};

/// The crate of the derives the probe declares its beans with.
const DERIVE: &str = "ph_derive";

/// Stores of `emit_direct`: the two systems write their adjacent `u32` states
/// in one store. No map is deferrable, so the scope buffer is not touched.
const DIRECT_STORES: u32 = 1;

fn probe() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/crates/ph_beans/probes/emit.rs")
}

fn init_probe() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/crates/ph_beans/probes/init.rs")
}

fn on(function: &str, check: impl FnOnce(&Asserts)) {
    on_probe(probe(), function, check);
}

fn on_probe(probe: PathBuf, function: &str, check: impl FnOnce(&Asserts)) {
    AsmTester::new(probe)
        .extern_crate(CRATE, library())
        .extern_crate(DERIVE, proc_macro_library(DERIVE))
        .function(function)
        .on_function(check);
}

/// No call, allocation or unwind path from `ph_beans` on the emit path.
fn plain(body: &Asserts) {
    body.assert_no_virtual_calls();
    body.assert_no_alloc();
    body.assert_no_invoke();
}

// PERF-1, step 1: the systems of the emitted event are a direct call. With
// nothing deferrable there is no branch, no load, and no store but theirs.
#[test]
fn perf_1_a_direct_emit_has_no_branch_and_no_load() {
    on("emit_direct", |body| {
        plain(body);
        body.assert_no_branch();
        body.assert_max_loads(0);
        body.assert_max_stores(DIRECT_STORES);
    });
}

// PERF-1, step 2 gate: with no `.emit` nothing can be deferred. The queue is
// not read: no load, no branch, and only the store of the direct system.
#[test]
fn perf_1_a_pipeline_without_emit_never_reads_the_queue() {
    on("emit_without_declared", |body| {
        plain(body);
        body.assert_no_branch();
        body.assert_max_loads(0);
        body.assert_max_stores(DIRECT_STORES);
    });
}

// PERF-1 holds across beans: a `.forward` into a provided bean is the
// child's system, inlined into the parent's emit.
#[test]
fn perf_1_a_forward_into_a_child_is_a_direct_call() {
    on("emit_into_child", |body| {
        plain(body);
        body.assert_no_branch();
        body.assert_max_loads(0);
        body.assert_max_stores(DIRECT_STORES);
    });
}

// PERF-1 holds for an operator: an `.apply` is the operator's system,
// inlined into the emit of the module that applies it.
#[test]
fn perf_1_an_applied_operator_is_a_direct_call() {
    on("emit_into_operator", |body| {
        plain(body);
        body.assert_no_branch();
        body.assert_max_loads(0);
        body.assert_max_stores(DIRECT_STORES);
    });
}

/// Loads of `emit_under_filter`: the one read of `Second` the filter bean
/// makes.
const FILTER_LOADS: u32 = 1;

// A filter bean is read where the walk reaches the system: its init
// function is inlined into the emit. One load, one test and the system's
// store, with no call.
#[test]
fn perf_1_a_filter_bean_is_one_load_and_one_test() {
    on("emit_under_filter", |body| {
        plain(body);
        body.assert_max_loads(FILTER_LOADS);
        body.assert_max_stores(DIRECT_STORES);
    });
}

/// Stores of `filter_read_again`: the first system's and the clear.
const AGAIN_STORES: u32 = 2;

/// Loads of a block of systems under one filter: the read the filter
/// makes, and the read of the state the systems change.
const BLOCK_LOADS: u32 = 2;

/// Loads of `filter_block_of_calls`: the one read the filter makes, and the
/// two that restore the saved registers before the last call. A read of
/// the filter before each of the four calls would be three more.
const CALLS_LOADS: u32 = 3;

// The systems under one `.filter` are a block: its filter is read once
// for all of them.
#[test]
fn perf_1_a_filter_is_read_once_for_a_block_of_systems() {
    on("filter_block_of_three", |body| {
        plain(body);
        body.assert_max_loads(BLOCK_LOADS);
        body.assert_max_stores(DIRECT_STORES);
    });
}

// A second `.filter` is a second block: it reads the filter again. Here
// the system before it cleared what the filter reads, so the system of the
// second block is not in the code.
#[test]
fn perf_1_a_new_filter_reads_again() {
    on("filter_read_again", |body| {
        plain(body);
        body.assert_max_loads(BLOCK_LOADS);
        body.assert_max_stores(AGAIN_STORES);
    });
}

// The block does not rest on the optimiser: with systems that are not
// inlined, as in a large pipeline, the filter is still read once, before
// the first call. Without blocks it was read before every call.
#[test]
fn perf_1_a_block_of_calls_reads_its_filter_once() {
    on("filter_block_of_calls", |body| {
        body.assert_no_virtual_calls();
        body.assert_no_alloc();
        body.assert_max_loads(CALLS_LOADS);
    });
}

// A descriptor read in a system is a constant of the build: the injected
// slot is not read, and the only store is the system's.
#[test]
fn perf_1_a_descriptor_read_is_a_constant() {
    on("emit_reads_info", |body| {
        plain(body);
        body.assert_no_branch();
        body.assert_max_loads(0);
        body.assert_max_stores(DIRECT_STORES);
    });
}

// PERF-1, step 2: the queue is walked in a loop of plain compares and
// stores. Nothing is called, allocated or unwound, in the loop or around it.
#[test]
fn perf_1_the_defer_queue_runs_without_calls() {
    on("emit_with_deferred", plain);
    AsmTester::new(probe())
        .extern_crate(CRATE, library())
        .extern_crate(DERIVE, proc_macro_library(DERIVE))
        .function("emit_with_deferred")
        .hot_loop(plain);
}

/// Loads of `emit_scan`: the version the write moves on and the cursor
/// the scan compares it with, both in the state of the bean. The version
/// the scan reads is the one the write left in a register.
const SCAN_LOADS: u32 = 2;

// A scan of changes is a compare of two numbers and a store of the cursor:
// no call. The write before it adds one to the version.
#[test]
fn perf_1_a_scan_is_one_compare_of_versions() {
    on("emit_scan", |body| {
        plain(body);
        body.assert_max_loads(SCAN_LOADS);
    });
}

/// Loads of `init_plain`: the three init values come from one constant of
/// the binary. Nothing of the instance is read.
const INIT_PLAIN_LOADS: u32 = 1;

// PERF-2: `Run::init` returns a `Result`, and an init that cannot fail does
// not pay for it. With no `.try_init_state` in the tree there is no branch:
// the module and its children are made by direct stores of constants.
#[test]
fn perf_2_an_init_that_cannot_fail_has_no_branch() {
    on_probe(init_probe(), "init_plain", |body| {
        plain(body);
        body.assert_no_branch();
        body.assert_max_loads(INIT_PLAIN_LOADS);
    });
}

/// Stores of `destroy_tree`: the destroy systems of the child and of the
/// module write two adjacent words, in one store.
const DESTROY_STORES: u32 = 1;

// PERF-3: `Destroy` is an event decided at build time. `Run::destroy` is
// the destroy systems of the children, then the module's, as direct calls:
// no branch, no load, and no store but theirs. The instance owns no
// buffer, so nothing is freed.
#[test]
fn perf_3_destroy_is_a_direct_call_with_no_branch() {
    on_probe(init_probe(), "destroy_tree", |body| {
        plain(body);
        body.assert_no_branch();
        body.assert_max_loads(0);
        body.assert_max_stores(DESTROY_STORES);
    });
}

/// Loads of `init_checked`: the seed the one init that can fail reads,
/// and the constant the init values come from.
const INIT_CHECKED_LOADS: u32 = 2;

// PERF-2: one init that can fail costs its own test, and no call: the
// rollback of the child made before it is not a walk.
#[test]
fn perf_2_an_init_that_can_fail_reads_only_what_it_tests() {
    on_probe(init_probe(), "init_checked", |body| {
        plain(body);
        body.assert_max_loads(INIT_CHECKED_LOADS);
    });
}

fn large_probe() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/crates/ph_beans/probes/large.rs")
}

/// Loads of `wide_init`: the init values of the twenty-one beans come from
/// five constants of the binary, sixteen bytes each. Nothing of the
/// instance is read.
const WIDE_INIT_LOADS: u32 = 5;
/// Stores of `wide_init`: those five constants and the state of the root.
/// The instance holds nothing else.
const WIDE_INIT_STORES: u32 = 6;

// PERF-4: the cost does not grow with the tree. Twenty-one beans whose
// init cannot fail are made with no branch and no call: the walk over the
// children, its result and the rollback are not in the code.
#[test]
fn perf_4_a_large_init_that_cannot_fail_is_stores_only() {
    on_probe(large_probe(), "wide_init", |body| {
        plain(body);
        body.assert_no_branch();
        body.assert_max_loads(WIDE_INIT_LOADS);
        body.assert_max_stores(WIDE_INIT_STORES);
    });
}

/// Stores of `wide_emit`: each of the four branches writes two adjacent
/// leaves in one store.
const WIDE_EMIT_STORES: u32 = 4;

// PERF-4: an emit through two levels of `.forward` is the systems of the
// branches and nothing else.
#[test]
fn perf_4_a_large_emit_is_the_systems_only() {
    on_probe(large_probe(), "wide_emit", |body| {
        plain(body);
        body.assert_no_branch();
        body.assert_max_loads(0);
        body.assert_max_stores(WIDE_EMIT_STORES);
    });
}

/// Loads of `deep_init`: each of the seven init functions reads the word
/// it tests. The walk reads nothing of its own.
const DEEP_INIT_LOADS: u32 = 7;

// PERF-4: seven init functions that can fail cost their own seven tests.
// The walk counts nothing and calls nothing: the rollback of each failure
// is laid out after the path that succeeds, as the destroy systems of the
// beans made before it.
#[test]
fn perf_4_a_large_init_that_can_fail_reads_only_what_its_inits_read() {
    on_probe(large_probe(), "deep_init", |body| {
        plain(body);
        body.assert_max_loads(DEEP_INIT_LOADS);
    });
}

/// Loads of `deep_destroy`: four of the seven words the destroy systems
/// write come from one constant of the binary.
const DEEP_DESTROY_LOADS: u32 = 1;
/// Stores of `deep_destroy`: the seven destroy systems write seven
/// adjacent words, in three stores.
const DEEP_DESTROY_STORES: u32 = 3;

// PERF-4: seven destroy systems over three levels are their own stores.
#[test]
fn perf_4_a_large_destroy_is_the_destroy_systems_only() {
    on_probe(large_probe(), "deep_destroy", |body| {
        plain(body);
        body.assert_no_branch();
        body.assert_max_loads(DEEP_DESTROY_LOADS);
        body.assert_max_stores(DEEP_DESTROY_STORES);
    });
}
