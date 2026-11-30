# `ph_beans` — implementation plan

Design source of truth: [`design.md`](design.md). **Do not rewrite design mid-flight.** If Rust cannot express a clause, stop and report.

This file tracks **what is done**, **what is still open**, and **coding MUST/FORBIDDEN** for the prototype. It does not replace `design.md`.

---

## Design map

| Topic | `design.md` |
| --- | --- |
| Rules 1–23 (**R23** wins: never duplicate a walk, accessor, or operator list; R8 strategy; R21 newtype; R22 const on type; R20 ClaimDesc) | Crate module structure |
| DI / inject `&dyn`: thin `Dyn` + `DynObject` on the trait object; `Get`/`Mut` frozen (R19) | Modules (DI) → Inject `&dyn`; Accessors; rule 19 |
| Proxy (`type = proxy`, `proxy = P::T`; no bare proxy inject; wrap on target inject) | Modules (DI) → Proxy |
| `.inject_resources`, OpDesc L1/L2 | OpDesc; Accessors |
| Live Accessors, wait, replace | Descriptor → Accessors |
| Tick, `MAX_MAP_SYSTEMS = 16`, shared `List`/`Leaf`/`Grow` | Context → ContextTick |
| `E` inverted spine | Events → Operator `E` |
| Filter AST + `FilterDesc` | Events → Filters; Filter effect descriptor |
| Emit, Parents, runtime select | Events → Emit; Runtime selection |
| Direct vs deferred (`EventBuf` in the scope event's state) | Events → Dispatch: direct and deferred |
| Public runtime | Outside: `Update::emit` (direct) and `Update::defer` (next tick). Inside: direct child or defer |

---

## Coding MUST / FORBIDDEN

Aligned with `design.md` rules. Prefer these IDs in review notes. **R23 outranks every row below.**

| ID | MUST | FORBIDDEN |
| --- | --- | --- |
| **R5** Step return | Inherent builder method + **named step trait** with `type Out`. Signature returns `<Self as Step<…>>::Out`. | Inherent `-> Init<E, C::With<…>>` / `Ctx<…>` / `Pipe<…>` tip spelled inline. |
| **R6** Macros | Explicit impls / trait recursion. | `macro_rules!` / proc-macros / `impl_foreach` without owner OK. |
| **R8** Strategy + no matrices | **Trait = strategy**, **structs = variants**, GAT `Args` when inputs differ; **one** blanket on fan-out carriers (`PathNode<S>`, flags, …). Sibling fan-out methods (`walk` / `walk_mask` / `walk_exact`) are one `walk<S: Strategy>`. A root bound sits on that method's `where`. | Parallel traits per mode (`PathWalk`+`RunDense`); Sparse×Dense×arity copies; the same forwarding body copied once per mode on every tuple; product tables; matrix “for clarity”; the same bound on the leaf `impl` header (solver overflow). |
| **R9** Context tip | The config's `CtxConfig::Out` (+ `ApplyPatch`); no `Context::With` GAT. **`impl<C, …> CtxConfig<C>`** + seal. Type params on the config **only for a carried value**; bean-derived steps use a **unit** config (`SetDefault`, `SetProviders`) — seal reads `Bean` from `Ctx`. With the bound present, **`T::Assoc`**. Defaults: **`Default::default()`**. | Hand-built `type Out = Ctx<B,A,NeedBuild, T::WithInit<<B::Proxy as ForwardInit<…>>::Out>>` (or any spelled tip); `WithArgs`/`WithStatus`/`WithTick`/`WithInit` GATs; `CtxConfig<Ctx<B,A,S,T>>`; `SetDefault<D>` / step spelling `Bean::State`; stacked lenses; needless UFCS. |
| **R10** Generics | **One letter** from the role (`B`,`A`,`S`,`T`,`E`,`H`,`F`,`N`,`O`,`P`,…), or **letter + digit** (`E0`); **comment** on the item maps each letter to its role. | Multi-letter params (`Bean`, `Step`, `Strat`, …); alphabet arity runs; silent one-letter params with no role comment. |
| **R7 / R11–12** Lists | Shared `List` / `Leaf` / `Grow`; **flat** leaf ≤ **8**; opaque `E0…`; 9 → `(List, Grow)`; 16 → **4** `List`s. | Cons spines `(Get<I0>, (Get<I1>, (…, ())))` / `MapNode` / `Cons` (solver re-proves); `room_*`; flat 9…16 megaimpls; domain structs in arity heads; bare `(E0,E1)` push ≡ `(List, Grow)`. |
| **R13** Push | One `common/tuple/list.rs`; Args/`TakeMany` shape — one `PushShape` blanket + sealed `AddItem` (Cap6). | Split `push/{leaf,group,wide,add}.rs`; unsealed `AddItem` on 7-tuples; `MapEntry` (or other domain) in push arity heads. |
| **R14** Meta | `BeanInfo` / `EventInfo` / `ProxyInfo` data-only; `Query` + `StartDesc` for entry tip. | Methods / new assoc types on meta traits without owner OK; spelling `Ctx`/`Pipe`/`MapList` on `query` / `BeanInfo`. |
| **R15** Phantom | One phantom per struct; named field is always **`_markers`**. | Several phantoms; named phantom as `event` / `_filter` / `_path` / … |
| **R16** Safety | `#![forbid(unsafe_code)]`; no owned `Box<dyn>`; inject cast → `&dyn` args (may inline). | `unsafe`; `Box<dyn>` in `State`; `dyn` / `as Trait` in **provides**. |
| **R17** Trait bounds | Shared predicates on the **trait head** (`Update`/`Tick`/`Setup`: `BeanInfo` + `Injects: ArgsView`). `Update` only for `Built`. | Same bounds re-copied on every `fn`; stub `Update for Init`; dropping `injects` from `emit` because the body ignores them. |
| **R18** Pure systems | Systems touch **only** args (+ init return). Bound `Fn`. Call site = **function item**. Under the hood = **pure `fn` / function item** (build speed + future SIMD store). | Capturing closures; `FnMut` / env mutation; storing systems as closure objects “for convenience”. |
| **R19** Frozen shapes | Leave landed public/crate API types as-is; extend with **new** types beside them. Prior **owner OK** before any field/generic/signature change. | Quiet reshape of `Get`/`Mut`/`Marker`/meta/list carriers; “small” extra type params without OK. |
| **R20** Claim wrappers | Pure forward carriers (`Live`/`Idle`/…) implement **`ClaimDesc`**; one `ClaimShape`/`Claim` blanket. | Per-wrapper `impl ClaimShape for Live/Idle/…`; copy-paste forwards. |
| **R21** Domain values | Named **struct** + inherent methods (`EmitMask::or` / `contains`). | Raw `u128`/`u32` as the domain value; `type Alias = u128`. |
| **R22** Consts | Associated const on the owning type (`EmitMask::BITS`). | Free `EMIT_BITS` beside the type. |
| **R23** No copies | **One** descriptor names an operator set (`ClaimForm`, `ClaimDesc`, `CarrierDesc`, `FilterDesc`). The next trait is **one blanket**. Event state is `Get<State<Ev>>` / `Mut<State<Ev>>`: the state part of `Ev`'s slot (`ClaimLeaf`). This row wins over the others. | A second copy of `()` / `Get` / `Mut` / `Dyn` / `And` on the next trait; a `StateGet` / `StateMut` accessor; any new accessor that only repeats an existing one. |
| **R24** One-line types | A type in a signature (`type` alias, associated type, return type) fits on **one** line at `max_width`. If it would wrap, name the inner piece on its owner until it fits. | Wrapping `Ctx<…>` / `Pipe<…>` / `MapList<…>` across lines instead of changing the signature. |
| **R25** PhantomData | `PhantomData` is a **struct field** for a type the struct does not store. | `let _ = PhantomData::<T>` (or inside a discarded tuple) to pretend a generic is used. |
| **R26** One-line `where` | Every `where` predicate fits on **one** line at `max_width`. Split a `+` chain or several bindings into separate predicates; name a long projection with an impl parameter or a small trait. | A predicate wrapped across lines (`T: Trait<\n …\n >,`, `F: A\n + B,`). |

Also always: Borrowing (`At`/`Ix*`/`TakeMany`); no API `type` aliases; no god modules; one-crate PRs (`ph_beans`); push only when asked.

**Verify before handoff:**

```bash
cargo fmt --check
cargo clippy -p ph_beans --all-targets -- -D warnings
cargo test -p ph_beans
```

---

## Status (explicit)

| Item | Status | Evidence / gap |
| --- | --- | --- |
| Descriptor / `PipelineOk` / linear `Ctx` | **Done** | `container/operators/pipeline.rs` |
| `Setup` / `Update::init(injects)` → instance / `Update::emit(event, &mut instance, injects)` | **Done** | `container/operators/build/built.rs`, `container/operators/init/step.rs`; `Update` only on `Built`; `Built` holds systems, `Owned` is the instance |
| **R17** trait-head bounds | **Done** | `Update`/`Tick`/`Setup` carry `BeanInfo` + `Injects: ArgsView`; no `Update for Init` |
| `init_state` | **Done** | `SetInit<H>` + `SealInit`; a default state is `.init_state(\|_\| Default::default())` (`init_state_default` removed) |
| **R9** unit configs (no fake `D`) | **Done** | `SetDefault`, `SetProviders` are unit; step = `ApplyPatch<SetDefault>` |
| `.inject_resources` + wait gate | **Done** | `container/operators/resources/resource.rs` |
| `Claim` trait-recursive | **Done** | `container/operators/resources/args.rs` — watch leftover pair tables |
| Accessors + wait / replace | **Done** | `container/operators/resources/resource.rs`, filters |
| `FilterDesc` + one `ApplyFilter` | **Done** | `container/operators/filter/ast/info.rs`, `container/operators/filter/ast/step.rs` |
| Filter AST + `E` + emit / schedule | **Done** | `container/operators/filter/`, `container/operators/filter/event/emit.rs`, `container/operators/build/run.rs` |
| Direct emit + event buffer | **Done** | `Update::emit` / `Update::defer`; deferred events wait in the scope event's state (`EventBuf`, `DeferState`). By design a system never emits: `.map_at` / `Direct` removed |
| Emit **bitmask** + build-time `NEED`/`MASK` | **Done** | `EmitMask` newtype (`BITS=128`, `from_bit`/`or`/`contains`); `Collect::MASK` / `MatchEmit::NEED`; Drive via `contains` |
| Blocks: one filter test per `.filter` | **Done** | `container/operators/map/block.rs`: `.filter` opens a block, `.map` / `.forward` fill it, `Drive` tests its filter once. Replaces the hand-built path `Gate` and `PathStrategy`, which are removed |
| **R9** `CtxConfig` / `ApplyPatch` | **Partial** | Seals + unit/`payload` configs; keep sweeping leftover needless UFCS / any remaining `CtxConfig<Ctx<…>>` |
| **R5** step trait + `Out` on inherent methods | **Done** | `InjectResourcesStep`, `FilterStep`, `MapStep`, `InitStateStep`, `EmitStep`, `BuildStep`, … |
| **R11–13** shared list + push table | **Done** | `common/tuple/list.rs` (`List`/`Leaf`/`Grow`, `AddItem` + `PushShape`); no `push/` submods |
| **R14** meta freeze + `Query` / `StartDesc` | **Done** | `BeanInfo` data-only; `container/operators/init/info.rs` (`StartDesc`); `container/operators/init/start.rs` (`Query`) |
| **R15** one phantom per struct | **Done** | Every phantom is a named `_markers` field. `Get` / `Mut` keep the frozen tuple shape (rule 19) |
| **R16** no `unsafe` / no `Box<dyn>` | **Done** | Rule fixed; `&dyn` views documented under Provide / inject `&dyn` |
| Inject `&dyn` (`as Trait`; claim `Bean::T`; only the system argument is `&dyn`) | **Done** | `Provided` (its `Target` / `Index`) / `Holds` + `Claim<B>::{Seen, Arg}`; cast at the `init` / `emit` call; systems take `&mut dyn Trait`; `DynObject` marks a dynamic trait and names its object for a borrow (`DynView` removed); asm probe `probes/dyn_inject.rs` |
| **Proxy** (`type = proxy`, wrap on target inject) | **Open** | Design under Modules → Proxy; `ProxyInfo` meta TBD; no code yet |
| **R19** no silent structure changes | **Done** | Rule fixed; `Get`/`Mut`/`Marker` called out under Accessors |
| **R20** `ClaimDesc` blankets | **Done** | `Live`/`Idle` → `ClaimDesc`; `Get<State<P>>`/`Mut<State<P>>` → `ClaimLeaf { Part = StatePart }`; `ClaimShape`/`Claim` blankets in `container/operators/resources/args.rs` |
| **R23** no duplicate walks | **Done** | `ClaimForm` + one `StateGate` blanket; state claim reuses `Get`/`Mut` |
| Map cap 16 | **Done** | `MAX_MAP_SYSTEMS`; push refuses 17th |
| No macros in crate src | **Done** | No `macro_rules!` under `ph_beans/src` |
| **R8** filter ops / flags | **Done** | `FilterOperand` RHS; per-LHS orphan residual; `OrWith` / `WaitFlag`; `ops_node` removed |
| **R8** DI `FromParent` | **Done** for provides | `Provided` + `Allows` (no Get×Mut split, no `ClaimMark`); `OfProvide<N>` is any slot through `Take`. `OfInject<0>` / `<1>` remain as the E0119 Via for a pair of injects |
| **R10** one-letter generics | **Done** | No multi-letter type parameter in `src`; every `impl<…>` carries a `Generics:` comment. Trait and struct declarations name their parameters in rustdoc |
| `OpDesc` L1 gate on `.inject_resources` | **Partial** | Types exist — confirm call is gated on `OpOk` + tests |
| Handlers `Fn` (not `FnMut`) | **Done** | `.map` / init use `Fn()` — see **R18** |
| **R18** pure systems / `fn` store | **Partial** | Bound + docs: no captures, prefer fn items; storage still generic `H` — tighten to `fn` when store lands |
| Warning `#[deprecated]` on `.build` | **Open** | Not implemented |
| Derive / root `physarum` rewrite | **Out of track** | Needs owner OK (macros) |

---

## Next slice (ordered)

Do in this order. Each item is a small PR on `ph_beans` only.

1. **R9 seal sweep (mandatory)** — every `CtxConfig` → `impl<C, …> CtxConfig<C>`; unpack `Ctx` only in seal helpers. Convert remaining `SetFilter` / `SetEmit` / `SetMap` / `SetArgs` / `SetStatus` / … (reject new `CtxConfig<Ctx<B,A,S,T>>` heads).
2. **R1 file size** — every file is under the limit of 400 lines of code. The largest is `common/tuple/each.rs` (383): one impl per tuple length.
3. **R8 DI** — replace `OfInject<0>` / `<1>` when a non-overlapping membership encoding exists (E0119 residual today).
4. **OpDesc L1** — ensure `.inject_resources` refuses duplicates / `T`+`Mut` on that line; add/strengthen tests.
5. **FilterDesc follow-ups (optional)** — `ArgsView`+`OpLeaf` merged into `ClaimShape` (+ `Claim<B>` indexes); rlib incr unchanged in local measure — revisit if a heavier claim probe shows solver cost.
6. **Keep green** — fmt, clippy `-D warnings`, `cargo test -p ph_beans`.

---

## Later polish (optional)

- Warning statuses via `#[deprecated]` on `.build`
- Stronger OpDesc L1 diagnostics / tests

---

## Out of this track

- Proc-macro derive: **only** `BeanInfo` + `At` / `EventInfo` / `ProxyInfo` (+ dyn/`proxy` links) — see design Derive + Proxy (**owner OK required** — R6). Not `Query` / `Setup` / `Module` / …
- Root `physarum` package rewrite
- `.forward`: a child cannot inject its parent itself
- `Dyn` views do not borrow resources yet; a module holds at most 4 beans (`Take` arity), 3 when it has injects (`AddItem` cap)
- Derive for `EmitBit` (owner OK — R6); auto bit allocation. The clash check is done: `SlotOf` + `Bit<N>`

---

## TODO: the compiler

- **A proof inside a function that returns `impl Trait` costs five to six times more under the new trait solver. Looks like a bug in `rustc`; report it upstream.** Every `setup` is such a function (`fn setup(self) -> impl Tick<Self>`), so every step of a pipeline pays it. Measured by instructions of `rustc`, one proof per function, 100 functions:

  | Compiler | Solver | plain function | function returning `impl Sized` |
  | --- | --- | ---: | ---: |
  | 1.100.0 | new (`-Znext-solver=globally`) | 0.23M | 1.30M |
  | 1.100.0 | old | 0.23M | 0.43M |
  | 1.100.1 | new | 0.23M | 1.31M |
  | nightly 1.102 (2026-11-28) | default | 0.20M | 1.12M |

  A proof made first in a plain function is not reused in the `impl Trait` one; a second proof in the same function is. In `ph_beans` itself (1.100.0, new solver) `M: Stored` costs 0.73M in a plain function and 4.59M in one that returns `impl Sized`; under the old solver 1.39M and 1.38M.

  Known upstream as a limit of the solver's cache: the key of an entry holds the opaque types the body may define. `rust-lang/rust#155443` (merged 2026-05-06) takes them out of the key and retries with them when they matter; it does not cover this case. No issue for this case was found (web search only, 2026-11-29).

  What it changes here: nothing is restructured around it ([`build-cost.md`](build-cost.md)). A `setup` that hands the pipeline to a receiver, in place of `-> impl Tick<Self>`, would halve the cost of a module; the owner ruled it out: the signature is user API.

  The case to report, self-contained (the same proof in `plain` and in `opaque`; repeat the last three lines per module to measure):

  ```rust
  #![allow(dead_code)]
  use core::marker::PhantomData as P;
  pub trait Info { type Provides; }
  pub trait Shape { type Out; }
  impl Shape for () { type Out = (); }
  impl<A: Slot, B: Slot> Shape for (A, B) { type Out = (A::Node, B::Node); }
  pub trait Slot { type Node; }
  pub struct Node<T: Stored>(T::States);
  impl<T: Stored + Default> Slot for T { type Node = Node<T>; }
  impl<T: Stored<States: Default> + Default> Default for Node<T> { fn default() -> Self { Node(Default::default()) } }
  pub trait Stored: Info { type States: Default + 'static; }
  impl<B: Info<Provides: Shape<Out: Default + 'static>>> Stored for B { type States = <B::Provides as Shape>::Out; }
  #[derive(Default)] pub struct A; impl Info for A { type Provides = (); }
  #[derive(Default)] pub struct B; impl Info for B { type Provides = (); }
  fn chk<T: Stored>() {}
  #[derive(Default)] pub struct M0; impl Info for M0 { type Provides = (A, B); }
  pub fn plain() { chk::<M0>() }
  pub fn opaque() -> impl Sized { chk::<M0>() }
  ```

---

## When blocked

Report the `design.md` clause + rustc limit. Do not edit design to match a shortcut unless the owner opens a design change.
