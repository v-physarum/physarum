# physarum

Physarum is a static, graph-based ECS written in Rust.Archetypes are fixed. Rows do not move between tables, and column layout does not change at runtime. An ID is a stable position within an archetype. Relationships are edges, not foreign keys or component pairs. An edge can connect nodes in the same store or across stores, and the same mechanism reaches resources.The system is built from flows and operators. A module declares a flow; operators are reusable modules that attach to a path where the required properties exist. Scopes are expressed as filters. Filters and events are configurable. A step runs when its filter matches; there is no separate callback or async wait.Dependency injection is static. Provide and inject are checked at compile time. Many errors (missing beans, conflicting access, bad event nesting) are rejected before the program runs.The same system can target different environments. A #[shader] function runs as a GPU kernel or as native code. Scopes select CPU workers, a compute queue, or the main thread. Systems themselves stay simple: mostly arithmetic over selected columns.Queries own systems, not the other way around. The scheduler is static: order is fixed by the module tree and the filters. There is no runtime system registration.The result is an ECS where structure is data, execution place is a filter, and both are checked by the compiler.

## Crates

- `physarum` (repository root) — package skeleton. TODO: the owner fills in the purpose.
- [`ph_beans`](crates/ph_beans/README.md) — static provide, inject, and tick container.
- [`ph_util_foreach`](crates/util/ph_util_foreach/README.md) — `impl_foreach` procedural macro.

## Build

Install the Rust toolchain pinned in [`rust-toolchain.toml`](rust-toolchain.toml) (stable, with `rustfmt` and `clippy`), then:

```bash
cargo build
```

## Test

```bash
cargo test
```

## Lint

```bash
cargo fmt --check
cargo clippy -- -D warnings
```

Cargo only forwards `-D` to Clippy when it comes after `--`.

## Run

There is no binary or service entry point yet. TODO: document how to run the project after the owner decides whether it is a library, a CLI, or a service.

## License

Dual-licensed under either of the following:

- the [GNU General Public License, version 3 only](LICENSE) (`GPL-3.0-only`);
- a commercial license from the copyright holder, Fjodor Vershinin ([v-physarum](https://github.com/v-physarum)). [LICENSE-COMMERCIAL.md](LICENSE-COMMERCIAL.md) is a notice that this license is available. The repository has no contact address yet. That notice contains a placeholder the owner fills in.

The SPDX license expression is `GPL-3.0-only OR LicenseRef-Commercial`.
