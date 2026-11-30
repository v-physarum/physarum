# Performance requirements

`ph_beans` moves work to build time. Each requirement here is a contract on the
generated code, and each one is checked by a test. A requirement without a test
is not met.

| ID | Requirement | Test | Status |
| --- | --- | --- | --- |
| PERF-1 | The systems of the emitted event run at once, as a direct call with no run-time check | `tests/crates/ph_beans/perf.rs` (asm), `a_deferred_event_runs_after_the_direct_maps_and_each_map_runs_once` (behaviour) | **met** |
| PERF-2 | `Run::init` of a tree where no init can fail has no branch and no load: the `Result` it returns costs nothing | `perf_2_an_init_that_cannot_fail_has_no_branch` (asm, probe `probes/init.rs`), `a_failed_child_destroys_what_was_made_before_it` (behaviour) | **met** |
| PERF-3 | `Destroy` is a filter decided at build time: `Run::destroy` runs the entries of its blocks and the destroy system as direct calls, with no load and no store but theirs | `perf_3_destroy_is_a_direct_call_with_no_branch` (asm, probe `probes/init.rs`), `destroy_runs_the_child_its_block_forwards` (behaviour) | **met** |
| PERF-4 | The cost does not grow with the tree: init, emit and destroy of a large tree are the work of its own functions, with nothing counted, tested or called by the walk | `perf_4_*` (asm, probe `probes/large.rs`) | **met** |

## Emit kinds

There are two kinds of emit. User systems are pure functions over their
claims: they do not emit. Events are emitted from outside, through `Tick`.

| Kind | Call | When the systems run |
| --- | --- | --- |
| Direct | `Run::emit(event, &mut instance, injects)` | now, in this call |
| Deferred | `Run::defer(event, &mut instance)` | later, the next time the event's scope event is emitted, in the order of the `defer` calls |

## The tick's descriptor

`impl Tick<M>` hides the pipeline type. What stays visible is a constant,
`Update::DESC` (`ModuleDesc`): the events the pipeline declares with `.emit`
(`emits`, `declares::<N>()`) and whether an emit reads an event buffer
(`reads_queue::<Ev>()`). The library decides from it, and a caller can ask it
too; every answer is a build-time constant. Test:
`a_hidden_tick_still_describes_its_pipeline`.

## PERF-1: a direct emit is a direct call

The emitted event is a type, so every mask it needs is a constant:
`Collect::MASK` of the emit tree, and `Collect::NEED` of each map filter. The
walk keeps or drops each map with a `const` test, so the compiler removes the
dropped maps. Events deferred into the event's scope are known only at run
time, so they are the one place with run-time checks.

`Run::emit(E, …)` runs two walks, in this order:

1. **The systems of `E`.** In the generated code this part:
   - contains no load, test, or branch on an `EmitMask`, a scope buffer, or a
     filter;
   - calls the systems whose filters match `E`, in pipeline order, and nothing
     else. After inlining, it is the bodies of those systems;
   - has no indirect or virtual call, no allocation, and no panic path added by
     `ph_beans`.
2. **Deferred events.** A deferred event waits in the state of its scope
   event: that state holds an `EventBuf` (trait `DeferState`), and the
   module holds the event as a bean. The next emit of the scope event `E`
   runs the buffer after step 1.
   - Whether a buffer is read at all is asked of the tick's descriptor,
     `Update::DESC.reads_queue::<E>()`, a constant: `.emit` declares an event
     that can be deferred into `E`. Then the cost of an empty buffer is one
     load of its length and one branch on it. A pipeline with no `.emit`
     reads no buffer.
   - Which buffer is read is a constant too: the walk over the declared
     `.emit` tree keeps only the scope event whose bit is `E`'s.
   - The entries run oldest first, in the order of the `defer` calls; an
     event deferred twice runs twice. Another event's buffer is not touched.
   - One entry runs like a direct emit of its path inside `E` (the maps of the
     event and of its parents), in pipeline order. The path test against a
     map's filter is the one run-time check; a map on `E`'s own path never
     runs from the buffer (step 1 ran it).
   - Running the buffer does not allocate. Only `defer` can grow it, and it
     keeps its capacity.
   - A scope event the module does not hold, or whose state has no buffer, is
     `FilterError<7>`, a trait bound: `cargo check` reports it.
[`perf.rs`](../../../tests/crates/ph_beans/perf.rs) compiles the probe
[`probes/emit.rs`](../../../tests/crates/ph_beans/probes/emit.rs) in release
against the built `ph_beans` rlib (`ph_test_asm::AsmTester::extern_crate`).
Each system writes its own constant into a `u32` state, so the store count
shows which systems run. Every probe also asserts no virtual call, no
allocation and no unwind path.

| Probe | Pipeline | Asserts |
| --- | --- | --- |
| `emit_direct` | two maps under `Update`, emit `Update` | no branch, no load, 1 store (the two systems; no buffer is read) |
| `emit_without_declared` | one map under `Update`, one under `Update[Main]`, no `.emit` | no branch, no load, 1 store: no buffer is read |
| `emit_into_child` | `Shell` forwards `Update` to the `Inner` it provides | no branch, no load, 1 store: the child's system, inlined |
| `emit_with_deferred` | the same maps and `.emit(Update[Main])`, emit `Update` | no virtual call, allocation or unwind path in the function and in the buffer loop |

A call into a `ph_beans` helper that is not inlined shows up as extra stores
(the call's prologue), so the store caps also catch an out-of-line call. Small
non-generic helpers on the emit path (`EmitMask` operations, `EventBuf`,
`EmptySlots::empty`) are `#[inline]` for this reason: without it a probe linked
against the debug rlib kept calls such as `bl …contains`.

On aarch64 (macOS) the release assembly of `emit_direct` is:

```text
emit_direct:          mov x8, #11 ; movk x8, #22, lsl #32
                      str x8, [x0]                ; write_first + write_second
                      ret
```

## PERF-2: an init that cannot fail does not pay for the ones that can

`Run::init` returns `Result<Owned<..>, ErrorCode>`. `.init_state` stores a
function that cannot fail; its result is `Ok` with no test. `.try_init_state`
stores one that returns `Result`. The walk over the children counts
nothing: it keeps one result, and a child that fails leaves its code and its
slot there. The rollback then runs the blocks of `Destroy` over the children
made before it. Which they are is a set of bits that is a constant at each
place an init can fail, so the rollback of each failure is fixed at build
time; a pipeline with nothing under `Destroy` has none. A child that cannot
fail writes nothing, so with no `.try_init_state` in the tree the result is
a constant and the rollback is not in the generated code. `init_plain`
makes a module and two children: stores of constants, no branch, no load,
no call.

## PERF-3: destroy is a direct call

`Destroy::ON` is the filter of a block that no emit opens: an emit drops
the block at build time, and `Run::destroy` opens only such blocks, also at
build time. A `.forward` in the block is a direct call of the child's
destroy, in the order the pipeline wrote. The destroy system of a resource
is stored beside the init slot of its module and runs after the blocks. No
mask is read and no filter is tested. `destroy_tree` destroys a module and
the child its block forwards: one store of the two words they write. The
instance owns no buffer, so nothing is freed.

## PERF-4: a large tree

`probes/large.rs` holds two trees. `Wide` is a root, four branches and
sixteen leaves, with no init that can fail. `Deep` is seven beans on three
levels; each owns a resource, and each init can fail.

```text
wide_init:     6 stores of constants, no branch
wide_emit:     4 stores (the systems of the four branches), no branch
deep_init:     7 loads and 7 tests (one per init function), then stores;
               each failure falls into the destroy systems of the beans
               made before it, after the path that succeeds
deep_destroy:  3 stores (the seven words of the destroy systems), no branch
```

The walk over the children adds nothing to these: it keeps no count, and a
child that cannot fail leaves no result to test. An instance is the
states of its beans and nothing else: a scan keeps its cursor in the state
of the bean it scans, so `init` writes no bookkeeping and `destroy` frees
nothing.

## Gaps

- The probes run on every target CI builds. The asserted counts were read on
  aarch64 macOS; the x86_64 Linux job is the first run there.
- `FilterError<6>` is a `const` assert. It fires in `cargo build` and
  `cargo test`, not in `cargo check`, and `ph_test_errors` (metadata only)
  cannot assert it. The check reads `Update::DESC`, a constant; a constant
  cannot be a trait bound on stable, so it is not a `Descriptor::Status`.
- The probe API cannot count the loads of the empty-buffer path alone. On
  aarch64 it is one load of the buffer length and one `cbz`; that is read from
  the assembly, not asserted.
- The asm probes check cost, not behaviour: a map that runs twice with the same
  constant is merged by the compiler. The behaviour test covers that.
