# Query pipeline and modules

## Core idea

**One `Descriptor` surfaces the whole pipeline status.**

Resources, init, map, filters, events, emit, and build all update the same `Descriptor::Status` (and related projections). Diagnostics — errors and warnings — go through that one channel. Events do not get a separate error path.

Modules (`provide` / `inject`) form the DI tree. Query pipelines run per module; each module can be set up and tested with only its injects.

```text
Operator<E, C>
       │
       └─ C: Context + Descriptor
              Descriptor::Status     ← pipeline health
              Descriptor::Accessors  ← live resource accessors (type-level set)
```

---

## Crate module structure

Layout of `crates/ph_beans/src/`. Keep the surface readable: **small files**, **named types**, **Borrowing-style abstractions**, **descriptors** for status — not god modules and not `type` aliases.

### Top-level modules

`container/` owns the declaration of a bean, DI, storage and the operators. `container/operators/` has the frame every step works on (`pipeline.rs`) and one module per builder step: an operator owns its step, its descriptors and errors, its part of the context and its run-time code. `common/` holds only the carriers every module uses. A module keeps its `*Desc` traits and types in `info.rs` (`ModuleDesc`, `OpDesc`, `ClaimDesc`, `StartDesc`, `FilterDesc`, `Steps`, …). A descriptor that is the whole meaning of another file stays there: `Descriptor` in `pipeline.rs`, `Provided` in `provide.rs`, `ClaimLeaf` in `args.rs`, `NodeForm` in `shape.rs`.

| Module | Owns |
| --- | --- |
| `container/bean/` | `info.rs`: `BeanInfo`, `EventInfo`, `Info<M>`, `ProvidesDesc`. `provide.rs`: `Provided`, DI (`FromParent` / `Module`), `At`. `state.rs`: `StateValue`, `NoState`, `Virtual`, `Persist`. `property.rs`: properties and their write counts. `view.rs`: the views `Get` / `Mut` / `Dyn`. |
| `container/bean/instance/` | `owned.rs`: `Owned` and `Nested`. `slot.rs`: `Slot`. `lend.rs`: the borrows of one call. |
| `container/operators/pipeline.rs` | The frame: `Descriptor`, linear `Ctx` / `Context`, `CtxConfig`, `Pipe`. |
| `container/operators/resources/` | `.inject_resources`, `Claim` / `ClaimShape`, the index nodes of a claim, the claim status (`OpDesc`, `InjectDesc`, marks), `Live` / `Idle`, `ClaimError`. |
| `container/operators/init/` | `query()`, the empty tip (`StartDesc`), `Init`, `.init_state` and `.try_init_state`, the init system. |
| `container/operators/map/` | `.map`, the map list (`MapList`, `Stages`, `MapEntry`), blocks, `Sys`, the one walk over the list (`Hand`), the descriptor fold `Steps`. |
| `container/operators/filter/ast/` | Predicate AST: `And` / `Or` / `Not` / `On`, the shape checks, `.filter`, and the run-time part of a filter in `ask.rs` (asked beans, scans). |
| `container/operators/filter/event/` | Events: emit bits and `EmitMask`, the match (`eval`), the walk strategies, `.emit`, deferred events and `EventBuf`, `.forward` and `Child`. |
| `container/operators/destroy.rs` | `.on_destroy` and the destroy system of a tick (`Ends`). |
| `container/operators/apply/` | `.apply` and operators: `Operator`, the declaration `Applies`, the entry `Applied`, the config `SetApply` and `ApplyStep`. |
| `container/operators/build/` | `.build()` and `Built`, `Setup` / `Tick`, the status types and `PipelineError` in `built.rs`; `Run`, `Update` and the schedule in `run.rs`; `ModuleDesc` in `info.rs`. |
| `common/borrow.rs` | Slot indexes `Ix*` / `Off`, `Take` / `TakeMany`, `TakeView`. One Borrowing vocabulary for provides and claims. |
| `common/config.rs` | `Config` / `OfConfig`: a config names one type. |
| `common/tuple/` | Flat-tuple carriers: `Each` and `Shape` in `each.rs`; the grouped list and its push in **one** place, `list.rs` (rules 7, 11–13). |

`lib.rs` re-exports the public API; it does not hold logic.

### Rules

**Rule 23 is absolute.** Never duplicate existing functionality. No rule below allows a second copy of a walk, an accessor, or an operator list.

1. **No god modules / god types** — a file holds one meaning and stays under **400 lines of code** (comments and blank lines are not counted). Files that share a meaning are one file; grow by **adding a file** under the right module when the meaning is new or the limit is reached (`container/operators/map/step.rs`, `container/operators/resources/info.rs`), not by fattening one hub. No single “engine” struct that owns status + accessors + systems + DI.
2. **No `type Alias = …` in the API** — aliases hide structure and make errors/docs harder to read. Prefer a **named struct or enum** (or a clear tuple of named ZSTs). Associated types on traits (`Descriptor::Status`, `At::Ix`, `BeanInfo::Provides`) are fine; they are not file-level aliases.
3. **Borrowing-style abstractions** — indexes and holes are **named zero-sized types** (`Ix0`…, `Off`), projection via `At` / `Take` / `TakeMany`, not raw `usize` or aliased tuples. New claim/filter machinery should follow the same pattern (trait + small ZSTs), not ad-hoc helpers.
4. **Descriptors over ad-hoc flags** — pipeline and operator health go through `Descriptor` / `OpDesc` and **named status types** (`NeedBuild`, `ErrTooManySystems`, …). Do not scatter bools or stringly errors across modules.
5. **Inherent step + its config** — public builder calls (`.inject_resources`, `.filter`, `.map`, `.build`, `.init_state`, `.emit`, …) stay **inherent** on the tip. Each such method is backed by **one config** (`SetArgs<R>`, `SetFilter<F>`, `SetMap<H>`, …): a type that implements the one descriptor of a step, `CtxConfig<I>` (rule 9), for the tip. The inherent signature asks the config and returns its `Out`, and nothing else: no step trait, no patch, no spelled next tip. Callers write `.map(f)`; they do not name `SetMap`.

   ```rust
   // Required — the method asks the config of the step and returns its Out
   impl<E, C> Init<E, C> {
       pub fn inject_resources<R>(self, resources: R) -> <SetArgs<R> as CtxConfig<Self>>::Out
       where
           SetArgs<R>: CtxConfig<Self>,
       { … }
   }
   ```

   The bound's own type holds the argument of the step. The compiler checks the bound of a method when it finds the method, before it has read the argument; a bound whose own type is still unknown is put aside until then, so the checks of the step are worked through once.

   **Forbidden:** inherent methods whose return type writes the next tip inline (`-> Init<E, Ctx<B, Live<R>, S, T>>`, deep `Ctx`/`Pipe` paths); a named step trait behind the method (`MapStep`, `FilterStep`, …) and a patch trait that applies a config (`ApplyPatch`): each only carried the answer of the config one trait further. **One exception:** `ApplyStep<O>` stays, because a trait of named operators and `#[alias]` of `ph_derive` are written with it (`fn fade(self) -> <Self as ApplyStep<Fade>>::Out`); it names the config of `.apply` and forwards to the inherent method.

   Same for **pipeline entry**: `query()` is a **named step trait** [`Query`] with `type Out` (not a method on [`BeanInfo`]). `Out = Init<(), B::Ctx>` — the empty tip comes from the **context start descriptor**, not a spelled `Ctx<…>` / `Pipe<…>` / `MapList<…>` on the call site.
6. **No macros without owner permission** — do not add `macro_rules!`, `impl_foreach`, or proc-macros in `ph_beans` unless the owner explicitly allows that use. Default: **explicit impls** and **trait-recursive / extractor bounds** (as with `Claim`, `At`, `TakeMany`). Existing macros in the prototype (`maps`/`schedule`/`filter` helpers, future derive) need an explicit OK or must be removed/replaced.
7. **Flat tuples / grouped carriers only — no recursive cons spines** — multi-value type lists (maps, claims, DI, injects, …) use **flat tuples** (and optional wrapper structs — rules 12–13) with trait recursion over **fixed-arity leaves / groups**, not a right-nested cons list. Role names for params (rule 10). Leaf arity and grouping: **rules 11–13**.

   **Forbidden — recursive cons lists** (HList / “peel the tail” spines). The trait solver **re-proves** the same goals down the nest on every use; compile cost and error noise explode with length. That includes both named cons nodes and bare nested pairs:

   ```rust
   // Forbidden — cons spine (solver re-proves each nest)
   (Get<I0>, (Get<I1>, (Get<I2>, ())))
   MapNode<F0, H0, MapNode<F1, H1, MapNode<…>>>
   Cons<Get<I0>, Cons<Get<I1>, Nil>>

   // Required — flat leaf (≤ 8), then List / Leaf / Grow groups (rules 11–13)
   (Get<I0>, Get<I1>, Get<I2>)
   List<Leaf<(E0, E1, E2)>>
   ```

   **Also forbidden:** hand-unrolled recursive nestings with a separate `Room` (or similar) impl per length (`room.rs` / `room_mid` / `room_hi` / `room_top` style).
8. **No closed matrices when a thinner shape exists — strategy trait first** — if there is **any** workable way to replace a product table (A×B×C impls, Live×Yes/No, Get×Mut×slot, Sparse×Dense×arity, …) with a **strategy / policy trait**, an **extractor / membership trait**, or **one blanket**, do that. Reviewers **reject** new matrices when a collapse is possible. Arity walks like `Take` / `AddItem` (one axis = length) are not this rule’s target.

   **Priority — strategy + generalize:** when behavior forks by mode (sparse/dense, live/idle policy, flag yes/no, …):

   1. **Trait = strategy** (`PathStrategy`, `WaitFlag`, …); **variants = structs** (`Sparse` / `Dense`, `Yes` / `No`) that implement it — not parallel free traits per mode (`PathWalk` + `RunDense`, …).
   2. Runtime input differences go on a **GAT** (`type Args<'a>`, often `Copy`) on that strategy — not duplicated method shapes.
   3. Carriers that only **fan out** (tuples, `List` / `Leaf` / `Grow`) get **one** blanket over the strategy param (`PathNode<S>`, …). Do **not** copy the same body once per variant.
   4. Per-variant impls stay only where the **leaf policy** truly differs (`MapEntry` under `Sparse` vs `Dense`).
   5. **Sibling methods on one fan-out are one strategy argument.** `walk` / `walk_mask` / `walk_exact` (or any set of methods that differ only by mode and are copied onto every tuple arity) collapse to `fn walk<S: Strategy + Copy>(&self, strategy: S, …)`. The strategy struct is the mode (const emit, runtime mask, exact child mask). Tuple / `List` / `Leaf` / `Grow` impls forward that single call. Do **not** stamp a second and third method beside it on each arity. Leaf policy stays on the leaf (`MapEntry`), and may ask the strategy which mode it is in. A root capability sits on that method's `where`, not on the leaf `impl` header: a header bound on the list makes the solver overflow.

   ```rust
   // Forbidden — one forwarding body copied per mode, per arity
   fn walk<E>(&self, lane: &Lane<L>) { self.0.walk::<E>(lane); self.1.walk::<E>(lane); }
   fn walk_mask(&self, mask: EmitMask, lane: &Lane<L>) { self.0.walk_mask(mask, lane); … }
   fn eq_mask<P>(&self, lane: &Lane<L>) { self.0.eq_mask::<P>(lane); … }

   // Required — strategy struct + one fan-out
   fn walk<S: WalkStrategy + Copy>(&self, strategy: S, lane: &Lane<L>) {
       self.0.walk(strategy, lane);
       self.1.walk(strategy, lane);
   }
   ```

   ```rust
   // Forbidden — mode × arity duplicate (Sparse and Dense each unroll tuples)
   impl<E0, E1> PathNode<Sparse> for (E0, E1) where E0: PathNode<Sparse>, … { … }
   impl<E0, E1> PathNode<Dense> for (E0, E1) where E0: PathNode<Dense>, … { … }

   // Required — strategy trait + structs; one carrier blanket
   trait PathStrategy { type Args<'a>: Copy; fn after_gate<C: PathNode<Self>>(…); }
   struct Sparse; struct Dense;
   impl PathStrategy for Sparse { type Args<'a> = EmitMask; … }
   impl PathStrategy for Dense { type Args<'a> = (); … }
   // Generics: `S` strategy; `E0`… child slots.
   impl<S: PathStrategy + ?Sized, E0, E1> PathNode<S> for (E0, E1)
   where E0: PathNode<S>, E1: PathNode<S> { … }
   ```

   **Required shapes:**

   | Area | Do | Don’t |
   | --- | --- | --- |
   | **Strategy forks** | Trait + variant structs + GAT `Args`; one blanket on carriers | Parallel traits per mode; Sparse×Dense×tuple tables |
   | Wait / flags | Policy on `Yes`/`No` (`WaitFlag`, `OrWith`) + blankets | `Live`×`Idle`×`Yes`×`No` / `(Yes\|No)×(Yes\|No)` tables |
   | Filter ops | RHS = `FilterOperand`; one thin op set per **local** LHS node | Get×Mut×And×Or×On product; macros to stamp the product (rule 6) |
   | DI | `ClaimMark` (Get\|Mut once) + membership; Via only if rustc forces it | Get×Mut × Provide/Inject × every slot |
   | Filter effects | Per-node descriptor + one `ApplyFilter` | Re-impl the step per AST node |
   | Path / list walk | [`CarrierDesc`] once per newtype; one `walk<S: WalkStrategy>` on tuples; leaf asks the strategy | Per-wrapper walks; `walk` + `walk_mask` + `walk_exact` copied per arity |

   ```rust
   // Required — flag policy (Rewait / OrWith)
   impl<C> WaitFlag<C> for Yes { type OnLive = Idle<C>; }
   impl<C, F: WaitFlag<C>> Rewait<F> for Live<C> { type Out = F::OnLive; }

   // Required — ops: RHS open; LHS is orphan residual (E0210 blocks
   // `impl<L: FilterOperand> BitAnd<R> for L`), not an excuse for a product table
   impl<T, R: FilterOperand> BitAnd<R> for Get<T> { type Output = And<Self, R>; … }

   // Forbidden — product matrix
   impl … BitAnd<Get<_>> for Get<_> {}
   impl … BitAnd<Mut<_>> for Get<_> {}
   impl … BitAnd<And<_,_>> for Mut<_> {}
   // …
   ```

   DI (`FromParent`): match through **membership** + `ClaimMark`. **Do not** split Get vs Mut. Slot Via (`OfProvide0` / `OfProvide1`, …) is allowed **only** as an E0119 residual when head/tail blankets overlap — document it; collapse when a non-overlapping encoding exists.

   ```rust
   // Forbidden — Get×Mut×slot
   impl FromParent<P, OfProvide0> for Get<T> where Provides = (Get<T>, R) {}
   impl FromParent<P, OfProvide0> for Mut<T> where Provides = (Mut<T>, R) {}

   // Required residual — one arm per slot for every ClaimMark
   impl<P, C: ClaimMark, R> FromParent<P, OfProvide0> for C
   where P: BeanInfo<Provides = (C, R)> {}
   ```

   **Same for filter *effects*:** policy on a descriptor, one blanket for the step — see **Filter effect descriptor**.
9. **Flat trait bounds — no projection towers; next tip via the config** — steps resolve complexity **inside traits**, with **shallow** `where` clauses (Borrowing / `Args` style). Do **not** nest `<<<T as …>::… as …>::…` projections in a step signature. The next tip of a step is the `Out` of its config and is named nowhere else.

   **A step is its config.** `CtxConfig<I>` is the one descriptor of a builder step: `type Out` is the tip after the step, `apply` makes it. A config is implemented for the concrete tip, and that one impl states every check of the step in its `where` clause and spells the next tip in `Out`, event scope included:

   ```rust
   pub trait CtxConfig<I> {
       type Out;
       fn apply(self, tip: I) -> Self::Out;
   }

   // Required — the config of `.filter`: all its checks, and the next tip
   impl<E, B, A, S, T, F> CtxConfig<Init<E, Ctx<B, A, S, T>>> for SetFilter<F>
   where
       F: HostedBy<B> + ApplyFilter<E, A>,
       A: AccSet,
       T: ContextTick + Rescope<F, B>,
       F::NextArgs: AccSet,
   {
       type Out = Init<F::NextE, Ctx<B, F::NextArgs, S, T::Out>>;
       …
   }
   ```

   The tick stays one parameter `T`: a config does not unpack `Pipe` / `MapList`; the traits that own the layout of the tick do (`PushLeaf`, `Rescope`, `EmitUnion`, `FreshInit`, …), and the config names `T::Out`.

   **Forbidden:** a trait between the builder method and the config (a step trait, `ApplyPatch`), and a seal that only moves the body of the config one trait down; `ScopeOf` or any second associated type that splits the next tip in two; stacking context lenses (`WithTick` / `WithInit` / `WithStatus` / `WithArgs`); recursive `<<<… as …>::… as …>::Out` chains in `where` or `type Out`.

   **A seal stays only where it carries something the config cannot.** `SealBuilt` has one impl per status and the message of a pipeline that is not ready. `SealForward` is what a list of children pushes each child through. Their configs are implemented over a generic context and forward to the seal (`impl<E, C: SealBuilt> CtxConfig<Init<E, C>> for SetBuilt`).

   **A config may have one impl per policy of its step, not more.** `SetFilter<F>` is implemented for a filter of the filter tree and for `Destroy::ON`, which is not an operator of that tree: one step whose policy differs by the kind of its argument (rule 8, point 4). `.try_init_state` has its own config, `SetTryInit<H>`: a step with its own checks.

   **Unit steps** (`.emit_providers()`, `.build()`) have a unit config (`SetProviders`, `SetBuilt`); a step with an argument holds it or its type (`SetMap<H>(H)`, `SetFilter<F>`).

   This was measured ([`build-cost.md`](build-cost.md)). Through a step trait, a patch, a config and a seal a step cost 10.6M instructions of `rustc` under the new solver; with the config alone 6.2M (every step 26% to 41% cheaper, whole modules 18% to 25%). Each trait between the call and its next tip is a goal and a projection over the whole pipeline type, and each projection of an impl proves that impl's `where` clauses again: that is why a step has one trait and one associated type.

   **Mandatory — no needless `<T as Trait>::Assoc`:** when `T` is a **type parameter** already bound `T: Trait` (or `T: Trait<…>`), write **`T::Assoc`** / **`T::Assoc<…>`**, not `<T as Trait>::Assoc` (e.g. `F::NextArgs`, `T::Out`, `C::Out`, `B::Ctx`, `A::Out`).

   ```rust
   // Forbidden — redundant UFCS when the bound is present (and do not put this on a step Out)
   F: ApplyFilter<E, A>,
   <F as ApplyFilter<E, A>>::NextArgs: AccSet,
   type Out = Ctx<B, <F as ApplyFilter<E, A>>::NextArgs, S, <T as Rescope<F>>::Out>;

   // Required — shallow assoc names; the next tip is spelled once, in the config
   F: ApplyFilter<E, A>,
   F::NextArgs: AccSet,
   // config: type Out = Init<F::NextE, Ctx<B, F::NextArgs, S, T::Out>>;
   ```

   **Keep** UFCS when rustc needs it: the return of a builder method (`<SetMap<H> as CtxConfig<Self>>::Out`, rule 5) and of a named operator step (`<Self as ApplyStep<O>>::Out`); projecting through an **associated type path** (`<C::Bean as BeanInfo>::State`, `<A::Set as Claim<B>>::Arg<'a>` — E0223 without the cast); or when several traits could supply the same name.

   **Mandatory — construct defaults with `Default::default()`:** when a seal / install path needs a `Default` value whose type is already fixed by the bounds (e.g. `<B as BeanInfo>::State: Default`), write **`Default::default()`**, not `T::default()` / `<B as BeanInfo>::State::default()`. The type is inferred; spelling it again is noise.

   ```rust
   // Forbidden
   FreshInit::install_default(self.tick, <B as BeanInfo>::State::default())

   // Required
   FreshInit::install_default(self.tick, Default::default())
   ```

   **Target shape** for ordinary bounds (like root `Args` + `TakeMany` / `At`):

   ```rust
   // Preferred — flat type params + short trait bounds
   impl<A0, A1, M, T> Args<(A0, A1), T> for M
   where
       M: BeanInfo,
       M: At<A0> + At<A1>,
       T: TakeMany<M, (A0, A1)>,
   {
       fn init(self, state: T) -> (A0, A1) { state.take_many() }
   }
   ```

   Builder steps (also **rule 5**): the inherent method returns the `Out` of its config; the bounds of the step are the **list of traits** in the `where` clause of that config:

   ```rust
   impl<E, B, A, S, T, X> CtxConfig<Init<E, Ctx<B, A, S, T>>> for SetEmit<X>
   where
       X: NestOk + HostedBy<B>,
       A: AccSet,
       T: ContextTick + EmitUnion<X>,
   {
       type Out = Init<E, Ctx<B, A, S, T::Out>>;
       …
   }
   ```
10. **Generic names — one letter, or letter + digit; meaning in a comment** — a type parameter is **exactly one letter** taken from the role word (`B` bean, `A` args, `S` status, `T` tick, `E` event, `H` handler, `F` filter, `N` new, `O` old, `P` path step, …). For a position in a list, **that letter + index digit(s)** only: `E0`, `E1`, `S0` (two or more characters **only** when a digit is present). On the **item** that introduces those params (struct, enum, trait, or `impl` head), a short **comment** states what each letter stands for (role word). Do not rely on multi-letter param names for readability.

   ```rust
   // Forbidden — multi-letter params; alphabet as bare arity numbering; silent letters
   impl<Bean, Args, Status, Tick, S> CtxConfig<Ctx<Bean, Args, Status, Tick>> for SetStatus<S> { … }
   impl<New, A, B, C, D, E, F, G, H, I, J, K, L> PushEntry<New> for (A, B, …) { … }
   pub struct Gate<Step, Strat, C> { … } // no comment, multi-letter names

   // Required — one letter per role; letter+digit for slots (≤ 8 — rule 11); comment maps letters
   // Generics: `B` bean, `A` args, `O` old status, `T` tick; `S` new status on the config.
   impl<B, A, O, T, S> CtxConfig<Ctx<B, A, O, T>> for SetStatus<S> { … }
   // Generics: `N` new entry; `E0`…`E7` opaque leaf slots.
   impl<N, E0, E1, E2, E3, E4, E5, E6, E7> PushEntry<N> for (E0, E1, E2, E3, E4, E5, E6, E7) { … }
   /// Generics: `P` path step, `S` strategy, `C` children.
   pub struct Gate<P, S, C> { … }
   ```

   **Forbidden:** multi-letter type params (`Bean`, `Args`, `Status`, `PrevE`, `Inner`, `Head`, `Step`, `Strat`, …); `A, B, C, D, …` solely to count slots without a role letter; one-letter params **without** a comment that names the roles. Same in docs examples and new code.
11. **Leaf list arity ≤ 8 — no long unrolled tables** — a single flat tuple (or one `impl` over that tuple) holds **at most 8** elements. Do **not** add arity-9…16 megaimpls that list `F0,H0,…,F14,H14` and one `if` per slot.

   ```rust
   // Forbidden — today’s query/run/fifteen.rs (and ten…sixteen)
   impl<F0, H0, /* … */, F14, H14> Run
       for (MapEntry<F0, H0>, /* … */, MapEntry<F14, H14>) { … }
   ```

   Past 8 items, **group** leaf tuples (rule 12). Trait recursion / one impl per **group shape**, not one impl per total length 1…16.

12. **List carriers and grouping** — a type-level list is only:

   - a **flat** tuple of opaque element generics: `(E0, E1, …)` with ≤ 8 slots, or
   - a **struct whose only payload is such a tuple**: `List` / `Leaf` / `Grow` (shared carriers below).

   **Forbidden:** recursive cons lists (`(Get<I0>, (Get<I1>, (Get<I2>, ())))`, `MapNode` / `Cons` spines) — trait solver re-proves each nest (rule 7); ad-hoc list shapes (parallel type-param bags without a tuple, parallel `F0,H0,F1,H1,…` outside entries); **`impl` heads on tuples of domain structs** (`(MapEntry<F0,H0>, MapEntry<F1,H1>, …)` — pull the element through an opaque `E0` / `N` instead).

   **Shared grouped list (reuse, not copy):** the leaf + group layout is **one common structure** for the whole crate — not a private regrouping inside `push`, another inside `build/run`, another for claims. Carriers live in `common/tuple/list.rs`; append lives in **one** `common/tuple/list.rs` (rule 13). Domain code **bounds** walk/push; it does **not** re-invent arity tables or group shapes per feature.

   ```rust
   struct List<I>(I);  // outer carrier; Items = Leaf, (List, Grow), or four Lists
   struct Leaf<I>(I);  // flat growth 0..=8 (coherence vs bare (E0,E1) ≡ (List, Grow))
   struct Grow<I>(I);  // second group 9..=15 (coherence vs reshape / List rest)

   impl<T: CarrierDesc> Walk for T where T::Inner: Walk { … }
   impl<I, N> PushEntry<N> for List<I> where I: PushShape<N> { … }
   ```

   **Grouping when length > 8** (same shared layout everywhere; `MAX_MAP_SYSTEMS = 16`):

   | Items | Shape |
   | --- | --- |
   | 0…8 | `List<Leaf<(E0,…)>>` (empty: `List<Leaf<()>>`). |
   | 9…15 | `List<(List<(E0,…,E7)>, Grow<(E8,…)>)>` — head opaque `List<H>`, rest `Grow<R>`. |
   | 16 | **Four** `List` groups of four. |

   Same idea for 10…15: fill `Grow` without a leaf longer than 8; at 16 reshape to four groups. `Run` / `PushEntry` / schedule go through **`List`**, which walks groups then leaves — not one flat 16-slot impl and not a second parallel list type.

13. **Push: Args / TakeMany shape, one module** — append mirrors root `Args` + `TakeMany`: **one** thin `PushShape` (or `PushEntry`) blanket per **shape**, with length growth in a sealed arity helper (`AddItem`, role of `TakeMany`). Do **not** split push into `leaf.rs` / `group.rs` / `wide.rs` / `add.rs` — keep the table in **`common/tuple/list.rs`**.

   ```rust
   // Required — one blanket; growth in AddItem (sealed Cap6)
   impl<N, H, R> PushShape<N> for (List<H>, Grow<R>)
   where
       R: AddItem<N>,
   { … }

   impl<N, T> PushShape<N> for Leaf<T>
   where
       T: AddItem<N>,
   { … }

   // Forbidden — MapEntry (or other domain structs) in the arity head
   impl<F0, H0, F1, H1, …> PushShape<MapEntry<F, H>>
       for (MapEntry<F0, H0>, MapEntry<F1, H1>, …) { … }

   // Forbidden — bare tuple PushShape that overlaps (List, Grow) (E0119)
   impl<N, E0, E1> PushShape<N> for (E0, E1) { … }
   ```

   **Carriers for coherence:** `Leaf` for flat 0..=8; `Grow` for the growing second group. **`AddItem` is sealed** (only lengths 1..=6) so it cannot apply to a 7-tuple and collide with the 15→16 reshape. Opaque `E0`… / `N` only — no domain type in the push arity table.

14. **Meta traits are frozen** — [`BeanInfo`], [`EventInfo`], [`ProxyInfo`] (and any trait this rule later lists) hold **only** their declared associated types / consts. Do **not** add methods, associated types, supertraits, or default bodies to them without **owner approval**. Pipeline entry and steps live on **separate** traits (`Query`, `Setup`, …; a builder step is a config, rule 5). Context tip at start lives on [`StartDesc`], not on `BeanInfo`.

   ```rust
   // Forbidden — growing BeanInfo with entry / tip spelling
   trait BeanInfo {
       type Provides; …
       fn query() -> Init<(), Ctx<Self, Live<()>, NeedInit, Pipe<…>>> { … }
   }

   // Required — meta stays data; Query + StartDesc own the tip
   trait BeanInfo { type Provides; type Injects; type Beans; type State; }
   trait StartDesc { type Ctx: Context<Bean = Self>; fn start_ctx() -> Self::Ctx; }
   trait Query { type Out; fn query() -> Self::Out; } // Out = Init<(), Ctx>
   ```

15. **One `_markers: PhantomData<…>` per struct** — unused type params share a **single** field, always named **`_markers`** (tuple inside when several params). Do not stack several phantoms, and do not name the field `event` / `_filter` / `_path` / …

   ```rust
   // Forbidden — several phantoms, or any name other than `_markers`
   struct Ctx<B, A, S, T> {
       tick: T,
       bean: PhantomData<B>,
       args: PhantomData<A>,
       status: PhantomData<S>,
   }
   struct Init<E, C> { context: C, event: PhantomData<E> }

   // Required
   struct Ctx<B, A, S, T> {
       tick: T,
       _markers: PhantomData<(B, S, A)>,
   }
   struct Init<E, C> { context: C, _markers: PhantomData<E> }
   struct MapList<N, E, S> { entries: N, _markers: PhantomData<(E, S)> }
   ```

   Marker-only ZSTs may still be a **tuple struct** whose only field is `PhantomData` (e.g. `Get<T>(PhantomData<T>)`, `SetFilter<F>`) — that unnamed field is the one phantom. As soon as the struct has a named phantom field, the name is **`_markers`**.

16. **No `unsafe`, no `Box<dyn …>`** — `unsafe` blocks, `unsafe fn`, `unsafe impl`, and `unsafe` traits are **forbidden**. **Owned** heap trait objects are **forbidden**: `Box<dyn Trait>`, `Box<dyn Trait + Send>`, and the same via type aliases or fields in `State` / tick storage. Prefer generics, enums, and trait bounds (static dispatch). Crate-level `#![forbid(unsafe_code)]` stays on.

   **No interior mutability in the library.** `Cell`, `RefCell`, `OnceCell`, `LazyCell` and `UnsafeCell` are **forbidden** in `ph_beans`; `crates/ph_beans/clippy.toml` denies them (`disallowed-types`). A write through a shared borrow would pass by the claims the pipeline checks by types and by the change count of a tracked property. Tests may use them: a test file that does says so with `#![allow(clippy::disallowed_types)]`.

   **Allowed:** temporary **borrowed** views `&dyn Trait` / `&mut dyn Trait` in inject `ArgsView` (see **Inject `&dyn`**, form `Bean::T as Trait`). Do not *own* or *store* a fat pointer; do not put `dyn` / casts in **provides**.

   ```rust
   // Forbidden
   unsafe fn poke(p: *mut u8) { … }
   struct Tick { systems: Box<dyn FnMut()> }
   struct State { draw: Box<dyn Draw> }

   // Required — typed handlers / generics (no dyn erasure in storage)
   struct WithInit<H> { handler: H } // H: Fn(…)
   // OK as a view only: ArgsView::View<'a> = &'a dyn Draw
   ```

17. **Shared bounds live on the trait head** — when every method (and the meaningful impls) need the same predicates, put them on the **trait** (`T: Bound` / `where` on the trait), not again on each `fn` and not as a copy-paste block on every impl beyond what that impl uniquely needs.

   ```rust
   // Forbidden — same bounds repeated on the method
   pub trait Update<M> {
       fn emit<Ev: Collect>(&mut self, event: Ev, injects: <M::Injects as ArgsView>::View<'_>)
       where
           M: BeanInfo,
           M::Injects: ArgsView;
   }

   // Required — bounds on the trait; method stays thin
   pub trait Update<M: BeanInfo>: Sized
   where
       M::Injects: ArgsView,
   {
       fn emit<Ev: Collect>(&mut self, event: Ev, injects: <M::Injects as ArgsView>::View<'_>);
   }
   ```

   Same for [`Tick`] / [`Setup`]: `M: BeanInfo` and `M::Injects: ArgsView` (or `Self: BeanInfo` + `Self::Injects: ArgsView` on `Setup`) sit on the trait. An `impl` only adds **extra** bounds that that impl needs (e.g. `C: Context`, `C::Tick: Drive` on `Update for Built`).

   **Runtime surface:** [`Update`] is implemented for **`Built`** only (ready tip after `.build()`). Do **not** stub `Update for Init` — `Init` is not a `Tick` (`PipelineOk`). `injects` on `emit` is the **API contract** (typed inject view for `M`); the body may ignore it until maps/module tick consume it — that is not a reason to drop the parameter or to implement `Update` on the builder tip.

18. **Systems are pure — no captures; store as `fn`, not closures** — a system (init or map) may touch **only** its resource/inject args (and return init `State`). It must **not** capture, borrow, or mutate anything from the surrounding environment. Bound is **`Fn`**, never `FnMut` / `FnOnce` with captures.

   Prefer a **function item** at the call site (`fn system(…) { … }` / `.map(system)`). That is not a style preference: a capturing closure would break a future **SIMD / packed store** of systems (uniform callable layout, no per-handler environment). Under the hood, store systems as **pure function items / `fn` pointers** (or equivalent non-capturing callables), **not** as closure objects — capturing types also slow monomorphization of long `.map` chains.

   ```rust
   // Forbidden — captures / FnMut / env mutation
   let mut n = 0;
   .map(|| { n += 1; })
   .init_state(|_| { /* reads outer local */ … })

   // Required — function item; only args (and init return) change
   fn boot(args: (&Id, &mut Keys)) -> Count { … }
   fn on_tick() { … }
   .init_state(boot)
   .map(on_tick)
   ```

19. **Do not change existing structures without prior owner approval** — public (and crate-visible API) types already in the tree — structs, enums, traits, and their **signatures** (fields, generics, associated items, inherent methods that define the shape) — stay as they are unless the **owner explicitly allows** the change first. Prefer a **new** type / leaf / view (`State<…>`, `Dyn<…>` inside `Get` / `Mut`, seal, config) beside the frozen one. That side type still uses an existing walk (rule 23). Applies in particular to [`Get`] / [`Mut`] / [`Marker`], [`BeanInfo`] / [`EventInfo`], list carriers, and other landed API. Drive-by “small” renames, extra type params, or field reshuffles are **forbidden** without that OK (stronger than taste: same bar as rule 14 for practical review).

   ```rust
   // Forbidden without owner OK — reshape a landed type
   struct Get<T, V = ()>(…);          // was Get<T>
   impl<T> Get<T> { fn as_dyn<V>(…) → … } // growing Get with cast API

   // Required — leave Get/Mut; dyn cast is attribute / Injects encoding, not a Get method
   #[inject(Draw::T as Painter)]
   .inject_resources(Draw::T)   // same claim shape as any other bean
   ```

20. **Claim wrappers use [`ClaimDesc`] — one blanket, not per-carrier walks** — a type that only **forwards** claim shape / indexes to an inner node (`Live<C>`, `Idle<C>`, and later similar carriers) **must** implement [`ClaimDesc`] (`type Inner = …`) and rely on the **shared** blankets `ClaimShape for T where T: ClaimDesc` / `Claim<B> for T where T: ClaimDesc`. Do **not** add another `impl ClaimShape for Live<…>` / `Idle<…>` (or copy-paste the same forward for each new wrapper).

   Leaves and real combinators stay direct: `()`, `Get`, `Mut`, `And`, pairs, and **`Get<Dyn<P, V>>` / `Mut<Dyn<P, V>>`** (View is `&V` / `&mut V`, not a pure forward) keep their own `ClaimShape` / `Claim` impls. An event-state claim is the same accessor on [`State`]: `Get<State<Ev>>` / `Mut<State<Ev>>`, read through the same `ClaimLeaf` descriptor as the bean (`Part = StatePart`, rule 23).

   ```rust
   // Forbidden — per-wrapper ClaimShape / Claim forward
   impl<C: ClaimShape> ClaimShape for Live<C> { type View<'a> = C::View<'a>; … }
   impl<C: ClaimShape> ClaimShape for Idle<C> { … }
   impl<C: ClaimShape> ClaimShape for NextWrapper<C> { … }

   // Required — descriptor once; blankets cover every ClaimDesc carrier
   trait ClaimDesc { type Inner: ?Sized; }
   impl<C> ClaimDesc for Live<C> { type Inner = C; }
   impl<C> ClaimDesc for Idle<C> { type Inner = C; }
   impl<T: ClaimDesc> ClaimShape for T where T::Inner: ClaimShape { … }
   impl<B, T: ClaimDesc> Claim<B> for T where T::Inner: Claim<B> { … }
   ```

21. **Domain values are structs with impls — not raw primitives, not aliases** — a value with a domain role (mask, id, index-with-meaning, status word, …) is a **named struct** (newtype). Operations are **inherent methods** (or trait impls) on that struct. Do **not** thread the raw primitive (`u128`, `u32`, `usize`, …) through the API, and do **not** hide it as `type Alias = u128` (rule 2). Call sites use the struct’s methods, not `&` / `|` / shifts on the stored bits.

   ```rust
   // Forbidden — raw word, or an alias that is still the raw word
   pub type EmitMask = u128;
   fn match_need(mask: u128, need: u128) -> bool { mask & need == need }
   const MASK: EmitMask = emit_bit_mask(E::BIT) | I::MASK;

   // Required — newtype; bits stay inside; callers use methods
   pub struct EmitMask(u128);
   impl EmitMask {
       pub const BITS: u32 = 128;
       pub const EMPTY: Self = Self(0);
       pub const fn from_bit(bit: u32) -> Self { … }
       pub const fn or(self, other: Self) -> Self { … }
       pub const fn contains(self, need: Self) -> bool { … }
   }
   ```

22. **Constants live on the type they belong to** — a `const` that states a property of a struct or trait is an **associated const** on that type (`EmitMask::BITS`, `EmitBit::BIT`). Do **not** park it as a free item beside the type (`EMIT_BITS`). A free const is only for a value that has no owning type.

23. **Never duplicate existing functionality** — this rule wins over every other rule here, including rule 19’s side-type escape. If a walk, an accessor, a view, or an operator list **already exists**, the next feature uses **that**. It does not copy the impls. It does not add a second accessor whose body only repeats `()` / [`Get`] / [`Mut`] / [`Dyn`] / [`And`].

   The operators are named **once**, on a shared descriptor ([`ClaimForm`], [`ClaimDesc`], [`CarrierDesc`], [`FilterDesc`], …). The new trait is **one blanket** over that descriptor. A claim that is an existing accessor on another referent is that accessor (`Get<State<P>>`, `Mut<State<P>>`) through one leaf descriptor.

   ```rust
   // Forbidden — operator list copied onto the next trait; a second accessor
   impl<E> StateGate<E> for () {}
   impl<E, T> StateGate<E> for Get<T> {}
   impl<E, T> StateGate<E> for Mut<T> {}
   impl<P> ClaimShape for StateGet<P> { type View<'a> = &'a P::State; }

   // Required — one descriptor, one blanket; the state claim is Get / Mut
   impl<T: LeafClaim> ClaimForm for T { type Body = (); }
   impl<E, T: ClaimForm> StateGate<E> for T where T::Body: GateParts<E> {}
   impl<P: BeanInfo> ClaimLeaf for State<P> { type Bean = P; type Part = StatePart; }
   impl<P: ClaimLeaf> ClaimShape for Get<P> { type View<'a> = &'a <P::Part as Part>::Of<P::Bean>; }
   ```

24. **A type in a signature fits on one line** — `type` aliases, associated types, and return types are a single line at `max_width` (100). If rustfmt would break the type, **do not wrap it**. Name the inner part on its owner (a descriptor associated type) until every signature type fits. A wrapped `Ctx<…>` / `Pipe<…>` / `MapList<…>` is a failed signature.

   ```rust
   // Forbidden — the type does not fit, so it was wrapped
   type Out = Ctx<
       H,
       Live<()>,
       NeedInit,
       Pipe<NoSystems, MapList<EmptySlots::List, (), ()>>,
   >;

   // Required — each type is one line; the long piece has its own name
   type Type = Pipe<NoSystems, OfConfig<EmptyMap>>;
   type Out = Ctx<H, Live<()>, NeedInit, OfConfig<NoSystems>>;
   ```

25. **`PhantomData` is only a struct field** — it records a type the struct does not store. Do **not** write `let _ = PhantomData::<T>` (or the same inside a tuple) to mark a generic as used. A parameter that appears in the signature is already used. If the body does not read it, leave it unread.

   ```rust
   // Forbidden — dummy value so a generic looks used
   fn apply(self) -> Self::Out {
       let _ = PhantomData::<H>;
       Ctx::new(…)
   }

   // Required — the parameter is named by `Out`; the body does not mention it
   fn apply(self) -> Self::Out {
       Ctx::new(…)
   }
   ```

26. **A `where` predicate fits on one line** — every predicate of a `where` clause (`T: Bound<…>,`) is a single line at `max_width` (100). If rustfmt would break it, **do not wrap it**. Split a `+` chain into one predicate per bound. Split a trait with several associated-type bindings into one predicate per binding. Name a long projection with one more impl parameter bound by an associated type (`P: Stored<Injects = Q>`, then `Q::Lent<'a>`), or move a composed bound behind a small trait with one blanket impl.

   ```rust
   // Forbidden — one predicate wrapped over several lines
   where
       for<'a> (Ix<N>, X::Slots): TakeView<
               <&'a mut R as Each<Reborrow>>::Out,
               (&'a mut Nested<P>, <P::Injects as ClaimShape>::Lent<'a>),
           >,
       F: SlotFn<&'a mut E0>
           + SlotFn<&'a mut E1>,

   // Required — each predicate is one line
   where
       for<'a> &'a mut R: Lease<(J, X::Slots), (&'a mut Nested<P>, Q::Lent<'a>)>,
       F: SlotFn<&'a mut E0>,
       F: SlotFn<&'a mut E1>,
   ```

(**Rule 23** wins: never duplicate a walk, accessor, or operator list. Rule 8: **strategy trait + generalize** — no matrices / no per-mode carrier copies. Rules 8–9: extractors + `CtxConfig` / shallow assoc. Rule 10: role names + comment. Rules 11–16: lists / push / meta / phantom / safety. Rule 17: trait-head bounds. Rule 18: pure systems. Rule 19: no silent API shape changes. Rule 20: `ClaimDesc` blankets for claim wrappers. Rule 21: domain newtypes, not raw / alias. Rule 22: consts on the owning type. Rule 24: a signature type fits on one line. Rule 25: `PhantomData` is only a struct field. Rule 26: a `where` predicate fits on one line.)

### How pieces talk

Operators use `common` and `container::bean`, and each other; every step works on the frame in `operators::pipeline`. The operators are not layered: `build` runs what `init`, `map` and `filter::event` stored, and `filter::event` forwards into a child through `build`. `common` names two status items of the operators, `Valid` and `JoinStatus`, in `Shape`; nothing else outside itself.

Operators stay thin: `impl<E, C> Init<E, C> where C: Context` (rule 9); they forward `Descriptor` from `C` and apply the config of the step (`CtxConfig::apply`) — not `WithArgs`/`WithStatus`/`WithTick`.

---

## Modules (DI)

A **module** is a bean with a pipeline: it implements `Setup`. The derive does not say it.

| Attribute | Role |
| --- | --- |
| `#[provide(…)]` | Beans this module owns / exposes downward. |
| `#[inject(…)]` | Beans taken from the parent (or the parent’s inject/provide surface). |

### Derive — only meta traits

Proc-macro / derive (when owner-allowed under rule 6) **emits only** these trait impls. Nothing else.

| Target | Emitted | Not emitted |
| --- | --- | --- |
| **Module** | [`BeanInfo`], one [`At`]`<P>` per entry in `Beans`, one [`Applies`]`<O>` per operator in `#[operators(…)]` | `Query`, `Setup`, `StartDesc`, `Module`, `FromParent`, pipeline steps, … |
| **Operator** (`#[config(type = operator)]`) | [`BeanInfo`] with `Provides = ()`, `State = NoState`, and the use list from `#[inject(…)]` as `Injects`; one [`At`]`<P>` per used bean; [`Applies`] for its own `#[operators(…)]` | `Operator` (the pipeline is the author's `impl Operator`), the trait that names it, pipeline steps |
| **Event** | [`BeanInfo`] + [`EventInfo`] (`Parents`, `ON`); if `proxy = …`, also the proxied link (see **Proxy**) | same exclusion |
| **Proxy** (`#[config(type = proxy)]`) | [`BeanInfo`] + [`ProxyInfo`] (+ `At` for its `Beans` / provides) | bare inject of the proxy; pipeline steps |

Manual impls in the prototype must match this surface so derive is a drop-in.

**`BeanInfo` (module):**

| Assoc | Source |
| --- | --- |
| `Provides` | ordered list from `#[provide(…)]` — **concrete beans only** (no `dyn` / cast forms) |
| `Injects` | ordered list from `#[inject(…)]` — **concrete bean keys** (a cast `Bean::T as Trait` still records `Bean`, not the trait; see **Inject `&dyn`**) |
| `Beans` | **`Provides` then `Injects`** (stable concat of concrete keys). |
| `State` | module’s owned state type (field / attribute as the derive defines) |

**`At` (module):** for each concrete `P` at position `n` in `Beans`, emit `impl At<P> for Module { type Ix = IxN; }`. Membership for claims is `Provides ∪ Injects` (a cast inject still requires the parent to provide/inject that concrete `Bean`). Duplicate concrete `P` is a derive error.

**Event:** emit `BeanInfo` (typically empty `Provides` / `Injects` / `Beans` unless the event also declares them) + `EventInfo { type Parents = … }` from the event’s parent attribute(s). `const ON` stays the default on [`EventInfo`]. Do **not** generate `At` for an event unless that type has a non-empty `Beans` (same rule as modules).

```rust
// Module — derive emits only:
impl BeanInfo for App {
    type Provides = (Get<Logic>,); // #[provide(Logic::T)]
    type Injects = ();
    type Beans = (Get<Logic>,); // Provides ++ Injects
    type State = …;
}
impl At<Logic> for App {
    type Ix = Ix0;
}

// Event — derive emits only:
impl BeanInfo for Update { type Provides = (); type Injects = (); type Beans = (); type State=ph_beans::NoState; }
impl EventInfo for Update {
    type Parents = (); // or (Main,) / (Main, Other)
}
```

**Operator:** `state = …` and `#[provide(…)]` beside `type = operator` are derive errors: an operator has no slot in the bean that applies it. [`Applies`]`<O>` is the declaration of an operator on a bean, as [`At`]`<P>` is the declaration of a held bean; `BeanInfo` has no list of operators.

**`#[alias]` is not a derive.** It is an attribute on a trait the author of an operator writes in the simplest form (`fn fade(self) -> Fade { Fade }`). It rewrites each method into the rule 5 shape (`-> <Self as ApplyStep<Fade>>::Out where Self: ApplyStep<Fade>`) and implements the author's own trait for `Init<E, C>`. It implements no trait of the library.

**Forbidden for derive:** impls of `Query`, `Setup`, `Operator`, `Tick`, `StartDesc`, `Module`, `FromParent`, `Claim`, step traits, or any other non-meta API. Those stay hand-written blankets / user code.

### Proxy

A **proxy** is a thin bean wrapper around another bean (often an event). Declare the proxy type, then point the target at it. Derive name in examples may be `Component` / `Module` — the contract is `#[config(type = …)]`.

```rust
#[derive(Component)]
#[config(type = proxy)]
#[provide(/* proxy-owned surface */)]
struct Update;

#[derive(Component)]
#[config(type = event, proxy = Update::T)]
struct GameTick; // event (or other bean) wrapped by Update
```

| Piece | Role |
| --- | --- |
| `#[config(type = proxy)]` | This type **is** a proxy. Emits [`BeanInfo`] + [`ProxyInfo`]. May `#[provide]` / `#[inject]` like a module surface. |
| `proxy = Update::T` on the target | Target bean/event is **proxied by** `Update`. Marker strength follows `T` / `MUT`. |
| [`ProxyInfo`] | Meta (rule 14): data-only link proxy ↔ target(s). Exact assoc names TBD with owner; do not grow without OK. |

**Rules:**

1. **Cannot inject the proxy alone** — `Update::T` / `Update::MUT` as a claim / `#[inject(Update::…)]` / `.inject_resources(Update::T)` is a **compile error** (Descriptor / `FromParent` / claim gate). The proxy is not a free-standing inject key.
2. **Inject the target → proxy comes as wrapper** — injecting the ordinary proxied bean (`GameTick`, …) **defaults** to injecting through its proxy: the claim/view is a **wrapper** (proxy around the bean), not a bare target-only slot. Call sites still name the **bean** (`GameTick::T`), not the proxy.
3. **Target sees proxy providers** — a bean that has a proxy has access to that proxy’s **`Provides`** (union into the target’s usable surface / `At` membership for those beans), as if the proxy’s provides were available while working under the target.
4. **Emit from proxy → bean** — from the proxy you can **reach the proxied bean via emit** (proxy emit / schedule path activates the target). Exact emit sugar stays on the emit / event channel; the proxy does not replace `EventInfo::Parents`.

```rust
// Forbidden — inject proxy by itself
#[inject(Update::T)]
.inject_resources(Update::MUT)

// Required — inject the bean; proxy wraps by default
#[inject(GameTick::T)]   // wrapper: Update around GameTick
.inject_resources(GameTick::T)

// Target may use beans from Update’s #[provide(…)]
// From Update’s pipeline / emit path → activate GameTick
```

**Not a reshape of [`Get`] / [`Mut`]** (rules 19): another view is a **leaf** inside them (like `State` and `Dyn`), not new params on `Get`/`Mut`.

### Inject from the parent surface

A child may inject anything that appears in the parent’s **injects or provides**. The parent does not have to re-list every transitive bean for the child if it already holds it.

```rust
#[derive(Module)]
#[inject(Logic::MUT)]
struct Render;

#[derive(Module)]
#[inject(App::T)]
#[provide(Render::T)] // provide is support-only for the child graph
struct Logic;

#[derive(Module)]
#[provide(Logic::T)]
struct App;
```

Tree: `App` → `Logic` → `Render`. `Render` injects `Logic::MUT`; `Logic` injects `App::T` and provides `Render`.

### `FromParent` impl style

Compile-time “child may take this claim from parent” is **`FromParent`** (and `Module`). Use **`Provided`** (bean and access of an entry; the one list of `Get` / `Mut`) + membership on `Provides` / `Injects` — **not** Get×Mut×slot. `OfProvide0` / `OfProvide1` (and inject twins) are **E0119 residuals** only (head vs tail Via); collapse further if a non-overlapping encoding appears (rule 8).

### `T` vs `MUT`

Markers on provide/inject may be `T` (shared / immutable) or `MUT` (exclusive). `Provides` is always a list: one provide is `(Get<P>,)`, and the length-1 child check (`OfProvide`) reads that form. One inject stays the bare claim. A bean provided as `::T` is made by `init` and never changes: neither a child nor a system of the module takes it as `MUT`. A bean provided as `::MUT` can be taken as `T` or as `MUT`. Every provide carries a marker; there is no bare form. One descriptor names the entry (`Provided`: bean and access `Shared` / `Exclusive`), and `Allows` is the one rule: `Exclusive` hands out either access, `Shared` hands out `Shared`.

- An immutable provide (`::T`) may be injected as an immutable bean.
- Injecting `::MUT` against an immutable type / provide is a **compile error** (Descriptor / trait gate on that attribute use).
- Cast injects use the same markers on the **concrete** side: `Draw::T as Trait` / `Draw::MUT as Trait`.

```text
#[provide(Render::T)]   // OK as T; may be injected immutably
.inject(X::MUT)         // on an immutable X → error
```

### Inject `&dyn` (not in provides)

**`dyn` / cast forms do not appear in `Provides`.** Parents expose **concrete** beans only. The cast is declared on **inject**. The claim stays the ordinary concrete bean — **not** `Get::as_dyn` / a special claim API.

**Under the hood — only the final argument is `&dyn`.** Same model as ordinary Rust unsizing: the value is a concrete struct; the callee parameter is the trait object. Coercion happens at the call boundary, nowhere else (no stored fat pointer, no claim wrapper at the inject site).

```rust
trait Platform {}
struct Unix;
impl Platform for Unix {}

fn process(platform: &dyn Platform) { /* … */ }

fn main() {
    let platform = Unix;
    process(&platform); // concrete in; &dyn only on the parameter
}
```

Mapped onto beans: `Draw` is `Unix`; `Painter` is `Platform`; the system / init fn is `process`. Claim and storage stay `Draw`. **`ArgsView` is the only place that becomes `&dyn Painter` / `&mut dyn Painter`.**

**Declare the view on inject; inject the bean normally:**

```rust
#[config(type = dynamic)]
trait Painter { fn paint(&self); }

impl<'a> DynObject<'a> for dyn Painter { type Obj = dyn Painter + 'a; /* … */ } // derive

struct Draw;
impl Painter for Draw { … }

#[inject(Draw::T as Painter)]   // ArgsView → &dyn Painter (final arg only)
struct Ui;

fn boot(view: &dyn Painter) { view.paint(); } // like process(&dyn Platform)

// Call site — same claim as any other bean (Get/Mut unchanged, rule 19)
.inject_resources(Draw::T)      // concrete Draw, like `let platform = Unix`
.init_state(boot)               // framework passes &Draw as &dyn Painter
```

| Side | Form | Meaning |
| --- | --- | --- |
| Provide | `Draw::T` | Concrete only. **No** `as` / `dyn` in provides. |
| Inject attr | `Draw::T as Painter` | Same bean key `Draw`; **only** `ArgsView` / system arg is `&dyn Painter` (`::MUT` → `&mut dyn Painter`). |
| Claim / `.inject_resources` | `Draw::T` / `Draw::MUT` | **Ordinary** marker — same shape as `Keys::T`. **No** `.as_dyn(…)`. |
| Trait | `#[config(type = dynamic)]` → `DynObject` | Allows `… as Painter`. |

**`DynObject` — the one impl of a dynamic trait:** it marks the trait as injectable and names its object for a borrow (`type Obj = dyn Trait + 'a`, two one-word functions). No other helper sits on it. Unannotated traits cannot appear after `as`.

**Type-level (derive / encoding):** `Injects` may record the cast (e.g. `Get<Dyn<Draw, dyn Painter>>`, the leaf inside the accessor as `Get<State<Draw>>` is, **inside** assoc types) so `ArgsView` resolves to `&V`. Users never construct that at the call site — they keep writing `Draw::T`. `At` / `FromParent` / `Beans` / live claim stay **`Draw`**. **Do not** add methods on [`Get`] / [`Mut`] / [`Marker`] for the cast (rule 19). **Do not** put `Dyn` on filter ops until a `.filter` cast is required.

**Why `&dyn Trait` only on the arg:** under a cast inject, system / inject `ArgsView` is `(&dyn Painter, …)` — the the final argument. Simple monomorphized paths **inline** — [`ph_test_asm`](../../../../crates/tests/ph_test_asm) `assert_no_virtual_calls()` on release probes. Not `Box<dyn>` (rule 16).

```rust
AsmTester::new("dyn_inject_probe.rs")
    .function("on_tick")
    .hot_loop(|hot| {
        hot.assert_no_virtual_calls();
    });
```

| Surface | Type-level |
| --- | --- |
| `#[inject(Draw::T as Painter)]` | `Injects` encodes cast; bean key `Draw` |
| `.inject_resources(Draw::T)` | same claim API as any bean |
| `ArgsView` (cast inject) | `&dyn Painter` / `&mut dyn Painter` |

**Forbidden:**

```rust
#[provide(Draw::T as Painter)]
#[provide(dyn Painter)]
#[inject(dyn Painter::T)]
Draw::T.as_dyn::<dyn Painter>()     // not a claim API; dyn only on ArgsView
impl Get<T> { fn as_dyn… }          // do not grow Get — rule 19
struct Get<T, V>(…);                // reshape Get
struct State { p: Box<dyn Painter> }     // rule 16
```

**Current slice.** `Injects = Get<Dyn<P, V>>` / `Mut<Dyn<P, V>>` is lent as `&V` / `&mut V` (`ClaimShape::Lent`): the caller passes its concrete value to `Run::init` / `Run::emit`, and that call coerces it, so any implementation of the trait can be lent. A claim is module-aware: `Claim<B>` reads the module's entry for the bean (`Holds<P>::Entry`: `B::Beans` at `At::Ix`). The entry is a `Provided` like any other: `Get<P>` and `Mut<P>` borrow part `K` of the slot (`Target = K::Of`, index `Pick`), and `Get<Dyn<P, V>>` / `Mut<Dyn<P, V>>` borrow the view the caller lends, whole (`Target = V`, index `Lent`); they name no access, so no `Provides` list takes them. The accessor says only how the caller lends the view. `Seen<'a>` is that borrow; `Arg<'a>` is what the system takes, through `DynObject<'a>`: a sized value as it is, a trait object as `dyn Trait + 'a`. No trait exists for `Dyn` alone. `.inject_resources` takes the ordinary claim and knows nothing about `dyn`; `P::T` and `*P::T` read a `Dyn` entry alike. A system is written `fn f(p: &mut dyn Trait)`, whose type is `&'a mut (dyn Trait + 'a)`. A generic `V` cannot name `dyn Trait + 'a` on stable, and nothing generic can shorten the object behind `&mut`, so the trait object states it once in **`DynObject<'a>`** (`type Obj = dyn Trait + 'a` and two one-word functions). The derive of a `dynamic` trait writes it; it is also the mark that the trait may be injected (the earlier `DynView` marker is removed). Tests: `tests/crates/ph_beans/dyn_view.rs`, probe `probes/dyn_inject.rs` (no virtual call).

Derive still emits only `BeanInfo` / `At` / `EventInfo` / `ProxyInfo` as listed, plus the **`DynObject` impl** for `#[config(type = dynamic)]` traits (and cast encoding in `Injects`).

---

## Shape (query operators)

Operators always take two type parameters:

```text
{Operator}<E, C>
```

| Param | Meaning |
| --- | --- |
| `E` | Current event scope (linear inverted spine — see Operator `E`). |
| `C` | Context implementing `Descriptor` (bean, args, tick, status). |

Examples: `Init<E, C>`, `Map<E, C>`, `Built<E, C>`. Prefer a **linear** `Ctx<Bean, Args, Status, Tick>` over recursive operator nesting.

## Operator description (`OpDesc`)

**Provides (current slice):** `ProvidesDesc` computes marker validity and read-only validity together through `Shape<ProvideOf>`. The existing flat tuple walk combines both statuses; no second validation walk is added. Leaf facts come from `Provided::Access` and its `Keeps` policy: `Shared` is valid for both checks, `Exclusive` only for markers, and `Unmarked` for neither. `Dyn` uses this same path through its `Unmarked` access. Metadata does not require `Default` or `At`; `StateOf` remains the separate type map that constructs slot types. The descriptor's default mode exposes even invalid statuses, while existing access policies consume the appropriate status for storage or shared forwarding. `Marked`, `ReadOnly`, `MarkOf`, and `ReadOf` are removed. Storage keeps error 5, shared forwarding error 7, and filter evaluation error 10; the latter still checks at evaluation, so empty filter blocks remain discardable.

Operators also carry a **local** description trait for errors that are about the operator itself (before or besides the pipeline `Descriptor`). Same pattern as `Descriptor::Status`: named status types + `OpOk` / refuse the next step on the bad line.

```rust
pub trait OpDesc {
    type Status; // Valid | ErrDuplicateResource<T> | ErrConflictAccess<T> | …
}
```

Pipeline `Descriptor` remains the channel for the whole tip. `OpDesc` is the per-operator lens (claim list for `.inject_resources`, map args, …). A step may update both; module wiring always re-checks level 2.

**Same Status mechanism as the pipeline descriptor:** assemble claims → set a **named** `Status` (optionally parameterized by the bean, e.g. `ErrDuplicateResource<Id>`) → `.inject_resources` (and other gated steps) require `Status: OpOk` → compile error on that call, with the bean type visible in the diagnostic. Duplicates and `T`+`Mut` conflicts use this one pattern; only the status type differs. Missing beans use level 2 (`At` / `ClaimOn`) on the **same** `.inject_resources` line.

| Claims | Meaning | Example status |
| --- | --- | --- |
| `PointX::T & PointY::Mut` | different beans | `Valid` |
| `PointX::T & PointX::T` | duplicate shared | `ErrDuplicateResource<PointX>` |
| `PointX::T & PointX::Mut` | shared + exclusive on one bean | `ErrConflictAccess<PointX>` |

Without specialization, `A & A` (or `T & Mut` of the same bean) may still type-check at the `&` itself; the Status gate fires on **`.inject_resources`** (requires `OpOk`). Prefer parameterizing the error by the bean so the message names the field (`ErrConflictAccess<PointX>`).

### Two validation levels

| Level | When | What |
| --- | --- | --- |
| **1 — claim shape** | `.inject_resources(…)` | Duplicates, `T`+`Mut` on one bean, empty where forbidden → `OpDesc::Status` / no `OpOk` on that line. |
| **2 — module surface** | same `.inject_resources(…)` under bean `B` | Every claim covered by `B`’s **Provides ∪ Injects** (`At` / `ClaimOn`). Missing → error on the method bound. |

Checked with rustc: both levels work on the **same** call.

**Level 1 — bad claims** (`.inject_resources` requires `Status: OpOk`):

```text
error[E0277]: duplicate resource claim: `ErrDuplicateResource<Id>`
  --> … .inject_resources(Id::T & Id::T)
   = note: Id was claimed twice

error[E0277]: operator invalid: Status=`ErrConflictAccess<PointX>`
  --> … .inject_resources(PointX::T & PointX::Mut)
   = note: cannot claim T and Mut for the same bean
```

**How level 1 is computed (current slice):** bean equality is read from the module's slots. `Claim::Indexes` names a slot, an access (`Shared` / `Exclusive`) and a bean per leaf; `Marks` walks that tree over four slot marks (`Free` / `Taken<A>`), and `Meets` gives the status of a second claim on one slot: the same access is `ClaimError<T, 1>`, shared with exclusive is `ClaimError<T, 2>`. `.inject_resources` reads it through `OpDesc<B>::Status: OpOk`. The same walk computes `OpDesc<B>::Writes`: `Yes` if any leaf requests exclusive access, otherwise `No`. It reads the requested access even when a conflict retains an earlier slot mark; write effects do not change the first-error status.

**Replacement status (current slice):** `InjectDesc<A, R>: OpDesc<B>` combines the incoming claim status with the previous active set's write effect. `A: AccSet` projects `Live<C>` to `C` and `Idle<C>` to `()`, so a wait removes previous claims from this check. `Writes = No` permits replacement; `Writes = Yes` gives `FilterError<2>` for any replacement, including an empty or unrelated set. The first incoming `ClaimError` takes priority over `FilterError<2>`. The step checks only the resulting `Status: OpOk`; there is no separate `AllowInjectResources` gate or second shape walk. The descriptor's `Writes` describes `R`, and replacing args preserves the pipeline phase (`NeedInit` or `NeedBuild`).

**Level 2 — claim not in Provides/Injects** (`Claim<B>` / `At`):

```text
error[E0277]: the trait bound `App: At<Other>` is not satisfied
  --> … .inject_resources(Other::T)
note: required for `Get<Other>` to implement `ClaimOn<App>`
```

Happy path:

```rust
// Level 1 + 2 OK — distinct beans on App’s At / Provides surface
App::query()
    .inject_resources(Id::T & Keys::Mut) // OpDesc::Status = Valid; Claim<App>
    .init_state(|(id, keys)| keys[id])
    .build();
```

### Universal impls via traits (not per-pair tables)

`Claim`, `ClaimOn`, `ArgsView`, accessor claim/drop, and similar checks are written **generically over traits**, the same way `Accessors` rules compose — not as a closed table of every pair shape.

Prefer:

```rust
impl<B, A0, A1> Claim<B> for (A0, A1)
where
    A0: Claim<B>,
    A1: Claim<B>,
{ /* Indexes = (A0::Indexes, A1::Indexes) or flattened */ }
```

over enumerating

```rust
impl<B, P0, P1> Claim<B> for (Mut<P0>, Get<P1>) where B: At<P0> + At<P1> { … }
impl<B, P0, P1> Claim<B> for (Get<P0>, Mut<P1>) where … { … }
// … every Get/Mut combination
```

Leaves (`Get<P>`, `Mut<P>`) carry the `B: At<P>` bound once; tuples/lists only require “each part implements `Claim` / `ArgsView` / …”. Dup and `T`+`Mut` conflict Status similarly compose over trait predicates on the claim set. That keeps arity and marker mixes open without specializing every `(Mut<_>, Get<_>)` line.

## Descriptor

```rust
pub trait Descriptor {
    type Status;    // Valid | warning | blocking — entire pipeline
    type Accessors; // type-level set of live accessors (Get/Mut, …)
}
```

Operators forward pipeline status from context. `setup` → `impl Tick` gates on:

```rust
where <Tip as Descriptor>::Status: PipelineOk<Tip>
```

### Status

| Kind | Examples | Result |
| --- | --- | --- |
| Ok | `Valid` | Compiles. |
| Warning | `WarnUnusedArgs`, … | Compiles + rustc warning on `.build()`. |
| Blocking | `NeedBuild`, `NeedInit`, `ErrInitAlreadySet`, `ErrBadEvent`, `ErrNeedWaitFilter`, `ErrTooManySystems`, … | Compile error. |

Warnings: specialized `#[deprecated]` `.build()` when `Status` is a warning type. `on_unimplemented` is for errors only.

### Accessors

`Descriptor::Accessors` is the **live** type-level set of resource markers along the chain (`()`, `Get<T>`, `Mut<T>`, tuples). Same composition style as `Claim`: trait-recursive, not a closed table of every `(Mut<_>, Get<_>)` pair.

**Frozen — `Get` / `Mut` / `Marker`:** these types and their public signatures **do not change**.

```rust
pub struct Get<T>(PhantomData<T>);
pub struct Mut<T>(PhantomData<T>);
pub trait Marker: Sized {
    const T: Get<Self>;
    const MUT: Mut<Self>;
}
```

No extra type params, no new fields, no rename (`Get<T, Dyn<…>>`, …). A view is a leaf inside the accessor, as `Get<State<T>>` and `Get<Dyn<T, V>>` are (owner-approved). Features that need another view use **`#[inject(Bean::T as Trait)]`** + normal `Bean::T` claims (see **Inject `&dyn`**), not methods or extra params on `Get`/`Mut`. Covered by **rule 19**.

**Model: persist + explicit wait.** Live claims survive a plain `.filter`. A scan such as `Main::ON[Keys::MUT]` **clears** that `Mut` claim: the change it looks for is written before it. Read/read under different filters stays allowed.

#### `.inject_resources` (replace, not append)

One method: **`.inject_resources(A::T & …)`** (markers combined with `&`; single method, replace semantics).

Both classes of claim error can surface **on this call** (different channels, same span):

| Problem | Channel | Typical diagnostic |
| --- | --- | --- |
| Missing bean (not in Provides ∪ Injects) | Level 2: `Claim<B>` / `At` / `ClaimOn` bound on `.inject_resources` | `App: At<Other>` not satisfied |
| Duplicate / `T`+`Mut` inside the argument | Level 1: `OpDesc` Status (`ErrDuplicateResource<T>`, `ErrConflictAccess<T>`) — method gated on `OpOk` | Status name with bean type |

- The call **redefines** the resource set for the next `map` / step: it replaces the previous `.inject_resources` argument entirely; it does not accumulate with prior calls.
- **Before** replace: the new set is checked against **still-live** claims from earlier in the chain. If `Accessors` still holds `Mut<T>` and the new `.inject_resources` touches `T` again without a wait — refuse on that line.
- **After** a successful `.inject_resources(…)`: `Accessors` becomes that new set (replace).

**API shape (rules 5 + 9):** the config `SetArgs<R>`; inherent `.inject_resources` returns `<SetArgs<R> as CtxConfig<Self>>::Out`. Do not write `Init<E, Ctx<B, Live<R>, S, Pipe<I, L>>>` (or `C::With<…>`) on the inherent signature.

#### Ops (traits, not per-pair tables)

| Op | When | Effect on `Accessors` |
| --- | --- | --- |
| `ClaimAcc<…>` | successful `.inject_resources(…)` | Replace live set with the argument (after conflict check vs prior live claims). |
| `WaitAcc<…>` | wait filter naming `Mut<T>` (or `Get` if needed) | Drop that live claim **before** the next `.inject_resources`. |
| plain `.filter` | no wait | **Unchanged.** |

#### Lattice / conflict rules

| Prior live | Next `.inject_resources` | Result |
| --- | --- | --- |
| `Get<T>` | again includes `Get<T>` | OK (parallel reads). |
| `Mut<T>` | any use of `T` without wait | Hard refuse (no `…Allowed` impl) + pipeline `Status = ErrNeedWaitFilter` (bean-parameterized when useful). |
| `Mut<T>` cleared by wait | `Get<T>` / `Mut<T>` under the new filter | OK — set redefined by the new `.inject_resources`. |

**Right line:** primary diagnostic on the offending `.inject_resources(…)`. Pipeline `Status` is the backup so `PipelineOk` still fails with a named status if reached.

**Vs `OpDesc` / `Claim`:** the `.inject_resources` argument is the full claim set for this step (`OpDesc` / `Claim<B>`). After success, `Accessors` holds that same set as live for filter / parallelism checks. Level 2 `At` / `ClaimOn` unchanged.

## Context

```rust
pub trait Context: Descriptor {
    type Bean;              // mandatory
    type Args;
    type Tick: ContextTick; // systems live here
}

/// Empty tip for `Query` — tip type is the context descriptor, not BeanInfo.
pub trait StartDesc: Sized {
    type Ctx: Context<Bean = Self>;
    fn start_ctx() -> Self::Ctx;
}
```

### `ContextTick` layout and caps

Systems are stored **only** on `Context::Tick` (not on operators). Layout:

| Slot | Role |
| --- | --- |
| **Init** | At most one: `NoSystems` → `Sys<B, A, H>` via `init_state`. Outside the map cap. |
| **Maps** | `.map` entries live in the **shared** `List` / `Leaf` / `Grow` carriers (rules 11–13): leaf ≤ 8, groups past 8 (9 → 8+1, 16 → four groups). Push is one `common/tuple/list.rs` table; `Run` / schedule reuse that `List` — not a private flat 16-slot table. |

```text
Ctx<Bean, Args, Status, Tick>
                         │
                         └─ Tick = (InitSlot, MapList)
                              InitSlot: NoSystems | Sys<B, A, H>
                              MapList:  List<Leaf<…>> → (List, Grow) → four Lists
                                        // NOT cons spines; NOT MapNode; NOT MapEntry arity heads; NOT push/*.rs split
```

Push / run / schedule go through the **shared `List`** (groups then leaves — rules 11–13). Cap refusal stays at total length 16. Do **not** encode capacity as `room_*`, arity-9…16 megaimpls, domain structs in push heads, or a second list layout beside `List`/`Leaf`/`Grow`.

**Hard cap:** at most **`16` map systems** per pipeline tip.

```rust
pub const MAX_MAP_SYSTEMS: usize = 16;
```

The 17th `.map(…)` does **not** get a push impl. Pipeline (or OpDesc) `Status` becomes a named blocking error, e.g. `ErrTooManySystems`, gated like other Status failures so the diagnostic lands on that `.map` line:

```text
error[E0277]: at most 16 map systems are supported (Status = ErrTooManySystems)
  --> … .map(|..| { … })
   = note: MAX_MAP_SYSTEMS = 16; split the pipeline or drop a map
```

Prefer `on_unimplemented` / `PipelineOk` (or `OpOk`) naming `ErrTooManySystems` and the cap — same Status channel as `NeedBuild` / `ErrInitAlreadySet`. Counting is type-level (length of `MapList`); no runtime check.

Init remains a separate single slot: a second `init_state` is still `ErrInitAlreadySet`, independent of the map cap.

## Setup and per-module tick

`setup` runs the builder (query → `.inject_resources(…)` / `init_state` → build). The built pipeline holds **only systems**. `Module::init(injects)` (`Run`) makes an **instance**: the module state and the provided states. Deferred events wait in the state of their scope event, which is one of those provided states. One pipeline can run several instances.

State init on the builder is `.init_state(…)`, or `.try_init_state(…)` for a function that can fail: it returns `Result<_, ErrorCode>` over the value of the state. A default state is `.init_state(|_| Default::default())` — there is no separate default step. `Run::init` returns `Result<Owned<…>, ErrorCode>`; the code is the application's, and the library passes it through.

**State and resources (current slice):** beans are zero-sized types. Each provided bean lives in a [`Slot`](crate::Slot)`<P> { bean, state }`. `Id::T` / `Id::MUT` lend `&Id` / `&mut Id` (the bean), `*Id::T` / `*Id::MUT` lend `&Id::State` / `&mut Id::State`. The part is chosen by the claim (`ClaimLeaf::Part`: `BeanPart` / `StatePart`, index node `Pick<Part, Ix<N>>`), not by the view type. An event is a bean like any other: `*Update::MUT` is the state in `Update`'s slot. An inject is the parent's slot: the caller lends `&Slot<P>` for `Get<P>` and `&mut Slot<P>` for `Mut<P>` (`ClaimShape::Lent`). `Provides` lists concrete beans, each under a marker (`Get<P>` / `Mut<P>`; `Provided` names the bean and the access). A bean with no marker is rejected (`PipelineError<5>`). A bean under `Get` is made by `init` and never changes: the module keeps its slot `Frozen` and lends it shared only, so `Mut` of it is `PipelineError<4>`. Every list goes through one shared walk, `common::tuple::each::Each<F>` (values) beside `common::tuple::each::Shape<F>` (types): `StateOf` names the tuple of owned slots (`Stored::States`, bean and state created with `Default`), `Borrow` splits it into held borrows, `Reborrow` lends those borrows to one system. `.init_state` stores the init function with its live claim. `Run::init(injects)` creates the owned states, runs that function once over the owned borrows plus the inject view, then makes the children, and returns the instance, or the code of the init that failed. On `emit`, the inject view is appended after the owned borrows (`Join`, through `AddItem`), and each `.map` handler takes the view of the claim that was live at its `.map` call: `Claim::Indexes` walks that tuple with `TakeView` / `Take`. A handler with no claim takes `()`.

A bean without state names `NoState` in `BeanInfo::State`. It has no public constructor and no `Default`, so no init function can return it: `.init_state` on such a module is `PipelineError<9>` (`InitOf<S>`: the init function returns the state of its module, nothing else), and `.build()` installs the library's `NoInit` in the init slot (`SealBuilt` on `Ctx<_, _, NeedInit, _>` with `State = NoState`). A module with any other state is not built without `.init_state` (`NeedInit`). The slot of a provided bean starts from `Blank`: `Default` of the state, or the library's `NoState`.

Every state goes through `StateValue`, the read-only trait: `Value` is what the init function returns, `Read<'a>` is what a read gives, `new_value` makes the state of a new instance and `get_value` reads it. A state that is kept also implements `StateValueMut`: `value_ref`, and `value_mut`, the one way to write it. `BeanInfo::State` is bounded by `StateValue`. Three types of the library implement it, and every resource does (see Resources below). `Persist<T>` and `Virtual<T>` take a property, `T: Property`; `Value` is that property and `Kind` its kind. `Persist<T>` is a wrapper that holds the `T` and its write count, and lives in the slot: `Read = &T`, `new_value` runs the init function, `get_value` lends the kept value; it implements `StateValueMut`. `Virtual<T>` holds nothing: `Read = T`, `new_value` runs nothing and `get_value` runs the init function; it is read-only. `NoState` is its own value. A slot is `Slot<P> { bean, state: P::State }`. A claim reads a part of it through `Part<P>`: `BeanPart` gives the bean, and `StatePart` gives `&Value` / `&mut Value` through `StateValueMut`, so `*Id::T` is still `&T` for `Persist<T>` and is not implemented for a state that is not kept. The init system has one method, `InitSys::make`, which runs the function and gives `Result<Value, ErrorCode>`: a function stored by `.init_state` gives `Ok` with no test, one stored by `.try_init_state` (wrapped in `Try<H>`) gives what it returns. `Run::init` passes it to `new_value` and `Run::value` to `get_value`. `StateValue::TryInit` is the status of `.try_init_state` for a state: `Valid` for a kept one, `PipelineError<9>` for `Virtual`, whose function runs on every read and cannot fail (`TryInitOf`). `InitOf` is the gate of `.init_state`: what the function returns is `StateValue::Value` of the module state (`PipelineError<9>`).

A filter bean is a bean whose state holds a property with `Value = bool` that implements `Filter` (`impl Filter for Alive {}`); being a filter is declared, not inferred from `bool`, and no operator marks it. In a filter the leaf `Get<P>` has the body `Asks<P>` (`NodeForm`): the bean is asked. `Passes<B, R>` reads a filter over the borrows of module `B`, as a blanket over the bodies (rule 23): `ASKS` says whether the filter asks a bean, and `passes(mask, res)` evaluates events and beans together. A filter that asks no bean is decided at build time as before (`const { F::Against::<E>::MATCHES }`): a miss is deleted and a hit is a direct call. One that asks a bean is evaluated whole at run time over the constant mask of the emit, because a `!` over a bean cannot be folded at build time; `WalkStrategy::open` of the direct emit chooses with `if const { F::ASKS }`. The bean is read through the mechanism of `.forward`: `Child::ask` takes the node and the injects of the bean out of the parent's borrows and asks its pipeline for the value (`Drive::value`), so a `Virtual<Alive>` runs its init function and a `Persist<Alive>` lends what its slot holds; the filter reads `get_value` of the property. The block names the module (`Block<F, B, C>`), which is how a filter finds the parent of the bean it asks. A filter bean named with `T` is read-only by types: `ProvidesDesc::ReadStatus = Valid` says that every provide is shared, and its injects must have `OpDesc<B>::Writes = No`. The descriptor exposes the write effect computed alongside the claim status by `Marks`; no second walk over the index tree is needed. A bean that cannot be asked is `PipelineError<10>`.

**Scans of changes.** `X::MUT` in a filter (also `*X::MUT` and `Mut<Dyn<X, V>>`) has the body `Scans<X>`: it passes when `X` changed since a scan of it last looked. The state counts its writes: `Persist<P>` of a tracked property (`P::Track = Yes`) keeps a `Version` (`u32`, wrapping, compared for equality) beside the value, and every lend for writing (`value_mut`, the one way to write it) moves it on, so taken for writing means changed. It also keeps the version its last scan saw: one cursor per bean, beside the count. An untracked property (`Track = No`) keeps both zero-sized (`Counts::Counter = ()`). `TrackedState::scan(&mut self)` compares the two and moves the cursor. So the first scan that reaches a change takes it: another scan of `X`, in the same module or in a child, does not see it, and a scan before the write in the flow sees it at the next emit if no scan after the write took it. An instance keeps nothing for its scans: `Owned` is the state of the module and the nodes of its provides, a pipeline counts no scans (`ModuleDesc` has no such number), and a walk carries no cursors. `Scans` waits (`HasMut`), takes the slot of `X` for writing through `Mut<X>: Claim<B>` like a child's inject, and is checked at `.filter` (`Admits`): `X` is a bean the module holds under `Mut`, with a `TrackedState`: `Persist<P>` with `P::Track = Yes`. A `Virtual` state is never written, so it is not one (`PipelineError<10>`). A scan is one load of the count and the cursor, a compare and a store; a pipeline without scans does none of it.

**Properties.** The state of a bean holds a property, not a raw value. A property is a named value type, often a newtype such as `struct Fuel(u32);`. `impl_property!(name = Fuel, value = u32, track = No)` implements `Property` for it, and `#[derive(Property)]` with `#[primitive(tracked = …)]` in `ph_derive` expands to that macro.

- `trait Property { type Value: PropertyValue; type Kind: PropertyKind; type Track: Counts; fn get_value(&self) -> &Self::Value; fn set_value(&mut self, value: Self::Value); }`. `Kind` is `Primitive` (plain data); the library's `EventBuf` has the kind `Buffer`. `Track` is `Yes` or `No`. A bean that owns something outside itself is a resource, and its property is the handle (see Resources below).
- `PropertyValue` is sealed: the primitives (`bool`, `char`, the integers, `f32`, `f64`), `EventBuf`, and arrays of 1 to 4 elements of a `PropertyValue` (one impl per length). Arrays nest, so a vector is `[f32; 3]` and a matrix is `[[f32; 4]; 4]`.
- `Persist<T>` and `Virtual<T>` take a `T: Property`. A raw value in a state (`Persist<u8>`) is `PipelineError<11>` (`on_unimplemented` on `Property`). `NoState` stays: it is no value. `EventBuf` is its own property (`Primitive`, `Track = No`).
- `Virtual<T>` is an empty wrapper. Its `StateValue` implementation checks `PropertyKind::VirtualStatus: OpOk`: `Primitive` yields `Valid`, `Buffer` yields `PipelineError<13>` with the advice to keep it in `Persist<T>`. There is no separate `Computed` marker trait. The check stays at state use, after `T: Property`, so raw values keep `PipelineError<11>` and invalid state storage is diagnosed before init handlers.
- `Track = Yes`: `Persist` counts the writes beside the value (every `&mut` lend through `value_mut`); `Track = No` keeps a zero-sized count and costs nothing. `X::MUT` in a filter scans a bean whose state is `Persist<P>` with `P::Track = Yes` (`TrackedState`); otherwise `PipelineError<10>`.
- A filter reads a property with `Value = bool` that implements `Filter`.
- Open: a state holds one property for now (several properties as a tuple or a struct with its own derive).

**Resources.** A resource is a bean that owns something outside the instance (a device, a buffer on it). It is not a type of state and not a kind of bean: its pipeline stores a destroy system, `.release_state(close)`, and its state is an ordinary one, `Persist<P>` of a property that holds the handle. There is no `Resource` trait, no marker, and no macro for one. Nothing checks that a bean which owns something releases it.

- `.release_state` is the pair of `.init_state` (`SetRelease`). It stores the destroy system, `f: Fn(&mut <the value of the state>, <view of the live claim>)`, beside the init slot (`Ends`). It is allowed once an init is stored (`Phase::Release`) and once (`TakesEnd::Status`); otherwise `PipelineError<16>`. It opens no block and leaves the status as it is.
- Destroying is an event of the library, `Destroy`, in no registry. Its filter `Destroy::ON` (`OnDestroy`) is the filter of a block like any other: `.filter(Destroy::ON)` closes the open block and opens one under it (`Rescope`). The block passes when the instance is destroyed and for no emit: its `Collect` says so at build time (`Against = NeverMatch`, `WHEN = When::Destroy`), so an emit drops the block and a destroying walk opens it. Each walk states its own moment (`WalkStrategy::WHEN`), and the default `open` and `maps` read it through the `const fn`s of `When`. Only what is decided at run time is written by a walk itself: an emit tests its events in `open`, and a deferred path keeps in `maps` whether its systems ran already. The filter names no bean, so nothing joins the init part (`Admits`).
- A `.forward` in the block destroys the child it names, at that place: the pipeline writes the order, and a child that uses another child is named before it. Nothing is destroyed on its own: a child that no block of `Destroy` names is not destroyed. The `.forward` is the ordinary step, so a child first named in the block joins the init part there; the children are named before the block, in the order of their init.
- The block of `Destroy` leaves the status as it is. A `.map` in it stores a system of the pipeline, which runs when the instance is destroyed.
- `Run::destroy(instance, injects)` consumes the instance and emits the event: the blocks of `Destroy` in the order written, then the destroy system of the module over its state, so a child is destroyed while its parent still exists. Which entries run is decided at build time; they are direct calls (PERF-3). `Drop` gets no injects, so destroy is an explicit call.
- Open: the compiler does not see an instance dropped without `Run::destroy`, so its destroy system does not run.

The systems placed under one `.filter` are a block. `MapList` keeps the open block in its third parameter (`Open<F, C>`; before the first `.filter` its filter is `()`): `.map` and `.forward` push their entries into it with the push of the list (`PushEntry`), and the next `.filter` and `.build()` close it (`Rescope`, which calls `Shut`): that stores `Block<F, B, C>` in the list of `Stages`. `.build()` is a `Rescope` to no filter. An empty block is not stored. The entries of a block carry no filter of their own (`MapEntry<(), H>`, `Forward<(), P, B>`). A walk answers three questions (`WalkStrategy`): `open` tests the filter of a block once and gives the walk of its entries; `enter` runs a child; `maps` says whether a system runs. `WalkStrategy::Walk` is what one walk carries at run time: `()` for an emit. `maps` and `open` have defaults for a walk over the children alone. Inside a block a child is always entered, and the systems run unless a deferred path finds that its direct emit already ran them. The module of the block is named by the step that closes it (`Shut<N, B>`), so the open block does not carry it. This is one mechanism for events and for filter beans: a filter of events is decided at build time for the whole block, a filter that asks a bean is read once per block. It does not rest on the optimiser: with systems that are not inlined the filter is still read once, before the first call. `.forward` admits the child to the init part (`Enlist`) and puts its entry in the open block. The cap of 16 is per list: 16 entries in a block and 16 blocks. A filter changes nothing but the cursors of the beans it scans: a filter bean is read-only, so an empty block is not stored under any filter. `&` and `|` read both sides. `.filter` admits every bean it asks to the init part (`Admits`, over `Enlist`), so a kept filter is made by `init` like a forwarded child. The walk passes the descriptor of a block's entries to `WalkStrategy::open`, and a deferred path skips, unread, a block whose systems the direct emit ran and that forwards to no child. A filter is a check at one point of the flow, like `if`: a system that changes what the filter reads does not make it false for the systems after it in the block.

**Operators.** `.apply(O)` is the second form of the same step as `.forward`: under the current filter it runs the pipeline of the operator `O` (`Operator`, made a `Setup` by one blanket impl) for the event the module was emitted with. An operator has no slot: it provides nothing and keeps no state, so the module keeps no node for it, `Run::init` makes nothing for it, and it is not in the init part. Its injects are its use list, the beans of the module it reads and writes; the walk leases those slots, whole, as it does for a child (`Whole`, `Lease`). The entry is `Applied<O, B>`, pushed with the tick push of `.map` (`PushLeaf`), entered by the walk as a forwarded child is (`WalkStrategy::enter`, `Child`), and counted with the forwards in `ModuleDesc`. It has no seat (`Child::SEAT` is the empty set) and `Child::make` does nothing. In a block of `Destroy` the walk calls `Child::end`: the operator runs the blocks of `Destroy` of its own pipeline.

- A bean declares the operators it applies with [`Applies`]`<O>`, one impl each (`operators = (…)` in `impl_bean!`, `#[operators(…)]` in the derive). The impl is the fit check: every bean of the use list is held, under an access the bean can lend (`Claim<B, Reach: OpOk>`; `PipelineError<4>`). An operator that is not declared is `PipelineError<15>` on the call. The step asks it from the side of the operator (`DeclaredBy`), so the compiler does not infer the operator from the impls of the bean.
- The step is a config like any other (`SetApply<O>`). After it the use list is the live claim, checked as `.inject_resources` checks one (`InjectDesc`): after an operator that writes, the next operator or claim is `FilterError<2>` until a filter waits on the write. The open block, the event scope and the status stay: the filters an operator opens are blocks of its own pipeline, and its status is sealed by its own `.build()`.
- A bean with a state or a provide is not an operator: `PipelineError<14>` (`StateValue::Slotless`, and the provides read through `Shape` with the strategy `Unprovided`).
- A scan inside an operator moves the cursor of the bean, as any scan does: the module's scan of the same bean after it does not see that change.
- `.forward` does not change the live claim. Whether it should follow `.apply` is decided in its own change.

`setup` returns a `Tick` that holds only systems. A module owns its state and the states of its providers; it never owns its injects. The caller lends the inject refs (`Get` vs `Mut` as claimed) to `Run::init(injects)` and to every `Run::emit(event, &mut instance, injects)` — a borrow is not stored in the instance.  A child's `emit` is called by its parent, which lends its own provides or injects; without a proxy an event reaches a child only through that call. The call is the pipeline step `.forward(P::MUT)`: under the current filter it runs the pipeline of the provided bean `P` (`Setup`) for the event the parent was emitted with, and `Run::init` of the parent runs `P`'s init system after the parent's own, once. The entries of a pipeline are `Stages<K, I, L>`, the first parameter of `MapList`: `I` is the init part (the children, in init order), `L` is the systems list, and `K` holds one mark per provide slot. The descriptor of the pipeline is a constant: `Steps` folds the entries of `L` and `I` into `ModuleDesc` (`Update::DESC`) — the numbers of systems, `.forward` entries and children, and the events the filters name. The pipeline value stores none of it. `.map` appends to `L`. `.forward` appends to `L`; it appends the child to `I` only when the mark of its slot is `Free`, then writes `Made<P>` there, so a child named by several `.forward` steps is in the init part once, at the place of the first. `.forward` takes one child (`P::T` or `P::MUT`) or several joined with `&` (`P::T & Q::MUT`). The marker is the marker of the provide (`Gives<P, A>`, `PipelineError<8>` otherwise): `P::T` names a child provided under `Get`, `P::MUT` one provided under `Mut`. `P::T` also checks `P`'s `ProvidesDesc::ReadStatus`: every entry of `P`'s `Provides` is `Get`, so the child changes nothing of its own and its systems can change only its injects (`PipelineError<7>` otherwise); the check is on the child's declaration, because its tick is `impl Tick<P>` and hides its systems. A slot provided under `Get` is lent as `Cold`: a claim reads it shared, and only `.forward` opens it to make the child and to run it over its own node. In a list the order written is the order of their pipelines and of their init. `Run::init` walks `I` and does not walk the systems. The walks of a life are scenario structs (`container/operators/build/life.rs`), each with what it carries. `Make` walks `I`: it runs the init of each child up to the first that fails and carries `Result<(), Failed>`, the code and the slot of that child. `End` is the walk of `Run::destroy`: it walks the blocks, as an emit does, and opens only the blocks of `Destroy` (`When::Destroy`); a `.forward` there destroys its child and a system there runs; it carries nothing. A failed init is two walks: `Note` walks `I` and notes the children made before the one that failed, as a set with one bit per slot (`Seats`, from `Child::SEAT`), and `Undo` walks the blocks like `End` and destroys the children in that set. Nothing is counted on the path that succeeds, and the set of each failure is a constant where that init stands. The rollback is `#[cold]`, and a pipeline with nothing under `Destroy` has none (`ModuleDesc::ends`): after it, `Drive::boot` destroys the state of the module and returns the code. The parent keeps a `Nested<P>` per provide (the slot of `P` and the nodes of `P`'s own provides), so the tree of a module is one value; `Child<B, R>` takes that node and the child's injects out of the parent's borrows. A deferred event starts at the parent: when its buffer entry runs, each level forwards the path to its child with a direct call, and the child tests the same path against its own filters. From **outside** a system the tick has both channels ([Dispatch](#dispatch-direct-and-deferred)): `Run::emit` runs now, `Run::defer(event, &mut instance)` stores the event in the instance for the next emit. A system is a pure function over its claim and never emits. Every call goes one way: `Run` (or, for a child, `Child` from its parent's walk) builds the pipeline of `setup`, asks it for its systems with the library's key (`Update::drive(Key)`), and calls that `Drive`: `boot`, `pass`, `value`, `defer`, `destroy`. `Update` holds only `DESC` and that accessor. `Drive::boot` gives the parts of an instance, or the code of the init that failed; `Run::init` adds nothing to them.

Bounds for that surface sit on the traits (rule 17): `Update<M: BeanInfo> where M::Injects: ArgsView`, `Tick<M: BeanInfo> where …`, `Setup: BeanInfo where Self::Injects: ArgsView`. `Ev: Collect` stays on `emit` (per call). `Update` is only for `Built` (not `Init`).

```rust
let tick: impl Tick<Render> = Render.setup();        // systems only
let mut instance = App::init(injects);                // state, provides
App::emit(Update::ON[Main::ON], &mut instance, injects); // direct — this call
App::defer(Update::ON, &mut instance);                // deferred — next emit drains it
```

Each module can be **tested alone** without the full app tree: make an instance with `Module::init(…)` and pass that call's event, the instance, and only that module’s injects into `Module::emit(…)`. The `injects` argument is required on `init` and `emit` even if a given tip does not read the refs. `defer` takes the event and the instance.

---

## Diagnostics (right line)

| Mistake | Span | Via? |
| --- | --- | --- |
| Illegal step (e.g. 2× `init_state`) | That call | Pipeline `Descriptor`. |
| 17th `.map` (`ErrTooManySystems`) | That `.map` | Pipeline `Descriptor` / `OpDesc` (`MAX_MAP_SYSTEMS = 16`). |
| Duplicate / `T`+`Mut` on one bean | `.inject_resources` | **`OpDesc` Status** (e.g. `ErrDuplicateResource<T>`, `ErrConflictAccess<T>`). |
| Claim not in Provides∪Injects | `.inject_resources` under bean | **`At`/`ClaimOn`** (level 2). |
| No `.build()` (`NeedBuild`) | `setup` → `impl Tick` | Pipeline `Descriptor`. |
| `MUT` inject of immutable provide | Attribute / inject site | DI / Descriptor. |
| Bad / incomplete event / bad parent edge | `.filter` / `.emit` / `setup` | Pipeline `Descriptor` (`ErrBadEvent`). |
| Accessor conflict across filters | Offending `.inject_resources` / `.filter` | `Accessors` + Status. |
| Warning status | User `.build()` | Pipeline `Descriptor`. |

```rust
#[diagnostic::on_unimplemented(
    message = "pipeline not ready: Descriptor::Status = `{Self}` (tip `{Tip}`)",
    label = "fix Descriptor::Status",
    note = "one Status for the whole chain (build, events, accessors, DI)"
)]
pub trait PipelineOk<Tip> {}
impl<Tip> PipelineOk<Tip> for Valid {}
impl<Tip> PipelineOk<Tip> for WarnUnusedArgs {}
```

### Accessor conflict (checked)

```text
.filter(Update::ON[Graphics::ON]) // E = (Graphics, Update)
.inject_resources(Keys::MUT)              // Accessors = Mut<Keys>
.map(|..| {})
.filter(Update::ON[Main::ON])     // E = (Main, Update); Accessors unchanged — Mut still live
.inject_resources(Keys::T)                // refuse: Mut<Keys> still live
```

Hard refuse on that `.inject_resources` line (no `…Allowed` impl). Also set `Status = ErrNeedWaitFilter` so `PipelineOk` names the failure.

```text
.filter(Update::ON[Graphics::ON])        // E = (Graphics, Update)
.inject_resources(Keys::MUT)
.map(|..| {})
.filter(Update::ON[Main::ON[Keys::MUT]]) // E = (Main, Update); WaitAcc: drop Mut<Keys>
.inject_resources(Keys::T)                       // OK — Accessors redefined to Get<Keys>
.map(|..| {})
```

Wait clears the mut claim; read/read without a prior mut stays parallel.

---

## Events

### Purpose

Multithreading, GPU, network, and other callback-style scheduling. A system runs when its event is emitted and filters pass.

### Filters and predicate AST

Surface syntax uses only `&`, `|`, `!` — not comma lists. Under the hood the type is an **explicit AST** (not anonymous ops alone):

| Node | Meaning |
| --- | --- |
| `And<A, B>` | `A & B` |
| `Or<A, B>` | `A \| B` |
| `Not<A>` | `!A` |
| `On<Ev, Inner>` | `Ev::ON[Inner]` (event nesting) |
| leaf marker | `Get<T>` filter bean / `Mut<T>` scan of changes (`Keys::MUT`, also a wait) |

`BitAnd` / `BitOr` / `Not` on the public markers build these nodes (ops for UX; named AST for rules). **Impl style (rule 8):** extractor / descriptor traits on the RHS so each LHS kind has **one** `BitAnd` / `BitOr` / `Not`, not a Get×Mut×And×Or×On matrix. Example shape:

```rust
trait FilterOperand {} // Get/Mut/And/Or/Not/On implement this once each

impl<L, R: FilterOperand> BitAnd<R> for L where L: FilterOperand { type Output = And<L, R>; … }
// or: impl only on Get/Mut/On leaves + one impl for any already-built node type
```

Validation and emit walk **traits over the AST** (`Claim`-style), not per-pair op tables. Filter `&`/`|`/`!` use `FilterOperand` on the RHS; per-LHS `BitAnd` arms remain only because of orphan E0210 (rule 8).

#### Filter effect descriptor

`.filter` changes two projections: **event scope `E`** and **live args** (wait). Today’s `container/operators/filter/ast/step.rs` repeats the same `ApplyFilter` body for every AST node — that matrix is **out of design**.

**Target:** each filter node implements a small descriptor once; the step is **one** blanket.

```rust
/// Per-node policy for `.filter` (not pipeline `Descriptor` / claim `OpDesc`).
trait FilterDesc {
    type Mut;   // wait flag: Yes | No  (same role as HasMut::Mut)
    type Scope; // Keep | Replace<Path>
}

trait ScopeOf<PrevE> {
    type NextE;
}

struct Keep;
struct Replace<Path>(…);

impl<PrevE> ScopeOf<PrevE> for Keep {
    type NextE = PrevE;
}
impl<PrevE, Path> ScopeOf<PrevE> for Replace<Path> {
    type NextE = Path;
}

impl<PrevE, Args, F> ApplyFilter<PrevE, Args> for F
where
    F: FilterDesc,
    F::Scope: ScopeOf<PrevE>,
    Args: Rewait<F::Mut>,
{
    type NextE = <F::Scope as ScopeOf<PrevE>>::NextE;
    type NextArgs = <Args as Rewait<F::Mut>>::Out;
}
```

| Node | `Mut` | `Scope` |
| --- | --- | --- |
| `()`, `Get`, `Mut`, `And`/`Or`/`Not` | from `HasMut` (or inlined) | `Keep` |
| `On<Ev, Inner>` | from inner | `Replace<Spine::Path>` (+ `NestOk` on that node) |

`HasMut` / `Spine` / `NestOk` stay as the recursive walks that *compute* the policy. `ApplyFilter` must not re-dispatch per node. Macro helpers such as `keep_scope!` go away with this collapse.

This is **not** claim-list `OpDesc` (`Valid` / `ErrDuplicateResource`). Same *idea* (descriptor + one step), different lens.

#### Where else the same pattern applies

Use a per-node (or per-leaf) descriptor + one blanket whenever the code today is “same associated types / same body, copy-pasted across AST / Live×Idle / Get×Mut”:

| Area | Today | Collapse toward |
| --- | --- | --- |
| `container/operators/filter/ast/step.rs` | `ApplyFilter` × every AST node (+ `keep_scope!`) | `FilterDesc` + `ScopeOf` in `info.rs` + one blanket (above) |
| `container/operators/filter/ast/node.rs` | Get×Mut×node product | RHS `FilterOperand`; per-LHS ops only (orphan E0210); **no** `ops_node` |
| `container/operators/filter/ast/shape.rs` | `(Yes\|No)×(Yes\|No)` `OrFlag` | **`OrWith` on the left flag** |
| `container/bean/provide.rs` | Get×Mut×slot | `Provided` (bean + access) and `Allows`; `OfProvide<N>` reads any slot through `Take`; Via only for the pair of injects |
| `container/operators/resources/args.rs` `ClaimShape` / `Claim` | leaves + combinators walk once; wrappers via **`ClaimDesc`** (rule 20). `Get<P>` / `Mut<P>` read the bean, `Get<State<P>>` / `Mut<State<P>>` read its state — one `ClaimLeaf` descriptor (`Bean`, `Part`) | per-wrapper `ClaimShape for Live/Idle`; a second accessor beside `Get` / `Mut`; parallel `ArgsView`/`OpLeaf` tables |
| `container/operators/resources/resource.rs` `StateGate` | **`ClaimForm`** once; one blanket (rule 23) | `()` / `Get` / `Mut` / `Dyn` / `And` each re-implemented on the trait |
| `container/operators/resources/info.rs` | `OpDesc<B>`: one blanket in `container/operators/resources/info.rs`, the status over the module's slots | a second status channel on `ClaimShape`; a second `OpLeaf` walk of the same nodes |
| `container/operators/resources/resource.rs` `Rewait` | `Live`/`Idle` × `Yes`/`No` table | **`WaitFlag` on `Yes`/`No`** + one blanket for `Live`, one for `Idle` |
| `container/operators/filter/event/eval.rs` | `UnionEmit` per `On`/`And`/`Or`/`Not` | **one** blanket on [`FilterOperand`] (`And<Self, N>`); `()` stays `N` because that join differs |
| `container/operators/filter/ast/shape.rs` `HasMut` / `SpineTail` / `Under` | recursive policy walks | **keep** — these *are* the descriptors’ inputs; do not replace them with another ApplyFilter-style matrix |

Rule of thumb: **policy on the node, one impl for the step** (same spirit as rule 8 strategy + generalize). Forbidden: step matrices and macros that only hide those matrices.

```rust
.filter(Update::ON[Valid::T & Alive::T])  // On<Update, And<Get<Valid>, Get<Alive>>>
.filter(Update::ON[Graphics::ON])         // On<Update, On<Graphics, ()>>  (or empty inner)
.filter(Update::ON[Main::ON])
```

```text
Event::ON[Event::ON & Filter & Filter & …]
EVENT::ON & PR::MUT | PR1::MUT
!SomeFilter & Other::T
```

Leaves that are wait markers participate in `WaitAcc`; event `On` spines update `E`; predicate-only trees leave `E` unchanged (see Operator `E`).

### Parallelism and resources

Maps under different filters may run in parallel. Shared read is fine. After `Keys::MUT`, a later `Keys::T` under another filter needs a wait, e.g. `.filter(Update::ON[Main::ON[Keys::MUT]])`, then sequential relative to the mutator.

### Operator `E`

`E` is the operator’s **current event scope**: a linear **inverted** path of event types only (for hints / diagnostics). Innermost event first.

| Shape | Meaning |
| --- | --- |
| `()` | No event scope yet (`query()` start). |
| `Ev` | Single event. |
| `(Innermost, …, Outermost)` | Spine from nested `::ON[…]`, events only. |

Examples:

| Filter argument | Resulting `E` |
| --- | --- |
| `Update::ON[Graphics::ON]` | `(Graphics, Update)` |
| `Update::ON[Main::ON[Keys::MUT]]` | `(Main, Update)` — `Keys::MUT` is a scan, not part of `E` |
| predicates only, e.g. `Valid::T & Alive::T` (no event in the filter) | **`E` unchanged** |

#### `.filter` → `E`

- **Filter contains an event spine** (`Event::ON[…]` nesting): **replace** `E` with that inverted spine (new scope).
- **Filter has no event** (predicates / `&|!` only, or otherwise no `Event::ON`): **`E` stays the same**.

Scans inside the same `.filter` (e.g. `Main::ON[Keys::MUT]`) still drive `WaitAcc` / Accessors; they do not lengthen `E`.

Bad / incomplete event path → pipeline `Status = ErrBadEvent` (same Descriptor channel).

### Emit and `EventInfo::Parents`

Derive (or manual impl) gives each event **only** `BeanInfo` + `EventInfo { type Parents = … }` (`()` / one parent / tuple of parents) — see **Derive — only meta traits**. No other event traits.

**Compile-time rules** (Descriptor / trait bounds on the emit or filter line):

| Rule | Check | On failure |
| --- | --- | --- |
| Nested `On<Child, …>` under `On<Parent, …>` | `Child: EventInfo` and `Parent` appears in `Child::Parents` (trait-recursive over the `Parents` list) | `ErrBadEvent` / no `EmitAllowed` on that `.filter` / `.emit` |
| `.emit(tree)` | AST is well-formed (`And`/`Or`/`Not`/`On`/leaves); every `On<Ev, _>` event is an `EventInfo`; parent edges hold | same Status / refuse |
| `.emit(…)` under module | Emitted events covered by module surface where required (Provides ∪ Injects / providers) | level-2 style bound |
| `emit_providers()` | Emit the module’s provider events only | refuse if none / not a provider module |

```rust
.emit(Update::ON[Async::ON & Predicate::1])
// On<Update, And<On<Async, ()>, PredLeaf>> — Async must list Update (or a path) in Parents

emit_providers()
```

Parent check is **required** for nesting and emit (not optional). Multi-parent events: any one listed parent in the current outer `On` is enough for that edge; full path vs `E` remains a hint.

### Runtime selection (multi-level emit)

Events form a **tree** (parents + nested `On`). Runtime does **not** enter an event scope unless that event was **emitted**.

**Emit mask (build-time prep):** each event implements [`EmitBit`] (`type Reg` + `type Slot = Bit<N>`, `N` in `0..EmitMask::BITS`, **128** bits; separate from [`EventInfo`] — rule 14). The app states `impl SlotOf<Reg> for Bit<N> { type Owner = Ev; }` once per slot: a second owner is `E0119`, a slot taken by another event is `E0271`. One path takes its bits from one registry ([`InReg`]). A module names its registry with `impl EventReg for Module { type Reg = …; }`, and every event of its pipeline is in that registry ([`HostedBy`]); a module with no events needs no impl. A child uses the registry of its parent: the derive of the parent writes the `EventReg` impl for each bean it provides (bindings are generated at the parent), and `ph_beans` keeps the check as it is. The index is read as `EmitIx::BIT`. [`EmitMask`] is a newtype (rule 21); `BITS` sits on that struct (rule 22). Apps assign unique bits (manual registry; derive later). `.emit` AST folds to a const [`EmitMask`] via `Collect::MASK` / `EmitMask::from_bit` + `or`. Each map filter folds to `MatchEmit::NEED`. Drive loads one mask; And-of-`On` paths match with **`mask.contains(NEED)`**. `Or` / `Not` compose in `matches` (a few bit-tests, not AST walks).

**Const plan:** a walk tests the filter of a block against the emit const (`E::MASK`). A miss deletes the block. A hit does not re-test at run time: every system of the block is a direct call. [`Drive`] does this for the event passed to [`Run::emit`]. The hand-built path tree (`Gate`, `PathStrategy`, `Sparse` / `Dense`) is removed: a block is that node, built by `.filter`.

| Rule | Meaning |
| --- | --- |
| No emit → no enter | A system under `.filter(…::ON[Ev::ON…])` runs only if every event on that path was emitted for this tick. |
| Multi-level | Outer level first: parent/root must be active; then each nested child is considered only if **it** was emitted. Missing emit at a level **skips that subtree** — no jump *into* the missing event. |
| Siblings / other branches | Other emitted branches at the same level still run (independent subtrees). Skipping one child does not invent a transition into it. |
| Block | After the filter of a block passes, its systems are direct calls with no test of their own. |
| `And` in filters | All conjuncts must pass (events emitted + predicates). |
| `Or` in filters | Alternative **filter** arms (match if any arm passes); not a “fallback jump into an un-emitted event”. Un-emitted events still never become the current scope. |
| `Not` | Negation of a leaf/subtree match; still cannot enter an event that was not emitted. |

```text
emit Update
emit Main          // Graphics not emitted this tick

.filter(Update::ON[Graphics::ON])  // skip — Graphics not emitted
.map(…)

.filter(Update::ON[Main::ON])      // run — Update and Main emitted
.map(…)
```

**Interrupt / “jump”:** leaving or skipping a level means **not scheduling** maps under the non-emitted node; control continues with other matching emitted paths in the tree. There is no silent transition onto an event that nobody emitted.

Compile-time graph/accessors still go only through `Descriptor` / `OpDesc`. Beans hold state; emit folds to a bit mask; the scheduler walks the blocks and tests each filter once.

### Dispatch: direct and deferred

Two channels on `Tick`. A system is a pure function over its claim (rule 18) and does not emit.

| Channel | Call | When |
| --- | --- | --- |
| Direct | `Run::emit(event, &mut instance, injects)` — any well-formed event, including a root | now |
| Defer | `Run::defer(event, &mut instance)` — stored in the buffer of the scope event | next emit of the scope event |

By design a system never emits: not into its own module and not into a bean the module provides or injects. The earlier in-system `Direct<E>` / `.map_at` is removed.

#### Deferred

Defer does not enter the event. Each event is a bean ([`BeanInfo`](crate::BeanInfo)) and keeps its own buffer in its state: `type State = Persist<EventBuf>`, or a struct that holds an [`EventBuf`](crate::EventBuf) and implements [`DeferState`](crate::DeferState). The module holds that event as a bean (`Provides`), so the buffer lives in the event's slot. A defer appends to the buffer of **its scope event**, the outermost event of the deferred path. The entries run the next time that event is emitted (`Run::emit` of that event, or a path whose outermost event it is). That emit first runs its own maps with the const walk. Then it runs that event's buffer, oldest first: the order of the `defer` calls. One entry runs like a direct emit of its path inside the scope (the maps of the event and of its parents, in pipeline order); the path test is the only run-time check. The pipeline declares what can be deferred with `.emit(path)`: `Run::defer` of another path is `FilterError<6>`, a scope event without a buffer is `FilterError<7>`, and a pipeline with no `.emit` reads no buffer. Both answers come from the tick's descriptor, the constant `Update::DESC` (`ModuleDesc`), which stays readable through `impl Tick<M>`. An event deferred twice runs twice. It is not a root emit on an empty path.

Outside, `App::defer(Update::ON[Main::ON], …)` stores the mask on `Update`. `App::emit(Graphics::ON, …)` does not see it. `App::emit(Update::ON, …)` does: Main's maps run inside Update.

`*Ev::MUT` / `*Ev::T` are [`Mut`](crate::Mut)`<`[`State`](crate::State)`<Ev>>` / [`Get`](crate::Get)`<State<Ev>>`. An event is a bean, so that claim reads the state in `Ev`'s [`Slot`](crate::Slot), the same `ClaimLeaf` path as any `*X::T` (rule 23). The defer buffer is part of that state (`EventBuf`). [`Get`](crate::Get) / [`Mut`](crate::Mut) stay frozen.

An event deferred twice runs twice. Running the buffer does not allocate; only `defer` can grow it. Inject refs are still not stored in the buffer.

---

## Usage

### Query (bean systems)

```rust
#[derive(Module)]
#[config(state = Count)]
#[provide(Id::T, Keys::T)]
struct App;

impl Setup for App {
    fn setup(self) -> impl Tick<Self> {
        App::query()
            .inject_resources(Id::T & Keys::Mut)
            .init_state(|(id, keys)| keys[id])
            // or .init_state(|_| Default::default()) when State: Default
            .build()
    }
}
```

### Event-oriented chain (sketch)

```rust
// query() → E = ()
.filter(Update::ON[Graphics::ON])           // E = (Graphics, Update)
.inject_resources(Keys::MUT)
.map(|..| {})
.filter(Update::ON[Main::ON[Keys::MUT]])  // E = (Main, Update); WaitAcc drops Mut<Keys>
.inject_resources(Keys::T)
.map(|..| {})
.build()
```

### Isolated module test

```rust
let tick: impl Tick<Render> = Render.setup();
let mut instance = Render::init(/* only Render’s #[inject] refs */);
Render::emit((), &mut instance, /* only Render’s #[inject] refs */);
Render::defer(Update::ON, &mut instance); // the next emit drains it with that call's injects
```

## System callbacks

Stored inside `Context::Tick` only (see `ContextTick` layout). Rule **18**.

**Handlers are `Fn`, not `FnMut` / capturing closures.** A system does not take or change anything outside its args: only bean/resource (and inject) views, plus the returned init `State`. No captures, no env mutation. Callables must work through shared `&self` of handler storage — no exclusive `&mut self` on the system itself.

**Call site:** prefer a **function item** (`.map(on_tick)`, `.init_state(boot)`). Captures are forbidden not as taste, but because a future **SIMD / packed system store** needs a uniform non-capturing layout.

**Under the hood:** keep systems as **pure `fn` / function items**, not closure objects — faster builds (less monomorphization pressure on long map chains) and store-ready.

```rust
fn (args: (&Id, &mut Keys)) -> Count // InitState — Fn / fn item, single init slot
fn (args: (&Id, &mut Keys))         // MapArgs  — Fn / fn item, one of ≤ 16 map slots
// not FnMut, not capturing closure
```
