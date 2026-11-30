# Testing and benchmarks

Source of truth for test and benchmark rules in this repository. Agents follow this file; do not invent another layout.

Numbered rules continue after macro rule 1 in `AGENTS.md`. This file states rules 2 through 7. Later rules use the next integer and do not renumber these rules.

## Numbered rules

### 2. Repository root

Tests and benchmarks live at the repository root: `/tests` and `/benches`.

### 3. Per-crate layout

Per-crate layout: `/tests/crates/{crate_name}/` and `/benches/crates/{crate_name}/`.

### 4. Public API

Tests and benchmarks use only the public API of crates.

### 5. Benchmark measurements

Benchmarks measure: build time in debug and in release; incremental builds only in debug; runtime performance only in release.

### 6. Rust scripts

Scripts are written in Rust, not shell.

### 7. Hyperfine

Benchmarks use hyperfine.

## Where tests live

- All crate tests live under `/tests/crates/{crate_name}/`.
- The directory name matches the crate under test (`ph_beans` → `tests/crates/ph_beans/`).
- Register each test file from the workspace root `Cargo.toml` with a `[[test]]` entry that points at that path.
- Do not put integration tests inside the crate's own `tests/` directory.
- Do not test private items, `pub(crate)` helpers, or module structure that is not part of the public API.

## Public API only

Tests and benchmarks call only the public API of the crate under test.

- Prefer the same names and import paths a downstream crate would use.
- If a behavior cannot be observed through the public API, do not add a test that reaches inside; leave a TODO or ask the owner.

## Real cases

A test is a case a user of the crate would write, not a table of what the crate computes inside.

- Declare the types the way a user does. For `ph_beans` that is the derives of `ph_derive` (`#[derive(Module)]`, `#[derive(Property)]`); they expand to the macros of the crate (`impl_bean!`, `impl_property!`), so one declaration tests both.
- Use the crate the way a user does: build the pipeline in `Setup::setup`, make an instance, emit, and assert what the user can observe (a state, a count, the order of calls).
- A compile-time failure is the same case with the mistake in it, as an `ErrorTester` probe.
- Do not write a helper whose only job is to compare an associated type or a status of the crate (`claim_descriptor::<…>()`, `provides_descriptor::<…>()`), and do not repeat one assertion for every list length. A user does not write that code, and it pins the internals a refactor must be free to change.
- When a rule has a boundary (a list of four, sixteen systems), test the boundary with one real case on each side of it.

## What to cover

For every behavior change, cover both sides when they apply:

| Kind | Meaning | How |
| --- | --- | --- |
| Positive | Valid use compiles and runs as specified | Ordinary `#[test]` in `/tests/crates/{crate_name}/` |
| Negative / runtime | Invalid use fails at run time with the expected outcome | Ordinary `#[test]` that asserts the failure |
| Compile-time errors | Invalid use is a build error (type / trait / custom code) | `ph_test_errors` (`ErrorTester`) |
| Assembly | Generated code shape (SIMD, no bounds, no virtual calls, …) | `ph_test_asm` (`AsmTester` / `AsmCompare`) |
| Build time | Debug / release compile cost, incremental only in debug | Benchmarks via `ph_bench_build` / hyperfine under `/benches` |

Do not skip the negative path when the public API documents an error code or a refused pattern.

## Special crates

Use the existing helpers. Do not add a new compile-fail or asm harness.

### Compile errors — `ph_test_errors`

Path: `crates/tests/ph_test_errors/`. Public entry: `ErrorTester`.

- Probe with `ErrorTester::source(…)` or `ErrorTester::file(…)`.
- Link the crate under test with `.extern_crate(name, path)` when the probe needs it.
- Assert with `.assert_code("…")` and/or `.assert_description("…")`.
- Match the codes documented for that crate (for example `crates/ph_beans/docs/errors.md`).

See also `crates/tests/ph_test_errors/README.md`.

### Assembly — `ph_test_asm`

Path: `crates/tests/ph_test_asm/`. Public entries: `AsmTester`, `AsmCompare`.

- Compile probes as release; there is no debug asm profile.
- Assert on a named function or its hot loop (`assert_simd`, `assert_no_bounds`, `assert_no_virtual_calls`, …).
- Use `AsmCompare` when two probes must emit equivalent code after normalization.
- Link the library under test with `.extern_crate` the same way as for error probes.

See also `crates/tests/ph_test_asm/README.md`.

### Build time — benches

Path: `/benches/crates/{crate_name}/`, runner `crates/benches/ph_bench_build/`.

- Measure build time in debug and in release (rule 5).
- Measure incremental builds only in debug (rule 5).
- Measure runtime performance only in release (rule 5).
- Use hyperfine through `ph_bench_build` (rule 7); do not invent a shell timing script (rule 6).

## How an agent should work

1. Put new tests under `/tests/crates/{crate_name}/` and wire `[[test]]` in the root `Cargo.toml` (rules 2–3).
2. Use only the public API of the crate under test (rule 4).
3. Add a positive test for the intended use, written as a real case (see "Real cases").
4. Add a negative test: runtime assert, or `ErrorTester` when the failure is at compile time.
5. Add `AsmTester` / `AsmCompare` only when the change claims a code-shape property.
6. Add or extend a bench only when the change claims build-time or runtime cost (rules 5–7).
7. Run from the repository root:

```bash
cargo fmt --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
```

8. Keep the diff small: one crate's tests with that crate's change. Do not expand into unrelated crates (`AGENTS.md` rule 9).
